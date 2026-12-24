//! Headless commands: `utopia doctor <graph>` (§10.4, §15.2) and
//! `utopia export <graph> <dir>` (G4).

use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use utopia_store::{OwnerLock, Store};

pub const USAGE: &str = "\
usage:
  utopia [--graph <file.utopia>]        open the desktop app
  utopia doctor <file.utopia> [--rebuild]  check invariants (and rebuild the index)
  utopia export <file.utopia> <dir>     write Markdown files, graph.json and graph.opml to <dir>
  utopia import-roam <file.utopia> <roam.json>   import a Roam JSON export
  utopia import-markdown <file.utopia> <dir> [--dry-run]
                                         import a folder of Markdown notes (an Obsidian vault,
                                         or what `utopia export` wrote): it only adds, and
                                         --dry-run prints the summary and writes nothing
  utopia capture <text…>                 append a line to today's note (bind to any OS shortcut);
                                         when Utopia has the graph open, the open app writes it
  utopia serve-api <file.utopia> [addr] [--sync]
                                         run the local automation API without the app;
                                         --sync is the alias of `utopia sync --continuous`
  utopia mcp --graph <file.utopia> [--read-only]
                                         MCP server on stdio for an AI client (§13.8); the
                                         graph is necessary, and --read-only lowers the
                                         assistant access level for that client
  utopia mcp config <claude-code|claude-desktop|codex> [--graph <file.utopia>]
                                         print the setup entry for that AI client
  utopia sync setup --graph <file.utopia> --mode relay|nearby|folder [--url <relay-url>]
                    [--folder <path>] [--graph-id <id>] [--token-stdin] [--passphrase-stdin]
                                         one-time headless sync setup for this graph (creates
                                         an empty graph if it does not exist)
  utopia sync --graph <file.utopia> [--json]
                                         run one sync to completion and exit
  utopia sync --continuous --graph <file.utopia>
                                         keep syncing (and serving the automation API) until
                                         SIGTERM/SIGINT; the headless daemon
  utopia sync launchd-plist --graph <file.utopia>
                                         print a LaunchAgent plist for --continuous
                                         (nothing is installed)
  utopia sync status --graph <file.utopia> [--json]
                                         show the saved sync settings and state
  utopia sync config --graph <file.utopia> (--off | --mode relay|nearby|folder [--url …] [--folder …])
                                         change the saved sync settings
  utopia encrypt <file.utopia>          encrypt the graph at rest (or change its passphrase)
  utopia decrypt <file.utopia>          remove encryption at rest
  utopia utopia://page/<title>          open a utopia:// link (page, journal, block, search, capture)

encrypted graphs: the passphrase comes from UTOPIA_DB_PASSPHRASE, the macOS keychain
(service \"utopia-db\", account = graph name), or a prompt. It is never stored in the graph.

automation API: UTOPIA_API=1 (or UTOPIA_API=127.0.0.1:<port>) starts it with the app, and so
does assistant access read or write in mcp/<graph key>.json in the config directory
({\"version\": 1, \"access\": \"off\" | \"read\" | \"write\", \"when_closed\": false}; a missing
or malformed file means off, and no variable or flag raises it). The URL and a per-launch
bearer token are written to api/<graph key>.json in the config directory (graph key =
SHA-256 of the canonical graph path). POST /v1/op runs one op at the access level; the other
routes do not follow it.

sync (optional): set UTOPIA_SYNC_URL=<relay origin>, and optionally UTOPIA_SYNC_GRAPH=<id>
and UTOPIA_SYNC_TOKEN=<token> (or the stored credential, see below). Without a
window, `utopia sync setup` writes the same per-graph settings Settings → Sync uses, and
`utopia sync` runs one sync. The token and E2E passphrase come from stdin (no echo on a
terminal, or --token-stdin / --passphrase-stdin) and are stored only in the macOS keychain
(services \"utopia-sync\" and \"utopia-sync-passphrase\"), or on Linux in
<config>/credentials.json, readable only by you (0600); they are never arguments or output.
`utopia sync` exit codes: 0 synced, 1 failed (target, credential, E2E passphrase or queued
changes), 2 Sync is Off for this graph, 3 another process owns the graph (the open app or
serve-api already syncs it). `utopia sync --help` has the details.";

pub const COMMANDS: [&str; 11] = [
    "doctor",
    "export",
    "import-roam",
    "import-markdown",
    "capture",
    "serve-api",
    "mcp",
    "sync",
    "encrypt",
    "decrypt",
    "help",
];

pub fn for_program(text: &str, program: &str) -> String {
    if program == "utopia" {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        if line.contains("open the desktop app")
            || line.trim_start().starts_with("utopia utopia://")
        {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let (lead, rest) = line.split_at(indent);
        out.push_str(lead);
        let mut rest = rest
            .strip_prefix("utopia ")
            .map_or_else(|| rest.to_string(), |r| format!("{program} {r}"));
        for command in COMMANDS {
            for before in ["`", " ", "("] {
                rest = rest.replace(
                    &format!("{before}utopia {command}"),
                    &format!("{before}{program} {command}"),
                );
            }
        }
        out.push_str(&rest);
    }
    out
}

/// What a process that cannot become the graph's owner says (MC-4), in the window and on
/// stderr.
pub const ALREADY_OPEN: &str = "This graph is already open in Utopia";

/// The owner-lock refusal as a value, so a command can give it its own exit code instead
/// of matching on the message (`utopia sync` does).
#[derive(Debug)]
pub struct AlreadyOpen {
    pub graph: std::path::PathBuf,
}
impl std::fmt::Display for AlreadyOpen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{ALREADY_OPEN}: {}", self.graph.display())
    }
}
impl std::error::Error for AlreadyOpen {}

/// How long the app and the write commands try for the owner lock (docs/mcp-design.md
/// §2.2): a headless call holds it for a short time.
pub const OWNER_WAIT: Duration = Duration::from_secs(2);

/// Become the graph's one writer (MC-4), or fail with [`ALREADY_OPEN`] after [`OWNER_WAIT`].
pub fn take_owner(graph: &Path) -> Result<OwnerLock> {
    match OwnerLock::acquire_within(graph, OWNER_WAIT)
        .with_context(|| format!("locking {}", graph.display()))?
    {
        Some(lock) => Ok(lock),
        None => Err(anyhow::Error::new(AlreadyOpen {
            graph: graph.to_path_buf(),
        })),
    }
}

/// A store opened by its owner. The fields drop in order, so the store has closed before
/// the lock is released.
pub struct Owned {
    pub store: Store,
    _owner: OwnerLock,
}

/// Open a graph for writes (MC-4): the graph must exist, then the owner lock, then the store.
/// Nothing is written when the lock stays held.
pub fn open_owned(graph: &Path) -> Result<Owned> {
    if !graph.exists() {
        bail!("no graph at {}", graph.display());
    }
    let owner = take_owner(graph)?;
    Ok(Owned {
        store: open_store(graph)?,
        _owner: owner,
    })
}

pub use crate::secret::prompt_secret;

/// Open a graph for a command, unlocking it if it is encrypted at rest.
pub fn open_store(graph: &Path) -> Result<Store> {
    if !graph.exists() {
        bail!("no graph at {}", graph.display());
    }
    let pass = passphrase(graph)?;
    Store::open_with_key(graph, pass.as_deref())
        .with_context(|| format!("opening {}", graph.display()))
}

fn passphrase(graph: &Path) -> Result<Option<String>> {
    if !utopia_store::is_encrypted(graph) {
        return Ok(None);
    }
    Ok(Some(match crate::paths::db_passphrase(graph) {
        Some(p) => p,
        None => prompt_secret("passphrase: ")?,
    }))
}

/// `utopia encrypt`: encrypt a plain graph, or change an encrypted graph's passphrase.
pub fn encrypt(graph: &Path) -> Result<()> {
    if !utopia_store::encryption_available() {
        bail!("this build has no encryption at rest (SQLCipher)");
    }
    if !graph.exists() {
        bail!("no graph at {}", graph.display());
    }
    let _owner = take_owner(graph)?;
    let current = if utopia_store::is_encrypted(graph) {
        Some(match crate::paths::db_passphrase(graph) {
            Some(p) => p,
            None => prompt_secret("current passphrase: ")?,
        })
    } else {
        None
    };
    let new = match std::env::var("UTOPIA_DB_NEW_PASSPHRASE")
        .ok()
        .filter(|v| !v.is_empty())
    {
        Some(p) => p,
        None => {
            let a = prompt_secret("new passphrase: ")?;
            let b = prompt_secret("again: ")?;
            if a != b {
                bail!("the passphrases differ");
            }
            a
        }
    };
    utopia_store::set_encryption(graph, current.as_deref(), Some(&new))?;
    println!(
        "{} is encrypted at rest. Keep the passphrase safe: without it the graph cannot be read.",
        graph.display()
    );
    Ok(())
}

/// `utopia decrypt`: back to a plain SQLite file.
pub fn decrypt(graph: &Path) -> Result<()> {
    if !graph.exists() {
        bail!("no graph at {}", graph.display());
    }
    let _owner = take_owner(graph)?;
    if !utopia_store::is_encrypted(graph) {
        bail!("{} is not encrypted", graph.display());
    }
    let pass = match crate::paths::db_passphrase(graph) {
        Some(p) => p,
        None => prompt_secret("passphrase: ")?,
    };
    utopia_store::set_encryption(graph, Some(&pass), None)?;
    println!("{} is no longer encrypted", graph.display());
    Ok(())
}

/// `doctor` only reads; `doctor --rebuild` rewrites the projections, so it must own the
/// graph (MC-4).
pub fn doctor(graph: &Path, rebuild: bool) -> Result<bool> {
    let report = if rebuild {
        let mut owned = open_owned(graph)?;
        owned.store.rebuild_index()?;
        println!("index rebuilt from page shards");
        owned.store.doctor()?
    } else {
        open_store(graph)?.doctor()?
    };
    println!(
        "{} live pages, {} live blocks, {} references",
        report.pages, report.blocks, report.refs
    );
    if report.is_ok() {
        println!("ok: all invariants hold");
    } else {
        for p in &report.problems {
            println!("problem: {p}");
        }
    }
    Ok(report.is_ok())
}

pub fn export(graph: &Path, dir: &Path) -> Result<()> {
    let mut store = open_store(graph)?;
    let n = store.export_markdown(dir)?;
    store.export_json(&dir.join("graph.json"))?;
    store.export_opml(&dir.join("graph.opml"))?;
    println!("exported {n} pages to {}", dir.display());
    Ok(())
}

pub fn import_roam(graph: &Path, file: &Path) -> Result<()> {
    let json =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    // Importing may create the graph, so the lock is taken before the file exists (MC-4).
    let _owner = take_owner(graph)?;
    let mut store = if graph.exists() {
        open_store(graph)?
    } else {
        Store::open(graph).with_context(|| format!("opening {}", graph.display()))?
    };
    let r = store.import_roam_json(&json)?;
    println!("imported {} pages, {} blocks", r.pages, r.blocks);
    Ok(())
}

pub fn import_markdown(graph: &Path, dir: &Path, dry_run: bool) -> Result<()> {
    if !dir.is_dir() {
        bail!("no folder at {}", dir.display());
    }
    let _owner = take_owner(graph)?;
    let report = if dry_run {
        let copy = tempfile::tempdir()?;
        let scratch = copy.path().join("graph.utopia");
        let mut key = None;
        if graph.exists() {
            key = passphrase(graph)?;
            std::fs::copy(graph, &scratch)
                .with_context(|| format!("copying {}", graph.display()))?;
            let wal = with_suffix(graph, "-wal");
            if wal.exists() {
                std::fs::copy(&wal, with_suffix(&scratch, "-wal"))
                    .with_context(|| format!("copying {}", wal.display()))?;
            }
        }
        let mut store = Store::open_with_key(&scratch, key.as_deref())
            .with_context(|| format!("opening a copy of {}", graph.display()))?;
        let vault = store.vault_reader().dry().read(dir)?;
        store.import_vault(vault)?
    } else {
        let mut store = if graph.exists() {
            open_store(graph)?
        } else {
            Store::open(graph).with_context(|| format!("opening {}", graph.display()))?
        };
        store.import_markdown(dir)?
    };
    print!("{}", import_summary(&report, dry_run));
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn import_summary(r: &utopia_store::MarkdownReport, dry_run: bool) -> String {
    let lead = if dry_run {
        "dry run, nothing was written; it would have "
    } else {
        ""
    };
    let mut out = format!(
        "{lead}imported {} notes: {} pages created, {} appended to, {} blocks, {} attachments\n",
        r.notes(),
        r.created,
        r.appended,
        r.blocks,
        r.attachments
    );
    for title in &r.appended_to {
        out.push_str(&format!("added to the end of your page \"{title}\"\n"));
    }
    if r.linked > 0 {
        out.push_str(&format!(
            "created {} empty pages for links to notes that are not in the folder\n",
            r.linked
        ));
    }
    for (file, why) in &r.problems {
        out.push_str(&format!("not fully mapped: {file}: {why}\n"));
    }
    out
}

/// What became of a capture sent to the graph's owner.
enum Sent {
    /// The owner wrote it.
    Done,
    /// It was refused before it reached the owner's queue, so nothing was written: there is
    /// no discovery file, nothing listens at its address, or the token is not the owner's
    /// (a stale file, possibly another server on a reused port).
    NotDelivered,
}

/// D10 A: send a capture to the process that owns the graph, through its loopback API.
/// An answer that leaves the outcome open (the connection broke after the request, or the
/// owner answered with an error) stops here with the owner's own text: the capture is
/// never tried a second time, so it cannot be written twice.
fn send_to_owner(config: &Path, graph: &Path, text: &str) -> Result<Sent> {
    use utopia_api::{Client, ClientError};
    let file = utopia_api::discovery_file(config, graph);
    let Ok(client) = Client::from_discovery(&file) else {
        return Ok(Sent::NotDelivered);
    };
    match client.capture(text) {
        Ok(_) => Ok(Sent::Done),
        Err(ClientError::NotListening(_)) => Ok(Sent::NotDelivered),
        // The token, Host and Origin checks run before the call is queued.
        Err(ClientError::Status {
            status: 401 | 403, ..
        }) => Ok(Sent::NotDelivered),
        Err(ClientError::Status { status, message }) => {
            bail!("the open Utopia app did not take the capture ({status}): {message}")
        }
        Err(ClientError::Transport(e)) => bail!(
            "the open Utopia app did not answer ({e}); the capture may be in today's note, \
             look before you try again"
        ),
    }
}

/// `utopia capture` (MC-4, D10 A). When the graph is free it is written here. When another
/// process owns it, the text goes to that owner's API (`POST /v1/capture`, found through
/// `<config>/api/<graph_key>.json`). When that fails before anything was sent, it waits for
/// the lock as the other write commands do, and stops with [`ALREADY_OPEN`].
pub fn capture(graph: &Path, config: &Path, text: &str) -> Result<()> {
    let text = text.trim();
    if text.is_empty() {
        bail!("nothing to capture");
    }
    if !graph.exists() {
        bail!("no graph at {}", graph.display());
    }
    // First without waiting, so a capture for the open app does not sit out the wait.
    let owner = match OwnerLock::try_acquire(graph)
        .with_context(|| format!("locking {}", graph.display()))?
    {
        Some(lock) => lock,
        None => match send_to_owner(config, graph, text)? {
            Sent::Done => {
                println!("captured to today's note in the open Utopia app");
                return Ok(());
            }
            Sent::NotDelivered => take_owner(graph)?,
        },
    };
    let mut owned = Owned {
        store: open_store(graph)?,
        _owner: owner,
    };
    let store = &mut owned.store;
    let (page, _) = store.capture(text)?;
    let title = store.page_row(&page)?.map(|r| r.title).unwrap_or_default();
    println!("captured to {title}");
    Ok(())
}

/// `utopia serve-api`: the automation API over a graph with no window, for scripts and
/// servers. Runs until SIGTERM or SIGINT, and owns the graph for all of that time (MC-4). The level of
/// `/v1/op` comes from the graph's access file (MC-1), and the discovery file is the graph's
/// own, `<config>/api/<graph_key>.json`.
pub fn serve_api(graph: &Path, addr: &str, config: &Path) -> Result<()> {
    crate::stop::install_handlers();
    let mut owned = open_owned(graph)?;
    let level = crate::api_launch::load_access(config, graph).level;
    let _discovery = crate::stop::DiscoveryGuard(utopia_api::discovery_file(config, graph));
    let server = crate::api_launch::serve(addr, level, config, graph)?;
    println!(
        "automation API on {} (assistant access: {level:?}; token in {})",
        server.url(),
        utopia_api::discovery_file(config, graph).display()
    );
    while !crate::stop::requested() {
        if let Some(call) = server.recv_timeout(std::time::Duration::from_millis(200)) {
            call.run(&mut owned.store);
        }
    }
    drop(server);
    owned.store.sync_index()?;
    owned.store.flush()?;
    drop(owned);
    eprintln!("utopia: serve-api stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_for_a_binary_with_no_window() {
        assert_eq!(
            for_program(USAGE, "utopia"),
            USAGE,
            "the app keeps its text"
        );
        let ut = for_program(USAGE, "ut");
        assert!(!ut.contains("open the desktop app"), "{ut}");
        assert!(!ut.contains("utopia://"), "{ut}");
        assert!(ut.contains("\n  ut doctor <file.utopia>"), "{ut}");
        assert!(
            ut.contains("\n  ut sync --graph <file.utopia> [--json]"),
            "{ut}"
        );
        assert!(ut.contains("`ut sync --continuous`"), "{ut}");
        assert!(
            !ut.contains("  utopia "),
            "no command keeps the app's name: {ut}"
        );
        assert!(ut.contains("<file.utopia>"), "file names are not commands");
        assert_eq!(
            for_program(
                "unknown option \"-x\".\n\nusage:\n  utopia sync --graph <f>",
                "ut"
            ),
            "unknown option \"-x\".\n\nusage:\n  ut sync --graph <f>"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn p0_8_encrypt_and_decrypt_wait_for_the_graphs_owner() {
        let dir = tempfile::tempdir().unwrap();
        let graph = dir.path().join("g.utopia");
        drop(Store::open(&graph).unwrap());
        let owner = OwnerLock::try_acquire(&graph).unwrap().expect("free");

        let refused = encrypt(&graph).expect_err("the unlock screen owns the graph");
        assert!(
            refused.downcast_ref::<AlreadyOpen>().is_some(),
            "{refused:#}"
        );
        assert!(!utopia_store::is_encrypted(&graph));

        drop(owner);
        utopia_store::set_encryption(&graph, None, Some("hunter2 horse")).unwrap();
        let _owner = OwnerLock::try_acquire(&graph).unwrap().expect("free");
        let refused = decrypt(&graph).expect_err("the unlock screen owns the graph");
        assert!(
            refused.downcast_ref::<AlreadyOpen>().is_some(),
            "{refused:#}"
        );
        assert!(utopia_store::is_encrypted(&graph));
    }

    #[test]
    fn doctor_and_export_on_a_real_file() {
        let dir = tempfile::tempdir().unwrap();
        let graph = dir.path().join("g.utopia");
        {
            let mut s = Store::open(&graph).unwrap();
            let (p, b) = s.open_daily(s.today()).unwrap();
            s.set_block_text(&p, &b, "hello [[World]]", None, None)
                .unwrap();
            s.commit_block(&p, &b).unwrap();
        }
        assert!(doctor(&graph, false).unwrap());
        assert!(doctor(&graph, true).unwrap());
        let out = dir.path().join("out");
        export(&graph, &out).unwrap();
        assert!(out.join("graph.json").exists());
        assert!(out.join("graph.opml").exists());
        capture(&graph, &dir.path().join("config"), "from the command line").unwrap();
        let roam = dir.path().join("roam.json");
        std::fs::write(
            &roam,
            r#"[{"title":"Imported","children":[{"string":"hi","uid":"u1"}]}]"#,
        )
        .unwrap();
        import_roam(&graph, &roam).unwrap();
        let mut s = Store::open(&graph).unwrap();
        assert!(s.find_page("Imported").unwrap().is_some());
        assert!(s.doctor().unwrap().is_ok());
        assert!(out.join("World.md").exists());
        assert!(doctor(&dir.path().join("missing.utopia"), false).is_err());
    }

    #[test]
    fn mi_9_a_dry_run_leaves_the_graph_file_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let graph = dir.path().join("g.utopia");
        {
            let mut s = Store::open(&graph).unwrap();
            s.create_page("Inbox").unwrap();
            s.sync_index().unwrap();
        }
        let vault = dir.path().join("vault");
        std::fs::create_dir_all(&vault).unwrap();
        std::fs::write(vault.join("Inbox.md"), "one\n\ntwo ![[a.png]]\n").unwrap();
        std::fs::write(vault.join("a.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        let listing = || {
            let mut names: Vec<_> = std::fs::read_dir(dir.path())
                .unwrap()
                .map(|e| e.unwrap().file_name())
                .filter(|n| !n.to_string_lossy().ends_with(".owner"))
                .collect();
            names.sort();
            names
        };
        let (before, files) = (std::fs::read(&graph).unwrap(), listing());
        import_markdown(&graph, &vault, true).unwrap();
        assert_eq!(std::fs::read(&graph).unwrap(), before);
        assert_eq!(listing(), files);
        let fresh = dir.path().join("fresh.utopia");
        import_markdown(&fresh, &vault, true).unwrap();
        assert!(!fresh.exists());

        import_markdown(&graph, &vault, false).unwrap();
        assert!(doctor(&graph, false).unwrap());
        assert!(dir.path().join("g.blobs").is_dir());
        assert!(import_markdown(&graph, &dir.path().join("nowhere"), false).is_err());
    }

    #[test]
    fn mi_1_the_summary_names_every_file_it_could_not_map() {
        let report = utopia_store::MarkdownReport {
            created: 2,
            appended: 1,
            appended_to: vec!["Inbox".into()],
            linked: 1,
            blocks: 9,
            attachments: 1,
            problems: vec![("a.md".into(), "why".into())],
            pages: Vec::new(),
        };
        assert_eq!(
            import_summary(&report, false),
            "imported 3 notes: 2 pages created, 1 appended to, 9 blocks, 1 attachments\n\
             added to the end of your page \"Inbox\"\n\
             created 1 empty pages for links to notes that are not in the folder\n\
             not fully mapped: a.md: why\n"
        );
        assert!(import_summary(&report, true).starts_with("dry run, nothing was written"));
    }
}
