# Everyday tasks for working on and dogfooding Utopia. `make` lists them.

SHELL := /bin/bash
# rustup's cargo, even when ~/.cargo/bin is not on PATH (make runs simple recipes
# without a shell, so exporting PATH is not enough).
CARGO ?= $(shell command -v cargo 2>/dev/null || echo $(HOME)/.cargo/bin/cargo)
# Ask xcode-select where Xcode is: a version bump renames the bundle.
export DEVELOPER_DIR ?= $(shell xcode-select -p 2>/dev/null)
# Disk is tight here: incremental caches grow fast with GPUI (see AGENTS.md).
export CARGO_INCREMENTAL ?= 0

VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH := $(shell uname -m)
APP := target/Utopia.app
ZIP := target/Utopia-$(VERSION)-$(ARCH).zip
NOTARY_ZIP := target/Utopia-notarize.zip
NOTARY_LOG := target/notarize.log
INSTALL_DIR ?= /Applications
PREFIX ?= $(HOME)/.local
SCRATCH ?= $(CURDIR)/target/scratch
DEMO ?= $(CURDIR)/target/demo
# The identity `make app` signs with. Keychain "Always Allow" is stored against the app's
# designated requirement: an ad-hoc signature makes that the binary's hash, so every rebuild
# asks for the login password again. A certificate keeps the requirement the same across
# rebuilds. The default is the first Apple Development identity in the keychain; with none,
# or with `SIGN_IDENTITY=-`, the bundle is signed ad hoc.
SIGN_IDENTITY ?= $(shell security find-identity -v -p codesigning 2>/dev/null | awk '/Developer ID Application/ {print $$2; exit}' || security find-identity -v -p codesigning 2>/dev/null | awk '/Apple Development/ {print $$2; exit}')

.DEFAULT_GOAL := help
.PHONY: help run dev demo check build test clippy fmt fmt-check comments bench relay-check sync-fuzz app jig notarize zip zip-only install install-ut doctor clean-debug

help: ## List the targets
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "} {printf "  %-12s %s\n", $$1, $$2}'

run: ## Run the app (debug build) on your usual graph
	$(CARGO) run -p utopia-app

dev: ## Run the app (debug build) on a throwaway graph in target/scratch
	mkdir -p "$(SCRATCH)"
	UTOPIA_CONFIG_DIR="$(SCRATCH)" $(CARGO) run -p utopia-app -- --graph "$(SCRATCH)/scratch.utopia"

# A new graph each time: the seed dates its daily notes from today. Its own config folder,
# so your own graph and settings are never touched.
demo: ## Seed a new demo graph in target/demo (templates, icons, queries) and open it (release)
	rm -rf "$(DEMO)"
	mkdir -p "$(DEMO)/config"
	$(CARGO) run -q -p xtask -- seed-demo "$(DEMO)/Demo.utopia"
	UTOPIA_CONFIG_DIR="$(DEMO)/config" $(CARGO) run --release -p utopia-app -- --graph "$(DEMO)/Demo.utopia"

check: fmt-check build test clippy ## Everything that must pass before a change is done

build: ## cargo build --workspace
	$(CARGO) build --workspace

test: ## cargo test --workspace, then 20 seeds of the sync convergence sweep
	$(CARGO) test --workspace
	UTOPIA_SYNC_FUZZ_SEEDS=20 $(CARGO) test -p utopia-sync --test convergence -- --ignored

clippy: ## Clippy with warnings as errors
	$(CARGO) clippy --workspace --all-targets -- -D warnings

fmt: ## Format the code
	$(CARGO) fmt --all

fmt-check: ## Fail if the code is not formatted
	$(CARGO) fmt --all -- --check

comments: ## Comment ratchet (ADR 0001); ARGS=--update tightens it, ARGS="--list <path>" lists
	$(CARGO) run -q -p xtask -- comments $(ARGS)

# The same steps, in the same order, as .github/workflows/relay.yml. Needs Node and
# `npm ci` in relay-cloudflare once; runs wrangler dev --local only, never an account.
relay-check: ## Cloudflare relay: tsc, vitest, then the contract and differential tests against wrangler
	cd relay-cloudflare && npx --no-install tsc --noEmit
	cd relay-cloudflare && npm test
	$(CARGO) test -p utopia-syncd
	relay-cloudflare/scripts/test-against-rust-client.sh

# 2,000 seeds of crates/utopia-sync/tests/convergence.rs (make check runs 20, a plain
# cargo test 3 fixed regression seeds). SEEDS=n changes
# the count; a failure names its seed, rerun one with UTOPIA_SYNC_FUZZ_SEED=<seed>.
sync-fuzz: ## Multi-device sync convergence, the long run (about 2 minutes)
	UTOPIA_SYNC_FUZZ_SEEDS=$(or $(SEEDS),2000) $(CARGO) test --release -p utopia-sync --test convergence -- --ignored

bench: ## Performance budgets (release build; opens a window for under a second)
	$(CARGO) build --release -p utopia-app
	$(CARGO) run -p xtask --release -- bench --ui

jig: ## Try window materials and chrome colors in a separate app (docs/chrome-jig.md)
	$(CARGO) run -q -p utopia-ui --example chrome_jig

app: ## Release build of target/Utopia.app, signed with your Apple Development identity (else ad hoc)
	$(CARGO) run -q -p xtask -- bundle
	@set -e; \
	ID="$(or $(SIGN_IDENTITY),-)"; \
	META="entitlements,requirements,flags"; \
	S="$(APP)/Contents/Frameworks/Sparkle.framework"; \
	if [ -d "$$S" ]; then \
	  V="$$S/Versions/B"; \
	  codesign --force --options runtime --timestamp --sign "$$ID" --preserve-metadata="$$META" "$$V/XPCServices/Installer.xpc"; \
	  codesign --force --options runtime --timestamp --sign "$$ID" --preserve-metadata="$$META" "$$V/XPCServices/Downloader.xpc"; \
	  codesign --force --options runtime --timestamp --sign "$$ID" --preserve-metadata="$$META" "$$V/Autoupdate"; \
	  codesign --force --options runtime --timestamp --sign "$$ID" --preserve-metadata="$$META" "$$V/Updater.app"; \
	  codesign --force --options runtime --timestamp --sign "$$ID" --preserve-metadata="$$META" "$$S"; \
	fi; \
	codesign --force --options runtime --timestamp --sign "$$ID" "$(APP)"; \
	codesign --verify --deep --strict "$(APP)"
	@codesign -d -r- "$(APP)" 2>&1 | sed -n 's/^designated => /Signed: /p'

notarize: ## Notarize and staple target/Utopia.app; needs APPLE_ID, APPLE_TEAM_ID and APPLE_APP_PASSWORD
	@set -e; \
	if [ -z "$(APPLE_ID)" ] || [ -z "$(APPLE_TEAM_ID)" ] || [ -z "$(APPLE_APP_PASSWORD)" ]; then \
	  echo "usage: make notarize APPLE_ID=you@example.com APPLE_TEAM_ID=XXXXXXXXXX APPLE_APP_PASSWORD=xxxx-xxxx-xxxx-xxxx"; exit 2; \
	fi; \
	if ! codesign -dvv "$(APP)" 2>&1 | grep -q "Authority=Developer ID Application"; then \
	  echo "notarytool accepts only an app signed with a Developer ID Application certificate; run: SIGN_IDENTITY=\"Developer ID Application: ...\" make app"; exit 1; \
	fi; \
	rm -f "$(NOTARY_ZIP)" "$(NOTARY_LOG)"; \
	ditto -c -k --keepParent "$(APP)" "$(NOTARY_ZIP)"; \
	xcrun notarytool submit "$(NOTARY_ZIP)" --wait \
	  --apple-id "$(APPLE_ID)" --team-id "$(APPLE_TEAM_ID)" --password "$(APPLE_APP_PASSWORD)" \
	  | tee "$(NOTARY_LOG)"; \
	rm -f "$(NOTARY_ZIP)"; \
	if ! grep -q "status: Accepted" "$(NOTARY_LOG)"; then \
	  echo "notarization was not accepted: read the log with xcrun notarytool log <id> --apple-id ... --team-id ... --password ..."; exit 1; \
	fi; \
	xcrun stapler staple "$(APP)"; \
	xcrun stapler validate "$(APP)"

define ZIP_RECIPE
rm -f "$(ZIP)"
ditto -c -k --keepParent "$(APP)" "$(ZIP)"
@echo "$(ZIP)"
endef

zip: app ## target/Utopia-<version>-<arch>.zip, to copy to another Mac
	$(ZIP_RECIPE)

zip-only: ## Zip target/Utopia.app as it is (after make app and make notarize)
	$(ZIP_RECIPE)

install-ut: ## Build the standalone `ut` CLI and copy it to PREFIX/bin (default ~/.local)
	$(CARGO) build --release -p utopia-cli
	install -d "$(PREFIX)/bin"
	install -m 0755 target/release/ut "$(PREFIX)/bin/ut"
	@echo "Installed $(PREFIX)/bin/ut"

install: app ## Copy Utopia.app into INSTALL_DIR (default /Applications)
	rm -rf "$(INSTALL_DIR)/Utopia.app"
	ditto "$(APP)" "$(INSTALL_DIR)/Utopia.app"
	@echo "Installed $(INSTALL_DIR)/Utopia.app (opening it registers utopia:// links)"

doctor: ## Check a graph's invariants: make doctor GRAPH=path/to/graph.utopia
	@test -n "$(GRAPH)" || { echo "usage: make doctor GRAPH=path/to/graph.utopia"; exit 2; }
	$(CARGO) run -q -p utopia-app -- doctor "$(GRAPH)"

clean-debug: ## Delete target/debug when it grows too big (the next build starts over)
	rm -rf target/debug
