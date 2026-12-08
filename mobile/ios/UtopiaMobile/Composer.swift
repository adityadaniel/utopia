import SwiftUI

struct ComposerArea: View {
    @Environment(AppModel.self) private var model
    var expanded = false

    @ScaledMetric(relativeTo: .caption) private var statusSize: CGFloat = 13
    @ScaledMetric(relativeTo: .body) private var gap: CGFloat = 7
    @ScaledMetric(relativeTo: .body) private var bottomInset: CGFloat = 5

    var body: some View {
        VStack(spacing: 0) {
            if let message = model.errorMessage {
                Text(message)
                    .font(.system(size: statusSize))
                    .foregroundStyle(Tokens.danger)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Metrics.sideMargin)
                    .padding(.top, 6)
            }
            VStack(spacing: gap) {
                if model.hasSuggestions && model.picker == nil {
                    SuggestionRow()
                }
                ComposeBox(expanded: expanded)
            }
            .frame(maxHeight: expanded ? .infinity : nil, alignment: .bottom)
            .padding(.horizontal, Metrics.sideMargin)
            .padding(.top, 8)
            .padding(.bottom, bottomInset)

            if model.composerExpanded == expanded {
                switch model.picker {
                case .link: LinkPickerPanel()
                case .date: DayPickerPanel()
                case nil: EmptyView()
                }
            }
        }
        .background(Tokens.paper)
    }
}

struct ExpandedComposer: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        NavigationStack {
            ComposerArea(expanded: true)
                .navigationTitle(title)
                .toolbarTitleDisplayMode(.inlineLarge)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button {
                            model.composerExpanded = false
                        } label: {
                            Label("Collapse", systemImage: "arrow.down.right.and.arrow.up.left")
                        }
                    }
                }
        }
    }

    private var title: String {
        if model.isTodayTarget {
            return model.today?.title ?? "Today"
        }
        return model.targetTitle
    }
}

#if DEBUG
#Preview("Composer") {
    VStack {
        Spacer()
        ComposerArea()
    }
    .environment(AppModel.preview())
}

#Preview("Composer · Expanded") {
    ExpandedComposer()
        .environment(AppModel.preview())
}

#Preview("Composer · Expanded · Dark") {
    ExpandedComposer()
        .environment(AppModel.preview())
        .preferredColorScheme(.dark)
}
#endif
