use std::sync::Arc;

use utopia_ffi::{FfiError, Graph, OutlineLine, PageView};

fn line(text: &str, depth: u32, todo: bool) -> OutlineLine {
    OutlineLine {
        text: text.into(),
        depth,
        todo,
    }
}

fn graph(dir: &tempfile::TempDir) -> Arc<Graph> {
    let g = Graph::open(dir.path().join("z.utopia").to_string_lossy().into(), None).unwrap();
    g.set_today(Some("2026-12-08".into())).unwrap();
    g
}

fn shape(page: &PageView) -> Vec<(u32, String, String)> {
    page.blocks
        .iter()
        .map(|b| (b.depth, b.plain.clone(), b.kind.clone()))
        .collect()
}

#[test]
fn ac_11_2_lines_go_in_as_the_last_children_of_the_block() {
    let dir = tempfile::tempdir().unwrap();
    let g = graph(&dir);
    let day = g
        .append_outline(vec![
            line("Plan the trip", 0, false),
            line("Book the train", 1, false),
            line("Read on the way", 0, false),
        ])
        .unwrap();
    let trip = day.blocks[0].id.clone();
    let after = g
        .append_children(
            trip.clone(),
            vec![
                line("Ask [[Dana]] about hotels", 0, false),
                line("Pack the charger", 1, true),
            ],
        )
        .unwrap();
    assert_eq!(after.id, day.id);
    assert_eq!(
        shape(&after),
        vec![
            (0, "Plan the trip".into(), "bullet".into()),
            (1, "Book the train".into(), "bullet".into()),
            (1, "Ask Dana about hotels".into(), "bullet".into()),
            (2, "Pack the charger".into(), "todo".into()),
            (0, "Read on the way".into(), "bullet".into()),
        ]
    );
    let dana = g
        .find_page("Dana".into())
        .unwrap()
        .expect("the link made its page");
    assert_eq!(g.backlinks(dana.id).unwrap().len(), 1);
}

#[test]
fn ac_11_2_a_child_block_takes_children_too() {
    let dir = tempfile::tempdir().unwrap();
    let g = graph(&dir);
    let day = g
        .append_outline(vec![line("Trip", 0, false), line("Train", 1, false)])
        .unwrap();
    let train = day.blocks[1].id.clone();
    let after = g
        .append_children(train, vec![line("Seat 42", 0, false)])
        .unwrap();
    assert_eq!(
        shape(&after).last().cloned(),
        Some((2, "Seat 42".into(), "bullet".into()))
    );
}

#[test]
fn ac_11_4_a_missing_block_or_an_empty_draft_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let g = graph(&dir);
    let day = g.append_outline(vec![line("Trip", 0, false)]).unwrap();
    assert!(matches!(
        g.append_children("no-such-block".into(), vec![line("x", 0, false)]),
        Err(FfiError::NotFound { .. })
    ));
    assert!(matches!(
        g.append_children(day.blocks[0].id.clone(), vec![line("  ", 0, false)]),
        Err(FfiError::Invalid { .. })
    ));
    assert_eq!(g.today().unwrap().blocks.len(), 1);
}

#[test]
fn ac_11_4_the_depth_limit_counts_from_the_block() {
    let dir = tempfile::tempdir().unwrap();
    let g = graph(&dir);
    let lines: Vec<OutlineLine> = (0..12).map(|d| line("deep", d, false)).collect();
    let day = g.append_outline(lines).unwrap();
    let deepest = day.blocks.last().unwrap().id.clone();
    assert!(g
        .append_children(deepest, vec![line("one more", 0, false)])
        .is_err());
    assert_eq!(g.today().unwrap().blocks.len(), 12);
}
