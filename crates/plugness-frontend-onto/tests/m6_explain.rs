use serde_json::Value;
use std::{
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "plugness-m6-explain-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("plugness.onto.ttl"),r#"@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/m6#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .
ex:project a plg:Project;plg:use (<plugness:pack/starter@1>);owl:imports <https://plugness.dev/onto/plg-tools> .
ex:worker a plg:Blueprint;plg:instructions "work";plg:uses plg:Read;plg:policies (ex:policy);plg:requiresFence plg:L1 .
plg:ReadTool plg:toolRequiresFence plg:L2 .
ex:policy a plg:Policy;plg:rulesOrdered (ex:class ex:individual) .
ex:class a plg:Rule;plg:appliesTo plg:ReadTool;plg:decide plg:Deny .
ex:individual a plg:Rule;plg:appliesTo plg:Read;plg:decide plg:Ask .
"#).unwrap();
        Self(path)
    }
    fn explain(&self, target: &str) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"))
            .args(["explain", target, "--json", "--root"])
            .arg(&self.0)
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn rows(output: std::process::Output) -> Vec<Value> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}
#[test]
fn real_compile_explain_expands_ordered_class_and_reports_concrete_key() {
    let f = Fixture::new();
    let loaded = plugness_frontend_onto::loader::load(&f.0).unwrap();
    let result = plugness_frontend_onto::compile::graph(
        &loaded.graph,
        &loaded.inputs,
        &"a".repeat(64),
        None,
        None,
        &[],
    );
    assert!(!result["ir"].is_null(), "{}", result["diagnostics"]);
    let policy = result["ir"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "Policy" && r["name"] == "policy")
        .unwrap();
    assert_eq!(policy["spec"]["rules"][0]["tool"], "Read");
    assert_eq!(policy["spec"]["rules"][0]["decide"], "deny");
    assert_eq!(policy["spec"]["rules"][1]["decide"], "ask");
    let records = rows(f.explain("Policy/policy:rules[0].decide"));
    assert!(
        records
            .iter()
            .any(|r| r["orderingKey"][4] == "Read" && r["orderingKey"][2] == 1)
    );
}
#[test]
fn real_explain_reports_r15_chain_and_schema_set_selector() {
    let f = Fixture::new();
    let records = rows(f.explain("Blueprint/worker:requires.fence"));
    for rule in ["R15", "R10", "R1"] {
        assert!(
            records.iter().any(|r| r["rule"] == rule),
            "missing {rule}: {records:?}"
        );
    }
    let records = rows(f.explain("Project/project:domains[default].id"));
    assert!(records.iter().any(|r| r.get("origin").is_some()));
    let output = f.explain("Project/project:domains[0].id");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("PLG-3104"));
}
