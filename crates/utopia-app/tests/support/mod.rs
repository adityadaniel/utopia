#![allow(dead_code)]

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

use utopia_store::Store;

pub fn scratch_root(prefix: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = match prefix {
        Some(prefix) => tempfile::Builder::new()
            .prefix(prefix)
            .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap(),
        None => tempfile::tempdir().unwrap(),
    };
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::create_dir_all(root.join("home")).unwrap();
    (dir, root)
}

pub fn confined(root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_utopia"));
    cmd.env("UTOPIA_CONFIG_DIR", root.join("config"))
        .env("HOME", root.join("home"))
        .env_remove("UTOPIA_API")
        .env_remove("UTOPIA_SHOT_SCRIPT")
        .env_remove("UTOPIA_SYNC_URL")
        .env_remove("UTOPIA_SYNC_FOLDER")
        .env_remove("UTOPIA_LAN_SERVE")
        .stdin(Stdio::null());
    cmd
}

pub fn hits(graph: &Path, word: &str) -> usize {
    Store::open(graph)
        .unwrap()
        .search_blocks(word, 10)
        .unwrap()
        .len()
}

pub struct RelayScratch {
    _relay: utopia_syncd::lan::LanRelay,
    pub url: String,
    pub root: PathBuf,
    _dir: tempfile::TempDir,
    token: &'static str,
    passphrase: Option<&'static str>,
}

impl RelayScratch {
    pub fn start(
        prefix: &str,
        graph_id: &str,
        token: &'static str,
        passphrase: Option<&'static str>,
    ) -> Self {
        let (dir, root) = scratch_root(Some(prefix));
        let relay = utopia_syncd::lan::serve_lan(
            &root.join("relay.db"),
            "127.0.0.1:0",
            graph_id,
            utopia_syncd::Config {
                tokens: vec![token.into()],
                ..Default::default()
            },
            false,
        )
        .unwrap();
        let url = format!("http://{}", relay.addr);
        Self {
            _relay: relay,
            url,
            root,
            _dir: dir,
            token,
            passphrase,
        }
    }

    pub fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    pub fn graph(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}.utopia"))
    }

    pub fn settings_file(&self, graph: &Path) -> PathBuf {
        self.config()
            .join("sync")
            .join(format!("{}.json", utopia_store::graph_key(graph)))
    }

    pub fn utopia(&self) -> Command {
        let mut cmd = confined(&self.root);
        cmd.env("UTOPIA_SYNC_TOKEN", self.token)
            .env_remove("UTOPIA_GRAPH")
            .env_remove("UTOPIA_DB_PASSPHRASE")
            .env_remove("UTOPIA_SYNC_GRAPH")
            .env_remove("UTOPIA_SYNC_KEYCHAIN_PREFIX");
        match self.passphrase {
            Some(passphrase) => cmd.env("UTOPIA_SYNC_PASSPHRASE", passphrase),
            None => cmd.env_remove("UTOPIA_SYNC_PASSPHRASE"),
        };
        cmd
    }

    pub fn sync(&self, graph: &Path) -> Output {
        self.utopia()
            .args(["sync", "--graph"])
            .arg(graph)
            .output()
            .unwrap()
    }

    pub fn seed(&self, graph: &Path, page: &str, text: &str) {
        let mut store = Store::open(graph).unwrap();
        let id = store.create_page(page).unwrap();
        let block = store.ensure_first_block(&id).unwrap();
        store.set_block_text(&id, &block, text, None, None).unwrap();
        store.commit_block(&id, &block).unwrap();
    }
}

pub struct GraphScratch {
    _dir: tempfile::TempDir,
    pub root: PathBuf,
    pub graph: PathBuf,
    forget_db_passphrase: bool,
}

impl GraphScratch {
    pub fn with(forget_db_passphrase: bool, seed: impl FnOnce(&mut Store)) -> Self {
        let (dir, root) = scratch_root(None);
        let graph = root.join("g.utopia");
        let mut store = Store::open(&graph).unwrap();
        seed(&mut store);
        drop(store);
        Self {
            _dir: dir,
            root,
            graph,
            forget_db_passphrase,
        }
    }

    pub fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    pub fn utopia(&self) -> Command {
        let mut cmd = confined(&self.root);
        cmd.env("UTOPIA_GRAPH", &self.graph);
        if self.forget_db_passphrase {
            cmd.env_remove("UTOPIA_DB_PASSPHRASE");
        }
        cmd
    }

    pub fn serve_api(&self) -> Child {
        let mut child = self
            .utopia()
            .args([
                "serve-api",
                &self.graph.display().to_string(),
                "127.0.0.1:0",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        assert!(line.contains("automation API on"), "serve-api said: {line}");
        child
    }
}
