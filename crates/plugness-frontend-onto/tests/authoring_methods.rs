//! WBS5.1/5.2/5.10 actual FEP authoring methods, independent semantic controls.
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "onto-authoring-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn call(root: &Path, method: &str, params: Value) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"))
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(stdin,"{}",json!({"jsonrpc":"2.0","id":1,"method":"handshake","params":{"protocol":1,"irVersions":[plugness_types::IR_VERSION],"core":{"name":"plugness","version":"0.1.0"}}})).unwrap();
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":2,"method":method,"params":params})
    )
    .unwrap();
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rows: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    for method in ["schema", "fmt", "migrate", "packs.eject"] {
        assert!(
            rows[0]["result"]["capabilities"]
                .as_array()
                .unwrap()
                .contains(&json!(method))
        );
    }
    rows[1].clone()
}
fn project(f: &Fixture, uses: &str) {
    fs::write(f.0.join("plugness.onto.ttl"),format!("@prefix p: <https://plugness.dev/onto/core#> . @prefix ex: <https://example.org/app#> . ex:app a p:Project ; p:use ( <plugness:pack/starter@1> ) . ex:worker a p:Blueprint ; p:use ( {uses} ) ; p:instructions \"Read only.\" .\n")).unwrap();
}
fn compile(f: &Fixture) -> Value {
    let reply = call(&f.0, "compile", json!({"root":f.0}));
    assert!(!reply["result"]["ir"].is_null(), "{reply}");
    reply["result"]["ir"].clone()
}
fn clean_annotations(node: &mut Value, properties: &mut usize) {
    match node {
        Value::Object(map) => {
            if let Some(fields) = map
                .get("properties")
                .filter(|_| map.get("type").is_none_or(|v| v.is_string()))
                .and_then(Value::as_object)
            {
                for field in fields.values() {
                    assert!(
                        field.get("x-plugness-onto-term").is_some(),
                        "unannotated {field}"
                    );
                    assert!(field.get("x-plugness-irPath").is_some());
                    *properties += 1;
                }
            }
            map.remove("x-plugness-onto-term");
            map.remove("x-plugness-irPath");
            map.remove("x-plugness-component");
            for child in map.values_mut() {
                clean_annotations(child, properties);
            }
            if map.len() == 1
                && map
                    .get("allOf")
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.len() == 1 && a[0].is_boolean())
            {
                *node = map["allOf"][0].clone();
            }
        }
        Value::Array(a) => {
            for child in a {
                clean_annotations(child, properties);
            }
        }
        _ => {}
    }
}
#[test]
fn schema_has_fifteen_annotated_core_schemas_without_validation_changes() {
    let f = Fixture::new();
    let reply = call(&f.0, "schema", json!({}));
    let schemas = reply["result"]["schemas"].as_array().unwrap();
    assert_eq!(schemas.len(), 15);
    let mut properties = 0;
    for entry in schemas {
        let kind = entry["kind"].as_str().unwrap();
        assert_eq!(
            entry["file"],
            format!("{}.schema.json", kind.to_ascii_lowercase())
        );
        let mut actual = entry["schema"].clone();
        clean_annotations(&mut actual, &mut properties);
        assert_eq!(actual, plugness_ir::schema::schema_document(kind).unwrap());
    }
    assert!(properties > 250);
}
#[test]
fn fmt_is_read_only_idempotent_comment_preserving_and_root_contained() {
    let f = Fixture::new();
    project(&f, "<plugness:pack/readonly@1>");
    let path = f.0.join("plugness.onto.ttl");
    let original = fs::read(&path).unwrap();
    let before = compile(&f);
    let formatted = call(&f.0, "fmt", json!({"files":[]}));
    assert!(formatted["error"].is_null(), "{formatted}");
    assert_eq!(fs::read(&path).unwrap(), original);
    let changes = formatted["result"]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["changed"], true);
    fs::write(&path, changes[0]["content"].as_str().unwrap()).unwrap();
    let after = compile(&f);
    assert_eq!(
        plugness_ir::snapshot::candidate(&before).unwrap().id,
        plugness_ir::snapshot::candidate(&after).unwrap().id
    );
    assert_eq!(
        call(&f.0, "fmt", json!({"files":["plugness.onto.ttl"]}))["result"]["changes"][0]["changed"],
        false
    );
    let escaped = call(&f.0, "fmt", json!({"files":["../outside.ttl"]}));
    assert!(
        escaped["result"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["severity"] == "error")
    );
}
#[test]
fn current_version_migration_is_empty_and_unknown_target_rejected() {
    let f = Fixture::new();
    assert_eq!(
        call(
            &f.0,
            "migrate",
            json!({"files":[],"targetVersion":"plugness/v1alpha1"})
        )["result"],
        json!({"plan":[],"diagnostics":[]})
    );
    assert_eq!(
        call(&f.0, "migrate", json!({"files":[],"targetVersion":"9"}))["error"]["data"]["reason"],
        "unknown_target"
    );
}
#[test]
fn ejected_fragment_and_standalone_policy_replace_pack_without_meaning_change() {
    let f = Fixture::new();
    project(&f, "<plugness:pack/readonly@1>");
    let before = compile(&f);
    let original = fs::read(f.0.join("plugness.onto.ttl")).unwrap();
    let response = call(&f.0, "packs.eject", json!({"name":"readonly","version":1}));
    assert!(response["error"].is_null(), "{response}");
    assert_eq!(fs::read(f.0.join("plugness.onto.ttl")).unwrap(), original);
    for file in response["result"]["files"].as_array().unwrap() {
        let path = f.0.join(file["path"].as_str().unwrap());
        assert!(!path.exists());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let content = file["content"].as_str().unwrap();
        assert!(content.matches("# from: plugness:pack/readonly@1").count() >= 2);
        assert!(content.contains("https://example.org/app#readonly-fragment-Blueprint"));
        fs::write(path, content).unwrap();
    }
    project(&f, "<https://example.org/app#readonly-fragment-Blueprint>");
    let after = compile(&f);
    assert_eq!(
        plugness_ir::snapshot::candidate(&before).unwrap().id,
        plugness_ir::snapshot::candidate(&after).unwrap().id
    );
    assert_eq!(
        call(&f.0, "packs.eject", json!({"name":"nonexistent"}))["error"]["data"]["reason"],
        "unknown_pack"
    );
}
#[test]
fn compile_rejects_deactivation_of_shipped_structural_shape() {
    let f = Fixture::new();
    project(&f, "<plugness:pack/readonly@1>");
    let path = f.0.join("plugness.onto.ttl");
    let mut text = fs::read_to_string(&path).unwrap();
    text.push_str("<https://plugness.dev/onto/shapes#Blueprint> <http://www.w3.org/ns/shacl#deactivated> true .\n");
    fs::write(path, text).unwrap();
    let result = call(&f.0, "compile", json!({"root":f.0}));
    assert!(result["result"]["ir"].is_null());
    assert!(
        result["result"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "PLG-3201")
    );
}

#[test]
fn ejection_materializes_transitive_pack_dependencies() {
    for name in [
        "readonly",
        "code-worker",
        "reviewer",
        "net-closed",
        "shield-basic",
    ] {
        let f = Fixture::new();
        project(&f, &format!("<plugness:pack/{name}@1>"));
        let before = compile(&f);
        let response = call(&f.0, "packs.eject", json!({"name":name}));
        assert!(response["error"].is_null(), "{name}: {response}");
        for file in response["result"]["files"].as_array().unwrap() {
            let path = f.0.join(file["path"].as_str().unwrap());
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file["content"].as_str().unwrap()).unwrap();
        }
        project(
            &f,
            &if name == "shield-basic" {
                String::new()
            } else {
                format!("<https://example.org/app#{name}-fragment-Blueprint>")
            },
        );
        let after = compile(&f);
        assert_eq!(
            plugness_ir::snapshot::candidate(&before).unwrap().id,
            plugness_ir::snapshot::candidate(&after).unwrap().id,
            "{name}"
        );
    }
}
