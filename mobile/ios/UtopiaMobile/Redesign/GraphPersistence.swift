import UIKit

struct EditorChange {
    let before: [BlockNode]
    var page: PageDocument
}

extension GraphStore {
    func save(_ page: PageDocument, replacing before: [BlockNode]) {
        guard repository != nil else { return }
        changeNumber += 1
        scheduledSync?.cancel()
        if let typingIn, page.blocks.contains(where: { $0.id == typingIn }) {
            uncommitted[typingIn] = page.id
        }
        if pending[page.id] != nil {
            pending[page.id]?.page = page
        } else {
            pending[page.id] = EditorChange(before: before, page: page)
        }
        retryWrites()
    }

    func moveTyping(to block: UUID?) {
        typingIn = block
        if uncommitted.keys.contains(where: { $0 != block }) { retryWrites() }
    }

    func retryWrites() {
        guard let repository, writing == nil else { return }
        writing = Task {
            defer { writing = nil }
            do {
                while try await writeNextChange(to: repository) {}
            } catch {
                saveError = AppModel.describe(error)
                return
            }
            scheduledSync = Task {
                do { try await Task.sleep(for: .milliseconds(550)) } catch { return }
                await model?.syncNow()
                if model?.canSync != true { await reload() }
            }
        }
    }

    private func writeNextChange(to repository: EditorRepository) async throws -> Bool {
        if let id = pending.keys.first, var change = pending.removeValue(forKey: id) {
            do {
                try await repository.save(change.page, replacing: change.before, typingIn: typingIn)
            } catch {
                change.page = pending[id]?.page ?? change.page
                pending[id] = change
                throw error
            }
            return true
        }
        if let (block, page) = uncommitted.first(where: { $0.key != typingIn }) {
            uncommitted[block] = nil
            try await repository.commit(block, in: page)
            return true
        }
        return false
    }

    func finishWriting() async {
        await writing?.value
    }

    func leaveApp() {
        let app = UIApplication.shared
        var assertion = UIBackgroundTaskIdentifier.invalid
        let end: @MainActor @Sendable () -> Void = {
            app.endBackgroundTask(assertion)
            assertion = .invalid
        }
        assertion = app.beginBackgroundTask(expirationHandler: end)
        Task {
            await saveAndSync()
            end()
        }
    }

    private func saveAndSync() async {
        let block = typingIn
        moveTyping(to: nil)
        await finishWriting()
        typingIn = block
        await model?.finishSyncing()
    }

    func moveUnsavedToDraft() {
        let unsaved = pending.values.flatMap { change in
            let saved = Dictionary(uniqueKeysWithValues: change.before.map { ($0.id, $0.text) })
            return change.page.blocks.filter { saved[$0.id] != $0.text }
        }
        braindumpDraft.removeAll(where: \.isEmpty)
        braindumpDraft += unsaved.map { DraftLineItem(text: $0.text, isTodo: $0.kind == .todo) }
        if braindumpDraft.isEmpty { braindumpDraft = [DraftLineItem()] }
        pending = [:]
        uncommitted = [:]
        Task { await reload() }
    }

    func pin(_ page: PageDocument) {
        Task {
            await finishWriting()
            await repository?.pin(page.id, pinned: page.isPinned)
        }
    }

    func reload() async {
        guard let repository else { return }
        refreshNumber += 1
        let request = refreshNumber
        await finishWriting()
        guard pending.isEmpty else { return }
        let revision = changeNumber
        do {
            let snapshot = try await repository.read()
            guard revision == changeNumber, request == refreshNumber else { return }
            let incoming = snapshot.pages
            linkedDays.merge(snapshot.days) { _, new in new }
            pageLinks = snapshot.links
            quotes = snapshot.quotes
            pages = incoming.mapValues(resolvingSchedules)
            recentPageIDs = recentPageIDs.filter { incoming[$0] != nil }
            if recentPageIDs.isEmpty {
                recentPageIDs = incoming.values.sorted { $0.updatedAt > $1.updatedAt }.prefix(12).map(\.id)
            }
            for page in incoming.values {
                if let day = page.dateISO.flatMap(DateHelper.date) {
                    linkedDays[page.title.lowercased()] = day
                    registerDay(day)
                }
            }
        } catch {
            saveError = AppModel.describe(error)
        }
    }

    func receiveShares() async {
        guard let repository, let root = SharedCapture.directory else { return }
        await finishWriting()
        do {
            let result = try await repository.importShares(from: root)
            if !result.errors.isEmpty {
                captureError = result.errors.joined(separator: "\n")
            }
            if result.changed {
                undoEntry = nil
                await reload()
                await model?.syncNow()
            }
        } catch {
            captureError = AppModel.describe(error)
        }
    }
}
