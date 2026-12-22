#![cfg(unix)]


use std::os::unix::fs::MetadataExt;
use std::path::Path;

use utopia_ui::actions::Overrides;

fn inode(path: &Path) -> u64 {
    std::fs::metadata(path).unwrap().ino()
}

#[test]
fn p0_12a_keymap_json_is_replaced_whole_not_rewritten_in_place() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("keymap.json");
    let old = r#"[{"key": "cmd-shift-j", "action": "GoToday"}]"#;
    std::fs::write(&file, old).unwrap();
    let before = inode(&file);
    let held = std::fs::File::open(&file).unwrap();

    let (overrides, _) = Overrides::from_json(r#"[{"key": "cmd-shift-k", "action": "GoToday"}]"#);
    overrides.save(dir.path()).unwrap();

    assert_ne!(
        inode(&file),
        before,
        "the new file was renamed over the old one"
    );
    let mut seen = String::new();
    std::io::Read::read_to_string(&mut &held, &mut seen).unwrap();
    assert_eq!(seen, old, "a reader of the old file still sees it whole");
    assert!(std::fs::read_to_string(&file)
        .unwrap()
        .contains("cmd-shift-k"));
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names.len(), 1, "no temporary file is left: {names:?}");
}
