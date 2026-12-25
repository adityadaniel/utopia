import SwiftUI

struct LinkPanel: View {
    let link: LinkTyping

    @State private var place: LinkPanelPlace?

    private var isOpen: Bool { !link.choices.isEmpty }

    var body: some View {
        GeometryReader { space in
            ZStack(alignment: .topLeading) {
                if isOpen, let completion = link.completion {
                    LinkPanelTracker(link: link, place: $place)
                    if let place {
                        LinkPanelCard(
                            completion: completion, place: place, space: space.size, source: link.list,
                            choose: { link.choose($0) }
                        )
                        .transition(.asymmetric(insertion: .identity, removal: .opacity))
                    }
                }
            }
        }
        .animation(.easeOut(duration: 0.12), value: isOpen)
        .onChange(of: isOpen) { _, open in
            if !open { place = nil }
        }
        .task { await GlassRenderer.shared.prepare() }
    }
}

struct LinkPanelCard: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    @Environment(\.colorSchemeContrast) private var contrast
    @ScaledMetric(relativeTo: .body) private var rowHeight: CGFloat = 44
    @ScaledMetric(relativeTo: .footnote) private var headerHeight: CGFloat = 38
    @State private var openness: CGFloat = 0
    @State private var scroll = ScrollPosition(edge: .top)

    let completion: EditorCompletion
    let place: LinkPanelPlace
    let space: CGSize
    let source: UIView?
    let choose: (EditorChoice) -> Void

    private static let side: CGFloat = 16
    private static let gap: CGFloat = 8
    private static let inset: CGFloat = 6
    private static let halo: CGFloat = 24

    private var above: CGFloat { place.line.minY - Self.gap * 2 }
    private var below: CGFloat { space.height - place.line.maxY - Self.gap * 2 }
    private var tallest: CGFloat { headerHeight + rowHeight * 4.6 }
    private var opensAbove: Bool { above >= min(tallest, 200) || above >= below }
    private var limit: CGFloat { max(min(tallest, opensAbove ? above : below), headerHeight + rowHeight * 1.6) }
    private var height: CGFloat {
        min(limit, headerHeight + rowHeight * CGFloat(completion.choices.count) + Self.inset)
    }

    private var returnChoice: EditorChoice? {
        completion.query.isEmpty || completion.bareTag ? nil : completion.choices.first
    }

    var body: some View {
        LinkPanelFrame(
            openness: openness, height: height, limit: limit, width: max(space.width - Self.side * 2, 0),
            side: Self.side, halo: Self.halo, opensAbove: opensAbove, tail: place.line.minX,
            source: source, stamp: place.stamp, isOpaque: reduceTransparency || contrast == .increased
        ) {
            rows
        }
        .offset(y: opensAbove
            ? place.line.minY - Self.gap - limit - Self.halo
            : place.line.maxY + Self.gap - Self.halo)
        .animation(reduceMotion ? nil : .spring(duration: 0.25, bounce: 0.1), value: height)
        .onAppear {
            withAnimation(reduceMotion ? nil : .spring(duration: 0.3, bounce: 0.18)) { openness = 1 }
        }
        .onChange(of: completion.query) { scroll.scrollTo(edge: .top) }
    }

    private var rows: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(completion.query.isEmpty ? "Recent pages" : "Pages")
                .font(.footnote.weight(.medium))
                .textCase(.uppercase)
                .foregroundStyle(RedesignTheme.inkSecondary)
                .padding(.horizontal, 18)
                .padding(.bottom, 5)
                .frame(height: headerHeight, alignment: .bottomLeading)
                .accessibilityAddTraits(.isHeader)
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(completion.choices, id: \.self) { choice in
                        LinkPanelRow(
                            choice: choice, query: completion.query, isReturnChoice: choice == returnChoice,
                            height: rowHeight
                        ) {
                            choose(choice)
                        }
                    }
                }
                .padding(.horizontal, Self.inset)
                .padding(.bottom, Self.inset)
            }
            .scrollPosition($scroll)
            .scrollIndicators(.hidden)
            .scrollBounceBehavior(.basedOnSize)
            .scrollDismissesKeyboard(.never)
        }
    }
}

@Animatable
struct LinkPanelFrame<Rows: View>: View {
    static var radius: CGFloat { 22 }

    var openness: CGFloat
    var height: CGFloat
    @AnimatableIgnored var limit: CGFloat
    @AnimatableIgnored var width: CGFloat
    @AnimatableIgnored var side: CGFloat
    @AnimatableIgnored var halo: CGFloat
    @AnimatableIgnored var opensAbove: Bool
    @AnimatableIgnored var tail: CGFloat
    @AnimatableIgnored var source: UIView?
    @AnimatableIgnored var stamp: Int
    @AnimatableIgnored var isOpaque: Bool
    @AnimatableIgnored @ViewBuilder var rows: () -> Rows

    private var panel: CGRect {
        CGRect(x: side, y: halo + (opensAbove ? limit - height : 0), width: width, height: height)
    }

    private var shape: GlassShape {
        GlassShape(
            panel: panel, radius: Self.radius,
            drop: CGPoint(
                x: min(max(tail, side + Self.radius), side + width - Self.radius),
                y: opensAbove ? panel.maxY - GlassShape.dropRadius : panel.minY + GlassShape.dropRadius
            ),
            openness: openness
        )
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            if GlassRenderer.shared.isReady {
                GlassPane(shape: shape, source: source, stamp: stamp, isOpaque: isOpaque)
            } else {
                Color.clear
                    .frame(width: panel.width, height: panel.height)
                    .glassEffect(.regular, in: .rect(cornerRadius: Self.radius))
                    .offset(x: panel.minX, y: panel.minY)
            }
            rows()
                .frame(width: panel.width, height: panel.height, alignment: .top)
                .clipShape(GlassCutout(frame: shape.current.offsetBy(dx: -panel.minX, dy: -panel.minY), radius: Self.radius))
                .contentShape(.rect)
                .opacity(min(max((openness - 0.45) / 0.45, 0), 1))
                .offset(x: panel.minX, y: panel.minY)
        }
        .frame(width: width + side * 2, height: limit + halo * 2, alignment: .topLeading)
    }
}

private struct GlassCutout: Shape {
    let frame: CGRect
    let radius: CGFloat

    func path(in rect: CGRect) -> Path {
        let radius = min(radius, frame.width / 2, frame.height / 2)
        return Path(roundedRect: frame, cornerRadius: max(radius, 0), style: .continuous)
    }
}

struct LinkPanelRow: View {
    let choice: EditorChoice
    let query: String
    let isReturnChoice: Bool
    let height: CGFloat
    let action: () -> Void

    private var match: Range<String.Index>? {
        query.isEmpty ? nil : choice.title.range(of: query, options: [.caseInsensitive, .diacriticInsensitive])
    }

    private var title: AttributedString {
        var text = AttributedString(choice.creates ? "Create “\(choice.title)”" : choice.title)
        guard !choice.creates, let match else { return text }
        let start = choice.title.distance(from: choice.title.startIndex, to: match.lowerBound)
        let length = choice.title.distance(from: match.lowerBound, to: match.upperBound)
        let from = text.index(text.startIndex, offsetByCharacters: start)
        text[from..<text.index(from, offsetByCharacters: length)].font = .body.weight(.semibold)
        return text
    }

    private var cut: Text.TruncationMode {
        guard let match, !choice.creates else { return .tail }
        let end = choice.title.distance(from: choice.title.startIndex, to: match.upperBound)
        return end > 28 ? .head : .tail
    }

    private var symbol: String {
        choice.creates ? "plus" : choice.day == nil ? "text.document" : "calendar"
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Image(systemName: symbol)
                    .font(.body)
                    .foregroundStyle(choice.creates ? RedesignTheme.accent : RedesignTheme.inkSecondary)
                    .frame(width: 24)
                Text(title)
                    .font(.body)
                    .foregroundStyle(RedesignTheme.ink)
                    .lineLimit(1)
                    .truncationMode(cut)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 12)
            .frame(height: height)
            .contentShape(.rect)
        }
        .buttonStyle(LinkPanelRowStyle(isReturnChoice: isReturnChoice))
        .accessibilityLabel(choice.creates ? "Create page \(choice.title)" : "Link \(choice.title)")
        .accessibilityHint(isReturnChoice ? "Return also selects this page" : "")
    }
}

private struct LinkPanelRowStyle: ButtonStyle {
    let isReturnChoice: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .background(
                RedesignTheme.tertiaryFill.opacity(configuration.isPressed || isReturnChoice ? 1 : 0),
                in: .rect(cornerRadius: LinkPanelFrame<EmptyView>.radius - 6, style: .continuous)
            )
    }
}

#if DEBUG
private struct LinkPanelPreview: View {
    let query: String
    let line: CGRect

    var body: some View {
        GeometryReader { space in
            ZStack(alignment: .topLeading) {
                RedesignTheme.background
                LinkPanelCard(
                    completion: EditorCompletion(
                        start: 0, closes: 0, query: query, bareTag: false,
                        choices: [
                            EditorChoice(title: "Reading list", day: nil, creates: false, insert: "[[Reading list]]"),
                            EditorChoice(title: "Notes on the long road to a small and calm release", day: nil, creates: false, insert: ""),
                            EditorChoice(title: "December 26th, 2026", day: "2026-12-26", creates: false, insert: ""),
                            EditorChoice(title: "re", day: nil, creates: true, insert: "[[re]]"),
                        ]
                    ),
                    place: LinkPanelPlace(line: line, stamp: 0), space: space.size, source: nil, choose: { _ in }
                )
            }
        }
        .task { await GlassRenderer.shared.prepare() }
    }
}

#Preview("Above the line") {
    LinkPanelPreview(query: "re", line: CGRect(x: 60, y: 420, width: 2, height: 22))
}

#Preview("Below the line, dark") {
    LinkPanelPreview(query: "", line: CGRect(x: 60, y: 60, width: 2, height: 22))
        .preferredColorScheme(.dark)
}
#endif
