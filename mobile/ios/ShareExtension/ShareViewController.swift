import SwiftUI
import UIKit

final class ShareViewController: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        guard let context = extensionContext else { return }
        let host = UIHostingController(rootView: ShareSheet(context: context))
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(host.view)
        host.didMove(toParent: self)
    }
}

private struct ShareSheet: View {
    let context: NSExtensionContext
    @State private var id = UUID()
    @State private var blocks: [BlockNode] = []
    @State private var failure: String?
    @State private var finished = false

    var body: some View {
        NavigationStack {
            Group {
                if let failure {
                    ContentUnavailableView {
                        Label("Couldn’t save to Today", systemImage: "square.and.arrow.down")
                    } description: {
                        Text(failure)
                    } actions: {
                        Button("Try Again") {
                            cleanup()
                            id = UUID()
                            blocks = []
                            self.failure = nil
                        }
                    }
                } else if blocks.isEmpty {
                    ProgressView("Preparing…")
                } else {
                    List {
                        Section {
                            ForEach(blocks) { block in
                                ShareItemRow(block: block, single: blocks.count == 1)
                            }
                        } footer: {
                            Text("Adds to today’s daily note on this iPhone.")
                        }
                    }
                }
            }
            .navigationTitle("Save to Today")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .cancel) {
                        finished = true
                        cleanup()
                        context.cancelRequest(withError: CancellationError())
                    }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Save", role: .confirm, action: save)
                        .disabled(blocks.isEmpty || failure != nil || finished)
                }
            }
        }
        .task(id: id) { await prepare(id: id) }
        .onDisappear {
            if !finished { cleanup() }
        }
    }

    private func prepare(id: UUID) async {
        do {
            guard let root = SharedCapture.directory else { throw ShareFailure.unavailable }
            let reader = ShareReader(items: context.inputItems.compactMap { $0 as? NSExtensionItem })
            let result = try await reader.prepare(id: id, root: root)
            guard !finished, !Task.isCancelled else { cleanup(); return }
            blocks = result
        } catch {
            cleanup()
            failure = error.localizedDescription
        }
    }

    private func cleanup() {
        guard let root = SharedCapture.directory else { return }
        try? FileManager.default.removeItem(at: root.appending(path: id.uuidString))
    }

    private func save() {
        do {
            guard let root = SharedCapture.directory else { throw ShareFailure.unavailable }
            try SharedCapture(id: id, blocks: blocks).write(in: root)
            finished = true
            context.completeRequest(returningItems: nil)
        } catch {
            failure = error.localizedDescription
        }
    }
}

private struct ShareItemRow: View {
    let block: BlockNode
    let single: Bool
    @State private var thumbnail: CGImage?

    var body: some View {
        Group {
            if single, let thumbnail {
                VStack(spacing: 12) {
                    Image(decorative: thumbnail, scale: 2)
                        .resizable()
                        .scaledToFit()
                        .clipShape(.rect(cornerRadius: 12))
                        .frame(maxHeight: 360)
                    Text(verbatim: block.text)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 6)
            } else {
                HStack(spacing: 12) {
                    if let thumbnail {
                        Image(decorative: thumbnail, scale: 2)
                            .resizable()
                            .scaledToFill()
                            .frame(width: 48, height: 48)
                            .clipShape(.rect(cornerRadius: 8))
                    } else {
                        Image(systemName: symbol)
                            .foregroundStyle(.tint)
                            .accessibilityHidden(true)
                    }
                    Text(verbatim: block.text).lineLimit(single ? 12 : 4)
                }
            }
        }
        .task(id: block.id) {
            guard let root = SharedCapture.directory, let file = block.sharedFile else { return }
            thumbnail = await file.thumbnail(in: root, maxPixels: single ? 960 : 144)
        }
    }

    private var symbol: String {
        if let file = block.sharedFile { return file.isImage ? "photo" : "doc" }
        return block.webURL == nil ? "doc.text" : "link"
    }
}
