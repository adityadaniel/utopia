//! The real Utopia sync client against the Cloudflare Worker relay (PRD §12.8,
//! `relay-cloudflare/`): the relay contract of `tests/contract/mod.rs`, the same scenarios
//! `tests/http.rs` runs against `utopia-syncd`, so the Worker is proven by the app's own
//! transport rather than by the TypeScript tests that mirror it. `tests/differential.rs`
//! compares the two relays' raw HTTP answers.
//!
//! `relay-cloudflare/scripts/test-against-rust-client.sh` (`make relay-check`) starts
//! `wrangler dev --local`, sets the environment `tests/contract/targets.rs` describes and
//! runs these tests with `--ignored`. A plain `cargo test` reports them as ignored.

mod contract;

contract::contract_suite!(
    contract::targets::worker,
    #[ignore = "needs the Cloudflare Worker: make relay-check (relay-cloudflare/scripts/test-against-rust-client.sh)"]
);
