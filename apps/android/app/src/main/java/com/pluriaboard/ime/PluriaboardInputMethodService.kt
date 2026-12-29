package com.pluriaboard.ime

import android.inputmethodservice.InputMethodService
import android.media.AudioManager
import android.os.Build
import android.text.InputType
import android.view.HapticFeedbackConstants
import android.view.KeyEvent
import android.view.View
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.ExtractedTextRequest
import android.view.inputmethod.InputConnection
import uniffi.pluriaboard_ffi.FfiAutoCapMode
import uniffi.pluriaboard_ffi.FfiEditorAction
import uniffi.pluriaboard_ffi.FfiEngineEffect
import uniffi.pluriaboard_ffi.FfiFeedbackHint
import uniffi.pluriaboard_ffi.FfiHapticKind
import uniffi.pluriaboard_ffi.FfiHostAction
import uniffi.pluriaboard_ffi.FfiHostCapabilities
import uniffi.pluriaboard_ffi.FfiInputContext
import uniffi.pluriaboard_ffi.FfiInputFieldType
import uniffi.pluriaboard_ffi.FfiPrivacyMode
import uniffi.pluriaboard_ffi.FfiSessionEvent
import uniffi.pluriaboard_ffi.FfiSoundKind
import uniffi.pluriaboard_ffi.FfiSurroundingSnapshot
import uniffi.pluriaboard_ffi.FfiTextOp
import uniffi.pluriaboard_ffi.PluriaboardSession

/**
 * Android InputMethodService backed by Pluriaboard's Rust core over UniFFI.
 *
 * Every user interaction crosses JNI exactly once via [PluriaboardSession.dispatch],
 * and all resulting [FfiTextOp] mutations execute inside a single Android batch edit.
 */
class PluriaboardInputMethodService : InputMethodService() {

    private lateinit var session: PluriaboardSession
    private var keyboardView: PluriaboardKeyboardView? = null
    private var cachedLayoutRevision: ULong = 0uL
    private var isApplyingEngineOps: Boolean = false
    private var expectedSelStart: Int = 0
    private var expectedSelEnd: Int = 0
    private var composingUtf16Len: Int = 0

    override fun onCreate() {
        super.onCreate()
        session = PluriaboardSession()
    }

    override fun onDestroy() {
        if (::session.isInitialized) {
            session.close()
        }
        super.onDestroy()
    }

    override fun onCreateInputView(): View {
        val view = PluriaboardKeyboardView(this) { event ->
            dispatchAndApply(event)
        }
        val layout = session.activeLayout()
        cachedLayoutRevision = layout.revision
        view.bindLayout(layout)
        view.applyUiState(session.uiState(), null)
        keyboardView = view
        return view
    }

    override fun onStartInputView(info: EditorInfo?, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        val context = mapEditorInfo(info)
        val surrounding = if (context.privacy == FfiPrivacyMode.PASSWORD) {
            FfiSurroundingSnapshot(beforeCursor = "", selected = "", afterCursor = "")
        } else {
            readSurroundingSnapshot(currentInputConnection)
        }
        val initStart = info?.initialSelStart?.coerceAtLeast(0) ?: 0
        val initEnd = info?.initialSelEnd?.coerceAtLeast(initStart) ?: initStart
        expectedSelStart = initStart
        expectedSelEnd = initEnd
        composingUtf16Len = 0
        dispatchAndApply(FfiSessionEvent.FocusIn(context = context, surrounding = surrounding))
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        dispatchAndApply(FfiSessionEvent.FocusOut)
        super.onFinishInputView(finishingInput)
    }

    override fun onUpdateSelection(
        oldSelStart: Int,
        oldSelEnd: Int,
        newSelStart: Int,
        newSelEnd: Int,
        candidatesStart: Int,
        candidatesEnd: Int,
    ) {
        super.onUpdateSelection(
            oldSelStart,
            oldSelEnd,
            newSelStart,
            newSelEnd,
            candidatesStart,
            candidatesEnd,
        )
        if (isApplyingEngineOps) {
            expectedSelStart = newSelStart.coerceAtLeast(0)
            expectedSelEnd = newSelEnd.coerceAtLeast(0)
            return
        }
        // Ignore asynchronous Binder echoes matching the cursor position produced by our own batch edit.
        if (newSelStart == expectedSelStart && newSelEnd == expectedSelEnd) {
            return
        }
        expectedSelStart = newSelStart.coerceAtLeast(0)
        expectedSelEnd = newSelEnd.coerceAtLeast(0)
        composingUtf16Len = 0

        val ic = currentInputConnection
        if (candidatesStart != -1 || candidatesEnd != -1) {
            ic?.finishComposingText()
        }
        val context = mapEditorInfo(currentInputEditorInfo)
        val snapshot = if (context.privacy == FfiPrivacyMode.PASSWORD) {
            FfiSurroundingSnapshot(beforeCursor = "", selected = "", afterCursor = "")
        } else {
            readSurroundingSnapshot(ic)
        }
        dispatchAndApply(FfiSessionEvent.SurroundingChanged(surrounding = snapshot))
    }

    private fun dispatchAndApply(event: FfiSessionEvent) {
        val effect = session.dispatch(event)
        applyEngineEffect(effect)
    }

    private fun applyEngineEffect(effect: FfiEngineEffect) {
        val ic = currentInputConnection
        if (ic != null && effect.textOps.isNotEmpty()) {
            isApplyingEngineOps = true
            ic.beginBatchEdit()
            try {
                for (op in effect.textOps) {
                    applyTextOp(ic, op)
                }
            } finally {
                ic.endBatchEdit()
                isApplyingEngineOps = false
            }
        }

        val view = keyboardView
        if (view != null) {
            if (effect.uiState.layoutRevision != cachedLayoutRevision) {
                val layout = session.activeLayout()
                cachedLayoutRevision = layout.revision
                view.bindLayout(layout)
            }
            view.applyUiState(effect.uiState, effect.candidates)
            playFeedback(view, effect.feedback)
        }

        for (action in effect.hostActions) {
            when (action) {
                FfiHostAction.DISMISS_KEYBOARD -> requestHideSelf(0)
                FfiHostAction.REQUEST_NEXT_INPUT_METHOD -> switchToNextInputMethod(false)
            }
        }
    }

    private fun applyTextOp(ic: InputConnection, op: FfiTextOp) {
        val activeSelectionLen = (expectedSelEnd - expectedSelStart).coerceAtLeast(0)
        when (op) {
            is FfiTextOp.CommitText -> {
                val newCursorPos = if (op.relativeCursorGraphemes <= 0) 1 else 1 + op.relativeCursorGraphemes
                ic.commitText(op.text, newCursorPos)
                val replacedLen = if (composingUtf16Len > 0) composingUtf16Len else activeSelectionLen
                expectedSelStart = (expectedSelStart - composingUtf16Len + op.text.length).coerceAtLeast(0)
                if (composingUtf16Len == 0 && replacedLen > 0) {
                    expectedSelStart = (expectedSelEnd - replacedLen + op.text.length).coerceAtLeast(0)
                }
                expectedSelEnd = expectedSelStart
                composingUtf16Len = 0
            }
            is FfiTextOp.SetComposingText -> {
                ic.setComposingText(op.text, 1)
                val baseStart = (expectedSelStart - composingUtf16Len).coerceAtLeast(0)
                composingUtf16Len = op.text.length
                val cursorInSpan = op.cursorUtf16.toInt().coerceIn(0, composingUtf16Len)
                expectedSelStart = baseStart + cursorInSpan
                expectedSelEnd = expectedSelStart
            }
            FfiTextOp.FinishComposing -> {
                ic.finishComposingText()
                composingUtf16Len = 0
            }
            is FfiTextOp.DeleteSurrounding -> {
                val before = op.beforeUtf16.toInt()
                val after = op.afterUtf16.toInt()
                ic.deleteSurroundingText(before, after)
                expectedSelStart = (expectedSelStart - before).coerceAtLeast(0)
                expectedSelEnd = expectedSelStart
                composingUtf16Len = 0
            }
            FfiTextOp.SendDeleteKey -> {
                sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
                expectedSelStart = if (activeSelectionLen > 0) {
                    expectedSelStart
                } else {
                    (expectedSelStart - 1).coerceAtLeast(0)
                }
                expectedSelEnd = expectedSelStart
                composingUtf16Len = 0
            }
            is FfiTextOp.MoveCursorGraphemes -> {
                val authoritative = ic.getExtractedText(ExtractedTextRequest(), 0)?.selectionEnd
                    ?.takeIf { it >= 0 } ?: expectedSelStart
                val target = (authoritative + op.deltaUtf16).coerceAtLeast(0)
                ic.setSelection(target, target)
                expectedSelStart = target
                expectedSelEnd = target
                composingUtf16Len = 0
            }
            is FfiTextOp.PerformEditorAction -> {
                val imeAction = when (op.action) {
                    FfiEditorAction.NEWLINE -> EditorInfo.IME_ACTION_NONE
                    FfiEditorAction.DONE -> EditorInfo.IME_ACTION_DONE
                    FfiEditorAction.GO -> EditorInfo.IME_ACTION_GO
                    FfiEditorAction.SEARCH -> EditorInfo.IME_ACTION_SEARCH
                    FfiEditorAction.SEND -> EditorInfo.IME_ACTION_SEND
                    FfiEditorAction.NEXT -> EditorInfo.IME_ACTION_NEXT
                    FfiEditorAction.PREVIOUS -> EditorInfo.IME_ACTION_PREVIOUS
                }
                if (imeAction == EditorInfo.IME_ACTION_NONE) {
                    ic.commitText("\n", 1)
                } else {
                    ic.performEditorAction(imeAction)
                }
            }
        }
    }

    private fun readSurroundingSnapshot(ic: InputConnection?): FfiSurroundingSnapshot {
        if (ic == null) {
            return FfiSurroundingSnapshot(beforeCursor = "", selected = "", afterCursor = "")
        }
        val before = ic.getTextBeforeCursor(MAX_SURROUNDING_UTF16, 0)?.toString().orEmpty()
        val selected = ic.getSelectedText(0)?.toString().orEmpty()
        val after = ic.getTextAfterCursor(MAX_SURROUNDING_UTF16, 0)?.toString().orEmpty()
        return FfiSurroundingSnapshot(beforeCursor = before, selected = selected, afterCursor = after)
    }

    private fun mapEditorInfo(info: EditorInfo?): FfiInputContext {
        if (info == null) {
            return FfiInputContext(
                fieldType = FfiInputFieldType.TEXT,
                enterAction = FfiEditorAction.NEWLINE,
                autoCapitalize = FfiAutoCapMode.SENTENCES,
                privacy = FfiPrivacyMode.STANDARD,
                hostCaps = ANDROID_HOST_CAPS,
            )
        }

        val inputClass = info.inputType and InputType.TYPE_MASK_CLASS
        val variation = info.inputType and InputType.TYPE_MASK_VARIATION

        val isPassword = (inputClass == InputType.TYPE_CLASS_TEXT && (
            variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
                variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            )) || (inputClass == InputType.TYPE_CLASS_NUMBER &&
            variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD)

        val fieldType = when {
            isPassword -> FfiInputFieldType.PASSWORD
            inputClass == InputType.TYPE_CLASS_NUMBER -> FfiInputFieldType.NUMBER
            inputClass == InputType.TYPE_CLASS_PHONE -> FfiInputFieldType.PHONE
            variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS ||
                variation == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS -> FfiInputFieldType.EMAIL
            variation == InputType.TYPE_TEXT_VARIATION_URI -> FfiInputFieldType.URI
            else -> FfiInputFieldType.TEXT
        }

        val noPersonalized = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
            (info.imeOptions and EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING) != 0

        val privacy = when {
            isPassword -> FfiPrivacyMode.PASSWORD
            noPersonalized -> FfiPrivacyMode.INCOGNITO
            else -> FfiPrivacyMode.STANDARD
        }

        val noEnterAction = (info.imeOptions and EditorInfo.IME_FLAG_NO_ENTER_ACTION) != 0
        val enterAction = if (noEnterAction) {
            FfiEditorAction.NEWLINE
        } else {
            when (info.imeOptions and EditorInfo.IME_MASK_ACTION) {
                EditorInfo.IME_ACTION_DONE -> FfiEditorAction.DONE
                EditorInfo.IME_ACTION_GO -> FfiEditorAction.GO
                EditorInfo.IME_ACTION_SEARCH -> FfiEditorAction.SEARCH
                EditorInfo.IME_ACTION_SEND -> FfiEditorAction.SEND
                EditorInfo.IME_ACTION_NEXT -> FfiEditorAction.NEXT
                EditorInfo.IME_ACTION_PREVIOUS -> FfiEditorAction.PREVIOUS
                else -> FfiEditorAction.NEWLINE
            }
        }

        val autoCap = when {
            (info.inputType and InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS) != 0 ->
                FfiAutoCapMode.CHARACTERS
            (info.inputType and InputType.TYPE_TEXT_FLAG_CAP_WORDS) != 0 ->
                FfiAutoCapMode.WORDS
            (info.inputType and InputType.TYPE_TEXT_FLAG_CAP_SENTENCES) != 0 ->
                FfiAutoCapMode.SENTENCES
            else -> FfiAutoCapMode.NONE
        }

        return FfiInputContext(
            fieldType = fieldType,
            enterAction = enterAction,
            autoCapitalize = autoCap,
            privacy = privacy,
            hostCaps = ANDROID_HOST_CAPS,
        )
    }

    private fun playFeedback(view: View, feedback: FfiFeedbackHint) {
        if (feedback.haptic != FfiHapticKind.NONE) {
            val constant = when (feedback.haptic) {
                FfiHapticKind.DELETE -> HapticFeedbackConstants.KEYBOARD_TAP
                FfiHapticKind.MODIFIER -> HapticFeedbackConstants.VIRTUAL_KEY
                FfiHapticKind.ERROR -> HapticFeedbackConstants.LONG_PRESS
                FfiHapticKind.KEY_TAP, FfiHapticKind.NONE -> HapticFeedbackConstants.KEYBOARD_TAP
            }
            view.performHapticFeedback(constant)
        }

        if (feedback.sound != FfiSoundKind.NONE) {
            val audio = getSystemService(AUDIO_SERVICE) as? AudioManager ?: return
            val sound = when (feedback.sound) {
                FfiSoundKind.DELETE -> AudioManager.FX_KEYPRESS_DELETE
                FfiSoundKind.SPACE -> AudioManager.FX_KEYPRESS_SPACEBAR
                FfiSoundKind.RETURN -> AudioManager.FX_KEYPRESS_RETURN
                FfiSoundKind.STANDARD, FfiSoundKind.NONE -> AudioManager.FX_KEYPRESS_STANDARD
            }
            audio.playSoundEffect(sound)
        }
    }

    companion object {
        private const val MAX_SURROUNDING_UTF16 = 512
        private val ANDROID_HOST_CAPS = FfiHostCapabilities(
            supportsComposingSpan = true,
            maxSurroundingGraphemes = 256u,
        )
    }
}
