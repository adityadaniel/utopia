import SwiftUI
import UIKit

struct BraindumpSheet: View {
    @Environment(GraphStore.self) private var store
    @Environment(\.dismiss) private var dismiss

    var startAsTodo = false

    @State private var activeLineID: UUID?
    @State private var linkPickerLineID: UUID?
    @State private var datePickerLineID: UUID?
    @State private var targetPickerOpen = false
    @State private var hapticToggle = false

    private var targetPageID: String {
        store.braindumpTargetPageID ?? store.todayID
    }

    private var targetPageTitle: String {
        if let id = store.braindumpTargetPageID, let page = store.page(id: id) {
            return page.title
        }
        return "Today · \(DateHelper.shortHeaderTitle(for: .now))"
    }

    private var activeIndex: Int? {
        guard let activeLineID else { return nil }
        return store.braindumpDraft.firstIndex { $0.id == activeLineID }
    }

    private var canIndentActive: Bool {
        guard let idx = activeIndex, idx > 0 else { return false }
        return store.braindumpDraft[idx].depth < store.braindumpDraft[idx - 1].depth + 1
    }

    private var canOutdentActive: Bool {
        guard let idx = activeIndex else { return false }
        return store.braindumpDraft[idx].depth > 0
    }

    private var activeIsTodo: Bool {
        guard let idx = activeIndex else { return false }
        return store.braindumpDraft[idx].isTodo
    }

    private var canSend: Bool {
        store.braindumpDraft.contains { !$0.isEmpty }
    }

    private var suggestions: [LinkSuggestion] {
        guard let idx = activeIndex else { return [] }
        return store.suggestions(for: store.braindumpDraft[idx].text)
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                HStack {
                    Button {
                        targetPickerOpen = true
                    } label: {
                        Label {
                            Text("To \(targetPageTitle)")
                                .font(.caption.weight(.semibold))
                        } icon: {
                            Image(systemName: store.braindumpTargetPageID == nil ? "calendar" : "text.document")
                                .font(.caption)
                        }
                        .foregroundStyle(RedesignTheme.accent)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(RedesignTheme.accentTint))
                    }
                    .buttonStyle(.plain)
                    Spacer()
                    let count = store.braindumpDraft.filter { !$0.isEmpty }.count
                    if count > 0 {
                        Text(count == 1 ? "1 block" : "\(count) blocks")
                            .font(.caption.monospacedDigit())
                            .foregroundStyle(RedesignTheme.inkSecondary)
                    }
                }
                .padding(.horizontal, 16)
                .padding(.top, 4)
                .padding(.bottom, 8)

                Divider()

                ScrollViewReader { proxy in
                    ScrollView {
                        VStack(alignment: .leading, spacing: 2) {
                            ForEach(Array(store.braindumpDraft.enumerated()), id: \.element.id) { index, line in
                                draftRow(index: index, line: line)
                                    .id(line.id)
                            }
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 12)
                    }
                    .onChange(of: store.braindumpDraft.count) { _, _ in
                        if let activeLineID {
                            withAnimation(.spring(duration: 0.2)) {
                                proxy.scrollTo(activeLineID, anchor: .bottom)
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)

                if !suggestions.isEmpty {
                    ScrollView(.horizontal) {
                        HStack(spacing: 8) {
                            ForEach(suggestions) { chip in
                                Button {
                                    applySuggestion(chip)
                                } label: {
                                    Label {
                                        Text("Link \(Text(chip.displayTitle).fontWeight(.semibold))")
                                    } icon: {
                                        Image(systemName: chip.isDate ? "calendar" : "link")
                                            .foregroundStyle(RedesignTheme.accent)
                                    }
                                    .font(.subheadline)
                                    .foregroundStyle(RedesignTheme.ink)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 8)
                                    .background(
                                        Capsule()
                                            .fill(RedesignTheme.secondarySurface)
                                            .overlay(
                                                Capsule().strokeBorder(RedesignTheme.separator, lineWidth: 0.5)
                                            )
                                    )
                                }
                                .buttonStyle(.plain)
                            }
                        }
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                    }
                    .scrollIndicators(.hidden)
                }

                Divider()

                HStack(spacing: 2) {
                    barButton("Outdent", symbol: "decrease.indent", enabled: canOutdentActive, active: false) {
                        outdentActive()
                    }
                    barButton("Indent", symbol: "increase.indent", enabled: canIndentActive, active: false) {
                        indentActive()
                    }
                    barButton("To-do", symbol: "checkmark.square", enabled: activeIndex != nil, active: activeIsTodo) {
                        toggleActiveTodo()
                    }
                    barButton("Link page", symbol: "link", enabled: activeIndex != nil, active: false) {
                        linkPickerLineID = activeLineID
                    }
                    barButton("Insert date", symbol: "calendar", enabled: activeIndex != nil, active: false) {
                        datePickerLineID = activeLineID
                    }

                    Spacer()

                    Button {
                        sendDraft()
                    } label: {
                        Image(systemName: "arrow.up")
                            .font(.body.weight(.semibold))
                            .foregroundStyle(canSend ? RedesignTheme.background : RedesignTheme.inkSecondary)
                            .frame(width: 40, height: 40)
                            .background(
                                Circle().fill(canSend ? RedesignTheme.accent : RedesignTheme.tertiaryFill)
                            )
                    }
                    .buttonStyle(.plain)
                    .disabled(!canSend)
                    .accessibilityLabel("Add to \(targetPageTitle)")
                }
                .padding(.horizontal, 10)
                .padding(.vertical, 8)
                .background(.bar)
            }
            .background(RedesignTheme.background)
            .navigationTitle("Braindump")
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .close) { dismiss() }
                }
                if store.braindumpDraft.contains(where: { !$0.isEmpty }) {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Clear", role: .destructive) {
                            withAnimation(.spring) {
                                let fresh = DraftLineItem(isTodo: startAsTodo)
                                store.braindumpDraft = [fresh]
                                activeLineID = fresh.id
                            }
                        }
                    }
                }
            }
            .sensoryFeedback(.impact(weight: .light), trigger: hapticToggle)
            .onAppear {
                if store.braindumpDraft.isEmpty {
                    store.braindumpDraft = [DraftLineItem(isTodo: startAsTodo)]
                } else if startAsTodo,
                          store.braindumpDraft.count == 1,
                          store.braindumpDraft[0].isEmpty {
                    store.braindumpDraft[0].isTodo = true
                }
                activeLineID = store.braindumpDraft.last?.id
            }
            .sheet(isPresented: Binding(
                get: { linkPickerLineID != nil },
                set: { if !$0 { linkPickerLineID = nil } }
            )) {
                LinkPickerSheet { title in
                    if let id = linkPickerLineID,
                       let idx = store.braindumpDraft.firstIndex(where: { $0.id == id }) {
                        let current = store.braindumpDraft[idx].text
                        let sep = current.isEmpty || current.hasSuffix(" ") ? "" : " "
                        store.braindumpDraft[idx].text = current + "\(sep)[[\(title)]] "
                    }
                    linkPickerLineID = nil
                }
                .presentationDetents([.medium, .large])
            }
            .sheet(isPresented: Binding(
                get: { datePickerLineID != nil },
                set: { if !$0 { datePickerLineID = nil } }
            )) {
                DateInsertSheet { date in
                    let dateTitle = store.registerDay(date)
                    if let id = datePickerLineID,
                       let idx = store.braindumpDraft.firstIndex(where: { $0.id == id }) {
                        let current = store.braindumpDraft[idx].text
                        let sep = current.isEmpty || current.hasSuffix(" ") ? "" : " "
                        store.braindumpDraft[idx].text = current + "\(sep)[[\(dateTitle)]] "
                    }
                    datePickerLineID = nil
                }
                .presentationDetents([.medium])
            }
            .sheet(isPresented: $targetPickerOpen) {
                LinkPickerSheet(title: "Destination", allowCreate: false) { chosenTitle in
                    if let page = store.findPage(named: chosenTitle) {
                        store.braindumpTargetPageID = page.id == store.todayID ? nil : page.id
                    }
                    targetPickerOpen = false
                }
                .presentationDetents([.medium])
            }
        }
    }

    private func draftRow(index: Int, line: DraftLineItem) -> some View {
        HStack(alignment: .top, spacing: 0) {
            if line.depth > 0 {
                HStack(spacing: 0) {
                    ForEach(0..<RedesignTheme.visualDepth(line.depth), id: \.self) { _ in
                        ZStack {
                            Color.clear.frame(width: RedesignTheme.indentStep)
                            Rectangle()
                                .fill(RedesignTheme.indentGuide)
                                .frame(width: 1)
                        }
                    }
                }
            }
            Group {
                if line.isTodo {
                    RoundedRectangle(cornerRadius: 5, style: .continuous)
                        .strokeBorder(RedesignTheme.bullet, lineWidth: 1.5)
                        .frame(width: 18, height: 18)
                } else {
                    Circle()
                        .fill(activeLineID == line.id ? RedesignTheme.accent : RedesignTheme.bullet)
                        .frame(width: 6, height: 6)
                }
            }
            .frame(width: 28, height: 22, alignment: .center)
            .padding(.top, 5)

            OutlinerTextInput(
                text: Binding(
                    get: {
                        store.braindumpDraft.first(where: { $0.id == line.id })?.text ?? ""
                    },
                    set: { newValue in
                        if let i = store.braindumpDraft.firstIndex(where: { $0.id == line.id }) {
                            store.braindumpDraft[i].text = newValue
                        }
                    }
                ),
                isFocused: activeLineID == line.id,
                font: UIFont.preferredFont(forTextStyle: .body),
                textColor: UIColor(RedesignTheme.ink),
                placeholder: placeholderText(index: index, line: line),
                onReturn: { insertLine(after: line.id) },
                onDeleteAtStart: { handleDeleteAtStart(for: line.id) },
                onTriggerLink: { linkPickerLineID = line.id },
                onBeginEditing: { activeLineID = line.id }
            )
            .padding(.top, 5)
            .overlay(alignment: .topLeading) {
                if line.text.isEmpty {
                    Text(placeholderText(index: index, line: line))
                        .font(.body)
                        .foregroundStyle(RedesignTheme.placeholder)
                        .padding(.top, 5)
                        .allowsHitTesting(false)
                }
            }
        }
        .frame(minHeight: 34)
    }

    private func placeholderText(index: Int, line: DraftLineItem) -> String {
        if index == 0 {
            return line.isTodo ? "What needs to happen?" : "Dump a thought, task, or outline…"
        }
        return line.isTodo ? "Next to-do…" : "Next line…"
    }

    private func barButton(_ label: String, symbol: String, enabled: Bool, active: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Image(systemName: symbol)
                .font(.body)
                .foregroundStyle(enabled ? (active ? RedesignTheme.accent : RedesignTheme.ink) : RedesignTheme.inkTertiary)
                .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                .background(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .fill(active ? RedesignTheme.accentTint : Color.clear)
                )
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
        .accessibilityLabel(label)
    }

    private func insertLine(after id: UUID) {
        guard let idx = store.braindumpDraft.firstIndex(where: { $0.id == id }) else { return }
        let current = store.braindumpDraft[idx]
        let fresh = DraftLineItem(depth: current.depth, isTodo: current.isTodo)
        withAnimation(.spring(duration: 0.2)) {
            store.braindumpDraft.insert(fresh, at: idx + 1)
            activeLineID = fresh.id
        }
    }

    private func handleDeleteAtStart(for id: UUID) {
        guard let idx = store.braindumpDraft.firstIndex(where: { $0.id == id }) else { return }
        if store.braindumpDraft[idx].depth > 0 {
            outdent(at: idx)
        } else if store.braindumpDraft[idx].isEmpty && store.braindumpDraft.count > 1 {
            store.braindumpDraft.remove(at: idx)
            let focusIdx = max(0, idx - 1)
            activeLineID = store.braindumpDraft[focusIdx].id
        }
    }

    private func indentActive() {
        guard let idx = activeIndex, canIndentActive else { return }
        hapticToggle.toggle()
        withAnimation(.spring(duration: 0.2)) {
            store.braindumpDraft[idx].depth += 1
        }
    }

    private func outdentActive() {
        guard let idx = activeIndex else { return }
        outdent(at: idx)
    }

    private func outdent(at idx: Int) {
        guard store.braindumpDraft[idx].depth > 0 else { return }
        hapticToggle.toggle()
        withAnimation(.spring(duration: 0.2)) {
            store.braindumpDraft[idx].depth -= 1
            for j in (idx + 1)..<store.braindumpDraft.count {
                store.braindumpDraft[j].depth = min(store.braindumpDraft[j].depth, store.braindumpDraft[j - 1].depth + 1)
            }
        }
    }

    private func toggleActiveTodo() {
        guard let idx = activeIndex else { return }
        hapticToggle.toggle()
        store.braindumpDraft[idx].isTodo.toggle()
    }

    private func applySuggestion(_ chip: LinkSuggestion) {
        guard let idx = activeIndex else { return }
        let updated = store.applySuggestion(chip, to: store.braindumpDraft[idx].text)
        store.braindumpDraft[idx].text = updated
    }

    private func sendDraft() {
        hapticToggle.toggle()
        store.commitBraindump(to: targetPageID)
        dismiss()
    }
}

struct LinkPickerSheet: View {
    @Environment(GraphStore.self) private var store
    @Environment(\.dismiss) private var dismiss

    var title = "Link a Page"
    var allowCreate = true
    let onSelect: (String) -> Void

    @State private var query = ""

    private var trimmed: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

    private var matches: [PageDocument] {
        if trimmed.isEmpty {
            let today = store.ensureDailyNote(for: .now)
            return [today] + store.recentPages
        }
        return store.searchPages(trimmed)
    }

    private var offersCreate: Bool {
        allowCreate && !trimmed.isEmpty && store.findPage(named: trimmed) == nil
    }

    var body: some View {
        NavigationStack {
            List {
                if offersCreate {
                    Button {
                        onSelect(trimmed)
                    } label: {
                        Label("Create “\(trimmed)”", systemImage: "plus.circle")
                            .foregroundStyle(RedesignTheme.accent)
                    }
                }
                Section(trimmed.isEmpty ? "Recent" : "Pages") {
                    ForEach(matches) { page in
                        Button {
                            onSelect(page.title)
                        } label: {
                            HStack {
                                Label(page.title, systemImage: page.isDailyNote ? "calendar" : "text.document")
                                    .foregroundStyle(RedesignTheme.ink)
                                Spacer()
                                Text(page.isDailyNote ? "Day" : "Page")
                                    .font(.caption)
                                    .foregroundStyle(RedesignTheme.inkTertiary)
                            }
                        }
                    }
                }
            }
            .navigationTitle(title)
            .toolbarTitleDisplayMode(.inline)
            .searchable(text: $query, prompt: allowCreate ? "Search or create a page" : "Choose a page")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .close) { dismiss() }
                }
            }
        }
    }
}

struct DateInsertSheet: View {
    @Environment(\.dismiss) private var dismiss
    let onSelect: (Date) -> Void

    @State private var pickedDate = Date()

    var body: some View {
        NavigationStack {
            List {
                Section("Quick Dates") {
                    quickRow("Today", date: DateHelper.addingDays(0))
                    quickRow("Tomorrow", date: DateHelper.addingDays(1))
                    quickRow("Yesterday", date: DateHelper.addingDays(-1))
                    quickRow("Next Week", date: DateHelper.addingDays(7))
                }
                Section("Pick a Date") {
                    DatePicker("Date", selection: $pickedDate, displayedComponents: .date)
                        .datePickerStyle(.compact)
                    Button("Insert \(DateHelper.ordinalTitle(for: pickedDate))") {
                        onSelect(pickedDate)
                    }
                    .foregroundStyle(RedesignTheme.accent)
                }
            }
            .navigationTitle("Insert Date")
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .close) { dismiss() }
                }
            }
        }
    }

    private func quickRow(_ label: String, date: Date) -> some View {
        Button {
            onSelect(date)
        } label: {
            HStack {
                Text(label)
                    .foregroundStyle(RedesignTheme.ink)
                Spacer()
                Text(DateHelper.ordinalTitle(for: date))
                    .font(.caption)
                    .foregroundStyle(RedesignTheme.inkSecondary)
            }
        }
    }
}

#if DEBUG
#Preview("Braindump") {
    BraindumpSheet()
        .environment(GraphStore())
}
#endif
