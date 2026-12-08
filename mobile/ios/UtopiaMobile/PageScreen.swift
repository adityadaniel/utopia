// A page, read-only (ios-prd IO-7): its properties, its outline and its Linked References,
// grouped by source page with a count. There is no compose box here (AC-7.4).

import SwiftUI

struct PageScreen: View {
    @Environment(AppModel.self) private var model
    let route: Route
    var open: (Route) -> Void

    @State private var page: PageView?
    @State private var references: [(pageTitle: String, hits: [RefView])] = []
    @State private var loaded = false

    @ScaledMetric(relativeTo: .callout) private var sectionSize: CGFloat = 13
    @ScaledMetric(relativeTo: .body) private var childSize: CGFloat = 15
    @ScaledMetric(relativeTo: .caption) private var labelSize: CGFloat = 12
    @ScaledMetric(relativeTo: .body) private var lineHeight: CGFloat = 22

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ScrollViewReader { proxy in
                ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if let page {
                        ForEach(page.properties, id: \.key) { property in
                            HStack(alignment: .firstTextBaseline, spacing: 8) {
                                Text(property.key)
                                    .font(.label(labelSize))
                                    .foregroundStyle(Tokens.muted)
                                    .frame(minWidth: 80, alignment: .leading)
                                Text(property.value)
                                    .font(.system(size: childSize))
                                    .foregroundStyle(Tokens.ink3)
                            }
                            .padding(.horizontal, 20)
                            .padding(.vertical, 4)
                        }
                        if !page.properties.isEmpty {
                            Rectangle()
                                .fill(Tokens.lineSoft)
                                .frame(height: 1)
                                .padding(.vertical, 8)
                        }
                        ForEach(page.blocks.filter { $0.propertyKey == nil }, id: \.id) { block in
                            OutlineRow(block: block, depth: Int(block.depth)) { tapped in
                                open(Route(pageID: page.id, blockID: tapped.id, zoom: true, title: tapped.plain))
                            }
                            .id(block.id)
                        }
                        if page.blocks.isEmpty {
                            Text("Nothing on this page yet.")
                                .font(.system(size: childSize))
                                .foregroundStyle(Tokens.muted)
                                .padding(.horizontal, 20)
                                .padding(.vertical, 16)
                        }
                        referencesSection(page)
                    } else if loaded {
                        Text("This page has no notes.")
                            .font(.system(size: childSize))
                            .foregroundStyle(Tokens.muted)
                            .padding(.horizontal, 20)
                            .padding(.vertical, 16)
                    }
                }
                .padding(.bottom, 24)
                }
                .pullToFind()
                .task(id: "\(route.pageID)|\(model.pageRevision)") {
                    let first = !loaded
                    page = await model.page(route.pageID)
                    references = await model.backlinks(route.pageID)
                    loaded = true
                    guard first, let block = route.blockID else { return }
                    // A reference opens its source page with that block in view (AC-7.2).
                    try? await Task.sleep(for: .milliseconds(60))
                    withAnimation(nil) {
                        proxy.scrollTo(block, anchor: .top)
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
        }
        .background(Tokens.paper)
        // The system bar gives the Back button and the title (IO-7); the title stays one
        // line when the page scrolls.
        .navigationTitle(page?.title ?? "")
        .toolbarTitleDisplayMode(.inlineLarge)
    }


    @ViewBuilder
    private func referencesSection(_ page: PageView) -> some View {
        let total = references.reduce(0) { $0 + $1.hits.count }
        VStack(alignment: .leading, spacing: 0) {
            Rectangle()
                .fill(Tokens.lineSoft)
                .frame(height: 1)
                .padding(.vertical, 12)
            Text("Linked References · \(total)")
                .font(.label(sectionSize))
                .foregroundStyle(Tokens.muted)
                .padding(.horizontal, 20)
                .padding(.bottom, 8)
            ForEach(references, id: \.pageTitle) { group in
                Button {
                    if let first = group.hits.first {
                        open(Route(pageID: first.pageId, blockID: first.blockId))
                    }
                } label: {
                    HStack {
                        Text(group.pageTitle)
                            .font(.system(size: childSize, weight: .medium))
                            .foregroundStyle(Tokens.ink)
                        Spacer()
                        Text("\(group.hits.count)")
                            .font(.label(labelSize))
                            .foregroundStyle(Tokens.muted)
                    }
                    .padding(.horizontal, 20)
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                ForEach(group.hits, id: \.blockId) { hit in
                    HStack(alignment: .top, spacing: 8) {
                        Circle()
                            .fill(Tokens.bullet)
                            .frame(width: 5, height: 5)
                            .frame(width: Metrics.childBulletColumn, height: lineHeight, alignment: .leading)
                        Text(hit.text)
                            .font(.system(size: childSize))
                            .foregroundStyle(Tokens.ink3)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .padding(.leading, 32)
                    .padding(.trailing, 16)
                    .padding(.vertical, 2)
                    .contentShape(Rectangle())
                    .onTapGesture {
                        // The tapped reference, not the first one of its page (AC-7.2).
                        open(Route(pageID: hit.pageId, blockID: hit.blockId))
                    }
                }
            }
        }
    }
}

/// Find (ios-prd IO-8): one field, pages first and then blocks, each with its page title.
struct SearchScreen: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    var open: (Route) -> Void

    @State private var query = ""
    @FocusState private var fieldFocused: Bool

    var body: some View {
        NavigationStack {
            ScrollView {
                FindResultsList(query: query, open: open)
            }
            .background(Tokens.paper)
            .navigationTitle("Find")
            .toolbarTitleDisplayMode(.inlineLarge)
            .searchable(
                text: $query,
                placement: .navigationBarDrawer(displayMode: .always),
                prompt: "Find a page or words"
            )
            .searchFocused($fieldFocused)
            .autocorrectionDisabled()
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .close) { dismiss() }
                }
            }
        }
        .presentationDragIndicator(.visible)
        .onAppear {
            fieldFocused = true
            Task { await model.refreshRecents() }
        }
    }
}

#if DEBUG
#Preview("Page") {
    NavigationStack {
        PageScreen(route: Route(pageID: PreviewData.budgetID)) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Page · A day") {
    NavigationStack {
        PageScreen(route: Route(pageID: PreviewData.yesterdayID)) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Page · Empty") {
    NavigationStack {
        PageScreen(route: Route(pageID: PreviewData.projectID)) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Page · Missing") {
    NavigationStack {
        PageScreen(route: Route(pageID: "page-missing")) { _ in }
    }
    .environment(AppModel.preview())
}

#Preview("Find") {
    SearchScreen { _ in }
        .environment(AppModel.preview())
}
#endif
