use gpui::{Menu, MenuItem};
use utopia_ui::actions::*;

pub fn menus() -> Vec<Menu> {
    vec![
        Menu {
            name: "Utopia".into(),
            items: vec![
                MenuItem::action("Quick Jump", QuickJump),
                MenuItem::separator(),
                MenuItem::action("Settings…", OpenSettings),
                MenuItem::action("Check for Updates…", CheckForUpdates),
                MenuItem::separator(),
                MenuItem::action("Quit Utopia", Quit),
            ],
        },
        Menu {
            name: "Edit".into(),
            items: vec![
                MenuItem::action("Undo", Undo),
                MenuItem::action("Redo", Redo),
                MenuItem::separator(),
                MenuItem::action("Cut", Cut),
                MenuItem::action("Copy", Copy),
                MenuItem::action("Paste", Paste),
                MenuItem::action("Copy Block Reference", CopyBlockRef),
            ],
        },
        Menu {
            name: "Go".into(),
            items: vec![
                MenuItem::action("Daily Note", GoDailyNotes),
                MenuItem::action("Today", GoToday),
                MenuItem::action("Yesterday", GoYesterday),
                MenuItem::action("Previous Day", PrevDay),
                MenuItem::action("Next Day", NextDay),
                MenuItem::separator(),
                MenuItem::action("Toggle Left Sidebar", ToggleLeftSidebar),
                MenuItem::action("Toggle Right Sidebar", ToggleRightSidebar),
                MenuItem::action("Toggle References", ToggleReferences),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![
                MenuItem::action("Keyboard Shortcuts", ShowShortcuts),
                MenuItem::action("Utopia Help", UtopiaHelp),
            ],
        },
    ]
}
