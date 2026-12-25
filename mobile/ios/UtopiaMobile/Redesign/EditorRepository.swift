import Foundation

struct EditorSnapshot: Sendable {
    var pages: [String: PageDocument] = [:]
    var days: [String: Date] = [:]
    var links: [String: Set<String>] = [:]
    var quotes: [String: String] = [:]
}

actor EditorRepository {
    private let graph: Graph
    private var pages: [String: String] = [:]
    private var localPages: [String: String] = [:]
    private var blocks: [UUID: String] = [:]
    private var localBlocks: [String: UUID] = [:]

    init(client: CoreClient) {
        graph = client.graph
    }

    private func line(_ block: BlockNode) throws -> EditorLine {
        let id: String
        if let existing = blocks[block.id] {
            id = existing
        } else {
            id = try editorBlockId(uuid: block.id.uuidString, createdMs: Int64(block.createdAt.timeIntervalSince1970 * 1000))
            blocks[block.id] = id
            localBlocks[id] = block.id
        }
        return EditorLine(
            id: id, text: block.text, depth: UInt32(block.depth),
            kind: block.kind == .bullet && block.numbered == true ? "numbered" : block.kind.rawValue,
            level: block.kind == .heading ? UInt32(block.headingLevel) : 0,
            checked: block.isChecked, collapsed: block.isCollapsed,
            deadline: block.dueDate.map(DateHelper.isoString)
        )
    }

    func save(_ page: PageDocument, replacing before: [BlockNode], typingIn: UUID?) throws {
        let target: EditorTarget = pages[page.id].map { .page(id: $0) }
            ?? page.dateISO.map { .day(date: $0) }
            ?? .title(title: page.title)
        let id = try graph.editorApply(
            target: target,
            before: before.map(line), after: page.blocks.map(line), capture: false,
            typingIn: typingIn.flatMap { blocks[$0] }
        )
        pages[page.id] = id
        localPages[id] = page.id
    }

    @concurrent
    nonisolated func complete(_ text: String, caret: Int) async -> EditorCompletion? {
        try? graph.editorComplete(text: text, caret: UInt32(caret), limit: 20)
    }

    func commit(_ block: UUID, in page: String) throws {
        guard let block = blocks[block], let page = pages[page] else { return }
        try graph.editorCommit(pageId: page, blockId: block)
    }

    func importShares(from root: URL) throws -> (changed: Bool, errors: [String]) {
        let incoming = try SharedCapture.read(in: root, excluding: [])
        var errors: [String] = []
        var changed = false
        if incoming.unreadable > 0 { errors.append("Some shared items couldn’t be read.") }
        for batch in incoming.batches {
            do {
                let lines = try batch.blocks.map { block in
                    var item = try line(block)
                    if let file = block.sharedFile {
                        let markup = try graph.editorAttachment(path: file.url(in: root).path)
                        item.text = block.text == file.name ? markup : block.text + " " + markup
                    }
                    return item
                }
                if !lines.isEmpty {
                    _ = try graph.editorApply(
                        target: .day(date: batch.day), before: [], after: lines, capture: true, typingIn: nil
                    )
                    changed = true
                }
                try FileManager.default.removeItem(at: root.appending(path: batch.id.uuidString))
            } catch {
                errors.append(AppModel.describe(error))
            }
        }
        return (changed, errors)
    }

    func read() throws -> EditorSnapshot {
        var result = EditorSnapshot()
        let pins = Set(UserDefaults.standard.stringArray(forKey: "utopia.editor.pins") ?? [])
        for source in try graph.editorPages() {
            let key = source.day.map { "day-" + $0 } ?? localPages[source.id] ?? source.id
            localPages[source.id] = key
            pages[key] = source.id
            let nodes = source.rows.map { row in
                let value = row.line
                for day in row.days {
                    result.days[day.link.lowercased()] = DateHelper.date(from: day.date)
                }
                let uuid = localBlocks[value.id] ?? UUID()
                blocks[uuid] = value.id
                localBlocks[value.id] = uuid
                var node = BlockNode(
                    id: uuid, text: value.text, depth: Int(value.depth),
                    kind: BlockKind(rawValue: value.kind) ?? .bullet, isChecked: value.checked,
                    dueDate: value.deadline.flatMap(DateHelper.date),
                    isCollapsed: value.collapsed, headingLevel: value.level == 0 ? 2 : Int(value.level),
                    createdAt: Date(timeIntervalSince1970: Double(row.createdMs) / 1000)
                )
                node.numbered = value.kind == "numbered"
                node.attachmentName = row.attachmentName
                node.attachmentPath = row.attachmentPath
                return node
            }
            for quote in source.quotes { result.quotes[quote.block] = quote.text }
            result.links[key] = Set(source.links.map { $0.lowercased() })
            result.pages[key] = PageDocument(
                id: key, title: source.title, dateISO: source.day,
                aliases: source.aliases, properties: [], blocks: nodes, isPinned: pins.contains(source.id),
                updatedAt: Date(timeIntervalSince1970: Double(source.updatedMs) / 1000)
            )
        }
        return result
    }

    func pin(_ pageID: String, pinned: Bool) {
        guard let id = pages[pageID] else { return }
        let defaults = UserDefaults.standard
        let key = "utopia.editor.pins"
        var pins = Set(defaults.stringArray(forKey: key) ?? [])
        if pinned { pins.insert(id) } else { pins.remove(id) }
        defaults.set(Array(pins), forKey: key)
    }
}
