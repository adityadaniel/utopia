import SwiftUI

extension PageView {
    func subtree(of id: String) -> (block: BlockView, children: [BlockView])? {
        guard let at = blocks.firstIndex(where: { $0.id == id }) else { return nil }
        let block = blocks[at]
        var children: [BlockView] = []
        for next in blocks[(at + 1)...] {
            guard next.depth > block.depth else { break }
            children.append(next)
        }
        return (block, children)
    }
}

struct OutlineRow: View {
    @Environment(AppModel.self) private var model
    let block: BlockView
    let depth: Int
    let openBlock: (BlockView) -> Void

    @ScaledMetric(relativeTo: .body) private var bodySize: CGFloat = 16
    @ScaledMetric(relativeTo: .body) private var childSize: CGFloat = 15
    @ScaledMetric(relativeTo: .body) private var lineHeight: CGFloat = 22
    @ScaledMetric(relativeTo: .body) private var blockRowPadding: CGFloat = 2
    @ScaledMetric(relativeTo: .body) private var todoLineHeight: CGFloat = 44

    private var isTop: Bool { depth == 0 }
    private var done: Bool { block.kind == "todo" && block.checked }

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            Color.clear.frame(width: CGFloat(Draft.visualIndent(depth)) * 16)
            if block.kind == "todo" {
                TodoBox(done: block.checked, lineHeight: lineHeight, blockHeight: max(44, todoLineHeight)) {
                    Task { await model.toggleTodo(block: block) }
                }
            } else if !isTop {
                Circle()
                    .fill(Tokens.bullet)
                    .frame(width: 5, height: 5)
                    .frame(width: Metrics.childBulletColumn, height: lineHeight, alignment: .leading)
            }
            Group {
                if let placeholder = block.placeholder {
                    BlockPlaceholderView(text: placeholder, size: isTop ? bodySize : childSize)
                } else {
                    PartTextView(
                        parts: block.parts,
                        size: isTop ? bodySize : childSize,
                        weight: isTop ? .medium : .regular,
                        colour: done ? Tokens.muted : (isTop ? Tokens.ink : Tokens.ink3),
                        struck: done
                    )
                }
            }
            .padding(.vertical, blockRowPadding)
        }
        .padding(.leading, 20)
        .padding(.trailing, 16)
        .frame(minHeight: block.kind == "todo" ? max(44, todoLineHeight) : nil, alignment: .topLeading)
        .opensBlock { openBlock(block) }
    }
}

struct BlockScreen: View {
    @Environment(AppModel.self) private var model
    let route: Route
    var open: (Route) -> Void

    @State private var page: PageView?
    @State private var loaded = false

    @ScaledMetric(relativeTo: .caption) private var labelSize: CGFloat = 12
    @ScaledMetric(relativeTo: .body) private var childSize: CGFloat = 15

    private var blockID: String { route.blockID ?? "" }

    var body: some View {
        let found = page?.subtree(of: blockID)
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let page, !page.title.isEmpty {
                        Text(page.title)
                            .font(.label(labelSize))
                            .foregroundStyle(Tokens.muted)
                            .padding(.horizontal, 20)
                            .padding(.bottom, 8)
                            .accessibilityLabel("On \(page.title)")
                    }
                    if let found {
                        ForEach(found.children, id: \.id) { child in
                            OutlineRow(
                                block: child,
                                depth: Int(child.depth) - Int(found.block.depth) - 1,
                                openBlock: openBlock
                            )
                            .id(child.id)
                        }
                        if found.children.isEmpty {
                            note("Nothing under this block yet.")
                        }
                    } else if loaded {
                        note("This block is no longer in the graph.")
                    }
                    Color.clear.frame(height: 1).id("end")
                }
                .padding(.top, 4)
                .padding(.bottom, 24)
            }
            .scrollDismissesKeyboard(.never)
            .pullToFind()
            .task(id: "\(route.pageID)|\(blockID)|\(model.pageRevision)") {
                let before = page?.subtree(of: blockID)?.children.count
                page = await model.page(route.pageID)
                loaded = true
                let after = page?.subtree(of: blockID)?.children.count
                if let before, let after, after > before {
                    withAnimation(.easeOut(duration: 0.2)) {
                        proxy.scrollTo("end", anchor: .bottom)
                    }
                }
            }
        }
        .environment(\.openURL, OpenURLAction { url in
            if let target = LinkScheme.page(url) {
                open(Route(pageID: target))
                return .handled
            }
            return .systemAction
        })
        .background(Tokens.paper)
        .navigationTitle(found?.block.plain ?? route.title ?? "")
        .toolbarTitleDisplayMode(.inlineLarge)
    }

    private func openBlock(_ block: BlockView) {
        open(Route(pageID: route.pageID, blockID: block.id, zoom: true, title: block.plain))
    }

    private func note(_ text: String) -> some View {
        Text(text)
            .font(.system(size: childSize))
            .foregroundStyle(Tokens.muted)
            .padding(.horizontal, 20)
            .padding(.vertical, 16)
    }
}

#if DEBUG
#Preview("Block") {
    NavigationStack {
        BlockScreen(route: Route(pageID: PreviewData.todayID, blockID: "t3", zoom: true)) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Block · No children") {
    NavigationStack {
        BlockScreen(route: Route(pageID: PreviewData.todayID, blockID: "t5", zoom: true)) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Block · Missing") {
    NavigationStack {
        BlockScreen(route: Route(pageID: PreviewData.todayID, blockID: "gone", zoom: true)) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Block · Dark") {
    NavigationStack {
        BlockScreen(route: Route(pageID: PreviewData.todayID, blockID: "t1", zoom: true)) { _ in }
    }
    .environment(AppModel.preview())
    .preferredColorScheme(.dark)
}
#endif
