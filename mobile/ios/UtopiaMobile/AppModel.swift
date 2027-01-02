// The state one phone screen reads: today's note, the draft, the picker and the sync
// status. Every core call leaves the main actor (CoreClient), so a view never waits for the
// store or the relay (C5, AC-9.6).

import Foundation
import Observation

/// What the sync line in the header says (ios-prd IO-9). A wrong token is its own answer,
/// never "Offline" (AC-9.4).
enum SyncState: Equatable, Sendable {
    case off
    case syncing
    case synced
    case offline(queued: UInt32)
    case needsAuth
    case unsupported(version: UInt32)
    /// Pages that hold another device's changes which cannot apply yet, because that device
    /// has not sent this relay the earlier changes they build on. They are kept, not lost
    /// (§12.6, §2.3.7), so this is not "Synced" and not "Sync failed".
    case blocked(pages: UInt32)
    case failed(String)

    var text: String {
        switch self {
        case .off: "Not syncing"
        case .syncing: "Syncing…"
        case .synced: "Synced"
        case let .offline(queued):
            queued == 1 ? "Offline — 1 change queued" : "Offline — \(queued) changes queued"
        case .needsAuth: "Sign-in required"
        case let .unsupported(version):
            version > 0 ? "Update the app (relay v\(version))" : "Update the app"
        case let .blocked(pages):
            pages == 1
                ? "1 page waits for changes from another device"
                : "\(pages) pages wait for changes from another device"
        case let .failed(message): message
        }
    }
}

/// Where the caret should go after a change, in UTF-16 units of one draft line.
struct CaretRequest: Equatable, Sendable {
    var line: UUID
    var offset: Int
    var token = UUID()
}

@MainActor
@Observable
final class AppModel {
    enum Phase: Equatable {
        case launching
        case setup
        case locked
        case ready
    }

    enum Picker: Equatable {
        case link
        case date
    }

    private(set) var phase: Phase = .launching
    private(set) var today: PageView?
    private(set) var earlier: [PageView] = []
    private(set) var syncState: SyncState = .off
    private(set) var errorMessage: String?
    private(set) var sending = false
    private(set) var recentPages: [PageRef] = []
    /// The entry the log scrolls to after a Send (§4.4).
    private(set) var lastSentEntry: String?
    private(set) var pageRevision = 0

    private(set) var target: DraftTarget = .today
    private(set) var targetTitle = ""
    var quickFindOpen = false
    var composerExpanded = false

    /// The draft lines, kept after each change (rule 7).
    var draft = DraftStore.load()
    var activeLine: UUID?
    var caretRequest: CaretRequest?
    var picker: Picker?

    /// The chips for the active line (§4.6), and the line they belong to.
    private(set) var suggestions: [TitleMatch] = []
    private(set) var dateSuggestions: [DateMatch] = []
    private(set) var suggestionLine: UUID?
    /// The drawn pieces of each draft line: plain runs and accepted links (C1, AC-4.1).
    private(set) var lineParts: [UUID: [TextPart]] = [:]

    let editor = GraphStore(seed: false)
    private var core: CoreClient?
    private var settings = SyncSettings.load()
    private var syncTask: Task<Void, Never>?
    private var syncAgain = false
    private var suggestionTask: Task<Void, Never>?
    private var composingLines: Set<UUID> = []
    private var caretOffsets: [UUID: Int] = [:]
    private let work = LineWork()
    #if DEBUG
    private var fixture: PreviewFixture?
    #endif

    var isTodayTarget: Bool { target == .today }

    var sendLabel: String { isTodayTarget ? "Add to today" : "Add to this block" }

    var hasSuggestions: Bool { !suggestions.isEmpty || !dateSuggestions.isEmpty }

    var isConfigured: Bool { core != nil }
    var canSync: Bool { settings.isConfigured }
    var shortcutClient: CoreClient? { core }

    var activeIndex: Int? {
        guard let activeLine else { return nil }
        return draft.index(of: activeLine)
    }

    // MARK: - Launch

    func launch() async {
        #if DEBUG
        if fixture != nil { return }
        #endif
        ShortcutRuntime.shared.attach(self)
        errorMessage = nil
        let exists = FileManager.default.fileExists(atPath: Paths.graph.path)
        guard exists else {
            // A phone with no graph asks first, and writes nothing (AC-2.4, AC-10.1).
            phase = .setup
            return
        }
        do {
            try await openGraph(passphrase: Keychain.get(Keychain.databasePassphrase))
        } catch FfiError.Locked {
            phase = .locked
        } catch {
            errorMessage = Self.describe(error)
            phase = .setup
        }
    }

    /// "Start a new graph" (AC-10.1): the file is made, the Today screen opens.
    func startNewGraph() async {
        do {
            try await openGraph(passphrase: nil)
        } catch {
            errorMessage = Self.describe(error)
        }
    }

    /// "Connect to my graph" (AC-10.2): the relay settings and the secrets are kept, one sync
    /// brings the Mac's pages, then Today opens.
    func connect(relayURL: String, graphID: String, token: String, passphrase: String, databasePassphrase: String?) async {
        settings = SyncSettings(relayURL: relayURL.trimmingCharacters(in: .whitespaces), graphID: graphID.trimmingCharacters(in: .whitespaces))
        settings.save()
        do {
            try Keychain.set(Keychain.relayToken, token)
            try Keychain.set(Keychain.e2ePassphrase, passphrase)
            if let databasePassphrase, !databasePassphrase.isEmpty {
                try Keychain.set(Keychain.databasePassphrase, databasePassphrase)
            }
        } catch {
            errorMessage = Self.describe(error)
            return
        }
        await startNewGraph()
    }

    func unlock(passphrase: String) async {
        do {
            try await openGraph(passphrase: passphrase)
        } catch {
            errorMessage = "That passphrase does not open this graph."
            return
        }
        do {
            try Keychain.set(Keychain.databasePassphrase, passphrase)
        } catch {
            errorMessage = Self.describe(error)
        }
    }

    private func openGraph(passphrase: String?) async throws {
        ShortcutRuntime.shared.attach(self)
        let client = try await CoreClient.open(path: Paths.graph.path, passphrase: passphrase)
        core = client
        editor.model = self
        editor.repository = EditorRepository(client: client)
        editor.restoreDraft()
        await editor.reload()
        phase = .ready
        UtopiaShortcuts.updateAppShortcutParameters()
        await refresh()
        await syncNow()
    }

    func reloadAfterShortcut() async {
        pageRevision += 1
        await refresh()
        await editor.reload()
        await syncNow()
    }

    // MARK: - Reading

    func refresh() async {
        guard let core else { return }
        do {
            let day = try await core.today()
            today = day
            if let date = day.date {
                earlier = try await core.daysBefore(date, count: 1)
            }
            if draft.lines.isEmpty {
                draft = Draft()
            }
            if activeLine == nil || draft.index(of: activeLine!) == nil {
                // A draft that was not sent keeps its caret at the end of its last line
                // (AC-2.5), so the next thought continues it.
                if let last = draft.lines.last {
                    focusLine(last.id, at: last.text.utf16.count)
                }
            }
            for line in draft.lines where !line.text.isEmpty {
                refreshParts(for: line)
                absorbTypedLinks(in: line.id)
            }
        } catch {
            errorMessage = Self.describe(error)
        }
    }

    func page(_ id: String) async -> PageView? {
        #if DEBUG
        if let fixture { return fixture.pages[id] }
        #endif
        return try? await core?.page(id)
    }

    func backlinks(_ id: String) async -> [(pageTitle: String, hits: [RefView])] {
        let found: [RefView]?
        #if DEBUG
        if let fixture {
            found = fixture.backlinks[id] ?? []
        } else {
            found = try? await core?.backlinks(id)
        }
        #else
        found = try? await core?.backlinks(id)
        #endif
        guard let refs = found else { return [] }
        var order: [String] = []
        var grouped: [String: [RefView]] = [:]
        for ref in refs {
            if grouped[ref.pageId] == nil {
                order.append(ref.pageId)
            }
            grouped[ref.pageId, default: []].append(ref)
        }
        return order.map { (grouped[$0]?.first?.pageTitle ?? "", grouped[$0] ?? []) }
    }

    func search(_ words: String) async -> SearchResults? {
        #if DEBUG
        if let fixture { return fixture.search(words) }
        #endif
        return try? await core?.search(words)
    }

    func recent() async -> [PageRef] {
        #if DEBUG
        if let fixture { return fixture.recent }
        #endif
        return (try? await core?.recentPages()) ?? []
    }

    func refreshRecents() async {
        recentPages = await recent()
    }

    func setTarget(_ next: DraftTarget, title: String = "") {
        targetTitle = title
        guard next != target else { return }
        DraftStore.save(draft, for: target)
        suggestionTask?.cancel()
        composingLines.removeAll()
        work.removeAll()
        caretOffsets = [:]
        lineParts = [:]
        suggestions = []
        dateSuggestions = []
        suggestionLine = nil
        picker = nil
        errorMessage = nil
        target = next
        draft = DraftStore.load(for: next)
        activeLine = nil
        if let last = draft.lines.last {
            focusLine(last.id, at: last.text.utf16.count)
        }
        for line in draft.lines where !line.text.isEmpty {
            refreshParts(for: line)
            absorbTypedLinks(in: line.id)
        }
    }

    // MARK: - The draft

    func focusLine(_ id: UUID?, at offset: Int?) {
        activeLine = id
        if let id, let offset {
            caretRequest = CaretRequest(line: id, offset: offset)
        }
        refreshSuggestions()
    }

    func caretMoved(in id: UUID, at offset: Int) {
        caretOffsets[id] = offset
        if activeLine != id {
            focusLine(id, at: nil)
        }
    }

    func setText(_ text: String, composing: Bool = false, edit: LineEdit? = nil, for id: UUID) {
        guard let index = draft.index(of: id) else { return }
        let oldText = draft.lines[index].text
        let links = draft.lines[index].links
        draft.lines[index].text = text
        if Array(oldText.utf16) != Array(text.utf16) {
            let change: LineEdit
            if let edit, edit.matches(text, oldText: oldText) {
                change = edit
            } else {
                change = Self.fallbackEdit(oldText, text, links: links.map(\.accepted))
            }
            draft.lines[index].links = rebaseLinks(
                textBefore: oldText,
                editStart: UInt32(max(0, change.start)),
                editRemovedLen: UInt32(max(0, change.removed)),
                replacement: change.replacement,
                links: links.map(\.accepted)
            ).map(DraftLink.init)
        }
        draft.lines[index].dropStaleLinks()
        draft.applyDepthRule()
        if composing {
            composingLines.insert(id)
        } else {
            composingLines.remove(id)
        }
        if links != draft.lines[index].links {
            lineParts[id] = nil
        }
        DraftStore.save(draft, for: target)
        refreshParts(for: draft.lines[index])
        refreshSuggestions()
        if !composing {
            absorbTypedLinks(in: id)
        }
    }

    private static func fallbackEdit(_ old: String, _ new: String, links: [AcceptedLink]) -> LineEdit {
        let edit = editBetween(old: old, new: new, links: links)
        return LineEdit(
            start: Int(edit.start),
            removed: Int(edit.removed),
            replacement: edit.replacement
        )
    }

    /// Rule 3: Return makes a new line below and puts the caret in it.
    func newLine(after id: UUID) -> UUID? {
        guard let index = draft.index(of: id) else { return nil }
        let newIndex = draft.newLine(after: index)
        DraftStore.save(draft, for: target)
        let line = draft.lines[newIndex]
        focusLine(line.id, at: 0)
        return line.id
    }

    /// A paste of several lines (§7): each line becomes a line of the draft, and leading tabs
    /// or two-space steps become its depth. The depth rule then applies as after any change.
    func pasteLines(_ texts: [String], after id: UUID) {
        guard let index = draft.index(of: id) else { return }
        let base = draft.lines[index]
        var inserted: [DraftLine] = []
        for (offset, raw) in texts.enumerated() {
            let line = raw.replacingOccurrences(of: "\t", with: "  ")
            let spaces = line.prefix { $0 == " " }.count
            let text = String(line.dropFirst(spaces))
            var depth = base.depth + spaces / 2
            // The first pasted line continues the active line, so it keeps its depth.
            if offset == 0 {
                depth = base.depth
            }
            inserted.append(DraftLine(text: text, depth: depth, todo: base.todo))
        }
        guard !inserted.isEmpty else { return }
        if base.isEmpty {
            draft.lines.remove(at: index)
            composingLines.remove(base.id)
            work.remove(base.id)
            draft.lines.insert(contentsOf: inserted, at: index)
        } else {
            draft.lines.insert(contentsOf: inserted, at: index + 1)
        }
        draft.applyDepthRule()
        for line in inserted {
            guard let at = draft.index(of: line.id) else { continue }
            draft.lines[at].dropStaleLinks()
            refreshParts(for: draft.lines[at])
            absorbTypedLinks(in: line.id)
        }
        DraftStore.save(draft, for: target)
        let last = inserted.last
        if let last, let at = draft.index(of: last.id) {
            focusLine(last.id, at: draft.lines[at].text.utf16.count)
        }
    }

    /// Rule 4: delete at the start of an empty line.
    func deleteEmptyLine(_ id: UUID) {
        guard let index = draft.index(of: id) else { return }
        guard let next = draft.deleteEmptyLine(at: index) else { return }
        composingLines.remove(id)
        work.remove(id)
        DraftStore.save(draft, for: target)
        focusLine(next.id, at: next.caretAtEnd ? endOf(next.id) : nil)
    }

    func deeper() {
        guard let index = activeIndex else { return }
        draft.deeper(index)
        persistAndPaint()
    }

    func shallower() {
        guard let index = activeIndex else { return }
        draft.shallower(index)
        persistAndPaint()
    }

    func toggleTodo() {
        guard let index = activeIndex else { return }
        draft.lines[index].todo.toggle()
        persistAndPaint()
    }

    var canGrowActive: Bool { activeIndex.map(draft.canGrow) ?? false }
    var canShrinkActive: Bool { activeIndex.map(draft.canShrink) ?? false }
    var activeIsTodo: Bool { activeIndex.map { draft.lines[$0].todo } ?? false }
    var canSend: Bool { !draft.isEmptyText && !sending }

    private func persistAndPaint() {
        DraftStore.save(draft, for: target)
        refreshSuggestions()
        if let index = activeIndex {
            refreshParts(for: draft.lines[index])
        }
    }

    private func endOf(_ id: UUID) -> Int? {
        guard let index = draft.index(of: id) else { return nil }
        return draft.lines[index].text.utf16.count
    }

    // MARK: - Suggestions (§4.6)

    private func refreshSuggestions() {
        suggestionTask?.cancel()
        guard let index = activeIndex else {
            suggestions = []
            dateSuggestions = []
            suggestionLine = nil
            return
        }
        let line = draft.lines[index]
        suggestionLine = line.id
        guard let core, !line.text.isEmpty else {
            suggestions = []
            dateSuggestions = []
            return
        }
        let links = line.links.map(\.accepted)
        suggestionTask = Task { [weak self] in
            let foundTitles = (try? await core.titleSuggestions(line.text, accepted: links)) ?? []
            let foundDates = (try? await core.dateSuggestions(line.text, accepted: links)) ?? []
            guard !Task.isCancelled, let self, self.activeLine == line.id else { return }
            self.suggestions = foundTitles
            self.dateSuggestions = foundDates
        }
    }

    /// The words stay as typed and show in link colour; only the range is recorded (§4.6).
    func acceptSuggestion(_ match: TitleMatch) {
        guard let index = activeIndex else { return }
        draft.lines[index].links.append(
            DraftLink(title: match.title, start: Int(match.start), end: Int(match.end))
        )
        DraftStore.save(draft, for: target)
        refreshParts(for: draft.lines[index])
        refreshSuggestions()
        absorbTypedLinks(in: draft.lines[index].id)
    }

    func acceptDate(_ match: DateMatch) {
        guard let index = activeIndex else { return }
        draft.lines[index].links.append(
            DraftLink(
                title: match.title,
                start: Int(match.start),
                end: Int(match.end),
                day: match.day,
                words: match.words
            )
        )
        DraftStore.save(draft, for: target)
        refreshParts(for: draft.lines[index])
        refreshSuggestions()
        absorbTypedLinks(in: draft.lines[index].id)
    }

    // MARK: - The page picker (§4.6)

    func showPicker(_ which: Picker) {
        picker = which
        if which == .link {
            Task { recentPages = await recent() }
        }
    }

    func closePicker() { picker = nil }

    /// Insert a page title at the caret of the active line as an accepted link, with a space
    /// after it (AC-4.5, AC-4.6). No page is made here: the Send makes it (AC-4.6).
    func insertLink(title: String) {
        guard let index = activeIndex else { return }
        let line = draft.lines[index]
        let caret = min(caretOffsets[line.id] ?? line.text.utf16.count, line.text.utf16.count)
        let text = line.text
        let at = text.utf16.index(text.utf16.startIndex, offsetBy: caret)
        var updated = text
        updated.insert(contentsOf: title + " ", at: at)
        draft.lines[index].text = updated
        draft.lines[index].links = rebaseLinks(
            textBefore: text,
            editStart: UInt32(caret),
            editRemovedLen: 0,
            replacement: title + " ",
            links: line.links.map(\.accepted)
        ).map(DraftLink.init)
        draft.lines[index].links.append(
            DraftLink(title: title, start: caret, end: caret + title.utf16.count)
        )
        DraftStore.save(draft, for: target)
        refreshParts(for: draft.lines[index])
        absorbTypedLinks(in: line.id)
        picker = nil
        focusLine(line.id, at: caret + title.utf16.count + 1)
    }

    /// The title of a day as this graph writes it, for the Date control (AC-4.9).
    func title(forISODate iso: String) async -> String {
        if let day = try? await core?.day(iso), !day.title.isEmpty {
            return day.title
        }
        return iso
    }

    func sqlDate(_ date: Date) -> String {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .current
        let parts = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", parts.year ?? 1970, parts.month ?? 1, parts.day ?? 1)
    }

    // MARK: - Send (§4.5 rule 5)

    func send() async {
        guard let core, canSend else { return }
        sending = true
        defer { sending = false }
        await work.waitForAll()
        // Each line's links are written as `[[Title]]` by the core (C1, AC-4.1).
        var stored: [UUID: String] = [:]
        do {
            for line in draft.lines where !line.isEmpty {
                stored[line.id] = try await core.textWithLinks(line.text, links: line.links.map(\.accepted))
            }
            let outgoing = draft.outgoing { stored[$0.id] ?? $0.text }
            guard !outgoing.isEmpty else { return }
            switch target {
            case .today:
                let appended = try await core.appendOutline(outgoing)
                today = appended
                lastSentEntry = appended.entries.last?.id
            case let .block(_, blockID):
                let appended = try await core.appendChildren(blockID, lines: outgoing)
                if appended.id == today?.id {
                    today = appended
                }
            }
            pageRevision += 1
            composerExpanded = false
            draft = Draft()
            composingLines.removeAll()
            work.removeAll()
            DraftStore.save(draft, for: target)
            lineParts = [:]
            suggestions = []
            dateSuggestions = []
            focusLine(draft.lines.first?.id, at: 0)
            await refresh()
        } catch {
            errorMessage = Self.describe(error)
            return
        }
        await syncNow()
    }

    // MARK: - A to-do (§4.4, K9)

    func toggleTodo(block: BlockView) async {
        #if DEBUG
        if fixture != nil {
            paintTodo(block.id, done: !block.checked)
            return
        }
        #endif
        guard let core else { return }
        let done = !block.checked
        // The tick shows at once and does not wait for sync (AC-5.3).
        paintTodo(block.id, done: done)
        do {
            try await core.setTodoDone(block.id, done: done)
        } catch {
            paintTodo(block.id, done: block.checked)
            errorMessage = Self.describe(error)
            return
        }
        today = try? await core.today()
        pageRevision += 1
        await syncNow()
    }

    private func paintTodo(_ blockID: String, done: Bool) {
        guard var day = today else { return }
        for i in day.blocks.indices where day.blocks[i].id == blockID {
            day.blocks[i].checked = done
        }
        today = day
    }

    // MARK: - Sync (IO-9)

    func syncNow() async {
        guard let core else { return }
        guard canSync else {
            syncState = .off
            return
        }
        guard syncTask == nil else {
            syncAgain = true
            return
        }
        syncState = .syncing
        syncTask = Task { [weak self] in
            let outcome: SyncOutcome?
            do {
                outcome = try await core.sync(self?.settings ?? SyncSettings())
            } catch {
                outcome = nil
                self?.syncState = .failed(Self.describe(error))
            }
            guard let self else { return }
            if let outcome {
                await self.apply(outcome, from: core)
            }
            self.syncTask = nil
            if self.syncAgain {
                self.syncAgain = false
                await self.syncNow()
            }
        }
    }

    func finishSyncing() async {
        await syncNow()
        await syncTask?.value
    }

    private func apply(_ outcome: SyncOutcome, from core: CoreClient) async {
        switch outcome {
        case .synced:
            syncState = .synced
            await reloadAfterSync(from: core)
        case let .partial(summary, _, blocked):
            // A round that applied most pages still changed the graph, but it is not
            // "Synced": a failed page or a page that waits must show (§12.6).
            syncState = Self.partialState(failed: summary.failed, blocked: blocked)
            await reloadAfterSync(from: core)
        case let .offline(queued):
            syncState = .offline(queued: queued)
        case .needsAuth:
            syncState = .needsAuth
        case let .unsupported(version):
            syncState = .unsupported(version: version)
        case .busy:
            break
        case let .localError(message):
            syncState = .failed(message)
        }
    }

    private func reloadAfterSync(from core: CoreClient) async {
        // A remote copy replaces the draft for the day, so read it again.
        if let day = try? await core.today() {
            today = day
            if let date = day.date, let before = try? await core.daysBefore(date, count: 1) {
                earlier = before
            }
        }
        pageRevision += 1
        await refreshRecents()
        await editor.reload()
    }

    @discardableResult
    func setSync(relayURL: String, graphID: String, token: String, passphrase: String) -> Bool {
        settings = SyncSettings(
            relayURL: relayURL.trimmingCharacters(in: .whitespaces),
            graphID: graphID.trimmingCharacters(in: .whitespaces)
        )
        settings.save()
        do {
            try Keychain.set(Keychain.relayToken, token)
            try Keychain.set(Keychain.e2ePassphrase, passphrase)
            return true
        } catch {
            errorMessage = Self.describe(error)
            return false
        }
    }

    // MARK: - Parts for the draft

    private func refreshParts(for line: DraftLine) {
        guard let core else { return }
        let text = line.text
        let links = line.links
        let accepted = links.map(\.accepted)
        let id = line.id
        Task { [weak self] in
            guard let parts = try? await core.draftParts(text, links: accepted) else { return }
            guard let self, let at = self.draft.index(of: id),
                  self.draft.lines[at].text == text, self.draft.lines[at].links == links
            else { return }
            self.lineParts[id] = parts
            self.dropStaleDateLinks(in: id, parts: parts)
        }
    }

    private func absorbTypedLinks(in id: UUID) {
        guard let core, let index = draft.index(of: id) else { return }
        let text = draft.lines[index].text
        let links = draft.lines[index].links
        let caret = caretOffsets[id].map { UInt32(max(0, $0)) }
        work.enqueue(for: id) { [weak self] in
            guard let absorbed = try? await core.absorbTypedLinks(
                text,
                links: links.map(\.accepted),
                caret: caret
            ), absorbed.text != text
            else { return }
            guard let self, !self.composingLines.contains(id),
                  let at = self.draft.index(of: id),
                  self.draft.lines[at].text == text, self.draft.lines[at].links == links
            else { return }
            self.lineParts[id] = nil
            self.draft.lines[at].text = absorbed.text
            self.draft.lines[at].links = absorbed.links.map { DraftLink($0) }
            self.draft.lines[at].dropStaleLinks()
            let unchangedCaret = self.caretOffsets[id].map { UInt32(max(0, $0)) } == caret
            if self.activeLine == id, let newCaret = absorbed.caret, unchangedCaret {
                self.caretOffsets[id] = Int(newCaret)
                self.caretRequest = CaretRequest(line: id, offset: Int(newCaret))
            }
            DraftStore.save(self.draft, for: self.target)
            self.refreshParts(for: self.draft.lines[at])
            self.refreshSuggestions()
        }
    }

    private func dropStaleDateLinks(in id: UUID, parts: [TextPart]) {
        guard let index = draft.index(of: id) else { return }
        let before = draft.lines[index].links.count
        draft.lines[index].links.removeAll { link in
            guard link.day != nil else { return false }
            return !parts.contains {
                $0.kind == .date && Int($0.start) == link.start && Int($0.end) == link.end
            }
        }
        guard draft.lines[index].links.count != before else { return }
        DraftStore.save(draft, for: target)
        refreshSuggestions()
    }

    // MARK: - Errors

    /// The header state for a round that applied but left pages failed or waiting.
    static func partialState(failed: UInt32, blocked: UInt32) -> SyncState {
        if failed > 0 {
            return .failed(failed == 1 ? "1 page could not sync" : "\(failed) pages could not sync")
        }
        return blocked > 0 ? .blocked(pages: blocked) : .synced
    }

    nonisolated static func describe(_ error: any Error) -> String {
        if let ffi = error as? FfiError {
            switch ffi {
            case .Locked: return "This graph is encrypted. Its passphrase is missing or wrong."
            case let .NotFound(message): return "Not found: \(message)"
            case let .Invalid(message): return message
            case let .Sync(message): return "Sync: \(message)"
            case let .Internal(message): return message
            }
        }
        return error.localizedDescription
    }
}

#if DEBUG
struct PreviewFixture {
    var pages: [String: PageView] = [:]
    var backlinks: [String: [RefView]] = [:]
    var recent: [PageRef] = []

    func search(_ words: String) -> SearchResults {
        let needle = words.lowercased()
        let found = pages.values
            .filter { $0.title.lowercased().contains(needle) }
            .sorted { $0.title < $1.title }
            .map { PageRef(id: $0.id, title: $0.title, date: $0.date) }
        let hits = pages.values.sorted { $0.title < $1.title }.flatMap { page in
            page.blocks
                .filter { $0.plain.lowercased().contains(needle) }
                .map { SearchHit(pageId: page.id, pageTitle: page.title, blockId: $0.id, text: $0.plain) }
        }
        return SearchResults(pages: found, blocks: hits)
    }
}

extension AppModel {
    static func preview(
        phase: Phase = .ready,
        today: PageView? = PreviewData.today,
        earlier: [PageView] = [PreviewData.yesterday],
        syncState: SyncState = .synced,
        draft: Draft = PreviewData.draft,
        suggestions: [TitleMatch] = [],
        picker: Picker? = nil,
        errorMessage: String? = nil,
        target: DraftTarget = .today,
        targetTitle: String = "",
        quickFindOpen: Bool = false,
        fixture: PreviewFixture = PreviewData.fixture
    ) -> AppModel {
        let model = AppModel()
        model.fixture = fixture
        model.phase = phase
        model.today = today
        model.earlier = earlier
        model.syncState = syncState
        model.draft = draft
        model.activeLine = draft.lines.last?.id
        model.suggestions = suggestions
        model.suggestionLine = suggestions.isEmpty ? nil : draft.lines.last?.id
        model.picker = picker
        model.errorMessage = errorMessage
        model.recentPages = fixture.recent
        model.target = target
        model.targetTitle = targetTitle
        model.quickFindOpen = quickFindOpen
        return model
    }
}
#endif
