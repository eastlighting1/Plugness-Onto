use super::*;

fn yaml_value(node: &iac_syntax::Node) -> Value {
    match &node.value {
        iac_syntax::Value::Scalar(s) => match s.kind {
            iac_syntax::ScalarKind::Null => Value::Null,
            iac_syntax::ScalarKind::Boolean(b) => json!(b),
            iac_syntax::ScalarKind::Integer(i) => json!(i),
            _ => json!(s.text),
        },
        iac_syntax::Value::Sequence(a) => Value::Array(a.iter().map(yaml_value).collect()),
        iac_syntax::Value::Mapping(m) => Value::Object(
            m.iter()
                .map(|(k, v)| (iac_model::scalar_text(k).unwrap().to_owned(), yaml_value(v)))
                .collect(),
        ),
    }
}
fn merge(base: &mut Value, overlay: &Value) {
    if let (Some(a), Some(b)) = (base.as_object_mut(), overlay.as_object()) {
        for (key, value) in b {
            if let Some(old) = a.get_mut(key) {
                merge(old, value)
            } else {
                a.insert(key.clone(), value.clone());
            }
        }
    } else {
        *base = overlay.clone();
    }
}
/// Ejection returns fragments and resources. Follow the documented fragment
/// merge step using the actual returned plan, never an export of compiled IR.
pub fn eject(yaml: &Path, source: &Path, original: &Value, temp: &Path) -> Value {
    let root = temp.join("pack-eject-workflow");
    copy_tree(source, &root);
    let plan = call(
        yaml,
        &root,
        "packs.eject",
        json!({"name":"code-worker","version":1}),
    );
    assert_eq!(
        plan,
        call(
            yaml,
            &root,
            "packs.eject",
            json!({"name":"code-worker","version":1})
        ),
        "eject plan bytes"
    );
    write_files(&root, &plan);
    let input = iac_syntax::parse(&fs::read(root.join("plugness.yaml")).unwrap());
    assert!(input.is_valid());
    let mut docs: Vec<_> = input.documents.iter().map(yaml_value).collect();
    let blueprint = docs.iter_mut().find(|d| d["kind"] == "Blueprint").unwrap();
    let mut native = blueprint["spec"].clone();
    assert_eq!(
        native.as_object_mut().unwrap().remove("use"),
        Some(json!(["plugness:pack/code-worker@1"]))
    );
    let mut defaults = json!({});
    for file in plan["files"].as_array().unwrap() {
        if file["path"]
            .as_str()
            .unwrap()
            .ends_with("/blueprint-defaults.yaml")
        {
            let parsed = iac_syntax::parse(file["content"].as_str().unwrap().as_bytes());
            assert!(parsed.is_valid());
            assert_eq!(parsed.documents.len(), 1);
            merge(&mut defaults, &yaml_value(&parsed.documents[0]));
        }
    }
    merge(&mut defaults, &native);
    blueprint["spec"] = defaults;
    fs::write(
        root.join("plugness.yaml"),
        docs.iter()
            .map(|d| serde_json::to_string_pretty(d).unwrap())
            .collect::<Vec<_>>()
            .join("\n---\n")
            + "\n",
    )
    .unwrap();
    let after = compile(yaml, &root);
    assert!(!after["ir"].is_null(), "ejected compile: {after}");
    assert_eq!(
        id(&after["ir"]),
        id(&original["ir"]),
        "ejection changed meaning"
    );
    assert!(after["ir"]["inputs"].is_array() && original["ir"]["inputs"].is_array());
    assert_ne!(
        after["ir"]["inputs"], original["ir"]["inputs"],
        "ejection must change input provenance"
    );
    json!({"operation":"packs.eject","snapshotId":id(&after["ir"]),"files":plan["files"].as_array().unwrap().len(),"deterministicPlan":true,"inputsChanged":true})
}

/// A catalog scenario may declare a synthetic tool such as SendEmail. Keep
/// that fixture inventory out of shipped host manifests and preserve binary
/// identity while validating it through the ordinary core CLI.
pub fn fixture_core(core: &Path, temp: &Path, tools: &Value) -> PathBuf {
    let digest = plugness_ir::canonical::hash(tools).unwrap();
    let bundle = temp.join(format!("fixture-bundle-{digest}"));
    let exe = bundle.join(core.file_name().unwrap());
    if exe.exists() {
        return exe;
    }
    copy_tree(core.parent().unwrap(), &bundle);
    for host in ["claude", "codex"] {
        let path = bundle.join("hosts").join(format!("{host}.yaml"));
        if !path.exists() {
            continue;
        }
        let parsed = iac_syntax::parse(&fs::read(&path).unwrap());
        assert!(parsed.is_valid());
        assert_eq!(parsed.documents.len(), 1);
        let mut manifest = yaml_value(&parsed.documents[0]);
        let inventory = manifest["profile"]["tools"].as_array_mut().unwrap();
        for tool in tools.as_array().unwrap() {
            assert!(tool.as_str().is_some());
            if !inventory.contains(tool) {
                inventory.push(tool.clone());
            }
        }
        manifest["profile"]["manifest_version"] = json!("parity-synthetic-inventory-v1");
        fs::write(path, serde_json::to_vec_pretty(&manifest).unwrap()).unwrap();
    }
    exe
}

pub fn runtime_baseline(compiled: &[(&str, Value)], vectors: &Value) -> Value {
    let mut outputs = Vec::new();
    let mut shared = None;
    let mut hashes = Vec::new();
    for (frontend, result) in compiled {
        let ir = &result["ir"];
        let snapshot = id(ir);
        let candidate = plugness_ir::snapshot::candidate(ir).unwrap();
        let (_, blueprint_hashes) = candidate.indexed().unwrap();
        let blueprints = Value::Object(
            ir["resources"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["kind"] == "Blueprint")
                .map(|r| (r["name"].as_str().unwrap().to_owned(), r["spec"].clone()))
                .collect(),
        );
        let record = json!({"snapshot_id":snapshot,"blueprint":"coder"});
        let mut queries = Vec::new();
        for vector in vectors["reader"].as_array().unwrap() {
            let actual = plugness_ir::reader::query(ir, &record, &vector["input"], &blueprints, 0);
            for (pointer, expected) in vector["expect"].as_object().unwrap() {
                assert_eq!(
                    actual.pointer(pointer),
                    Some(expected),
                    "{frontend} {} {pointer}: {actual}",
                    vector["id"]
                );
            }
            let mut comparable = actual.clone();
            for pointer in vector["ignore"].as_array().into_iter().flatten() {
                if let Some(value) = comparable.pointer_mut(pointer.as_str().unwrap()) {
                    *value = Value::Null;
                }
            }
            queries.push(json!({"id":vector["id"],"result":actual,"comparable":comparable}));
        }
        let comparison = json!(
            queries
                .iter()
                .map(|r| r["comparable"].clone())
                .collect::<Vec<_>>()
        );
        if let Some(previous) = &shared {
            assert_eq!(previous, &comparison, "runtime Reader frontend parity");
        } else {
            shared = Some(comparison);
        }
        let digest: plugness_types::Sha256 = ir["frontend"]["binarySha256"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        let input = plugness_ir::fingerprint::Input {
            plugness_version: Some("0.1.0"),
            snapshot_id: Some(&snapshot),
            blueprint_hash: Some(&blueprint_hashes["coder"]),
            live_revision_at_start: Some(0),
            frontend: Some(plugness_ir::fingerprint::Frontend {
                name: frontend,
                version: ir["frontend"]["version"].as_str().unwrap(),
                binary_sha256: &digest,
            }),
            ..Default::default()
        };
        let projection = input.projection().unwrap();
        let independent = json!({"plugness_version":"0.1.0","snapshot_id":snapshot,"blueprint_hash":blueprint_hashes["coder"],"live_revision_at_start":0,"frontend":{"name":frontend,"version":ir["frontend"]["version"],"binary_sha256":digest.as_str()}});
        assert_eq!(projection, independent, "fingerprint field oracle");
        let fingerprint = input.hash().unwrap();
        assert_eq!(
            fingerprint,
            format!(
                "sha256:{}",
                plugness_ir::canonical::hash(&independent).unwrap()
            )
        );
        hashes.push(fingerprint.clone());
        outputs.push(json!({"frontend":frontend,"snapshotId":snapshot,"reader":queries,"fingerprint":projection,"fingerprintHash":fingerprint}));
    }
    assert_eq!(outputs.len(), 2);
    assert_ne!(
        hashes[0], hashes[1],
        "frontend identity must affect fingerprint"
    );
    json!({"operation":"runtime-baseline","frontends":outputs,"readerParity":true,"fingerprintIdentityBound":true})
}

pub fn live_annotations(
    core: &Path,
    implement: &Path,
    temp: &Path,
    manifest: &Value,
    expectations: &Value,
) -> Value {
    let mut exported = Vec::new();
    for label in ["yaml", "onto"] {
        let project = temp.join(format!("live-schema-{label}"));
        copy_tree(
            &implement
                .join("conformance")
                .join(label)
                .join("scenarios/live-annotations"),
            &project,
        );
        let output = Command::new(core)
            .args([
                "--root",
                project.to_str().unwrap(),
                "--json",
                "schema",
                "export",
            ])
            .output()
            .unwrap();
        let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(output.status.success(), "schema export {label}: {reply}");
        let mut count = 0;
        for row in reply["data"]["schemas"]
            .as_array()
            .expect("exported schema bundle")
        {
            let filename = row["file"].as_str().unwrap();
            let stored: Value = serde_json::from_slice(
                &fs::read(implement.join("spec").join(label).join(filename)).unwrap(),
            )
            .unwrap();
            let published: Value = serde_json::from_slice(
                &fs::read(project.join(".plugness/schema").join(filename)).unwrap(),
            )
            .unwrap();
            assert_eq!(
                row["schema"], stored,
                "{label} {filename} stored schema drift"
            );
            assert_eq!(published, stored, "{label} {filename} publication drift");
            count += 1;
        }
        assert!(count >= 15);
        exported.push(json!({"frontend":label,"schemas":count}));
    }
    let mut fields = 0;
    for row in expectations.as_array().unwrap() {
        let kind = row["kind"].as_str().unwrap();
        let schema = plugness_ir::schema::schema_document(kind).unwrap();
        let stored: Value = serde_json::from_slice(
            &fs::read(
                implement
                    .join("spec/ir")
                    .join(format!("{kind}.schema.json")),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(schema, stored, "core {kind} stored schema drift");
        let field = schema
            .pointer(row["pointer"].as_str().unwrap())
            .expect("Live catalog field missing");
        assert_eq!(field["x-plugness-mutability"], row["grade"], "{row}");
        assert_eq!(field["x-plugness-apply"], row["apply"], "{row}");
        assert_eq!(field["x-plugness-merge"], row["merge"], "{row}");
        fields += 1;
    }
    assert!(fields >= 30);
    json!({"operation":"live-annotations","exported":exported,"resourceCatalogAssertions":fields,"runtimeControlCatalog":manifest["runtimeControlCatalog"]})
}

fn inventory(root: &Path) -> std::collections::BTreeMap<String, String> {
    fn visit(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, String>) {
        for item in fs::read_dir(dir).unwrap() {
            let item = item.unwrap();
            let meta = item.file_type().unwrap();
            assert!(!meta.is_symlink());
            if meta.is_dir() {
                visit(root, &item.path(), out)
            } else {
                out.insert(
                    item.path()
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                    format!("{:x}", Sha256::digest(fs::read(item.path()).unwrap())),
                );
            }
        }
    }
    let mut out = Default::default();
    visit(root, root, &mut out);
    out
}
pub fn plan(core: &Path, implement: &Path, temp: &Path) -> Value {
    let bundle = temp.join("capability-plan-bundle");
    copy_tree(core.parent().unwrap(), &bundle);
    for host in ["claude", "codex"] {
        let tools = if host == "claude" {
            json!(["Bash", "Read"])
        } else {
            json!(["Bash", "PowerShell", "Read"])
        };
        let manifest = json!({"formatVersion":1,"profile":{"host":host,"manifest_version":"scenario-capabilities-v1","version_range":{"min":null,"max":null},"achievable":{"EGR":"L2","FNC":"L1","POL":"L1"},"hook_timeout":"none","tools":tools,"instruction_limit":65536},"input_extractors":[],"tool_metadata":{"Bash":{"kind":"shell","effect":"exec"},"Read":{"kind":"other","effect":"read"}},"payload_fields":{},"controlled_options":[]});
        fs::write(
            bundle.join("hosts").join(format!("{host}.yaml")),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
    }
    let mut rows = Vec::new();
    for frontend in ["yaml", "onto"] {
        let project = temp.join(format!("capability-plan-{frontend}"));
        copy_tree(
            &implement
                .join("conformance")
                .join(frontend)
                .join("scenarios/plan-capability-gaps"),
            &project,
        );
        let before = inventory(&project);
        for host in ["claude", "codex"] {
            let output = Command::new(bundle.join(core.file_name().unwrap()))
                .args([
                    "--root",
                    project.to_str().unwrap(),
                    "--json",
                    "plan",
                    "--host",
                    host,
                    "--blueprint",
                    "worker",
                ])
                .output()
                .unwrap();
            let result: Value = serde_json::from_slice(&output.stdout).unwrap();
            let codes = multiset(&result);
            for expected in if host == "claude" {
                vec!["PLG-7001:error", "PLG-7007:error"]
            } else {
                vec!["PLG-7008:info"]
            } {
                assert!(
                    codes.iter().any(|c| c == expected),
                    "plan {frontend} {host} missing {expected}: {result}"
                );
            }
            assert_eq!(before, inventory(&project), "plan wrote project files");
            rows.push(json!({"frontend":frontend,"host":host,"exit":output.status.code(),"result":result,"noWrites":true}));
        }
    }
    json!({"operation":"plan-capability-gaps","hostQualification":"synthetic fixture declarations only","rows":rows})
}

/// Freeze/verify are production CLI operations; the source-free execution uses
/// the exact image through the separately compiled native session test driver.
pub fn golden(core: &Path, implement: &Path, temp: &Path) -> Value {
    let test = PathBuf::from(
        std::env::var_os("PLUGNESS_PARITY_SESSION_TESTS")
            .expect("golden workflow requires compiled session_e2e test executable"),
    );
    let mut rows = Vec::new();
    for frontend in ["yaml", "onto"] {
        let root = temp.join(format!("golden-{frontend}"));
        copy_tree(
            &implement
                .join("conformance")
                .join(frontend)
                .join("scenarios/golden-image"),
            &root,
        );
        let invoke = |args: &[&str]| {
            let result = Command::new(core)
                .args(["--root", root.to_str().unwrap(), "--json"])
                .args(args)
                .output()
                .unwrap();
            let value: Value = serde_json::from_slice(&result.stdout).unwrap();
            (result.status.code().unwrap(), value)
        };
        let (exit, frozen) = invoke(&["freeze"]);
        assert_eq!(exit, 0, "{frontend} freeze: {frozen}");
        let golden_id = frozen["data"]["golden_id"].as_str().unwrap();
        let path = root.join(frozen["data"]["path"].as_str().unwrap());
        let image: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(!image["packs"].as_array().unwrap().is_empty());
        let (exit, verified) = invoke(&["golden", "verify", golden_id]);
        assert_eq!(exit, 0, "{verified}");
        assert_eq!(verified["data"]["equal"], true);
        let entry = root.join(if frontend == "yaml" {
            "plugness.yaml"
        } else {
            "plugness.onto.ttl"
        });
        let source = fs::read_to_string(&entry).unwrap();
        assert!(source.contains("Perform the task."));
        fs::write(
            &entry,
            source.replace("Perform the task.", "Perform the changed task."),
        )
        .unwrap();
        let (exit, drift) = invoke(&["golden", "verify", golden_id]);
        assert_eq!(exit, 10, "{drift}");
        assert_eq!(multiset(&drift), vec!["PLG-8201:error"]);
        fs::write(&entry, source).unwrap();
        let mut corrupt = image.clone();
        corrupt["packs"].as_array_mut().unwrap().pop();
        fs::write(
            root.join("incomplete-golden.json"),
            serde_json::to_vec(&corrupt).unwrap(),
        )
        .unwrap();
        let (exit, incomplete) = invoke(&["golden", "verify", "incomplete-golden.json"]);
        assert_ne!(exit, 0);
        assert_eq!(multiset(&incomplete), vec!["PLG-8202:error"]);
        // Remove every actual source recorded by the frontend, retaining only
        // the frozen image and runtime state. The native driver opens no source.
        for input in image["ir"]["inputs"].as_array().unwrap() {
            let name = input["path"].as_str().unwrap();
            if !name.starts_with("plugness:pack/") {
                assert!(!name.contains(".."));
                fs::remove_file(root.join(name)).unwrap();
            }
        }
        let report = temp.join(format!("golden-native-{frontend}.json"));
        let output = Command::new(&test)
            .args([
                "--ignored",
                "--exact",
                "parity_golden::supplied_golden_image_executes_source_free",
                "--nocapture",
            ])
            .env("PLUGNESS_PARITY_GOLDEN_IMAGE", &path)
            .env("PLUGNESS_PARITY_GOLDEN_REPORT", &report)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "native golden {frontend}: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let native: Value = serde_json::from_slice(&fs::read(report).unwrap()).unwrap();
        assert_eq!(native["passed"], true);
        assert_eq!(native["golden_id"], golden_id);
        rows.push(json!({"frontend":frontend,"freeze":frozen,"verify":verified,"drift":drift,"incomplete":incomplete,"native":native}));
    }
    json!({"operation":"golden-image","sessionHarnessSha256":format!("{:x}",Sha256::digest(fs::read(test).unwrap())),"rows":rows})
}
