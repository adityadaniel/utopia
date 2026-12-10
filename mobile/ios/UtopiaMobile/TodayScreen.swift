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
    @State private var settingsOpen = false

    @ScaledMetric(relativeTo: .caption) private var statusSize: CGFloat = 13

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
                // The header of §4.3 is the system navigation bar: the day's title, the
                // weekday under it, and the sync status and Find in the bar's trailing edge.
                .navigationTitle(model.today?.title ?? "Today")
                .navigationSubtitle(weekday)
                .toolbarTitleDisplayMode(.inlineLarge)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button {
                            settingsOpen = true
                        } label: {
                            SyncStatusLine(state: model.syncState, size: statusSize)
                        }
                        .accessibilityLabel("Sync: \(model.syncState.text)")
                    }
                    ToolbarSpacer(.fixed, placement: .topBarTrailing)
                    ToolbarItem(placement: .topBarTrailing) {
                        Button {
                            searching = true
                        } label: {
                            Label("Find", systemImage: "magnifyingglass")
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
        .sheet(isPresented: $settingsOpen) {
            SyncSettingsScreen()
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

/// The sync dot and its short text (§4.3). The dot is the one colour a reader reads at a
/// glance: `success` when in sync, `disabled` when offline.
struct SyncStatusLine: View {
    let state: SyncState
    let size: CGFloat

    var body: some View {
        HStack(spacing: 6) {
            Circle()
                .fill(colour)
                .frame(width: 8, height: 8)
            Text(state.shortText)
                .font(.system(size: size))
                .foregroundStyle(Tokens.muted)
                .lineLimit(1)
        }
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
            SyncStatusLine(state: state, size: 13)
        }
    }
    .padding()
}
#endif
