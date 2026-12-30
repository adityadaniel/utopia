import SwiftUI

enum PageSortOrder: String, CaseIterable, Identifiable {
    case recent = "Recent"
    case title = "Title"
    case blocks = "Blocks"

    var id: String { rawValue }
}

struct NotesHubView: View {
    @Environment(GraphStore.self) private var store
    @Binding var editingBlockID: UUID?
    let onOpenSettings: () -> Void

    @State private var path: [RedesignRoute] = []
    @State private var sortOrder: PageSortOrder = .recent
    @State private var showingNewPage = false
    @State private var newPageTitle = ""
    @State private var showingTodos = false

    private var sortedAllPages: [PageDocument] {
        let base = store.allNonDailyPages
        switch sortOrder {
        case .recent: return base.sorted { $0.updatedAt > $1.updatedAt }
        case .title: return base.sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
        case .blocks: return base.sorted { $0.blocks.count > $1.blocks.count }
        }
    }

    var body: some View {
        NavigationStack(path: $path) {
            List {
                Section {
                    Button {
                        showingTodos = true
                    } label: {
                        HStack(spacing: 12) {
                            Image(systemName: "checklist")
                                .font(.title3)
                                .foregroundStyle(RedesignTheme.accent)
                                .frame(width: 36, height: 36)
                                .background(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .fill(RedesignTheme.accentTint)
                                )
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Open To-dos")
                                    .font(.body.weight(.semibold))
                                    .foregroundStyle(RedesignTheme.ink)
                                let count = store.allOpenTodos.count
                                Text(count == 1 ? "1 task across your graph" : "\(count) tasks across your graph")
                                    .font(.caption)
                                    .foregroundStyle(RedesignTheme.inkSecondary)
                            }
                            Spacer()
                            Image(systemName: "chevron.right")
                                .font(.caption.weight(.semibold))
                                .foregroundStyle(RedesignTheme.inkTertiary)
                        }
                        .padding(.vertical, 2)
                    }
                    .buttonStyle(.plain)
                }

                if !store.pinnedPages.isEmpty {
                    Section("Pinned") {
                        ForEach(store.pinnedPages) { page in
                            pageRow(page, symbol: "pin.fill")
                        }
                    }
                }

                Section("Daily Notes") {
                    ForEach(store.dailyNotes.prefix(5)) { day in
                        pageRow(day, symbol: "calendar")
                    }
                }

                Section {
                    ForEach(sortedAllPages) { page in
                        pageRow(page, symbol: "text.document")
                    }
                } header: {
                    HStack {
                        Text("All Pages")
                        Spacer()
                        Picker("Sort", selection: $sortOrder) {
                            ForEach(PageSortOrder.allCases) { order in
                                Text(order.rawValue).tag(order)
                            }
                        }
                        .pickerStyle(.menu)
                        .font(.caption)
                        .textCase(nil)
                    }
                }
            }
            .listStyle(.insetGrouped)
            .navigationTitle("Notes")
            .toolbarTitleDisplayMode(.inlineLarge)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("New Page", systemImage: "plus") {
                        newPageTitle = ""
                        showingNewPage = true
                    }
                }
                ToolbarSpacer(.fixed, placement: .topBarTrailing)
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Settings", systemImage: "gearshape", action: onOpenSettings)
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
            .alert("New Page", isPresented: $showingNewPage) {
                TextField("Page title", text: $newPageTitle)
                Button("Create") {
                    let clean = newPageTitle.trimmingCharacters(in: .whitespacesAndNewlines)
                    guard !clean.isEmpty else { return }
                    let page = store.openOrCreatePage(titled: clean)
                    path.append(.page(page.id))
                }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("Enter a title for the new page in your graph.")
            }
            .sheet(isPresented: $showingTodos) {
                OpenTodosSheet { pageID, blockID in
                    showingTodos = false
                    path.append(.page(pageID, highlightBlockID: blockID))
                }
            }
        }
    }

    private func pageRow(_ page: PageDocument, symbol: String) -> some View {
        NavigationLink(value: RedesignRoute.page(page.id)) {
            HStack(spacing: 12) {
                Image(systemName: symbol)
                    .font(.subheadline)
                    .foregroundStyle(page.isPinned ? RedesignTheme.accent : RedesignTheme.inkSecondary)
                    .frame(width: 24)
                VStack(alignment: .leading, spacing: 2) {
                    Text(page.title)
                        .font(.body)
                        .foregroundStyle(RedesignTheme.ink)
                    if let firstPreview = page.blocks.first(where: { !$0.text.isEmpty })?.text {
                        Text(firstPreview.replacingOccurrences(of: "[[", with: "").replacingOccurrences(of: "]]", with: ""))
                            .font(.caption)
                            .foregroundStyle(RedesignTheme.inkSecondary)
                            .lineLimit(1)
                    }
                }
                Spacer()
                if page.openTodoCount > 0 {
                    Text("\(page.openTodoCount)")
                        .font(.caption2.weight(.semibold).monospacedDigit())
                        .foregroundStyle(RedesignTheme.accent)
                        .padding(.horizontal, 7)
                        .padding(.vertical, 2)
                        .background(Capsule().fill(RedesignTheme.accentTint))
                } else {
                    Text("\(page.blocks.count)")
                        .font(.caption2.monospacedDigit())
                        .foregroundStyle(RedesignTheme.inkTertiary)
                }
            }
            .padding(.vertical, 2)
        }
        .swipeActions(edge: .trailing) {
            if !page.isDailyNote {
                Button {
                    withAnimation(.spring) {
                        store.togglePin(pageID: page.id)
                    }
                } label: {
                    Label(page.isPinned ? "Unpin" : "Pin", systemImage: page.isPinned ? "pin.slash" : "pin")
                }
                .tint(RedesignTheme.accent)
            }
        }
    }
}

struct OpenTodosSheet: View {
    @Environment(GraphStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    var pageID: String? = nil
    let onOpen: (String, UUID) -> Void
    @State private var dateRequest: TaskDateRequest?

    var body: some View {
        let todos = store.allOpenTodos.filter { pageID == nil || $0.pageID == pageID }
        let overdue = todos.filter { $0.block.isOverdue(on: store.currentDay) }
        let remaining = todos.filter { !$0.block.isOverdue(on: store.currentDay) }
        NavigationStack {
            List {
                if todos.isEmpty {
                    ContentUnavailableView("All Caught Up", systemImage: "checkmark.circle")
                } else if overdue.isEmpty {
                    rows(remaining)
                } else {
                    Section {
                        rows(overdue)
                    } header: {
                        Label("Overdue", systemImage: "flag.fill")
                            .foregroundStyle(RedesignTheme.danger)
                    }
                    if !remaining.isEmpty {
                        Section("Other To-dos") { rows(remaining) }
                    }
                }
            }
            .sheet(item: $dateRequest) { request in
                TaskDateSheet(request: request)
            }
            .navigationTitle("Open To-dos")
            .toolbarTitleDisplayMode(.inlineLarge)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .close) { dismiss() }
                }
            }
        }
    }

    private func rows(_ todos: [BlockSearchResult]) -> some View {
        ForEach(todos) { hit in
            HStack(alignment: .top, spacing: 2) {
                Button {
                    withAnimation(.spring) {
                        store.toggleTodo(pageID: hit.pageID, blockID: hit.blockID)
                    }
                } label: {
                    RoundedRectangle(cornerRadius: 5, style: .continuous)
                        .strokeBorder(hit.block.isOverdue(on: store.currentDay) ? RedesignTheme.danger : RedesignTheme.bullet, lineWidth: 1.6)
                        .frame(width: 20, height: 20)
                        .frame(width: 44, height: 44)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padding(.leading, -10)
                .padding(.top, -10)
                .accessibilityLabel("Mark done")

                Button {
                    onOpen(hit.pageID, hit.blockID)
                } label: {
                    VStack(alignment: .leading, spacing: 4) {
                        RichInlineText(block: hit.block, font: .body, color: RedesignTheme.ink)
                        if pageID == nil {
                            Label(hit.pageTitle, systemImage: hit.pageDateISO != nil ? "calendar" : "text.document")
                                .font(.caption)
                                .foregroundStyle(RedesignTheme.inkSecondary)
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .buttonStyle(.plain)

                TaskDateMenu(block: hit.block) { field in
                    dateRequest = TaskDateRequest(pageID: hit.pageID, block: hit.block, field: field)
                }
                .padding(.trailing, -12)
                .padding(.top, -10)
            }
            .padding(.vertical, 2)
            .contextMenu {
                TaskDateActions(block: hit.block) { field in
                    dateRequest = TaskDateRequest(pageID: hit.pageID, block: hit.block, field: field)
                }
            }
        }
    }
}

#if DEBUG
#Preview("Notes hub") {
    @Previewable @State var editing: UUID?
    NotesHubView(editingBlockID: $editing, onOpenSettings: {})
        .environment(GraphStore())
}
#endif
