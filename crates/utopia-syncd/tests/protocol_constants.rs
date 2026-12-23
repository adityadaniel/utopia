use serde_json::Value;

fn shared() -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../relay-cloudflare/protocol-constants.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    serde_json::from_str(&text).expect("protocol-constants.json is JSON")
}

fn number(v: &Value, key: &str) -> u64 {
    v[key]
        .as_u64()
        .unwrap_or_else(|| panic!("protocol-constants.json has no number {key:?}"))
}

#[test]
fn p12_3_both_relays_share_the_protocol_constants() {
    let v = shared();
    assert_eq!(
        number(&v, "protocol_version"),
        u64::from(utopia_proto::PROTOCOL_VERSION)
    );
    assert_eq!(
        number(&v, "max_body_bytes"),
        utopia_syncd::MAX_BODY_BYTES as u64
    );
    assert_eq!(
        number(&v, "default_quota_bytes"),
        utopia_syncd::DEFAULT_QUOTA_BYTES
    );
}
