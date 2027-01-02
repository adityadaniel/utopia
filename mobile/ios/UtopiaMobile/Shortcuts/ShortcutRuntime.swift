import Foundation
import Observation

enum ShortcutDestination: Equatable, Sendable {
    case today
    case quickCapture(asTodo: Bool)
    case page(id: String, title: String, dateISO: String?)
}

enum ShortcutError: Error, LocalizedError, CustomLocalizedStringResourceConvertible {
    case noGraph
    case graphLocked
    case emptyText
    case pageNotFound(String)
    case failed(String)

    var errorDescription: String? {
        switch self {
        case .noGraph:
            "No Utopia graph is set up yet. Open Utopia to create or connect a graph."
        case .graphLocked:
            "This graph is encrypted. Open Utopia to unlock it."
        case .emptyText:
            "Text cannot be empty."
        case let .pageNotFound(title):
            "Page \"\(title)\" could not be found."
        case let .failed(message):
            message
        }
    }

    var localizedStringResource: LocalizedStringResource {
        LocalizedStringResource(stringLiteral: errorDescription ?? "Something went wrong.")
    }
}

actor ShortcutCoreGate {
    func run<T: Sendable>(
        existing: CoreClient?,
        operation: @escaping @Sendable (CoreClient) async throws -> T
    ) async throws -> T {
        let client: CoreClient
        if let existing {
            client = existing
        } else {
            let path = Paths.graph.path
            guard FileManager.default.fileExists(atPath: path) else {
                throw ShortcutError.noGraph
            }
            do {
                client = try await CoreClient.open(
                    path: path,
                    passphrase: Keychain.get(Keychain.databasePassphrase)
                )
            } catch FfiError.Locked {
                throw ShortcutError.graphLocked
            } catch {
                throw ShortcutError.failed(AppModel.describe(error))
            }
        }
        do {
            return try await operation(client)
        } catch let error as ShortcutError {
            throw error
        } catch FfiError.Locked {
            throw ShortcutError.graphLocked
        } catch {
            throw ShortcutError.failed(AppModel.describe(error))
        }
    }
}

@MainActor
@Observable
final class ShortcutRuntime {
    static let shared = ShortcutRuntime()

    @ObservationIgnored weak var model: AppModel?
    @ObservationIgnored private let gate = ShortcutCoreGate()
    var pendingDestination: ShortcutDestination?

    private init() {}

    func attach(_ model: AppModel) {
        self.model = model
    }

    func navigate(to destination: ShortcutDestination) {
        pendingDestination = destination
    }

    func consumeDestination() -> ShortcutDestination? {
        defer { pendingDestination = nil }
        return pendingDestination
    }

    func withClient<T: Sendable>(
        _ operation: @escaping @Sendable (CoreClient) async throws -> T
    ) async throws -> T {
        let existing = model?.shortcutClient
        return try await gate.run(existing: existing, operation: operation)
    }

    func notifyWriteCompleted() async {
        if let model, model.phase == .ready {
            await model.reloadAfterShortcut()
            return
        }
        let settings = SyncSettings.load()
        guard settings.isConfigured else { return }
        _ = try? await withClient { client in
            try await client.sync(settings)
        }
    }

    func syncGraph() async throws -> String {
        let settings = SyncSettings.load()
        guard settings.isConfigured else {
            return "Sync is not configured in Utopia."
        }
        if let model, model.phase == .ready {
            await model.finishSyncing()
            return model.syncState.text
        }
        let outcome = try await withClient { client in
            try await client.sync(settings)
        }
        return ShortcutFormatting.syncOutcomeDescription(outcome)
    }
}
