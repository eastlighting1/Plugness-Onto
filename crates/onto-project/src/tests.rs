use super::*;
#[path = "../tests/fixtures.rs"]
mod fixtures;
use fixtures::seeds;

#[test]
fn every_core_schema_leaf_has_a_checked_vocabulary_mapping() {
    fn walk(
        kind: &str,
        path: &str,
        schema: &Value,
        root: &Value,
        out: &mut BTreeMap<String, Value>,
        depth: usize,
    ) {
        assert!(
            depth < 25,
            "recursive schema outside opaque value boundary: {path}"
        );
        let shape = resolved(schema, root);
        let mapped = field_row(kind, path, &shape);
        if mapped
            .as_ref()
            .is_some_and(|r| matches!(range(r).as_str(), "JsonText" | "Condition"))
        {
            out.insert(format!("{kind}.{path}"), mapped.unwrap()["terms"].clone());
            return;
        }
        let props = properties(&shape, root);
        if (entry(path).is_some() || path == "spec.classes")
            && !properties(map_schema(&shape), root).is_empty()
        {
            walk(
                kind,
                &format!("{path}{{}}"),
                map_schema(&shape),
                root,
                out,
                depth + 1,
            );
        } else if !props.is_empty() {
            for (key, child) in props {
                walk(kind, &format!("{path}.{key}"), &child, root, out, depth + 1);
            }
        } else if shape["type"] == "array" && !properties(&shape["items"], root).is_empty() {
            walk(
                kind,
                &format!("{path}[]"),
                &shape["items"],
                root,
                out,
                depth + 1,
            );
        } else if (entry(path).is_some() || path == "spec.classes")
            && !properties(map_schema(&shape), root).is_empty()
        {
            walk(
                kind,
                &format!("{path}{{}}"),
                map_schema(&shape),
                root,
                out,
                depth + 1,
            );
        } else {
            let mapped = mapped.unwrap_or_else(|| panic!("Unmapped schema leaf {kind}.{path}"));
            if mapped.get("extension").is_some() {
                assert!(
                    kind == "Project"
                        && ["spec.approvals.grant_ttl", "spec.control.stop_grace"].contains(&path),
                    "Unreviewed D2 T2 extension: {kind}.{path}"
                );
            }
            out.insert(format!("{kind}.{path}"), mapped["terms"].clone());
        }
    }
    let mut rows = BTreeMap::new();
    for kind in iac_model::KINDS {
        let schema = iac_model::assets::schema(kind).unwrap();
        walk(kind, "spec", schema, schema, &mut rows, 0);
    }
    let text = format!("{}\n", serde_json::to_string_pretty(&rows).unwrap());
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugness-onto/contracts/vocab-map.json");
    if std::env::var_os("UPDATE_ONTO_CORPUS").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
    assert!(rows.len() > 200);
}
fn roundtrip(ir: &Value) -> (Value, Graph) {
    let exported = export::export(ir).unwrap();
    let mut graph = Graph::default();
    for file in exported["files"].as_array().unwrap() {
        let text = file["content"].as_str().unwrap();
        let path = file["path"].as_str().unwrap();
        graph
            .merge(onto_graph::parse(text.as_bytes(), path, "https://example.org/sample").unwrap());
    }
    (exported, graph)
}
#[test]
fn all_fifteen_kinds_export_parse_project_with_conditions_entries_lists() {
    let ir = seeds();
    let (exported, graph) = roundtrip(&ir);
    assert_eq!(exported["files"].as_array().unwrap().len(), 16);
    let projected = project(&graph).unwrap();
    assert_eq!(projected.len(), 15);
    for r in &projected {
        let original = ir["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["kind"] == r["kind"])
            .unwrap();
        assert_eq!(r["name"], original["name"]);
        assert_eq!(r["spec"], original["spec"], "{}", r["kind"]);
    }
    assert_eq!(exported, export::export(&ir).unwrap());
}
#[test]
fn malformed_collections_and_multiple_scalars_fail() {
    for (body, code) in [
        ("plg:instructions \"a\", \"b\"", "PLG-3201"),
        ("plg:uses rdf:nil, ex:Read", "PLG-3114"),
    ] {
        let text = format!(
            "@prefix plg:<{PLG}>. @prefix rdf:<{RDF}>. @prefix ex:<https://example.org/#>. ex:a a plg:Blueprint; {body}."
        );
        let g = onto_graph::parse(text.as_bytes(), "test.ttl", "https://example.org/").unwrap();
        assert_eq!(project(&g).unwrap_err().code, code);
    }
}

#[test]
fn export_reserved_windows_basename_preserves_resource_identity() {
    let mut ir = seeds();
    let cache = ir["resources"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["kind"] == "Cache")
        .unwrap();
    cache["name"] = json!("con");
    let (files, graph) = roundtrip(&ir);
    assert!(
        files["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == ".plugness/onto/caches/_con.ttl")
    );
    assert!(
        project(&graph)
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "Cache" && r["name"] == "con")
    );
}

#[test]
fn tool_iri_names_distinguish_declared_connectors_from_unsafe_names() {
    use sha2::{Digest, Sha256};
    let mut ir = seeds();
    let expected = json!(["Read", "Z-normal_2", "_leading", "other.run", "sample.run"]);
    let bp = ir["resources"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["kind"] == "Blueprint")
        .unwrap();
    bp["spec"]["tools"] = expected.clone();
    let (files, graph) = roundtrip(&ir);
    let all = files["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["content"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    for name in ["_leading", "other.run"] {
        let local = format!(
            "tool-{}",
            &format!("{:x}", Sha256::digest(name.as_bytes()))[..16]
        );
        assert!(all.contains(&format!("tool:{local}")), "{name}");
        assert!(all.contains(&format!("plg:toolName \"{name}\"")), "{name}");
        assert!(!all.contains(&format!("tool:{name}")), "{name}");
    }
    assert!(all.contains("tool:sample.run a plg:ConnectorTool"));
    assert!(all.contains("tool:Read a plg:Tool"));
    assert!(all.contains("tool:Z-normal_2 a plg:Tool"));
    let projected = project(&graph).unwrap();
    assert_eq!(
        projected.iter().find(|r| r["kind"] == "Blueprint").unwrap()["spec"]["tools"],
        expected
    );
}
#[test]
fn normalized_all_kind_roundtrip_is_export_fixed_point() {
    let ir = plugness_ir::document::normalize(&seeds()).unwrap().value;
    let (first, g) = roundtrip(&ir);
    let mut projected = ir.clone();
    projected["frontend"]["name"] = json!("onto");
    projected["resources"] = json!(project(&g).unwrap());
    let normalized = plugness_ir::document::normalize(&projected).unwrap().value;
    for r in normalized["resources"].as_array().unwrap() {
        let old = ir["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["kind"] == r["kind"])
            .unwrap();
        assert_eq!(r["spec"], old["spec"], "{}", r["kind"]);
    }
    assert_eq!(first, export::export(&normalized).unwrap());
}
