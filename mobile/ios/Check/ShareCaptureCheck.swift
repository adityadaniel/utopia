import Foundation

@main
struct IO1ShareCheck {
    static func main() throws {
        let root = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        let today = Calendar.current.startOfDay(for: .now)
        let lastNight = today.addingTimeInterval(-1)
        let batch = SharedCapture(id: UUID(), blocks: [BlockNode(text: "Before midnight")], savedAt: lastNight)
        var current = SharedCapture(
            id: UUID(),
            blocks: [BlockNode(text: "https://example.org/"), BlockNode(text: "Note")],
            savedAt: today
        )
        try current.write(in: root)
        try batch.write(in: root)
        let unreadable = root.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: unreadable, withIntermediateDirectories: true)
        try Data("invalid".utf8).write(to: unreadable.appending(path: "capture.json"))
        let pending = root.appending(path: UUID().uuidString)
        try FileManager.default.createDirectory(at: pending, withIntermediateDirectories: true)
        let first = try SharedCapture.read(in: root, excluding: [])
        precondition(first.batches.map(\.id) == [batch.id, current.id])
        precondition(first.batches.first?.day == DateHelper.isoString(for: lastNight))
        precondition(first.batches.last?.day == DateHelper.isoString(for: today))
        precondition(first.batches.last?.blocks.first?.webURL?.host == "example.org")
        precondition(first.unreadable == 1)
        let again = try SharedCapture.read(in: root, excluding: Set(first.batches.map(\.id)))
        precondition(again.batches.isEmpty)
        current.blocks.removeFirst()
        current.blocks[0].text = "Edited"
        try current.write(in: root)
        let reopened = try SharedCapture.read(in: root, excluding: [batch.id])
        precondition(reopened.batches.first?.blocks == current.blocks)
        print("IO-1 passed for capture day, multiple items, interrupted and malformed batches, duplicate prevention, edits and deletions")
    }
}
