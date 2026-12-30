use anyhow::Result;

use crate::{icon, sparkle};

pub fn info_plist(version: &str, feed: Option<&str>) -> String {
    let updates = feed.map_or(String::new(), sparkle::plist_keys);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Utopia</string>
  <key>CFBundleDisplayName</key><string>Utopia</string>
  <key>CFBundleIdentifier</key><string>app.utopia.Utopia</string>
  <key>CFBundleExecutable</key><string>utopia</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
{updates}  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>app.utopia.link</string>
      <key>CFBundleURLSchemes</key><array><string>utopia</string></array>
    </dict>
  </array>
</dict>
</plist>
"#
    )
}

fn feed_url() -> String {
    feed_from(std::env::var("UTOPIA_UPDATE_FEED").ok())
}

fn feed_from(value: Option<String>) -> String {
    value
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| sparkle::FEED_URL.to_string())
}

pub fn bundle(debug: bool, with_sparkle: bool) -> Result<()> {
    let root = sparkle::workspace_root();
    let mut build = std::process::Command::new(env!("CARGO"));
    build.current_dir(&root).args(["build", "-p", "utopia-app"]);
    if !debug {
        build.arg("--release");
    }
    anyhow::ensure!(build.status()?.success(), "cargo build failed");
    let profile = if debug { "debug" } else { "release" };
    let app = root.join("target/Utopia.app");
    let contents = app.join("Contents");
    if app.exists() {
        std::fs::remove_dir_all(&app)?;
    }
    std::fs::create_dir_all(contents.join("MacOS"))?;
    std::fs::create_dir_all(contents.join("Resources"))?;
    std::fs::copy(
        root.join("target").join(profile).join("utopia"),
        contents.join("MacOS/utopia"),
    )?;
    let feed = with_sparkle.then(feed_url);
    std::fs::write(
        contents.join("Info.plist"),
        info_plist(env!("CARGO_PKG_VERSION"), feed.as_deref()),
    )?;
    std::fs::write(contents.join("PkgInfo"), "APPL????")?;
    if with_sparkle {
        let dir = sparkle::ensure(&root)?;
        sparkle::embed(&contents, &dir)?;
    }
    icon::icns(
        &root.join("crates/utopia-app/assets/icon.png"),
        &contents.join("Resources/AppIcon.icns"),
    )?;
    println!("{}", app.canonicalize()?.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_with_updates_writes_the_sparkle_keys() {
        let plist = info_plist("1.2.3", Some(sparkle::FEED_URL));
        assert!(plist.contains("<key>CFBundleVersion</key><string>1.2.3</string>"));
        assert!(plist.contains(&format!(
            "<key>SUFeedURL</key><string>{}</string>",
            sparkle::FEED_URL
        )));
        assert!(plist.contains(&format!(
            "<key>SUPublicEDKey</key><string>{}</string>",
            sparkle::PUBLIC_ED_KEY
        )));
        assert!(plist.contains("<key>SUEnableAutomaticChecks</key><true/>"));
        assert!(plist.contains("<key>SUAutomaticallyUpdate</key><true/>"));
        assert!(!plist.contains("NSAppTransportSecurity"));
        assert!(plist.trim_end().ends_with("</plist>"));
    }

    #[test]
    fn a_bundle_without_updates_writes_no_sparkle_keys() {
        let plist = info_plist("1.2.3", None);
        assert!(!plist.contains("SU"));
        assert!(plist.contains("<key>CFBundleIdentifier</key><string>app.utopia.Utopia</string>"));
    }

    #[test]
    fn an_http_feed_allows_local_networking_for_a_test_bundle() {
        let plist = info_plist("1.2.3", Some("http://127.0.0.1:8080/appcast.xml"));
        assert!(plist
            .contains("<key>SUFeedURL</key><string>http://127.0.0.1:8080/appcast.xml</string>"));
        assert!(plist.contains("<key>NSAllowsLocalNetworking</key><true/>"));
    }

    #[test]
    fn the_feed_defaults_to_the_stable_release_url() {
        assert_eq!(feed_from(None), sparkle::FEED_URL);
        assert_eq!(feed_from(Some(String::new())), sparkle::FEED_URL);
        assert_eq!(
            feed_from(Some("http://127.0.0.1:9/appcast.xml".to_string())),
            "http://127.0.0.1:9/appcast.xml"
        );
    }
}
