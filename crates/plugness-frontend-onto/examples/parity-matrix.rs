//! Core-job entry point. Uses supplied shipped frontend executables, never mocks.
#[path="parity/workflows.rs"]
mod workflows;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
fn call(exe: &Path, root: &Path, method: &str, params: Value) -> Value {
    let mut child = Command::new(exe)
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("frontend executable");
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut b = Vec::new();
        stdout.read_to_end(&mut b).unwrap();
        b
    });
    let mut input = child.stdin.take().unwrap();
    for (id, method, params) in [
        (
            1,
            "handshake",
            json!({"protocol":1,"irVersions":[plugness_types::IR_VERSION],"core":{"name":"plugness","version":"0.1.0"}}),
        ),
        (2, method, params),
    ] {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
        )
        .unwrap();
    }
    drop(input);
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if start.elapsed() > Duration::from_secs(60) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{method} timeout");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let rows: Vec<Value> = reader
        .join()
        .unwrap()
        .split(|b| *b == b'\n')
        .filter(|b| !b.is_empty())
        .map(|b| serde_json::from_slice(b).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert!(rows[1].get("error").is_none(), "{method}: {}", rows[1]);
    rows[1]["result"].clone()
}
fn id(ir: &Value) -> String {
    plugness_ir::snapshot::candidate(ir)
        .expect("valid IR candidate")
        .id
}
fn compile(exe: &Path, root: &Path) -> Value {
    call(exe, root, "compile", json!({"root":root}))
}
fn compile_scenario(exe:&Path,root:&Path,manifest:&Value)->Value {
    call(exe,root,"compile",json!({"root":root,"args":manifest.get("args").cloned().unwrap_or(json!({})),"selector":manifest.get("selector").cloned().unwrap_or(json!({}))}))
}
fn validate_core(exe:&Path,root:&Path,frontend:&str,manifest:&Value)->Value {
    let mut command=Command::new(exe);command.current_dir(root).args(["--root",root.to_str().unwrap(),"--json","validate","--frontend",frontend]);
    for setting in manifest["args"]["set"].as_array().into_iter().flatten(){command.args(["--set",setting.as_str().unwrap()]);}
    let output=command.output().expect("core executable");
    let mut result:Value=serde_json::from_slice(&output.stdout).unwrap_or_else(|_|panic!("core output: {}",String::from_utf8_lossy(&output.stderr)));
    result["processExit"]=json!(output.status.code());result
}
fn expected_codes(path:&Path)->Vec<String>{let value:Value=serde_json::from_slice(&fs::read(path).unwrap()).unwrap();let mut result:Vec<_>=value.as_array().unwrap().iter().map(|v|if let Some(s)=v.as_str(){s.to_owned()}else{format!("{}:{}",v["code"].as_str().unwrap(),v["severity"].as_str().unwrap())}).collect();result.sort();result}
fn write_files(root: &Path, plan: &Value) {
    fs::create_dir_all(root).unwrap();
    for file in plan["files"].as_array().expect("file plan") {
        let path = root.join(file["path"].as_str().unwrap());
        assert!(path.starts_with(root));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, file["content"].as_str().unwrap()).unwrap();
    }
}
fn multiset(result: &Value) -> Vec<String> {
    let mut codes: Vec<_> = result["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            format!(
                "{}:{}",
                d["code"].as_str().unwrap(),
                d["severity"].as_str().unwrap()
            )
        })
        .collect();
    codes.sort();
    codes
}
fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        assert!(
            !entry.file_type().unwrap().is_symlink(),
            "unexpected source symlink"
        );
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target.join(name));
        } else {
            fs::copy(entry.path(), target.join(name)).unwrap();
        }
    }
}
fn shuffle_ontology(root: &Path, seed: u64) {
    fn visit(root: &Path, files: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, files);
            } else if path.extension().is_some_and(|e| e == "ttl") {
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    visit(root, &mut files);
    files.sort();
    for path in files {
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let graph = onto_graph::parse(
            &fs::read(&path).unwrap(),
            &relative,
            &format!("https://plugness.local/project/{relative}"),
        )
        .unwrap();
        let text = plugness_frontend_onto::profiles::serialize(&graph);
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        let mut rng = seed + 1;
        for i in (1..lines.len()).rev() {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            lines.swap(i, rng as usize % (i + 1));
        }
        // Serialized statements use _:bN labels. Renaming is lexical only at
        // term boundaries, so literal strings containing _:b are untouched.
        let mut remapped = String::new();
        for line in lines {
            let mut quoted = false;
            let mut escaped = false;
            let mut it = line.chars().peekable();
            while let Some(c) = it.next() {
                if c == '"' && !escaped {
                    quoted = !quoted;
                }
                if !quoted && c == '_' && it.peek() == Some(&':') {
                    remapped.push_str(&format!("_:s{seed}"));
                    it.next();
                } else {
                    remapped.push(c);
                }
                escaped = c == '\\' && !escaped;
            }
            remapped.push_str(if seed % 2 == 0 { "\r\n" } else { "\n" });
        }
        fs::write(path, remapped).unwrap();
    }
}
fn roundtrip(name: &str, source: &Value, yaml: &Path, onto: &Path, temp: &Path) -> Value {
    let original = id(source);
    let mut outputs = Vec::new();
    for (label, exe) in [("yaml", yaml), ("onto", onto)] {
        let root = temp.join(format!("{name}-{label}"));
        fs::create_dir_all(&root).unwrap();
        let first = call(exe, &root, "export", json!({"ir":source}));
        let second = call(exe, &root, "export", json!({"ir":source}));
        assert_eq!(first, second, "{name} {label} conversion bytes");
        write_files(&root, &first);
        let result = compile(exe, &root);
        assert!(!result["ir"].is_null(), "{name} {label}: {result}");
        assert_eq!(id(&result["ir"]), original, "{name} {label} round trip");
        outputs.push(json!({"frontend":label,"snapshotId":original,"deterministicBytes":true}));
    }
    json!(outputs)
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert!(
        args.len() >= 3,
        "parity-matrix <yaml-executable> <onto-executable> <report.json> [--core <bundle/plugness>] [--corpus <directory>]"
    );
    let yaml = fs::canonicalize(&args[0]).unwrap();
    let onto = fs::canonicalize(&args[1]).unwrap();
    let output = PathBuf::from(&args[2]);
    let implement = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let mut corpus=implement.join("conformance/scenarios");let mut core=None;let mut runtime=None;let mut index=3;
    while index<args.len(){match args[index].as_str(){"--core"=>core=Some(fs::canonicalize(&args[index+1]).unwrap()),"--runtime"=>runtime=Some(fs::canonicalize(&args[index+1]).unwrap()),"--corpus"=>corpus=PathBuf::from(&args[index+1]),other=>panic!("unknown argument {other}")};index+=2;}
    if let Some(core)=&core {for (name,supplied) in [("yaml",&yaml),("onto",&onto)]{let bundled=core.parent().unwrap().join(format!("plugness-frontend-{name}{}",std::env::consts::EXE_SUFFIX));assert_eq!(Sha256::digest(fs::read(bundled).expect("core bundle needs frontends")),Sha256::digest(fs::read(supplied).unwrap()),"core/frontend artifact mismatch");}}
    let temp = std::env::temp_dir().join(format!("plugness-parity-matrix-{}", std::process::id()));
    fs::create_dir(&temp).unwrap();
    let mut manifests: Vec<_> = fs::read_dir(&corpus)
        .expect("central scenario corpus")
        .filter_map(|e| {let path=e.unwrap().path();path.is_dir().then(||path.join("scenario.json"))})
        .collect();
    manifests.sort();
    if let Ok(filter)=std::env::var("PLUGNESS_PARITY_FILTER") {manifests.retain(|p|filter.split(',').any(|name|p.parent().unwrap().file_name().unwrap()==name));}
    assert!(!manifests.is_empty(), "empty corpus");
    let mut rows = Vec::new();
    for manifest_path in manifests {
        let manifest: Value =
            serde_json::from_slice(&fs::read(&manifest_path).expect("missing scenario manifest"))
                .unwrap();
        let name = manifest["id"]
            .as_str()
            .unwrap()
            .strip_prefix("SC-")
            .unwrap();
        eprintln!("parity {name}");
        if manifest["workflow"]=="frontend-faults" {
            let executable=PathBuf::from(std::env::var_os("PLUGNESS_PARITY_FRONTEND_TESTS").expect("frontend fault workflow requires compiled frontend_process test executable"));
            let report=temp.join("frontend-faults.json");let result=Command::new(&executable).args(["--exact","parity_frontend_faults::annex_f_frontend_fault_modes_preserve_active_snapshot","--nocapture"]).env("PLUGNESS_PARITY_FRONTEND_REPORT",&report).output().unwrap();assert!(result.status.success(),"frontend faults: {} {}",String::from_utf8_lossy(&result.stdout),String::from_utf8_lossy(&result.stderr));
            let evidence:Value=serde_json::from_slice(&fs::read(report).unwrap()).unwrap();assert_eq!(evidence["passed"],true);assert_eq!(evidence["internalModes"].as_array().unwrap().len(),10);
            rows.push(json!({"scenario":manifest["id"],"status":"internal_passed","workflow":evidence,"testHarnessSha256":format!("{:x}",Sha256::digest(fs::read(executable).unwrap()))}));continue;
        }
        let frontends = manifest["frontends"].as_array().unwrap();
        assert!(!frontends.is_empty());
        if frontends.len() == 1 {
            assert!(manifest["reason"].as_str().is_some_and(|r| r.len() >= 20));
        }
        let mut compiled = Vec::new();
        let mut validated=Vec::new();
        let mut shuffles=Vec::new();
        for (label, exe, repository, entry) in [
            ("yaml", &yaml, "plugness-iac", "plugness.yaml"),
            ("onto", &onto, "plugness-onto", "plugness.onto.ttl"),
        ] {
            if !frontends.contains(&json!(label)) {
                continue;
            }
            let root = implement
                .join(repository)
                .join("conformance/scenarios")
                .join(name);
            assert!(root.join(entry).is_file(), "{name}: missing {label} source");
            let result = compile_scenario(exe, &root, &manifest);
            if let Some(core)=&core {
                let fixture=manifest.get("fixtureTools").map(|tools|workflows::fixture_core(core,&temp,tools));
                validated.push((label,validate_core(fixture.as_deref().unwrap_or(core),&root,label,&manifest)));
            }
            if label=="onto" && !result["ir"].is_null() && manifest["expect"]!="diagnostics" {
                let original=id(&result["ir"]);
                let variant=temp.join(format!("{name}-native-shuffle"));
                for seed in 0..10 {copy_tree(&root,&variant);shuffle_ontology(&variant,seed);let shuffled=compile_scenario(exe,&variant,&manifest);assert!(!shuffled["ir"].is_null(),"{name} native shuffle {seed}: {shuffled}");let actual=id(&shuffled["ir"]);assert_eq!(actual,original,"{name} native shuffle {seed}");shuffles.push(json!({"seed":seed,"snapshotId":actual}));}
            }
            compiled.push((label, result));
        }
        let expect = manifest["expect"].as_str().unwrap();
        let mut row =
            json!({"scenario":manifest["id"],"expect":expect,"frontends":[],"status":"passed"});
        row["nativeOntologyShuffles"]=json!(shuffles);
        if let Some(tools)=manifest.get("fixtureTools"){row["fixtureHostTools"]=tools.clone();row["hostQualification"]=json!("synthetic fixture inventory; not real-host evidence");}
        row["coreValidation"]=json!(validated.iter().map(|(frontend,result)|json!({"frontend":frontend,"result":result})).collect::<Vec<_>>());
        if expect == "frontend-specific" {
            for (label,result) in &compiled {
                let target=&manifest["frontendExpectations"][label];
                let expected:Vec<String>=serde_json::from_value(target["diagnostics"].clone()).unwrap();
                assert_eq!(multiset(result),expected,"{name} {label} surface diagnostics");
                if target["expect"]=="diagnostics" {assert!(result["ir"].is_null());}
                else {
                    let expected:Value=serde_json::from_slice(&fs::read(manifest_path.parent().unwrap().join(format!("expected.{label}.ir.json"))).unwrap()).unwrap();
                    let mut oracle=result["ir"].clone();assert_eq!(oracle["resources"].as_array().unwrap().len(),expected.as_array().unwrap().len());
                    for resource in oracle["resources"].as_array_mut().unwrap(){resource["spec"]=expected.as_array().unwrap().iter().find(|r|r["kind"]==resource["kind"]&&r["name"]==resource["name"]).expect("unexpected resource")["spec"].clone();}
                    assert_eq!(id(&oracle),id(&result["ir"]),"independent surface IR");
                    row["roundtrips"]=roundtrip(name,&result["ir"],&yaml,&onto,&temp);
                }
            }
            for (label,result) in &validated {
                let expected:Vec<String>=serde_json::from_value(manifest["frontendExpectations"][label]["coreDiagnostics"].clone()).unwrap();
                assert_eq!(multiset(result),expected,"{name} core {label} reconciled diagnostics");
            }
            row["reconciliation"]=manifest["reconciliation"].clone();
        } else if expect == "diagnostics" {
            let expected=expected_codes(&manifest_path.parent().unwrap().join("expected.diagnostics.json"));
            for (label, result) in &compiled {
                if manifest["phase"]=="core" {assert!(!result["ir"].is_null(),"{name} frontend must reach core checks");assert!(core.is_some(),"{name} requires --core");}
                else {assert!(result["ir"].is_null(), "{name} unexpected IR");assert_eq!(multiset(result), expected, "{name} {label} diagnostics");}
            }
            for (label,result) in &validated {assert_eq!(multiset(result),expected,"{name} core {label} diagnostics");assert!(result["data"]["snapshot_id"].is_null(),"error must not publish a snapshot");}
            row["diagnostics"] = json!(expected);
        } else {
            let expected: Value = serde_json::from_slice(
                &fs::read(manifest_path.parent().unwrap().join("expected.ir.json")).unwrap(),
            )
            .unwrap();
            let mut expected_id = None;
            for (label, result) in &compiled {
                assert!(!result["ir"].is_null(), "{name} {label}: {result}");
                let origins=manifest_path.parent().unwrap().join("expected.origin.json");
                if origins.is_file(){let expected:Value=serde_json::from_slice(&fs::read(origins).unwrap()).unwrap();for check in expected.as_array().unwrap(){let resource=result["ir"]["resources"].as_array().unwrap().iter().find(|r|r["kind"]==check["kind"]&&r["name"]==check["name"]).unwrap();let origin=&resource["origin"][check["path"].as_str().unwrap()];assert_eq!(origin["layer"],check["layer"],"{name} {label} origin {}",check["path"]);if check.get("source").is_some(){assert_eq!(origin["source"],check["source"],"{name} {label} origin source {}",check["path"]);}}row["originAssertions"]=json!(expected.as_array().unwrap().len());}
                let mut oracle = result["ir"].clone();
                for resource in oracle["resources"].as_array_mut().unwrap() {
                    let e = expected
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|e| e["kind"] == resource["kind"] && e["name"] == resource["name"])
                        .expect("unexpected resource");
                    resource["spec"] = e["spec"].clone();
                }
                assert_eq!(
                    oracle["resources"].as_array().unwrap().len(),
                    expected.as_array().unwrap().len()
                );
                let pinned = id(&oracle);
                assert_eq!(id(&result["ir"]), pinned, "{name} independent expected IR");
                if let Some(fixed) = manifest["expectedSnapshotId"].as_str() {
                    assert_eq!(pinned, fixed, "{name} pinned ID");
                }
                if let Some(previous) = &expected_id {
                    assert_eq!(previous, &pinned, "{name} frontend mismatch");
                }
                expected_id = Some(pinned);
            }
            row["expectedSnapshotId"] = json!(expected_id);
            for (label,result) in &validated {
                let expected=if expect=="ir+diagnostics" {expected_codes(&manifest_path.parent().unwrap().join("expected.diagnostics.json"))}else{Vec::new()};
                assert_eq!(multiset(result),expected,"{name} core {label} diagnostics");
                if expect=="ir+diagnostics" {
                    let oracle:Value=serde_json::from_slice(&fs::read(manifest_path.parent().unwrap().join("expected.diagnostics.json")).unwrap()).unwrap();
                    for item in oracle.as_array().unwrap().iter().filter(|item|item.get("resource").is_some()) {assert!(result["diagnostics"].as_array().unwrap().iter().any(|actual|actual["code"]==item["code"]&&actual["severity"]==item["severity"]&&actual["resource"]==item["resource"]),"{name}: missing diagnostic resource identity {item}");}
                }

                if manifest["coreOutcome"]=="rejected"{assert_eq!(result["status"],"error");assert!(result["data"]["snapshot_id"].is_null());assert!(expected.iter().any(|c|c.ends_with(":error")));}
                else if manifest.get("pendingRules").is_some(){assert_eq!(result["data"]["pending_rules"],manifest["pendingRules"],"{name} explicit context-dependent checks");}
                else{assert_eq!(result["status"],"ok","{name} core {label} validation: {result}");assert_eq!(result["data"]["snapshot_id"],row["expectedSnapshotId"],"{name} core snapshot");}
            }
            row["roundtrips"] = json!(compiled.iter().map(|(frontend,result)|json!({"from":frontend,"destinations":roundtrip(&format!("{name}-from-{frontend}"), &result["ir"], &yaml, &onto, &temp)})).collect::<Vec<_>>());
        }
        row["frontends"]=json!(compiled.iter().map(|(label,r)|json!({"name":label,"snapshotId":if r["ir"].is_null(){None}else{Some(id(&r["ir"]))},"diagnostics":multiset(r)})).collect::<Vec<_>>());
        if manifest["workflow"]=="golden-image" {row["workflow"]=workflows::golden(core.as_ref().expect("golden requires --core"),&implement,&temp);}
        if manifest["workflow"]=="pack-eject" {
            let source=implement.join("conformance/yaml/scenarios").join(name);
            row["workflow"]=workflows::eject(&yaml,&source,&compiled.iter().find(|(label,_)|*label=="yaml").unwrap().1,&temp);
        }
        if manifest["workflow"]=="runtime-baseline" {
            let vectors:Value=serde_json::from_slice(&fs::read(manifest_path.parent().unwrap().join("expected.runtime.json")).unwrap()).unwrap();
            row["workflow"]=workflows::runtime_baseline(&compiled,&vectors);
        }
        if manifest["workflow"]=="live-annotations" {
            let expectations:Value=serde_json::from_slice(&fs::read(manifest_path.parent().unwrap().join("expected.annotations.json")).unwrap()).unwrap();
            row["workflow"]=workflows::live_annotations(core.as_ref().expect("live schema workflow requires --core"),&implement,&temp,&manifest,&expectations);
        }
        if manifest["workflow"]=="plan-capability-gaps" {
            row["workflow"]=workflows::plan(core.as_ref().expect("plan workflow requires --core"),&implement,&temp);
        }
        if manifest["runtime"]==true {
            let executable=runtime.as_ref().expect("runtime scenarios require --runtime <scenario-runtime executable>");
            let vectors:Value=serde_json::from_slice(&fs::read(manifest_path.parent().unwrap().join("expected.runtime.json")).unwrap()).unwrap();
            let mut results=Vec::new();
            for (label,result) in &compiled {
                let root=implement.join(if *label=="yaml"{"plugness-iac"}else{"plugness-onto"}).join("conformance/scenarios").join(name);
                let request=json!({"ir":result["ir"],"blueprint":manifest["blueprint"],"root":root,"manifest":corpus.join("runtime-manifest.json"),"vectors":vectors});
                let mut child=Command::new(executable).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
                child.stdin.take().unwrap().write_all(&serde_json::to_vec(&request).unwrap()).unwrap();
                let output=child.wait_with_output().unwrap();let actual:Value=serde_json::from_slice(&output.stdout).unwrap_or_else(|_|panic!("runtime {name} {label}: {}",String::from_utf8_lossy(&output.stderr)));
                assert!(output.status.success()&&actual["passed"]==true,"runtime {name} {label}: {actual}");results.push(json!({"frontend":label,"result":actual}));
            }
            row["runtime"]=json!(results);
        }
        rows.push(row);
    }
    let report = json!({"schema":1,"platform":std::env::consts::OS,"coreHash":core.map(|p|format!("{:x}",Sha256::digest(fs::read(p).unwrap()))),"frontendHashes":{"yaml":format!("{:x}",Sha256::digest(fs::read(yaml).unwrap())),"onto":format!("{:x}",Sha256::digest(fs::read(onto).unwrap()))},"rows":rows,"crossPlatform":"requires independently produced report from other OS"});
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(
        &output,
        serde_json::to_string_pretty(&report).unwrap() + "\n",
    )
    .unwrap();
    fs::remove_dir_all(&temp).unwrap();
    println!(
        "{} rows passed: {}",
        report["rows"].as_array().unwrap().len(),
        output.display()
    );
}
