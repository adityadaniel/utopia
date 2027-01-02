import AppIntents
import Foundation

struct PageEntity: AppEntity, Hashable {
    static let typeDisplayRepresentation: TypeDisplayRepresentation = TypeDisplayRepresentation(
        name: "Page",
        numericFormat: "\(placeholder: .int) pages"
    )

    static let defaultQuery = PageEntityQuery()

    let id: String
    let title: String
    let dateISO: String?
    let blockCount: Int
    let openTodoCount: Int

    var isDailyNote: Bool { dateISO != nil }

    var displayRepresentation: DisplayRepresentation {
        let subtitle: LocalizedStringResource
        if isDailyNote {
            subtitle = blockCount == 1 ? "Daily Note · 1 block" : "Daily Note · \(blockCount) blocks"
        } else if openTodoCount > 0 {
            subtitle = openTodoCount == 1 ? "1 open to-do" : "\(openTodoCount) open to-dos"
        } else {
            subtitle = blockCount == 1 ? "1 block" : "\(blockCount) blocks"
        }
        return DisplayRepresentation(
            title: "\(title)",
            subtitle: subtitle,
            image: .init(systemName: isDailyNote ? "calendar" : "text.document")
        )
    }

    init(id: String, title: String, dateISO: String? = nil, blockCount: Int = 0, openTodoCount: Int = 0) {
        self.id = id
        self.title = title
        self.dateISO = dateISO
        self.blockCount = blockCount
        self.openTodoCount = openTodoCount
    }

    init(_ page: PageView) {
        let openTodos = page.blocks.count { $0.kind == "todo" && !$0.checked && !$0.plain.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        self.init(
            id: page.id,
            title: page.title,
            dateISO: page.date,
            blockCount: page.blocks.count,
            openTodoCount: openTodos
        )
    }

    init(_ page: EditorPage) {
        let openTodos = page.rows.count { $0.line.kind == "todo" && !$0.line.checked && !$0.line.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        self.init(
            id: page.id,
            title: page.title,
            dateISO: page.day,
            blockCount: page.rows.count,
            openTodoCount: openTodos
        )
    }

    init(_ ref: PageRef) {
        self.init(id: ref.id, title: ref.title, dateISO: ref.date)
    }
}

struct PageEntityQuery: EntityStringQuery {
    func entities(for identifiers: [String]) async throws -> [PageEntity] {
        guard !identifiers.isEmpty else { return [] }
        return try await ShortcutRuntime.shared.withClient { client in
            var found: [PageEntity] = []
            for id in identifiers {
                if let page = try? await client.page(id) {
                    found.append(PageEntity(page))
                }
            }
            return found
        }
    }

    func entities(matching string: String) async throws -> [PageEntity] {
        let trimmed = string.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty {
            return try await suggestedEntities()
        }
        return try await ShortcutRuntime.shared.withClient { client in
            let results = try await client.search(trimmed, limit: 25)
            var seen: Set<String> = []
            var entities: [PageEntity] = []
            for ref in results.pages where seen.insert(ref.id).inserted {
                if let page = try? await client.page(ref.id) {
                    entities.append(PageEntity(page))
                } else {
                    entities.append(PageEntity(ref))
                }
            }
            return entities
        }
    }

    func suggestedEntities() async throws -> [PageEntity] {
        try await ShortcutRuntime.shared.withClient { client in
            let pages = try await client.editorPages()
            let sorted = pages.sorted { $0.updatedMs > $1.updatedMs }
            return Array(sorted.prefix(20)).map(PageEntity.init)
        }
    }
}
