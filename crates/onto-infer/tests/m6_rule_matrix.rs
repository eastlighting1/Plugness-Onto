use onto_graph::{Graph, OWL, PLG, RDF, RDFS};
fn graph(body: &str) -> Graph {
    onto_graph::parse(format!("@prefix : <https://example.org/> . @prefix plg: <{PLG}> . @prefix rdf: <{RDF}> . @prefix rdfs: <{RDFS}> . @prefix owl: <{OWL}> . {body}").as_bytes(),"rules.ttl","https://example.org/").unwrap()
}
#[test]
fn every_fixed_rule_form_has_positive_and_missing_premise_case() {
    let cases: Vec<(&str, &[&str], &str)> = vec![
        ("R1", &[":c rdfs:subClassOf :d .", ":x a :c ."], ":x a :d ."),
        (
            "R2",
            &[":a rdfs:subClassOf :b .", ":b rdfs:subClassOf :c ."],
            ":a rdfs:subClassOf :c .",
        ),
        (
            "R3",
            &[":p rdfs:subPropertyOf :q .", ":q rdfs:subPropertyOf :r ."],
            ":p rdfs:subPropertyOf :r .",
        ),
        (
            "R4",
            &[":p rdfs:subPropertyOf :q .", ":x :p :y ."],
            ":x :q :y .",
        ),
        ("R5", &[":p rdfs:domain :c .", ":x :p :y ."], ":x a :c ."),
        ("R6", &[":p rdfs:range :c .", ":x :p :y ."], ":y a :c ."),
        (
            "R7",
            &[":p a owl:TransitiveProperty .", ":x :p :y .", ":y :p :z ."],
            ":x :p :z .",
        ),
        (
            "R8",
            &[
                ":t a plg:Tool .",
                ":t a :c .",
                ":c plg:impliesEffect plg:EffectWrites .",
            ],
            ":t plg:hasEffect plg:EffectWrites .",
        ),
        (
            "R9",
            &[
                ":t a plg:Tool .",
                ":t a :c .",
                ":c plg:impliesData plg:DataSecret .",
            ],
            ":t plg:touchesData plg:DataSecret .",
        ),
        (
            "R10",
            &[
                ":t a plg:Tool .",
                ":t a :c .",
                ":c plg:toolRequiresFence plg:L2 .",
            ],
            ":t plg:toolRequiresFence plg:L2 .",
        ),
        ("R11", &[":c plg:hasTool :t ."], ":t plg:ofConnector :c ."),
        (
            "R12",
            &[":t plg:toolWrite true ."],
            ":t plg:hasEffect plg:EffectWrites .",
        ),
        (
            "R13",
            &[":b plg:uses :t .", ":t plg:hasEffect plg:EffectReads ."],
            ":b plg:canEffect plg:EffectReads .",
        ),
        (
            "R14",
            &[":b plg:uses :t .", ":t plg:touchesData plg:DataSecret ."],
            ":b plg:canTouch plg:DataSecret .",
        ),
        (
            "R15",
            &[":b plg:uses :t .", ":t plg:toolRequiresEgress plg:L2 ."],
            ":b plg:derivedRequiresEgress plg:L2 .",
        ),
        (
            "R16",
            &[":b plg:delegate :d .", ":d plg:delegateTo :c ."],
            ":b plg:delegatesTo :c .",
        ),
        ("R17a", &[":b plg:delegatesTo :c ."], ":b plg:reaches :c ."),
        ("R17b", &[":b plg:linksTo :c ."], ":b plg:reaches :c ."),
        (
            "R18a",
            &[":b plg:canEffect plg:EffectReads ."],
            ":b plg:canReachEffect plg:EffectReads .",
        ),
        (
            "R18b",
            &[":b plg:reaches :c .", ":c plg:canEffect plg:EffectReads ."],
            ":b plg:canReachEffect plg:EffectReads .",
        ),
        ("R19", &[":b plg:inDomain :d ."], ":d plg:hasMember :b ."),
        (
            "R20",
            &[":b plg:inheritsFrom :p .", ":p plg:inDomain :d ."],
            ":b plg:inDomain :d .",
        ),
        (
            "R21",
            &[
                ":r plg:decide plg:Deny .",
                "plg:Deny plg:strictnessRank 2 .",
            ],
            ":r plg:strictnessKey 2 .",
        ),
        ("R22a", &[":r plg:scope :b ."], ":r plg:scopeResolved :b ."),
        (
            "R22b",
            &[":r plg:scope :b .", ":c plg:inheritsFrom :b ."],
            ":r plg:scopeResolved :c .",
        ),
        (
            "R23a",
            &[
                ":r plg:appliesTo :c .",
                ":c rdfs:subClassOf plg:Tool .",
                ":t a :c .",
                ":t a plg:Tool .",
            ],
            ":r plg:matchesTool :t .",
        ),
        (
            "R23b",
            &[":r plg:appliesTo :t .", ":t a plg:Tool ."],
            ":r plg:matchesTool :t .",
        ),
    ];
    assert_eq!(cases.len(), 27);
    for (rule, premises, conclusion) in cases {
        let expected = graph(conclusion).triples.into_iter().next().unwrap();
        let source = graph(&premises.join(" "));
        let result = onto_infer::infer(&source, false).unwrap();
        let derivation = result
            .derivations
            .get(&expected)
            .unwrap_or_else(|| panic!("missing {rule}: {conclusion}"));
        assert_eq!(derivation.rule, rule);
        let mut evidence = Graph::default();
        for p in &derivation.premises {
            assert!(
                source.triples.contains(p)
                    || result
                        .derivations
                        .get(p)
                        .is_some_and(|p| p.round < derivation.round)
            );
            evidence.insert(p.clone(), None);
        }
        assert!(
            onto_infer::infer(&evidence, false)
                .unwrap()
                .graph
                .triples
                .contains(&expected),
            "{rule} derivation does not recheck"
        );
        let negative = graph(&premises[1..].join(" "));
        assert!(
            !onto_infer::infer(&negative, false)
                .unwrap()
                .graph
                .triples
                .contains(&expected),
            "{rule} fires without required premise"
        );
    }
}
