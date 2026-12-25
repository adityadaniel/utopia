import Foundation

enum BlockKind: String, CaseIterable, Identifiable, Codable, Sendable {
    case bullet
    case todo
    case heading
    case quote
    case code

    var id: String { rawValue }

    var label: String {
        switch self {
        case .bullet: "Bullet"
        case .todo: "To-do"
        case .heading: "Heading"
        case .quote: "Quote"
        case .code: "Code"
        }
    }

    var systemImage: String {
        switch self {
        case .bullet: "list.bullet"
        case .todo: "checkmark.square"
        case .heading: "textformat.size"
        case .quote: "text.quote"
        case .code: "chevron.left.forwardslash.chevron.right"
        }
    }
}

struct BlockNode: Identifiable, Hashable, Codable, Sendable {
    let id: UUID
    var text: String
    var depth: Int
    var kind: BlockKind
    var isChecked: Bool
    var scheduledDate: Date?
    var dueDate: Date?
    var isCollapsed: Bool
    var headingLevel: Int
    var createdAt: Date
    var sharedFile: SharedFile?
    var numbered: Bool?
    var scheduleLink: String?
    var attachmentName: String?
    var attachmentPath: String?

    init(
        id: UUID = UUID(),
        text: String,
        depth: Int = 0,
        kind: BlockKind = .bullet,
        isChecked: Bool = false,
        scheduledDate: Date? = nil,
        dueDate: Date? = nil,
        isCollapsed: Bool = false,
        headingLevel: Int = 2,
        createdAt: Date = .now
    ) {
        self.id = id
        self.text = text
        self.depth = max(0, depth)
        self.kind = kind
        self.isChecked = isChecked
        self.scheduledDate = scheduledDate
        self.dueDate = dueDate
        self.isCollapsed = isCollapsed
        self.headingLevel = headingLevel
        self.createdAt = createdAt
    }
}

extension BlockNode {
    var isOpenTodo: Bool {
        kind == .todo && !isChecked && !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    func isOverdue(on day: Date) -> Bool {
        guard isOpenTodo, let dueDate else { return false }
        return Calendar.current.compare(dueDate, to: day, toGranularity: .day) == .orderedAscending
    }

    var displayText: String {
        guard kind == .todo, let scheduleLink else { return text }
        let link = "[[\(scheduleLink)]]"
        let trimmed = text.trimmingCharacters(in: .whitespaces)
        guard trimmed.hasSuffix(" " + link), !trimmed.dropLast(link.count).contains(link) else { return text }
        return String(trimmed.dropLast(link.count)).trimmingCharacters(in: .whitespaces)
    }
}

struct PageProperty: Identifiable, Hashable, Codable, Sendable {
    var id: String { key }
    var key: String
    var value: String
}

struct PageDocument: Identifiable, Hashable, Codable, Sendable {
    let id: String
    var title: String
    var dateISO: String?
    var aliases: [String]
    var properties: [PageProperty]
    var blocks: [BlockNode]
    var isPinned: Bool
    var updatedAt: Date

    var isDailyNote: Bool { dateISO != nil }

    var openTodoCount: Int {
        blocks.count(where: \.isOpenTodo)
    }

    var completedTodoCount: Int {
        blocks.filter { $0.kind == .todo && $0.isChecked }.count
    }
}

struct VisibleBlockItem: Identifiable, Equatable {
    let block: BlockNode
    let index: Int
    let hasChildren: Bool
    let hiddenDescendantCount: Int
    let parentDepths: [Int]

    var id: UUID { block.id }
}

struct LinkedRefHit: Identifiable, Hashable {
    let id: UUID
    let sourcePageID: String
    let sourcePageTitle: String
    let sourceDateISO: String?
    let block: BlockNode
    var blockID: UUID { block.id }
}

struct LinkedRefGroup: Identifiable, Hashable {
    var id: String { sourcePageID }
    let sourcePageID: String
    let sourcePageTitle: String
    let sourceDateISO: String?
    let hits: [LinkedRefHit]
}

struct BlockSearchResult: Identifiable, Hashable {
    var id: UUID { blockID }
    let pageID: String
    let pageTitle: String
    let pageDateISO: String?
    let block: BlockNode
    var blockID: UUID { block.id }
}

struct LinkSuggestion: Identifiable, Hashable {
    let id: String
    let displayTitle: String
    let matchedText: String
    var date: Date? = nil
    var isDate: Bool { date != nil }
}

struct DraftLineItem: Identifiable, Equatable, Codable {
    let id: UUID
    var text: String
    var depth: Int
    var isTodo: Bool

    init(id: UUID = UUID(), text: String = "", depth: Int = 0, isTodo: Bool = false) {
        self.id = id
        self.text = text
        self.depth = max(0, depth)
        self.isTodo = isTodo
    }

    var isEmpty: Bool {
        text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }
}

struct InlineToken: Identifiable, Equatable {
    enum Kind: Equatable {
        case plain
        case page(title: String)
        case tag(name: String)
    }

    let id: Int
    let kind: Kind
    let text: String
}

enum RedesignRoute: Hashable {
    case page(String, highlightBlockID: UUID? = nil)
    case focusBlock(pageID: String, blockID: UUID)
}

enum DateHelper {
    private static let noteCalendar = Calendar(identifier: .gregorian)
    private static let noteMonths = [
        "January", "February", "March", "April", "May", "June",
        "July", "August", "September", "October", "November", "December",
    ]

    static func isoString(for date: Date) -> String {
        let comps = noteCalendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", comps.year ?? 2026, comps.month ?? 1, comps.day ?? 1)
    }

    static func date(from iso: String) -> Date? {
        let parts = iso.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        return noteCalendar.date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
    }

    static func ordinalTitle(for date: Date) -> String {
        let day = noteCalendar.component(.day, from: date)
        let month = noteMonths[noteCalendar.component(.month, from: date) - 1]
        let year = noteCalendar.component(.year, from: date)
        let suffix: String
        switch day % 100 {
        case 11, 12, 13: suffix = "th"
        default:
            switch day % 10 {
            case 1: suffix = "st"
            case 2: suffix = "nd"
            case 3: suffix = "rd"
            default: suffix = "th"
            }
        }
        return "\(month) \(day)\(suffix), \(year)"
    }

    static func shortHeaderTitle(for date: Date) -> String {
        let cal = Calendar.current
        if cal.isDateInToday(date) {
            return date.formatted(.dateTime.month(.abbreviated).day())
        }
        return date.formatted(.dateTime.month(.abbreviated).day())
    }

    static func weekdaySubtitle(for date: Date) -> String {
        let cal = Calendar.current
        if cal.isDateInToday(date) {
            return "Today · \(date.formatted(.dateTime.weekday(.wide)))"
        } else if cal.isDateInYesterday(date) {
            return "Yesterday · \(date.formatted(.dateTime.weekday(.wide)))"
        } else if cal.isDateInTomorrow(date) {
            return "Tomorrow · \(date.formatted(.dateTime.weekday(.wide)))"
        }
        return date.formatted(.dateTime.weekday(.wide))
    }

    static func pageID(for date: Date) -> String {
        "day-\(isoString(for: date))"
    }

    static func addingDays(_ days: Int, to date: Date = .now) -> Date {
        Calendar.current.date(byAdding: .day, value: days, to: Calendar.current.startOfDay(for: date)) ?? date
    }

    static func timeAt(_ hour: Int, _ minute: Int, on date: Date) -> Date {
        Calendar.current.date(
            bySettingHour: hour,
            minute: minute,
            second: 0,
            of: date
        ) ?? date
    }
}

enum TaskDateField: String, CaseIterable, Identifiable {
    case schedule
    case deadline

    var id: Self { self }
    var title: String { self == .schedule ? "Schedule" : "Deadline" }
    var symbol: String { self == .schedule ? "calendar" : "flag" }

    func value(in block: BlockNode) -> Date? {
        self == .schedule ? block.scheduledDate : block.dueDate
    }
}
