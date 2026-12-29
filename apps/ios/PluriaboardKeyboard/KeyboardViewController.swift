import SwiftUI
import UIKit

/// iOS Custom Keyboard Extension controller backed by Pluriaboard's Rust core over UniFFI.
///
/// Declares `supportsComposingSpan: false` so the Rust `GraphemeTextBuffer` automatically
/// emits minimal common-grapheme-prefix `deleteBackward()` + `insertText()` diffs for
/// UITextDocumentProxy without any Swift-side string diffing or Unicode segmentation.
public final class KeyboardViewController: UIInputViewController {

    private let session = PluriaboardSession()
    private let surfaceModel = KeyboardSurfaceModel()
    private var cachedLayoutRevision: UInt64 = 0
    private var isApplyingEngineOps = false
    private var lastExpectedBeforeInput: String? = nil
    private let hapticGenerator = UIImpactFeedbackGenerator(style: .light)

    public override func viewDidLoad() {
        super.viewDidLoad()

        let initialLayout = session.activeLayout()
        cachedLayoutRevision = initialLayout.revision
        surfaceModel.layout = initialLayout
        surfaceModel.uiState = session.uiState()

        let rootView = KeyboardSurfaceView(
            model: surfaceModel,
            needsInputModeSwitchKey: needsInputModeSwitchKey,
            onEvent: { [weak self] event in
                self?.dispatchAndApply(event)
            }
        )

        let hosting = UIHostingController(rootView: rootView)
        hosting.view.translatesAutoresizingMaskIntoConstraints = false
        hosting.view.backgroundColor = .clear

        addChild(hosting)
        view.addSubview(hosting.view)
        NSLayoutConstraint.activate([
            hosting.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            hosting.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            hosting.view.topAnchor.constraint(equalTo: view.topAnchor),
            hosting.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        hosting.didMove(toParent: self)
    }

    public override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        hapticGenerator.prepare()
        syncFocusIn()
    }

    public override func viewWillDisappear(_ animated: Bool) {
        dispatchAndApply(.focusOut)
        super.viewWillDisappear(animated)
    }

    public override func textDidChange(_ textInput: UITextInput?) {
        super.textDidChange(textInput)
        if isApplyingEngineOps {
            return
        }
        let currentBefore = textDocumentProxy.documentContextBeforeInput ?? ""
        let currentSelected = textDocumentProxy.selectedText ?? ""
        if let expected = lastExpectedBeforeInput,
           currentBefore == expected,
           currentSelected.isEmpty {
            return
        }
        lastExpectedBeforeInput = nil
        let context = buildInputContext()
        let surrounding = context.privacy == .password
            ? FfiSurroundingSnapshot(beforeCursor: "", selected: "", afterCursor: "")
            : readSurroundingSnapshot()
        dispatchAndApply(.surroundingChanged(surrounding: surrounding))
    }

    private func syncFocusIn() {
        let context = buildInputContext()
        let surrounding = context.privacy == .password
            ? FfiSurroundingSnapshot(beforeCursor: "", selected: "", afterCursor: "")
            : readSurroundingSnapshot()
        dispatchAndApply(.focusIn(context: context, surrounding: surrounding))
    }

    private func dispatchAndApply(_ event: FfiSessionEvent) {
        let effect = session.dispatch(event: event)
        applyEngineEffect(effect)
    }

    private func applyEngineEffect(_ effect: FfiEngineEffect) {
        if !effect.textOps.isEmpty {
            isApplyingEngineOps = true
            defer { isApplyingEngineOps = false }
            for op in effect.textOps {
                applyTextOp(op)
            }
            lastExpectedBeforeInput = textDocumentProxy.documentContextBeforeInput ?? ""
        }

        if effect.uiState.layoutRevision != cachedLayoutRevision {
            let layout = session.activeLayout()
            cachedLayoutRevision = layout.revision
            surfaceModel.layout = layout
        }
        surfaceModel.uiState = effect.uiState
        if let candidates = effect.candidates {
            surfaceModel.candidates = candidates
        }

        if effect.feedback.haptic != .none {
            hapticGenerator.impactOccurred()
        }

        for action in effect.hostActions {
            switch action {
            case .dismissKeyboard:
                dismissKeyboard()
            case .requestNextInputMethod:
                if needsInputModeSwitchKey {
                    advanceToNextInputMode()
                }
            }
        }
    }

    private func applyTextOp(_ op: FfiTextOp) {
        switch op {
        case let .commitText(text, _):
            textDocumentProxy.insertText(text)
        case let .setComposingText(text, _, _):
            // Never emitted when supportsComposingSpan == false; handled defensively.
            textDocumentProxy.insertText(text)
        case .finishComposing:
            break
        case let .deleteSurrounding(beforeGraphemes, _, afterGraphemes, _):
            for _ in 0..<beforeGraphemes {
                textDocumentProxy.deleteBackward()
            }
            if afterGraphemes > 0 {
                textDocumentProxy.adjustTextPosition(byCharacterOffset: Int(afterGraphemes))
                for _ in 0..<afterGraphemes {
                    textDocumentProxy.deleteBackward()
                }
            }
        case .sendDeleteKey:
            textDocumentProxy.deleteBackward()
        case let .moveCursorGraphemes(_, deltaUtf16):
            textDocumentProxy.adjustTextPosition(byCharacterOffset: Int(deltaUtf16))
        case .performEditorAction:
            textDocumentProxy.insertText("\n")
        }
    }

    private func readSurroundingSnapshot() -> FfiSurroundingSnapshot {
        let before = textDocumentProxy.documentContextBeforeInput ?? ""
        let selected = textDocumentProxy.selectedText ?? ""
        let after = textDocumentProxy.documentContextAfterInput ?? ""
        return FfiSurroundingSnapshot(
            beforeCursor: before,
            selected: selected,
            afterCursor: after
        )
    }

    private func buildInputContext() -> FfiInputContext {
        let isPassword = textDocumentProxy.isSecureTextEntry ?? false
        let fieldType: FfiInputFieldType
        if isPassword {
            fieldType = .password
        } else {
            switch textDocumentProxy.keyboardType ?? .default {
            case .emailAddress:
                fieldType = .email
            case .URL:
                fieldType = .uri
            case .numberPad, .decimalPad, .numbersAndPunctuation:
                fieldType = .number
            case .phonePad:
                fieldType = .phone
            case .webSearch:
                fieldType = .search
            default:
                fieldType = .text
            }
        }

        let enterAction: FfiEditorAction
        switch textDocumentProxy.returnKeyType ?? .default {
        case .done:
            enterAction = .done
        case .go:
            enterAction = .go
        case .search, .google, .yahoo:
            enterAction = .search
        case .send:
            enterAction = .send
        case .next:
            enterAction = .next
        default:
            enterAction = .newline
        }

        let autoCap: FfiAutoCapMode
        switch textDocumentProxy.autocapitalizationType ?? .sentences {
        case .none:
            autoCap = .none
        case .words:
            autoCap = .words
        case .allCharacters:
            autoCap = .characters
        case .sentences:
            autoCap = .sentences
        @unknown default:
            autoCap = .sentences
        }

        return FfiInputContext(
            fieldType: fieldType,
            enterAction: enterAction,
            autoCapitalize: autoCap,
            privacy: isPassword ? .password : .standard,
            hostCaps: FfiHostCapabilities(
                supportsComposingSpan: false,
                maxSurroundingGraphemes: 256
            )
        )
    }
}
