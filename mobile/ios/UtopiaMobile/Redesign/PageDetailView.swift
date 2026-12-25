import SwiftUI

struct PageDetailView: View {
    @Environment(GraphStore.self) private var store
    let pageID: String
    var highlightBlockID: UUID?
    @Binding var editingBlockID: UUID?
    let onNavigate: (RedesignRoute) -> Void

    private var page: PageDocument? { store.page(id: pageID) }

    var body: some View {
        if let page {
            OutlineEditorList(
                pageID: page.id,
                blocks: page.blocks,
                highlightBlockID: highlightBlockID,
                emptyMessage: "Nothing on this page yet.",
                addPlaceholder: "Add a block…",
                editingBlockID: $editingBlockID,
                onOpenPageTitle: { title in
                    let target = store.openOrCreatePage(titled: title)
                    onNavigate(.page(target.id))
                },
                onFocusBlock: { blockID in
                    onNavigate(.focusBlock(pageID: page.id, blockID: blockID))
                },
                onAddBlock: {
                    store.appendBlock(to: page.id)
                },
                header: {
                    VStack(alignment: .leading, spacing: 8) {
                        if !page.aliases.isEmpty {
                            Text("Also known as \(page.aliases.joined(separator: ", "))")
                                .font(.caption)
                                .foregroundStyle(RedesignTheme.inkSecondary)
                                .padding(.horizontal, 16)
                        }
                        if !page.properties.isEmpty {
                            ScrollView(.horizontal) {
                                HStack(spacing: 8) {
                                    ForEach(page.properties) { prop in
                                        HStack(spacing: 4) {
                                            Text(prop.key)
                                                .font(.caption.weight(.medium))
                                                .foregroundStyle(RedesignTheme.inkSecondary)
                                            Text(prop.value)
                                                .font(.caption.weight(.semibold))
                                                .foregroundStyle(RedesignTheme.ink)
                                        }
                                        .padding(.horizontal, 10)
                                        .padding(.vertical, 6)
                                        .background(
                                            Capsule().fill(RedesignTheme.secondarySurface)
                                        )
                                    }
                                }
                                .padding(.horizontal, 16)
                            }
                            .scrollIndicators(.hidden)
                        }
                    }
                    .padding(.vertical, page.properties.isEmpty && page.aliases.isEmpty ? 0 : 8)
                },
                footer: {
                    LinkedReferencesSection(
                        pageID: page.id,
                        onOpenHit: { srcPageID, blockID in
                            editingBlockID = nil
                            onNavigate(.page(srcPageID, highlightBlockID: blockID))
                        }
                    )
                }
            )
            .background(RedesignTheme.background)
            .navigationTitle(page.title)
            .toolbarTitleDisplayMode(.inlineLarge)
            .toolbar(editingBlockID == nil ? .visible : .hidden, for: .tabBar)
            .toolbar {
                if !page.isDailyNote {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button {
                            withAnimation(.spring) {
                                store.togglePin(pageID: page.id)
                            }
                        } label: {
                            Label(
                                page.isPinned ? "Unpin Page" : "Pin Page",
                                systemImage: page.isPinned ? "pin.fill" : "pin"
                            )
                        }
                    }
                }
            }
            .onAppear {
                store.recordVisit(page.id)
            }
        } else {
            ContentUnavailableView(
                "Page Not Found",
                systemImage: "text.document",
                description: Text("This page is no longer in your graph.")
            )
        }
    }
}

struct BlockFocusView: View {
    @Environment(GraphStore.self) private var store
    let pageID: String
    let blockID: UUID
    @Binding var editingBlockID: UUID?
    let onNavigate: (RedesignRoute) -> Void

    private var page: PageDocument? { store.page(id: pageID) }
    private var subtree: (root: BlockNode, children: [BlockNode])? {
        store.subtree(in: pageID, of: blockID)
    }
    private var ancestors: [BlockNode] {
        store.ancestors(in: pageID, of: blockID)
    }

    var body: some View {
        if let page, let subtree {
            let baseDepth = subtree.root.depth + 1
            let rebased = subtree.children.map { node -> BlockNode in
                var copy = node
                copy.depth = max(0, node.depth - baseDepth)
                return copy
            }
            OutlineEditorList(
                pageID: page.id,
                blocks: rebased,
                highlightBlockID: nil,
                emptyMessage: "No nested blocks yet.",
                addPlaceholder: "Add a nested block…",
                editingBlockID: $editingBlockID,
                onOpenPageTitle: { title in
                    let target = store.openOrCreatePage(titled: title)
                    onNavigate(.page(target.id))
                },
                onFocusBlock: { childID in
                    onNavigate(.focusBlock(pageID: page.id, blockID: childID))
                },
                onAddBlock: {
                    store.appendChild(to: page.id, parentID: blockID)
                },
                header: {
                    VStack(alignment: .leading, spacing: 8) {
                        ScrollView(.horizontal) {
                            HStack(spacing: 4) {
                                Button(page.title) {
                                    onNavigate(.page(page.id))
                                }
                                .font(.caption.weight(.medium))
                                .foregroundStyle(RedesignTheme.accent)
                                ForEach(ancestors) { ancestor in
                                    Image(systemName: "chevron.right")
                                        .font(.caption2)
                                        .foregroundStyle(RedesignTheme.inkTertiary)
                                    Button(store.plainText(ancestor.text)) {
                                        onNavigate(.focusBlock(pageID: page.id, blockID: ancestor.id))
                                    }
                                    .font(.caption)
                                    .foregroundStyle(RedesignTheme.inkSecondary)
                                    .lineLimit(1)
                                }
                            }
                            .padding(.horizontal, 16)
                        }
                        .scrollIndicators(.hidden)

                        RichInlineText(
                            block: subtree.root,
                            font: .title3.weight(.semibold),
                            color: subtree.root.isChecked ? RedesignTheme.inkSecondary : RedesignTheme.ink,
                            isStrikethrough: subtree.root.isChecked
                        )
                        .padding(.horizontal, 16)
                        Divider()
                            .padding(.horizontal, 16)
                    }
                    .padding(.top, 8)
                },
                footer: { EmptyView() }
            )
            .background(RedesignTheme.background)
            .navigationTitle("Focus")
            .toolbarTitleDisplayMode(.inline)
            .toolbar(editingBlockID == nil ? .visible : .hidden, for: .tabBar)
        } else {
            ContentUnavailableView(
                "Block Removed",
                systemImage: "text.badge.minus",
                description: Text("This block is no longer in your graph.")
            )
        }
    }
}

struct LinkedReferencesSection: View {
    @Environment(GraphStore.self) private var store
    let pageID: String
    let onOpenHit: (String, UUID) -> Void

    private var groups: [LinkedRefGroup] {
        store.backlinks(for: pageID)
    }

    private var totalCount: Int {
        groups.reduce(0) { $0 + $1.hits.count }
    }

    var body: some View {
        if !groups.isEmpty {
            VStack(alignment: .leading, spacing: 12) {
                Divider()
                    .padding(.horizontal, 16)
                    .padding(.top, 16)

                HStack {
                    Label("Linked References", systemImage: "link")
                        .font(.footnote.weight(.semibold))
                        .foregroundStyle(RedesignTheme.inkSecondary)
                    Spacer()
                    Text("\(totalCount)")
                        .font(.caption.weight(.semibold).monospacedDigit())
                        .foregroundStyle(RedesignTheme.inkSecondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 2)
                        .background(Capsule().fill(RedesignTheme.secondarySurface))
                }
                .padding(.horizontal, 16)

                ForEach(groups) { group in
                    VStack(alignment: .leading, spacing: 6) {
                        Button {
                            if let first = group.hits.first {
                                onOpenHit(group.sourcePageID, first.blockID)
                            }
                        } label: {
                            HStack {
                                Image(systemName: group.sourceDateISO != nil ? "calendar" : "text.document")
                                    .font(.caption)
                                    .foregroundStyle(RedesignTheme.accent)
                                Text(group.sourcePageTitle)
                                    .font(.subheadline.weight(.semibold))
                                    .foregroundStyle(RedesignTheme.ink)
                                Spacer()
                                Image(systemName: "chevron.right")
                                    .font(.caption2.weight(.semibold))
                                    .foregroundStyle(RedesignTheme.inkTertiary)
                            }
                        }
                        .buttonStyle(.plain)

                        ForEach(group.hits) { hit in
                            Button {
                                onOpenHit(hit.sourcePageID, hit.blockID)
                            } label: {
                                HStack(alignment: .top, spacing: 8) {
                                    Image(systemName: hit.block.kind == .todo ? (hit.block.isChecked ? "checkmark.square.fill" : "square") : "circle.fill")
                                        .font(hit.block.kind == .todo ? .caption : .system(size: 5))
                                        .foregroundStyle(hit.block.isChecked ? RedesignTheme.accent : RedesignTheme.bullet)
                                        .padding(.top, hit.block.kind == .todo ? 3 : 8)
                                    RichInlineText(
                                        block: hit.block,
                                        font: .subheadline,
                                        color: hit.block.isChecked ? RedesignTheme.inkSecondary : RedesignTheme.ink,
                                        isStrikethrough: hit.block.isChecked,
                                        lineLimit: 3
                                    )
                                }
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.vertical, 4)
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(12)
                    .background(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .fill(RedesignTheme.secondarySurface)
                    )
                    .padding(.horizontal, 16)
                }
            }
            .padding(.bottom, 16)
        }
    }
}

#if DEBUG
#Preview("Page detail") {
    @Previewable @State var editing: UUID?
    NavigationStack {
        PageDetailView(pageID: "page-atlas", editingBlockID: $editing) { _ in }
    }
    .environment(GraphStore())
}

#Preview("Page detail · Dark") {
    @Previewable @State var editing: UUID?
    NavigationStack {
        PageDetailView(pageID: "page-relay", editingBlockID: $editing) { _ in }
    }
    .environment(GraphStore())
    .preferredColorScheme(.dark)
}
#endif
