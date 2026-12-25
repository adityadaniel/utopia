# AGENTS.md — the iPhone app

This file is for work in `mobile/ios`. The root `AGENTS.md` still applies: its architecture
rules, its commands and its "Verifying a change" steps. This file adds what is special to
the iPhone app.

**`docs/ios-prd.md` is the spec of the app.** §4 is the design. §6 has the acceptance
criteria (`AC-1.2`, `AC-4.5`, …). §8 (C1–C9) has the constraints. Read the section you
change, and write its id in tests and comments. A change to §4 goes through the owner (C8).

## Layout

| Path | What it is |
|---|---|
| `UtopiaMobile/` | The SwiftUI app. One graph, the Today screen, read-only pages, Find, Sync, first run. |
| `UtopiaMobile/Tokens.swift` | The colours under the Mac token names: the blue `link` accent of `DESIGN.md` §2.1, and iOS system colours for the rest (ios-prd §4.7). |
| `UtopiaMobile/PreviewData.swift` | Mock pages, blocks and a draft for the SwiftUI previews (`DEBUG` only). |
| `UtopiaMobile/CoreClient.swift` | The one place that calls the generated bindings. It runs each call off the main actor. |
| `UtopiaMobile/Draft.swift` | The draft outline in the compose box, its rules (§4.5), and one saved draft for each target: today or an opened block (§4.10). |
| `UtopiaMobile/Composer.swift` | The compose area under the navigation stack, and the compose box in full screen (§4.12). |
| `UtopiaMobile/BlockScreen.swift` | An opened block (§4.10), and the outline row that page and block screens share. |
| `UtopiaMobile/QuickFind.swift` | The pull to Quick Find, its card, and the Find rows that the card and the Find sheet share (§4.11). |
| `UtopiaMobile/Storage.swift` | Paths and relay settings (`UserDefaults`). |
| `UtopiaMobile/Keychain.swift` | The secrets (Keychain), changed in place: a failed save keeps the old value and throws. `Check/main.swift` tests it through the `SecretItems` seam. |
| `UtopiaMobile/SettingsScreen.swift` | Settings, from the gear in the Today bar: the App Icon picker (`AppIconChoice`). |
| `UtopiaMobile/Assets.xcassets` | The asset catalog: the app icon `AppIcon`, the alternate icons `AppIcon-Moon`, `AppIcon-U` and `AppIcon-UReflected`, and a 256 px `AppIconPreview-*` picture of each for Settings. |
| `UtopiaMobile/Redesign/` | The screens the app shows: Today, Notes, Search, the outline editor and Settings (ADR 0022). The older Today, page and compose screens are still in `UtopiaMobile/`, but nothing opens them. |
| `UtopiaMobile/Redesign/GraphStore.swift` | The pages the views show and every edit to them. `GraphPersistence.swift` saves, reloads and syncs; `EditorRepository.swift` maps view ids to core ids and calls the core off the main actor. |
| `UtopiaMobile/Redesign/LinkPanel/` | The glass list of pages at the caret (ADR 0023): one SwiftUI view, `LinkPanel`, over our own small Metal renderer. The shader is a Swift string, compiled at run time. `LinkTyping.swift` holds its state. |
| `ShareExtension/` | The share sheet. It writes to the app group; the app moves the items into today's note when it becomes active. |
| `Check/main.swift` | A Swift program that runs the bindings against the real core on macOS. |
| `project.yml`, `Makefile`, `scripts/build-core.sh` | The XcodeGen spec, the everyday tasks, and the Rust build phase. |
| `crates/utopia-ffi` | The core the app calls (UniFFI). New calls go here, not in Swift. |

## Platform

- **iOS 27.0 is the deployment target.** The SDK is iOS 27.2, from Xcode 27.2. There is no
  code for older versions, so do not add `#available` gates for iOS 26 or older.
- **Swift 6 language mode with strict concurrency.** `AppModel` is `@MainActor` and
  `@Observable`; work on the graph and on the network runs off the main actor (C5).
- **SwiftUI first.** UIKit only where SwiftUI cannot do the job. Today the one case is the
  caret control in the lines of the draft (`LineEditor.swift`).
- iPhone only, portrait only (A2).

## Build and run

**In Xcode.** `mobile/ios/Makefile` and the XcodeGen spec `project.yml` make the Xcode project:

```bash
cd mobile/ios
make open                 # bindings + xcodegen + open UtopiaMobile.xcodeproj; then Run in Xcode
make sim                  # xcodebuild for the iOS Simulator (SIM="iPhone 18 Pro")
make install DEVICE=<udid>   # xcodebuild for an iPhone, then install it (xcrun devicectl list devices)
make check                # the scripted check (xtask mobile)
make clean                # remove the project, Generated/ and target/xcode
```

- `UtopiaMobile.xcodeproj` and `Generated/` are not in git. Change `project.yml`, then run
  `make project` again; never edit the generated project. A new `.swift` file in
  `UtopiaMobile/` needs `make project` before Xcode sees it.
- The target's first build phase, "Build Rust core", runs `scripts/build-core.sh`. It builds
  `utopia-ffi` for the Mac and writes the Swift bindings into `Generated/`, then builds the
  library for the platform and configuration Xcode builds for, into
  `target/xcode/<platform>-<configuration>/`. Debug builds of the iOS library have no Rust
  debug info (disk); Release builds it with `--release`.
- Xcode runs that phase only when one of its inputs changed. The script writes
  `target/xcode/<platform>-<configuration>/build-core.d`, a dependency file with every Rust
  source of the core, the manifests of its crates and `Cargo.lock` (`discoveredDependencyFile`
  in `project.yml`). A Swift-only build does not start cargo. A change to a crate that the core
  does not use (`utopia-ui`, `utopia-app`) does not run it either. `make clean` deletes the file,
  and the next build runs the phase again.
- The script runs cargo in a clean environment (`env -i`), because Xcode's `SDKROOT` breaks
  the build scripts that cargo runs on the Mac.
- Signing is automatic with team `9H8AZ8D28D` and bundle id `app.utopia.mobile`.
- The app icon is the Mac app's picture. `AppIcon.appiconset/icon.png` is a symbolic link to
  `crates/utopia-app/assets/icon.png` (1024 px, full-bleed, no alpha), so one file is the
  icon of both apps. iOS cuts the corners. `ASSETCATALOG_COMPILER_APPICON_NAME` in
  `project.yml` names the set, and Xcode writes the `CFBundleIcons` keys; do not add them to
  `Info.plist` by hand.
- The alternate icons are real files (1024 px, no alpha), for the iPhone only. A new one needs
  four changes: its `.appiconset`, its `AppIconPreview-*` picture, its name in
  `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES` (`project.yml`) and in the `actool` call of
  `xtask mobile`, and a case in `AppIconChoice`. A set that is not named there is not in the
  app, and choosing it fails.
- Apple silicon only: there is no x86_64 simulator slice.

**Without Xcode.** `xtask mobile` is the scripted check that CI and agents use:

```bash
source ~/.cargo/env
export DEVELOPER_DIR="$(xcode-select -p)" CARGO_INCREMENTAL=0
cargo run -p xtask -- mobile          # bindings, Check, Swift 6 type-check against the iOS SDK
cargo run -p xtask -- mobile --ios    # also links target/mobile/UtopiaMobile.app for the simulator
cargo run -p xtask -- seed-phone target/phone/g.utopia   # the scratch graph the ACs name
```

- `xtask mobile --ios` compiles every `.swift` file in `UtopiaMobile/` with `swiftc`, links
  `libutopia_ffi.a`, compiles the asset catalog with `actool` (the app icon) and signs the
  bundle ad hoc. Install it with
  `xcrun simctl install <udid> target/mobile/UtopiaMobile.app`.
- The app opens `Documents/graph.utopia` in its container. To use a seeded graph, copy it
  there (`xcrun simctl get_app_container <udid> app.utopia.mobile data`) while the app is
  not running. `UTOPIA_MOBILE_GRAPH`, `UTOPIA_MOBILE_CONFIG` and `UTOPIA_TODAY` override the
  graph, the draft folder and the day (in Xcode: Edit Scheme → Run → Environment).
- The draft is `Library/Application Support/Utopia/draft.json`. Delete it for a clean run.
- `make check` at the repo root does not build Swift. For a Swift change, `make sim` (or
  `xtask mobile --ios`) is the check.
- Disk is tight. A worktree's `target/debug` grows to more than 10 GB; delete it when it
  does (root `AGENTS.md`).

## Working in Bitrig

The owner also opens `mobile/ios` as a project in the Bitrig app. Bitrig builds
`UtopiaMobile.xcodeproj` with its own build system and shows the app in its built-in iPhone
simulator, the user's preview. When an agent runs inside Bitrig:

- Build and show a change with `bitrig preview -platform iOS`, run from `mobile/ios`. Use
  `bitrig build -destination 'generic/platform=iOS Simulator'` only to check that the code
  compiles. In Bitrig, use these, not `make sim` or `xcodebuild`: builds that go around
  `bitrig` miss its shared build cache and do not show in Bitrig. Bitrig does not rebuild the
  preview when the code changes, so run `bitrig preview` when you finish a change to the app.
- The one scheme is `UtopiaMobile` (`bitrig build -list`). `bitrig run -list` names the
  destinations: `builtin/iphone` is the user's preview.
- Bitrig reads the generated project, which is not in git. Run `make project` before the
  first build in a new clone or worktree, and again after you add a `.swift` file or change
  `project.yml`. Change the project only in `project.yml`: do not use `xcrun xcodeproj` or
  edit `project.pbxproj`, because the next `make project` writes over it.
- The "Build Rust core" phase runs in a Bitrig build too, with the same rules as above. The
  first build compiles `utopia-ffi` and takes some minutes; run it in the background.
- The built-in simulator is not one of Xcode's simulators. Drive and capture it with Bitrig's
  simulator tools. The T3 device tools and `simctl` (next section) work on Xcode's
  simulators, such as the iPhone 18 Pro.
- Bitrig does not change the definition of done. `make check` at the repo root is still the
  check for Rust, and `xtask mobile` is still the check that CI runs for Swift.

## Look at it on the simulator

- Use the T3 device tools (`device_list`, `device_open`, `device_screenshot`) and the
  `agent-device` command that `device_open` returns, for every launch, tap, text entry and
  screenshot. Use `simctl` only to install, find the container and read logs.
- Without the T3 tools, `axe` (and XcodeBuildMCP's `ui-automation`) can tap, type, swipe and
  read the accessibility tree, but on Xcode 27.2 it looks for `SimulatorKit.framework` in
  `Contents/Developer/Library/PrivateFrameworks`, and Xcode 27 keeps it in
  `Contents/SharedFrameworks`. Give it a `DEVELOPER_DIR` in a scratch folder: a
  `Contents/Developer` of symbolic links to the real one, plus links to `Info.plist`,
  `version.plist` and that framework. Typing through `axe` is a hardware keyboard, and with
  no Simulator app the software keyboard does not show, so keyboard movement cannot be seen
  in a screenshot.
- Simulators here: **iPhone 18 Pro** (iOS 27.2) is the reference phone. **iPhone Duo** puts
  the status bar and the toolbar buttons in a column at its side, so do not judge the layout
  from it.
- An `agent-device` session holds a simulator until it is closed. Do not take over or close
  a session that another agent opened; use another simulator or wait.
- Do the four steps of the root "Verifying a change": check, seed, drive, and read every
  PNG. Save shots downscaled (`sips -Z 1200`) under `docs/verification/<branch>/`.

## Rules for the app

1. **The core decides what is a link (C1).** No Swift code parses `[[`, `#`, `((` or titles.
   Title suggestions, stored link text and the display parts of a block come from
   `utopia-ffi`.
2. **Every write is a core call (C2).** The outline editor sends a page before and after an
   edit to `editor_apply`, which makes the commands (ADR 0022). A date link on a to-do is
   its start date; a deadline is a `due:: YYYY-MM-DD` child block.
3. **Tokens only (§4.7).** A view names a `Tokens` colour; no raw colour, no shadow.
   Sizes follow Dynamic Type (`@ScaledMetric` or text styles). Touch targets are 44 × 44 pt
   or larger (G5).
4. **Native chrome.** Each screen is in a `NavigationStack` with a `.navigationTitle` and
   `.toolbarTitleDisplayMode(.inlineLarge)`. Its actions are toolbar items: sync status, Find and
   Settings in `.topBarTrailing`; Close (`Button(role: .close)`) in `.cancellationAction`; confirm
   (`Button(role: .confirm)` or a named button) in `.confirmationAction`. Search uses
   `.searchable`. Do not draw a custom header, back button or close button. The one custom
   bar is the action bar inside the compose box, because K8 puts it there.
5. **Local state stays local (C7).** The draft, recents and scroll position never sync.
   Secrets go only to the Keychain (C6).
6. **VoiceOver.** Each control has a spoken label from §4.5.
7. **Previews.** Every view file ends with `#Preview`s inside `#if DEBUG`, one for each state
   that matters (empty, error, picker open, dark). They use `AppModel.preview(...)` and
   `PreviewData`; a preview model never opens a graph or calls the relay. A new view adds
   its previews, and new mock data goes into `PreviewData.swift`.

## Skills

Read these before you write Swift:

- `swiftui-whats-new-27` — iOS 27 SwiftUI APIs. `@State` is a macro in SDK 27: read its
  references before you fix a `@State` init error.
- `swiftui-pro`, `swiftui-specialist` — SwiftUI review and patterns.
- `swift-concurrency-pro` — Swift 6 concurrency.
- `write-swift`, `mobile-native` (in `.agents/skills/`) — this repo's Swift and mobile rules.
- `xcodebuildmcp-cli` — build and run on the simulator.

## Known limits

- The app has run on the simulator only, not on an iPhone.
- Widgets and the Control Center and Action button control (IO-2) are not built.
- Sync has run from the simulator with a local `utopia-syncd`, without encryption. The
  encrypted path is covered by `crates/utopia-ffi/tests/verified_sync.rs`. No round has run
  from an iPhone or with a hosted relay.
- The link panel offers the pages of the graph. A page that is named only in an unsent
  Braindump draft is not in the list.
- The Mac's Tasks view reads the earliest date link as the due date (TK-5), so it can call a
  to-do overdue when the phone shows only a start date.
- Open review findings for the first build (Send and typing at the same time, a kill during
  Send, the first Send in two commits, link ranges after edits, and others) are listed in
  the pull request that added the app.
- Editing text before or after a link moves its stored range with the single edit the
  text view reports (`rebase_links`; when none is reported the core's `edit_between`
  computes one on whole Unicode scalars, so it never splits a surrogate pair, and for a
  pure insertion or deletion picks an equivalent position outside an accepted link, date
  or typed, when one exists). A chip or picker title link is dropped when an edit touches
  its words and shifted otherwise. A replacement inside or across a date chip's words
  keeps the date while the resulting words still match the stored words in any letter
  case, including replacing the whole phrase; replacing them with other words drops it. A
  typed `[[Title]]` link follows an edit inside its words and is written verbatim again;
  a typed relative-date link becomes a typed page link when edited that way; an edit that
  covers a typed link or crosses either edge drops it. A picker insert rebases the older
  links before it appends the new one.
- A date link whose graph date format is ambiguous (`MM/dd/yyyy`) is displayed with the
  formatted title but sent as the ISO date, because the formatted title does not resolve
  back to the chosen day.
