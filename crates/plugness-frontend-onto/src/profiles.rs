//! Ontology profiles derived deterministically from the embedded neutral packs.
//! Each returned Turtle byte string is hashed as an ontology profile, not YAML.
use onto_graph::{Error, Graph, PLG, RDF, Term, Triple};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
fn error(code: &'static str, msg: impl Into<String>) -> Error {
    Error::new(code, msg, 0, 0)
}
fn value(node: &iac_syntax::Node) -> Value {
    match &node.value {
        iac_syntax::Value::Scalar(s) => match s.kind {
            iac_syntax::ScalarKind::Null => Value::Null,
            iac_syntax::ScalarKind::Boolean(b) => json!(b),
            iac_syntax::ScalarKind::Integer(i) => json!(i),
            _ => json!(s.text),
        },
        iac_syntax::Value::Sequence(a) => Value::Array(a.iter().map(value).collect()),
        iac_syntax::Value::Mapping(m) => Value::Object(
            m.iter()
                .map(|(k, v)| (iac_model::scalar_text(k).unwrap().to_owned(), value(v)))
                .collect(),
        ),
    }
}
pub fn profile(name: &str, version: Option<u64>) -> Result<String, Error> {
    let pack = iac_packs::bundled()
        .get(name, version)
        .map_err(|e| error(e.code, e.message))?;
    let source = pack.descriptor.id.reference();
    let mut graph = Graph::default();
    for (index, document) in pack.documents.iter().enumerate() {
        let kind = iac_model::field(&document.node, "kind")
            .and_then(iac_model::scalar_text)
            .ok_or_else(|| error("PLG-3105", "pack kind"))?;
        let name = iac_model::field(&document.node, "metadata")
            .and_then(|m| iac_model::field(m, "name"))
            .and_then(iac_model::scalar_text)
            .ok_or_else(|| error("PLG-3105", "pack name"))?;
        let mut spec = iac_model::field(&document.node, "spec")
            .map(value)
            .ok_or_else(|| error("PLG-3105", "pack spec"))?;
        // D2 starter explicitly selects its shipped default Domain. YAML's
        // authoring-stage single-domain selection has the same effective value.
        if pack.descriptor.id.name == "starter" && kind == "Project" && name == "pack-defaults" {
            spec["default_domain"] = json!("default");
        }
        let rendered = onto_project::export::render_resource(kind, name, &spec)?;
        let mut part = onto_graph::parse(
            rendered.as_bytes(),
            &format!("{source}/{index}"),
            "https://example.org/pack",
        )?;
        if name == "pack-defaults" {
            let types: Vec<_> = part
                .triples
                .iter()
                .filter(|t| {
                    t.predicate == format!("{RDF}type")
                        && t.object.as_iri() == Some(&format!("{PLG}{kind}"))
                })
                .cloned()
                .collect();
            for t in types {
                part.triples.remove(&t);
                let subject = Term::iri(format!(
                    "https://plugness.dev/onto/profile/{}/{version}#fragment-{kind}",
                    pack.descriptor.id.name,
                    version = pack.descriptor.id.version
                ));
                let old = t.subject;
                let mut remapped = Graph::default();
                for mut triple in part.triples {
                    if triple.subject == old {
                        triple.subject = subject.clone();
                    }
                    if triple.object == old {
                        triple.object = subject.clone();
                    }
                    remapped.insert(triple, None);
                }
                remapped.insert(
                    Triple {
                        subject: subject.clone(),
                        predicate: format!("{RDF}type"),
                        object: Term::iri(format!("{PLG}Fragment")),
                    },
                    None,
                );
                remapped.insert(
                    Triple {
                        subject,
                        predicate: format!("{PLG}fragmentOf"),
                        object: Term::iri(format!("{PLG}{kind}")),
                    },
                    None,
                );
                part = remapped;
            }
        }
        graph.merge(part);
    }
    if !pack.descriptor.uses.is_empty() {
        let content = format!(
            "<{}> <{PLG}includesPack> ( {} ) .",
            source,
            pack.descriptor
                .uses
                .iter()
                .map(|s| format!("<{s}>"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        graph.merge(onto_graph::parse(
            content.as_bytes(),
            &source,
            "https://example.org/pack",
        )?);
    }
    // Neutral packs refer to the shipped host tool catalog. Keep one RDF node
    // per ToolName instead of undeclared exporter-local tool placeholders.
    let remap = |term: &Term| {
        if let Some(name) = term
            .as_iri()
            .and_then(|s| s.strip_prefix("https://example.org/pack/tool#"))
        {
            let local = match name {
                "cmd" => "Cmd",
                "apply_patch" => "ApplyPatch",
                other => other,
            };
            if [
                "Bash",
                "PowerShell",
                "Cmd",
                "Read",
                "Write",
                "Edit",
                "MultiEdit",
                "NotebookEdit",
                "ApplyPatch",
            ]
            .contains(&local)
            {
                return Term::iri(format!("{PLG}{local}"));
            }
        }
        term.clone()
    };
    let mut remapped = Graph::default();
    for triple in graph.triples {
        remapped.insert(
            Triple {
                subject: remap(&triple.subject),
                predicate: triple.predicate,
                object: remap(&triple.object),
            },
            None,
        );
    }
    remapped.insert(
        Triple {
            subject: Term::iri(source),
            predicate: format!("{}imports", onto_graph::OWL),
            object: Term::iri("https://plugness.dev/onto/plg-tools"),
        },
        None,
    );
    Ok(serialize(&remapped))
}
pub fn serialize(graph: &Graph) -> String {
    let blanks: BTreeSet<_> = graph
        .triples
        .iter()
        .flat_map(|t| [&t.subject, &t.object])
        .filter_map(|t| {
            if let Term::Blank(b) = t {
                Some(b.clone())
            } else {
                None
            }
        })
        .collect();
    let blanks: BTreeMap<_, _> = blanks
        .into_iter()
        .enumerate()
        .map(|(i, b)| (b, format!("_:b{i}")))
        .collect();
    let term = |t: &Term| match t {
        Term::Iri(s) => format!("<{s}>"),
        Term::Blank(b) => blanks[b].clone(),
        Term::Literal {
            value,
            datatype,
            language,
        } => {
            let q = serde_json::to_string(value).unwrap();
            if let Some(language) = language {
                format!("{q}@{language}")
            } else {
                format!("{q}^^<{datatype}>")
            }
        }
    };
    let mut lines: Vec<_> = graph
        .triples
        .iter()
        .map(|t| {
            format!(
                "{} <{}> {} .\n",
                term(&t.subject),
                t.predicate,
                term(&t.object)
            )
        })
        .collect();
    lines.sort();
    format!(
        "# Plugness ontology profile; generated from embedded neutral pack.\n{}",
        lines.concat()
    )
}
/// Eject profile resources and editable fragments into the current project.
/// The caller returns a file plan; it never writes or overwrites a destination.
pub fn eject(name: &str, version: Option<u64>) -> Result<Value, Error> {
    let pack = iac_packs::bundled()
        .get(name, version)
        .map_err(|e| error(e.code, e.message))?;
    let root =
        std::env::current_dir().map_err(|_| error("PLG-1004", "project root unavailable"))?;
    let loaded = crate::loader::load(&root)?;
    let project = loaded
        .graph
        .triples
        .iter()
        .find(|t| {
            t.predicate == format!("{RDF}type") && t.object == Term::iri(format!("{PLG}Project"))
        })
        .ok_or_else(|| error("PLG-3113", "project missing"))?;
    let project_name = onto_project::local(&project.subject)?;
    let target = format!("https://example.org/{project_name}");
    let source = pack.descriptor.id.reference();
    let mut ordered = Vec::new();
    expand(&source, &mut BTreeSet::new(), &mut ordered)?;
    let mut graph = Graph::default();
    for (index, reference) in ordered.iter().enumerate() {
        let id = iac_packs::resolver::parse_reference(reference)
            .map_err(|e| error(e.code, e.message))?;
        let text = profile(&id.name, Some(id.version))?;
        let mut part = onto_graph::parse(text.as_bytes(), reference, "https://example.org/pack")?;
        let fragments: Vec<_> = part
            .triples
            .iter()
            .filter(|t| t.predicate == format!("{PLG}fragmentOf"))
            .cloned()
            .collect();
        for declaration in fragments {
            let kind = onto_project::local(&declaration.object)?;
            let target_fragment = Term::iri(format!(
                "https://plugness.dev/onto/profile/{name}/{}#fragment-{kind}",
                pack.descriptor.id.version
            ));
            let layer = copied(
                &part,
                &declaration.subject,
                &target_fragment,
                &format!("eject:{index}"),
            );
            apply_layer(&mut graph, layer, &target_fragment, "Replace")?;
            graph.insert(
                Triple {
                    subject: target_fragment.clone(),
                    predicate: format!("{RDF}type"),
                    object: Term::iri(format!("{PLG}Fragment")),
                },
                None,
            );
            graph.insert(
                Triple {
                    subject: target_fragment,
                    predicate: format!("{PLG}fragmentOf"),
                    object: declaration.object,
                },
                None,
            );
            for triple in subgraph(&part, &declaration.subject).triples {
                part.triples.remove(&triple);
            }
        }
        let dependency_heads: Vec<_> = part
            .triples
            .iter()
            .filter(|t| t.predicate == format!("{PLG}includesPack"))
            .map(|t| t.object.clone())
            .collect();
        part.triples
            .retain(|t| t.predicate != format!("{PLG}includesPack"));
        prune_detached(&mut part, dependency_heads);
        graph.merge(part);
    }
    let remap = |term: &Term| match term {
        Term::Iri(iri) if iri.starts_with("https://example.org/pack") => {
            Term::iri(iri.replacen("https://example.org/pack", &target, 1))
        }
        Term::Iri(iri) if iri.starts_with("https://plugness.dev/onto/profile/") => {
            Term::iri(format!(
                "{target}#{name}-{}",
                iri.rsplit('#').next().unwrap_or("fragment")
            ))
        }
        _ => term.clone(),
    };
    let mut rewritten = Graph::default();
    for t in graph.triples {
        rewritten.insert(
            Triple {
                subject: remap(&t.subject),
                predicate: t.predicate,
                object: remap(&t.object),
            },
            None,
        );
    }
    let mut content = String::new();
    let mut subjects = BTreeSet::new();
    for line in serialize(&rewritten).lines() {
        if line.starts_with('<')
            && subjects.insert(line.split_whitespace().next().unwrap_or("").to_owned())
        {
            content.push_str(&format!("# from: {source}\n"));
        }
        content.push_str(line);
        content.push('\n');
    }
    Ok(
        json!({"files":[{"path":format!(".plugness/onto/ejected/{name}-{}.ttl",pack.descriptor.id.version),"content":content}]}),
    )
}
fn copied(graph: &Graph, root: &Term, target: &Term, scope: &str) -> Graph {
    let remap = |term: &Term| {
        if term == root {
            target.clone()
        } else if let Term::Blank(b) = term {
            Term::Blank(format!("{scope}:{b}"))
        } else {
            term.clone()
        }
    };
    let mut result = Graph::default();
    let mut reachable = BTreeSet::from([root.clone()]);
    let mut queue = vec![root.clone()];
    while let Some(node) = queue.pop() {
        for t in graph.triples.iter().filter(|t| t.subject == node) {
            if matches!(t.object, Term::Blank(_)) && reachable.insert(t.object.clone()) {
                queue.push(t.object.clone());
            }
        }
    }
    for t in &graph.triples {
        if !reachable.contains(&t.subject) {
            continue;
        }
        if &t.subject == root
            && (t.predicate == format!("{RDF}type") || t.predicate == format!("{PLG}fragmentOf"))
        {
            continue;
        }
        let triple = Triple {
            subject: remap(&t.subject),
            predicate: t.predicate.clone(),
            object: remap(&t.object),
        };
        result.insert(triple, graph.positions.get(t).cloned());
    }
    result
}
fn prune_detached(graph: &mut Graph, candidates: Vec<Term>) {
    let mut queue = candidates;
    while let Some(node) = queue.pop() {
        if !matches!(node, Term::Blank(_)) || graph.triples.iter().any(|t| t.object == node) {
            continue;
        }
        let outgoing: Vec<_> = graph
            .triples
            .iter()
            .filter(|t| t.subject == node)
            .cloned()
            .collect();
        for triple in outgoing {
            graph.triples.remove(&triple);
            graph.positions.remove(&triple);
            if matches!(triple.object, Term::Blank(_)) {
                queue.push(triple.object);
            }
        }
    }
}
fn apply_layer(base: &mut Graph, layer: Graph, target: &Term, mode: &str) -> Result<(), Error> {
    let predicates: BTreeSet<_> = layer
        .triples
        .iter()
        .filter(|t| &t.subject == target)
        .map(|t| t.predicate.clone())
        .collect();
    let mut replaced = BTreeSet::new();
    let mut detached = Vec::new();
    let mut generated = Graph::default();
    for predicate in predicates {
        if predicate == format!("{RDF}type") {
            continue;
        }
        let before: Vec<_> = base.objects(target, &predicate).cloned().collect();
        let after: Vec<_> = layer.objects(target, &predicate).cloned().collect();
        // Operator deny rules are additive even when the ordinary resource layer replaces lists.
        let effective = if predicate == format!("{PLG}limitsDenyRules") {
            "Append"
        } else {
            mode
        };
        if effective == "Replace" {
            let old: Vec<_> = base
                .triples
                .iter()
                .filter(|t| &t.subject == target && t.predicate == predicate)
                .cloned()
                .collect();
            for triple in old {
                base.triples.remove(&triple);
                base.positions.remove(&triple);
                detached.push(triple.object);
            }
        } else if !before.is_empty() && !after.is_empty() {
            let list = |g: &Graph, n: &Term| {
                g.objects(n, &format!("{RDF}first")).next().is_some()
                    || n.as_iri() == Some(&format!("{RDF}nil"))
            };
            if before.iter().any(|n| list(base, n)) || after.iter().any(|n| list(&layer, n)) {
                if before.len() != 1 || after.len() != 1 {
                    return Err(error("PLG-5001", "cannot merge list and set"));
                }
                let left = base.list(&before[0])?;
                let right = layer.list(&after[0])?;
                let values: Vec<_> = if effective == "Prepend" {
                    right.into_iter().chain(left).collect()
                } else {
                    left.into_iter().chain(right).collect()
                };
                let old: Vec<_> = base
                    .triples
                    .iter()
                    .filter(|t| &t.subject == target && t.predicate == predicate)
                    .cloned()
                    .collect();
                for triple in old {
                    base.triples.remove(&triple);
                    base.positions.remove(&triple);
                }
                detached.extend(before);
                detached.extend(after);
                replaced.insert(predicate.clone());
                let position = layer
                    .triples
                    .iter()
                    .find(|t| &t.subject == target && t.predicate == predicate)
                    .and_then(|t| layer.positions.get(t))
                    .cloned();
                let scope = format!("merge:{}:{predicate}:{}", target.text(), base.triples.len());
                let mut tail = Term::iri(format!("{RDF}nil"));
                for (index, value) in values.into_iter().enumerate().rev() {
                    let node = Term::Blank(format!("{scope}:{index}"));
                    generated.insert(
                        Triple {
                            subject: node.clone(),
                            predicate: format!("{RDF}first"),
                            object: value,
                        },
                        position.clone(),
                    );
                    generated.insert(
                        Triple {
                            subject: node.clone(),
                            predicate: format!("{RDF}rest"),
                            object: tail,
                        },
                        position.clone(),
                    );
                    tail = node;
                }
                generated.insert(
                    Triple {
                        subject: target.clone(),
                        predicate: predicate.clone(),
                        object: tail,
                    },
                    position,
                );
            }
        }
    }
    for triple in layer.triples {
        if &triple.subject == target && replaced.contains(&triple.predicate) {
            continue;
        }
        let position = layer.positions.get(&triple).cloned();
        base.insert(triple, position);
    }
    base.merge(generated);
    prune_detached(base, detached);
    Ok(())
}
fn expand(
    reference: &str,
    stack: &mut BTreeSet<String>,
    ordered: &mut Vec<String>,
) -> Result<(), Error> {
    let id =
        iac_packs::resolver::parse_reference(reference).map_err(|e| error(e.code, e.message))?;
    if !stack.insert(reference.into()) {
        return Err(error("PLG-1003", "profile cycle"));
    }
    let pack = iac_packs::bundled()
        .get(&id.name, Some(id.version))
        .map_err(|e| error(e.code, e.message))?;
    for dep in &pack.descriptor.uses {
        expand(dep, stack, ordered)?;
    }
    stack.remove(reference);
    if !ordered.iter().any(|s| s == reference) {
        ordered.push(reference.into());
    }
    Ok(())
}
fn mode(source: &Graph, target: &Term) -> Result<String, Error> {
    let mode = onto_project::one(source, target, "merge")?
        .map(|t| onto_project::local(&t).map(str::to_owned))
        .transpose()?
        .unwrap_or_else(|| "Replace".into());
    if !["Replace", "Append", "Prepend"].contains(&mode.as_str()) {
        return Err(error("PLG-3111", "invalid merge mode"));
    }
    Ok(mode)
}
fn subgraph(graph: &Graph, root: &Term) -> Graph {
    let mut result = Graph::default();
    let mut seen = BTreeSet::new();
    let mut queue = vec![root.clone()];
    while let Some(node) = queue.pop() {
        if !seen.insert(node.clone()) {
            continue;
        }
        for triple in graph.triples.iter().filter(|t| t.subject == node) {
            if matches!(triple.object, Term::Blank(_)) {
                queue.push(triple.object.clone());
            }
            result.insert(triple.clone(), graph.positions.get(triple).cloned());
        }
    }
    result
}
pub fn apply(source: Graph, inputs: &mut BTreeMap<String, String>) -> Result<Graph, Error> {
    let type_predicate = format!("{RDF}type");
    let targets: BTreeSet<_> = source
        .triples
        .iter()
        .filter(|t| {
            t.predicate == type_predicate
                && t.object
                    .as_iri()
                    .and_then(|s| s.strip_prefix(PLG))
                    .is_some_and(|s| iac_model::KINDS.contains(&s))
        })
        .map(|t| t.subject.clone())
        .collect();
    let blueprints: Vec<_> = targets
        .iter()
        .filter(|s| source.contains(s, &type_predicate, &Term::iri(format!("{PLG}Blueprint"))))
        .cloned()
        .collect();
    let mut uses: Vec<_> = source
        .triples
        .iter()
        .filter(|t| t.predicate == format!("{PLG}use"))
        .cloned()
        .collect();
    uses.sort_by_key(|t| {
        (
            !source.contains(
                &t.subject,
                &type_predicate,
                &Term::iri(format!("{PLG}Project")),
            ),
            t.subject.clone(),
        )
    });
    let mut combined = Graph::default();
    let mut included = BTreeSet::new();
    let mut project_packs = BTreeSet::new();
    let mut sequence = 0;
    for use_triple in uses {
        if source
            .objects(&use_triple.subject, &format!("{PLG}use"))
            .count()
            != 1
        {
            return Err(error("PLG-3201", "multiple profile lists"));
        }
        let kind = if source.contains(
            &use_triple.subject,
            &type_predicate,
            &Term::iri(format!("{PLG}Project")),
        ) {
            "Project"
        } else if source.contains(
            &use_triple.subject,
            &type_predicate,
            &Term::iri(format!("{PLG}Blueprint")),
        ) {
            "Blueprint"
        } else {
            return Err(error("PLG-3212", "use requires Project or Blueprint"));
        };
        let mut ordered = Vec::new();
        for reference in source.list(&use_triple.object)? {
            if source.contains(
                &reference,
                &type_predicate,
                &Term::iri(format!("{PLG}Fragment")),
            ) {
                ordered.push(
                    reference
                        .as_iri()
                        .ok_or_else(|| error("PLG-1101", "fragment must be named"))?
                        .to_owned(),
                );
                continue;
            }
            expand(
                reference
                    .as_iri()
                    .ok_or_else(|| error("PLG-1101", "profile must be versioned IRI"))?,
                &mut BTreeSet::new(),
                &mut ordered,
            )?;
        }
        for reference in ordered {
            let fragment = Term::iri(&reference);
            if source.contains(
                &fragment,
                &type_predicate,
                &Term::iri(format!("{PLG}Fragment")),
            ) {
                if !source.contains(
                    &fragment,
                    &format!("{PLG}fragmentOf"),
                    &Term::iri(format!("{PLG}{kind}")),
                ) {
                    return Err(error(
                        "PLG-3212",
                        "fragment owner does not match use target",
                    ));
                }
                sequence += 1;
                let layer = copied(
                    &source,
                    &fragment,
                    &use_triple.subject,
                    &format!("fragment:{sequence}"),
                );
                apply_layer(
                    &mut combined,
                    layer,
                    &use_triple.subject,
                    &mode(&source, &use_triple.subject)?,
                )?;
                continue;
            }
            if kind == "Blueprint" && project_packs.contains(&reference) {
                continue;
            }
            let id = iac_packs::resolver::parse_reference(&reference)
                .map_err(|e| error(e.code, e.message))?;
            let pack = iac_packs::bundled()
                .get(&id.name, Some(id.version))
                .map_err(|e| error(e.code, e.message))?;
            if kind == "Blueprint" && pack.descriptor.scope == iac_packs::resolver::Scope::Project {
                return Err(error("PLG-3114", "project-only profile used by Blueprint"));
            }
            let content = profile(&id.name, Some(id.version))?;
            inputs.insert(
                reference.clone(),
                format!("{:x}", Sha256::digest(content.as_bytes())),
            );
            let graph = onto_graph::parse(content.as_bytes(), &reference, &reference)?;
            if included.insert(reference.clone()) {
                combined.merge(graph.clone());
            }
            let mut destinations = vec![(use_triple.subject.clone(), kind)];
            // Neutral project-wide packs also establish Blueprint defaults, as in YAML.
            if kind == "Project" {
                project_packs.insert(reference.clone());
                destinations.extend(blueprints.iter().cloned().map(|node| (node, "Blueprint")));
            }
            for (target, target_kind) in destinations {
                let fragments: Vec<_> = graph
                    .triples
                    .iter()
                    .filter(|t| {
                        t.predicate == format!("{PLG}fragmentOf")
                            && t.object.as_iri() == Some(&format!("{PLG}{target_kind}"))
                    })
                    .map(|t| t.subject.clone())
                    .collect();
                if fragments.len() > 1 {
                    return Err(error(
                        "PLG-3212",
                        format!("{reference} has multiple {target_kind} fragments"),
                    ));
                }
                if let Some(fragment) = fragments.first() {
                    sequence += 1;
                    let layer = copied(&graph, fragment, &target, &format!("fragment:{sequence}"));
                    apply_layer(&mut combined, layer, &target, &mode(&source, &target)?)?;
                }
            }
        }
    }
    // Project resources replace pack defaults by kind/name identity even when
    // their authoring IRIs use the project's namespace (not the pack namespace).
    let mut renames = BTreeMap::new();
    for target in &targets {
        for class in source.objects(target, &type_predicate) {
            let Some(kind) = class
                .as_iri()
                .and_then(|s| s.strip_prefix(PLG))
                .filter(|s| iac_model::KINDS.contains(s))
            else {
                continue;
            };
            let name = onto_project::resource_name(target, kind)?;
            for triple in &combined.triples {
                if triple.predicate == type_predicate
                    && triple.object == *class
                    && triple.subject != *target
                    && onto_project::resource_name(&triple.subject, kind)? == name
                {
                    renames.insert(triple.subject.clone(), target.clone());
                }
            }
        }
    }
    if !renames.is_empty() {
        let mut renamed = Graph::default();
        for t in &combined.triples {
            renamed.insert(
                Triple {
                    subject: renames.get(&t.subject).unwrap_or(&t.subject).clone(),
                    predicate: t.predicate.clone(),
                    object: renames.get(&t.object).unwrap_or(&t.object).clone(),
                },
                combined.positions.get(t).cloned(),
            );
        }
        combined = renamed;
    }
    // Non-resource statements are unioned; resource assertions form the last layer.
    for triple in source
        .triples
        .iter()
        .filter(|t| !targets.contains(&t.subject))
    {
        combined.insert(triple.clone(), source.positions.get(triple).cloned());
    }
    for target in targets {
        apply_layer(
            &mut combined,
            subgraph(&source, &target),
            &target,
            &mode(&source, &target)?,
        )?;
    }
    Ok(combined)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_neutral_pack_produces_parseable_deterministic_turtle() {
        for pack in &iac_packs::bundled().packs {
            let name = &pack.descriptor.id.name;
            let version = Some(pack.descriptor.id.version);
            let bytes = profile(name, version).unwrap();
            assert_eq!(bytes, profile(name, version).unwrap());
            let graph = onto_graph::parse(
                bytes.as_bytes(),
                &pack.descriptor.id.reference(),
                "https://example.org/pack",
            )
            .unwrap();
            assert!(!graph.triples.is_empty());
        }
    }
    #[test]
    fn preset_project_name_can_equal_blueprint_name() {
        for name in [
            "starter",
            "readonly",
            "reviewer",
            "code-worker",
            "net-closed",
            "shield-basic",
            "multi-agent",
        ] {
            let generated = preset(name, &format!("/synthetic/{name}")).unwrap();
            let mut source = Graph::default();
            let mut inputs = BTreeMap::new();
            for file in generated["files"].as_array().unwrap() {
                let path = file["path"].as_str().unwrap();
                let content = file["content"].as_str().unwrap();
                source.merge(
                    onto_graph::parse(content.as_bytes(), path, "https://example.org/pack")
                        .unwrap(),
                );
                inputs.insert(
                    path.to_owned(),
                    plugness_ir::canonical::sha256_hex(content.as_bytes()),
                );
            }
            let mut graph = apply(source, &mut inputs).unwrap();
            graph.merge(onto_infer::builtin_graph(true));
            let result = crate::compile::graph(&graph, &inputs, &"a".repeat(64), None, None, &[]);
            assert!(!result["ir"].is_null(), "{name}: {result}");
            let resources = result["ir"]["resources"].as_array().unwrap();
            assert!(
                resources
                    .iter()
                    .any(|r| r["kind"] == "Project" && r["name"] == name)
            );
        }
    }
    #[test]
    fn starter_fragment_applies_before_project_layer() {
        let source=onto_graph::parse(format!("@prefix plg: <{PLG}> . <https://example.org/p#demo> a plg:Project ; plg:use (<plugness:pack/starter@1>); plg:workcellMode \"copy\" .").as_bytes(),"plugness.onto.ttl","https://example.org/p").unwrap();
        let mut inputs = BTreeMap::from([("plugness.onto.ttl".into(), "b".repeat(64))]);
        let mut graph = apply(source, &mut inputs).unwrap();
        graph.merge(onto_infer::builtin_graph(true));
        let result = crate::compile::graph(&graph, &inputs, &"a".repeat(64), None, None, &[]);
        assert!(!result["ir"].is_null(), "{result}");
        assert!(inputs.contains_key("plugness:pack/starter@1"));
        let resources = result["ir"]["resources"].as_array().unwrap();
        let project = resources.iter().find(|r| r["kind"] == "Project").unwrap();
        assert_eq!(project["spec"]["workcell"]["mode"], "copy");
    }
}

#[cfg(test)]
mod audit_tests {
    use super::*;
    fn parsed(text: &str, source: &str) -> Graph {
        onto_graph::parse(
            format!("@prefix plg: <{PLG}> . @prefix ex: <https://example.org/test#> . {text}")
                .as_bytes(),
            source,
            "https://example.org/test",
        )
        .unwrap()
    }
    #[test]
    fn six_profiles_compile_and_preserve_every_neutral_standalone_resource() {
        for pack in &iac_packs::bundled().packs {
            let source = parsed(
                &format!(
                    "ex:demo a plg:Project;plg:use (<plugness:pack/starter@1> <{}>) . ex:worker a plg:Blueprint;plg:instructions \"work\";plg:uses plg:Read .",
                    pack.descriptor.id.reference()
                ),
                "plugness.onto.ttl",
            );
            let mut inputs = BTreeMap::from([("plugness.onto.ttl".into(), "b".repeat(64))]);
            let mut graph = apply(source, &mut inputs).unwrap();
            graph.merge(onto_infer::builtin_graph(true));
            let result = crate::compile::graph(&graph, &inputs, &"a".repeat(64), None, None, &[]);
            assert!(
                !result["ir"].is_null(),
                "{}: {result}",
                pack.descriptor.id.name
            );
            let resources = result["ir"]["resources"].as_array().unwrap();
            let project = resources.iter().find(|r| r["kind"] == "Project").unwrap();
            assert_eq!(
                project["spec"]["limits"]["deny_rules"]
                    .as_array()
                    .unwrap()
                    .len(),
                6,
                "operator denies must survive {}",
                pack.descriptor.id.name
            );
            for document in &pack.documents {
                let kind = iac_model::field(&document.node, "kind")
                    .and_then(iac_model::scalar_text)
                    .unwrap();
                let name = iac_model::field(&document.node, "metadata")
                    .and_then(|m| iac_model::field(m, "name"))
                    .and_then(iac_model::scalar_text)
                    .unwrap();
                if name == "pack-defaults" {
                    continue;
                }
                let expected = value(iac_model::field(&document.node, "spec").unwrap());
                let actual = resources
                    .iter()
                    .find(|r| r["kind"] == kind && r["name"] == name)
                    .unwrap_or_else(|| panic!("missing {kind}/{name}"));
                let normalize = |v: &Value| {
                    plugness_ir::schema::normalize_spec(kind, name, v, &project["spec"])
                        .unwrap()
                        .value
                };
                assert_eq!(
                    normalize(&actual["spec"]),
                    normalize(&expected),
                    "{} {kind}/{name}",
                    pack.descriptor.id.name
                );
            }
        }
    }
    #[test]
    fn append_merges_every_list_without_orphaning_old_cells() {
        let mut base = parsed(
            "ex:x plg:policies (ex:a);plg:limitsDenyRules (ex:deny-a) .",
            "base",
        );
        let layer = parsed(
            "ex:x plg:policies (ex:b);plg:limitsDenyRules (ex:deny-b);plg:instructions \"work\" .",
            "layer",
        );
        let target = Term::iri("https://example.org/test#x");
        apply_layer(&mut base, layer, &target, "Append").unwrap();
        for property in ["policies", "limitsDenyRules"] {
            let heads: Vec<_> = base
                .objects(&target, &format!("{PLG}{property}"))
                .cloned()
                .collect();
            assert_eq!(heads.len(), 1);
            assert_eq!(base.list(&heads[0]).unwrap().len(), 2);
        }
        assert!(onto_graph::validate_blank_nodes(&base).unwrap().is_empty());
        assert_eq!(
            base.objects(&target, &format!("{PLG}instructions")).count(),
            1
        );
    }
    #[test]
    fn replacement_discards_old_list_tree_and_project_fragment_does_not_leak_between_blueprints() {
        let source = parsed(
            "ex:demo a plg:Project;plg:use (<plugness:pack/starter@1>) . ex:a a plg:Blueprint;plg:use (<plugness:pack/readonly@1>);plg:instructions \"a\";plg:policies () . ex:b a plg:Blueprint;plg:use (<plugness:pack/code-worker@1>);plg:instructions \"b\" .",
            "plugness.onto.ttl",
        );
        let graph = apply(source, &mut BTreeMap::new()).unwrap();
        let a = Term::iri("https://example.org/test#a");
        let b = Term::iri("https://example.org/test#b");
        assert_eq!(
            graph
                .objects(&a, &format!("{PLG}fenceFs"))
                .next()
                .unwrap()
                .text(),
            "read_only"
        );
        assert_eq!(
            graph
                .objects(&b, &format!("{PLG}fenceFs"))
                .next()
                .unwrap()
                .text(),
            "workcell"
        );
        assert!(onto_graph::validate_blank_nodes(&graph).unwrap().is_empty());
    }
}

/// Shared neutral preset definitions generate equivalent authoring files.
pub fn preset(preset: &str, root: &str) -> Result<Value, Error> {
    if let Some(files) = crate::task_presets::init(preset, root) {
        return Ok(files);
    }
    let files =
        iac_packs::presentation::init(preset, root).map_err(|e| error(e.code, e.message))?;
    let mut result = Vec::new();
    for file in files {
        let parsed = iac_syntax::parse(file.content.as_bytes());
        if !parsed.diagnostics.is_empty() {
            return Err(error("PLG-2101", "embedded preset syntax"));
        }
        let mut graph = Graph::default();
        for node in parsed.documents {
            let kind = iac_model::field(&node, "kind")
                .and_then(iac_model::scalar_text)
                .ok_or_else(|| error("PLG-3105", "preset kind"))?;
            let name = iac_model::field(&node, "metadata")
                .and_then(|m| iac_model::field(m, "name"))
                .and_then(iac_model::scalar_text)
                .ok_or_else(|| error("PLG-3105", "preset name"))?;
            let mut spec = value(
                iac_model::field(&node, "spec").ok_or_else(|| error("PLG-3105", "preset spec"))?,
            );
            let uses = spec
                .as_object_mut()
                .unwrap()
                .remove("use")
                .unwrap_or(json!([]));
            if kind == "Project" {
                if let Some(domains) = spec["domains"].as_array_mut() {
                    for domain in domains {
                        if domain.is_string() {
                            *domain = json!({"id":domain.as_str().unwrap()});
                        }
                    }
                }
            }
            let rendered = onto_project::export::render_resource(kind, name, &spec)?;
            let part =
                onto_graph::parse(rendered.as_bytes(), &file.path, "https://example.org/pack")?;
            let mut subject = part
                .triples
                .iter()
                .find(|t| {
                    t.predicate == format!("{RDF}type")
                        && t.object == Term::iri(format!("{PLG}{kind}"))
                })
                .map(|t| t.subject.clone())
                .ok_or_else(|| error("PLG-3105", "preset resource"))?;
            // Per-resource rendering cannot see a same-named Blueprint in a
            // different preset file. Keep the Project in its own namespace.
            let part = if kind == "Project" {
                let previous = subject.clone();
                subject = Term::iri(format!("https://example.org/pack/project#{name}"));
                let mut renamed = Graph::default();
                for triple in part.triples {
                    renamed.insert(
                        Triple {
                            subject: if triple.subject == previous {
                                subject.clone()
                            } else {
                                triple.subject
                            },
                            predicate: triple.predicate,
                            object: if triple.object == previous {
                                subject.clone()
                            } else {
                                triple.object
                            },
                        },
                        None,
                    );
                }
                renamed
            } else {
                part
            };
            graph.merge(part);
            if !uses.as_array().unwrap().is_empty() {
                let text = format!(
                    "<{}> <{PLG}use> ( {} ) .",
                    subject.text(),
                    uses.as_array()
                        .unwrap()
                        .iter()
                        .map(|v| format!("<{}>", v.as_str().unwrap()))
                        .collect::<Vec<_>>()
                        .join(" ")
                );
                graph.merge(onto_graph::parse(
                    text.as_bytes(),
                    &format!("{}/use/{name}", file.path),
                    "https://example.org/pack",
                )?);
            }
            if kind == "Project" {
                graph.insert(
                    Triple {
                        subject,
                        predicate: format!("{}imports", onto_graph::OWL),
                        object: Term::iri("https://plugness.dev/onto/plg-tools"),
                    },
                    None,
                );
            }
        }
        let remap = |term: &Term| {
            if let Some(name) = term
                .as_iri()
                .and_then(|s| s.strip_prefix("https://example.org/pack/tool#"))
            {
                Term::iri(format!(
                    "{PLG}{}",
                    match name {
                        "cmd" => "Cmd",
                        "apply_patch" => "ApplyPatch",
                        other => other,
                    }
                ))
            } else {
                term.clone()
            }
        };
        let mut mapped = Graph::default();
        for triple in graph.triples {
            mapped.insert(
                Triple {
                    subject: remap(&triple.subject),
                    predicate: triple.predicate,
                    object: remap(&triple.object),
                },
                None,
            );
        }
        let path = if file.path == "plugness.yaml" {
            "plugness.onto.ttl".into()
        } else {
            format!(
                ".plugness/onto/{}.ttl",
                file.path
                    .trim_start_matches(".plugness/")
                    .trim_end_matches(".yaml")
            )
        };
        result.push(json!({"path":path,"content":serialize(&mapped)}));
    }
    Ok(json!({"files":result}))
}
