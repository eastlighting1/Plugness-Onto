//! Versioned, embedded vocabulary modules (OF-VOC-01/03/14/15).
use onto_graph::Graph;
use std::sync::OnceLock;

pub const MODULES: [(&str, &str); 5] = [
    (
        "https://plugness.dev/onto/plg-core",
        include_str!("../../../spec/onto/vocabulary/plg-core.ttl"),
    ),
    (
        "https://plugness.dev/onto/plg-capability",
        include_str!("../../../spec/onto/vocabulary/plg-capability.ttl"),
    ),
    (
        "https://plugness.dev/onto/plg-policy",
        include_str!("../../../spec/onto/vocabulary/plg-policy.ttl"),
    ),
    (
        "https://plugness.dev/onto/plg-enforcement",
        include_str!("../../../spec/onto/vocabulary/plg-enforcement.ttl"),
    ),
    (
        "https://plugness.dev/onto/plg-ops",
        include_str!("../../../spec/onto/vocabulary/plg-ops.ttl"),
    ),
];

pub fn graph() -> &'static Graph {
    static GRAPH: OnceLock<Graph> = OnceLock::new();
    GRAPH.get_or_init(|| {
        let mut graph = Graph::default();
        for (iri, text) in MODULES {
            graph.merge(
                onto_graph::parse(text.as_bytes(), iri, iri).expect("embedded vocabulary parses"),
            );
        }
        graph
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use onto_graph::{OWL, PLG, RDF, Term, XSD};

    #[test]
    fn of_voc_01_03_14_15_modules_properties_and_audit_concepts() {
        let graph = graph();
        assert_eq!(MODULES.len(), 5);
        for (iri, _) in MODULES {
            assert!(graph.contains(
                &Term::iri(iri),
                &format!("{OWL}versionInfo"),
                &Term::literal("1", format!("{XSD}string"))
            ));
        }
        let mut properties = 0;
        for triple in &graph.triples {
            if triple.predicate == format!("{RDF}type")
                && triple
                    .object
                    .as_iri()
                    .is_some_and(|o| o.starts_with(OWL) && o.ends_with("Property"))
            {
                properties += 1;
                assert!(
                    graph
                        .objects(&triple.subject, &format!("{PLG}component"))
                        .next()
                        .is_some()
                );
                assert!(
                    graph
                        .objects(&triple.subject, &format!("{PLG}irPath"))
                        .next()
                        .is_some()
                );
            }
        }
        assert!(properties > 250);
        for class in [
            "Instance",
            "Task",
            "Attempt",
            "Trail",
            "Ledger",
            "WorkingContext",
            "Fingerprint",
            "Reader",
        ] {
            assert!(graph.contains(
                &Term::iri(format!("{PLG}{class}")),
                &format!("{RDF}type"),
                &Term::iri(format!("{OWL}Class"))
            ));
        }
        // The product's implicit graph actually includes the data, even without tools.
        assert!(
            super::super::builtin_graph(false)
                .triples
                .is_superset(&graph.triples)
        );
    }
}
