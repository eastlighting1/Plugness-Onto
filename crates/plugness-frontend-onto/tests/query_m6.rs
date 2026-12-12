use serde_json::{Value, json};
use std::{
    io::Write,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "m6-query-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&p).unwrap();
        let value =
            plugness_frontend_onto::profiles::preset("starter", &p.to_string_lossy()).unwrap();
        for file in value["files"].as_array().unwrap() {
            let path = p.join(file["path"].as_str().unwrap());
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, file["content"].as_str().unwrap()).unwrap();
        }
        Self(p.canonicalize().unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn cli(root: &Fixture, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_plugness-onto"))
        .current_dir(&root.0)
        .arg("query")
        .args(args)
        .output()
        .unwrap()
}
fn rpc(root: &Fixture, method: &str, params: Value) -> Value {
    let mut c = Command::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"))
        .current_dir(&root.0)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = c.stdin.take().unwrap();
    writeln!(input,"{}",json!({"jsonrpc":"2.0","id":1,"method":"handshake","params":{"protocol":1,"irVersions":["plugness.dev/ir/v1alpha1"],"core":{"name":"plugness","version":"0.1.0"}}})).unwrap();
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":2,"method":method,"params":params})
    )
    .unwrap();
    drop(input);
    let o = c.wait_with_output().unwrap();
    let lines: Vec<Value> = String::from_utf8(o.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert!(
        lines[0]["result"]["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "query")
    );
    lines[1].clone()
}
#[test]
fn actual_cli_and_fep_are_read_only_and_have_correct_graph_contract() {
    let f = Fixture::new();
    let before = std::fs::read(f.0.join("plugness.onto.ttl")).unwrap();
    let before_ir =
        plugness_frontend_onto::compile::compile(&f.0, &"0".repeat(64), None, None, &[]);
    let out = cli(
        &f,
        &["--sparql", "SELECT ?b WHERE {?b a plg:Blueprint}", "--json"],
    );
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(!v["data"]["rows"].as_array().unwrap().is_empty());
    let reply = rpc(
        &f,
        "query",
        json!({"sparql":"SELECT ?b WHERE {?b a plg:Blueprint}","limit":1}),
    );
    assert!(reply.get("error").is_none(), "{reply}");
    assert_eq!(reply["result"]["rows"][0]["b"]["type"], "iri");
    assert_eq!(
        before,
        std::fs::read(f.0.join("plugness.onto.ttl")).unwrap()
    );
    let after_ir = plugness_frontend_onto::compile::compile(&f.0, &"0".repeat(64), None, None, &[]);
    assert_eq!(before_ir["ir"]["resources"], after_ir["ir"]["resources"]);
    let forbidden = rpc(
        &f,
        "query",
        json!({"sparql":"INSERT DATA {<urn:a> <urn:b> <urn:c>}"}),
    );
    assert_eq!(forbidden["error"]["data"]["reason"], "sparql_not_read_only");
    let invalid = rpc(&f, "query", json!({"sparql":"ASK{}","limit":0}));
    assert_eq!(invalid["error"]["data"]["reason"], "invalid_limit");
}
#[test]
fn cli_hard_timeout_bounds_values_cross_product() {
    let f = Fixture::new();
    let values = (0..250)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(" ");
    let q = format!(
        "SELECT ?a ?b ?c WHERE {{ VALUES ?a {{{values}}} VALUES ?b {{{values}}} VALUES ?c {{{values}}} }} ORDER BY ?a ?b ?c"
    );
    let start = std::time::Instant::now();
    let out = cli(&f, &["--sparql", &q, "--timeout", "1", "--json"]);
    assert_eq!(
        out.status.code(),
        Some(6),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["diagnostics"][0]["code"], "PLG-5302");
}
#[test]
fn cli_parameters_formats_and_query_list() {
    let f = Fixture::new();
    let listed = cli(&f, &["--list", "--json"]);
    let v: Value = serde_json::from_slice(&listed.stdout).unwrap();
    assert_eq!(v["data"]["queries"].as_array().unwrap().len(), 12);
    for format in ["json", "csv", "tsv", "table"] {
        let out = cli(
            &f,
            &[
                "--sparql",
                "SELECT ?v WHERE {VALUES ?v {\"a\" \"b\"}}",
                "--param",
                "?v=\"b\"",
                "--format",
                format,
            ],
        );
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).unwrap();
        assert!(text.contains('b'));
        if format == "json" {
            let v: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(v["data"]["rows"], json!([["\"b\""]]));
        }
    }
}
#[test]
fn tc166_170_named_fx_acme_projects_run_through_cli_and_source_matches() {
    for (name, _, _) in onto_query::NAMED_QUERIES {
        let root =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../plugness-onto/corpus/queries/{name}"));
        let expected: Value =
            serde_json::from_slice(&std::fs::read(root.join("expected.json")).unwrap()).unwrap();
        for graph in if *name == "effects-by-role" {
            vec!["both"]
        } else {
            vec!["both", "source"]
        } {
            let output = Command::new(env!("CARGO_BIN_EXE_plugness-onto"))
                .args(["query", "--root"])
                .arg(&root)
                .args(["--name", name, "--graph", graph, "--format", "json"])
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{name}/{graph}: {}",
                String::from_utf8_lossy(&output.stdout)
            );
            let result: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(result["data"]["rows"], expected, "{name}/{graph}");
        }
    }
}
#[test]
fn tc154_162_query_stops_on_shapes_but_can_audit_s5b_invariant_failure() {
    let f = Fixture::new();
    let loaded = plugness_frontend_onto::loader::load(&f.0).unwrap();
    let project = loaded
        .graph
        .triples
        .iter()
        .find(|t| {
            t.predicate == format!("{}type", onto_graph::RDF)
                && t.object == onto_graph::Term::iri(format!("{}Project", onto_graph::PLG))
        })
        .unwrap()
        .subject
        .text()
        .to_owned();
    let text = format!(
        "\n<{project}> <{0}enableInvariant> <urn:invariant> . <urn:invariant> a <{0}Invariant>, <http://www.w3.org/ns/shacl#NodeShape>; <http://www.w3.org/ns/shacl#targetClass> <{0}Blueprint>; <http://www.w3.org/ns/shacl#property> [ <http://www.w3.org/ns/shacl#path> <urn:missing>; <http://www.w3.org/ns/shacl#minCount> 1 ] .\n",
        onto_graph::PLG
    );
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(f.0.join("plugness.onto.ttl"))
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
    drop(file);
    let compiled = plugness_frontend_onto::compile::compile(&f.0, &"0".repeat(64), None, None, &[]);
    assert!(
        compiled["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["code"] == "PLG-3203")
    );
    let result = cli(&f, &["--sparql", "ASK {?b a plg:Blueprint}", "--json"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(f.0.join("plugness.onto.ttl"))
        .unwrap();
    file.write_all(
        format!(
            "<https://example.test/broken> a <{}Blueprint> .",
            onto_graph::PLG
        )
        .as_bytes(),
    )
    .unwrap();
    drop(file);
    let result = cli(&f, &["--sparql", "ASK {?b a plg:Blueprint}", "--json"]);
    assert_eq!(result.status.code(), Some(3));
    let v: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["code"] != "PLG-3203")
    );
}
