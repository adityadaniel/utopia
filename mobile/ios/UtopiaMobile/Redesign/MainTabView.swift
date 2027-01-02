import SwiftUI
import Combine

enum UtopiaTab: Hashable {
    case today
    case notes
    case search
}

struct MainTabView: View {
    @Environment(GraphStore.self) private var store
    @Environment(\.scenePhase) private var scenePhase
    @State private var selectedTab: UtopiaTab = .today
    @State private var editingBlockID: UUID?
    @State private var todayPath: [RedesignRoute] = []
    @State private var braindumpOpen = false
    @State private var braindumpStartAsTodo = false
    @State private var settingsOpen = false

    private var hasDraftContent: Bool {
        store.braindumpDraft.contains { !$0.isEmpty }
    }

    var body: some View {
        TabView(selection: $selectedTab) {
            Tab("Today", systemImage: "calendar", value: .today) {
                TodayView(
                    editingBlockID: $editingBlockID,
                    path: $todayPath,
                    onOpenSettings: { settingsOpen = true }
                )
            }

            Tab("Notes", systemImage: "books.vertical", value: .notes) {
                NotesHubView(
                    editingBlockID: $editingBlockID,
                    onOpenSettings: { settingsOpen = true }
                )
            }

            Tab("Search", systemImage: "magnifyingglass", value: .search, role: .search) {
                SearchTabView(editingBlockID: $editingBlockID)
            }
        }
        .onReceive(NotificationCenter.default.publisher(for: .NSCalendarDayChanged)) { _ in
            store.refreshDay()
        }
        .task(id: scenePhase) {
            if scenePhase == .background { store.leaveApp() }
            guard scenePhase == .active else { return }
            store.refreshDay()
            await store.receiveShares()
            while (try? await Task.sleep(for: .seconds(30))) != nil {
                if editingBlockID == nil { await store.model?.syncNow() }
            }
        }
        .onChange(of: editingBlockID) { _, block in
            store.moveTyping(to: block)
        }
        .onChange(of: ShortcutRuntime.shared.pendingDestination, initial: true) { _, destination in
            guard destination != nil else { return }
            Task { await handlePendingShortcut() }
        }
        .alert("Changes not saved", isPresented: Binding(
            get: { store.saveError != nil },
            set: { if !$0 { store.saveError = nil } }
        )) {
            Button("Retry") { store.retryWrites() }
            Button("Move to Draft") { store.moveUnsavedToDraft() }
        } message: {
            Text(store.saveError ?? "")
        }
        .alert("Shared Items", isPresented: Binding(
            get: { store.captureError != nil },
            set: { if !$0 { store.captureError = nil } }
        )) {
            Button("OK", role: .cancel) {}
        } message: {
            Text(store.captureError ?? "")
        }
        .tabBarMinimizeBehavior(.onScrollDown)
        .tabViewBottomAccessory(isEnabled: editingBlockID == nil) {
            BraindumpAccessoryBar(
                hasDraft: hasDraftContent,
                onOpenBraindump: {
                    braindumpStartAsTodo = false
                    braindumpOpen = true
                },
                onOpenTodoBraindump: {
                    braindumpStartAsTodo = true
                    braindumpOpen = true
                }
            )
        }
        .overlay(alignment: .top) {
            if let undo = store.undoEntry {
                HStack(spacing: 12) {
                    Text(undo.message)
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(RedesignTheme.ink)
                    Spacer()
                    Button("Undo") {
                        store.performUndo()
                    }
                    .font(.subheadline.weight(.semibold))
                    .foregroundStyle(RedesignTheme.accent)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .background(
                    Capsule()
                        .fill(.regularMaterial)
                        .overlay(
                            Capsule().strokeBorder(RedesignTheme.separator, lineWidth: 0.5)
                        )
                )
                .padding(.horizontal, 16)
                .padding(.top, 8)
                .transition(.move(edge: .top).combined(with: .opacity))
            }
        }
        .animation(.spring(duration: 0.3, bounce: 0.15), value: store.undoEntry)
        .sheet(isPresented: $braindumpOpen) {
            BraindumpSheet(startAsTodo: braindumpStartAsTodo)
                .presentationDetents([.medium, .large])
                .presentationDragIndicator(.visible)
        }
        .sheet(isPresented: $settingsOpen) {
            RedesignSettingsSheet()
        }
        .tint(RedesignTheme.accent)
    }

    private func handlePendingShortcut() async {
        guard let destination = ShortcutRuntime.shared.consumeDestination() else { return }
        editingBlockID = nil
        switch destination {
        case .today:
            selectedTab = .today
            todayPath = []
            store.refreshDay()
            store.selectedDay = store.currentDay
        case let .quickCapture(asTodo):
            selectedTab = .today
            todayPath = []
            store.refreshDay()
            store.selectedDay = store.currentDay
            braindumpStartAsTodo = asTodo
            braindumpOpen = true
        case let .page(id, title, dateISO):
            selectedTab = .today
            if let dateISO, let day = DateHelper.date(from: dateISO) {
                todayPath = []
                store.selectedDay = day
                return
            }
            if let existing = store.page(id: id) ?? store.findPage(named: title) {
                todayPath = [.page(existing.id)]
                return
            }
            await store.reload()
            if let loaded = store.page(id: id) ?? store.findPage(named: title) {
                todayPath = [.page(loaded.id)]
            }
        }
    }
}

struct BraindumpAccessoryBar: View {
    @Environment(\.tabViewBottomAccessoryPlacement) private var placement
    let hasDraft: Bool
    let onOpenBraindump: () -> Void
    let onOpenTodoBraindump: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Button(action: onOpenBraindump) {
                HStack(spacing: 8) {
                    Image(systemName: hasDraft ? "square.and.pencil" : "plus.circle.fill")
                        .font(.body.weight(.semibold))
                        .foregroundStyle(RedesignTheme.accent)
                    Text(hasDraft ? "Continue draft…" : "Braindump to Today…")
                        .font(.subheadline.weight(.medium))
                        .foregroundStyle(hasDraft ? RedesignTheme.ink : RedesignTheme.inkSecondary)
                        .lineLimit(1)
                    Spacer(minLength: 4)
                }
                .padding(.leading, placement == .inline ? 4 : 6)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel(hasDraft ? "Continue braindump draft" : "Braindump to Today")

            if placement != .inline {
                Button(action: onOpenTodoBraindump) {
                    Image(systemName: "checkmark.square")
                        .font(.body)
                        .foregroundStyle(RedesignTheme.inkSecondary)
                        .frame(width: 36, height: 36)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Quick to-do")
            }
        }
        .padding(.horizontal, 12)
        .frame(maxWidth: .infinity, minHeight: 44)
    }
}

#if DEBUG
#Preview("Main tabs") {
    MainTabView()
        .environment(GraphStore())
}

#Preview("Main tabs · Dark") {
    MainTabView()
        .environment(GraphStore())
        .preferredColorScheme(.dark)
}
#endif
