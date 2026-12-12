//! Mandatory embedded structural shapes. Projects cannot deactivate these.
use super::{SH, error};
use onto_graph::{Error, Graph, PLG, RDF, Term};
use std::{collections::BTreeSet, sync::OnceLock};

pub const NAMESPACE: &str = "https://plugness.dev/onto/shapes#";
pub const FILES: [(&str, &[u8]); 3] = [
    (
        "shapes/core.shapes.ttl",
        include_bytes!("../../../spec/onto/shapes/core.shapes.ttl"),
    ),
    (
        "shapes/policy.shapes.ttl",
        include_bytes!("../../../spec/onto/shapes/policy.shapes.ttl"),
    ),
    (
        "shapes/ops.shapes.ttl",
        include_bytes!("../../../spec/onto/shapes/ops.shapes.ttl"),
    ),
];
pub fn graph() -> &'static Graph {
    static GRAPH: OnceLock<Graph> = OnceLock::new();
    GRAPH.get_or_init(|| {
        let mut data = Graph::default();
        for (path, bytes) in FILES {
            data.merge(
                onto_graph::parse(bytes, path, NAMESPACE)
                    .expect("embedded structural shape parses"),
            );
        }
        data
    })
}
pub fn check(source: &Graph) -> Vec<Error> {
    let data = graph();
    let shapes: BTreeSet<_> = data
        .triples
        .iter()
        .filter(|t| {
            t.predicate == format!("{RDF}type") && t.object == Term::iri(format!("{SH}NodeShape"))
        })
        .map(|t| t.subject.clone())
        .collect();
    let mut errors = Vec::new();
    for triple in &source.triples {
        if shapes.contains(&triple.subject) {
            errors.push(error(
                source,
                &triple.subject,
                "PLG-3201",
                "project reuses a shipped shape IRI",
            ));
        }
    }
    for shape in shapes {
        let mut focuses = BTreeSet::new();
        for class in data.objects(&shape, &format!("{SH}targetClass")) {
            focuses.extend(
                source
                    .triples
                    .iter()
                    .filter(|t| t.predicate == format!("{RDF}type") && t.object == *class)
                    .map(|t| t.subject.clone()),
            );
        }
        for (predicate, list) in [("structuralOwner", false), ("structuralListOwner", true)] {
            for owner in data
                .objects(&shape, &format!("{PLG}{predicate}"))
                .filter_map(Term::as_iri)
            {
                for triple in source.triples.iter().filter(|t| t.predicate == owner) {
                    if list {
                        if let Ok(items) = source.list(&triple.object) {
                            focuses.extend(items);
                        }
                    } else if triple.object != Term::iri(format!("{RDF}nil")) {
                        focuses.insert(triple.object.clone());
                    }
                }
            }
        }
        for focus in focuses {
            for property in data.objects(&shape, &format!("{SH}property")) {
                let Some(path) = data
                    .objects(property, &format!("{SH}path"))
                    .next()
                    .and_then(Term::as_iri)
                    .map(str::to_owned)
                else {
                    continue;
                };
                let count = source.objects(&focus, &path).count();
                let bound = |key: &str| {
                    data.objects(property, &format!("{SH}{key}"))
                        .next()
                        .and_then(|v| v.text().parse::<usize>().ok())
                };
                if bound("minCount").is_some_and(|min| count < min) {
                    errors.push(error(
                        source,
                        &focus,
                        "PLG-3105",
                        format!("{} requires {}", shape.text(), path),
                    ));
                }
                if bound("maxCount").is_some_and(|max| count > max) {
                    errors.push(error(
                        source,
                        &focus,
                        "PLG-3201",
                        format!("{} limits {}", shape.text(), path),
                    ));
                }
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(text: &str) -> Graph {
        onto_graph::parse(
            format!("@prefix : <https://ex/> . {text}").as_bytes(),
            "test.ttl",
            "https://ex/",
        )
        .unwrap()
    }
    #[test]
    fn shipped_shapes_are_embedded_and_mandatory_with_override_negative_control() {
        assert_eq!(FILES.len(), 3);
        for kind in [
            "Project",
            "Blueprint",
            "Policy",
            "Shield",
            "Brief",
            "Check",
            "Connector",
            "Egress",
            "Routes",
            "Budget",
            "Operations",
            "Knowledge",
            "Cache",
            "Watch",
            "Extension",
        ] {
            assert!(
                graph()
                    .objects(
                        &Term::iri(format!("{NAMESPACE}{kind}")),
                        &format!("{SH}targetClass")
                    )
                    .next()
                    .is_some()
            );
        }
        let valid = parse(&format!(
            "@prefix p: <{PLG}> . :g p:forConnector \"db\" . :b p:secrets :g ."
        ));
        assert!(check(&valid).is_empty());
        let invalid = parse(&format!(
            "@prefix p: <{PLG}> . :g p:secretRef \"env:X\" . :b p:secrets :g ."
        ));
        assert!(check(&invalid).iter().any(|e| e.code == "PLG-3105"));
        let override_graph = parse(&format!("<{NAMESPACE}Blueprint> <{SH}deactivated> true ."));
        assert!(check(&override_graph).iter().any(|e| e.code == "PLG-3201"));
    }
}
