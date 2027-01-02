import Foundation

enum ShortcutFormatting {
    static func parseOutlineLines(
        _ raw: String,
        asTodo: Bool,
        dueDateISO: String? = nil,
        createdMs: Int64 = Int64(Date.now.timeIntervalSince1970 * 1000)
    ) throws -> [EditorLine] {
        let normalized = raw
            .replacingOccurrences(of: "\r\n", with: "\n")
            .replacingOccurrences(of: "\r", with: "\n")
        let rawLines = normalized.split(separator: "\n", omittingEmptySubsequences: false)
        var parsed: [(text: String, depth: Int)] = []
        for slice in rawLines {
            let expanded = String(slice).replacingOccurrences(of: "\t", with: "  ")
            let leadingSpaces = expanded.prefix { $0 == " " }.count
            let trimmed = expanded.dropFirst(leadingSpaces).trimmingCharacters(in: .whitespaces)
            guard !trimmed.isEmpty else { continue }
            parsed.append((text: trimmed, depth: leadingSpaces / 2))
        }
        guard !parsed.isEmpty else { return [] }

        var lines: [EditorLine] = []
        var previousDepth = 0
        for (index, item) in parsed.enumerated() {
            let depth = index == 0 ? 0 : min(item.depth, previousDepth + 1)
            previousDepth = depth
            let id = try editorBlockId(uuid: UUID().uuidString, createdMs: createdMs + Int64(index))
            lines.append(
                EditorLine(
                    id: id,
                    text: item.text,
                    depth: UInt32(depth),
                    kind: asTodo ? "todo" : "bullet",
                    level: 0,
                    checked: false,
                    collapsed: false,
                    deadline: (asTodo && index == 0) ? dueDateISO : nil
                )
            )
        }
        return lines
    }

    static func formatOutline(blocks: [BlockView]) -> String {
        blocks.compactMap { block -> String? in
            let body = block.plain.trimmingCharacters(in: .whitespacesAndNewlines)
            let fallback = (block.placeholder ?? block.text).trimmingCharacters(in: .whitespacesAndNewlines)
            let display = body.isEmpty ? fallback : body
            guard !display.isEmpty else { return nil }
            let indent = String(repeating: "  ", count: Int(block.depth))
            let prefix: String
            if block.kind == "todo" {
                prefix = block.checked ? "- [x] " : "- [ ] "
            } else {
                prefix = "- "
            }
            return indent + prefix + display
        }.joined(separator: "\n")
    }

    static func formatOpenTodos(from page: PageView) -> [String] {
        page.blocks.compactMap { block in
            guard block.kind == "todo", !block.checked else { return nil }
            let text = block.plain.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else { return nil }
            return text
        }
    }

    static func formatOpenTodos(from pages: [EditorPage], includePageTitle: Bool) -> [String] {
        let sorted = pages.sorted { $0.updatedMs > $1.updatedMs }
        var items: [String] = []
        for page in sorted {
            for row in page.rows {
                let line = row.line
                guard line.kind == "todo", !line.checked else { continue }
                let text = line.text.trimmingCharacters(in: .whitespacesAndNewlines)
                guard !text.isEmpty else { continue }
                if includePageTitle {
                    items.append("\(text) (\(page.title))")
                } else {
                    items.append(text)
                }
            }
        }
        return items
    }

    static func isoDate(for date: Date, calendar: Calendar = .current) -> String {
        let comps = calendar.dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", comps.year ?? 1970, comps.month ?? 1, comps.day ?? 1)
    }

    static func syncOutcomeDescription(_ outcome: SyncOutcome) -> String {
        switch outcome {
        case .synced:
            return "Synced"
        case let .partial(summary, _, blocked):
            if summary.failed > 0 {
                return summary.failed == 1 ? "1 page could not sync" : "\(summary.failed) pages could not sync"
            }
            if blocked > 0 {
                return blocked == 1
                    ? "1 page waits for changes from another device"
                    : "\(blocked) pages wait for changes from another device"
            }
            return "Synced"
        case let .offline(queued):
            return queued == 1 ? "Offline — 1 change queued" : "Offline — \(queued) changes queued"
        case .needsAuth:
            return "Sign-in required"
        case let .unsupported(version):
            return version > 0 ? "Update the app (relay v\(version))" : "Update the app"
        case .busy:
            return "Sync already in progress"
        case let .localError(message):
            return message
        }
    }
}
