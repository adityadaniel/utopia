import Foundation
import UniformTypeIdentifiers
import UIKit

enum ShareFailure: LocalizedError {
    case unavailable, unsupported, empty

    var errorDescription: String? {
        switch self {
        case .unavailable: "Utopia’s shared folder is unavailable. Check the app installation and try again."
        case .unsupported: "This item couldn’t be read. Try sharing it as a file."
        case .empty: "There’s nothing to save."
        }
    }
}

@MainActor
struct ShareReader {
    let items: [NSExtensionItem]

    func prepare(id: UUID, root: URL) async throws -> [BlockNode] {
        var blocks: [BlockNode] = []
        for item in items {
            let providers = item.attachments ?? []
            if providers.isEmpty, let text = item.attributedContentText?.string {
                blocks.append(BlockNode(text: text))
            }
            for provider in providers {
                try Task.checkCancellation()
                let block = try await read(provider, batchID: id, root: root)
                blocks.append(block)
            }
        }
        blocks.removeAll { $0.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
        guard !blocks.isEmpty else { throw ShareFailure.empty }
        return blocks
    }

    private func read(_ provider: NSItemProvider, batchID: UUID, root: URL) async throws -> BlockNode {
        let types = provider.registeredTypeIdentifiers.compactMap { UTType($0) }
        if types.contains(.fileURL) {
            return try await fileURL(provider, batchID: batchID, root: root)
        }
        if provider.hasItemConformingToTypeIdentifier(UTType.url.identifier),
           let url = try? await loadText(provider, as: .url), !url.isEmpty {
            return BlockNode(text: url)
        }
        if let type = types.first(where: { $0.conforms(to: .image) || $0.conforms(to: .audiovisualContent) || $0 == .pdf }) {
            return try await file(provider, type: type, batchID: batchID, root: root)
        }
        if provider.hasItemConformingToTypeIdentifier(UTType.plainText.identifier),
           let text = try? await loadText(provider, as: .plainText) {
            return BlockNode(text: text)
        }
        guard let type = types.first(where: { $0.conforms(to: .data) }) else { throw ShareFailure.unsupported }
        return try await file(provider, type: type, batchID: batchID, root: root)
    }

    private func loadText(_ provider: NSItemProvider, as type: UTType) async throws -> String {
        try await withCheckedThrowingContinuation { continuation in
            provider.loadItem(forTypeIdentifier: type.identifier, options: nil) { item, error in
                if let url = item as? URL, !url.isFileURL {
                    continuation.resume(returning: url.absoluteString)
                } else if let text = item as? String {
                    continuation.resume(returning: text)
                } else if let text = item as? NSAttributedString {
                    continuation.resume(returning: text.string)
                } else if let data = item as? Data, let text = String(data: data, encoding: .utf8) {
                    continuation.resume(returning: text)
                } else {
                    continuation.resume(throwing: error ?? ShareFailure.unsupported)
                }
            }
        }
    }

    private func fileURL(_ provider: NSItemProvider, batchID: UUID, root: URL) async throws -> BlockNode {
        try await withCheckedThrowingContinuation { continuation in
            provider.loadItem(forTypeIdentifier: UTType.fileURL.identifier, options: nil) { item, error in
                do {
                    let url = (item as? URL) ?? (item as? Data).flatMap { URL(dataRepresentation: $0, relativeTo: nil) }
                    guard let url, url.isFileURL else { throw error ?? ShareFailure.unsupported }
                    let scoped = url.startAccessingSecurityScopedResource()
                    defer { if scoped { url.stopAccessingSecurityScopedResource() } }
                    let block = try Self.copy(url, name: url.lastPathComponent, batchID: batchID, root: root)
                    continuation.resume(returning: block)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private func file(_ provider: NSItemProvider, type: UTType, batchID: UUID, root: URL) async throws -> BlockNode {
        var name = provider.suggestedName.map { ($0 as NSString).lastPathComponent } ?? ""
        if name.isEmpty || name.hasPrefix(".") { name = type.conforms(to: .image) ? "Image" : "Attachment" }
        if (name as NSString).pathExtension.isEmpty, let suffix = type.preferredFilenameExtension {
            name += "." + suffix
        }
        let filename = name
        return try await withCheckedThrowingContinuation { continuation in
            provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { url, error in
                do {
                    guard let url else { throw error ?? ShareFailure.unsupported }
                    let block = try Self.copy(url, name: filename, batchID: batchID, root: root)
                    continuation.resume(returning: block)
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    nonisolated private static func copy(_ source: URL, name: String, batchID: UUID, root: URL) throws -> BlockNode {
        guard try source.resourceValues(forKeys: [.isRegularFileKey]).isRegularFile == true else {
            throw ShareFailure.unsupported
        }
        var block = BlockNode(text: name)
        let file = SharedFile(batchID: batchID, id: block.id, name: name)
        let target = file.url(in: root)
        try FileManager.default.createDirectory(at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        try FileManager.default.copyItem(at: source, to: target)
        block.sharedFile = file
        return block
    }
}
