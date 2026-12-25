import SwiftUI
import UIKit

struct BlockRowView: View {
    @Environment(GraphStore.self) private var store
    let item: VisibleBlockItem
    let isEditing: Bool
    let showIndentGuides: Bool
    let isCompact: Bool
    let isDimCompleted: Bool
    let isHighlighted: Bool

    let onTapToEdit: () -> Void
    let onTextChange: (String) -> Void
    let onEditDate: (TaskDateField) -> Void
    let onToggleTodo: () -> Void
    let onToggleCollapse: () -> Void
    let onReturn: () -> Void
    let onDeleteAtStart: () -> Void
    let onTriggerLink: () -> Void
    let onFocusBlock: () -> Void
    let onAddChild: () -> Void
    let onIndent: () -> Void
    let onOutdent: () -> Void
    let onMoveUp: () -> Void
    let onMoveDown: () -> Void
    let onSetKind: (BlockKind) -> Void
    let onDelete: () -> Void

    @State private var draftText: String = ""
    @State private var feedbackToggle = false

    private var block: BlockNode { item.block }
    private var isDone: Bool { block.kind == .todo && block.isChecked }
    private var verticalPadding: CGFloat {
        if block.kind == .todo { return 0 }
        if block.kind == .heading { return isCompact ? 6 : 8 }
        return isCompact ? 1.5 : 3
    }

    private var headingTopGap: CGFloat {
        guard block.kind == .heading, item.index > 0 else { return 0 }
        return isCompact ? 8 : 12
    }

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            indentGuides
            leadingGutter
            VStack(alignment: .leading, spacing: 4) {
                contentArea
                if let name = block.attachmentName {
                    SharedFilePreview(name: name, path: block.attachmentPath)
                }
            }
            if block.kind == .todo {
                TaskDateMenu(block: block, edit: onEditDate)
                    .padding(.vertical, -11)
                    .padding(.trailing, -12)
            }
            if block.isCollapsed && item.hiddenDescendantCount > 0 {
                Button(action: onToggleCollapse) {
                    Text("\(item.hiddenDescendantCount)")
                        .font(.caption2.weight(.semibold).monospacedDigit())
                        .foregroundStyle(RedesignTheme.accent)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(RedesignTheme.accentTint))
                        .padding(.leading, 6)
                        .padding(.top, 2)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Expand \(item.hiddenDescendantCount) nested blocks")
            }
        }
        .frame(minHeight: block.kind == .todo ? RedesignTheme.minTouchTarget : nil)
        .padding(.top, verticalPadding + headingTopGap)
        .padding(.bottom, verticalPadding)
        .padding(.leading, 14)
        .padding(.trailing, 16)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(isHighlighted ? RedesignTheme.accentTint : Color.clear)
                .padding(.horizontal, 4)
        )
        .contentShape(Rectangle())
        .onAppear {
            draftText = block.text
        }
        .onChange(of: block.text) { _, newValue in
            if draftText != newValue {
                draftText = newValue
            }
        }
        .sensoryFeedback(.impact(flexibility: .soft), trigger: feedbackToggle)
        .contextMenu {
            if block.kind == .todo {
                TaskDateActions(block: block, edit: onEditDate)
                Divider()
            }
            Button("Focus Block", systemImage: "arrow.up.left.and.arrow.down.right", action: onFocusBlock)
            Button("Add Child Block", systemImage: "text.append", action: onAddChild)
            if item.hasChildren {
                Button(
                    block.isCollapsed ? "Expand Children" : "Collapse Children",
                    systemImage: block.isCollapsed ? "chevron.down" : "chevron.right",
                    action: onToggleCollapse
                )
            }
            Divider()
            Button("Indent", systemImage: "increase.indent", action: onIndent)
            Button("Outdent", systemImage: "decrease.indent", action: onOutdent)
            Button("Move Up", systemImage: "arrow.up", action: onMoveUp)
            Button("Move Down", systemImage: "arrow.down", action: onMoveDown)
            Menu("Convert To", systemImage: block.kind.systemImage) {
                ForEach(BlockKind.allCases) { kind in
                    Button {
                        onSetKind(kind)
                    } label: {
                        Label(kind.label, systemImage: block.kind == kind ? "checkmark" : kind.systemImage)
                    }
                }
            }
            Divider()
            if block.webURL != nil {
                Button("Edit Link", systemImage: "link", action: onTapToEdit)
            }
            Button("Copy Text", systemImage: "document.on.document") {
                UIPasteboard.general.string = block.text
            }
            Button("Delete", systemImage: "trash", role: .destructive, action: onDelete)
        }
    }

    @ViewBuilder
    private var indentGuides: some View {
        let depth = RedesignTheme.visualDepth(block.depth)
        if depth > 0 {
            HStack(spacing: 0) {
                ForEach(0..<depth, id: \.self) { _ in
                    ZStack(alignment: .center) {
                        Color.clear.frame(width: RedesignTheme.indentStep)
                        if showIndentGuides {
                            Rectangle()
                                .fill(RedesignTheme.indentGuide)
                                .frame(width: 1)
                        }
                    }
                }
            }
        }
    }

    private var checkboxColor: Color {
        if isDone { return RedesignTheme.accent }
        return block.isOverdue(on: store.currentDay) ? RedesignTheme.danger : RedesignTheme.bullet
    }

    private var gutterWidth: CGFloat { 26 }

    @ViewBuilder
    private var leadingGutter: some View {
        switch block.kind {
        case .todo:
            ZStack {
                RoundedRectangle(cornerRadius: 5, style: .continuous)
                    .fill(isDone ? RedesignTheme.accent : Color.clear)
                    .overlay(
                        RoundedRectangle(cornerRadius: 5, style: .continuous)
                            .strokeBorder(checkboxColor, lineWidth: 1.6)
                    )
                    .frame(width: 19, height: 19)
                if isDone {
                    Image(systemName: "checkmark")
                        .font(.system(size: 11, weight: .bold))
                        .foregroundStyle(RedesignTheme.background)
                }
            }
            .frame(width: gutterWidth, height: 22, alignment: .center)
            .overlay {
                Button {
                    feedbackToggle.toggle()
                    onToggleTodo()
                } label: {
                    Color.clear
                        .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(isDone ? "Mark not done" : "Mark done")
            }
            .padding(.trailing, 4)
        case .heading:
            if item.hasChildren {
                collapseButton
                    .padding(.top, 2)
            }
        case .quote, .code:
            if item.hasChildren {
                collapseButton
            } else {
                Color.clear.frame(width: gutterWidth + 4, height: 22)
            }
        case .bullet:
            if item.hasChildren {
                collapseButton
            } else {
                Circle()
                    .fill(isEditing ? RedesignTheme.accent : RedesignTheme.bullet)
                    .frame(width: isEditing ? 7 : 6, height: isEditing ? 7 : 6)
                    .frame(width: gutterWidth, height: 22, alignment: .center)
                    .overlay {
                        Button(action: onFocusBlock) {
                            Color.clear
                                .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Focus block")
                    }
                    .padding(.trailing, 4)
            }
        }
    }

    private var collapseButton: some View {
        Image(systemName: block.isCollapsed ? "chevron.right" : "chevron.down")
            .font(.system(size: 11, weight: .semibold))
            .foregroundStyle(block.isCollapsed ? RedesignTheme.accent : RedesignTheme.inkSecondary)
            .frame(width: gutterWidth, height: 22, alignment: .center)
            .overlay {
                Button {
                    feedbackToggle.toggle()
                    onToggleCollapse()
                } label: {
                    Color.clear
                        .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(block.isCollapsed ? "Expand children" : "Collapse children")
            }
            .padding(.trailing, 4)
    }

    @ViewBuilder
    private var contentArea: some View {
        Group {
            switch block.kind {
            case .quote:
                HStack(spacing: 10) {
                    RoundedRectangle(cornerRadius: 2)
                        .fill(RedesignTheme.accent.opacity(0.6))
                        .frame(width: 3)
                    textViewOrEditor
                }
                .padding(.vertical, 2)
            case .code:
                textViewOrEditor
                    .padding(.horizontal, 10)
                    .padding(.vertical, 8)
                    .background(
                        RoundedRectangle(cornerRadius: 8, style: .continuous)
                            .fill(RedesignTheme.secondarySurface)
                    )
            default:
                textViewOrEditor
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    @ViewBuilder
    private var textViewOrEditor: some View {
        if isEditing {
            OutlinerTextInput(
                text: Binding(
                    get: { draftText },
                    set: { newValue in
                        draftText = newValue
                        onTextChange(newValue)
                    }
                ),
                isFocused: true,
                font: uiFontForKind,
                textColor: UIColor(textColorForKind),
                placeholder: placeholderForKind,
                onReturn: onReturn,
                onDeleteAtStart: onDeleteAtStart,
                onTriggerLink: onTriggerLink,
                onBeginEditing: onTapToEdit
            )
            .overlay(alignment: .topLeading) {
                if draftText.isEmpty {
                    Text(placeholderForKind)
                        .font(swiftUIFontForKind)
                        .foregroundStyle(RedesignTheme.placeholder)
                        .allowsHitTesting(false)
                }
            }
        } else if let name = block.attachmentName {
            Text(verbatim: name).onTapGesture(perform: onTapToEdit)
        } else if let url = block.webURL, block.kind == .bullet {
            Link(destination: url) {
                Text(verbatim: block.text)
                    .font(swiftUIFontForKind)
                    .foregroundStyle(RedesignTheme.accent)
                    .multilineTextAlignment(.leading)
            }
            .buttonStyle(.plain)
        } else {
            Group {
                if block.text.isEmpty {
                    Text(placeholderForKind)
                        .font(swiftUIFontForKind)
                        .foregroundStyle(RedesignTheme.placeholder)
                        .frame(maxWidth: .infinity, alignment: .leading)
                } else {
                    RichInlineText(
                        block: block,
                        font: swiftUIFontForKind,
                        color: textColorForKind,
                        isStrikethrough: isDone
                    )
                }
            }
            .contentShape(Rectangle())
            .onTapGesture(perform: onTapToEdit)
            .opacity(isDone && isDimCompleted ? 0.65 : 1)
        }
    }

    private var placeholderForKind: String {
        switch block.kind {
        case .todo: "To-do…"
        case .heading: "Heading…"
        case .quote: "Quote…"
        case .code: "Code…"
        case .bullet: "Write a thought…"
        }
    }

    private var swiftUIFontForKind: Font {
        switch block.kind {
        case .heading: .title3.weight(.semibold)
        case .code: .footnote.monospaced()
        case .quote: .body.italic()
        case .bullet, .todo: .body
        }
    }

    private var uiFontForKind: UIFont {
        switch block.kind {
        case .heading:
            let base = UIFont.preferredFont(forTextStyle: .title3)
            let desc = base.fontDescriptor.withSymbolicTraits(.traitBold) ?? base.fontDescriptor
            return UIFont(descriptor: desc, size: 0)
        case .code:
            return UIFont.monospacedSystemFont(ofSize: UIFont.preferredFont(forTextStyle: .footnote).pointSize, weight: .regular)
        case .quote:
            let base = UIFont.preferredFont(forTextStyle: .body)
            let desc = base.fontDescriptor.withSymbolicTraits(.traitItalic) ?? base.fontDescriptor
            return UIFont(descriptor: desc, size: 0)
        case .bullet, .todo:
            return UIFont.preferredFont(forTextStyle: .body)
        }
    }

    private var textColorForKind: Color {
        if isDone { return RedesignTheme.inkSecondary }
        if block.kind == .quote { return RedesignTheme.inkSecondary }
        return RedesignTheme.ink
    }
}

#if DEBUG
#Preview("Block rows") {
    let store = GraphStore()
    let blocks = store.ensureDailyNote(for: .now).blocks
    let items = store.visibleBlocks(in: blocks)
    ScrollView {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(items.prefix(8)) { item in
                BlockRowView(
                    item: item,
                    isEditing: false,
                    showIndentGuides: true,
                    isCompact: false,
                    isDimCompleted: true,
                    isHighlighted: false,
                    onTapToEdit: {},
                    onTextChange: { _ in },
                    onEditDate: { _ in },
                    onToggleTodo: {},
                    onToggleCollapse: {},
                    onReturn: {},
                    onDeleteAtStart: {},
                    onTriggerLink: {},
                    onFocusBlock: {},
                    onAddChild: {},
                    onIndent: {},
                    onOutdent: {},
                    onMoveUp: {},
                    onMoveDown: {},
                    onSetKind: { _ in },
                    onDelete: {}
                )
            }
        }
    }
    .background(RedesignTheme.background)
    .environment(store)
}
#endif
