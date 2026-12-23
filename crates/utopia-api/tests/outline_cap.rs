use std::time::Instant;

use utopia_api::{handle, Op};
use utopia_store::Store;

#[test]
#[ignore = "a measurement: cargo test --release -p utopia-api --test outline_cap -- --ignored --nocapture"]
fn mc_8_measure_append_outline_on_the_app_thread() {
    for n in [2_000usize, 5_000, 10_000, 50_000] {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().join("g.utopia")).unwrap();
        s.set_debounced(true).unwrap();
        s.create_page("Big").unwrap();
        let markdown: String = (0..n)
            .map(|i| {
                format!(
                    "{}- line {i} with [[Ana]] and some words\n",
                    "  ".repeat(i % 4)
                )
            })
            .collect();
        let start = Instant::now();
        handle(
            &mut s,
            Op::AppendOutline {
                title: "Big".into(),
                markdown,
                parent: None,
                create: false,
            },
        )
        .unwrap();
        let ms = start.elapsed().as_millis();
        println!("append_outline {n} blocks: {ms} ms on the calling thread");
    }
}
