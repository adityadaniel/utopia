import SwiftUI

enum MockLinkURL {
    static let scheme = "utopia-mock-page"

    static func make(title: String) -> URL? {
        var components = URLComponents()
        components.scheme = scheme
        components.host = "open"
        components.queryItems = [URLQueryItem(name: "title", value: title)]
        return components.url
    }

    static func parseTitle(from url: URL) -> String? {
        guard url.scheme == scheme else { return nil }
        return URLComponents(url: url, resolvingAgainstBaseURL: false)?
            .queryItems?
            .first(where: { $0.name == "title" })?
            .value
    }
}

private struct DateChip: TextAttribute, Hashable {
    let field: TaskDateField
    let overdue: Bool
}

private struct DateChipRenderer: TextRenderer {
    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout {
            var backgrounds: [DateChip: CGRect] = [:]
            for run in line {
                guard let chip = run[DateChip.self] else { continue }
                let bounds = run.typographicBounds.rect
                backgrounds[chip] = (backgrounds[chip] ?? .null).union(bounds)
            }
            for (chip, rect) in backgrounds {
                let shape = Path(roundedRect: rect.insetBy(dx: 0, dy: -1), cornerRadius: 4)
                context.fill(shape, with: .color(chip.overdue ? RedesignTheme.danger.opacity(0.10) : RedesignTheme.tertiaryFill))
            }
            for run in line { context.draw(run) }
        }
    }
}

struct RichInlineText: View {
    @Environment(GraphStore.self) private var store
    let block: BlockNode
    var font: Font = .body
    var color: Color = RedesignTheme.ink
    var isStrikethrough = false
    var lineLimit: Int?

    var body: some View {
        Group {
            if block.kind == .todo && (block.scheduledDate != nil || block.dueDate != nil) {
                content
                    .textRenderer(DateChipRenderer())
                    .accessibilityLabel("\(block.taskTitle), \(block.dateSummary(on: store.currentDay))")
            } else {
                content
            }
        }
        .font(font)
        .foregroundStyle(color)
        .tint(RedesignTheme.accent)
        .strikethrough(isStrikethrough, color: RedesignTheme.inkSecondary)
        .lineLimit(lineLimit)
        .frame(maxWidth: .infinity, alignment: .leading)
        .fixedSize(horizontal: false, vertical: true)
    }

    private var content: Text {
        let task = block.kind == .todo
        var start = task ? block.scheduledDate : nil
        let rawText = task ? block.text.trimmingCharacters(in: .whitespaces) : block.text
        var text = Text(verbatim: "")
        var prose = AttributedString()
        for part in parts(of: rawText) {
            if part.kind == .page, let day = start, part.target == block.scheduleLink {
                text = Text("\(text)\(Text(prose))\(chip(.schedule, day))")
                prose = AttributedString()
                start = nil
                continue
            }
            prose += run(part)
        }
        text = Text("\(text)\(Text(prose))")
        if task, let deadline = block.dueDate {
            text = Text("\(text) \(chip(.deadline, deadline))")
        }
        return text
    }

    private func parts(of text: String) -> [EditorPart] {
        guard block.kind == .code else { return editorParts(text: text) }
        return [EditorPart(
            kind: .text, text: text, target: nil, bold: false, italic: false,
            strike: false, highlight: false, start: nil, end: nil
        )]
    }

    private func run(_ part: EditorPart) -> AttributedString {
        var run = AttributedString(store.shownText(part))
        var intent: InlinePresentationIntent = []
        if part.bold { intent.insert(.stronglyEmphasized) }
        if part.italic { intent.insert(.emphasized) }
        if part.kind == .code { intent.insert(.code) }
        if !intent.isEmpty { run.inlinePresentationIntent = intent }
        if part.strike { run.strikethroughStyle = .single }
        if part.highlight { run.backgroundColor = RedesignTheme.highlight }
        switch part.kind {
        case .text:
            break
        case .code:
            run.backgroundColor = RedesignTheme.tertiaryFill
        case .block:
            run.underlineStyle = Text.LineStyle(pattern: .dot, color: RedesignTheme.inkTertiary)
        case .page, .tag, .link:
            run.foregroundColor = isStrikethrough ? RedesignTheme.accent.opacity(0.65) : RedesignTheme.accent
            run.link = part.kind == .link
                ? part.target.flatMap { URL(string: $0) }
                : part.target.flatMap { MockLinkURL.make(title: $0) }
            if !part.strike { run.underlineStyle = .none }
        }
        return run
    }

    private func chip(_ field: TaskDateField, _ date: Date) -> Text {
        let overdue = field == .deadline && block.isOverdue(on: store.currentDay)
        let symbol = overdue ? "flag.fill" : field.symbol
        let title = DateHelper.ordinalTitle(for: date)
        let label = shortDate(date).replacingOccurrences(of: " ", with: "\u{00A0}")
        var day = AttributedString(label)
        if field == .schedule {
            day.link = MockLinkURL.make(title: title)
            day.underlineStyle = .none
        }
        return Text("\u{00A0}\(Image(systemName: symbol))\u{00A0}\(Text(day))\u{00A0}")
            .font(.caption.weight(.medium))
            .foregroundStyle(overdue ? RedesignTheme.danger : RedesignTheme.inkSecondary)
            .customAttribute(DateChip(field: field, overdue: overdue))
    }

    private func shortDate(_ date: Date) -> String {
        let calendar = Calendar.current
        switch calendar.dateComponents([.day], from: store.currentDay, to: calendar.startOfDay(for: date)).day {
        case 0: return "Today"
        case -1: return "Yesterday"
        case 1: return "Tomorrow"
        default: break
        }
        if calendar.isDate(date, equalTo: store.currentDay, toGranularity: .year) {
            return date.formatted(.dateTime.month(.abbreviated).day())
        }
        return date.formatted(date: .abbreviated, time: .omitted)
    }
}

#if DEBUG
#Preview("Markdown") {
    VStack(alignment: .leading, spacing: 12) {
        RichInlineText(block: BlockNode(text: "[Example Domain](https://example.com) and [[Utopia]]"))
        RichInlineText(block: BlockNode(text: "**Bold**, _italic_, ~~struck~~, ^^marked^^ and `code`"))
    }
    .environment(GraphStore())
    .padding()
}

#Preview("Inline task dates") {
    let store = GraphStore()
    VStack(alignment: .leading, spacing: 12) {
        ForEach(store.ensureDailyNote(for: .now).blocks.prefix(6)) { block in
            RichInlineText(block: block)
        }
    }
    .environment(store)
    .padding()
}
#endif
