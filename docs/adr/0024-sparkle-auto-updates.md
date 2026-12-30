# 0024. Sparkle 2 auto-updates, loaded at run time from a pinned prebuilt framework

Status: Accepted (2026-12-30). Source: `xtask/src/sparkle.rs`, `xtask/src/bundle.rs`,
`crates/utopia-app/src/updater.rs`, `.github/workflows/release.yml`, `Makefile` (`app`).
New behaviour: the desktop app checks for and installs its own updates.

## Context

Utopia is distributed as a `.app` a person drags to `/Applications`, and until now the only
way to a new version was to download the next release by hand. The app has no update check, no
feed and no signing key.

The Rust binary is built by cargo, not by Xcode, so there is no target to "Embed & Sign" a
framework into, no `@rpath` entry that points into the bundle, and no Xcode build phase to run
Sparkle's tools. Sparkle 2 is a macOS framework (Objective-C, with XPC helper services) whose
only supported embedding is a copy into `Contents/Frameworks` and a code signature.

Three things follow from that and had to be decided together: how the framework gets into the
bundle and gets loaded, where the feed lives, and where the version number lives.

## Decision

1. **The framework is loaded at run time; nothing links it.** `xtask bundle` copies
   `Sparkle.framework` into `Contents/Frameworks`, and `crates/utopia-app/src/updater.rs` asks
   `NSBundle` for `bundleWithPath:` on `privateFrameworksPath + "/Sparkle.framework"`, calls
   `load`, then gets `SPUStandardUpdaterController` from the Objective-C runtime and sends
   `initWithStartingUpdater:YES updaterDelegate:nil userDriverDelegate:nil`. There is no
   `build.rs`, no `.m` file, no `-l`/`-F` link flag, no `install_name_tool` and no rpath. A
   build without the framework, a test run and a Linux build all compile and run because the
   code returns when the framework or the `SUFeedURL` key is missing. The alternative —
   linking Sparkle from a vendored copy — would put a macOS-only framework into `cargo build`
   for every developer and would need the framework present to compile at all.
2. **The prebuilt framework is pinned by version and SHA-256.** `xtask/src/sparkle.rs` names
   Sparkle 2.11.2 and its tarball hash, downloads it into `target/sparkle/<version>`, checks
   the hash with `shasum -a 256` and unpacks it there. `UTOPIA_SPARKLE_DIR` points at an
   already-unpacked folder for an offline machine, and a cache hit needs no network. Building
   Sparkle from source would add an Xcode build to every release for no benefit.
3. **The version is the workspace version in `Cargo.toml`.** `xtask bundle` writes it as
   `CFBundleVersion` and `CFBundleShortVersionString` (it already did), and the release
   workflow refuses a tag that is not `v` plus that version. The appcast compares
   `CFBundleVersion`, so a second source of truth for the version would be a way to publish a
   release nobody updates to.
4. **One `appcast.xml` per release, uploaded as a release asset.** `SUFeedURL` is the stable
   `https://github.com/adityadaniel/u-topia/releases/latest/download/appcast.xml`, which GitHub
   redirects to the newest release's asset. Each release runs `generate_appcast` over its zip
   with the EdDSA private key from a secret and attaches the resulting feed beside the zip in
   one `gh release create`. There is no `gh-pages` branch and no server to run; a stable URL
   that never changes means an installed app needs no new `SUFeedURL` per release.
5. **Sign from the inside out; no `--deep`.** The nested code (`XPCServices/Installer.xpc`,
   `XPCServices/Downloader.xpc`, `Autoupdate`, `Updater.app`) is signed before the framework,
   which is signed before the app. `--deep` is gone: it signs in an order Apple does not
   document and is deprecated for signing. The two XPC services are re-signed with
   `--preserve-metadata=entitlements`, which is what Sparkle's own recipe does; `Autoupdate`
   and `Updater.app` are signed without it (`Autoupdate`'s release signature carries Sparkle's
   own application identifier, which is not ours to keep), and the framework itself has none.
6. **The updater starts only in an interactive run.** `run_app` computes
   `interactive = mode == RunMode::Interactive` and calls `updater::start()` after
   `cx.activate(true)`, so a headless command, a `UTOPIA_SHOT_SCRIPT` run and the startup probe
   never start Sparkle. `CheckForUpdates` is a catalog action with no default keys, is a
   `Check for Updates…` item under the app menu, and calls `checkForUpdates:`.

## Consequences

- `cargo run`, `cargo test` and the Linux `ut` never touch Sparkle: the framework is absent
  and the code returns. Only `make app`, `make zip` and the release workflow build a bundle
  with a feed.
- A bundle built with an ad-hoc signature may not load the embedded framework: macOS library
  validation wants the same signing identity on both. `make app` with an `Apple Development`
  certificate works; CI signs ad hoc, which is enough to build and upload a bundle but means a
  locally built ad-hoc bundle may not start its updater. `UTOPIA_UPDATE_FEED` with an
  `http://` URL adds `NSAppTransportSecurity`/`NSAllowsLocalNetworking` for testing against a
  local feed; a release bundle never has that key.
- The update is only as trustworthy as the EdDSA key and the code signature. Losing the
  private key means existing installs cannot verify a new update signed with a different key.
- Sparkle is a binary dependency with its own release cadence. Moving to a new version is a
  one-line change (`VERSION` and `SHA256`) plus a release; `xtask bundle` reports a hash
  mismatch rather than embedding an unexpected framework.
