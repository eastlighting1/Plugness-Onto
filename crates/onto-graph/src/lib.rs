//! Bounded RDF graph and Turtle parser. No network or file I/O in parsing.
pub mod canonical;
pub mod desugar;
pub mod turtle;
use std::collections::{BTreeMap, BTreeSet};
pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub const RDFS: &str = "http://www.w3.org/2000/01/rdf-schema#";
pub const OWL: &str = "http://www.w3.org/2002/07/owl#";
pub const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
pub const PLG: &str = "https://plugness.dev/onto/core#";
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Term {
    Iri(String),
    Blank(String),
    Literal {
        value: String,
        datatype: String,
        language: Option<String>,
    },
}
impl Term {
    pub fn iri(value: impl Into<String>) -> Self {
        Self::Iri(value.into())
    }
    pub fn as_iri(&self) -> Option<&str> {
        if let Self::Iri(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn text(&self) -> &str {
        match self {
            Self::Iri(s) | Self::Blank(s) => s,
            Self::Literal { value, .. } => value,
        }
    }
    pub fn literal(value: impl Into<String>, datatype: impl Into<String>) -> Self {
        Self::Literal {
            value: value.into(),
            datatype: datatype.into(),
            language: None,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Triple {
    pub subject: Term,
    pub predicate: String,
    pub object: Term,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub source: String,
    pub line: usize,
    pub column: usize,
}
#[derive(Debug, Clone, Default)]
pub struct Graph {
    pub triples: BTreeSet<Triple>,
    pub positions: BTreeMap<Triple, Position>,
}
impl Graph {
    pub fn insert(&mut self, triple: Triple, position: Option<Position>) -> bool {
        let fresh = self.triples.insert(triple.clone());
        if let Some(p) = position {
            self.positions.entry(triple).or_insert(p);
        }
        fresh
    }
    pub fn objects<'a>(
        &'a self,
        subject: &'a Term,
        predicate: &'a str,
    ) -> impl Iterator<Item = &'a Term> + 'a {
        self.triples
            .iter()
            .filter(move |t| &t.subject == subject && t.predicate == predicate)
            .map(|t| &t.object)
    }
    pub fn contains(&self, s: &Term, p: &str, o: &Term) -> bool {
        self.triples.contains(&Triple {
            subject: s.clone(),
            predicate: p.into(),
            object: o.clone(),
        })
    }
    pub fn merge(&mut self, other: Graph) {
        for triple in other.triples {
            let p = other.positions.get(&triple).cloned();
            self.insert(triple, p);
        }
    }
    pub fn list(&self, head: &Term) -> Result<Vec<Term>, Error> {
        let nil = Term::iri(format!("{RDF}nil"));
        let mut node = head.clone();
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        while node != nil {
            if result.len() >= 4096 || !seen.insert(node.clone()) {
                return Err(Error::new("PLG-3207", "cyclic or oversized RDF list", 0, 0));
            }
            let first: Vec<_> = self
                .objects(&node, &format!("{RDF}first"))
                .cloned()
                .collect();
            let rest: Vec<_> = self
                .objects(&node, &format!("{RDF}rest"))
                .cloned()
                .collect();
            if first.len() != 1 || rest.len() != 1 {
                return Err(Error::new("PLG-3207", "malformed RDF list", 0, 0));
            }
            result.push(first[0].clone());
            node = rest[0].clone();
        }
        Ok(result)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub severity: Option<&'static str>,
    pub file: Option<String>,
    pub subject: Option<String>,
    pub code: &'static str,
    pub message: String,
    pub line: usize,
    pub column: usize,
}
impl Error {
    pub fn new(code: &'static str, message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            severity: None,
            file: None,
            subject: None,
            code,
            message: message.into(),
            line,
            column,
        }
    }
}
pub fn parse(bytes: &[u8], source: &str, base: &str) -> Result<Graph, Error> {
    turtle::parse(bytes, source, base)
}

/// Validate blank-node ownership after type closure, before projection.
/// Named value objects may be shared; blank value objects cannot be shared/cyclic.
pub fn validate_blank_nodes(graph: &Graph) -> Result<Vec<Error>, Error> {
    let mut nodes = BTreeSet::new();
    let mut incoming: BTreeMap<Term, usize> = BTreeMap::new();
    let mut edges: BTreeMap<Term, Vec<Term>> = BTreeMap::new();
    for triple in &graph.triples {
        if matches!(triple.subject, Term::Blank(_)) {
            nodes.insert(triple.subject.clone());
        }
        if matches!(triple.object, Term::Blank(_)) {
            nodes.insert(triple.object.clone());
            *incoming.entry(triple.object.clone()).or_default() += 1;
            if matches!(triple.subject, Term::Blank(_)) {
                edges
                    .entry(triple.subject.clone())
                    .or_default()
                    .push(triple.object.clone());
            }
        }
        if matches!(triple.subject, Term::Blank(_))
            && triple.predicate == format!("{RDF}type")
            && triple
                .object
                .as_iri()
                .and_then(|s| s.strip_prefix(PLG))
                .is_some_and(|s| {
                    [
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
                    ]
                    .contains(&s)
                })
        {
            return Err(Error::new(
                "PLG-3202",
                "resource kind must have an IRI",
                0,
                0,
            ));
        }
    }
    if nodes.len() > 50000 {
        return Err(Error::new("PLG-2006", "blank nodes exceed 50000", 0, 0));
    }
    let mut warnings = Vec::new();
    for node in &nodes {
        match incoming.get(node).copied().unwrap_or(0) {
            0 => warnings.push(Error::new("PLG-3211", "orphan blank node ignored", 0, 0)),
            1 => {}
            _ => {
                return Err(Error::new(
                    "PLG-3207",
                    "blank node has multiple owners",
                    0,
                    0,
                ));
            }
        }
    }
    // Iterative color walk keeps adversarial chains off the Rust call stack.
    let mut done = BTreeSet::new();
    for node in nodes {
        if done.contains(&node) {
            continue;
        }
        let mut stack = vec![(node, false)];
        let mut visiting = BTreeSet::new();
        while let Some((node, exit)) = stack.pop() {
            if exit {
                visiting.remove(&node);
                done.insert(node);
                continue;
            }
            if done.contains(&node) {
                continue;
            }
            if !visiting.insert(node.clone()) {
                return Err(Error::new("PLG-3207", "blank node cycle", 0, 0));
            }
            stack.push((node.clone(), true));
            for next in edges.get(&node).into_iter().flatten() {
                stack.push((next.clone(), false));
            }
        }
    }
    Ok(warnings)
}
