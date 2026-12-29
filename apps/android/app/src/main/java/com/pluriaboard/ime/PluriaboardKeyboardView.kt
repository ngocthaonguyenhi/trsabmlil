package com.pluriaboard.ime

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.SystemClock
import android.util.TypedValue
import android.view.Gravity
import android.view.ViewGroup
import android.widget.Button
import android.widget.LinearLayout
import android.widget.PopupMenu
import uniffi.pluriaboard_ffi.FfiCandidate
import uniffi.pluriaboard_ffi.FfiEditorAction
import uniffi.pluriaboard_ffi.FfiKeyAction
import uniffi.pluriaboard_ffi.FfiKeyBehaviorKind
import uniffi.pluriaboard_ffi.FfiKeySpec
import uniffi.pluriaboard_ffi.FfiKeyVisualRole
import uniffi.pluriaboard_ffi.FfiKeyboardLayer
import uniffi.pluriaboard_ffi.FfiKeyboardLayout
import uniffi.pluriaboard_ffi.FfiSessionEvent
import uniffi.pluriaboard_ffi.FfiShiftState
import uniffi.pluriaboard_ffi.FfiUiStateSnapshot

/**
 * Low-latency native Android keyboard surface driven strictly by Rust [FfiKeyboardLayout]
 * and [FfiUiStateSnapshot] state. Zero business logic or text mutation happens in Kotlin.
 */
class PluriaboardKeyboardView(
    context: Context,
    private val onEvent: (FfiSessionEvent) -> Unit,
) : LinearLayout(context) {

    private val candidateStrip = LinearLayout(context).apply {
        orientation = HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(8), dp(4), dp(8), dp(4))
    }

    private val rowsContainer = LinearLayout(context).apply {
        orientation = VERTICAL
        setPadding(dp(4), dp(4), dp(4), dp(6))
    }

    private var layout: FfiKeyboardLayout? = null
    private var uiState: FfiUiStateSnapshot? = null
    private var renderedLayer: FfiKeyboardLayer? = null
    private val keyButtons = mutableListOf<Pair<FfiKeySpec, Button>>()
    private var lastShiftTapElapsedMs: Long = 0L

    init {
        orientation = VERTICAL
        setBackgroundColor(Color.parseColor("#181A20"))
        addView(
            candidateStrip,
            LayoutParams(LayoutParams.MATCH_PARENT, dp(36)),
        )
        addView(
            rowsContainer,
            LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT),
        )
    }

    fun bindLayout(newLayout: FfiKeyboardLayout) {
        layout = newLayout
        renderedLayer = null
        rebuildLayerIfNeeded()
    }

    fun applyUiState(state: FfiUiStateSnapshot, candidates: List<FfiCandidate>?) {
        uiState = state
        rebuildLayerIfNeeded()
        updateKeyLabels(state)
        if (candidates != null) {
            renderCandidates(candidates)
        }
    }

    private fun rebuildLayerIfNeeded() {
        val currentLayout = layout ?: return
        val targetLayer = uiState?.activeLayer ?: FfiKeyboardLayer.ALPHABETIC
        if (renderedLayer == targetLayer) {
            return
        }
        renderedLayer = targetLayer
        rowsContainer.removeAllViews()
        keyButtons.clear()

        val layerSpec = currentLayout.layers.firstOrNull { it.layer == targetLayer } ?: return

        for (rowSpec in layerSpec.rows) {
            val rowView = LinearLayout(context).apply {
                orientation = HORIZONTAL
                gravity = Gravity.CENTER
            }
            val rowParams = LayoutParams(LayoutParams.MATCH_PARENT, dp(48)).apply {
                bottomMargin = dp(6)
            }

            for (keySpec in rowSpec.keys) {
                val button = createKeyButton(keySpec)
                val keyParams = LayoutParams(0, LayoutParams.MATCH_PARENT, keySpec.widthMilli.toFloat()).apply {
                    marginStart = dp(2)
                    marginEnd = dp(2)
                }
                rowView.addView(button, keyParams)
                keyButtons.add(keySpec to button)
            }
            rowsContainer.addView(rowView, rowParams)
        }
    }

    private fun createKeyButton(spec: FfiKeySpec): Button {
        val bgColor = when (spec.role) {
            FfiKeyVisualRole.CHARACTER -> Color.parseColor("#2B2F3A")
            FfiKeyVisualRole.MODIFIER -> Color.parseColor("#22252E")
            FfiKeyVisualRole.ACTION -> Color.parseColor("#3B82F6")
            FfiKeyVisualRole.SPACEBAR -> Color.parseColor("#2B2F3A")
        }

        val background = GradientDrawable().apply {
            cornerRadius = dp(6).toFloat()
            setColor(bgColor)
        }

        return Button(context).apply {
            isAllCaps = false
            text = spec.label
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 16f)
            setPadding(0, 0, 0, 0)
            minWidth = 0
            minimumWidth = 0
            this.background = background

            setOnClickListener {
                if (spec.behaviorKind is FfiKeyBehaviorKind.Shift) {
                    val now = SystemClock.elapsedRealtime()
                    val action = if (now - lastShiftTapElapsedMs <= DOUBLE_TAP_WINDOW_MS) {
                        lastShiftTapElapsedMs = 0L
                        FfiKeyAction.ShiftDoubleTap
                    } else {
                        lastShiftTapElapsedMs = now
                        FfiKeyAction.ShiftTap
                    }
                    onEvent(FfiSessionEvent.KeyPress(action = action, isRepeat = false))
                } else {
                    onEvent(
                        FfiSessionEvent.KeyPress(
                            action = FfiKeyAction.LayoutKey(id = spec.id),
                            isRepeat = false,
                        ),
                    )
                }
            }

            if (spec.behaviorKind is FfiKeyBehaviorKind.NextInputMethod) {
                setOnLongClickListener {
                    onEvent(
                        FfiSessionEvent.KeyPress(
                            action = FfiKeyAction.NextInputMethod,
                            isRepeat = false,
                        ),
                    )
                    true
                }
            } else if (spec.longPressAlts.isNotEmpty()) {
                setOnLongClickListener { anchor ->
                    val popup = PopupMenu(context, anchor)
                    for (alt in spec.longPressAlts) {
                        popup.menu.add(alt).setOnMenuItemClickListener {
                            onEvent(FfiSessionEvent.CommitAlternate(text = alt))
                            true
                        }
                    }
                    popup.show()
                    true
                }
            }
        }
    }

    private fun updateKeyLabels(state: FfiUiStateSnapshot) {
        val shifted = state.shiftState != FfiShiftState.OFF
        for ((spec, button) in keyButtons) {
            button.text = when (spec.behaviorKind) {
                FfiKeyBehaviorKind.Shift -> when (state.shiftState) {
                    FfiShiftState.OFF -> "⇧"
                    FfiShiftState.ONE_SHOT -> "⬆"
                    FfiShiftState.CAPS_LOCK -> "⇪"
                }
                FfiKeyBehaviorKind.Enter -> when (state.enterAction) {
                    FfiEditorAction.NEWLINE -> "↵"
                    FfiEditorAction.DONE -> "Done"
                    FfiEditorAction.GO -> "Go"
                    FfiEditorAction.SEARCH -> "Search"
                    FfiEditorAction.SEND -> "Send"
                    FfiEditorAction.NEXT -> "Next"
                    FfiEditorAction.PREVIOUS -> "Prev"
                }
                FfiKeyBehaviorKind.Space -> state.activeImeDisplayName
                else -> if (shifted && spec.shiftedLabel != null) spec.shiftedLabel!! else spec.label
            }
        }
    }

    private fun renderCandidates(candidates: List<FfiCandidate>) {
        candidateStrip.removeAllViews()
        candidates.forEachIndexed { index, candidate ->
            val chip = Button(context).apply {
                isAllCaps = false
                text = candidate.text
                setTextColor(Color.WHITE)
                setBackgroundColor(Color.TRANSPARENT)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
                setOnClickListener {
                    onEvent(FfiSessionEvent.SelectCandidate(index = index.toUInt()))
                }
            }
            candidateStrip.addView(
                chip,
                LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT),
            )
        }
    }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()

    companion object {
        private const val DOUBLE_TAP_WINDOW_MS = 350L
    }
}
