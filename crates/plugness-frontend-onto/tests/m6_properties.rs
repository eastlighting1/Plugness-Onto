//! OF-TST-04/05 reproducible generated cases; not a count of catalogue verdicts.
use onto_graph::{Graph, OWL, PLG, RDF, RDFS, Term, Triple};
use serde_json::{Value, json};
use std::collections::BTreeSet;
fn next(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
fn iri(s: &str) -> Term {
    Term::iri(format!("https://example.test/{s}"))
}
fn t(s: Term, p: &str, o: Term) -> Triple {
    Triple {
        subject: s,
        predicate: p.into(),
        object: o,
    }
}
/// Independent, in-place, shuffled schedule for the R1/R2/R3 transitive subset.
fn closure(source: &Graph, seed: u64) -> BTreeSet<Triple> {
    let mut result = source.triples.clone();
    let mut rng = seed;
    let subclass = format!("{RDFS}subClassOf");
    let ty = format!("{RDF}type");
    loop {
        let before = result.len();
        let mut triples: Vec<_> = result.iter().cloned().collect();
        for i in (1..triples.len()).rev() {
            let j = next(&mut rng) as usize % (i + 1);
            triples.swap(i, j);
        }
        for a in &triples {
            for b in &triples {
                if a.object == b.subject
                    && b.predicate == subclass
                    && (a.predicate == subclass || a.predicate == ty)
                {
                    result.insert(t(a.subject.clone(), &a.predicate, b.object.clone()));
                }
            }
        }
        if before == result.len() {
            return result;
        }
    }
}
#[test]
fn thousand_random_graphs_terminate_and_agree_with_independent_shuffled_closure() {
    let mut rng = 0x6d365f696e666572u64;
    for case in 0..1000 {
        let mut g = Graph::default();
        let count = 2 + (next(&mut rng) % 7) as usize;
        for n in 0..count {
            g.insert(
                t(
                    iri(&format!("i{n}")),
                    &format!("{RDF}type"),
                    iri(&format!("c{n}")),
                ),
                None,
            );
            for m in n + 1..count {
                if next(&mut rng) % 3 != 0 {
                    g.insert(
                        t(
                            iri(&format!("c{n}")),
                            &format!("{RDFS}subClassOf"),
                            iri(&format!("c{m}")),
                        ),
                        None,
                    );
                }
            }
        }
        let inferred = onto_infer::infer(&g, false).unwrap();
        assert!(inferred.rounds <= 1024);
        assert_eq!(inferred.graph.triples, closure(&g, case + 1));
        let mut reordered = Graph::default();
        for tr in g.triples.iter().rev() {
            reordered.insert(tr.clone(), None);
        }
        let again = onto_infer::infer(&reordered, false).unwrap();
        assert_eq!(inferred.graph.triples, again.graph.triples);
        assert!(g.triples.is_subset(&inferred.graph.triples));
        for (tr, d) in &inferred.derivations {
            assert!(!d.premises.is_empty());
            let mut premises = Graph::default();
            for p in &d.premises {
                assert!(inferred.graph.triples.contains(p));
                premises.insert(p.clone(), None);
            }
            assert!(
                onto_infer::infer(&premises, false)
                    .unwrap()
                    .graph
                    .triples
                    .contains(tr),
                "case {case} rule {}",
                d.rule
            );
        }
    }
}
#[test]
fn thousand_policy_orders_grounding_idempotence_and_rule_id_validity() {
    let mut rng = 0x6d365f67726f756eu64;
    for case in 0..1000 {
        let mut g = Graph::default();
        for (decision, rank) in [("Deny", 2), ("Ask", 1), ("Allow", 0)] {
            g.insert(
                t(
                    Term::iri(format!("{PLG}{decision}")),
                    &format!("{PLG}strictnessRank"),
                    Term::literal(rank.to_string(), format!("{}integer", onto_graph::XSD)),
                ),
                None,
            );
        }
        let rdf_type = format!("{RDF}type");
        let worker = iri("worker");
        g.insert(
            t(
                worker.clone(),
                &rdf_type,
                Term::iri(format!("{PLG}Blueprint")),
            ),
            None,
        );
        let count = 2 + (next(&mut rng) % 6) as usize;
        for n in 0..count {
            let tool = iri(&format!("Tool{n}"));
            g.insert(
                t(tool.clone(), &rdf_type, Term::iri(format!("{PLG}Tool"))),
                None,
            );
            g.insert(t(worker.clone(), &format!("{PLG}uses"), tool.clone()), None);
            g.insert(
                t(
                    tool.clone(),
                    &format!("{PLG}toolName"),
                    Term::literal(format!("Tool{n}"), format!("{}string", onto_graph::XSD)),
                ),
                None,
            );
            let rule = iri(&format!("r{n}"));
            g.insert(
                t(rule.clone(), &rdf_type, Term::iri(format!("{PLG}Rule"))),
                None,
            );
            g.insert(t(rule.clone(), &format!("{PLG}appliesTo"), tool), None);
            g.insert(
                t(
                    rule.clone(),
                    &format!("{PLG}decide"),
                    Term::iri(format!(
                        "{PLG}{}",
                        ["Deny", "Ask", "Allow"][next(&mut rng) as usize % 3]
                    )),
                ),
                None,
            );
            g.insert(
                t(
                    rule,
                    &format!("{PLG}priority"),
                    Term::literal(
                        (next(&mut rng) % 21).to_string(),
                        format!("{}integer", onto_graph::XSD),
                    ),
                ),
                None,
            );
        }
        // A superclass target exercises class expansion alongside individual targets.
        let class = iri("Family");
        g.insert(
            t(class.clone(), &rdf_type, Term::iri(format!("{OWL}Class"))),
            None,
        );
        for n in 0..count {
            g.insert(t(iri(&format!("Tool{n}")), &rdf_type, class.clone()), None);
        }
        let rule = iri("family");
        g.insert(
            t(rule.clone(), &rdf_type, Term::iri(format!("{PLG}Rule"))),
            None,
        );
        g.insert(t(rule.clone(), &format!("{PLG}appliesTo"), class), None);
        g.insert(
            t(
                rule,
                &format!("{PLG}decide"),
                Term::iri(format!("{PLG}Ask")),
            ),
            None,
        );
        let inferred = onto_infer::infer(&g, false).unwrap();
        let initial = vec![
            json!({"kind":"Blueprint","name":"worker","spec":{"instructions":"synthetic"},"origin":{}}),
        ];
        let mut resources = initial.clone();
        onto_ground::ground(&inferred.graph, &mut resources).unwrap();
        let once = resources.clone();
        onto_ground::ground(&inferred.graph, &mut resources).unwrap();
        assert_eq!(resources, once, "idempotence case {case}");
        let mut reverse = Graph::default();
        for tr in inferred.graph.triples.iter().rev() {
            reverse.insert(tr.clone(), None);
        }
        let mut other = initial;
        onto_ground::ground(&reverse, &mut other).unwrap();
        assert_eq!(once, other);
        for policy in once.iter().filter(|r| r["kind"] == "Policy") {
            let mut ids = BTreeSet::new();
            for rule in policy["spec"]["rules"].as_array().unwrap() {
                let id = rule["id"].as_str().unwrap();
                assert!(ids.insert(id));
                assert!(id.len() <= 64);
                assert!(
                    id.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                );
            }
            let spec = &policy["spec"];
            let errors = plugness_ir::schema::resource_schema("Policy")
                .unwrap()
                .validate(spec);
            assert!(errors.is_empty(), "{}", Value::Array(vec![policy.clone()]));
        }
    }
}
