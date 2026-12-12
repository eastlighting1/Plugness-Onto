mod field_fixtures;
use onto_graph::{Graph, Term, XSD};
use serde_json::Value;
use std::path::Path;

fn artifact(name: &str, suffix: &str, content: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/onto/fields");
    let path = dir.join(format!("{name}.{suffix}"));
    if std::env::var_os("UPDATE_ONTO_CORPUS").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, content).unwrap();
    } else {
        assert_eq!(
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
            content,
            "{}",
            path.display()
        );
    }
}

fn term(t: &Term) -> String {
    match t {
        Term::Iri(s) => format!("<{s}>"),
        Term::Blank(s) => format!("_:{s}"),
        Term::Literal {
            value,
            datatype,
            language,
        } => {
            let quoted = serde_json::to_string(value).unwrap();
            match language {
                Some(l) => format!("{quoted}@{l}"),
                None => format!("{quoted}^^<{datatype}>"),
            }
        }
    }
}
fn turtle(g: &Graph) -> String {
    g.triples
        .iter()
        .map(|t| {
            format!(
                "{} <{}> {} .\n",
                term(&t.subject),
                t.predicate,
                term(&t.object)
            )
        })
        .collect()
}

fn field<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut value = value;
    for part in path.trim_start_matches("spec.").split('.') {
        let key = part.trim_end_matches("[]").trim_end_matches("{}");
        value = value.get(key)?;
        if part.ends_with("[]") {
            value = value.as_array()?.first()?;
        }
        if part.ends_with("{}") {
            value = value.as_object()?.values().next()?;
        }
    }
    Some(value)
}

#[test]
fn every_projectable_d2_row_has_an_independent_field_oracle() {
    let fixtures = field_fixtures::fixtures();
    let mut missing = Vec::new();
    for row in onto_project::mapping() {
        let kind = row["kind"].as_str().unwrap();
        // These are authoring-only expansion directives, covered by frontend
        // profile/import tests rather than the graph-to-resource projection.
        if (kind == "Project" && row["rs"] == "05") || (kind == "Blueprint" && row["rs"] == "01") {
            continue;
        }
        for path in row["paths"].as_array().unwrap() {
            let path = path.as_str().unwrap();
            let Some((label, _, spec)) = fixtures
                .iter()
                .find(|(_, k, s)| *k == kind && field(s, path).is_some())
            else {
                missing.push(format!("{kind} {path}"));
                continue;
            };
            let ttl = onto_project::export::render_resource(kind, "sample", spec).unwrap();
            let graph =
                onto_graph::parse(ttl.as_bytes(), "field.ttl", "https://example.org/pack").unwrap();
            let resources =
                onto_project::project(&graph).unwrap_or_else(|e| panic!("{label} {path}: {e:?}"));
            let actual = resources
                .iter()
                .find(|r| r["kind"] == kind && r["name"] == "sample")
                .unwrap();
            assert_eq!(
                field(&actual["spec"], path),
                field(spec, path),
                "{label} {path}"
            );
            let name = format!(
                "valid-{}-{}",
                kind.to_lowercase(),
                row["rs"].as_str().unwrap()
            );
            artifact(&name, "ttl", &ttl);
            artifact(&name,"expected.json",&format!("{}\n",serde_json::to_string_pretty(&serde_json::json!({"kind":kind,"path":path,"value":field(spec,path).unwrap()})).unwrap()));
        }
    }
    assert!(
        missing.is_empty(),
        "Missing field fixture: {}",
        missing.join("\n")
    );
}

#[test]
fn typed_field_invalid_corpus_rejects_independent_mutations() {
    let fixtures = field_fixtures::fixtures();
    let mut count = 0;
    let mut failures = Vec::new();
    for row in onto_project::mapping() {
        if row["termKind"] != "DP" {
            continue;
        }
        let kind = row["kind"].as_str().unwrap();
        let path = row["paths"][0].as_str().unwrap();
        let Some((_, _, spec)) = fixtures
            .iter()
            .find(|(_, k, s)| *k == kind && field(s, path).is_some())
        else {
            continue;
        };
        let ttl = onto_project::export::render_resource(kind, "sample", spec).unwrap();
        let mut graph =
            onto_graph::parse(ttl.as_bytes(), "invalid.ttl", "https://example.org/pack").unwrap();
        let Some(original) =
            graph
                .triples
                .iter()
                .find(|t| {
                    row["terms"].as_array().unwrap().iter().any(|p| {
                        t.predicate == format!("{}{}", onto_graph::PLG, p.as_str().unwrap())
                    }) && matches!(t.object, Term::Literal { .. })
                })
                .cloned()
        else {
            continue;
        };
        let range = row["range"].as_str().unwrap();
        let (replacement, expected) = if range.contains("JsonText") {
            (
                Term::literal("{invalid", format!("{XSD}string")),
                "PLG-3210",
            )
        } else if range.contains("UsdAmount") {
            (
                Term::literal("not-a-dollar-amount", format!("{XSD}string")),
                "PLG-3107",
            )
        } else {
            match &original.object {
                Term::Literal { datatype, .. } if datatype == &format!("{XSD}string") => {
                    (Term::literal("true", format!("{XSD}boolean")), "PLG-3106")
                }
                _ => (
                    Term::literal("invalid-typed-value", format!("{XSD}string")),
                    "PLG-3106",
                ),
            }
        };
        graph.triples.remove(&original);
        let mut changed = original;
        changed.object = replacement;
        graph.triples.insert(changed);
        let text = turtle(&graph);
        let graph =
            onto_graph::parse(text.as_bytes(), "invalid.ttl", "https://example.org/pack").unwrap();
        let codes: Vec<String> = match onto_project::project(&graph) {
            Err(e) => vec![e.code.into()],
            Ok(resources) => resources
                .iter()
                .flat_map(|r| {
                    plugness_ir::schema::validate_spec(
                        r["kind"].as_str().unwrap(),
                        r["name"].as_str().unwrap(),
                        &r["spec"],
                    )
                    .unwrap()
                    .into_iter()
                    .map(|e| e.code.to_string())
                })
                .collect(),
        };
        if !codes.iter().any(|c| c == expected) {
            failures.push(format!("{kind} {path} expected {expected}, got {codes:?}"));
            continue;
        }
        let name = format!(
            "invalid-{}-{}",
            kind.to_lowercase(),
            row["rs"].as_str().unwrap()
        );
        artifact(&name, "ttl", &text);
        artifact(
            &name,
            "expected.json",
            &format!(
                "{}\n",
                serde_json::to_string_pretty(
                    &serde_json::json!({"kind":kind,"path":path,"code":expected})
                )
                .unwrap()
            ),
        );
        count += 1;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        count >= 150,
        "Only {count} independently invalid typed fields"
    );
}

#[test]
fn independently_authored_field_fixtures_are_schema_valid() {
    let mut failures = Vec::new();
    for (label, kind, spec) in field_fixtures::fixtures() {
        let errors = plugness_ir::schema::validate_spec(kind, "sample", &spec).unwrap();
        if !errors.is_empty() {
            failures.push(format!("{label}: {errors:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
