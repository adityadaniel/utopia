import SwiftUI

struct EditorAccessoryBar: View {
    let canOutdent: Bool
    let canIndent: Bool
    let canMoveUp: Bool
    let canMoveDown: Bool
    let currentKind: BlockKind
    let suggestions: [LinkSuggestion]
    let onOutdent: () -> Void
    let onIndent: () -> Void
    let onMoveUp: () -> Void
    let onMoveDown: () -> Void
    let onSelectKind: (BlockKind) -> Void
    let onLink: () -> Void
    let onDate: () -> Void
    let onDeadline: () -> Void
    let onAcceptSuggestion: (LinkSuggestion) -> Void
    let onDismissKeyboard: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            if !suggestions.isEmpty {
                ScrollView(.horizontal) {
                    HStack(spacing: 8) {
                        ForEach(suggestions) { chip in
                            Button {
                                onAcceptSuggestion(chip)
                            } label: {
                                Label {
                                    Text("Link \(Text(chip.displayTitle).fontWeight(.semibold))")
                                } icon: {
                                    Image(systemName: chip.isDate ? "calendar" : "link")
                                        .foregroundStyle(RedesignTheme.accent)
                                }
                                .font(.subheadline)
                                .foregroundStyle(RedesignTheme.ink)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(
                                    Capsule()
                                        .fill(RedesignTheme.secondarySurface)
                                        .overlay(
                                            Capsule()
                                                .strokeBorder(RedesignTheme.separator, lineWidth: 0.5)
                                        )
                                )
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Link \(chip.displayTitle)")
                        }
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 6)
                }
                .scrollIndicators(.hidden)
                .background(.regularMaterial)
                .transition(.move(edge: .bottom).combined(with: .opacity))
            }

            Divider()

            ScrollView(.horizontal) {
                HStack(spacing: 2) {
                    toolButton("Outdent", systemImage: "decrease.indent", enabled: canOutdent, action: onOutdent)
                    toolButton("Indent", systemImage: "increase.indent", enabled: canIndent, action: onIndent)

                    Divider()
                        .frame(height: 20)
                        .padding(.horizontal, 4)

                    Menu {
                        ForEach(BlockKind.allCases) { kind in
                            Button {
                                onSelectKind(kind)
                            } label: {
                                Label(
                                    kind.label,
                                    systemImage: currentKind == kind ? "checkmark" : kind.systemImage
                                )
                            }
                        }
                    } label: {
                        Image(systemName: currentKind.systemImage)
                            .font(.body)
                            .foregroundStyle(currentKind == .todo ? RedesignTheme.accent : RedesignTheme.ink)
                            .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                            .background(
                                RoundedRectangle(cornerRadius: 10, style: .continuous)
                                    .fill(currentKind == .todo ? RedesignTheme.accentTint : Color.clear)
                            )
                            .contentShape(Rectangle())
                    }
                    .accessibilityLabel("Block type: \(currentKind.label)")

                    toolButton("Link page", systemImage: "link", enabled: true, action: onLink)
                    if currentKind == .todo {
                        toolButton("Schedule", systemImage: "calendar", enabled: true, action: onDate)
                        toolButton("Deadline", systemImage: "flag", enabled: true, action: onDeadline)
                    } else {
                        toolButton("Insert date", systemImage: "calendar", enabled: true, action: onDate)
                    }

                    Divider()
                        .frame(height: 20)
                        .padding(.horizontal, 4)

                    toolButton("Move Up", systemImage: "arrow.up", enabled: canMoveUp, action: onMoveUp)
                    toolButton("Move Down", systemImage: "arrow.down", enabled: canMoveDown, action: onMoveDown)
                }
                .padding(.horizontal, 8)
            }
            .scrollIndicators(.hidden)
            .safeAreaInset(edge: .trailing, spacing: 0) {
                Button(action: onDismissKeyboard) {
                    Image(systemName: "keyboard.chevron.compact.down")
                        .font(.body.weight(.medium))
                        .foregroundStyle(RedesignTheme.ink)
                        .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                        .background(.bar)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Done editing")
            }
            .frame(height: 50)
            .background(.bar)
        }
        .animation(.spring(duration: 0.25, bounce: 0.15), value: suggestions)
    }

    private func toolButton(
        _ label: String,
        systemImage: String,
        enabled: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            Image(systemName: systemImage)
                .font(.body)
                .foregroundStyle(enabled ? RedesignTheme.ink : RedesignTheme.inkTertiary)
                .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .accessibilityLabel(label)
    }
}

#if DEBUG
#Preview("Accessory bar") {
    VStack {
        Spacer()
        EditorAccessoryBar(
            canOutdent: true,
            canIndent: true,
            canMoveUp: true,
            canMoveDown: false,
            currentKind: .todo,
            suggestions: [
                LinkSuggestion(id: "1", displayTitle: "Dana", matchedText: "dana"),
                LinkSuggestion(id: "2", displayTitle: "Dec 25th, 2026", matchedText: "tomorrow", date: DateHelper.addingDays(1)),
            ],
            onOutdent: {},
            onIndent: {},
            onMoveUp: {},
            onMoveDown: {},
            onSelectKind: { _ in },
            onLink: {},
            onDate: {},
            onDeadline: {},
            onAcceptSuggestion: { _ in },
            onDismissKeyboard: {}
        )
    }
}
#endif
