mod support;

use serde_json::json;
use support::{initialize, request, start, Graph};
use utopia_api::access::Level;
use utopia_mcp::Options;

#[test]
fn p0_12b_a_line_over_16_mib_six_times_the_apps_2_mib_op_body_is_refused_and_serving_goes_on() {
    let graph = Graph::new();
    graph.set_access(Level::Read, true);
    let server = start(graph.backend(), Options::new());
    server.send(initialize(1, "2025-06-18"));
    let huge = format!(
        "{{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\",\"params\":{{\"pad\":\"{}\"}}}}\n",
        "x".repeat(16 << 20)
    );
    server.wire.raw(&huge);
    server.send(request(3, "ping", json!({})));
    let reply = server.out.wait_for(3);
    assert_eq!(reply[1]["id"], serde_json::Value::Null, "{}", reply[1]);
    assert_eq!(reply[1]["error"]["code"], -32600, "{}", reply[1]);
    assert_eq!(reply[2]["id"], 3, "the server still answers: {}", reply[2]);
    assert!(reply[2].get("result").is_some(), "{}", reply[2]);
    server.finish().unwrap();
}
