//! Pure shape checks and the bounded SHACL subset used by project invariants.
pub mod structural;
use onto_graph::{Error, Graph, PLG, RDF, Term, XSD};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
pub const SH: &str = "http://www.w3.org/ns/shacl#";
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Pre,
    Post,
    PostShapes,
    Invariants,
}
fn mapping() -> &'static Vec<Value> {
    static DATA: OnceLock<Vec<Value>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../../plugness-onto/contracts/projection-fields.json")).unwrap()
    })
}
fn values(graph: &Graph, node: &Term, namespace: &str, name: &str) -> Vec<Term> {
    graph
        .objects(node, &format!("{namespace}{name}"))
        .cloned()
        .collect()
}
fn first(graph: &Graph, node: &Term, name: &str) -> Option<Term> {
    values(graph, node, SH, name).into_iter().next()
}
fn error(graph: &Graph, node: &Term, code: &'static str, message: impl Into<String>) -> Error {
    let position = graph
        .triples
        .iter()
        .filter(|t| &t.subject == node)
        .find_map(|t| graph.positions.get(t));
    let (line, column) = position.map(|p| (p.line, p.column)).unwrap_or((0, 0));
    let message = message.into();
    Error::new(
        code,
        if code == "PLG-3203" {
            message
        } else {
            format!("{}: {}", node.text(), message)
        },
        line,
        column,
    )
}
fn typed(graph: &Graph, node: &Term, class: &Term) -> bool {
    graph.contains(node, &format!("{RDF}type"), class)
}
fn number(term: &Term) -> Option<f64> {
    match term {
        Term::Literal {
            value,
            datatype,
            language: None,
        } if datatype.starts_with(XSD) => value.parse().ok(),
        _ => None,
    }
}
fn count(graph: &Graph, shape: &Term, key: &str) -> Result<Option<usize>, Error> {
    first(graph, shape, key)
        .map(|t| {
            t.text().parse::<usize>().map_err(|_| {
                error(
                    graph,
                    shape,
                    "PLG-3106",
                    "SHACL count must be nonnegative integer",
                )
            })
        })
        .transpose()
}
fn path(graph: &Graph, focus: &Term, path: &Term, depth: usize) -> Result<Vec<Term>, Error> {
    if depth > 64 {
        return Err(error(graph, path, "PLG-2006", "SHACL path depth exceeded"));
    }
    if let Term::Iri(p) = path {
        return Ok(graph.objects(focus, p).cloned().collect());
    }
    if let Some(inverse) = first(graph, path, "inversePath") {
        if let Term::Iri(p) = inverse {
            return Ok(graph
                .triples
                .iter()
                .filter(|t| t.predicate == p && &t.object == focus)
                .map(|t| t.subject.clone())
                .collect());
        }
        return Err(error(
            graph,
            path,
            "PLG-5202",
            "inverse path must be predicate",
        ));
    }
    if let Some(alternative) = first(graph, path, "alternativePath") {
        let mut values = BTreeSet::new();
        for part in graph.list(&alternative)? {
            values.extend(self::path(graph, focus, &part, depth + 1)?);
        }
        return Ok(values.into_iter().collect());
    }
    let sequence = graph.list(path)?;
    if sequence.is_empty() {
        return Err(error(graph, path, "PLG-3205", "empty sequence path"));
    }
    let mut current = BTreeSet::from([focus.clone()]);
    for part in sequence {
        let mut next = BTreeSet::new();
        for node in current {
            next.extend(self::path(graph, &node, &part, depth + 1)?);
        }
        current = next;
    }
    Ok(current.into_iter().collect())
}
fn conforms(graph: &Graph, focus: &Term, shape: &Term, depth: usize) -> Result<bool, Error> {
    if depth > 64 {
        return Err(error(
            graph,
            shape,
            "PLG-2006",
            "recursive SHACL shape depth exceeded",
        ));
    }
    let supported = [
        "path",
        "targetClass",
        "targetNode",
        "targetSubjectsOf",
        "class",
        "datatype",
        "nodeKind",
        "minCount",
        "maxCount",
        "minLength",
        "maxLength",
        "pattern",
        "minInclusive",
        "maxInclusive",
        "in",
        "hasValue",
        "lessThanOrEquals",
        "node",
        "property",
        "and",
        "or",
        "not",
        "xone",
        "qualifiedValueShape",
        "qualifiedMinCount",
        "qualifiedMaxCount",
        "closed",
        "ignoredProperties",
        "message",
        "severity",
        "name",
        "description",
        "deactivated",
    ];
    for t in graph.triples.iter().filter(|t| &t.subject == shape) {
        if t.predicate
            .strip_prefix(SH)
            .is_some_and(|p| !supported.contains(&p))
        {
            return Err(error(
                graph,
                shape,
                "PLG-5202",
                format!("unsupported SHACL component {}", t.predicate),
            ));
        }
    }
    if first(graph, shape, "deactivated").is_some_and(|v| v.text() == "true") {
        return Ok(true);
    }
    let values = if let Some(p) = first(graph, shape, "path") {
        path(graph, focus, &p, 0)?
    } else {
        vec![focus.clone()]
    };
    if count(graph, shape, "minCount")?.is_some_and(|n| values.len() < n)
        || count(graph, shape, "maxCount")?.is_some_and(|n| values.len() > n)
    {
        return Ok(false);
    }
    if let Some(wanted) = first(graph, shape, "hasValue") {
        if !values.contains(&wanted) {
            return Ok(false);
        }
    }
    let allowed = first(graph, shape, "in")
        .map(|head| graph.list(&head))
        .transpose()?;
    let pattern = first(graph, shape, "pattern")
        .map(|p| {
            regex::RegexBuilder::new(p.text())
                .size_limit(1_048_576)
                .build()
                .map_err(|_| error(graph, shape, "PLG-3107", "invalid SHACL regex"))
        })
        .transpose()?;
    for value in &values {
        if let Some(class) = first(graph, shape, "class") {
            if !typed(graph, value, &class) {
                return Ok(false);
            }
        }
        if let Some(datatype) = first(graph, shape, "datatype") {
            if !matches!(value,Term::Literal{datatype:d,..} if Some(d.as_str())==datatype.as_iri())
            {
                return Ok(false);
            }
        }
        if let Some(kind) = first(graph, shape, "nodeKind") {
            let valid = match kind.as_iri().and_then(|s| s.strip_prefix(SH)) {
                Some("IRI") => matches!(value, Term::Iri(_)),
                Some("BlankNode") => matches!(value, Term::Blank(_)),
                Some("Literal") => matches!(value, Term::Literal { .. }),
                Some("BlankNodeOrIRI") => !matches!(value, Term::Literal { .. }),
                Some("BlankNodeOrLiteral") => !matches!(value, Term::Iri(_)),
                Some("IRIOrLiteral") => !matches!(value, Term::Blank(_)),
                _ => return Err(error(graph, shape, "PLG-5202", "invalid node kind")),
            };
            if !valid {
                return Ok(false);
            }
        }
        if count(graph, shape, "minLength")?.is_some_and(|n| value.text().chars().count() < n)
            || count(graph, shape, "maxLength")?.is_some_and(|n| value.text().chars().count() > n)
        {
            return Ok(false);
        }
        if pattern.as_ref().is_some_and(|p| !p.is_match(value.text()))
            || allowed.as_ref().is_some_and(|a| !a.contains(value))
        {
            return Ok(false);
        }
        for (key, min) in [("minInclusive", true), ("maxInclusive", false)] {
            if let Some(bound) = first(graph, shape, key) {
                let Some((actual, bound)) = number(value).zip(number(&bound)) else {
                    return Ok(false);
                };
                if if min { actual < bound } else { actual > bound } {
                    return Ok(false);
                }
            }
        }
        if let Some(other) = first(graph, shape, "lessThanOrEquals") {
            let Term::Iri(p) = other else {
                return Err(error(
                    graph,
                    shape,
                    "PLG-5202",
                    "comparison path must be IRI",
                ));
            };
            for other in graph.objects(focus, &p) {
                let Some((a, b)) = number(value).zip(number(other)) else {
                    return Ok(false);
                };
                if a > b {
                    return Ok(false);
                }
            }
        }
        if let Some(nested) = first(graph, shape, "node") {
            if !conforms(graph, value, &nested, depth + 1)? {
                return Ok(false);
            }
        }
        for property in values_for_properties(graph, shape) {
            if !conforms(graph, value, &property, depth + 1)? {
                return Ok(false);
            }
        }
        for (op, key) in [(0, "and"), (1, "or"), (2, "xone")] {
            if let Some(head) = first(graph, shape, key) {
                let children = graph.list(&head)?;
                let mut passed = 0;
                for child in &children {
                    passed += usize::from(conforms(graph, value, child, depth + 1)?);
                }
                if match op {
                    0 => passed != children.len(),
                    1 => passed == 0,
                    _ => passed != 1,
                } {
                    return Ok(false);
                }
            }
        }
        if let Some(nested) = first(graph, shape, "not") {
            if conforms(graph, value, &nested, depth + 1)? {
                return Ok(false);
            }
        }
    }
    if let Some(qualified) = first(graph, shape, "qualifiedValueShape") {
        let mut count_value = 0;
        for value in &values {
            count_value += usize::from(conforms(graph, value, &qualified, depth + 1)?);
        }
        if count(graph, shape, "qualifiedMinCount")?.is_some_and(|n| count_value < n)
            || count(graph, shape, "qualifiedMaxCount")?.is_some_and(|n| count_value > n)
        {
            return Ok(false);
        }
    }
    if first(graph, shape, "closed").is_some_and(|v| v.text() == "true") {
        let mut allowed = BTreeSet::new();
        for property in values_for_properties(graph, shape) {
            if let Some(Term::Iri(p)) = first(graph, &property, "path") {
                allowed.insert(p);
            }
        }
        if let Some(head) = first(graph, shape, "ignoredProperties") {
            for term in graph.list(&head)? {
                if let Term::Iri(p) = term {
                    allowed.insert(p);
                }
            }
        }
        for value in &values {
            if graph
                .triples
                .iter()
                .any(|t| &t.subject == value && !allowed.contains(&t.predicate))
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
fn values_for_properties(graph: &Graph, shape: &Term) -> Vec<Term> {
    values(graph, shape, SH, "property")
}
/// Run the enabled invariant set; returns warnings separately from all errors.
pub fn check(graph: &Graph, phase: Phase) -> Result<Vec<Error>, Vec<Error>> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    if matches!(phase, Phase::Pre | Phase::PostShapes) {
        errors.extend(structural::check(graph));
        if phase == Phase::Pre {
            match onto_graph::validate_blank_nodes(graph) {
                Ok(w) => warnings.extend(w),
                Err(e) => errors.push(e),
            }
        }
        let mut identities = BTreeMap::new();
        let kinds: BTreeSet<_> = mapping()
            .iter()
            .filter_map(|r| r["kind"].as_str())
            .collect();
        for t in graph
            .triples
            .iter()
            .filter(|t| t.predicate == format!("{RDF}type"))
        {
            let Some(kind) = t
                .object
                .as_iri()
                .and_then(|s| s.strip_prefix(PLG))
                .filter(|s| kinds.contains(s))
            else {
                continue;
            };
            let Some(iri) = t.subject.as_iri() else {
                continue;
            };
            let local = iri
                .rsplit_once('#')
                .or_else(|| iri.rsplit_once('/'))
                .map(|(_, n)| n)
                .unwrap_or(iri);
            let name = if let Some((name, suffix)) = local.split_once("__") {
                if suffix != kind.to_ascii_lowercase() {
                    errors.push(error(
                        graph,
                        &t.subject,
                        "PLG-3108",
                        "kind suffix differs from resource kind",
                    ));
                }
                name
            } else {
                local
            };
            if name.is_empty()
                || name.len() > 64
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || name.starts_with('-')
            {
                errors.push(error(
                    graph,
                    &t.subject,
                    "PLG-3108",
                    "invalid resource name",
                ));
            }
            if let Some(previous) = identities.insert((kind, name), &t.subject) {
                if previous != &t.subject {
                    errors.push(error(
                        graph,
                        &t.subject,
                        "PLG-3109",
                        "duplicate kind and name",
                    ));
                }
            }
            let rows: Vec<_> = mapping()
                .iter()
                .filter(|r| {
                    r["kind"] == kind
                        && r["paths"].as_array().is_some_and(|p| {
                            p.iter().any(|p| {
                                p.as_str()
                                    .is_some_and(|p| !p.contains("[]") && !p.contains("{}"))
                            })
                        })
                })
                .collect();
            let mut allowed: BTreeSet<&str> = rows
                .iter()
                .flat_map(|r| {
                    r["terms"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                })
                .collect();
            let known_terms = onto_project::known_terms(kind);
            allowed.extend(known_terms.iter().map(String::as_str));
            allowed.extend([
                "description",
                "use",
                "include",
                "merge",
                "inheritsFrom",
                "groundedPolicyAt",
                "enableInvariant",
                "instructionsFile",
                "requiredFields",
                "canEffect",
                "canTouch",
                "derivedRequiresEgress",
                "derivedRequiresFence",
                "derivedRequiresPolicy",
                "delegatesTo",
                "reaches",
                "canReachEffect",
                "hasMember",
            ]);
            // A multi-kind node may legally carry properties from either kind.
            for other in graph.objects(&t.subject, &format!("{RDF}type")) {
                if let Some(other) = other.as_iri().and_then(|s| s.strip_prefix(PLG)) {
                    for row in mapping().iter().filter(|r| r["kind"] == other) {
                        for term in row["terms"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(Value::as_str)
                        {
                            allowed.insert(term);
                        }
                    }
                }
            }
            for property in graph.triples.iter().filter(|p| p.subject == t.subject) {
                if let Some(name) = property.predicate.strip_prefix(PLG) {
                    if !allowed.contains(name) {
                        errors.push(error(
                            graph,
                            &t.subject,
                            "PLG-3104",
                            format!("unknown {kind} property {name}"),
                        ));
                    }
                }
            }
            for row in rows {
                if row["terms"].as_array().is_none_or(|a| a.len() != 1) {
                    continue;
                }
                let term = row["terms"][0].as_str().unwrap();
                let found = values(graph, &t.subject, PLG, term);
                let card = row["card"].as_str().unwrap_or("");
                // Cardinality is executed from the embedded structural shapes.
                // Keep representation/list checks here, without duplicate errors.
                if row["termKind"] == "LP" {
                    for head in &found {
                        if graph.list(head).is_err() {
                            errors.push(error(
                                graph,
                                &t.subject,
                                "PLG-3205",
                                format!("malformed list {term}"),
                            ));
                        }
                    }
                } else if card.starts_with("0..*") || card.starts_with("1..*") {
                    for value in &found {
                        if graph
                            .objects(value, &format!("{RDF}first"))
                            .next()
                            .is_some()
                        {
                            errors.push(error(
                                graph,
                                &t.subject,
                                "PLG-3106",
                                format!("set property {term} must not be an RDF list"),
                            ));
                        }
                    }
                }
            }
        }
    }
    if matches!(phase, Phase::Post | Phase::Invariants) {
        let enabled: BTreeSet<Term> = graph
            .triples
            .iter()
            .filter(|t| {
                t.predicate == format!("{PLG}enableInvariant")
                    && typed(graph, &t.subject, &Term::iri(format!("{PLG}Project")))
            })
            .map(|t| t.object.clone())
            .collect();
        for invariant in enabled {
            if !typed(graph, &invariant, &Term::iri(format!("{PLG}Invariant"))) {
                errors.push(error(
                    graph,
                    &invariant,
                    "PLG-4001",
                    "enabled IRI is not an invariant",
                ));
                continue;
            }
            if let Err(e) = validate_shape(graph, &invariant, &mut BTreeSet::new(), 0) {
                errors.push(e);
                continue;
            }
            let mut focuses: BTreeSet<Term> = values(graph, &invariant, SH, "targetNode")
                .into_iter()
                .collect();
            for class in values(graph, &invariant, SH, "targetClass") {
                focuses.extend(
                    graph
                        .triples
                        .iter()
                        .filter(|t| t.predicate == format!("{RDF}type") && t.object == class)
                        .map(|t| t.subject.clone()),
                );
            }
            for predicate in values(graph, &invariant, SH, "targetSubjectsOf") {
                if let Term::Iri(p) = predicate {
                    focuses.extend(
                        graph
                            .triples
                            .iter()
                            .filter(|t| t.predicate == p)
                            .map(|t| t.subject.clone()),
                    );
                }
            }
            for focus in focuses {
                match conforms(graph, &focus, &invariant, 0) {
                    Ok(true) => {}
                    Ok(false) => {
                        let mut diagnostic = error(
                            graph,
                            &focus,
                            "PLG-3203",
                            format!(
                                "invariant \"{}\" violated at {}{}",
                                invariant_name(graph, &invariant),
                                focus.text(),
                                first(graph, &invariant, "message")
                                    .map(|m| format!(": {}", m.text()))
                                    .unwrap_or_default()
                            ),
                        );
                        let owner = focus_owner(graph, &focus);
                        diagnostic.subject = owner.as_iri().map(str::to_owned);
                        if let Some(p) = graph
                            .triples
                            .iter()
                            .filter(|t| t.subject == owner)
                            .filter_map(|t| graph.positions.get(t))
                            .filter(|p| !p.source.starts_with("plugness:"))
                            .min_by_key(|p| (&p.source, p.line, p.column))
                        {
                            diagnostic.file = Some(p.source.clone());
                            diagnostic.line = p.line;
                            diagnostic.column = p.column;
                        }
                        if first(graph, &invariant, "severity").is_some_and(|s| {
                            matches!(
                                s.as_iri().and_then(|v| v.strip_prefix(SH)),
                                Some("Warning" | "Info")
                            )
                        }) {
                            diagnostic.severity = Some("warning");
                            warnings.push(diagnostic);
                        } else {
                            errors.push(diagnostic);
                        }
                    }
                    Err(e) => errors.push(e),
                }
            }
        }
    }
    errors.sort_by(|a, b| a.message.cmp(&b.message));
    warnings.sort_by(|a, b| a.message.cmp(&b.message));
    if errors.is_empty() {
        Ok(warnings)
    } else {
        errors.extend(warnings);
        errors.sort_by(|a, b| a.message.cmp(&b.message));
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn graph(tail: &str) -> Graph {
        onto_graph::parse(format!("@prefix : <https://ex/> . @prefix plg: <{PLG}> . @prefix sh: <{SH}> . @prefix xsd: <{XSD}> . {tail}").as_bytes(),"test.ttl","https://ex/").unwrap()
    }
    #[test]
    fn enabled_shape_checks_nested_and_qualified_constraints() {
        let source = graph(
            ":project a plg:Project; plg:enableInvariant :limit . :worker a plg:Blueprint; plg:turns 10, 20 . :limit a sh:NodeShape,plg:Invariant; sh:targetClass plg:Blueprint; sh:property [sh:path plg:turns;sh:datatype xsd:integer;sh:qualifiedValueShape [sh:minInclusive 15];sh:qualifiedMinCount 1;sh:maxCount 2] .",
        );
        assert!(check(&source, Phase::Post).is_ok());
        let mut bad = source.clone();
        bad.triples.insert(onto_graph::Triple {
            subject: Term::iri("https://ex/worker"),
            predicate: format!("{PLG}turns"),
            object: Term::literal("30", format!("{XSD}integer")),
        });
        let errors = check(&bad, Phase::Post).unwrap_err();
        assert_eq!(errors[0].code, "PLG-3203");
    }
    #[test]
    fn disabled_shapes_do_not_run_and_unsupported_never_passes() {
        let source = graph(
            ":worker a plg:Blueprint . :limit a sh:NodeShape,plg:Invariant;sh:targetClass plg:Blueprint;sh:sparql \"ASK{}\" .",
        );
        assert!(check(&source, Phase::Post).is_ok());
        let mut enabled = source;
        enabled.merge(graph(":project a plg:Project ."));
        enabled.triples.insert(onto_graph::Triple {
            subject: Term::iri("https://ex/project"),
            predicate: format!("{PLG}enableInvariant"),
            object: Term::iri("https://ex/limit"),
        });
        assert_eq!(
            check(&enabled, Phase::Post).unwrap_err()[0].code,
            "PLG-5202"
        );
    }
    #[test]
    fn sequence_alternative_inverse_paths_and_closed_shapes() {
        let source = graph(
            ":project a plg:Project; plg:enableInvariant :shape . :a plg:next :b . :b plg:value \"ok\" . :shape a plg:Invariant; sh:targetNode :a; sh:property [sh:path (plg:next plg:value); sh:hasValue \"ok\"] .",
        );
        assert!(check(&source, Phase::Post).is_ok());
        let source = graph(
            ":project a plg:Project; plg:enableInvariant :shape . :a plg:next :b . :shape a plg:Invariant; sh:targetNode :b; sh:property [sh:path [sh:inversePath plg:next]; sh:hasValue :a] .",
        );
        assert!(check(&source, Phase::Post).is_ok());
    }
}

/// Embedded invariant library; enabling remains an explicit Project choice.
pub fn builtin_graph() -> Graph {
    onto_graph::parse(
        include_bytes!("../../../plugness-onto/invariants/builtin.ttl"),
        "plugness:invariants",
        "https://plugness.dev/onto/invariant/",
    )
    .expect("embedded invariant library")
}

#[cfg(test)]
mod library_tests {
    use super::*;
    #[test]
    fn embedded_library_has_thirteen_invariants_and_runs_on_derived_graph() {
        let mut graph = builtin_graph();
        let count = graph
            .triples
            .iter()
            .filter(|t| {
                t.predicate == format!("{RDF}type")
                    && t.object == Term::iri(format!("{PLG}Invariant"))
            })
            .count();
        assert_eq!(count, 13);
        let project=onto_graph::parse(format!("@prefix : <https://ex/> . @prefix plg: <{PLG}> . :p a plg:Project; plg:enableInvariant <https://plugness.dev/onto/invariant/secret-no-web> . :worker a plg:Blueprint;plg:canTouch plg:DataSecret;plg:web \"on\" .").as_bytes(),"project.ttl","https://ex/").unwrap();
        graph.merge(project);
        assert_eq!(check(&graph, Phase::Post).unwrap_err()[0].code, "PLG-3203");
        graph.triples.retain(|t| t.predicate != format!("{PLG}web"));
        assert!(check(&graph, Phase::Post).is_ok());
    }
    #[test]
    fn resource_typo_and_list_for_set_fail_before_projection() {
        let graph=onto_graph::parse(format!("@prefix : <https://ex/> . @prefix plg: <{PLG}> . :worker a plg:Blueprint;plg:instructions \"work\";plg:uses (plg:Read);plg:toools plg:Read .").as_bytes(),"project.ttl","https://ex/").unwrap();
        let errors = check(&graph, Phase::Pre).unwrap_err();
        assert!(errors.iter().any(|e| e.code == "PLG-3104"));
        assert!(errors.iter().any(|e| e.code == "PLG-3106"));
    }
}
fn invariant_name(graph: &Graph, shape: &Term) -> String {
    graph
        .objects(shape, &format!("{PLG}invariantName"))
        .next()
        .map(|v| v.text().to_owned())
        .unwrap_or_else(|| {
            shape
                .text()
                .rsplit(['#', '/'])
                .next()
                .unwrap_or(shape.text())
                .to_owned()
        })
}
fn focus_owner(graph: &Graph, focus: &Term) -> Term {
    let mut current = focus.clone();
    let mut seen = BTreeSet::new();
    while matches!(current, Term::Blank(_)) && seen.insert(current.clone()) {
        let Some(parent) = graph
            .triples
            .iter()
            .find(|t| t.object == current)
            .map(|t| t.subject.clone())
        else {
            break;
        };
        current = parent;
    }
    current
}
/// Validate the entire enabled shape before evaluating any focus, including unreachable branches.
pub fn validate_shape(
    graph: &Graph,
    shape: &Term,
    seen: &mut BTreeSet<Term>,
    depth: usize,
) -> Result<(), Error> {
    if depth > 64 {
        return Err(error(
            graph,
            shape,
            "PLG-5202",
            "recursive SHACL definition exceeds limit",
        ));
    }
    if !seen.insert(shape.clone()) {
        return Ok(());
    }
    let supported = [
        "path",
        "targetClass",
        "targetNode",
        "targetSubjectsOf",
        "class",
        "datatype",
        "nodeKind",
        "minCount",
        "maxCount",
        "minLength",
        "maxLength",
        "pattern",
        "minInclusive",
        "maxInclusive",
        "in",
        "hasValue",
        "lessThanOrEquals",
        "node",
        "property",
        "and",
        "or",
        "not",
        "xone",
        "qualifiedValueShape",
        "qualifiedMinCount",
        "qualifiedMaxCount",
        "closed",
        "ignoredProperties",
        "message",
        "severity",
        "name",
        "description",
        "deactivated",
        "inversePath",
        "alternativePath",
    ];
    for t in graph.triples.iter().filter(|t| &t.subject == shape) {
        if let Some(p) = t.predicate.strip_prefix(SH) {
            if !supported.contains(&p) {
                return Err(error(
                    graph,
                    shape,
                    "PLG-5202",
                    format!("unsupported SHACL component {}", t.predicate),
                ));
            }
            if ["node", "property", "not", "qualifiedValueShape", "path"].contains(&p)
                && !matches!(t.object, Term::Literal { .. })
            {
                validate_shape(graph, &t.object, seen, depth + 1)?;
            }
            if ["and", "or", "xone"].contains(&p) {
                for child in graph.list(&t.object)? {
                    validate_shape(graph, &child, seen, depth + 1)?;
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod corpus_tests {
    use super::*;
    #[test]
    fn thirteen_shipped_invariants_have_positive_and_negative_cases() {
        let lib = builtin_graph();
        let names: Vec<_> = lib
            .triples
            .iter()
            .filter(|t| {
                t.predicate == format!("{RDF}type")
                    && t.object == Term::iri(format!("{PLG}Invariant"))
            })
            .map(|t| invariant_name(&lib, &t.subject))
            .collect();
        assert_eq!(names.len(), 13);
        for name in names {
            for valid in [true, false] {
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
                    "../../plugness-onto/corpus/invariants/{name}/{}/project.ttl",
                    if valid { "valid" } else { "invalid" }
                ));
                let mut g = onto_graph::parse(
                    &std::fs::read(path).unwrap(),
                    "project.ttl",
                    "https://example.test/",
                )
                .unwrap();
                g.merge(lib.clone());
                let before = g.triples.clone();
                let result = check(&g, Phase::Invariants);
                assert_eq!(result.is_ok(), valid, "{name}: {result:?}");
                assert_eq!(before, g.triples);
                if !valid {
                    let errors = result.unwrap_err();
                    assert!(errors.iter().all(|e| e.code == "PLG-3203"));
                    assert_eq!(errors[0].file.as_deref(), Some("project.ttl"));
                    assert_eq!(
                        errors[0].subject.as_deref(),
                        Some("https://example.test/focus")
                    );
                }
            }
        }
    }
    #[test]
    fn unsupported_shape_rejected_without_targets_and_info_is_warning() {
        let text = format!(
            "@prefix : <https://ex/> . @prefix plg: <{PLG}> . @prefix sh: <{SH}> . :p a plg:Project;plg:enableInvariant :inv . :inv a plg:Invariant;sh:targetClass :Absent;sh:or ( [ sh:sparql \"ASK {{}}\" ] ) ."
        );
        let g = onto_graph::parse(text.as_bytes(), "project.ttl", "https://ex/").unwrap();
        assert_eq!(
            check(&g, Phase::Invariants).unwrap_err()[0].code,
            "PLG-5202"
        );
        let text = format!(
            "@prefix : <https://ex/> . @prefix plg: <{PLG}> . @prefix sh: <{SH}> . :p a plg:Project;plg:enableInvariant :inv . :focus a :Class . :inv a plg:Invariant;sh:targetClass :Class;sh:severity sh:Info;sh:property [sh:path :missing;sh:minCount 1] ."
        );
        let g = onto_graph::parse(text.as_bytes(), "project.ttl", "https://ex/").unwrap();
        assert_eq!(check(&g, Phase::Invariants).unwrap().len(), 1);
    }
}

/// Names of project-declared invariants that are intentionally not enabled.
/// The caller may print these as informational stderr messages; this API is pure.
pub fn inactive_invariants(graph: &Graph) -> Vec<String> {
    let enabled: BTreeSet<_> = graph
        .triples
        .iter()
        .filter(|t| {
            t.predicate == format!("{PLG}enableInvariant")
                && typed(graph, &t.subject, &Term::iri(format!("{PLG}Project")))
        })
        .map(|t| t.object.clone())
        .collect();
    let mut names: BTreeSet<_> = BTreeSet::new();
    for t in &graph.triples {
        if t.predicate == format!("{RDF}type")
            && t.object == Term::iri(format!("{PLG}Invariant"))
            && !enabled.contains(&t.subject)
            && graph
                .positions
                .get(t)
                .is_some_and(|p| !p.source.starts_with("plugness:"))
        {
            names.insert(invariant_name(graph, &t.subject));
        }
    }
    names.into_iter().collect()
}
#[cfg(test)]
mod exact_cases {
    use super::*;
    fn graph(text: &str) -> Graph {
        let prefix = format!(
            "@prefix : <https://ex/> . @prefix plg: <{PLG}> . @prefix sh: <{SH}> . @prefix inv: <https://plugness.dev/onto/invariant/> . "
        );
        let mut g = onto_graph::parse(
            format!("{prefix}{text}").as_bytes(),
            "blueprints.ttl",
            "https://ex/",
        )
        .unwrap();
        g.merge(builtin_graph());
        g
    }
    #[test]
    fn tc146_enabled_unknown_and_inactive_project_shapes() {
        let g = graph(
            ":p a plg:Project . :myinv a sh:NodeShape, plg:Invariant;sh:targetClass plg:Blueprint .",
        );
        assert_eq!(inactive_invariants(&g), vec!["myinv"]);
        assert!(check(&g, Phase::Invariants).unwrap().is_empty());
        let g = graph(":p a plg:Project;plg:enableInvariant inv:nosuch .");
        assert_eq!(
            check(&g, Phase::Invariants).unwrap_err()[0].code,
            "PLG-4001"
        );
    }
    #[test]
    fn tc147_derived_facts_and_tc150_shell_shorthand() {
        let mut g = graph(
            ":p a plg:Project;plg:enableInvariant inv:secret-no-network-tool . :coder a plg:Blueprint;plg:uses :mail . :mail a plg:NetworkTool,plg:SecretBearingTool .",
        );
        g.merge(onto_infer::builtin_graph(true));
        assert!(
            !g.triples
                .iter()
                .any(|t| t.predicate == format!("{PLG}canTouch"))
        );
        let both = onto_infer::infer(&g, false).unwrap().graph;
        let errors = check(&both, Phase::Invariants).unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].subject.as_deref(), Some("https://ex/coder"));
        let mut g = graph(
            ":p a plg:Project;plg:enableInvariant inv:no-unconditional-shell-allow . :ra a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Allow . :rb a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Allow;plg:matchArgv (\"git\" \"status\") . :rc a plg:Rule;plg:appliesTo plg:Read;plg:decide plg:Allow .",
        );
        g.merge(onto_infer::builtin_graph(true));
        let both = onto_infer::infer(&g, false).unwrap().graph;
        let errors = check(&both, Phase::Invariants).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].subject.as_deref(), Some("https://ex/ra"));
    }
    #[test]
    fn tc152_error_and_warning_reports_keep_all_positions_and_order() {
        let g = graph(
            ":p a plg:Project;plg:enableInvariant :w,:e .\n:b2 a plg:Blueprint .\n:b1 a plg:Blueprint .\n:w a sh:NodeShape,plg:Invariant;plg:invariantName \"warn-bp\";sh:targetClass plg:Blueprint;sh:severity sh:Warning;sh:message \"Blueprint needs a purpose.\";sh:property [sh:path plg:purpose;sh:minCount 1] . :e a sh:NodeShape,plg:Invariant;plg:invariantName \"err-bp\";sh:targetClass plg:Blueprint;sh:property [sh:path plg:purpose;sh:minCount 1] .",
        );
        let errors = check(&g, Phase::Invariants).unwrap_err();
        assert_eq!(errors.len(), 4);
        assert!(errors[0].message.contains("err-bp"));
        assert_eq!(errors[0].subject.as_deref(), Some("https://ex/b1"));
        assert_eq!(errors[0].line, 3);
        assert_eq!(errors[2].severity, Some("warning"));
        assert!(errors[2].message.contains("Blueprint needs a purpose."));
        assert_eq!(errors[2].file.as_deref(), Some("blueprints.ttl"));
    }
}
