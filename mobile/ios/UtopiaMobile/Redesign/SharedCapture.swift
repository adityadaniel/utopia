import Foundation
import ImageIO
import UniformTypeIdentifiers

struct SharedFile: Codable, Hashable, Sendable {
    let batchID: UUID
    let id: UUID
    let name: String

    func url(in root: URL) -> URL {
        root.appending(path: batchID.uuidString, directoryHint: .isDirectory)
            .appending(path: id.uuidString, directoryHint: .isDirectory)
            .appending(component: name)
    }
}

struct SharedCapture: Codable, Identifiable, Sendable {
    let id: UUID
    let savedAt: Date
    let day: String
    var blocks: [BlockNode]

    static var directory: URL? {
        FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: "group.app.utopia.mobile")?
            .appending(path: "Captures", directoryHint: .isDirectory)
    }

    init(id: UUID, blocks: [BlockNode], savedAt: Date = .now) {
        self.id = id
        self.savedAt = savedAt
        self.day = DateHelper.isoString(for: savedAt)
        self.blocks = blocks
    }

    func write(in root: URL) throws {
        let folder = root.appending(path: id.uuidString, directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try JSONEncoder().encode(self).write(to: folder.appending(path: "capture.json"), options: .atomic)
    }

    static func read(in root: URL, excluding known: Set<UUID>) throws -> (batches: [SharedCapture], unreadable: Int) {
        let manager = FileManager.default
        guard manager.fileExists(atPath: root.path) else { return ([], 0) }
        let folders = try manager.contentsOfDirectory(at: root, includingPropertiesForKeys: nil, options: .skipsHiddenFiles)
        var result: [SharedCapture] = []
        var unreadable = 0
        for folder in folders {
            guard let id = UUID(uuidString: folder.lastPathComponent), !known.contains(id) else { continue }
            let manifest = folder.appending(path: "capture.json")
            guard manager.fileExists(atPath: manifest.path) else {
                if let modified = try? folder.resourceValues(forKeys: [.contentModificationDateKey]).contentModificationDate,
                   modified.timeIntervalSinceNow < -86_400 {
                    try? manager.removeItem(at: folder)
                }
                continue
            }
            guard let batch = try? JSONDecoder().decode(Self.self, from: Data(contentsOf: manifest)),
                  batch.id == id, DateHelper.date(from: batch.day) != nil else {
                unreadable += 1
                continue
            }
            let retained = Set(batch.blocks.compactMap { $0.sharedFile?.id })
            for child in (try? manager.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)) ?? [] {
                if let fileID = UUID(uuidString: child.lastPathComponent), !retained.contains(fileID) {
                    try? manager.removeItem(at: child)
                }
            }
            result.append(batch)
        }
        return (result.sorted { $0.savedAt < $1.savedAt }, unreadable)
    }
}

extension SharedFile {
    func thumbnail(in root: URL, maxPixels: Int) async -> CGImage? {
        guard isImage else { return nil }
        return await Self.thumbnail(url: url(in: root), maxPixels: maxPixels)
    }

    static func thumbnail(url: URL, maxPixels: Int) async -> CGImage? {
        return await Task.detached(priority: .utility) { () -> CGImage? in
            guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return nil }
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: maxPixels
            ]
            return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        }.value
    }

    var isImage: Bool {
        UTType(filenameExtension: (name as NSString).pathExtension)?.conforms(to: .image) == true
    }
}

extension BlockNode {
    var webURL: URL? {
        guard !text.contains(where: \.isWhitespace), let url = URL(string: text),
              let scheme = url.scheme?.lowercased(), ["http", "https"].contains(scheme),
              url.host != nil else { return nil }
        return url
    }
}
