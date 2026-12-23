use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use utopia_store::{OwnerLock, Store};

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "timed out: {what}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(unix)]
#[test]
fn p0_7_serve_api_stops_cleanly_on_sigterm() {
    let dir = tempfile::Builder::new()
        .prefix("ut-serve-api-stop-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap();
    let config = dir.path().join("config");
    let graph = dir.path().join("g.utopia");
    drop(Store::open(&graph).unwrap());
    let discovery = utopia_api::discovery_file(&config, &graph);

    let child = Command::new(env!("CARGO_BIN_EXE_ut"))
        .args(["serve-api"])
        .arg(&graph)
        .arg("127.0.0.1:0")
        .env("UTOPIA_CONFIG_DIR", &config)
        .env("HOME", dir.path())
        .env_remove("UTOPIA_GRAPH")
        .env_remove("UTOPIA_API")
        .env_remove("UTOPIA_DB_PASSPHRASE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    wait_for("the discovery file", || discovery.is_file());
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&discovery).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    let client = utopia_api::Client::from_discovery(&discovery).unwrap();
    client.capture("written before the stop").unwrap();

    let pid = child.id() as libc::pid_t;
    // SAFETY: `kill` with a child pid this test spawned and still holds.
    assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
    let out = child.wait_with_output().unwrap();

    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!discovery.exists(), "the discovery file outlived serve-api");
    assert!(
        OwnerLock::try_acquire(&graph).unwrap().is_some(),
        "the owner lock is free"
    );
    let store = Store::open(&graph).unwrap();
    let hits = store.search_blocks("written before the stop", 10).unwrap();
    assert!(!hits.is_empty(), "the capture is on disk");
}
