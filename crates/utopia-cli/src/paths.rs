//! Where graphs and config live (§11.6, §9.3).

use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// App config directory: `UTOPIA_CONFIG_DIR`, else the platform convention.
pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("UTOPIA_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support/Utopia")
    } else if let Some(x) = std::env::var_os("XDG_CONFIG_HOME") {
        PathBuf::from(x).join("utopia")
    } else {
        home().join(".config/utopia")
    }
}

/// The per-graph sync settings file Settings → Sync writes (§12):
/// `<config>/sync/<graph key>.json`, where the key is the SHA-256 of the canonical graph
/// path (`utopia_store::graph_key`). The headless `utopia sync` reads and writes this same
/// file (§15.6: it never holds a secret).
pub fn sync_config(config: &Path, graph: &Path) -> PathBuf {
    config
        .join("sync")
        .join(format!("{}.json", utopia_store::graph_key(graph)))
}

/// Default folder for graphs created by onboarding: `~/Documents/Utopia`.
pub fn graphs_dir() -> PathBuf {
    home().join("Documents/Utopia")
}

/// `<name>.utopia` with path separators and leading dots removed.
pub fn graph_file_name(name: &str) -> Option<String> {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim_start_matches('.').trim().to_string();
    (!clean.is_empty()).then(|| format!("{clean}.utopia"))
}

/// Pick the graph to open: explicit argument, `UTOPIA_GRAPH`, the last graph opened,
/// or the only graph in the default folder. `None` means onboarding.
pub fn resolve_graph(explicit: Option<PathBuf>, config: &Path, graphs: &Path) -> Option<PathBuf> {
    resolve_graph_from(explicit, std::env::var_os("UTOPIA_GRAPH"), config, graphs)
}

fn resolve_graph_from(
    explicit: Option<PathBuf>,
    env_graph: Option<std::ffi::OsString>,
    config: &Path,
    graphs: &Path,
) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(p);
    }
    if let Some(p) = env_graph {
        return Some(PathBuf::from(p));
    }
    if let Ok(last) = std::fs::read_to_string(config.join("last_graph")) {
        let p = PathBuf::from(last.trim());
        if p.exists() {
            return Some(p);
        }
    }
    let found: Vec<PathBuf> = std::fs::read_dir(graphs)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "utopia"))
        .collect();
    (found.len() == 1).then(|| found[0].clone())
}

/// The sync graph id: `UTOPIA_SYNC_GRAPH`, else the graph's file name made URL-safe.
pub fn graph_id(graph: &Path) -> String {
    match std::env::var("UTOPIA_SYNC_GRAPH") {
        Ok(g) if !g.trim().is_empty() => g,
        _ => db_account(graph),
    }
}

pub fn db_account(graph: &Path) -> String {
    graph
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

/// Passphrase for a graph encrypted at rest: `UTOPIA_DB_PASSPHRASE`, else the macOS
/// keychain item (service `utopia-db`, account = the graph's file name). Never stored in the graph.
pub fn db_passphrase(graph: &Path) -> Option<String> {
    db_passphrase_from(graph, |key| std::env::var(key).ok(), keychain_secret)
}

fn db_passphrase_from(
    graph: &Path,
    env: impl Fn(&str) -> Option<String>,
    keychain: impl Fn(&str, &str) -> Option<String>,
) -> Option<String> {
    env("UTOPIA_DB_PASSPHRASE")
        .filter(|v| !v.is_empty())
        .or_else(|| keychain("utopia-db", &db_account(graph)))
}

fn keychain_secret(service: &str, account: &str) -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = std::process::Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", service, "-a", account, "-w"])
        .output()
        .ok()?;
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && !token.is_empty()).then_some(token)
}

pub fn remember_graph(config: &Path, graph: &Path) {
    let file = config.join("last_graph");
    if let Err(e) = utopia_api::atomic::write(&file, graph.to_string_lossy().as_bytes()) {
        eprintln!("utopia: could not write {}: {e}", file.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sync_settings_file_is_named_by_the_graph_key() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config");
        let graph = dir.path().join("Notes.utopia");
        std::fs::write(&graph, b"").unwrap();
        let file = sync_config(&config, &graph);
        assert_eq!(file.parent().unwrap(), config.join("sync"));
        assert_eq!(
            file.file_name().unwrap().to_string_lossy(),
            format!("{}.json", utopia_store::graph_key(&graph))
        );
    }

    #[test]
    fn p0_11b_utopia_sync_graph_does_not_move_the_database_passphrase() {
        let graph = Path::new("/graphs/My Notes.utopia");
        let asked = std::cell::RefCell::new(Vec::new());
        let keychain = |service: &str, account: &str| {
            asked
                .borrow_mut()
                .push((service.to_string(), account.to_string()));
            (account == "My-Notes").then(|| "secret".to_string())
        };
        let plain = |_: &str| None;
        let synced = |key: &str| (key == "UTOPIA_SYNC_GRAPH").then(|| "team-graph".to_string());
        assert_eq!(
            db_passphrase_from(graph, plain, keychain).as_deref(),
            Some("secret")
        );
        assert_eq!(
            db_passphrase_from(graph, synced, keychain).as_deref(),
            Some("secret")
        );
        assert_eq!(
            asked.borrow().clone(),
            vec![
                ("utopia-db".to_string(), "My-Notes".to_string()),
                ("utopia-db".to_string(), "My-Notes".to_string())
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn p0_12a_last_graph_is_replaced_whole_not_rewritten_in_place() {
        use std::os::unix::fs::MetadataExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("last_graph");
        std::fs::write(&file, "/old/graph.utopia").unwrap();
        let before = std::fs::metadata(&file).unwrap().ino();
        remember_graph(dir.path(), Path::new("/new/graph.utopia"));
        assert_ne!(std::fs::metadata(&file).unwrap().ino(), before);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "/new/graph.utopia");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn graph_names_are_safe() {
        assert_eq!(
            graph_file_name("My Notes").as_deref(),
            Some("My Notes.utopia")
        );
        assert_eq!(graph_file_name("a/b").as_deref(), Some("a-b.utopia"));
        assert_eq!(graph_file_name(" .. "), None);
    }

    #[test]
    fn discovery_prefers_last_then_single_file() {
        let cfg = tempfile::tempdir().unwrap();
        let graphs = tempfile::tempdir().unwrap();
        let resolve = |explicit: Option<PathBuf>| {
            resolve_graph_from(explicit, None, cfg.path(), graphs.path())
        };
        assert_eq!(resolve(None), None);
        let one = graphs.path().join("one.utopia");
        std::fs::write(&one, b"").unwrap();
        assert_eq!(resolve(None), Some(one.clone()));
        let two = graphs.path().join("two.utopia");
        std::fs::write(&two, b"").unwrap();
        assert_eq!(resolve(None), None, "ambiguous");
        remember_graph(cfg.path(), &two);
        assert_eq!(resolve(None), Some(two.clone()));
        let explicit = PathBuf::from("/x.utopia");
        assert_eq!(resolve(Some(explicit.clone())), Some(explicit.clone()));
        let from_env = PathBuf::from("/env.utopia");
        assert_eq!(
            resolve_graph_from(
                None,
                Some(from_env.clone().into()),
                cfg.path(),
                graphs.path()
            ),
            Some(from_env.clone()),
            "UTOPIA_GRAPH outranks the last graph"
        );
        assert_eq!(
            resolve_graph_from(
                Some(explicit.clone()),
                Some(from_env.into()),
                cfg.path(),
                graphs.path()
            ),
            Some(explicit),
            "--graph outranks UTOPIA_GRAPH"
        );
    }
}
