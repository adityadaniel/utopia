# Releasing Utopia

Utopia ships as `target/Utopia.app`, signed and zipped by `make zip`, and updates itself with
Sparkle 2 (ADR 0024). A release is one tag, one zip and one `appcast.xml`, attached to the
same GitHub release.

## Cutting a release

1. **Bump the version** in `Cargo.toml` (`[workspace.package] version`). Every crate takes it
   from there, and `xtask bundle` writes it as `CFBundleVersion` and
   `CFBundleShortVersionString`. The appcast compares `CFBundleVersion`, so this number is the
   update's identity.
2. **Commit** the bump (`chore: release vX.Y.Z`).
3. **Tag and push**: `git tag vX.Y.Z && git push origin vX.Y.Z`. The tag must be `v` plus the
   workspace version exactly; `.github/workflows/release.yml` fails the run otherwise.
4. **Watch the run.** It builds the bundle, embeds Sparkle, signs inside out, builds the
   appcast with the EdDSA key and creates the release with the zip and `appcast.xml` on it.

The app in an old release checks `https://github.com/adityadaniel/u-topia/releases/latest/download/appcast.xml`,
which GitHub redirects to the newest release's asset. Nothing has to be published anywhere
else, and no app needs a new `SUFeedURL` when a release is cut.

The workflow builds one zip, for the runner's architecture, and the appcast it writes carries
`sparkle:hardwareRequirements` for that architecture: an Intel Mac does not see an arm64
update. Building both architectures into the feed would mean two zips and one `generate_appcast`
run over both; today a release is the runner's arch only, as it already was.

## Secrets

| Secret | Needed | What it is |
|---|---|---|
| `SPARKLE_PRIVATE_KEY` | yes, to publish | The EdDSA private key `bin/generate_keys` printed, base64. The matching public key goes into `SUPublicEDKey` (`xtask/src/sparkle.rs`, `PUBLIC_ED_KEY`). |
| `MACOS_CERT_P12_BASE64` | optional | A `Developer ID Application` (or `Apple Development`) certificate, base64 of the `.p12`. |
| `MACOS_CERT_PASSWORD` | optional | The password of that `.p12`. |

Without the certificate secrets the bundle is signed ad hoc, exactly as `make app` does
locally; Gatekeeper then refuses it on another Mac. Neither secret is created by this
repository — an owner adds them in GitHub. Generating the key pair is a one-time step:

```bash
D=$(cargo run -q -p xtask -- sparkle)      # fetches Sparkle and prints its folder
"$D/bin/generate_keys"                     # writes the private key to the login Keychain
```

`generate_keys` prints the public key; put it in `PUBLIC_ED_KEY` in `xtask/src/sparkle.rs`,
and export the private key for the secret with
`"$D/bin/generate_keys" -x /tmp/sparkle-key.txt` (then put that file's contents in the secret
and delete the file). Never commit the private key.

## Sparkle's pinned version

`xtask/src/sparkle.rs` pins Sparkle 2.11.2 by SHA-256. `xtask bundle` downloads it into
`target/sparkle/2.11.2` once (or uses `UTOPIA_SPARKLE_DIR`) and copies `Sparkle.framework`
into `Contents/Frameworks`. To move to a new Sparkle, change `VERSION` and `SHA256` there and
re-cut a release; the app loads the framework at run time and nothing links it at build time,
so a plain `cargo build`, the tests and Linux are unaffected.

## Checking a build before release

```bash
make check                 # fmt, build, test, clippy
make app                   # signs inside out, then codesign --verify --deep --strict
codesign --verify --deep --strict target/Utopia.app
```

`make app` with `SIGN_IDENTITY=-` (or no certificate in the Keychain) signs ad hoc. macOS
library validation may then refuse to load the embedded Sparkle.framework: sign with an
`Apple Development` certificate to try the updater locally. Point a test bundle at a local
feed with `UTOPIA_UPDATE_FEED=http://127.0.0.1:PORT/appcast.xml make app`, which also writes
`NSAllowsLocalNetworking` so the http feed is reachable.
