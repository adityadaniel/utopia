import Foundation

extension GraphStore {

    static func linkedTitles(in text: String) -> [String] {
        editorParts(text: text).compactMap { part in
            part.kind == .page || part.kind == .tag ? part.target?.lowercased() : nil
        }
    }

    func plainText(_ text: String) -> String {
        editorParts(text: text).map(shownText).joined()
    }

    func shownText(_ part: EditorPart) -> String {
        guard part.kind == .block else { return part.text }
        return part.target.flatMap { quotes[$0] } ?? "Block reference"
    }

    func suggestions(for text: String) -> [LinkSuggestion] {
        let lower = text.lowercased()
        guard !lower.isEmpty else { return [] }
        var out: [LinkSuggestion] = []
        let existingLinks = Set(Self.linkedTitles(in: text))

        for page in pages.values where !page.isDailyNote && page.title.count >= 3 {
            let candidates = [page.title] + page.aliases
            for candidate in candidates where candidate.count >= 3 {
                if !existingLinks.contains(page.title.lowercased()),
                   containsWholeWord(lower, word: candidate.lowercased()) {
                    if !lower.contains("[[\(candidate.lowercased())]]") {
                        out.append(LinkSuggestion(id: "p-\(page.id)", displayTitle: page.title, matchedText: candidate))
                        break
                    }
                }
            }
        }

        let datePhrases: [(String, Int)] = [
            ("tomorrow", 1),
            ("yesterday", -1),
            ("today", 0),
        ]
        for (phrase, offset) in datePhrases {
            let day = DateHelper.addingDays(offset)
            let targetTitle = DateHelper.ordinalTitle(for: day)
            if !existingLinks.contains(targetTitle.lowercased()),
               containsWholeWord(lower, word: phrase),
               !lower.contains("[[\(phrase)]]") {
                out.append(LinkSuggestion(id: "d-\(phrase)", displayTitle: targetTitle, matchedText: phrase, date: day))
            }
        }
        return Array(out.prefix(6))
    }

    private func containsWholeWord(_ text: String, word: String) -> Bool {
        guard let range = text.range(of: word) else { return false }
        let beforeOK = range.lowerBound == text.startIndex || !text[text.index(before: range.lowerBound)].isLetter
        let afterOK = range.upperBound == text.endIndex || !text[range.upperBound].isLetter
        return beforeOK && afterOK
    }

    func applySuggestion(_ suggestion: LinkSuggestion, to text: String) -> String {
        if let date = suggestion.date { registerDay(date) }
        guard let range = text.range(of: suggestion.matchedText, options: .caseInsensitive) else {
            return text + (text.hasSuffix(" ") || text.isEmpty ? "" : " ") + "[[\(suggestion.displayTitle)]]"
        }
        return text.replacingCharacters(in: range, with: "[[\(suggestion.displayTitle)]]")
    }

    func backlinks(for pageID: String) -> [LinkedRefGroup] {
        let day = pageID.hasPrefix("day-") ? DateHelper.date(from: String(pageID.dropFirst(4))) : nil
        guard let target = pages[pageID] ?? day.map({ ensureDailyNote(for: $0) }) else { return [] }
        var targetKeys = Set(([target.title] + target.aliases).map { $0.lowercased() })
        if let day { targetKeys.formUnion(linkedDays.filter { $0.value == day }.keys) }
        var grouped: [String: [LinkedRefHit]] = [:]
        var order: [String] = []

        for source in pages.values where source.id != pageID {
            if let links = pageLinks[source.id], links.isDisjoint(with: targetKeys) { continue }
            for block in source.blocks {
                let matches = !targetKeys.isDisjoint(with: Self.linkedTitles(in: block.text))
                if matches {
                    if grouped[source.id] == nil { order.append(source.id) }
                    grouped[source.id, default: []].append(
                        LinkedRefHit(
                            id: UUID(),
                            sourcePageID: source.id,
                            sourcePageTitle: source.title,
                            sourceDateISO: source.dateISO,
                            block: block
                        )
                    )
                }
            }
        }
        return order
            .sorted { (pages[$0]?.updatedAt ?? .distantPast) > (pages[$1]?.updatedAt ?? .distantPast) }
            .map { id in
                let source = pages[id]!
                return LinkedRefGroup(
                    sourcePageID: id,
                    sourcePageTitle: source.title,
                    sourceDateISO: source.dateISO,
                    hits: grouped[id] ?? []
                )
            }
    }

    func searchPages(_ query: String) -> [PageDocument] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return recentPages }
        return pages.values
            .filter { page in
                page.title.lowercased().contains(q)
                    || page.aliases.contains { $0.lowercased().contains(q) }
            }
            .sorted {
                let aStarts = $0.title.lowercased().hasPrefix(q)
                let bStarts = $1.title.lowercased().hasPrefix(q)
                if aStarts != bStarts { return aStarts }
                return $0.updatedAt > $1.updatedAt
            }
    }

    func searchBlocks(_ query: String, onlyOpenTodos: Bool = false) -> [BlockSearchResult] {
        let q = query.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return onlyOpenTodos ? allOpenTodos : [] }
        var hits: [BlockSearchResult] = []
        for page in pages.values.sorted(by: { $0.updatedAt > $1.updatedAt }) {
            for block in page.blocks {
                if onlyOpenTodos && !block.isOpenTodo { continue }
                if block.text.lowercased().contains(q) {
                    hits.append(
                        BlockSearchResult(
                            pageID: page.id,
                            pageTitle: page.title,
                            pageDateISO: page.dateISO,
                            block: block
                        )
                    )
                }
            }
        }
        return hits
    }

}
