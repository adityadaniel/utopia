import QuickLook
import SwiftUI

struct SharedFilePreview: View {
    let name: String
    let path: String?
    @State private var preview: URL?
    @State private var thumbnail: CGImage?
    @State private var failed = false

    var body: some View {
        if let path {
            Button {
                Task {
                    do {
                        preview = try await Self.previewCopy(path: path, name: name)
                    } catch {
                        failed = true
                    }
                }
            } label: {
                if let thumbnail {
                    Image(decorative: thumbnail, scale: 2)
                        .resizable()
                        .scaledToFit()
                        .clipShape(.rect(cornerRadius: 12))
                        .frame(maxWidth: 240, maxHeight: 180, alignment: .leading)
                } else {
                    Label("Preview", systemImage: "doc")
                        .font(.subheadline)
                        .foregroundStyle(RedesignTheme.accent)
                        .frame(minHeight: RedesignTheme.minTouchTarget)
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Preview \(name)")
            .quickLookPreview($preview)
            .task(id: path) {
                thumbnail = await SharedFile.thumbnail(url: URL(filePath: path), maxPixels: 720)
            }
            .alert("Couldn’t open attachment", isPresented: $failed) {}
        } else {
            Text("Attachment hasn’t downloaded yet").font(.caption).foregroundStyle(.secondary)
        }
    }

    private static func previewCopy(path: String, name: String) async throws -> URL {
        try await Task.detached {
            let source = URL(filePath: path)
            let suffix = (name as NSString).pathExtension.filter { $0.isLetter || $0.isNumber }
            let destination = URL.temporaryDirectory.appending(component: source.lastPathComponent)
                .appendingPathExtension(String(suffix.prefix(16)))
            if !FileManager.default.fileExists(atPath: destination.path) {
                try FileManager.default.copyItem(at: source, to: destination)
            }
            return destination
        }.value
    }
}
