// The Today screen (ios-prd §4.3): the header, the day log, the chips, the compose box and,
// in the keyboard's place, a picker. The screen itself does not scroll; only the log and,
// when it is long, the lines of the draft do.

import SwiftUI

/// Where a page screen was opened from: a page, and optionally the block to show (AC-7.2).
struct Route: Hashable {
    var pageID: String
    var blockID: String?
    var zoom = false
    var title: String?
}

struct TodayScreen: View {
    @Environment(AppModel.self) private var model
    @State private var path: [Route] = []
    @State private var searching = false
    @State private var syncOpen = false
    @State private var settingsOpen = false

    private var showsComposer: Bool {
        guard let top = path.last else { return true }
        return top.zoom
    }

    var body: some View {
        @Bindable var model = model
        VStack(spacing: 0) {
            NavigationStack(path: $path) {
                DayLog(
                    openPage: { page in path.append(Route(pageID: page)) },
                    openBlock: { block in openBlock(block) }
                )
                .frame(maxHeight: .infinity)
                .background(Tokens.paper)
                // The header of §4.3 is the system navigation bar: the day's title, the weekday
                // under it, and the sync status, Find and Settings at its trailing edge.
                .navigationTitle(model.today?.title ?? "Today")
                .navigationSubtitle(weekday)
                .toolbarTitleDisplayMode(.inlineLarge)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button {
                            syncOpen = true
                        } label: {
                            SyncStatusIcon(state: model.syncState)
                        }
                        .accessibilityLabel("Sync: \(model.syncState.text)")
                    }
                    ToolbarSpacer(.fixed, placement: .topBarTrailing)
                    ToolbarItemGroup(placement: .topBarTrailing) {
                        Button("Find", systemImage: "magnifyingglass") {
                            searching = true
                        }
                        Button("Settings", systemImage: "gearshape") {
                            settingsOpen = true
                        }
                    }
                }
                .navigationDestination(for: Route.self) { route in
                    if route.zoom {
                        BlockScreen(route: route) { target in path.append(target) }
                    } else {
                        PageScreen(route: route) { target in path.append(target) }
                    }
                }
            }
            if showsComposer {
                ComposerArea()
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .background(Tokens.paper)
        .animation(.snappy(duration: 0.25), value: showsComposer)
        .overlay {
            QuickFindOverlay { route in path.append(route) }
        }
        .sheet(isPresented: $searching) {
            SearchScreen { route in
                searching = false
                path.append(route)
            }
        }
        .sheet(isPresented: $syncOpen) {
            SyncSettingsScreen()
        }
        .sheet(isPresented: $settingsOpen) {
            SettingsScreen()
        }
        .fullScreenCover(isPresented: $model.composerExpanded) {
            ExpandedComposer()
        }
        .onChange(of: path) { _, _ in followPath() }
        .task {
            if model.phase == .launching {
                await model.launch()
            }
            await model.refreshRecents()
        }
    }

    private var weekday: String {
        Date().formatted(.dateTime.weekday(.wide))
    }

    private func openBlock(_ block: BlockView) {
        guard let today = model.today else { return }
        path.append(Route(pageID: today.id, blockID: block.id, zoom: true, title: block.plain))
    }

    private func followPath() {
        guard let top = path.last(where: \.zoom), let block = top.blockID else {
            model.setTarget(.today)
            return
        }
        model.setTarget(.block(pageID: top.pageID, blockID: block), title: top.title ?? "")
    }
}

/// The sync status in the bar (§4.3): the sync symbol, which turns while a round runs, and a
/// dot in the colour of the state. VoiceOver reads the full sentence.
struct SyncStatusIcon: View {
    let state: SyncState

    @ScaledMetric(relativeTo: .body) private var dot: CGFloat = 8

    var body: some View {
        Image(systemName: "arrow.triangle.2.circlepath")
            .symbolEffect(.rotate, options: .repeat(.continuous), isActive: state == .syncing)
            .overlay(alignment: .topTrailing) {
                Circle()
                    .fill(colour)
                    .frame(width: dot, height: dot)
                    .offset(x: dot / 2, y: -dot / 4)
            }
            .animation(.spring, value: state)
    }

    private var colour: Color {
        switch state {
        case .synced: Tokens.success
        case .syncing: Tokens.bullet
        case .offline, .off: Tokens.disabled
        case .needsAuth, .failed: Tokens.danger
        case .unsupported, .blocked: Tokens.warning
        }
    }
}

#if DEBUG
#Preview("Today") {
    TodayScreen()
        .environment(AppModel.preview())
}

#Preview("Today · Dark") {
    TodayScreen()
        .environment(AppModel.preview())
        .preferredColorScheme(.dark)
}

#Preview("Today · Empty day") {
    TodayScreen()
        .environment(AppModel.preview(today: PreviewData.emptyToday, syncState: .off, draft: PreviewData.emptyDraft))
}

#Preview("Today · Offline with an error") {
    TodayScreen()
        .environment(AppModel.preview(
            syncState: .offline(queued: 3),
            errorMessage: "Sync: the relay did not answer."
        ))
}

#Preview("Today · Suggestions") {
    TodayScreen()
        .environment(AppModel.preview(
            draft: Draft(lines: [DraftLine(text: "Meeting with Dana about the budget")]),
            suggestions: PreviewData.suggestions
        ))
}

#Preview("Today · Link picker") {
    TodayScreen()
        .environment(AppModel.preview(picker: .link))
}

#Preview("Today · Quick Find") {
    TodayScreen()
        .environment(AppModel.preview(quickFindOpen: true))
}

#Preview("Today · Day picker") {
    TodayScreen()
        .environment(AppModel.preview(picker: .date))
}

#Preview("Sync status · Every state") {
    let states: [SyncState] = [
        .off, .syncing, .synced, .offline(queued: 0), .offline(queued: 2),
        .needsAuth, .unsupported(version: 3), .failed("Timed out"),
    ]
    VStack(alignment: .leading, spacing: 12) {
        ForEach(states, id: \.text) { state in
            Label {
                Text(state.text)
            } icon: {
                SyncStatusIcon(state: state)
            }
        }
    }
    .padding()
}
#endif
