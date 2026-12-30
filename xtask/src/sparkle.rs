use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = "2.11.2";
pub const SHA256: &str = "5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528";
pub const FEED_URL: &str =
    "https://github.com/adityadaniel/u-topia/releases/latest/download/appcast.xml";
pub const PUBLIC_ED_KEY: &str = "I3h57XpLKMY75sOJnjyqBuVHMucturj1aIEMiNEWzyY=";

pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

pub fn cache_dir(root: &Path) -> PathBuf {
    root.join("target/sparkle").join(VERSION)
}

fn tarball_url() -> String {
    format!(
        "https://github.com/sparkle-project/Sparkle/releases/download/{VERSION}/Sparkle-{VERSION}.tar.xz"
    )
}

fn ready(dir: &Path) -> bool {
    dir.join("Sparkle.framework").is_dir() && dir.join("bin/generate_appcast").is_file()
}

pub fn ensure(root: &Path) -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("UTOPIA_SPARKLE_DIR").filter(|v| !v.is_empty()) {
        let dir = PathBuf::from(dir);
        anyhow::ensure!(
            ready(&dir),
            "UTOPIA_SPARKLE_DIR {} holds no Sparkle.framework and bin/generate_appcast",
            dir.display()
        );
        return Ok(dir);
    }
    let dir = cache_dir(root);
    if ready(&dir) {
        return Ok(dir);
    }
    fetch(root, &dir)?;
    anyhow::ensure!(ready(&dir), "{} is not a Sparkle folder", dir.display());
    Ok(dir)
}

fn fetch(root: &Path, dir: &Path) -> Result<()> {
    let staging = root.join("target/sparkle");
    std::fs::create_dir_all(&staging)?;
    let tarball = staging.join(format!("Sparkle-{VERSION}.tar.xz"));
    let url = tarball_url();
    let status = Command::new("curl")
        .args(["-fL", "--retry", "3", "-o"])
        .arg(&tarball)
        .arg(&url)
        .status()
        .with_context(|| format!("running curl for {url}"))?;
    anyhow::ensure!(
        status.success(),
        "could not download {url}: {status}. Set UTOPIA_SPARKLE_DIR to a folder that holds \
         Sparkle.framework and bin/generate_appcast"
    );
    let got = sha256(&tarball)?;
    if got != SHA256 {
        let _ = std::fs::remove_file(&tarball);
        bail!("Sparkle {VERSION} does not match its pinned SHA-256: got {got}, expected {SHA256}");
    }
    let unpack = staging.join(format!("unpack-{VERSION}"));
    let _ = std::fs::remove_dir_all(&unpack);
    std::fs::create_dir_all(&unpack)?;
    let status = Command::new("tar")
        .arg("-xf")
        .arg(&tarball)
        .arg("-C")
        .arg(&unpack)
        .status()
        .with_context(|| format!("unpacking {}", tarball.display()))?;
    anyhow::ensure!(status.success(), "could not unpack {}", tarball.display());
    let inner = extracted(&unpack)?;
    let _ = std::fs::remove_dir_all(dir);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&inner, dir)
        .with_context(|| format!("moving {} to {}", inner.display(), dir.display()))?;
    let _ = std::fs::remove_file(&tarball);
    let _ = std::fs::remove_dir_all(&unpack);
    Ok(())
}

fn extracted(unpack: &Path) -> Result<PathBuf> {
    if ready(unpack) {
        return Ok(unpack.to_path_buf());
    }
    for entry in std::fs::read_dir(unpack)? {
        let path = entry?.path();
        if path.is_dir() && ready(&path) {
            return Ok(path);
        }
    }
    bail!("the Sparkle archive holds no Sparkle.framework")
}

fn sha256(path: &Path) -> Result<String> {
    let out = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .context("running shasum")?;
    anyhow::ensure!(out.status.success(), "shasum failed on {}", path.display());
    let text = String::from_utf8(out.stdout).context("shasum output is not UTF-8")?;
    parse_sha256(&text).with_context(|| format!("unreadable shasum output: {text:?}"))
}

fn parse_sha256(text: &str) -> Option<String> {
    let hex = text.split_whitespace().next()?;
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

pub fn embed(contents: &Path, sparkle: &Path) -> Result<()> {
    let frameworks = contents.join("Frameworks");
    std::fs::create_dir_all(&frameworks)?;
    let status = Command::new("ditto")
        .arg(sparkle.join("Sparkle.framework"))
        .arg(frameworks.join("Sparkle.framework"))
        .status()
        .context("running ditto")?;
    anyhow::ensure!(
        status.success(),
        "could not copy Sparkle.framework into {}",
        frameworks.display()
    );
    Ok(())
}

pub fn plist_keys(feed: &str) -> String {
    let mut out = format!(
        "  <key>SUFeedURL</key><string>{feed}</string>\n  \
         <key>SUPublicEDKey</key><string>{PUBLIC_ED_KEY}</string>\n  \
         <key>SUEnableAutomaticChecks</key><true/>\n  \
         <key>SUScheduledCheckInterval</key><integer>3600</integer>\n  \
         <key>SUAutomaticallyUpdate</key><true/>\n"
    );
    if feed.starts_with("http://") {
        out.push_str(
            "  <key>NSAppTransportSecurity</key>\n  <dict>\n    \
             <key>NSAllowsLocalNetworking</key><true/>\n  </dict>\n",
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_keys_carry_the_feed_the_public_key_and_the_automatic_flags() {
        let keys = plist_keys(FEED_URL);
        assert!(keys.contains(&format!("<key>SUFeedURL</key><string>{FEED_URL}</string>")));
        assert!(keys.contains(&format!(
            "<key>SUPublicEDKey</key><string>{PUBLIC_ED_KEY}</string>"
        )));
        assert!(keys.contains("<key>SUEnableAutomaticChecks</key><true/>"));
        assert!(keys.contains("<key>SUScheduledCheckInterval</key><integer>3600</integer>"));
        assert!(keys.contains("<key>SUAutomaticallyUpdate</key><true/>"));
        assert!(!keys.contains("SUAllowsAutomaticUpdates"));
        assert!(!keys.contains("SUEnableInstallerLauncherService"));
        assert!(!keys.contains("NSAppTransportSecurity"));
    }

    #[test]
    fn a_plain_http_feed_allows_local_networking() {
        assert!(plist_keys("http://127.0.0.1:8080/appcast.xml")
            .contains("<key>NSAllowsLocalNetworking</key><true/>"));
        assert!(!plist_keys("https://example.com/appcast.xml").contains("NSAppTransportSecurity"));
    }

    #[test]
    fn parse_sha256_reads_shasum_output() {
        let line = format!("{SHA256}  Sparkle-{VERSION}.tar.xz\n");
        assert_eq!(parse_sha256(&line).as_deref(), Some(SHA256));
        assert!(parse_sha256("not a hash  file").is_none());
        assert!(parse_sha256("").is_none());
    }

    #[test]
    fn the_cache_dir_is_under_target_and_names_the_version() {
        let dir = cache_dir(Path::new("/tmp/repo"));
        assert_eq!(dir, Path::new("/tmp/repo/target/sparkle").join(VERSION));
    }
}
