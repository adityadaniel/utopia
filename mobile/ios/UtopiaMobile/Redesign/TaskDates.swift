import SwiftUI

extension BlockNode {
    @MainActor
    var taskTitle: String {
        GraphStore.parseTokens(in: displayText).map(\.text).joined()
    }

    func dateSummary(on day: Date) -> String {
        TaskDateField.allCases.compactMap { field -> String? in
            guard let date = field.value(in: self) else { return nil }
            let role = field == .deadline && isOverdue(on: day) ? "Overdue" : field.title
            return "\(role), \(date.formatted(date: .long, time: .omitted))"
        }.joined(separator: ", ")
    }
}

struct TaskDateRequest: Identifiable {
    let pageID: String
    let block: BlockNode
    let field: TaskDateField

    var id: String { "\(block.id)-\(field.rawValue)" }
}

struct TaskDateActions: View {
    let block: BlockNode
    let edit: (TaskDateField) -> Void

    var body: some View {
        ForEach(TaskDateField.allCases) { field in
            Button {
                edit(field)
            } label: {
                Label(field.title, systemImage: field.symbol)
                if let date = field.value(in: block) {
                    Text(date.formatted(date: .abbreviated, time: .omitted))
                }
            }
        }
    }
}

struct TaskDateMenu: View {
    @Environment(GraphStore.self) private var store
    let block: BlockNode
    let edit: (TaskDateField) -> Void

    var body: some View {
        Menu {
            TaskDateActions(block: block, edit: edit)
        } label: {
            Image(systemName: "ellipsis")
                .font(.body.weight(.medium))
                .foregroundStyle(RedesignTheme.inkSecondary)
                .frame(width: RedesignTheme.minTouchTarget, height: RedesignTheme.minTouchTarget)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("Task dates for \(block.taskTitle)")
        .accessibilityValue(block.dateSummary(on: store.currentDay))
    }
}

struct TaskDateSheet: View {
    @Environment(GraphStore.self) private var store
    @Environment(\.dismiss) private var dismiss
    let request: TaskDateRequest
    @State private var selected: Date

    init(request: TaskDateRequest) {
        self.request = request
        selected = request.field.value(in: request.block) ?? .now
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    DatePicker(request.field.title, selection: $selected, displayedComponents: .date)
                } footer: {
                    Text(request.field == .schedule
                        ? "Links this to-do to the day you plan to start."
                        : "An unfinished to-do becomes overdue the day after its deadline.")
                }
                Section {
                    Button("Today") { save(.now) }
                    Button("Tomorrow") { save(DateHelper.addingDays(1)) }
                    Button("In One Week") { save(DateHelper.addingDays(7)) }
                    if request.field.value(in: request.block) != nil {
                        Button("Clear \(request.field.title)", role: .destructive) { save(nil) }
                    }
                }
            }
            .navigationTitle(request.field.title)
            .toolbarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(role: .cancel) { dismiss() }
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button(role: .confirm) { save(selected) }
                }
            }
        }
        .presentationDetents([.medium, .large])
    }

    private func save(_ date: Date?) {
        store.setTaskDate(request.field, to: date, pageID: request.pageID, blockID: request.block.id)
        dismiss()
    }
}

#if DEBUG
#Preview("Change deadline") {
    TaskDateSheet(request: TaskDateRequest(pageID: "demo", block: BlockNode(text: "Review", kind: .todo, dueDate: .now), field: .deadline))
        .environment(GraphStore())
}
#endif
