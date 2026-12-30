import SwiftUI

enum SearchScope: String, CaseIterable, Identifiable {
    case all = "All"
    case pages = "Pages"
    case blocks = "Blocks"
    case todos = "To-dos"

    var id: String { rawValue }
}

struct SearchTabView: View {
    @Environment(GraphStore.self) private var store
    @Binding var editingBlockID: UUID?

    @State private var path: [RedesignRoute] = []
    @State private var query = ""
    @State private var scope: SearchScope = .all

    private var trimmed: String {
        query.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var pageHits: [PageDocument] {
        guard scope == .all || scope == .pages else { return [] }
        return store.searchPages(trimmed)
    }

    private var blockHits: [BlockSearchResult] {
        guard scope == .all || scope == .blocks || scope == .todos else { return [] }
        return store.searchBlocks(trimmed, onlyOpenTodos: scope == .todos)
    }

    private var canCreateExactPage: Bool {
        guard !trimmed.isEmpty, scope == .all || scope == .pages else { return false }
        return store.findPage(named: trimmed) == nil
    }

    var body: some View {
        NavigationStack(path: $path) {
            List {
                if trimmed.isEmpty && scope != .todos {
                    Section("Jump Back In") {
                        let today = store.ensureDailyNote(for: .now)
                        NavigationLink(value: RedesignRoute.page(today.id)) {
                            Label("Today · \(today.title)", systemImage: "calendar")
                        }
                        ForEach(store.recentPages.prefix(8)) { page in
                            NavigationLink(value: RedesignRoute.page(page.id)) {
                                HStack {
                                    Label(page.title, systemImage: page.isDailyNote ? "calendar" : "text.document")
                                    Spacer()
                                    Text(page.isDailyNote ? "Day" : "Page")
                                        .font(.caption)
                                        .foregroundStyle(RedesignTheme.inkTertiary)
                                }
                            }
                        }
                    }
                } else {
                    if !pageHits.isEmpty {
                        Section("Pages") {
                            ForEach(pageHits) { page in
                                NavigationLink(value: RedesignRoute.page(page.id)) {
                                    HStack {
                                        Label(page.title, systemImage: page.isDailyNote ? "calendar" : "text.document")
                                        Spacer()
                                        Text("\(page.blocks.count)")
                                            .font(.caption.monospacedDigit())
                                            .foregroundStyle(RedesignTheme.inkTertiary)
                                    }
                                }
                            }
                        }
                    }

                    if !blockHits.isEmpty {
                        Section(scope == .todos ? "Open To-dos" : "Blocks") {
                            ForEach(blockHits) { hit in
                                NavigationLink(value: RedesignRoute.page(hit.pageID, highlightBlockID: hit.blockID)) {
                                    VStack(alignment: .leading, spacing: 4) {
                                        RichInlineText(
                                            block: hit.block,
                                            font: .subheadline,
                                            color: hit.block.isChecked ? RedesignTheme.inkSecondary : RedesignTheme.ink,
                                            isStrikethrough: hit.block.isChecked,
                                            lineLimit: 2
                                        )
                                        Label(hit.pageTitle, systemImage: hit.pageDateISO != nil ? "calendar" : "text.document")
                                            .font(.caption)
                                            .foregroundStyle(RedesignTheme.inkSecondary)
                                    }
                                    .padding(.vertical, 2)
                                }
                            }
                        }
                    }

                    if canCreateExactPage {
                        Section {
                            Button {
                                let created = store.openOrCreatePage(titled: trimmed)
                                query = ""
                                path.append(.page(created.id))
                            } label: {
                                Label("Create page “\(trimmed)”", systemImage: "plus.circle")
                                    .foregroundStyle(RedesignTheme.accent)
                            }
                        }
                    }

                    if pageHits.isEmpty && blockHits.isEmpty && !canCreateExactPage {
                        ContentUnavailableView.search(text: trimmed)
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Search")
            .toolbarTitleDisplayMode(.inlineLarge)
            .searchable(text: $query, prompt: "Pages, blocks, or to-dos")
            .searchScopes($scope) {
                ForEach(SearchScope.allCases) { item in
                    Text(item.rawValue).tag(item)
                }
            }
            .navigationDestination(for: RedesignRoute.self) { route in
                switch route {
                case let .page(pageID, highlight):
                    PageDetailView(
                        pageID: pageID,
                        highlightBlockID: highlight,
                        editingBlockID: $editingBlockID,
                        onNavigate: { path.append($0) }
                    )
                case let .focusBlock(pageID, blockID):
                    BlockFocusView(
                        pageID: pageID,
                        blockID: blockID,
                        editingBlockID: $editingBlockID,
                        onNavigate: { path.append($0) }
                    )
                }
            }
        }
    }
}

#if DEBUG
#Preview("Search tab") {
    @Previewable @State var editing: UUID?
    SearchTabView(editingBlockID: $editing)
        .environment(GraphStore())
}
#endif
