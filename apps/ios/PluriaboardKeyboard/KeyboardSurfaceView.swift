import SwiftUI

final class KeyboardSurfaceModel: ObservableObject {
    @Published var layout: FfiKeyboardLayout?
    @Published var uiState: FfiUiStateSnapshot?
    @Published var candidates: [FfiCandidate] = []
}

struct KeyboardSurfaceView: View {
    @ObservedObject var model: KeyboardSurfaceModel
    let needsInputModeSwitchKey: Bool
    let onEvent: (FfiSessionEvent) -> Void

    @State private var lastShiftTapDate: Date = .distantPast

    var body: some View {
        VStack(spacing: 6) {
            if !model.candidates.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(Array(model.candidates.enumerated()), id: \.offset) { idx, cand in
                            Button(cand.text) {
                                onEvent(.selectCandidate(index: UInt32(idx)))
                            }
                            .font(.system(size: 15, weight: .medium))
                            .foregroundColor(.white)
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(Color(white: 0.22))
                            .cornerRadius(6)
                        }
                    }
                    .padding(.horizontal, 8)
                }
                .frame(height: 36)
            }

            if let layerSpec = activeLayerSpec {
                VStack(spacing: 6) {
                    ForEach(Array(layerSpec.rows.enumerated()), id: \.offset) { _, row in
                        GeometryReader { geo in
                            let totalWeight = max(
                                1,
                                row.keys.reduce(0) { $0 + Int($1.widthMilli) }
                            )
                            let spacing: CGFloat = 4
                            let usableWidth = max(
                                0,
                                geo.size.width - spacing * CGFloat(max(0, row.keys.count - 1))
                            )

                            HStack(spacing: spacing) {
                                ForEach(row.keys, id: \.id) { spec in
                                    let width = usableWidth * CGFloat(spec.widthMilli) / CGFloat(totalWeight)
                                    keyCapView(spec: spec)
                                        .frame(width: width, height: 44)
                                }
                            }
                        }
                        .frame(height: 44)
                    }
                }
                .padding(.horizontal, 4)
                .padding(.bottom, 6)
            }
        }
        .padding(.top, 6)
        .background(Color(red: 0.09, green: 0.10, blue: 0.13))
    }

    private var activeLayerSpec: FfiLayerSpec? {
        let targetLayer = model.uiState?.activeLayer ?? .alphabetic
        return model.layout?.layers.first { $0.layer == targetLayer }
    }

    @ViewBuilder
    private func keyCapView(spec: FfiKeySpec) -> some View {
        let label = resolvedLabel(for: spec)
        let bg = backgroundColor(for: spec.role)

        if case .nextInputMethod = spec.behaviorKind, needsInputModeSwitchKey {
            Button(action: { handleTap(spec) }) {
                Text(label)
                    .font(.system(size: 16, weight: .regular))
                    .foregroundColor(.white)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(bg)
                    .cornerRadius(6)
            }
            .buttonStyle(.plain)
            .contextMenu {
                Button("Next System Keyboard") {
                    onEvent(.keyPress(action: .nextInputMethod, isRepeat: false))
                }
            }
        } else if spec.longPressAlts.isEmpty {
            Button(action: { handleTap(spec) }) {
                Text(label)
                    .font(.system(size: 16, weight: .regular))
                    .foregroundColor(.white)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(bg)
                    .cornerRadius(6)
            }
            .buttonStyle(.plain)
        } else {
            Button(action: { handleTap(spec) }) {
                Text(label)
                    .font(.system(size: 16, weight: .regular))
                    .foregroundColor(.white)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(bg)
                    .cornerRadius(6)
            }
            .buttonStyle(.plain)
            .contextMenu {
                ForEach(spec.longPressAlts, id: \.self) { alt in
                    Button(alt) {
                        onEvent(.commitAlternate(text: alt))
                    }
                }
            }
        }
    }

    private func handleTap(_ spec: FfiKeySpec) {
        if case .shift = spec.behaviorKind {
            let now = Date()
            if now.timeIntervalSince(lastShiftTapDate) <= 0.35 {
                lastShiftTapDate = .distantPast
                onEvent(.keyPress(action: .shiftDoubleTap, isRepeat: false))
            } else {
                lastShiftTapDate = now
                onEvent(.keyPress(action: .shiftTap, isRepeat: false))
            }
            return
        }
        onEvent(.keyPress(action: .layoutKey(id: spec.id), isRepeat: false))
    }

    private func resolvedLabel(for spec: FfiKeySpec) -> String {
        guard let state = model.uiState else { return spec.label }
        switch spec.behaviorKind {
        case .shift:
            switch state.shiftState {
            case .off: return "⇧"
            case .oneShot: return "⬆"
            case .capsLock: return "⇪"
            }
        case .enter:
            switch state.enterAction {
            case .newline: return "↵"
            case .done: return "Done"
            case .go: return "Go"
            case .search: return "Search"
            case .send: return "Send"
            case .next: return "Next"
            case .previous: return "Prev"
            }
        case .space:
            return state.activeImeDisplayName
        default:
            if state.shiftState != .off, let shifted = spec.shiftedLabel {
                return shifted
            }
            return spec.label
        }
    }

    private func backgroundColor(for role: FfiKeyVisualRole) -> Color {
        switch role {
        case .character, .spacebar:
            return Color(red: 0.17, green: 0.18, blue: 0.23)
        case .modifier:
            return Color(red: 0.13, green: 0.15, blue: 0.18)
        case .action:
            return Color(red: 0.23, green: 0.51, blue: 0.96)
        }
    }
}
