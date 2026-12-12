//! Run after building both shipped frontend executables into the shared target.
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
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

#[test]
fn thirteen_shared_sources_compile_through_both_real_frontends() {
    let onto = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let yaml = onto.parent().unwrap().join(format!(
        "plugness-frontend-yaml{}",
        std::env::consts::EXE_SUFFIX
    ));
    let implement = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let names = [
        "minimal-project",
        "code-worker-basic",
        "readonly-reviewer",
        "policy-argv-first-match",
        "policy-default-deny",
        "limits-violation",
        "fence-vs-write",
        "wildcard-tools",
        "budget-per-review",
        "egress-allowlist",
        "routes-intent",
        "delegate-and-links",
        "link-cycle",
    ];
    for name in names {
        let yroot = implement
            .join("conformance/yaml/scenarios")
            .join(name);
        let oroot = implement
            .join("conformance/onto/scenarios")
            .join(name);
        let y = call(&yaml, &yroot, "compile", json!({"root":yroot}));
        let o = call(onto, &oroot, "compile", json!({"root":oroot}));
        assert!(!y["ir"].is_null(), "{name}: {y}");
        assert!(!o["ir"].is_null(), "{name}: {o}");
        assert_eq!(
            plugness_ir::snapshot::candidate(&y["ir"]).unwrap().id,
            plugness_ir::snapshot::candidate(&o["ir"]).unwrap().id,
            "{name}"
        );
        let expected: Vec<String> = serde_json::from_slice(
            &std::fs::read(yroot.join("expected.diagnostics.json")).unwrap(),
        )
        .unwrap();
        for ir in [&y["ir"], &o["ir"]] {
            let expected_resources: Value = serde_json::from_slice(
                &std::fs::read(yroot.join("expected.projected.json")).unwrap(),
            )
            .unwrap();
            let resources: Vec<Value> = ir["resources"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| json!({"kind":r["kind"],"name":r["name"],"spec":r["spec"]}))
                .collect();
            assert_eq!(
                json!(resources),
                expected_resources,
                "{name} stored projected resource oracle"
            );
            let normalized = plugness_ir::document::normalize(ir).unwrap();
            let ir = &normalized.value;
            let spec = |kind: &str| {
                &ir["resources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["kind"] == kind)
                    .unwrap()["spec"]
            };
            let classes = plugness_ir::semantic::ToolClasses::default();
            let mut codes: Vec<&str> = match name {
                "limits-violation" => plugness_ir::limits::check(ir)
                    .unwrap()
                    .into_iter()
                    .map(|e| e.code)
                    .collect(),
                "fence-vs-write" => plugness_ir::semantic::blueprint_fence_errors(ir, &classes)
                    .into_iter()
                    .map(|e| e.code)
                    .collect(),
                "link-cycle" => plugness_ir::semantic::link_cycle_errors(ir)
                    .into_iter()
                    .map(|e| e.code)
                    .collect(),
                "wildcard-tools" => {
                    let host = ["Bash".to_owned(), "Read".to_owned()].into_iter().collect();
                    plugness_ir::references::blueprint_tool_errors(ir, &host)
                        .into_iter()
                        .chain(plugness_ir::references::additional_wildcard_errors(ir))
                        .map(|e| e.code)
                        .collect()
                }
                _ => vec![],
            };
            codes.sort_unstable();
            assert_eq!(codes, expected, "{name} pinned Annex F diagnostics");
            if name == "policy-argv-first-match" {
                assert!(plugness_ir::semantic::shadowed_rules(ir).is_empty());
                assert_eq!(
                    spec("Policy")["rules"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r["id"].clone())
                        .collect::<Vec<_>>(),
                    vec![json!("r1"), json!("r2"), json!("r3"), json!("r4")]
                );
            }
            if name == "policy-default-deny" {
                assert_eq!(spec("Policy")["rules"], json!([]));
            }
            if name == "budget-per-review" {
                assert_eq!(
                    spec("Budget")["limits"],
                    json!({"session_usd":"2","task_usd":"5","domain_usd":"50","day_usd":"100"})
                );
                assert_eq!(spec("Budget")["waiting_timeout"], "1h");
            }
            if name == "egress-allowlist" {
                assert!(plugness_ir::limits::check(ir).unwrap().is_empty());
            }
            if name == "delegate-and-links" {
                assert!(plugness_ir::semantic::link_cycle_errors(ir).is_empty());
                assert!(plugness_ir::semantic::delegation_tool_errors(ir).is_empty());
                assert!(plugness_ir::semantic::handle_errors(ir).is_empty());
            }
        }
    }
}

#[test]
fn authoring_only_d2_rows_expand_through_actual_frontend() {
    let onto = Path::new(env!("CARGO_BIN_EXE_plugness-frontend-onto"));
    let implement = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let fields = implement.join("conformance/onto/fields");
    let root = std::env::temp_dir().join(format!("onto-authoring-fields-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    std::fs::copy(
        fields.join("valid-project-05.ttl"),
        root.join("plugness.onto.ttl"),
    )
    .unwrap();
    std::fs::copy(
        fields.join("valid-blueprint-01.ttl"),
        root.join("included.ttl"),
    )
    .unwrap();
    let output = call(onto, &root, "compile", json!({"root":root}));
    std::fs::remove_dir_all(&root).unwrap();
    assert!(!output["ir"].is_null(), "{output}");
    let resources = output["ir"]["resources"].as_array().unwrap();
    let project = &resources.iter().find(|r| r["kind"] == "Project").unwrap()["spec"];
    let blueprint = &resources.iter().find(|r| r["kind"] == "Blueprint").unwrap()["spec"];
    let rule = &resources
        .iter()
        .find(|r| r["kind"] == "Policy" && r["name"] == "worker-policy")
        .unwrap()["spec"]["rules"][0];
    assert_eq!(project["default_domain"], "default");
    assert_eq!(project["classes"]["standard"]["model"], "sonnet");
    assert_eq!(blueprint["tools"], json!(["Read"]));
    assert_eq!(
        blueprint["fence"],
        json!({"fs":"read_only","shell":"off","net":"off"})
    );
    assert_eq!(rule["tool"], "Read");
    assert_eq!(rule["decide"], "allow");
    let expected_project: Value = serde_json::from_slice(
        &std::fs::read(fields.join("valid-project-05.expected.json")).unwrap(),
    )
    .unwrap();
    let expected_blueprint: Value = serde_json::from_slice(
        &std::fs::read(fields.join("valid-blueprint-01.expected.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        json!({"default_domain":project["default_domain"],"standard_model":project["classes"]["standard"]["model"],"grounded_tool":rule["tool"],"grounded_decide":rule["decide"]}),
        expected_project["expanded"]
    );
    assert_eq!(
        json!({"fence":blueprint["fence"],"tools":blueprint["tools"]}),
        expected_blueprint["expanded"]
    );
    assert!(
        output["ir"]["inputs"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["path"] == "included.ttl")
    );
}
