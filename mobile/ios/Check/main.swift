// Runs the generated Swift bindings against the real Rust core (no UI): the same calls the
// app makes. Built and run by `cargo run -p xtask -- mobile`.

import Foundation

func check(_ cond: Bool, _ what: String) {
    if !cond {
        FileHandle.standardError.write("FAIL: \(what)\n".data(using: .utf8)!)
        exit(1)
    }
    print("ok: \(what)")
}

let matchingEdit = LineEdit(start: 0, removed: 0, replacement: "X")
check(matchingEdit.matches("Xabc", oldText: "abc"), "a matching edit is accepted")
check(!matchingEdit.matches("Zabc", oldText: "abc"), "a stale edit is rejected")
check(
    LineEdit(start: 5, removed: 0, replacement: "x").applied(to: "abc") == nil,
    "an edit past the end of the line is rejected"
)
let dir = FileManager.default.temporaryDirectory.appendingPathComponent("utopia-check-\(getpid())")
try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
let path = dir.appendingPathComponent("m.utopia").path
let g = try Graph.open(path: path, passphrase: nil)
try g.setToday(date: "2026-11-02")
let day = try g.today()
check(day.title == "November 2nd, 2026", "today's page from Swift")
check(!day.exists && day.blocks.isEmpty, "a visit makes no page (FR-1.2, AC-1.3)")
_ = try g.appendOutline(lines: [OutlineLine(text: "Call [[Dana]] from the phone", depth: 0, todo: false)])
_ = try g.appendOutline(lines: [
    OutlineLine(text: "Meeting with Dana", depth: 0, todo: false),
    OutlineLine(text: "Budget is approved", depth: 1, todo: true),
])
let written = try g.today()
check(written.exists, "the first Send makes the day")
check(written.blocks.count == 3, "the outline lands as blocks, one write")
check(written.blocks[2].depth == 1 && written.blocks[2].kind == "todo", "a line keeps its depth and its to-do")
check(written.blocks[0].parts.contains { $0.kind == .page }, "the link is a part the app can draw")
let dana = try g.findPage(title: "dana")
check(dana != nil, "a link created its page")
let danaRefs = try g.backlinks(pageId: dana!.id)
check(danaRefs.count == 1, "backlinks over FFI")
check(danaRefs[0].kind == "bullet" && danaRefs[0].headingLevel == 0 && !danaRefs[0].checked, "a reference names its kind and done state")
check(try g.searchTitles(query: "Da", limit: 5) == ["Dana"], "title search for [[")

// Suggestions and the text a link writes (AC-4.1, AC-4.11).
let matches = try g.titleSuggestions(text: "Lunch with dana", accepted: [], limit: 6)
check(matches.count == 1 && matches[0].title == "Dana", "a title in a line is suggested")
let stored = try g.textWithLinks(
    text: "Lunch with dana",
    links: [AcceptedLink(title: matches[0].title, start: matches[0].start, end: matches[0].end, day: nil, words: nil, typed: false)]
)
check(stored == "Lunch with [[Dana]]", "an accepted link is written in the page's spelling")
let stale = try g.textWithLinks(
    text: "Lunch with Dan",
    links: [AcceptedLink(title: "Dana", start: 11, end: 15, day: nil, words: nil, typed: false)]
)
check(stale == "Lunch with Dan", "a changed word is plain text")
let parts = try g.draftParts(
    text: "Lunch with dana",
    links: [AcceptedLink(title: "Dana", start: 11, end: 15, day: nil, words: nil, typed: false)]
)
check(parts.contains { $0.kind == .page }, "a draft line draws its link")

try g.setToday(date: "2026-11-03")
let dates = try g.dateSuggestions(text: "call Ana tomorrow", accepted: [], limit: 6)
check(dates.count == 1 && dates[0].words == "tomorrow", "a date phrase is a suggestion")
check(dates[0].title == "November 4th, 2026", "the chip names the day's title")
check(dates[0].day == "2026-11-04", "the chip carries the day it resolved to")
let dateLink = AcceptedLink(
    title: dates[0].title,
    start: dates[0].start,
    end: dates[0].end,
    day: dates[0].day,
    words: dates[0].words,
    typed: false
)
let dateText = try g.textWithLinks(text: "call Ana tomorrow", links: [dateLink])
check(dateText == "call Ana [[November 4th, 2026]]", "an accepted date is written as its day's title")
let dateParts = try g.draftParts(text: "call Ana tomorrow", links: [dateLink])
check(dateParts.contains { $0.kind == .date && $0.text == "tomorrow" }, "a date link draws the typed words")
try g.setToday(date: "2026-11-10")
check(
    try g.textWithLinks(text: "call Ana tomorrow", links: [dateLink]) == "call Ana [[November 4th, 2026]]",
    "a Send a week later keeps the day the chip was tapped for"
)
let staleDate = try g.textWithLinks(
    text: "call Ana next fri",
    links: [
        AcceptedLink(
            title: dates[0].title,
            start: dates[0].start,
            end: dates[0].end,
            day: "2026-11-04",
            words: "tomorrow",
            typed: false
        )
    ]
)
check(staleDate == "call Ana next fri", "changed date words are plain text")
let grown = try g.textWithLinks(text: "call Ana tomorrows", links: [dateLink])
check(grown == "call Ana tomorrows", "a word that grows past the range drops the link")
let nextWeekLink = AcceptedLink(
    title: "November 10th, 2026",
    start: 0,
    end: 9,
    day: "2026-11-10",
    words: "next week",
    typed: false
)
let rebased = rebaseLinks(
    textBefore: "next week",
    editStart: 0,
    editRemovedLen: 0,
    replacement: "Call Ana ",
    links: [nextWeekLink]
)
check(
    rebased.count == 1 && rebased[0].start == 9 && rebased[0].end == 18,
    "editing the prefix moves the accepted range"
)
check(
    try g.textWithLinks(text: "Call Ana next week", links: rebased) == "Call Ana [[November 10th, 2026]]",
    "editing the prefix keeps the accepted day"
)
let emojiDate = AcceptedLink(
    title: "December 4th, 2026",
    start: 3,
    end: 12,
    day: "2026-12-04",
    words: "next week",
    typed: false
)
let emojiEdit = editBetween(
    old: "\u{1F600} next week",
    new: "\u{1F601} next week",
    links: [emojiDate]
)
check(
    emojiEdit.start == 0 && emojiEdit.removed == 2 && emojiEdit.replacement == "\u{1F601}",
    "an emoji edit is one scalar-wide edit"
)
let emojiRebased = rebaseLinks(
    textBefore: "\u{1F600} next week",
    editStart: emojiEdit.start,
    editRemovedLen: emojiEdit.removed,
    replacement: emojiEdit.replacement,
    links: [emojiDate]
)
check(
    emojiRebased.count == 1 && emojiRebased[0].start == 3 && emojiRebased[0].end == 12,
    "an emoji edit before an accepted date keeps its range"
)
check(
    try g.textWithLinks(text: "\u{1F601} next week", links: emojiRebased) == "\u{1F601} [[December 4th, 2026]]",
    "an emoji edit before an accepted date keeps the day"
)
check(
    try g.dateSuggestions(text: "`next week` and next week", accepted: [], limit: 6).map(\.words) == ["next week"],
    "a date inside inline code is no chip"
)
check(
    try g.dateSuggestions(text: "🙂 tomorrow", accepted: [], limit: 6).first?.start == 3,
    "a date after an emoji keeps UTF-16 offsets"
)
check(try g.dateSuggestions(text: "26", accepted: [], limit: 6).isEmpty, "a bare number is no date")
check(try g.dateSuggestions(text: "may", accepted: [], limit: 6).isEmpty, "a bare month is no date")
check(try g.dateSuggestions(text: "in May. 5 of us", accepted: [], limit: 6).isEmpty, "punctuation does not join a date")

let absorbed = try g.absorbTypedLinks(text: "see [[dana]] today", links: [], caret: nil)
check(absorbed.text == "see dana today", "a pasted [[Title]] loses its brackets (AC-4.14)")
check(
    absorbed.links.count == 1 && absorbed.links[0].title == "dana",
    "the typed link is accepted (AC-4.14)"
)
check(absorbed.links[0].start == 4 && absorbed.links[0].end == 8, "the typed link covers its words")
check(
    try g.textWithLinks(text: absorbed.text, links: absorbed.links) == "see [[dana]] today",
    "Send writes the typed link exactly as typed"
)
check(
    try g.draftParts(text: absorbed.text, links: absorbed.links).contains { $0.kind == .page },
    "the typed link draws in the link colour"
)
let fresh = try g.absorbTypedLinks(text: "[[Fresh Page]]", links: [], caret: nil)
check(fresh.text == "Fresh Page" && fresh.links.count == 1, "a link to a new page loses its brackets")
check(try g.findPage(title: "Fresh Page") == nil, "the page is not made before Send (AC-4.6)")
check(
    try g.textWithLinks(text: fresh.text, links: fresh.links) == "[[Fresh Page]]",
    "Send writes the link that makes the page"
)
let incomplete = try g.absorbTypedLinks(text: "[[Utopia", links: [], caret: nil)
check(incomplete.text == "[[Utopia" && incomplete.links.isEmpty, "an incomplete [[ stays as typed")
let relative = try g.absorbTypedLinks(text: "call [[tomorrow]]", links: [], caret: nil)
check(relative.links[0].day == "2026-11-11", "a relative date in brackets is a date link (AC-4.12)")
check(
    try g.textWithLinks(text: relative.text, links: relative.links)
        == "call [[November 11th, 2026]]",
    "a relative date link is written as its day's title"
)
let iso = try g.absorbTypedLinks(text: "[[2026-11-26]]", links: [], caret: nil)
check(
    try g.textWithLinks(text: iso.text, links: iso.links) == "[[2026-11-26]]",
    "an ISO date in brackets stays exactly as typed (AC-4.14)"
)
let typedLink = try g.absorbTypedLinks(text: "[[Utopia]] sync", links: [], caret: nil)
let rebasedTyped = rebaseLinks(
    textBefore: "Utopia sync",
    editStart: 0,
    editRemovedLen: 0,
    replacement: "Plan ",
    links: typedLink.links
)
check(
    try g.textWithLinks(text: "Plan Utopia sync", links: rebasedTyped)
        == "Plan [[Utopia]] sync",
    "an edit before a typed link shifts its range (AC-4.14)"
)
let typo = try g.absorbTypedLinks(text: "[[Utopai]]", links: [], caret: nil)
let fixed = rebaseLinks(
    textBefore: "Utopai",
    editStart: 4,
    editRemovedLen: 2,
    replacement: "ia",
    links: typo.links
)
check(
    try g.textWithLinks(text: "Utopia", links: fixed) == "[[Utopia]]",
    "a typo fix inside a typed link keeps it verbatim (AC-4.14)"
)
let adjacent = try g.absorbTypedLinks(text: "[[tomorrow]][[Dana]]", links: [], caret: nil)
check(adjacent.links.count == 2, "both adjacent pasted links are absorbed (AC-4.14)")
check(
    adjacent.links[0].day == "2026-11-11" && adjacent.links[1].day == nil,
    "the adjacent relative date stays a date and the name a page (AC-4.14)"
)
let adjacentStored = try g.textWithLinks(text: adjacent.text, links: adjacent.links)
check(
    adjacentStored.contains("]][[") && adjacentStored.hasSuffix("[[Dana]]"),
    "both adjacent pasted links survive Send (AC-4.14)"
)
let chipDana = AcceptedLink(title: "Dana", start: 11, end: 15, day: nil, words: nil, typed: false)
let shiftedDana = rebaseLinks(
    textBefore: "Lunch with dana",
    editStart: 0,
    editRemovedLen: 0,
    replacement: "Ana ",
    links: [chipDana]
)
let chipAna = AcceptedLink(title: "Ana", start: 0, end: 3, day: nil, words: nil, typed: false)
check(
    try g.textWithLinks(text: "Ana Lunch with dana", links: shiftedDana + [chipAna])
        == "[[Ana]] Lunch with [[Dana]]",
    "a chip accepted after a prefix insertion keeps both links (AC-4.14)"
)
let plainLine = try g.absorbTypedLinks(text: "no brackets here", links: [], caret: nil)
check(
    plainLine.text == "no brackets here",
    "the core returns a line without links unchanged (AC-4.14)"
)

let grownLink = AcceptedLink(title: "Dana", start: 11, end: 15, day: nil, words: nil, typed: false)
check(
    try g.draftParts(text: "Lunch with dana today", links: [grownLink])
        .contains { $0.kind == .page },
    "a chip link stays coloured when the line grows after it (AC-4.1)"
)
check(
    try g.textWithLinks(text: "Lunch with dana today", links: [grownLink])
        == "Lunch with [[Dana]] today",
    "and Send writes the same link"
)

let pickerLink = AcceptedLink(title: "Dana", start: 4, end: 8, day: nil, words: nil, typed: false)
check(
    try g.draftParts(text: "Ask Dana ", links: [pickerLink]).contains { $0.kind == .page },
    "a page from the picker draws as a link (AC-4.5)"
)
check(
    try g.textWithLinks(text: "Ask Dana ", links: [pickerLink]) == "Ask [[Dana]] ",
    "a page from the picker is written as a link (AC-4.5)"
)
let pickerDay = AcceptedLink(title: "November 22nd, 2026", start: 5, end: 24, day: nil, words: nil, typed: false)
check(
    try g.draftParts(text: "Call November 22nd, 2026 ", links: [pickerDay])
        .contains { $0.kind == .page },
    "a day from the picker draws as a link (AC-4.9)"
)
check(
    try g.textWithLinks(text: "Call November 22nd, 2026 ", links: [pickerDay])
        == "Call [[November 22nd, 2026]] ",
    "a day from the picker is written as its link (AC-4.9)"
)
try g.setToday(date: "2026-11-02")

// A tick is one command (AC-5.3), and a day's entries carry their time (K10, §4.4).
let todo = written.blocks.first { $0.kind == "todo" }!
try g.setTodoDone(blockId: todo.id, done: true)
check(try g.today().blocks.first { $0.id == todo.id }!.checked, "a to-do can be ticked over FFI")
check(try g.today().blocks.first { $0.id == todo.id }!.createdAtMs > 0, "a block carries its time")

// Search and recents (AC-8.1, AC-8.2).
let found = try g.search(words: "meeting", limit: 10)
check(found.blocks.contains { $0.pageTitle == "November 2nd, 2026" }, "a block is found by its words")
check(try g.recentPages(limit: 8).isEmpty == false, "a recent page is listed")

do {
    _ = try Graph.open(path: dir.appendingPathComponent("x").path, passphrase: "secret")
    // A new file with a key is created encrypted; reopening without one must fail.
    _ = try Graph.open(path: dir.appendingPathComponent("x").path, passphrase: nil)
    check(false, "an encrypted graph refuses to open without its passphrase")
} catch FfiError.Locked {
    check(true, "an encrypted graph refuses to open without its passphrase")
}
do {
    try g.setBlockText(blockId: "missing", text: "x")
    check(false, "errors cross the boundary")
} catch FfiError.NotFound {
    check(true, "errors cross the boundary as Swift errors")
}
// Reopen: everything was persisted.
let again = try Graph.open(path: path, passphrase: nil)
try again.setToday(date: "2026-11-02")
check(try again.today().blocks.count == 3, "durable across reopen")
let underMeeting = try again.appendChildren(
    blockId: written.blocks[1].id,
    lines: [OutlineLine(text: "Book the room", depth: 0, todo: false)]
)
check(
    underMeeting.blocks.map(\.plain) == ["Call Dana from the phone", "Meeting with Dana", "Budget is approved", "Book the room"]
        && underMeeting.blocks[3].depth == 1,
    "a block takes the draft as its last child (AC-11.2)"
)

var order: [String] = []
let work = LineWork()
let workLine = UUID()
work.enqueue(for: workLine) {
    try? await Task.sleep(nanoseconds: 50_000_000)
    order.append("absorbed")
}
work.enqueue(for: workLine) {
    order.append("chip")
}
await work.waitForAll()
check(order == ["absorbed", "chip"], "Send awaits a delayed per-line conversion in order (AC-4.14)")
final class FakeKeychain: SecretItems {
    var stored: [String: [String: Any]] = [:]
    var calls: [String] = []
    var failAdd: OSStatus?
    var failUpdate: OSStatus?
    var failDelete: OSStatus?

    private func service(_ query: [String: Any]) -> String {
        query[kSecAttrService as String] as! String
    }

    func copy(_ query: [String: Any]) -> (OSStatus, Data?) {
        guard let item = stored[service(query)] else { return (errSecItemNotFound, nil) }
        return (errSecSuccess, item[kSecValueData as String] as? Data)
    }

    func add(_ attributes: [String: Any]) -> OSStatus {
        calls.append("add")
        if let failAdd { return failAdd }
        stored[service(attributes)] = attributes
        return errSecSuccess
    }

    func update(_ query: [String: Any], _ changes: [String: Any]) -> OSStatus {
        calls.append("update")
        if let failUpdate { return failUpdate }
        guard var item = stored[service(query)] else { return errSecItemNotFound }
        item.merge(changes) { _, new in new }
        stored[service(query)] = item
        return errSecSuccess
    }

    func delete(_ query: [String: Any]) -> OSStatus {
        calls.append("delete")
        if let failDelete { return failDelete }
        return stored.removeValue(forKey: service(query)) == nil ? errSecItemNotFound : errSecSuccess
    }
}

func keychainError(_ body: () throws -> Void) -> OSStatus? {
    do {
        try body()
        return nil
    } catch let error as KeychainError {
        return error.status
    } catch {
        return -1
    }
}

let keys = FakeKeychain()
check(keychainError { try Keychain.set("token", "first", in: keys) } == nil, "a first secret is saved (P0-6)")
check(Keychain.get("token", in: keys) == "first", "the saved secret reads back")
check(
    keys.stored["token"]?[kSecAttrAccessible as String] as? String
        == kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly as String,
    "a secret says when it may be read and that it stays on this phone (P0-6)"
)
keys.calls = []
check(keychainError { try Keychain.set("token", "second", in: keys) } == nil, "a changed secret is saved")
check(keys.calls == ["update"], "a changed secret is updated in place, never deleted first (P0-6)")
check(Keychain.get("token", in: keys) == "second", "the changed secret reads back")
keys.failUpdate = errSecInteractionNotAllowed
check(
    keychainError { try Keychain.set("token", "third", in: keys) } == errSecInteractionNotAllowed,
    "a save the Keychain refuses reaches the caller (P0-6)"
)
check(Keychain.get("token", in: keys) == "second", "a refused save keeps the secret that was there (P0-6)")
keys.failUpdate = nil
keys.failAdd = errSecDuplicateItem
check(
    keychainError { try Keychain.set("passphrase", "new", in: keys) } == errSecDuplicateItem,
    "a first save the Keychain refuses reaches the caller (P0-6)"
)
keys.failAdd = nil
check(keychainError { try Keychain.set("token", "", in: keys) } == nil, "a blank secret clears the saved one")
check(Keychain.get("token", in: keys) == nil, "a cleared secret is gone")
check(keychainError { try Keychain.set("token", nil, in: keys) } == nil, "clearing a secret that is not there is not an error")
keys.failDelete = errSecInteractionNotAllowed
check(
    keychainError { try Keychain.set("missing", nil, in: keys) } == errSecInteractionNotAllowed,
    "a clear the Keychain refuses reaches the caller"
)
let deepGraph = try Graph.open(path: dir.appendingPathComponent("deep.utopia").path, passphrase: nil)
try deepGraph.setToday(date: "2026-11-02")
let deepDay = try deepGraph.appendOutline(lines: (0..<15).map {
    OutlineLine(text: "level \($0)", depth: UInt32($0), todo: false)
})
check(deepDay.blocks.last?.depth == 14, "a draft line goes past twelve levels (PRD §6.1, AC-3.7)")
check(ConnectFields(relayURL: "http://mac.local:8787", graphID: "g").canConnect, "Connect needs only the relay and the graph id (IO-10)")
check(ConnectFields(relayURL: "http://mac.local:8787", graphID: "g").needsPlaintextConfirmation, "a connection with no passphrase is confirmed first")
check(!ConnectFields(relayURL: "https://r", graphID: "g", token: "t", passphrase: "p").needsPlaintextConfirmation, "a passphrase needs no confirmation")
check(!ConnectFields(relayURL: " ", graphID: "g").canConnect, "a blank relay cannot connect")
check(!ConnectFields(relayURL: "https://r", graphID: "").canConnect, "a blank graph id cannot connect")

let shortcutGraph = try Graph.open(path: dir.appendingPathComponent("shortcuts.utopia").path, passphrase: nil)
try shortcutGraph.setToday(date: "2026-11-05")
let emptyParsed = try ShortcutFormatting.parseOutlineLines("   \n\t\n  ", asTodo: false)
check(emptyParsed.isEmpty, "shortcut parser drops blank lines")
let parsedOutline = try ShortcutFormatting.parseOutlineLines(
    "Project update\n  Finished [[Relay]]\n      Deep detail\n\tSibling detail",
    asTodo: false
)
check(parsedOutline.map(\.depth) == [0, 1, 2, 1], "shortcut parser normalizes indented outline depths")
let shortcutDayID = try shortcutGraph.editorApply(
    target: .day(date: "2026-11-05"),
    before: [],
    after: parsedOutline,
    capture: true,
    typingIn: nil
)
let shortcutDay = try shortcutGraph.page(pageId: shortcutDayID)
let formattedDay = ShortcutFormatting.formatOutline(blocks: shortcutDay.blocks)
check(
    formattedDay == "- Project update\n  - Finished Relay\n    - Deep detail\n  - Sibling detail",
    "shortcut outline formats blocks with indentation"
)
let todoLines = try ShortcutFormatting.parseOutlineLines("Ship shortcuts", asTodo: true, dueDateISO: "2026-11-10")
check(todoLines.count == 1 && todoLines[0].kind == "todo" && todoLines[0].deadline == "2026-11-10", "shortcut todo carries kind and deadline")
_ = try shortcutGraph.editorApply(
    target: .day(date: "2026-11-05"),
    before: [],
    after: todoLines,
    capture: true,
    typingIn: nil
)
let dayWithTodo = try shortcutGraph.today()
check(ShortcutFormatting.formatOpenTodos(from: dayWithTodo) == ["Ship shortcuts"], "shortcut reads open todos from a page")
let allPagesTodos = ShortcutFormatting.formatOpenTodos(from: try shortcutGraph.editorPages(), includePageTitle: true)
check(allPagesTodos.contains("Ship shortcuts (November 5th, 2026)"), "shortcut reads open todos across the graph with page title")
if let todoBlock = dayWithTodo.blocks.first(where: { $0.kind == "todo" }) {
    try shortcutGraph.setTodoDone(blockId: todoBlock.id, done: true)
    let afterTick = try shortcutGraph.today()
    check(ShortcutFormatting.formatOpenTodos(from: afterTick).isEmpty, "ticked todo leaves open todos list")
    check(ShortcutFormatting.formatOutline(blocks: afterTick.blocks).contains("- [x] Ship shortcuts"), "ticked todo formats as done in markdown")
} else {
    check(false, "expected todo block in daily note")
}
if let relayPage = try shortcutGraph.findPage(title: "Relay") {
    let relayLines = try ShortcutFormatting.parseOutlineLines("Captured via shortcut", asTodo: false)
    _ = try shortcutGraph.editorApply(
        target: .page(id: relayPage.id),
        before: [],
        after: relayLines,
        capture: true,
        typingIn: nil
    )
    let updatedRelay = try shortcutGraph.page(pageId: relayPage.id)
    check(ShortcutFormatting.formatOutline(blocks: updatedRelay.blocks) == "- Captured via shortcut", "shortcut appends to a chosen page")
} else {
    check(false, "expected Relay page created by link")
}
check(
    ShortcutFormatting.syncOutcomeDescription(.synced(summary: SyncSummary(pushed: 1, pulledPages: 0, importedPages: 0, failed: 0))) == "Synced",
    "shortcut formats synced status"
)
check(ShortcutFormatting.syncOutcomeDescription(.offline(queued: 2)) == "Offline — 2 changes queued", "shortcut formats offline queued status")

print("all checks passed")
