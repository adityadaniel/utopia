import AppIntents
import Foundation

struct AddNoteIntent: AppIntent {
    static let title: LocalizedStringResource = "Add Note to Utopia"
    static let description = IntentDescription(
        "Appends text or a multi-line outline to today's note, a specific day, or a page in Utopia.",
        categoryName: "Capture"
    )
    static let openAppWhenRun = false

    @Parameter(title: "Text", description: "The note text to add. Indented lines become nested bullets.")
    var text: String

    @Parameter(title: "Page", description: "Optional page to append to. Defaults to today's note.")
    var page: PageEntity?

    @Parameter(title: "Date", description: "Optional daily note date when no page is chosen.")
    var date: Date?

    @Parameter(title: "As To-do", default: false)
    var asTodo: Bool

    static var parameterSummary: some ParameterSummary {
        Summary("Add \(\.$text) to Utopia") {
            \.$page
            \.$date
            \.$asTodo
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<PageEntity> & ProvidesDialog {
        let lines = try ShortcutFormatting.parseOutlineLines(text, asTodo: asTodo)
        guard !lines.isEmpty else { throw ShortcutError.emptyText }

        let target: EditorTarget
        if let page {
            target = .page(id: page.id)
        } else {
            let iso = ShortcutFormatting.isoDate(for: date ?? .now)
            target = .day(date: iso)
        }

        let updated: PageEntity = try await ShortcutRuntime.shared.withClient { client in
            let pageID = try await client.editorApply(
                target: target,
                before: [],
                after: lines,
                capture: true
            )
            let saved = try await client.page(pageID)
            return PageEntity(saved)
        }
        await ShortcutRuntime.shared.notifyWriteCompleted()

        let dialog: IntentDialog = lines.count == 1
            ? "Added to \(updated.title)."
            : "Added \(lines.count) blocks to \(updated.title)."
        return .result(value: updated, dialog: dialog)
    }
}

struct AddTodoIntent: AppIntent {
    static let title: LocalizedStringResource = "Add To-do to Utopia"
    static let description = IntentDescription(
        "Adds a to-do item to today's note or a chosen page in Utopia, with an optional deadline.",
        categoryName: "Capture"
    )
    static let openAppWhenRun = false

    @Parameter(title: "To-do")
    var text: String

    @Parameter(title: "Page", description: "Optional page to add the to-do to. Defaults to today's note.")
    var page: PageEntity?

    @Parameter(title: "Due Date", description: "Optional deadline for the to-do.")
    var dueDate: Date?

    static var parameterSummary: some ParameterSummary {
        Summary("Add to-do \(\.$text) to Utopia") {
            \.$page
            \.$dueDate
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<PageEntity> & ProvidesDialog {
        let dueISO = dueDate.map { ShortcutFormatting.isoDate(for: $0) }
        let lines = try ShortcutFormatting.parseOutlineLines(text, asTodo: true, dueDateISO: dueISO)
        guard !lines.isEmpty else { throw ShortcutError.emptyText }

        let target: EditorTarget
        if let page {
            target = .page(id: page.id)
        } else {
            target = .day(date: ShortcutFormatting.isoDate(for: .now))
        }

        let updated: PageEntity = try await ShortcutRuntime.shared.withClient { client in
            let pageID = try await client.editorApply(
                target: target,
                before: [],
                after: lines,
                capture: true
            )
            let saved = try await client.page(pageID)
            return PageEntity(saved)
        }
        await ShortcutRuntime.shared.notifyWriteCompleted()

        return .result(value: updated, dialog: "Added to-do to \(updated.title).")
    }
}

struct GetDailyNoteIntent: AppIntent {
    static let title: LocalizedStringResource = "Get Daily Note"
    static let description = IntentDescription(
        "Returns the contents of today's note or a chosen day as a Markdown outline.",
        categoryName: "Read"
    )
    static let openAppWhenRun = false

    @Parameter(title: "Date", description: "The day to read. Defaults to today.")
    var date: Date?

    static var parameterSummary: some ParameterSummary {
        Summary("Get daily note from Utopia") {
            \.$date
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let chosenDate = date
        let page: PageView = try await ShortcutRuntime.shared.withClient { client in
            if let chosenDate {
                return try await client.day(ShortcutFormatting.isoDate(for: chosenDate))
            }
            return try await client.today()
        }
        let outline = ShortcutFormatting.formatOutline(blocks: page.blocks)
        let dialog: IntentDialog = outline.isEmpty
            ? "Nothing recorded for \(page.title) yet."
            : "\(page.title) has \(page.blocks.count) \(page.blocks.count == 1 ? "block" : "blocks")."
        return .result(value: outline, dialog: dialog)
    }
}

struct GetPageIntent: AppIntent {
    static let title: LocalizedStringResource = "Get Page Content"
    static let description = IntentDescription(
        "Returns the contents of a Utopia page as a Markdown outline.",
        categoryName: "Read"
    )
    static let openAppWhenRun = false

    @Parameter(title: "Page")
    var page: PageEntity

    static var parameterSummary: some ParameterSummary {
        Summary("Get content of \(\.$page)")
    }

    func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let pageID = page.id
        let pageTitle = page.title
        let loaded: PageView = try await ShortcutRuntime.shared.withClient { client in
            do {
                return try await client.page(pageID)
            } catch {
                throw ShortcutError.pageNotFound(pageTitle)
            }
        }
        let outline = ShortcutFormatting.formatOutline(blocks: loaded.blocks)
        let dialog: IntentDialog = outline.isEmpty
            ? "\(loaded.title) is empty."
            : "\(loaded.title) has \(loaded.blocks.count) \(loaded.blocks.count == 1 ? "block" : "blocks")."
        return .result(value: outline, dialog: dialog)
    }
}

struct SearchGraphIntent: AppIntent {
    static let title: LocalizedStringResource = "Search Utopia"
    static let description = IntentDescription(
        "Finds pages matching a search query in your Utopia graph.",
        categoryName: "Read"
    )
    static let openAppWhenRun = false

    @Parameter(title: "Query")
    var query: String

    static var parameterSummary: some ParameterSummary {
        Summary("Search Utopia for \(\.$query)")
    }

    func perform() async throws -> some IntentResult & ReturnsValue<[PageEntity]> & ProvidesDialog {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { throw ShortcutError.emptyText }

        let matches: [PageEntity] = try await ShortcutRuntime.shared.withClient { client in
            let results = try await client.search(trimmed, limit: 25)
            var seen: Set<String> = []
            var pages: [PageEntity] = []
            for ref in results.pages where seen.insert(ref.id).inserted {
                if let loaded = try? await client.page(ref.id) {
                    pages.append(PageEntity(loaded))
                } else {
                    pages.append(PageEntity(ref))
                }
            }
            for hit in results.blocks where seen.insert(hit.pageId).inserted {
                if let loaded = try? await client.page(hit.pageId) {
                    pages.append(PageEntity(loaded))
                } else {
                    pages.append(PageEntity(id: hit.pageId, title: hit.pageTitle))
                }
            }
            return pages
        }

        let dialog: IntentDialog = matches.isEmpty
            ? "No pages matched \"\(trimmed)\"."
            : "Found \(matches.count) \(matches.count == 1 ? "page" : "pages") matching \"\(trimmed)\"."
        return .result(value: matches, dialog: dialog)
    }
}

struct GetOpenTodosIntent: AppIntent {
    static let title: LocalizedStringResource = "Get Open To-dos"
    static let description = IntentDescription(
        "Lists open to-dos from a specific page or across your entire Utopia graph.",
        categoryName: "Read"
    )
    static let openAppWhenRun = false

    @Parameter(title: "Page", description: "Optional page to filter by. Leave empty for all open to-dos.")
    var page: PageEntity?

    static var parameterSummary: some ParameterSummary {
        Summary("Get open to-dos from Utopia") {
            \.$page
        }
    }

    func perform() async throws -> some IntentResult & ReturnsValue<[String]> & ProvidesDialog {
        let selectedPage = page
        let todos: [String] = try await ShortcutRuntime.shared.withClient { client in
            if let selectedPage {
                let loaded = try await client.page(selectedPage.id)
                return ShortcutFormatting.formatOpenTodos(from: loaded)
            }
            let pages = try await client.editorPages()
            return ShortcutFormatting.formatOpenTodos(from: pages, includePageTitle: true)
        }
        let dialog: IntentDialog = todos.isEmpty
            ? "No open to-dos."
            : "\(todos.count) open \(todos.count == 1 ? "to-do" : "to-dos")."
        return .result(value: todos, dialog: dialog)
    }
}

struct OpenTodayIntent: AppIntent {
    static let title: LocalizedStringResource = "Open Today in Utopia"
    static let description = IntentDescription(
        "Opens Utopia directly to today's daily note.",
        categoryName: "Navigate"
    )
    static let openAppWhenRun = true

    static var parameterSummary: some ParameterSummary {
        Summary("Open today's note in Utopia")
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        ShortcutRuntime.shared.navigate(to: .today)
        return .result()
    }
}

struct QuickCaptureIntent: AppIntent {
    static let title: LocalizedStringResource = "Quick Capture in Utopia"
    static let description = IntentDescription(
        "Opens Utopia with the Braindump composer ready to capture a thought or to-do.",
        categoryName: "Capture"
    )
    static let openAppWhenRun = true

    @Parameter(title: "Start as To-do", default: false)
    var asTodo: Bool

    static var parameterSummary: some ParameterSummary {
        Summary("Quick capture in Utopia") {
            \.$asTodo
        }
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        ShortcutRuntime.shared.navigate(to: .quickCapture(asTodo: asTodo))
        return .result()
    }
}

struct OpenPageIntent: AppIntent {
    static let title: LocalizedStringResource = "Open Page in Utopia"
    static let description = IntentDescription(
        "Opens a specific page in Utopia.",
        categoryName: "Navigate"
    )
    static let openAppWhenRun = true

    @Parameter(title: "Page")
    var page: PageEntity

    static var parameterSummary: some ParameterSummary {
        Summary("Open \(\.$page) in Utopia")
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        ShortcutRuntime.shared.navigate(
            to: .page(id: page.id, title: page.title, dateISO: page.dateISO)
        )
        return .result()
    }
}

struct SyncGraphIntent: AppIntent {
    static let title: LocalizedStringResource = "Sync Utopia"
    static let description = IntentDescription(
        "Runs a sync round with your configured Utopia relay.",
        categoryName: "Sync"
    )
    static let openAppWhenRun = false

    static var parameterSummary: some ParameterSummary {
        Summary("Sync Utopia graph")
    }

    func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let status = try await ShortcutRuntime.shared.syncGraph()
        return .result(value: status, dialog: "\(status)")
    }
}
