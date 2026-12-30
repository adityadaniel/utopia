import SwiftUI
import UIKit

@MainActor
@Observable
final class LinkTyping {
    private(set) var completion: EditorCompletion?

    @ObservationIgnored weak var store: GraphStore?
    @ObservationIgnored private weak var view: UITextView?
    @ObservationIgnored private var typed: NSString = ""
    @ObservationIgnored private var search: Task<Void, Never>?

    var choices: [EditorChoice] { completion?.choices ?? [] }

    var list: UIScrollView? {
        sequence(first: view?.superview, next: { $0?.superview }).lazy.compactMap { $0 as? UIScrollView }.first
    }

    func line(in space: UIView) -> CGRect? {
        guard let view, let completion, view.window != nil, view.window === space.window,
              let start = view.position(from: view.beginningOfDocument, offset: Int(completion.start)),
              let caret = view.selectedTextRange?.end else { return nil }
        let line = view.caretRect(for: start).union(view.caretRect(for: caret))
        guard line.origin.x.isFinite, line.origin.y.isFinite, line.height.isFinite else { return nil }
        return space.convert(line, from: view)
    }

    func follow(_ view: UITextView) {
        self.view = view
        search?.cancel()
        guard view.markedTextRange == nil else { return }
        let text = view.text ?? ""
        let selection = view.selectedRange
        search = Task {
            let found = selection.length == 0
                ? await store?.repository?.complete(text, caret: selection.location)
                : nil
            guard !Task.isCancelled else { return }
            typed = text as NSString
            if completion != found { completion = found }
        }
    }

    func stop(_ view: UITextView) {
        guard self.view === view else { return }
        search?.cancel()
        completion = nil
    }

    func open() {
        guard let view else { return }
        let text = view.text as NSString
        let selection = view.selectedRange
        let before = text.substring(to: selection.location)
        let space = before.isEmpty || before.last?.isWhitespace == true ? "" : " "
        insert("\(space)[[\(text.substring(with: selection))", at: selection, in: view)
    }

    func chooseFirst() -> Bool {
        guard let completion, !completion.bareTag, !completion.query.isEmpty,
              let first = completion.choices.first else { return false }
        return choose(first)
    }

    @discardableResult
    func choose(_ choice: EditorChoice) -> Bool {
        guard let view, let completion else { return false }
        let text = view.text as NSString
        let start = Int(completion.start)
        let caret = view.selectedRange.location
        guard start < caret, start <= typed.length,
              text.substring(to: start) == typed.substring(to: start) else { return false }
        let query = NSRange(location: start, length: caret - start)
        guard !text.substring(with: query).contains("]]") else { return false }
        let end = min(caret + Int(completion.closes), text.length)
        let next = text.substring(from: end).first
        let space = next.map { $0.isWhitespace || $0.isPunctuation } == true ? "" : " "
        if let day = choice.day.flatMap(DateHelper.date) {
            store?.registerDay(day, linkedAs: [choice.title, choice.day ?? ""])
        }
        search?.cancel()
        self.completion = nil
        insert(choice.insert + space, at: NSRange(location: start, length: end - start), in: view)
        return true
    }

    private func insert(_ text: String, at range: NSRange, in view: UITextView) {
        view.unmarkText()
        guard let start = view.position(from: view.beginningOfDocument, offset: range.location),
              let end = view.position(from: start, offset: range.length),
              let target = view.textRange(from: start, to: end) else { return }
        view.replace(target, withText: text)
        view.selectedRange = NSRange(location: range.location + (text as NSString).length, length: 0)
        view.delegate?.textViewDidChange?(view)
    }
}

struct LinkSuggestionBar: View {
    let link: LinkTyping
    let suggestions: [LinkSuggestion]
    let onAccept: (LinkSuggestion) -> Void

    var body: some View {
        if link.completion == nil && !suggestions.isEmpty {
            ScrollView(.horizontal) {
                HStack(spacing: 8) {
                    ForEach(suggestions) { item in
                        chip(item)
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 6)
            }
            .scrollIndicators(.hidden)
        }
    }

    private func chip(_ item: LinkSuggestion) -> some View {
        Button {
            onAccept(item)
        } label: {
            Label {
                Text("Link \(Text(item.displayTitle).fontWeight(.semibold))")
                    .lineLimit(1)
            } icon: {
                Image(systemName: item.isDate ? "calendar" : "link")
                    .foregroundStyle(RedesignTheme.accent)
            }
            .font(.subheadline)
            .foregroundStyle(RedesignTheme.ink)
            .padding(.horizontal, 12)
            .frame(maxWidth: 280, minHeight: 36)
            .fixedSize(horizontal: true, vertical: false)
            .background(
                Capsule()
                    .fill(RedesignTheme.secondarySurface)
                    .overlay(Capsule().strokeBorder(RedesignTheme.separator, lineWidth: 0.5))
            )
            .frame(minHeight: RedesignTheme.minTouchTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

#if DEBUG
#Preview("Link suggestions") {
    LinkSuggestionBar(
        link: LinkTyping(),
        suggestions: [
            LinkSuggestion(id: "1", displayTitle: "Dana", matchedText: "dana"),
            LinkSuggestion(id: "2", displayTitle: "December 26th, 2026", matchedText: "tomorrow", date: DateHelper.addingDays(1)),
        ],
        onAccept: { _ in }
    )
}
#endif
