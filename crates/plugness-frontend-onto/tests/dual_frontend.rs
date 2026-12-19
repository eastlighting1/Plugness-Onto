//! Run after building both shipped frontend executables into the shared target.
use serde_json::{Value, json};
#[path = "../../onto-project/tests/fixtures.rs"]
mod fixtures;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};
fn call(exe: &Path, root: &Path, method: &str, params: Value) -> Value {
    let mut child = Command::new(exe)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    eprintln!(
        "calling {} {method}",
        exe.file_name().unwrap().to_string_lossy()
    );
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).unwrap();
        bytes
    });
    let mut input = child.stdin.take().unwrap();
    writeln!(input,"{}",json!({"jsonrpc":"2.0","id":1,"method":"handshake","params":{"protocol":1,"irVersions":["plugness.dev/ir/v1alpha1"],"core":{"name":"plugness","version":"0.1.0"}}})).unwrap();
    writeln!(
        input,
        "{}",
        json!({"jsonrpc":"2.0","id":2,"method":method,"params":params})
    )
    .unwrap();
    drop(input);
    let start = std::time::Instant::now();
    loop {
        if child.try_wait().unwrap().is_some() {
            break;
        }
        if start.elapsed().as_secs() > 30 {
            let _ = child.kill();
            let _ = child.wait();
            panic!("FEP timed out: {method}");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let bytes = reader.join().unwrap();
    let rows: Vec<Value> = bytes
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .map(|l| serde_json::from_slice(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert!(rows[1].get("error").is_none(), "{method}: {}", rows[1]);
    rows[1]["result"].clone()
}
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir();
        fs::create_dir_all(&base).unwrap();
        let p = base.join(format!(
            "onto-parity-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        Self(p.canonicalize().unwrap())
    }
    fn dir(&self, name: &str) -> PathBuf {
        let p = self.0.join(name);
        fs::create_dir(&p).unwrap();
        p
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        assert!(
            self.0
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("onto-parity-")
        );
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn files(root: &Path, result: &Value) {
    for f in result["files"].as_array().unwrap() {
        let p = root.join(f["path"].as_str().unwrap());
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, f["content"].as_str().unwrap()).unwrap();
    }
}
fn compile(exe: &Path, root: &Path) -> Value {
    let result = call(exe, root, "compile", json!({"root":root}));
    assert!(!result["ir"].is_null(), "{result}");
    result["ir"].clone()
}
#[test]
fn six_presets_real_process_yaml_onto_yaml_preserve_snapshot() {
    let onto = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let yaml = onto.parent().unwrap().join(format!(
        "plugness-frontend-yaml{}",
        std::env::consts::EXE_SUFFIX
    ));
    assert!(
        yaml.is_file(),
        "build plugness-frontend-yaml into the shared target first"
    );
    for preset in [
        "starter",
        "readonly",
        "code-worker",
        "reviewer",
        "net-closed",
        "shield-basic",
    ] {
        let f = Fixture::new();
        let source = f.dir("source");
        let target = f.dir("ontology");
        let returned = f.dir("yaml");
        files(
            &source,
            &call(&yaml, &source, "init", json!({"preset":preset})),
        );
        let first = compile(&yaml, &source);
        let id = plugness_ir::snapshot::candidate(&first).unwrap().id;
        let expanded = call(onto, &source, "export", json!({"ir":first}));
        files(&target, &expanded);
        let middle = compile(onto, &target);
        assert_eq!(
            plugness_ir::snapshot::candidate(&middle).unwrap().id,
            id,
            "{preset} YAML→onto"
        );
        files(
            &returned,
            &call(&yaml, &returned, "export", json!({"ir":middle})),
        );
        let last = compile(&yaml, &returned);
        assert_eq!(
            plugness_ir::snapshot::candidate(&last).unwrap().id,
            id,
            "{preset} onto→YAML"
        );
    }
}
/// A call without a matching rule is denied, so a Blueprint that delegates needs rules for it.
fn delegation_is_allowed(preset: &str, ir: &Value) {
    let resources = ir["resources"].as_array().unwrap();
    for lead in resources.iter().filter(|r| {
        r["kind"] == "Blueprint"
            && r["spec"]["delegate"]
                .as_array()
                .is_some_and(|d| !d.is_empty())
    }) {
        let policies = lead["spec"]["policy"].as_array().unwrap();
        for tool in [
            "plugness_delegate",
            "plugness_collect",
            "plugness_accept",
            "plugness_request_changes",
        ] {
            let allowed = resources.iter().any(|r| {
                r["kind"] == "Policy"
                    && policies.contains(&r["name"])
                    && r["spec"]["rules"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|rule| rule["tool"] == tool && rule["decide"] == "allow")
            });
            assert!(allowed, "{preset}: {} cannot call {tool}", lead["name"]);
        }
    }
}
/// Codex sends a Check schema to the model as a strict output schema: every object must be closed
/// and must require each of its properties, or the provider rejects the turn.
fn check_schemas_are_strict(preset: &str, ir: &Value) {
    fn strict(schema: &Value) -> bool {
        let closed = match schema["properties"].as_object() {
            Some(properties) => {
                let required = schema["required"].as_array();
                schema["additionalProperties"] == false
                    && properties
                        .keys()
                        .all(|key| required.is_some_and(|r| r.iter().any(|v| v == key.as_str())))
                    && properties.values().all(strict)
            }
            None => schema["type"] != "object",
        };
        closed && (schema["items"].is_null() || strict(&schema["items"]))
    }
    for check in ir["resources"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "Check")
    {
        assert!(
            strict(&check["spec"]["schema"]),
            "{preset}: {} is not strict",
            check["name"]
        );
    }
}
#[test]
fn authored_task_presets_compile_to_the_yaml_snapshot() {
    let onto = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let yaml = onto.parent().unwrap().join(format!(
        "plugness-frontend-yaml{}",
        std::env::consts::EXE_SUFFIX
    ));
    for (preset, project) in [
        ("paper-writing", "my-paper"),
        ("paper-writing", "lead"), // also the name of a Blueprint in the preset
        ("market-research", "my-market"),
        ("bug-fix", "my-code"),
        ("data-analysis", "my-data"),
        ("translation", "my-translation"),
        ("customer-support", "my-support"),
    ] {
        let f = Fixture::new();
        let mut ids = Vec::new();
        for (side, exe) in [("yaml", yaml.as_path()), ("onto", onto)] {
            f.dir(side);
            let root = f.dir(&format!("{side}/{project}"));
            let plan = call(exe, &root, "init", json!({"preset":preset}));
            files(&root, &plan);
            let ir = compile(exe, &root);
            delegation_is_allowed(preset, &ir);
            check_schemas_are_strict(preset, &ir);
            ids.push(plugness_ir::snapshot::candidate(&ir).unwrap().id);
        }
        assert_eq!(ids[0], ids[1], "{preset} in {project}");
    }
}
#[test]
fn all_fifteen_kinds_cross_real_frontend_boundaries() {
    let onto = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let yaml = onto.parent().unwrap().join(format!(
        "plugness-frontend-yaml{}",
        std::env::consts::EXE_SUFFIX
    ));
    let f = Fixture::new();
    let target = f.dir("onto");
    let returned = f.dir("yaml");
    let ir = plugness_ir::document::normalize(&fixtures::seeds())
        .unwrap()
        .value;
    let id = plugness_ir::snapshot::candidate(&ir).unwrap().id;
    files(&target, &call(onto, &target, "export", json!({"ir":ir})));
    let middle = compile(onto, &target);
    assert_eq!(plugness_ir::snapshot::candidate(&middle).unwrap().id, id);
    files(
        &returned,
        &call(&yaml, &returned, "export", json!({"ir":middle})),
    );
    let last = compile(&yaml, &returned);
    assert_eq!(plugness_ir::snapshot::candidate(&last).unwrap().id, id);
}
#[test]
fn user_guides_two_file_starts_compile_as_written() {
    let onto = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let yaml = onto.parent().unwrap().join(format!(
        "plugness-frontend-yaml{}",
        std::env::consts::EXE_SUFFIX
    ));
    // The core repository holds the guides. Here they are part of the SDK.
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let guides = [repository.join("docs/user"), repository.join(".sdk/docs/user")]
        .into_iter()
        .find(|directory| directory.join("ontology.md").is_file())
        .expect("run assemble.py to fetch the user guides");
    let f = Fixture::new();
    let mut ids = Vec::new();
    for (name, exe) in [("yaml", yaml.as_path()), ("ontology", onto)] {
        let root = f.dir(name);
        let guide = fs::read_to_string(guides.join(format!("{name}.md"))).unwrap();
        let mut count = 0;
        for part in guide.split("<!-- runnable: ").skip(1) {
            let (path, tail) = part.split_once(" -->").unwrap();
            let code = tail
                .split_once("```")
                .unwrap()
                .1
                .split_once('\n')
                .unwrap()
                .1
                .split_once("```")
                .unwrap()
                .0;
            files(&root, &json!({"files":[{"path":path,"content":code}]}));
            count += 1;
        }
        assert_eq!(count, 2);
        let ir = compile(exe, &root);
        ids.push(plugness_ir::snapshot::candidate(&ir).unwrap().id);
    }
    assert_eq!(ids[0], ids[1]);
}

#[test]
fn generated_scalar_partitions_cross_actual_frontend_processes() {
    let source = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let f = Fixture::new();
    let bin = f.dir("bin");
    let onto = bin.join(source.file_name().unwrap());
    fs::copy(source, &onto).unwrap();
    let yaml = bin.join(format!(
        "plugness-frontend-yaml{}",
        std::env::consts::EXE_SUFFIX
    ));
    fs::copy(
        source.parent().unwrap().join(yaml.file_name().unwrap()),
        &yaml,
    )
    .unwrap();
    for (seed, text) in [
        "on",
        "off",
        "file://literal",
        "a: b # literal",
        "한글 😀 é",
        "line one\nline two\n",
        "back\\slash and \"quote\"",
        " leading and trailing ",
    ]
    .iter()
    .enumerate()
    {
        let mut ir = fixtures::seeds();
        let bp = ir["resources"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["kind"] == "Blueprint")
            .unwrap();
        bp["spec"]["instructions"] = json!(format!("{text} {seed}"));
        let ir = plugness_ir::document::normalize(&ir).unwrap().value;
        let id = plugness_ir::snapshot::candidate(&ir).unwrap().id;
        let target = f.dir(&format!("onto-{seed}"));
        let returned = f.dir(&format!("yaml-{seed}"));
        files(&target, &call(&onto, &target, "export", json!({"ir":ir})));
        let middle = compile(&onto, &target);
        assert_eq!(plugness_ir::snapshot::candidate(&middle).unwrap().id, id);
        files(
            &returned,
            &call(&yaml, &returned, "export", json!({"ir":middle})),
        );
        assert_eq!(
            plugness_ir::snapshot::candidate(&compile(&yaml, &returned))
                .unwrap()
                .id,
            id
        );
    }
}
