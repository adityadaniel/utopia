import SwiftUI

struct TodayView: View {
    @Environment(GraphStore.self) private var store
    @Binding var editingBlockID: UUID?
    let onOpenSettings: () -> Void

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var showingTodos = false
    @State private var path: [RedesignRoute] = []

    private var selectedPage: PageDocument {
        store.ensureDailyNote(for: store.selectedDay)
    }

    private var isTodaySelected: Bool {
        Calendar.current.isDateInToday(store.selectedDay)
    }

    private var weekDays: [Date] {
        (-3...3).map { DateHelper.addingDays($0, to: store.currentDay) }
    }

    var body: some View {
        NavigationStack(path: $path) {
            OutlineEditorList(
                pageID: selectedPage.id,
                blocks: selectedPage.blocks,
                highlightBlockID: nil,
                emptyMessage: isTodaySelected ? "Nothing captured for today yet." : "No notes on this day.",
                addPlaceholder: isTodaySelected ? "Add a thought…" : "Add to this day…",
                editingBlockID: $editingBlockID,
                onOpenPageTitle: { title in
                    let page = store.openOrCreatePage(titled: title)
                    path.append(.page(page.id))
                },
                onFocusBlock: { blockID in
                    path.append(.focusBlock(pageID: selectedPage.id, blockID: blockID))
                },
                onAddBlock: {
                    store.appendBlock(to: selectedPage.id)
                },
                header: {
                    VStack(alignment: .leading, spacing: 0) {
                        dayStrip
                        if !isTodaySelected {
                            HStack {
                                Text("Viewing another day")
                                    .font(.caption.weight(.medium))
                                    .foregroundStyle(RedesignTheme.inkSecondary)
                                Spacer()
                                Button("Back to Today") {
                                    withAnimation(.spring) {
                                        editingBlockID = nil
                                        store.selectedDay = Calendar.current.startOfDay(for: .now)
                                    }
                                }
                                .font(.caption.weight(.semibold))
                            }
                            .padding(.horizontal, 16)
                            .padding(.bottom, 8)
                        }
                        if selectedPage.openTodoCount > 0 {
                            summaryPill
                        }
                    }
                },
                footer: {
                    LinkedReferencesSection(
                        pageID: selectedPage.id,
                        onOpenHit: { pageID, blockID in
                            editingBlockID = nil
                            path.append(.page(pageID, highlightBlockID: blockID))
                        }
                    )
                }
            )
            .background(RedesignTheme.background)
            .navigationTitle(DateHelper.shortHeaderTitle(for: store.selectedDay))
            .navigationSubtitle(DateHelper.weekdaySubtitle(for: store.selectedDay))
            .toolbarTitleDisplayMode(.inlineLarge)
            .toolbar(editingBlockID == nil ? .visible : .hidden, for: .tabBar)
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Settings", systemImage: "gearshape", action: onOpenSettings)
                }
            }
            .sheet(isPresented: $showingTodos) {
                OpenTodosSheet(pageID: selectedPage.id) { pageID, blockID in
                    showingTodos = false
                    path.append(.page(pageID, highlightBlockID: blockID))
                }
            }
            .navigationDestination(for: RedesignRoute.self) { route in
                switch route {
                case let .page(pageID, highlight):
                    PageDetailView(
                        pageID: pageID,
                        highlightBlockID: highlight,
                        editingBlockID: $editingBlockID,
                        onNavigate: { path.append($0) }
                    )
                case let .focusBlock(pageID, blockID):
                    BlockFocusView(
                        pageID: pageID,
                        blockID: blockID,
                        editingBlockID: $editingBlockID,
                        onNavigate: { path.append($0) }
                    )
                }
            }
        }
    }

    private var dayStrip: some View {
        GlassEffectContainer(spacing: 0) {
            HStack(spacing: 6) {
                ForEach(weekDays, id: \.self) { date in
                    let isSelected = Calendar.current.isDate(date, inSameDayAs: store.selectedDay)
                    let isToday = Calendar.current.isDateInToday(date)
                    let hasNotes = store.hasContent(on: date)

                    Button {
                        withAnimation(reduceMotion ? nil : .spring(duration: 0.25, bounce: 0.15)) {
                            editingBlockID = nil
                            store.selectedDay = date
                        }
                    } label: {
                        VStack(spacing: 4) {
                            Text(date.formatted(.dateTime.weekday(.narrow)))
                                .font(.caption2.weight(.medium))
                                .foregroundStyle(isSelected ? RedesignTheme.background.opacity(0.85) : RedesignTheme.inkSecondary)
                            Text(date.formatted(.dateTime.day()))
                                .font(.callout.weight(isToday || isSelected ? .semibold : .regular).monospacedDigit())
                                .foregroundStyle(isSelected ? RedesignTheme.background : (isToday ? RedesignTheme.accent : RedesignTheme.ink))
                            Circle()
                                .fill(hasNotes ? (isSelected ? RedesignTheme.background : RedesignTheme.accent) : Color.clear)
                                .frame(width: 4, height: 4)
                        }
                        .frame(maxWidth: .infinity, minHeight: 58)
                        .contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .glassEffect(
                        .regular.tint(isSelected ? RedesignTheme.accent : nil).interactive(),
                        in: .rect(cornerRadius: 14)
                    )
                    .accessibilityLabel("\(date.formatted(.dateTime.weekday(.wide).month(.wide).day()))\(hasNotes ? ", has notes" : "")")
                    .accessibilityAddTraits(isSelected ? .isSelected : [])
                }
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }

    private var summaryPill: some View {
        let count = selectedPage.openTodoCount
        let overdue = selectedPage.blocks.count { $0.isOverdue(on: store.currentDay) }
        return Button {
            editingBlockID = nil
            showingTodos = true
        } label: {
            HStack(spacing: 8) {
                Image(systemName: "checklist")
                    .foregroundStyle(RedesignTheme.accent)
                Text(count == 1 ? "1 open to-do" : "\(count) open to-dos")
                if overdue > 0 {
                    Text("·")
                    Text("\(overdue) overdue")
                        .foregroundStyle(RedesignTheme.danger)
                }
                Image(systemName: "chevron.right")
                    .font(.caption2)
            }
            .font(.caption.weight(.medium))
            .foregroundStyle(RedesignTheme.inkSecondary)
            .frame(minHeight: RedesignTheme.minTouchTarget)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityHint("Shows open to-dos from this daily note")
        .padding(.horizontal, 16)
    }
}

#if DEBUG
#Preview("Today") {
    @Previewable @State var editing: UUID?
    TodayView(editingBlockID: $editing, onOpenSettings: {})
        .environment(GraphStore())
}

#Preview("Today · Dark") {
    @Previewable @State var editing: UUID?
    TodayView(editingBlockID: $editing, onOpenSettings: {})
        .environment(GraphStore())
        .preferredColorScheme(.dark)
}
#endif
