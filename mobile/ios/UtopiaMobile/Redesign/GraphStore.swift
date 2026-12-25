import Foundation
import Observation
import SwiftUI

struct UndoEntry: Identifiable, Equatable {
    let id = UUID()
    let message: String
    let pageID: String
    let previousBlocks: [BlockNode]
}

@MainActor
@Observable
final class GraphStore {
    var pages: [String: PageDocument] = [:]
    var recentPageIDs: [String] = []
    private(set) var currentDay = Calendar.current.startOfDay(for: .now)
    var linkedDays: [String: Date] = [:]
    var quotes: [String: String] = [:]
    @ObservationIgnored var pageLinks: [String: Set<String>] = [:]

    @ObservationIgnored weak var model: AppModel?
    @ObservationIgnored var repository: EditorRepository?
    @ObservationIgnored var pending: [String: EditorChange] = [:]
    @ObservationIgnored var uncommitted: [UUID: String] = [:]
    @ObservationIgnored var typingIn: UUID?
    @ObservationIgnored var writing: Task<Void, Never>?
    @ObservationIgnored var scheduledSync: Task<Void, Never>?
    @ObservationIgnored var changeNumber = 0
    @ObservationIgnored var refreshNumber = 0
    var captureError: String?
    var saveError: String?

    func refreshDay() {
        let today = Calendar.current.startOfDay(for: .now)
        guard today != currentDay else { return }
        if selectedDay == currentDay { selectedDay = today }
        currentDay = today
    }

    var selectedDay: Date = Calendar.current.startOfDay(for: .now)

    var braindumpDraft: [DraftLineItem] = [DraftLineItem()] {
        didSet {
            guard repository != nil, braindumpDraft != oldValue else { return }
            UserDefaults.standard.set(try? JSONEncoder().encode(braindumpDraft), forKey: Self.draftKey)
        }
    }

    private static let draftKey = "utopia.braindump.draft"

    func restoreDraft() {
        guard let data = UserDefaults.standard.data(forKey: Self.draftKey),
              let saved = try? JSONDecoder().decode([DraftLineItem].self, from: data), !saved.isEmpty
        else { return }
        braindumpDraft = saved
    }

    var braindumpTargetPageID: String?

    var undoEntry: UndoEntry?
    private var undoDismissTask: Task<Void, Never>?

    var todayID: String { DateHelper.pageID(for: .now) }
    var todayTitle: String { DateHelper.ordinalTitle(for: .now) }

    init(seed: Bool = true) {
        #if DEBUG
        if seed { loadMockSeed() }
        #endif
    }

    func page(id: String) -> PageDocument? {
        pages[id]
    }

    func ensureDailyNote(for date: Date) -> PageDocument {
        let id = DateHelper.pageID(for: date)
        if let existing = pages[id] {
            return existing
        }
        return PageDocument(
            id: id,
            title: DateHelper.ordinalTitle(for: date),
            dateISO: DateHelper.isoString(for: date),
            aliases: [],
            properties: [],
            blocks: [],
            isPinned: false,
            updatedAt: date
        )
    }

    func hasContent(on date: Date) -> Bool {
        let id = DateHelper.pageID(for: date)
        guard let page = pages[id] else { return false }
        return !page.blocks.isEmpty
    }

    func recordVisit(_ pageID: String) {
        guard pages[pageID] != nil else { return }
        recentPageIDs.removeAll { $0 == pageID }
        recentPageIDs.insert(pageID, at: 0)
        if recentPageIDs.count > 12 {
            recentPageIDs = Array(recentPageIDs.prefix(12))
        }
    }

    var pinnedPages: [PageDocument] {
        pages.values
            .filter { $0.isPinned && !$0.isDailyNote }
            .sorted { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
    }

    var recentPages: [PageDocument] {
        recentPageIDs.compactMap { pages[$0] }.filter { $0.id != todayID }
    }

    var dailyNotes: [PageDocument] {
        pages.values
            .filter(\.isDailyNote)
            .sorted { ($0.dateISO ?? "") > ($1.dateISO ?? "") }
    }

    var allNonDailyPages: [PageDocument] {
        pages.values
            .filter { !$0.isDailyNote }
            .sorted { $0.updatedAt > $1.updatedAt }
    }

    var allOpenTodos: [BlockSearchResult] {
        var results: [BlockSearchResult] = []
        let sortedPages = pages.values.sorted { $0.updatedAt > $1.updatedAt }
        for page in sortedPages {
            for block in page.blocks where block.isOpenTodo {
                results.append(
                    BlockSearchResult(
                        pageID: page.id,
                        pageTitle: page.title,
                        pageDateISO: page.dateISO,
                        block: block
                    )
                )
            }
        }
        return results
    }

    func findPage(named title: String) -> PageDocument? {
        let needle = title.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !needle.isEmpty else { return nil }
        return pages.values.first { page in
            page.title.lowercased() == needle || page.aliases.contains { $0.lowercased() == needle }
        }
    }

    @discardableResult
    func openOrCreatePage(titled rawTitle: String) -> PageDocument {
        let clean = rawTitle.trimmingCharacters(in: .whitespacesAndNewlines)
        if let existing = findPage(named: clean) {
            recordVisit(existing.id)
            return existing
        }
        if let day = linkedDays[clean.lowercased()] {
            let daily = ensureDailyNote(for: day)
            pages[daily.id] = daily
            recordVisit(daily.id)
            return daily
        }
        let id = "page-\(UUID().uuidString.prefix(8).lowercased())"
        let newPage = PageDocument(
            id: id,
            title: clean,
            dateISO: nil,
            aliases: [],
            properties: [],
            blocks: [],
            isPinned: false,
            updatedAt: .now
        )
        pages[id] = newPage
        recordVisit(id)
        save(newPage, replacing: [])
        return newPage
    }

    func togglePin(pageID: String) {
        guard var page = pages[pageID] else { return }
        page.isPinned.toggle()
        pages[pageID] = page
        pin(page)
    }

    func visibleBlocks(in blocks: [BlockNode]) -> [VisibleBlockItem] {
        var result: [VisibleBlockItem] = []
        var i = 0
        while i < blocks.count {
            let block = blocks[i]
            let subEnd = subtreeEnd(in: blocks, startingAt: i)
            let hasChildren = subEnd > i + 1
            let hiddenCount = block.isCollapsed && hasChildren ? (subEnd - (i + 1)) : 0
            let guideDepths = block.depth > 0 ? Array(0..<RedesignTheme.visualDepth(block.depth)) : []
            result.append(
                VisibleBlockItem(
                    block: block,
                    index: i,
                    hasChildren: hasChildren,
                    hiddenDescendantCount: hiddenCount,
                    parentDepths: guideDepths
                )
            )
            if block.isCollapsed && hasChildren {
                i = subEnd
            } else {
                i += 1
            }
        }
        return result
    }

    func subtree(in pageID: String, of blockID: UUID) -> (root: BlockNode, children: [BlockNode])? {
        guard let blocks = pages[pageID]?.blocks,
              let idx = blocks.firstIndex(where: { $0.id == blockID })
        else { return nil }
        let root = blocks[idx]
        let end = subtreeEnd(in: blocks, startingAt: idx)
        let children = Array(blocks[(idx + 1)..<end])
        return (root, children)
    }

    func ancestors(in pageID: String, of blockID: UUID) -> [BlockNode] {
        guard let blocks = pages[pageID]?.blocks,
              let idx = blocks.firstIndex(where: { $0.id == blockID })
        else { return [] }
        var chain: [BlockNode] = []
        var targetDepth = blocks[idx].depth
        var cursor = idx - 1
        while cursor >= 0 && targetDepth > 0 {
            if blocks[cursor].depth < targetDepth {
                chain.append(blocks[cursor])
                targetDepth = blocks[cursor].depth
            }
            cursor -= 1
        }
        return chain.reversed()
    }

    private func subtreeEnd(in blocks: [BlockNode], startingAt index: Int) -> Int {
        guard index >= 0 && index < blocks.count else { return index }
        let baseDepth = blocks[index].depth
        var end = index + 1
        while end < blocks.count && blocks[end].depth > baseDepth {
            end += 1
        }
        return end
    }

    private func normalizeDepths(_ blocks: inout [BlockNode]) {
        guard !blocks.isEmpty else { return }
        blocks[0].depth = 0
        for i in 1..<blocks.count {
            blocks[i].depth = max(0, min(blocks[i].depth, blocks[i - 1].depth + 1))
        }
    }

    private func mutatePage(_ pageID: String, createIfDaily: Bool = true, _ body: (inout PageDocument) -> Void) {
        var page: PageDocument
        if let existing = pages[pageID] {
            page = existing
        } else if createIfDaily, pageID.hasPrefix("day-") {
            let iso = String(pageID.dropFirst(4))
            let date = DateHelper.date(from: iso) ?? .now
            page = PageDocument(
                id: pageID,
                title: DateHelper.ordinalTitle(for: date),
                dateISO: iso,
                aliases: [],
                properties: [],
                blocks: [],
                isPinned: false,
                updatedAt: .now
            )
        } else {
            return
        }
        let before = page.blocks
        body(&page)
        normalizeDepths(&page.blocks)
        if let iso = page.dateISO, let date = DateHelper.date(from: iso) {
            registerDay(date)
        }
        resolveSchedules(in: &page)
        page.updatedAt = .now
        pageLinks[pageID] = nil
        pages[pageID] = page
        if before != page.blocks { save(page, replacing: before) }
    }

    private func saveUndo(message: String, pageID: String, previousBlocks: [BlockNode]) {
        undoDismissTask?.cancel()
        undoEntry = UndoEntry(message: message, pageID: pageID, previousBlocks: previousBlocks)
        undoDismissTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled else { return }
            withAnimation(.spring) {
                self?.undoEntry = nil
            }
        }
    }

    func performUndo() {
        guard let entry = undoEntry else { return }
        undoDismissTask?.cancel()
        mutatePage(entry.pageID) { page in
            page.blocks = entry.previousBlocks
        }
        withAnimation(.spring) {
            undoEntry = nil
        }
    }

    func blockText(pageID: String, blockID: UUID) -> String? {
        pages[pageID]?.blocks.first { $0.id == blockID }?.text
    }

    func updateBlockText(pageID: String, blockID: UUID, text: String) {
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            page.blocks[idx].text = text
        }
    }

    @discardableResult
    func registerDay(_ day: Date) -> String {
        let title = DateHelper.ordinalTitle(for: day)
        linkedDays[title.lowercased()] = Calendar.current.startOfDay(for: day)
        return title
    }

    func registerDay(_ day: Date, linkedAs titles: [String]) {
        for title in titles where !title.isEmpty {
            linkedDays[title.lowercased()] = Calendar.current.startOfDay(for: day)
        }
    }

    func resolvingSchedules(_ page: PageDocument) -> PageDocument {
        var page = page
        resolveSchedules(in: &page)
        return page
    }

    private func resolveSchedules(in page: inout PageDocument) {
        for i in page.blocks.indices where page.blocks[i].kind == .todo {
            let text = page.blocks[i].text
            let link = editorParts(text: text).lazy.compactMap { part -> (String, Date)? in
                guard part.kind == .page, let title = part.target,
                      let day = self.linkedDays[title.lowercased()] else { return nil }
                return (title, day)
            }.first
            page.blocks[i].scheduledDate = link?.1
            page.blocks[i].scheduleLink = link?.0
        }
    }

    func setTaskDate(_ field: TaskDateField, to date: Date?, pageID: String, blockID: UUID) {
        mutatePage(pageID) { page in
            guard let i = page.blocks.firstIndex(where: { $0.id == blockID && $0.kind == .todo }) else { return }
            switch field {
            case .deadline:
                page.blocks[i].dueDate = date.map { Calendar.current.startOfDay(for: $0) }
            case .schedule:
                var text = page.blocks[i].text
                let replacement = date.map { "[[\(registerDay($0))]]" }
                if let link = page.blocks[i].scheduleLink,
                   let range = text.range(of: "[[\(link)]]") {
                    if let replacement {
                        text.replaceSubrange(range, with: replacement)
                    } else if page.blocks[i].displayText != text {
                        text = page.blocks[i].displayText
                    } else {
                        let title = String(text[range].dropFirst(2).dropLast(2))
                        text.replaceSubrange(range, with: title)
                    }
                } else if let replacement {
                    text += (text.isEmpty || text.hasSuffix(" ") ? "" : " ") + replacement
                }
                page.blocks[i].text = text
            }
        }
    }

    func toggleTodo(pageID: String, blockID: UUID) {
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            if page.blocks[idx].kind == .todo {
                page.blocks[idx].isChecked.toggle()
            } else {
                page.blocks[idx].kind = .todo
                page.blocks[idx].isChecked = false
            }
        }
    }

    func setBlockKind(pageID: String, blockID: UUID, kind: BlockKind) {
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            page.blocks[idx].numbered = false
            page.blocks[idx].kind = kind
            if kind != .todo {
                page.blocks[idx].scheduledDate = nil
                page.blocks[idx].scheduleLink = nil
                page.blocks[idx].dueDate = nil
                page.blocks[idx].isChecked = false
            }
        }
    }

    func toggleCollapse(pageID: String, blockID: UUID) {
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            page.blocks[idx].isCollapsed.toggle()
        }
    }

    func canIndent(pageID: String, blockID: UUID) -> Bool {
        guard let blocks = pages[pageID]?.blocks,
              let idx = blocks.firstIndex(where: { $0.id == blockID }),
              idx > 0
        else { return false }
        return blocks[idx].depth < blocks[idx - 1].depth + 1
    }

    func canOutdent(pageID: String, blockID: UUID) -> Bool {
        guard let blocks = pages[pageID]?.blocks,
              let idx = blocks.firstIndex(where: { $0.id == blockID })
        else { return false }
        return blocks[idx].depth > 0
    }

    @discardableResult
    func indent(pageID: String, blockID: UUID) -> Bool {
        guard canIndent(pageID: pageID, blockID: blockID) else { return false }
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            let end = subtreeEnd(in: page.blocks, startingAt: idx)
            for i in idx..<end {
                page.blocks[i].depth += 1
            }
            let targetDepth = page.blocks[idx].depth - 1
            var cursor = idx - 1
            while cursor >= 0 {
                if page.blocks[cursor].depth == targetDepth {
                    page.blocks[cursor].isCollapsed = false
                    break
                }
                cursor -= 1
            }
        }
        return true
    }

    @discardableResult
    func outdent(pageID: String, blockID: UUID) -> Bool {
        guard canOutdent(pageID: pageID, blockID: blockID) else { return false }
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            let end = subtreeEnd(in: page.blocks, startingAt: idx)
            for i in idx..<end {
                page.blocks[i].depth = max(0, page.blocks[i].depth - 1)
            }
        }
        return true
    }

    func canMoveUp(pageID: String, blockID: UUID) -> Bool {
        guard let blocks = pages[pageID]?.blocks,
              let idx = blocks.firstIndex(where: { $0.id == blockID }),
              idx > 0
        else { return false }
        let depth = blocks[idx].depth
        var cursor = idx - 1
        while cursor >= 0 {
            if blocks[cursor].depth == depth { return true }
            if blocks[cursor].depth < depth { return false }
            cursor -= 1
        }
        return false
    }

    func canMoveDown(pageID: String, blockID: UUID) -> Bool {
        guard let blocks = pages[pageID]?.blocks,
              let idx = blocks.firstIndex(where: { $0.id == blockID })
        else { return false }
        let end = subtreeEnd(in: blocks, startingAt: idx)
        guard end < blocks.count else { return false }
        return blocks[end].depth >= blocks[idx].depth
    }

    func moveUp(pageID: String, blockID: UUID) {
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            let depth = page.blocks[idx].depth
            var prev = idx - 1
            while prev >= 0 && page.blocks[prev].depth > depth {
                prev -= 1
            }
            guard prev >= 0, page.blocks[prev].depth == depth else { return }
            let end = subtreeEnd(in: page.blocks, startingAt: idx)
            let moving = Array(page.blocks[idx..<end])
            page.blocks.removeSubrange(idx..<end)
            page.blocks.insert(contentsOf: moving, at: prev)
        }
    }

    func moveDown(pageID: String, blockID: UUID) {
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else { return }
            let end = subtreeEnd(in: page.blocks, startingAt: idx)
            guard end < page.blocks.count, page.blocks[end].depth == page.blocks[idx].depth else { return }
            let nextEnd = subtreeEnd(in: page.blocks, startingAt: end)
            let moving = Array(page.blocks[idx..<end])
            page.blocks.removeSubrange(idx..<end)
            let newInsert = nextEnd - moving.count
            page.blocks.insert(contentsOf: moving, at: newInsert)
        }
    }

    @discardableResult
    func insertSibling(pageID: String, after blockID: UUID, text: String = "") -> UUID {
        let newBlock = BlockNode(text: text)
        var createdID = newBlock.id
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == blockID }) else {
                page.blocks.append(newBlock)
                return
            }
            let current = page.blocks[idx]
            let end = subtreeEnd(in: page.blocks, startingAt: idx)
            let insertAsChild = end > idx + 1 && !current.isCollapsed
            let depth = insertAsChild ? current.depth + 1 : current.depth
            let kind: BlockKind = current.kind == .todo ? .todo : .bullet
            let inserted = BlockNode(text: text, depth: depth, kind: kind)
            createdID = inserted.id
            let targetIndex = insertAsChild ? idx + 1 : end
            page.blocks.insert(inserted, at: targetIndex)
        }
        return createdID
    }

    @discardableResult
    func appendBlock(to pageID: String, text: String = "", depth: Int = 0, kind: BlockKind = .bullet) -> UUID {
        let block = BlockNode(text: text, depth: depth, kind: kind)
        mutatePage(pageID) { page in
            page.blocks.append(block)
        }
        return block.id
    }

    @discardableResult
    func appendChild(to pageID: String, parentID: UUID, text: String = "", kind: BlockKind = .bullet) -> UUID {
        let block = BlockNode(text: text, depth: 0, kind: kind)
        var createdID = block.id
        mutatePage(pageID) { page in
            guard let idx = page.blocks.firstIndex(where: { $0.id == parentID }) else { return }
            page.blocks[idx].isCollapsed = false
            let end = subtreeEnd(in: page.blocks, startingAt: idx)
            let inserted = BlockNode(text: text, depth: page.blocks[idx].depth + 1, kind: kind)
            createdID = inserted.id
            page.blocks.insert(inserted, at: end)
        }
        return createdID
    }

    @discardableResult
    func deleteBlock(pageID: String, blockID: UUID, recordUndo: Bool = true) -> UUID? {
        guard let existing = pages[pageID],
              let idx = existing.blocks.firstIndex(where: { $0.id == blockID })
        else { return nil }
        let previousBlocks = existing.blocks
        let end = subtreeEnd(in: existing.blocks, startingAt: idx)
        let removedCount = end - idx
        let focusID: UUID? = idx > 0 ? existing.blocks[idx - 1].id : (end < existing.blocks.count ? existing.blocks[end].id : nil)
        mutatePage(pageID) { page in
            page.blocks.removeSubrange(idx..<end)
        }
        if recordUndo && !existing.blocks[idx].text.trimmingCharacters(in: .whitespaces).isEmpty {
            let msg = removedCount > 1 ? "Deleted \(removedCount) blocks" : "Block deleted"
            saveUndo(message: msg, pageID: pageID, previousBlocks: previousBlocks)
        }
        return focusID
    }

    func commitBraindump(to pageID: String) {
        let nonEmpty = braindumpDraft.filter { !$0.isEmpty }
        guard !nonEmpty.isEmpty else { return }
        var normalized: [BlockNode] = []
        var previousDepth = 0
        for (i, item) in nonEmpty.enumerated() {
            let d = i == 0 ? 0 : min(item.depth, previousDepth + 1)
            normalized.append(
                BlockNode(
                    text: item.text.trimmingCharacters(in: .whitespaces),
                    depth: d,
                    kind: item.isTodo ? .todo : .bullet,
                    createdAt: .now
                )
            )
            previousDepth = d
        }
        mutatePage(pageID) { page in
            if let last = page.blocks.last, last.depth == 0, last.kind == .bullet,
               last.text.trimmingCharacters(in: .whitespaces).isEmpty {
                page.blocks[page.blocks.count - 1].text = normalized[0].text
                page.blocks[page.blocks.count - 1].kind = normalized[0].kind
                normalized.removeFirst()
            }
            page.blocks.append(contentsOf: normalized)
        }
        braindumpDraft = [DraftLineItem()]
        braindumpTargetPageID = nil
    }

    #if DEBUG
    private func loadMockSeed() {
        let seed = MockGraphSeed.make()
        for offset in -2...1 { registerDay(DateHelper.addingDays(offset)) }
        for var page in seed.pages {
            resolveSchedules(in: &page)
            pages[page.id] = page
        }
        recentPageIDs = seed.recents
    }
    #endif
}
