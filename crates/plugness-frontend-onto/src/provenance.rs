//! Preserve inference evidence through the graph-to-IR boundary.
use onto_graph::{Error, PLG, RDF, Term, Triple};
use onto_infer::{Inference, triple_text};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub fn conflicts(inference: &Inference) -> Result<(), Error> {
    let graph = &inference.graph;
    let mut single: BTreeSet<(Term, String)> = BTreeSet::new();
    for row in onto_project::mapping() {
        if !matches!(row["card"].as_str(), Some("1" | "0..1")) {
            continue;
        }
        let (Some(kind), Some(predicate)) = (row["kind"].as_str(), row["terms"][0].as_str()) else {
            continue;
        };
        for path in row["paths"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let mut nodes: Vec<Term> = graph
                .triples
                .iter()
                .filter(|t| {
                    t.predicate == format!("{RDF}type")
                        && t.object == Term::iri(format!("{PLG}{kind}"))
                })
                .map(|t| t.subject.clone())
                .collect();
            let mut prefix = String::from("spec");
            for segment in path.split('.').skip(1) {
                let container = segment.ends_with("[]") || segment.ends_with("{}");
                let base = segment.trim_end_matches("[]").trim_end_matches("{}");
                prefix.push('.');
                prefix.push_str(base);
                if container {
                    let parent = onto_project::mapping().iter().find(|r| {
                        r["kind"] == kind
                            && r["paths"]
                                .as_array()
                                .is_some_and(|paths| paths.iter().any(|p| p == &prefix))
                    });
                    if let Some(parent) = parent {
                        if let Some(p) = parent["terms"][0].as_str() {
                            nodes = nodes
                                .iter()
                                .flat_map(|n| {
                                    graph
                                        .objects(n, &format!("{PLG}{p}"))
                                        .cloned()
                                        .collect::<Vec<_>>()
                                })
                                .flat_map(|n| {
                                    if parent["termKind"]
                                        .as_str()
                                        .is_some_and(|k| k.starts_with("LP"))
                                    {
                                        graph.list(&n).unwrap_or_default()
                                    } else {
                                        vec![n]
                                    }
                                })
                                .collect();
                        }
                    }
                    prefix.push_str(if segment.ends_with("[]") { "[]" } else { "{}" });
                }
            }
            single.extend(
                nodes
                    .into_iter()
                    .map(|node| (node, format!("{PLG}{predicate}"))),
            );
        }
    }
    let sh = "http://www.w3.org/ns/shacl#";
    for t in &graph.triples {
        if t.predicate != format!("{sh}maxCount") || t.object.text() != "1" {
            continue;
        }
        let mut shapes = vec![t.subject.clone()];
        shapes.extend(
            graph
                .triples
                .iter()
                .filter(|p| p.predicate == format!("{sh}property") && p.object == t.subject)
                .map(|p| p.subject.clone()),
        );
        let mut nodes = BTreeSet::new();
        for shape in shapes {
            nodes.extend(graph.objects(&shape, &format!("{sh}targetNode")).cloned());
            for class in graph.objects(&shape, &format!("{sh}targetClass")) {
                nodes.extend(
                    graph
                        .triples
                        .iter()
                        .filter(|p| p.predicate == format!("{RDF}type") && &p.object == class)
                        .map(|p| p.subject.clone()),
                );
            }
        }
        for p in graph.objects(&t.subject, &format!("{sh}path")) {
            if let Some(p) = p.as_iri() {
                single.extend(nodes.iter().cloned().map(|n| (n, p.to_owned())));
            }
        }
    }
    let mut grouped: BTreeMap<(&Term, &str), Vec<&Triple>> = BTreeMap::new();
    for t in &graph.triples {
        if single.contains(&(t.subject.clone(), t.predicate.clone())) {
            grouped
                .entry((&t.subject, &t.predicate))
                .or_default()
                .push(t);
        }
    }
    for ((subject, predicate), values) in grouped {
        if values.len() > 1 && values.iter().any(|t| inference.derivations.contains_key(t)) {
            let detail = values
                .iter()
                .map(|t| {
                    format!(
                        "{} [{}]",
                        triple_text(t),
                        inference.derivations.get(t).map_or("asserted", |d| d.rule)
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            return Err(Error::new(
                "PLG-5203",
                format!("single-valued conflict {subject:?} {predicate}: {detail}"),
                0,
                0,
            ));
        }
    }
    Ok(())
}

pub fn sources(inference: &Inference, triple: &Triple) -> Vec<Value> {
    fn visit(i: &Inference, t: &Triple, seen: &mut BTreeSet<Triple>, out: &mut Vec<Value>) {
        if !seen.insert(t.clone()) {
            return;
        }
        if let Some(d) = i.derivations.get(t) {
            let mut premises = d.premises.clone();
            premises.sort_by(|a, b| {
                triple_text(a)
                    .encode_utf16()
                    .cmp(triple_text(b).encode_utf16())
            });
            for p in &premises {
                visit(i, p, seen, out);
            }
        } else if let Some(p) = i.graph.positions.get(t) {
            let v = json!({"file":p.source,"line":p.line.max(1)});
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    let mut result = Vec::new();
    visit(inference, triple, &mut BTreeSet::new(), &mut result);
    result
}

pub fn trace(inference: &Inference, roots: &[Triple]) -> Vec<Value> {
    fn visit(i: &Inference, t: &Triple, seen: &mut BTreeSet<Triple>, out: &mut Vec<Value>) {
        if !seen.insert(t.clone()) {
            return;
        }
        if let Some(d) = i.derivations.get(t) {
            let mut premises: Vec<_> = d.premises.iter().map(triple_text).collect();
            premises.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push(json!({"triple":triple_text(t),"rule":d.rule,"round":d.round,"premises":premises,"sources":sources(i,t)}));
            for p in &d.premises {
                visit(i, p, seen, out);
            }
        } else {
            out.push(json!({"triple":triple_text(t),"rule":null,"round":0,"premises":[],"sources":sources(i,t)}));
        }
    }
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for t in roots {
        visit(inference, t, &mut seen, &mut out);
    }
    out
}

/// Direct predicate fields include flattened nested IR values such as requires.*.
/// Container origins remain inherited for asserted value objects; generated
/// Policy leaves are replaced by the grounding stage's exact G1/G2/G3 evidence.
pub fn attach(inference: &Inference, resources: &mut [Value]) {
    let graph = &inference.graph;
    for resource in resources {
        let kind = resource["kind"].as_str().unwrap_or("").to_owned();
        let name = resource["name"].as_str().unwrap_or("").to_owned();
        let subject = graph
            .triples
            .iter()
            .find(|t| {
                t.predicate == format!("{RDF}type")
                    && t.object == Term::iri(format!("{PLG}{kind}"))
                    && onto_project::resource_name(&t.subject, &kind).is_ok_and(|n| n == name)
            })
            .map(|t| t.subject.clone());
        let Some(subject) = subject else {
            continue;
        };
        for row in onto_project::mapping().iter().filter(|r| r["kind"] == kind) {
            let Some(predicate) = row["terms"][0].as_str() else {
                continue;
            };
            let triples: Vec<_> = graph
                .triples
                .iter()
                .filter(|t| t.subject == subject && t.predicate == format!("{PLG}{predicate}"))
                .collect();
            let selected = if kind == "Blueprint" {
                predicate
                    .strip_prefix("requires")
                    .filter(|s| ["Egress", "Fence", "Policy"].contains(s))
                    .and_then(|suffix| {
                        onto_project::requirement_triple(graph, &subject, suffix)
                            .ok()
                            .flatten()
                    })
            } else {
                None
            };
            let t = match selected {
                Some(t) => t,
                None if triples.len() == 1 => triples[0],
                _ => continue,
            };
            for path in row["paths"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if path.contains(['[', '{']) {
                    continue;
                }
                let pointer = format!("/{}", path.replace('.', "/"));
                if resource.pointer(&pointer).is_none() {
                    continue;
                }
                let positions = sources(inference, t);
                let source = positions
                    .first()
                    .and_then(|v| v["file"].as_str())
                    .unwrap_or("plugness.onto.ttl");
                let mut origin = json!({"layer":if source.starts_with("plugness:pack/"){ "pack" }else{ "project" },"source":source,"subject":subject.text(),"keyPath":format!("plg:{predicate}")});
                if let Some(line) = positions.first().and_then(|v| v.get("line")) {
                    origin["line"] = line.clone();
                }
                if let Some(d) = inference.derivations.get(t) {
                    let mut premises: Vec<_> = d.premises.iter().map(triple_text).collect();
                    premises.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                    origin["layer"] = json!("inferred");
                    origin["derivation"] = json!({"rule":d.rule,"premises":premises});
                }
                resource["origin"][path] = origin;
            }
        }
        for (path, t, key_path) in
            onto_project::provenance_bindings(graph, &kind, &subject, &resource["spec"])
        {
            if kind == "Blueprint"
                && [
                    "spec.requires.egress",
                    "spec.requires.fence",
                    "spec.requires.policy",
                ]
                .contains(&path.as_str())
            {
                continue;
            }
            let positions = sources(inference, &t);
            let source = positions
                .first()
                .and_then(|v| v["file"].as_str())
                .unwrap_or("plugness.onto.ttl");
            let mut origin = json!({"layer":if source.starts_with("plugness:pack/"){ "pack" } else { "project" },"source":source,"subject":subject.text(),"keyPath":key_path});
            if let Some(d) = inference.derivations.get(&t) {
                origin["layer"] = json!("inferred");
                origin["derivation"] = json!({"rule":d.rule,"premises":d.premises.iter().map(triple_text).collect::<Vec<_>>()});
            }
            if let Some(line) = positions.first().and_then(|v| v.get("line")) {
                origin["line"] = line.clone();
            }
            resource["origin"][path] = origin;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn infer(body: &str) -> Inference {
        let ttl = format!(
            "@prefix plg: <{PLG}> . @prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> . @prefix ex: <https://example.org/> . {body}"
        );
        let graph = onto_graph::parse(ttl.as_bytes(), "model.ttl", "https://example.org/").unwrap();
        onto_infer::infer(&graph, false).unwrap()
    }
    #[test]
    fn inferred_scalar_origin_and_chain_survive_projection_boundary() {
        let i = infer(
            "ex:demo a plg:Blueprint; ex:egress plg:L2 . ex:egress rdfs:subPropertyOf plg:requiresEgress .",
        );
        let mut resources = vec![
            json!({"kind":"Blueprint","name":"demo","spec":{"requires":{"egress":"L2"}},"origin":{}}),
        ];
        attach(&i, &mut resources);
        let origin = &resources[0]["origin"]["spec.requires.egress"];
        assert_eq!(origin["layer"], "inferred");
        assert_eq!(origin["derivation"]["rule"], "R4");
        assert_eq!(origin["source"], "model.ttl");
        assert_eq!(origin["keyPath"], "plg:requiresEgress");
        assert!(plugness_ir::origin::invalid_members(origin, "onto").is_empty());
        let triple = i
            .derivations
            .keys()
            .find(|t| t.predicate == format!("{PLG}requiresEgress"))
            .unwrap();
        let lines = trace(&i, std::slice::from_ref(triple));
        assert_eq!(lines[0]["rule"], "R4");
        assert!(
            lines
                .iter()
                .any(|l| l["rule"].is_null() && l["sources"][0]["file"] == "model.ttl")
        );
    }
    #[test]
    fn inferred_single_valued_conflict_names_rule_and_both_values() {
        let i = infer(
            "ex:demo a plg:Blueprint; plg:requiresEgress plg:L1; ex:egress plg:L2 . ex:egress rdfs:subPropertyOf plg:requiresEgress .",
        );
        let e = conflicts(&i).unwrap_err();
        assert_eq!(e.code, "PLG-5203");
        assert!(e.message.contains("L1") && e.message.contains("L2") && e.message.contains("R4"));
    }
    #[test]
    fn derived_requirement_strengthens_assertion_and_keeps_r15_origin() {
        let i = infer(
            "ex:demo a plg:Blueprint; plg:requiresEgress plg:L1; plg:uses ex:net . ex:net plg:toolRequiresEgress plg:L2 . plg:L1 plg:levelBelow plg:L2 .",
        );
        let mut resources = onto_project::project(&i.graph).unwrap();
        attach(&i, &mut resources);
        assert_eq!(resources[0]["spec"]["requires"]["egress"], "L2");
        assert_eq!(
            resources[0]["origin"]["spec.requires.egress"]["derivation"]["rule"],
            "R15"
        );
        let i = infer(
            "ex:demo a plg:Blueprint; plg:requiresEgress plg:L2; plg:uses ex:net . ex:net plg:toolRequiresEgress plg:L2 .",
        );
        let mut resources = onto_project::project(&i.graph).unwrap();
        attach(&i, &mut resources);
        assert_eq!(
            resources[0]["origin"]["spec.requires.egress"]["layer"],
            "project"
        );
    }
    #[test]
    fn nested_inferred_value_object_has_precise_path_and_origin() {
        let i = infer(
            "ex:demo a plg:Project;plg:hasClass ex:standard . ex:standard a plg:Class;ex:model \"sonnet\" . ex:model rdfs:subPropertyOf plg:model .",
        );
        let mut resources = onto_project::project(&i.graph).unwrap();
        attach(&i, &mut resources);
        let o = &resources[0]["origin"]["spec.classes.standard.model"];
        assert_eq!(o["layer"], "inferred");
        assert_eq!(o["derivation"]["rule"], "R4");
        assert_eq!(o["keyPath"], "plg:hasClass/plg:model");
        assert!(plugness_ir::origin::invalid_members(o, "onto").is_empty());
    }
    #[test]
    fn single_value_conflicts_are_scoped_to_owning_kind_and_shape_targets() {
        let i = infer(
            "ex:unused plg:requiresEgress plg:L1;ex:egress plg:L2 . ex:egress rdfs:subPropertyOf plg:requiresEgress .",
        );
        assert!(conflicts(&i).is_ok());
        let i = infer(
            "ex:demo a plg:Project;plg:hasClass ex:standard . ex:standard a plg:Class;plg:model \"sonnet\";ex:model \"opus\" . ex:model rdfs:subPropertyOf plg:model .",
        );
        assert_eq!(conflicts(&i).unwrap_err().code, "PLG-5203");
    }
    #[test]
    fn explicit_empty_set_has_container_origin_without_nil_member() {
        let i = infer(
            "ex:worker a plg:Policy;plg:policyExtension <http://www.w3.org/1999/02/22-rdf-syntax-ns#nil> .",
        );
        let mut resources = onto_project::project(&i.graph).unwrap();
        attach(&i, &mut resources);
        let origin = resources[0]["origin"].as_object().unwrap();
        assert!(origin.contains_key("spec.extensions"));
        assert!(
            !origin
                .keys()
                .any(|path| path.starts_with("spec.extensions["))
        );
        assert_eq!(resources[0]["spec"]["extensions"], json!([]));
    }
}
