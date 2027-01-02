import AppIntents

struct UtopiaShortcuts: AppShortcutsProvider {
    static let shortcutTileColor: ShortcutTileColor = .blue

    static var appShortcuts: [AppShortcut] {
        AppShortcut(
            intent: AddNoteIntent(),
            phrases: [
                "Add note to \(.applicationName)",
                "Capture to \(.applicationName)",
                "Log in \(.applicationName)",
            ],
            shortTitle: "Add Note",
            systemImageName: "square.and.pencil"
        )

        AppShortcut(
            intent: AddTodoIntent(),
            phrases: [
                "Add to-do in \(.applicationName)",
                "Add task to \(.applicationName)",
            ],
            shortTitle: "Add To-do",
            systemImageName: "checkmark.square"
        )

        AppShortcut(
            intent: QuickCaptureIntent(),
            phrases: [
                "Quick capture in \(.applicationName)",
                "Braindump in \(.applicationName)",
            ],
            shortTitle: "Quick Capture",
            systemImageName: "plus.circle.fill"
        )

        AppShortcut(
            intent: OpenTodayIntent(),
            phrases: [
                "Open today in \(.applicationName)",
                "Show today's note in \(.applicationName)",
            ],
            shortTitle: "Open Today",
            systemImageName: "calendar"
        )

        AppShortcut(
            intent: GetDailyNoteIntent(),
            phrases: [
                "Read today's note in \(.applicationName)",
                "Get daily note from \(.applicationName)",
            ],
            shortTitle: "Get Daily Note",
            systemImageName: "doc.text"
        )

        AppShortcut(
            intent: SyncGraphIntent(),
            phrases: [
                "Sync \(.applicationName)",
            ],
            shortTitle: "Sync Utopia",
            systemImageName: "arrow.triangle.2.circlepath"
        )
    }
}
