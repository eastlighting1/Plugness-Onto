//! Fixed-profile, bounded forward chaining with deterministic first derivations.
pub mod vocabulary;
use onto_graph::{Error, Graph, OWL, PLG, RDF, RDFS, Term, Triple};
use std::collections::{BTreeMap, BTreeSet};
pub const RULE_DATA: &str = include_str!("../../../plugness-onto/rules/plugness-rules.json");
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivation {
    pub rule: &'static str,
    pub premises: Vec<Triple>,
    pub round: usize,
}
#[derive(Debug, Clone)]
pub struct Inference {
    pub graph: Graph,
    pub derivations: BTreeMap<Triple, Derivation>,
    pub warnings: Vec<Error>,
    pub rounds: usize,
}
fn iri(ns: &str, name: &str) -> Term {
    Term::iri(format!("{ns}{name}"))
}
fn predicate(ns: &str, name: &str) -> String {
    format!("{ns}{name}")
}
fn triple(s: &Term, p: &str, o: &Term) -> Triple {
    Triple {
        subject: s.clone(),
        predicate: p.into(),
        object: o.clone(),
    }
}
/// D2 derivation serialization always includes literal datatypes.
pub fn triple_text(t: &Triple) -> String {
    fn term(t: &Term) -> String {
        match t {
            Term::Iri(s) => format!("<{s}>"),
            Term::Blank(s) => format!("_:{s}"),
            Term::Literal {
                value,
                datatype,
                language,
            } => {
                let mut quoted = String::from("\"");
                for c in value.chars() {
                    match c {
                        '"' => quoted.push_str("\\\""),
                        '\\' => quoted.push_str("\\\\"),
                        '\n' => quoted.push_str("\\n"),
                        '\r' => quoted.push_str("\\r"),
                        '\t' => quoted.push_str("\\t"),
                        c if c < ' ' => quoted.push_str(&format!("\\u{:04X}", c as u32)),
                        c => quoted.push(c),
                    }
                }
                quoted.push('"');
                match language {
                    Some(lang) => format!("{quoted}@{lang}"),
                    None => format!("{quoted}^^<{datatype}>"),
                }
            }
        }
    }
    format!("{} <{}> {}", term(&t.subject), t.predicate, term(&t.object))
}
fn triple_key(t: &Triple) -> Vec<u16> {
    triple_text(t).encode_utf16().collect()
}
fn canonical_key(t: &Triple, labels: &BTreeMap<Term, String>) -> Vec<u16> {
    let rename = |term: &Term| {
        labels
            .get(term)
            .map(|label| Term::Blank(label.trim_start_matches("_:").to_owned()))
            .unwrap_or_else(|| term.clone())
    };
    triple_key(&Triple {
        subject: rename(&t.subject),
        predicate: t.predicate.clone(),
        object: rename(&t.object),
    })
}
struct Index<'a> {
    by_predicate: BTreeMap<&'a str, Vec<&'a Triple>>,
    by_subject: BTreeMap<(&'a str, &'a Term), Vec<&'a Triple>>,
}
impl<'a> Index<'a> {
    fn new(graph: &'a Graph, labels: &BTreeMap<Term, String>) -> Self {
        let mut this = Self {
            by_predicate: BTreeMap::new(),
            by_subject: BTreeMap::new(),
        };
        let mut triples: Vec<_> = graph.triples.iter().collect();
        triples.sort_by_cached_key(|t| canonical_key(t, labels));
        for t in triples {
            this.by_predicate.entry(&t.predicate).or_default().push(t);
            this.by_subject
                .entry((&t.predicate, &t.subject))
                .or_default()
                .push(t);
        }
        this
    }
    fn p(&self, p: &str) -> Vec<&'a Triple> {
        self.by_predicate.get(p).cloned().unwrap_or_default()
    }
    fn sp(&self, s: &Term, p: &str) -> Vec<&'a Triple> {
        self.by_subject.get(&(p, s)).cloned().unwrap_or_default()
    }
}
fn kind(graph: &Graph, node: &Term) -> bool {
    const KINDS: &[&str] = &[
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
    ];
    let mut pending = vec![node.clone()];
    let mut seen = BTreeSet::new();
    while let Some(current) = pending.pop() {
        if !seen.insert(current.clone()) {
            continue;
        }
        if KINDS.iter().any(|k| current == iri(PLG, k)) {
            return true;
        }
        pending.extend(
            graph
                .objects(&current, &predicate(RDFS, "subClassOf"))
                .cloned(),
        );
    }
    false
}
/// S3 uses only R1–R3; S5 uses all 27 rule forms. No source graph is mutated.
pub fn infer(source: &Graph, type_closure_only: bool) -> Result<Inference, Error> {
    let labels = onto_graph::canonical::canonicalize(source)?.labels;
    let mut result = Inference {
        graph: source.clone(),
        derivations: BTreeMap::new(),
        warnings: Vec::new(),
        rounds: 0,
    };
    let mut delta = source.triples.clone();
    let mut warned = BTreeSet::new();
    for round in 0..1024 {
        let index = Index::new(&result.graph, &labels);
        let mut proposals = BTreeMap::new();
        let mut add = |rule: &'static str, s: &Term, p: &str, o: &Term, premises: Vec<&Triple>| {
            let conclusion = triple(s, p, o);
            if !result.graph.triples.contains(&conclusion)
                && premises.iter().any(|p| delta.contains(*p))
            {
                let mut premises: Vec<_> = premises.into_iter().cloned().collect();
                premises.sort_by_cached_key(|t| canonical_key(t, &labels));
                let candidate = Derivation {
                    rule,
                    premises,
                    round: round + 1,
                };
                let existing = proposals
                    .entry(conclusion)
                    .or_insert_with(|| candidate.clone());
                if existing.rule == rule
                    && candidate
                        .premises
                        .iter()
                        .map(|t| canonical_key(t, &labels))
                        .cmp(existing.premises.iter().map(|t| canonical_key(t, &labels)))
                        .is_lt()
                {
                    *existing = candidate;
                }
            }
        };
        let rdf_type = predicate(RDF, "type");
        let subclass = predicate(RDFS, "subClassOf");
        let subproperty = predicate(RDFS, "subPropertyOf");
        for edge in index.p(&subclass) {
            for typed in index.p(&rdf_type) {
                if typed.object == edge.subject {
                    add(
                        "R1",
                        &typed.subject,
                        &rdf_type,
                        &edge.object,
                        vec![edge, typed],
                    );
                }
            }
        }
        for (rule, p) in [("R2", &subclass), ("R3", &subproperty)] {
            for left in index.p(p) {
                for right in index.sp(&left.object, p) {
                    add(rule, &left.subject, p, &right.object, vec![left, right]);
                }
            }
        }
        if !type_closure_only {
            for edge in index.p(&subproperty) {
                if let (Some(p), Some(q)) = (edge.subject.as_iri(), edge.object.as_iri()) {
                    for t in index.p(p) {
                        add("R4", &t.subject, q, &t.object, vec![edge, t]);
                    }
                }
            }
            for (rule, p, range) in [
                ("R5", predicate(RDFS, "domain"), false),
                ("R6", predicate(RDFS, "range"), true),
            ] {
                for edge in index.p(&p) {
                    if let Some(property) = edge.subject.as_iri() {
                        for t in index.p(property) {
                            let node = if range { &t.object } else { &t.subject };
                            if matches!(node, Term::Literal { .. }) {
                                continue;
                            }
                            if kind(&result.graph, &edge.object) {
                                if warned.insert((rule, edge.clone())) {
                                    result.warnings.push(Error::new(
                                        "PLG-5204",
                                        format!("{rule} cannot create resource kind authority"),
                                        0,
                                        0,
                                    ));
                                }
                            } else {
                                add(rule, node, &rdf_type, &edge.object, vec![edge, t]);
                            }
                        }
                    }
                }
            }
            let mut transitive: BTreeMap<String, Option<&Triple>> = [
                "inheritsFrom",
                "stricterThan",
                "levelBelow",
                "moreSensitiveThan",
                "reaches",
            ]
            .into_iter()
            .map(|p| (predicate(PLG, p), None))
            .collect();
            for declaration in index.p(&rdf_type) {
                if declaration.object == iri(OWL, "TransitiveProperty") {
                    if let Some(p) = declaration.subject.as_iri() {
                        transitive.insert(p.into(), Some(declaration));
                    }
                }
            }
            for (p, declaration) in transitive {
                for left in index.p(&p) {
                    for right in index.sp(&left.object, &p) {
                        let mut premises = vec![left, right];
                        if let Some(t) = declaration {
                            premises.insert(0, t);
                        }
                        add("R7", &left.subject, &p, &right.object, premises);
                    }
                }
            }
            let tool = iri(PLG, "Tool");
            for (rule, from, to) in [
                ("R8", "impliesEffect", "hasEffect"),
                ("R9", "impliesData", "touchesData"),
                ("R10", "toolRequiresEgress", "toolRequiresEgress"),
                ("R10", "toolRequiresFence", "toolRequiresFence"),
                ("R10", "toolRequiresPolicy", "toolRequiresPolicy"),
            ] {
                for typed in index.p(&rdf_type) {
                    if result.graph.contains(&typed.subject, &rdf_type, &tool) {
                        for value in index.sp(&typed.object, &predicate(PLG, from)) {
                            let tool_type = triple(&typed.subject, &rdf_type, &tool);
                            add(
                                rule,
                                &typed.subject,
                                &predicate(PLG, to),
                                &value.object,
                                vec![typed, value, &tool_type],
                            );
                        }
                    }
                }
            }
            for t in index.p(&predicate(PLG, "hasTool")) {
                add(
                    "R11",
                    &t.object,
                    &predicate(PLG, "ofConnector"),
                    &t.subject,
                    vec![t],
                );
            }
            for t in index.p(&predicate(PLG, "toolWrite")) {
                if matches!(&t.object,Term::Literal{value,datatype,language:None} if (value=="true"||value=="1")&&datatype==&format!("{}boolean",onto_graph::XSD))
                {
                    add(
                        "R12",
                        &t.subject,
                        &predicate(PLG, "hasEffect"),
                        &iri(PLG, "EffectWrites"),
                        vec![t],
                    );
                }
            }
            for (rule, from, to) in [
                ("R13", "hasEffect", "canEffect"),
                ("R14", "touchesData", "canTouch"),
                ("R15", "toolRequiresEgress", "derivedRequiresEgress"),
                ("R15", "toolRequiresFence", "derivedRequiresFence"),
                ("R15", "toolRequiresPolicy", "derivedRequiresPolicy"),
            ] {
                for uses in index.p(&predicate(PLG, "uses")) {
                    for value in index.sp(&uses.object, &predicate(PLG, from)) {
                        add(
                            rule,
                            &uses.subject,
                            &predicate(PLG, to),
                            &value.object,
                            vec![uses, value],
                        );
                    }
                }
            }
            for edge in index.p(&predicate(PLG, "delegate")) {
                for target in index.sp(&edge.object, &predicate(PLG, "delegateTo")) {
                    add(
                        "R16",
                        &edge.subject,
                        &predicate(PLG, "delegatesTo"),
                        &target.object,
                        vec![edge, target],
                    );
                }
            }
            for (rule, from, to) in [
                ("R17a", "delegatesTo", "reaches"),
                ("R17b", "linksTo", "reaches"),
                ("R18a", "canEffect", "canReachEffect"),
            ] {
                for t in index.p(&predicate(PLG, from)) {
                    add(rule, &t.subject, &predicate(PLG, to), &t.object, vec![t]);
                }
            }
            for edge in index.p(&predicate(PLG, "reaches")) {
                for effect in index.sp(&edge.object, &predicate(PLG, "canEffect")) {
                    add(
                        "R18b",
                        &edge.subject,
                        &predicate(PLG, "canReachEffect"),
                        &effect.object,
                        vec![edge, effect],
                    );
                }
            }
            for t in index.p(&predicate(PLG, "inDomain")) {
                add(
                    "R19",
                    &t.object,
                    &predicate(PLG, "hasMember"),
                    &t.subject,
                    vec![t],
                );
            }
            for edge in index.p(&predicate(PLG, "inheritsFrom")) {
                for domain in index.sp(&edge.object, &predicate(PLG, "inDomain")) {
                    add(
                        "R20",
                        &edge.subject,
                        &predicate(PLG, "inDomain"),
                        &domain.object,
                        vec![edge, domain],
                    );
                }
            }
            for decision in index.p(&predicate(PLG, "decide")) {
                for rank in index.sp(&decision.object, &predicate(PLG, "strictnessRank")) {
                    add(
                        "R21",
                        &decision.subject,
                        &predicate(PLG, "strictnessKey"),
                        &rank.object,
                        vec![decision, rank],
                    );
                }
            }
            for scope in index.p(&predicate(PLG, "scope")) {
                add(
                    "R22a",
                    &scope.subject,
                    &predicate(PLG, "scopeResolved"),
                    &scope.object,
                    vec![scope],
                );
            }
            for scope in index.p(&predicate(PLG, "scope")) {
                for child in index.p(&predicate(PLG, "inheritsFrom")) {
                    if child.object == scope.object {
                        add(
                            "R22b",
                            &scope.subject,
                            &predicate(PLG, "scopeResolved"),
                            &child.subject,
                            vec![scope, child],
                        );
                    }
                }
            }
            for target in index.p(&predicate(PLG, "appliesTo")) {
                let class = target.object == tool
                    || result
                        .graph
                        .contains(&target.object, &rdf_type, &iri(OWL, "Class"))
                    || result
                        .graph
                        .contains(&target.object, &rdf_type, &iri(RDFS, "Class"))
                    || !index.sp(&target.object, &subclass).is_empty();
                if class {
                    for typed in index.p(&rdf_type) {
                        if typed.object == target.object
                            && result.graph.contains(&typed.subject, &rdf_type, &tool)
                        {
                            let tool_type = triple(&typed.subject, &rdf_type, &tool);
                            let mut premises = vec![target, typed, &tool_type];
                            if target.object != tool {
                                let evidence = index
                                    .sp(&target.object, &subclass)
                                    .into_iter()
                                    .next()
                                    .or_else(|| {
                                        index.sp(&target.object, &rdf_type).into_iter().find(|t| {
                                            t.object == iri(OWL, "Class")
                                                || t.object == iri(RDFS, "Class")
                                        })
                                    });
                                if let Some(evidence) = evidence {
                                    premises.push(evidence);
                                }
                            }
                            add(
                                "R23a",
                                &target.subject,
                                &predicate(PLG, "matchesTool"),
                                &typed.subject,
                                premises,
                            );
                        }
                    }
                }
            }
            for target in index.p(&predicate(PLG, "appliesTo")) {
                let class = target.object == tool
                    || result
                        .graph
                        .contains(&target.object, &rdf_type, &iri(OWL, "Class"))
                    || result
                        .graph
                        .contains(&target.object, &rdf_type, &iri(RDFS, "Class"))
                    || !index.sp(&target.object, &subclass).is_empty();
                if !class && result.graph.contains(&target.object, &rdf_type, &tool) {
                    let tool_type = triple(&target.object, &rdf_type, &tool);
                    add(
                        "R23b",
                        &target.subject,
                        &predicate(PLG, "matchesTool"),
                        &target.object,
                        vec![target, &tool_type],
                    );
                }
            }
        }
        if proposals.is_empty() {
            result.rounds = round;
            if !type_closure_only {
                result.warnings.extend(unsupported(&result.graph)?);
            }
            return Ok(result);
        }
        if result.derivations.len() + proposals.len() > 1000000 {
            return Err(Error::new(
                "PLG-2006",
                "inferred triples exceed 1000000",
                0,
                0,
            ));
        }
        delta = proposals.keys().cloned().collect();
        for (t, d) in proposals {
            let position = d
                .premises
                .iter()
                .find_map(|p| result.graph.positions.get(p))
                .cloned();
            result.graph.insert(t.clone(), position);
            result.derivations.insert(t, d);
        }
    }
    Err(Error::new(
        "PLG-5201",
        "inference exceeds 1024 rounds",
        0,
        0,
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn graph(tail: &str) -> Graph {
        onto_graph::parse(format!("@prefix : <https://ex/> . @prefix plg: <{PLG}> . @prefix rdf: <{RDF}> . @prefix rdfs: <{RDFS}> . @prefix owl: <{OWL}> . {tail}").as_bytes(),"test.ttl","https://ex/").unwrap()
    }
    #[test]
    fn closure_effects_levels_and_derivations_are_repeatable() {
        let source = graph(
            ":Special rdfs:subClassOf plg:Tool; plg:impliesEffect plg:EffectWrites; plg:toolRequiresFence plg:L2 . :write a :Special . :worker plg:uses :write . :lead plg:linksTo :worker .",
        );
        let a = infer(&source, false).unwrap();
        let b = infer(&source, false).unwrap();
        assert_eq!(a.graph.triples, b.graph.triples);
        assert_eq!(a.derivations, b.derivations);
        assert!(a.graph.contains(
            &Term::iri("https://ex/lead"),
            &predicate(PLG, "canReachEffect"),
            &iri(PLG, "EffectWrites")
        ));
        assert!(a.graph.contains(
            &Term::iri("https://ex/worker"),
            &predicate(PLG, "derivedRequiresFence"),
            &iri(PLG, "L2")
        ));
        for d in a.derivations.values() {
            assert!(d.premises.iter().all(|p| a.graph.triples.contains(p)));
        }
    }
    #[test]
    fn preshape_closure_does_not_run_effects_or_domain_authority() {
        let source = graph(
            ":p rdfs:domain plg:Blueprint . :x :p :y . :Special rdfs:subClassOf plg:Tool; plg:impliesEffect plg:EffectWrites . :write a :Special .",
        );
        let early = infer(&source, true).unwrap();
        assert!(
            early
                .derivations
                .values()
                .all(|d| ["R1", "R2", "R3"].contains(&d.rule))
        );
        let full = infer(&source, false).unwrap();
        assert_eq!(full.warnings.len(), 1);
        assert!(!full.graph.contains(
            &Term::iri("https://ex/x"),
            &predicate(RDF, "type"),
            &iri(PLG, "Blueprint")
        ));
    }
    #[test]
    fn cycles_terminate_and_targets_match() {
        let source = graph(
            ":a plg:inheritsFrom :b . :b plg:inheritsFrom :a . :ToolClass a owl:Class; rdfs:subClassOf plg:Tool . :t a :ToolClass . :rule plg:appliesTo :ToolClass; plg:scope :a .",
        );
        let result = infer(&source, false).unwrap();
        assert!(result.rounds < 20);
        assert!(result.graph.contains(
            &Term::iri("https://ex/rule"),
            &predicate(PLG, "matchesTool"),
            &Term::iri("https://ex/t")
        ));
        assert!(result.graph.contains(
            &Term::iri("https://ex/rule"),
            &predicate(PLG, "scopeResolved"),
            &Term::iri("https://ex/b")
        ));
    }
}

/// Embedded vocabulary axioms; standard host tool individuals are opt-in.
pub fn builtin_graph(include_tools: bool) -> Graph {
    let mut graph = vocabulary::graph().clone();
    let mut put = |s: &str, p: &str, o: Term| {
        graph.insert(
            Triple {
                subject: iri(PLG, s),
                predicate: p.into(),
                object: o,
            },
            None,
        );
    };
    let typed = predicate(RDF, "type");
    for class in [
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
        "Tool",
        "Domain",
        "Class",
        "Rule",
        "Effect",
        "DataClass",
        "EnforcementLevel",
        "Decision",
        "Host",
    ] {
        put(class, &typed, iri(OWL, "Class"));
    }
    for (class, effect) in [
        ("ReadTool", Some("EffectReads")),
        ("MutatingTool", Some("EffectWrites")),
        ("ShellTool", Some("EffectExecutes")),
        ("NetworkTool", Some("EffectEgress")),
        ("SecretBearingTool", None),
        ("SpendingTool", Some("EffectSpends")),
        ("ConnectorTool", None),
    ] {
        put(class, &typed, iri(OWL, "Class"));
        put(class, &predicate(RDFS, "subClassOf"), iri(PLG, "Tool"));
        if let Some(effect) = effect {
            put(class, &predicate(PLG, "impliesEffect"), iri(PLG, effect));
        }
    }
    put(
        "SecretBearingTool",
        &predicate(PLG, "impliesData"),
        iri(PLG, "DataSecret"),
    );
    for effect in [
        "EffectReads",
        "EffectWrites",
        "EffectExecutes",
        "EffectEgress",
        "EffectSpends",
    ] {
        put(effect, &typed, iri(PLG, "Effect"));
    }
    for (i, name) in [
        "DataPublic",
        "DataInternal",
        "DataConfidential",
        "DataSecret",
    ]
    .iter()
    .enumerate()
    {
        put(name, &typed, iri(PLG, "DataClass"));
        put(
            name,
            &predicate(PLG, "sensitivityRank"),
            Term::literal(i.to_string(), format!("{}integer", onto_graph::XSD)),
        );
        if i > 0 {
            put(
                name,
                &predicate(PLG, "moreSensitiveThan"),
                iri(
                    PLG,
                    ["DataPublic", "DataInternal", "DataConfidential"][i - 1],
                ),
            );
        }
    }
    for (i, name) in ["Allow", "Ask", "Deny"].iter().enumerate() {
        put(name, &typed, iri(PLG, "Decision"));
        put(
            name,
            &predicate(PLG, "strictnessRank"),
            Term::literal(i.to_string(), format!("{}integer", onto_graph::XSD)),
        );
        if i > 0 {
            put(
                name,
                &predicate(PLG, "stricterThan"),
                iri(PLG, ["Allow", "Ask"][i - 1]),
            );
        }
    }
    for i in 0..4 {
        let level = format!("L{i}");
        put(&level, &typed, iri(PLG, "EnforcementLevel"));
        put(
            &level,
            &predicate(PLG, "levelRank"),
            Term::literal(i.to_string(), format!("{}integer", onto_graph::XSD)),
        );
        if i < 3 {
            put(
                &level,
                &predicate(PLG, "levelBelow"),
                iri(PLG, &format!("L{}", i + 1)),
            );
        }
    }
    for (host, id) in [("HostClaude", "claude"), ("HostCodex", "codex")] {
        put(host, &typed, iri(PLG, "Host"));
        put(
            host,
            &predicate(PLG, "hostId"),
            Term::literal(id, format!("{}string", onto_graph::XSD)),
        );
    }
    for p in [
        "inheritsFrom",
        "stricterThan",
        "levelBelow",
        "moreSensitiveThan",
        "reaches",
    ] {
        put(p, &typed, iri(OWL, "TransitiveProperty"));
    }
    for class in ["BriefTemplate", "BriefInstance"] {
        put(class, &typed, iri(OWL, "Class"));
        put(class, &predicate(RDFS, "subClassOf"), iri(PLG, "Brief"));
    }
    if include_tools {
        for (tool, class, name) in [
            ("Bash", "ShellTool", "Bash"),
            ("PowerShell", "ShellTool", "PowerShell"),
            ("Cmd", "ShellTool", "cmd"),
            ("Read", "ReadTool", "Read"),
            ("Write", "MutatingTool", "Write"),
            ("Edit", "MutatingTool", "Edit"),
            ("MultiEdit", "MutatingTool", "MultiEdit"),
            ("NotebookEdit", "MutatingTool", "NotebookEdit"),
            ("ApplyPatch", "MutatingTool", "apply_patch"),
        ] {
            put(tool, &typed, iri(PLG, class));
            put(
                tool,
                &predicate(PLG, "toolName"),
                Term::literal(name, format!("{}string", onto_graph::XSD)),
            );
        }
    }
    graph
}

/// Unsupported OWL constructs are never silently treated as authority.
fn unsupported(graph: &Graph) -> Result<Vec<Error>, Error> {
    let forbidden = [
        "unionOf",
        "intersectionOf",
        "complementOf",
        "oneOf",
        "Restriction",
        "someValuesFrom",
        "allValuesFrom",
        "hasValue",
        "minCardinality",
        "maxCardinality",
        "cardinality",
        "minQualifiedCardinality",
        "maxQualifiedCardinality",
        "qualifiedCardinality",
        "onProperty",
        "disjointWith",
        "AllDisjointClasses",
        "equivalentClass",
        "equivalentProperty",
        "propertyDisjointWith",
        "hasKey",
        "withRestrictions",
        "onDatatype",
        "datatypeComplementOf",
        "inverseOf",
        "SymmetricProperty",
        "AsymmetricProperty",
        "ReflexiveProperty",
        "IrreflexiveProperty",
        "FunctionalProperty",
        "InverseFunctionalProperty",
        "propertyChainAxiom",
        "sameAs",
        "differentFrom",
        "AllDifferent",
    ];
    let mut auth = BTreeSet::new();
    let typ = predicate(RDF, "type");
    let subclass = predicate(RDFS, "subClassOf");
    for t in &graph.triples {
        if t.predicate == typ
            && (kind(graph, &t.object)
                || t.object == iri(PLG, "Tool")
                || t.object == iri(PLG, "Rule"))
        {
            auth.insert(t.subject.clone());
            if t.object == iri(PLG, "Tool") {
                for class in graph.objects(&t.subject, &typ) {
                    auth.insert(class.clone());
                }
            }
        }
        if t.predicate.strip_prefix(PLG).is_some_and(|p| {
            [
                "appliesTo",
                "scope",
                "uses",
                "inDomain",
                "inheritsFrom",
                "delegateTo",
                "linksTo",
            ]
            .contains(&p)
        }) {
            auth.insert(t.object.clone());
        }
    }
    loop {
        let before = auth.len();
        for t in &graph.triples {
            if t.predicate == subclass && (auth.contains(&t.subject) || auth.contains(&t.object)) {
                auth.insert(t.subject.clone());
                auth.insert(t.object.clone());
            }
        }
        if auth.len() == before {
            break;
        }
    }
    let mut warnings = Vec::new();
    for t in &graph.triples {
        let bad = t
            .predicate
            .strip_prefix(OWL)
            .is_some_and(|p| forbidden.contains(&p))
            || (t.predicate == typ
                && t.object
                    .as_iri()
                    .and_then(|p| p.strip_prefix(OWL))
                    .is_some_and(|p| forbidden.contains(&p)));
        if bad {
            let position = graph.positions.get(t);
            let (line, column) = position.map(|p| (p.line, p.column)).unwrap_or((0, 0));
            if auth.contains(&t.subject) || auth.contains(&t.object) {
                return Err(Error::new(
                    "PLG-5202",
                    "unsupported OWL construct in authoritative position",
                    line,
                    column,
                ));
            }
            warnings.push(Error::new(
                "PLG-5206",
                "unsupported OWL vocabulary construct ignored",
                line,
                column,
            ));
        }
    }
    Ok(warnings)
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn optional_tools_and_unsupported_authority() {
        let base = builtin_graph(false);
        assert!(!base.triples.iter().any(|t| t.subject == iri(PLG, "Bash")));
        let mut graph = builtin_graph(true);
        let typed = infer(&graph, false).unwrap();
        assert!(typed.graph.contains(
            &iri(PLG, "Bash"),
            &predicate(PLG, "hasEffect"),
            &iri(PLG, "EffectExecutes")
        ));
        graph.insert(
            triple(
                &iri(PLG, "Bash"),
                &predicate(OWL, "sameAs"),
                &iri(PLG, "Write"),
            ),
            None,
        );
        assert_eq!(infer(&graph, false).unwrap_err().code, "PLG-5202");
        let mut unused = Graph::default();
        unused.insert(
            triple(
                &Term::iri("urn:unused"),
                &predicate(OWL, "equivalentClass"),
                &Term::iri("urn:other"),
            ),
            None,
        );
        assert_eq!(infer(&unused, false).unwrap().warnings[0].code, "PLG-5206");
    }
    #[test]
    fn all_rule_forms_are_embedded() {
        assert_eq!(RULE_DATA.matches("\"id\"").count(), 27);
        for rule in [
            "R17a", "R17b", "R18a", "R18b", "R22a", "R22b", "R23a", "R23b",
        ] {
            assert!(RULE_DATA.contains(rule));
        }
    }
}

#[cfg(test)]
mod m6_tests {
    use super::*;
    fn g(s: &str) -> Graph {
        onto_graph::parse(format!("@prefix : <https://ex/> . @prefix plg: <{PLG}> . @prefix rdfs: <{RDFS}> . @prefix owl: <{OWL}> . {s}").as_bytes(),"m6.ttl","https://ex/").unwrap()
    }
    #[test]
    fn transitive_kind_authority_is_blocked_before_closure_rounds() {
        let source = g(
            ":Child rdfs:subClassOf :Parent . :Parent rdfs:subClassOf plg:Blueprint . :p rdfs:domain :Child . :x :p :y .",
        );
        let output = infer(&source, false).unwrap();
        assert!(!output.graph.contains(
            &Term::iri("https://ex/x"),
            &predicate(RDF, "type"),
            &Term::iri("https://ex/Child")
        ));
        assert!(output.warnings.iter().any(|w| w.code == "PLG-5204"));
    }
    #[test]
    fn omitted_owl_forms_are_never_silently_accepted() {
        for form in [
            "equivalentProperty",
            "propertyDisjointWith",
            "hasKey",
            "withRestrictions",
            "onDatatype",
            "datatypeComplementOf",
        ] {
            assert!(
                infer(&g(&format!(":unused owl:{form} :v .")), false)
                    .unwrap()
                    .warnings
                    .iter()
                    .any(|w| w.code == "PLG-5206")
            );
            assert_eq!(
                infer(&g(&format!(":rule a plg:Rule; owl:{form} :v .")), false)
                    .unwrap_err()
                    .code,
                "PLG-5202"
            );
        }
    }
    #[test]
    fn derivations_record_round_and_sorted_utf16_premises() {
        let output = infer(
            &g(":c rdfs:subClassOf :b . :b rdfs:subClassOf :a . :x a :c ."),
            false,
        )
        .unwrap();
        for d in output.derivations.values() {
            assert!(d.round > 0 && d.round <= output.rounds);
            assert!(
                d.premises
                    .windows(2)
                    .all(|p| triple_key(&p[0]) <= triple_key(&p[1]))
            );
            for premise in &d.premises {
                if let Some(parent) = output.derivations.get(premise) {
                    assert!(parent.round < d.round);
                }
            }
        }
    }
}
