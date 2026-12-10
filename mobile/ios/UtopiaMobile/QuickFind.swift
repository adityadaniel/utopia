import SwiftUI

private let pullToOpen: CGFloat = 80

extension View {
    func pullToFind() -> some View {
        modifier(PullToFind())
    }
}

struct PullToFind: ViewModifier {
    @Environment(AppModel.self) private var model
    @State private var pull: CGFloat = 0
    @State private var dragging = false
    @State private var armed = false

    func body(content: Content) -> some View {
        content
            .onScrollGeometryChange(for: CGFloat.self) { geometry in
                max(0, -(geometry.contentOffset.y + geometry.contentInsets.top))
            } action: { _, distance in
                pull = distance
                if dragging {
                    armed = distance >= pullToOpen
                }
            }
            .onScrollPhaseChange { old, new in
                dragging = new == .interacting
                if old == .interacting, new != .interacting {
                    if armed {
                        model.quickFindOpen = true
                    }
                    armed = false
                }
            }
            .sensoryFeedback(.impact(weight: .light), trigger: armed) { _, now in now }
            .overlay(alignment: .top) {
                PullPill(armed: armed, progress: min(1, pull / pullToOpen))
                    .frame(height: max(0, pull), alignment: .center)
                    .clipped()
                    .opacity(pull > 8 ? 1 : 0)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
    }
}

struct PullPill: View {
    let armed: Bool
    let progress: CGFloat

    @ScaledMetric(relativeTo: .subheadline) private var textSize: CGFloat = 15
    @ScaledMetric(relativeTo: .subheadline) private var height: CGFloat = 36

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass")
            Text("Quick Find")
        }
        .font(.system(size: textSize, weight: .medium))
        .foregroundStyle(armed ? Tokens.paper : Tokens.muted)
        .frame(maxWidth: .infinity)
        .frame(height: height)
        .background(Capsule().fill(armed ? Tokens.link : Tokens.selected))
        .padding(.horizontal, Metrics.sideMargin)
        .scaleEffect(0.9 + 0.1 * progress)
        .animation(.snappy(duration: 0.2), value: armed)
    }
}

struct QuickFindOverlay: View {
    @Environment(AppModel.self) private var model
    let open: (Route) -> Void

    var body: some View {
        ZStack(alignment: .top) {
            if model.quickFindOpen {
                Tokens.scrim
                    .ignoresSafeArea()
                    .onTapGesture { model.quickFindOpen = false }
                    .accessibilityHidden(true)
                    .transition(.opacity)
                QuickFindCard { route in
                    model.quickFindOpen = false
                    open(route)
                }
                .padding(.horizontal, Metrics.sideMargin)
                .padding(.top, 8)
                .transition(.scale(scale: 0.9, anchor: .top).combined(with: .opacity))
            }
        }
        .animation(.spring(duration: 0.35, bounce: 0.2), value: model.quickFindOpen)
    }
}

struct QuickFindCard: View {
    @Environment(AppModel.self) private var model
    let open: (Route) -> Void

    @State private var query = ""
    @FocusState private var focused: Bool

    @ScaledMetric(relativeTo: .body) private var textSize: CGFloat = 16
    @ScaledMetric(relativeTo: .caption) private var noteSize: CGFloat = 13
    @ScaledMetric(relativeTo: .body) private var fieldHeight: CGFloat = 44
    @ScaledMetric(relativeTo: .body) private var iconSize: CGFloat = 16
    @ScaledMetric(relativeTo: .body) private var listLimit: CGFloat = 320

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                HStack(spacing: 6) {
                    Image(systemName: "magnifyingglass")
                        .foregroundStyle(Tokens.muted)
                    TextField("Quick Find", text: $query)
                        .font(.system(size: textSize))
                        .focused($focused)
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.never)
                        .submitLabel(.go)
                }
                .padding(.horizontal, 12)
                .frame(height: fieldHeight)
                .background(Capsule().fill(Tokens.shelf))
                Button {
                    model.quickFindOpen = false
                } label: {
                    Image(systemName: "xmark")
                        .font(.system(size: iconSize, weight: .semibold))
                        .foregroundStyle(Tokens.ink3)
                        .frame(width: fieldHeight, height: fieldHeight)
                        .background(Circle().fill(Tokens.shelf))
                        .frame(width: Metrics.control, height: Metrics.control)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Close")
            }
            .padding(12)
            ScrollView {
                FindResultsList(query: query, open: open)
            }
            .frame(maxHeight: listLimit)
            .fixedSize(horizontal: false, vertical: true)
            .scrollBounceBehavior(.basedOnSize)
            Text("Open a page, a day or a block.")
                .font(.system(size: noteSize))
                .foregroundStyle(Tokens.muted)
                .multilineTextAlignment(.center)
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
        }
        .background(
            RoundedRectangle(cornerRadius: Metrics.boxRadius, style: .continuous)
                .fill(Tokens.paper)
        )
        .onAppear {
            focused = true
            Task { await model.refreshRecents() }
        }
        .accessibilityAddTraits(.isModal)
    }
}

struct FindResultsList: View {
    @Environment(AppModel.self) private var model
    let query: String
    let open: (Route) -> Void

    @State private var results = SearchResults(pages: [], blocks: [])

    @ScaledMetric(relativeTo: .body) private var textSize: CGFloat = 16
    @ScaledMetric(relativeTo: .caption) private var noteSize: CGFloat = 12

    private var trimmed: String { query.trimmingCharacters(in: .whitespaces) }

    var body: some View {
        LazyVStack(spacing: 0) {
            if trimmed.isEmpty {
                Text("Recent")
                    .font(.label(noteSize))
                    .foregroundStyle(Tokens.muted)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 20)
                    .padding(.vertical, 6)
                ForEach(days, id: \.id) { page in
                    row(title: page.title, note: "Day", route: Route(pageID: page.id))
                }
                ForEach(recent, id: \.id) { page in
                    row(title: page.title, note: page.date == nil ? "Page" : "Day", route: Route(pageID: page.id))
                }
            } else {
                ForEach(results.pages, id: \.id) { page in
                    row(title: page.title, note: "Page", route: Route(pageID: page.id))
                }
                ForEach(results.blocks, id: \.blockId) { hit in
                    row(title: hit.text, note: hit.pageTitle, route: Route(pageID: hit.pageId, blockID: hit.blockId))
                }
                if results.pages.isEmpty && results.blocks.isEmpty {
                    Text("No page with this title.")
                        .font(.system(size: textSize))
                        .foregroundStyle(Tokens.muted)
                        .padding(.vertical, 24)
                }
            }
        }
        .task(id: trimmed) {
            guard !trimmed.isEmpty else {
                results = SearchResults(pages: [], blocks: [])
                return
            }
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            if let found = await model.search(trimmed) {
                results = found
            }
        }
    }

    private var days: [PageRef] {
        var out: [PageRef] = []
        if let today = model.today, today.exists {
            out.append(PageRef(id: today.id, title: today.title, date: today.date))
        }
        if let yesterday = model.earlier.first, yesterday.exists {
            out.append(PageRef(id: yesterday.id, title: yesterday.title, date: yesterday.date))
        }
        return out
    }

    private var recent: [PageRef] {
        let shown = Set(days.map(\.id))
        return model.recentPages.filter { !shown.contains($0.id) }.prefix(8).map { $0 }
    }

    private func row(title: String, note: String, route: Route) -> some View {
        Button {
            open(route)
        } label: {
            HStack(spacing: 8) {
                Text(title)
                    .font(.system(size: textSize))
                    .foregroundStyle(Tokens.ink)
                    .lineLimit(2)
                Spacer(minLength: 8)
                Text(note)
                    .font(.label(noteSize))
                    .foregroundStyle(Tokens.muted)
                    .lineLimit(1)
            }
            .padding(.horizontal, 20)
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

#if DEBUG
#Preview("Quick Find") {
    Tokens.paper
        .overlay { QuickFindOverlay { _ in } }
        .environment(AppModel.preview(quickFindOpen: true))
}

#Preview("Quick Find · Dark") {
    Tokens.paper
        .overlay { QuickFindOverlay { _ in } }
        .environment(AppModel.preview(quickFindOpen: true))
        .preferredColorScheme(.dark)
}

#Preview("Pull pill") {
    VStack(spacing: 16) {
        PullPill(armed: false, progress: 0.5)
        PullPill(armed: true, progress: 1)
    }
    .padding(.vertical)
}
#endif
