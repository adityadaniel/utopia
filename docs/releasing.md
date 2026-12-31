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
4. **Watch the run.** It builds the bundle, embeds Sparkle, signs inside out with the
   Developer ID, notarizes and staples the app, zips it, builds the appcast with the EdDSA
   key and creates the release with the zip and `appcast.xml` on it.

The app in an old release checks `https://github.com/adityadaniel/u-topia/releases/latest/download/appcast.xml`,
which GitHub redirects to the newest release's asset. Nothing has to be published anywhere
else, and no app needs a new `SUFeedURL` when a release is cut.

The workflow builds one zip, for the runner's architecture, and the appcast it writes carries
`sparkle:hardwareRequirements` for that architecture: an Intel Mac does not see an arm64
update. Building both architectures into the feed would mean two zips and one `generate_appcast`
run over both; today a release is the runner's arch only, as it already was.

## Signing and notarization

A Mac that downloads the zip puts a quarantine flag on it, and Gatekeeper runs the app
through `spctl` before the first launch. Gatekeeper accepts only an app signed with a
**Developer ID Application** certificate, built with the hardened runtime and **notarized**
by Apple (with the ticket stapled to the bundle). An ad-hoc or Apple Development signature
fails with "Apple could not verify Utopia.app is free of malware", even on the Mac that
built it. That is why the release workflow signs with a Developer ID, submits the app to
`notarytool` and staples the ticket before zipping.

`make app` signs with the hardened runtime (`--options runtime`) and inside out (Sparkle's
XPC services, `Autoupdate`, `Updater.app`, the framework, then the app). `make notarize`
submits `target/Utopia.app` and staples the ticket; it needs `APPLE_ID`, `APPLE_TEAM_ID`
and `APPLE_APP_PASSWORD`. `make zip-only` packs the stapled app. Locally you can try the
whole sequence with your own credentials; `spctl --assess --type execute -vv
target/Utopia.app` must then say `accepted`.

## Secrets

| Secret | Needed | What it is |
|---|---|---|
| `SPARKLE_PRIVATE_KEY` | yes, to publish | The EdDSA private key `bin/generate_keys` printed, base64. The matching public key goes into `SUPublicEDKey` (`xtask/src/sparkle.rs`, `PUBLIC_ED_KEY`). |
| `MACOS_CERT_P12_BASE64` | yes, to publish | A **Developer ID Application** certificate with its private key, base64 of the `.p12`. An Apple Development certificate is not enough: Gatekeeper refuses it. |
| `MACOS_CERT_PASSWORD` | yes, to publish | The password of that `.p12`. |
| `APPLE_ID` | yes, to publish | The Apple ID email of the developer account. |
| `APPLE_TEAM_ID` | yes, to publish | The account's Team ID (10 characters, for example `9H8AZ8D28D`). |
| `APPLE_APP_PASSWORD` | yes, to publish | An app-specific password for that Apple ID, made at account.apple.com → Sign-In and Security → App-Specific Passwords. Not the account password. |

The workflow fails a tag build when any of these is missing: a release without a Developer
ID signature and a notarization ticket is one every Mac refuses to open.

### Creating the Developer ID certificate

1. In Keychain Access → Certificate Assistant → Request a Certificate From a Certificate
   Authority…, save the CSR to disk.
2. At developer.apple.com → Certificates, Identifiers & Profiles → Certificates → + →
   **Developer ID Application**, upload the CSR, download the `.cer` and double-click it.
3. In Keychain Access → login → **My Certificates**, expand the new "Developer ID
   Application: …" entry to confirm the private key is under it, right-click it → Export →
   **Personal Information Exchange (.p12)**, and set a password.
4. Set the two secrets:
   `base64 -i cert.p12 | gh secret set MACOS_CERT_P12_BASE64` and
   `gh secret set MACOS_CERT_PASSWORD`, then delete the `.p12`.

A Developer ID certificate is valid for five years. An Apple Development certificate (valid
one year) still works for `make app` and `make install` on your own Mac, and for trying
Sparkle updates locally, but it cannot be notarized.

### The Sparkle EdDSA key

Generating the key pair is a one-time step:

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

A release downloaded by a browser must pass `spctl --assess --type execute -vv
target/Utopia.app` (`accepted`). Run it after `make notarize`. An app already installed on
your own Mac with a quarantine flag can be opened once with
`xattr -dr com.apple.quarantine /Applications/Utopia.app`; a downloaded release must not
need that.
