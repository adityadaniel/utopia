mod support;

use serde_json::{json, Value};
use support::{initialize, text_of, tool_call, Graph};
use utopia_api::access::Level;
use utopia_core::{BlockId, BlockKind, Command};
use utopia_mcp::Options;

fn call(graph: &Graph, level: Level, name: &str, args: Value) -> (String, bool) {
    graph.set_access(level, true);
    let reply = support::run(
        vec![initialize(1, "2025-11-25"), tool_call(2, name, args)],
        graph.backend(),
        Options::new(),
    );
    text_of(&reply[1])
}

fn seed_kinds(graph: &Graph) {
    let mut store = graph.open();
    let page = store.create_page("Kinds").unwrap();
    let rows: [(usize, &str, BlockKind, bool); 10] = [
        (0, "plain bullet", BlockKind::Bullet, false),
        (0, "open task", BlockKind::Todo, false),
        (1, "done task", BlockKind::Todo, true),
        (0, "Title", BlockKind::Heading(1), false),
        (1, "Section", BlockKind::Heading(2), false),
        (2, "Part", BlockKind::Heading(3), false),
        (0, "a quoted line", BlockKind::Quote, false),
        (0, "first step", BlockKind::Numbered, false),
        (
            0,
            "rust\nfn main() {\n    println!(\"hi\");\n}",
            BlockKind::Code,
            false,
        ),
        (1, "under the code", BlockKind::Bullet, false),
    ];
    let mut path: Vec<BlockId> = Vec::new();
    for (depth, text, kind, checked) in rows {
        path.truncate(depth);
        let id = BlockId::new();
        let parent = path.last().cloned();
        let after = store
            .page_state(&page)
            .unwrap()
            .last_child(parent.as_ref(), false);
        let mut cmds = vec![Command::InsertBlock {
            id: id.clone(),
            parent,
            after,
            text: text.into(),
            kind,
        }];
        if checked {
            cmds.push(Command::SetBlockKind {
                id: id.clone(),
                kind,
                checked,
            });
        }
        store.execute(&page, cmds, Default::default()).unwrap();
        path.push(id);
    }
    store.sync_index().unwrap();
}

fn kinds(graph: &Graph, title: &str) -> Vec<(String, BlockKind, bool, usize)> {
    let mut store = graph.open();
    let page = store.find_page(title).unwrap().expect("the page");
    let st = store.page_state(&page).unwrap().clone();
    st.live_preorder()
        .into_iter()
        .map(|(id, depth)| {
            let b = st.block(&id).unwrap();
            (b.text.clone(), b.kind, b.checked, depth)
        })
        .collect()
}

#[test]
fn mc_8_append_blocks_keeps_the_kinds_read_page_writes() {
    let graph = Graph::new();
    seed_kinds(&graph);
    let (outline, is_error) = call(&graph, Level::Read, "read_page", json!({"page": "Kinds"}));
    assert!(!is_error, "{outline}");
    let (text, is_error) = call(
        &graph,
        Level::Write,
        "append_blocks",
        json!({"page": "Kinds copy", "markdown": outline, "create": true}),
    );
    assert!(!is_error, "{text}");
    let (copy, is_error) = call(
        &graph,
        Level::Read,
        "read_page",
        json!({"page": "Kinds copy"}),
    );
    assert!(!is_error, "{copy}");
    let body = |s: &str| {
        utopia_api::strip_id_markers(s)
            .lines()
            .filter(|l| l.starts_with(' ') || l.starts_with('-'))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(body(&copy), body(&outline), "read_page reads the same");
    assert_eq!(kinds(&graph, "Kinds copy"), kinds(&graph, "Kinds"));
    let mut store = graph.open();
    assert!(store.doctor().expect("doctor runs").is_ok());
}
