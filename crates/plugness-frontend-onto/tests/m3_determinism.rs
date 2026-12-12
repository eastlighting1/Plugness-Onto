use serde_json::Value;
use std::collections::BTreeMap;

fn compile(text: &str) -> Value {
    let mut graph =
        onto_graph::parse(text.as_bytes(), "same.ttl", "https://example.org/demo").unwrap();
    onto_graph::validate_blank_nodes(&graph).unwrap();
    graph.merge(onto_infer::builtin_graph(false));
    graph.merge(onto_shacl::builtin_graph());
    let result = plugness_frontend_onto::compile::graph(
        &graph,
        &BTreeMap::from([(
            "same.ttl".into(),
            plugness_ir::canonical::sha256_hex(text.as_bytes()),
        )]),
        &"a".repeat(64),
        None,
        None,
        &[],
    );
    assert!(!result["ir"].is_null(), "{result}");
    result["ir"].clone()
}

#[test]
fn prefix_statement_order_blank_labels_comments_and_crlf_preserve_snapshot() {
    let prefixes = "@prefix ex: <https://example.org/demo#> .\n@prefix plg: <https://plugness.dev/onto/core#> .\n";
    let statements = [
        "ex:demo a plg:Project ; plg:hasDomain ex:default ; plg:hasClass ex:standard .",
        "ex:default a plg:Domain ; plg:domainPath \".\" .",
        "ex:standard a plg:Class ; plg:model \"m\" ; plg:maxTurns 20 .",
        "ex:policy a plg:Policy ; plg:rulesOrdered ( ex:rule ) .",
        "ex:rule a plg:Rule ; plg:ruleId \"read\" ; plg:appliesTo ex:Read ; plg:decide plg:Allow ; plg:match _:condition .",
        "ex:Read a plg:Tool ; plg:toolName \"Read\" .",
        "_:condition plg:path _:matcher .",
        "_:matcher plg:within \"workcell\" .",
    ];
    let original = format!("{prefixes}{}\n", statements.join("\n"));
    let expected = compile(&original);
    assert_eq!(
        expected,
        compile(&original),
        "equal inputs must keep origins and bytes stable"
    );
    let expected_id = plugness_ir::snapshot::candidate(&expected).unwrap().id;
    for rotation in 0..statements.len() {
        let mut lines = statements.to_vec();
        lines.rotate_left(rotation);
        if rotation % 2 == 1 {
            lines.reverse();
        }
        let text = format!("{prefixes}# reordered graph\n{}\n", lines.join("\n"))
            .replace("ex:", "example:")
            .replace("plg:", "vocab:")
            .replace("_:condition", "_:z99")
            .replace("_:matcher", "_:a00")
            .replace('\n', "\r\n");
        assert_eq!(
            plugness_ir::snapshot::candidate(&compile(&text))
                .unwrap()
                .id,
            expected_id
        );
    }
}
