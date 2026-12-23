use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use utopia_core::outline;
use utopia_store::{sha256_hex, Store};

const MANY: usize = 400;

struct Scratch {
    root: PathBuf,
    _dir: tempfile::TempDir,
}

impl Scratch {
    fn new() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("ut-sync-attachments-")
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap();
        let root = dir.path().to_path_buf();
        for sub in ["config", "home", "folder"] {
            std::fs::create_dir_all(root.join(sub)).unwrap();
        }
        Self { root, _dir: dir }
    }

    fn graph(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.utopia"))
    }

    fn ut(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ut"));
        cmd.env("UTOPIA_CONFIG_DIR", self.root.join("config"))
            .env("HOME", self.root.join("home"))
            .env("UTOPIA_SYNC_KEYCHAIN_PREFIX", "ut-sync-attachments-test")
            .env_remove("UTOPIA_GRAPH")
            .env_remove("UTOPIA_API")
            .env_remove("UTOPIA_DB_PASSPHRASE")
            .env_remove("UTOPIA_SYNC_URL")
            .env_remove("UTOPIA_SYNC_FOLDER")
            .env_remove("UTOPIA_SYNC_GRAPH")
            .env_remove("UTOPIA_SYNC_TOKEN")
            .env_remove("UTOPIA_SYNC_PASSPHRASE")
            .env_remove("UTOPIA_LAN_SERVE")
            .stdin(std::process::Stdio::null());
        cmd
    }

    fn setup(&self, graph: &Path) {
        let out = self
            .ut()
            .args(["sync", "setup", "--graph"])
            .arg(graph)
            .args(["--mode", "folder", "--folder"])
            .arg(self.root.join("folder"))
            .args(["--graph-id", "attachments"])
            .output()
            .unwrap();
        assert!(out.status.success(), "setup: {}", text(&out.stderr));
    }

    fn sync(&self, graph: &Path) -> (Output, Value) {
        let out = self
            .ut()
            .args(["sync", "--graph"])
            .arg(graph)
            .arg("--json")
            .output()
            .unwrap();
        let report = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "sync --json printed no object ({e}): {} / {}",
                text(&out.stdout),
                text(&out.stderr)
            )
        });
        (out, report)
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

fn link_all(store: &mut Store, title: &str, hashes: &[String]) {
    let page = store.create_page(title).unwrap();
    for (i, hash) in hashes.iter().enumerate() {
        let plan = outline::append_block(store.page_state(&page).unwrap(), None);
        let block = store
            .execute_plan(&page, plan, None)
            .unwrap()
            .unwrap()
            .block;
        store
            .set_block_text(
                &page,
                &block,
                &format!("[f{i}.txt](blob:{hash})"),
                None,
                None,
            )
            .unwrap();
        store.commit_block(&page, &block).unwrap();
    }
}

#[test]
fn p0_10_one_shot_sync_moves_every_attachment_both_ways() {
    let s = Scratch::new();
    let a = s.graph("a");
    let mut hashes = Vec::new();
    {
        let mut store = Store::open(&a).unwrap();
        for i in 0..MANY {
            let bytes = format!("attachment {i}");
            hashes.push(
                store
                    .add_blob(&format!("f{i}.txt"), bytes.as_bytes())
                    .unwrap()
                    .hash,
            );
        }
        link_all(&mut store, "Files", &hashes);
    }
    s.setup(&a);
    let (out, report) = s.sync(&a);
    assert!(out.status.success(), "upload: {report}");
    assert_eq!(report["blobs_up"], MANY, "{report}");

    let b = s.graph("b");
    drop(Store::open(&b).unwrap());
    s.setup(&b);
    let (out, report) = s.sync(&b);
    assert!(out.status.success(), "download: {report}");
    assert_eq!(report["blobs_down"], MANY, "{report}");
    let store = Store::open(&b).unwrap();
    assert!(store.missing_blobs().unwrap().is_empty());
}

#[test]
fn p0_10_one_shot_sync_fails_while_an_attachment_is_missing() {
    let s = Scratch::new();
    let g = s.graph("g");
    {
        let mut store = Store::open(&g).unwrap();
        link_all(
            &mut store,
            "Lost",
            &[sha256_hex(b"never uploaded anywhere")],
        );
    }
    s.setup(&g);
    let (out, report) = s.sync(&g);
    assert_eq!(out.status.code(), Some(1), "{report}");
    assert_eq!(report["ok"], false, "{report}");
    assert_eq!(report["attachments_missing"], 1, "{report}");
    assert!(
        report["errors"].to_string().contains("1 attachment(s)"),
        "{report}"
    );
}
