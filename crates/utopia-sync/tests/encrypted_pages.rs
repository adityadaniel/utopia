use utopia_core::PageId;
use utopia_sync::{
    e2e::{Encrypted, GraphKey},
    relay::{Relay, RelayTransport},
    setup::verified_target::VerifiedTarget,
    PushRequest, Transport, UpdateIn,
};

#[test]
fn ac_12_6_identify_unreadable_update_without_accepting_a_partial_page() {
    let relay = Relay::new();
    let page = PageId::from("daily");
    let device = |pass| {
        Encrypted::new(
            RelayTransport::new(relay.clone(), "g"),
            GraphKey::derive(pass, "g").unwrap(),
            "g",
        )
    };
    let mut laptop = device("shared");
    let mut other = device("different");
    let edit = |seq: i64| PushRequest {
        updates: vec![UpdateIn {
            id: format!("private-client:{seq}"),
            client_seq: seq,
            frontier: String::new(),
            payload: b"private note".to_vec(),
        }],
    };
    laptop.push(&page, edit(1)).unwrap();
    other.push(&page, edit(2)).unwrap();
    laptop.push(&page, edit(3)).unwrap();

    for since in [0, 1] {
        let error = laptop.pull(&page, since).unwrap_err().to_string();
        assert!(error.contains("update 2"), "{error}");
        assert!(!error.contains("private"));
    }
    let mut guarded = VerifiedTarget::new(laptop);
    assert!(guarded.manifest(None).is_err());
    assert!(guarded.unreadable);
    assert!(guarded.push(&page, edit(4)).is_err());
    assert_eq!(relay.log_len("g", "daily"), 3);

    other
        .put_snapshot(&page, 3, b"private snapshot".to_vec())
        .unwrap();
    let error = guarded.pull(&page, 0).unwrap_err().to_string();
    assert!(error.contains("snapshot"), "{error}");
    assert!(!error.contains("private"));
}

#[test]
fn ac_12_6_a_listed_page_without_payloads_cannot_prove_a_key() {
    let root = tempfile::tempdir().unwrap();
    let folder = utopia_sync::folder::FolderTransport::new(root.path(), "device").unwrap();
    std::fs::create_dir(root.path().join("pages/daily")).unwrap();
    let mut guarded = VerifiedTarget::new(Encrypted::new(
        folder,
        GraphKey::derive("shared", "g").unwrap(),
        "g",
    ));
    assert!(guarded.manifest(None).is_err());
    assert!(!guarded.proven());
    assert!(guarded.unreadable);
}
