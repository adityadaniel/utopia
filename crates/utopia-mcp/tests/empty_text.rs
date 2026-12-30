mod support;

use serde_json::{json, Value};
use support::{initialize, text_of, tool_call, Graph};
use utopia_api::access::Level;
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

fn root_text(graph: &Graph) -> String {
    let mut store = graph.open();
    let page = store.find_page("Project X").unwrap().expect("the page");
    let st = store.page_state(&page).unwrap();
    st.block(&utopia_core::BlockId(graph.root.clone()))
        .expect("the root block")
        .text
        .clone()
}

#[test]
fn mc_10_update_block_with_an_empty_text_empties_the_block() {
    let graph = Graph::new();
    let (text, is_error) = call(
        &graph,
        Level::Write,
        "update_block",
        json!({"id": graph.root, "text": "", "if_rev": "0000000000"}),
    );
    assert!(is_error, "a stale if_rev writes nothing: {text}");
    assert_eq!(root_text(&graph), "Plan the launch");

    let (text, is_error) = call(
        &graph,
        Level::Write,
        "update_block",
        json!({"id": graph.root, "text": "",
               "if_rev": utopia_api::block_rev("Plan the launch")}),
    );
    assert!(!is_error, "{text}");
    assert_eq!(root_text(&graph), "");

    let (text, is_error) = call(
        &graph,
        Level::Write,
        "update_block",
        json!({"id": graph.root, "text": "- {id:01J8Z3K9V2}",
               "if_rev": utopia_api::block_rev("")}),
    );
    assert!(
        !is_error,
        "a copied empty line empties the block too: {text}"
    );
    assert_eq!(root_text(&graph), "");
    assert!(graph.open().doctor().unwrap().is_ok());
}
