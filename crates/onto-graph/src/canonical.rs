//! D2 13.2 structural canonical labels. Labels are comparison keys, never node
//! identities: equal objects in different owners/list positions must not merge.
use crate::{Error, Graph, RDF, Term, XSD};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn term(t: &Term, blanks: &BTreeMap<Term, String>) -> String {
    match t {
        Term::Iri(s) => format!("<{s}>"),
        Term::Blank(_) => blanks[t].clone(),
        Term::Literal {
            value,
            datatype,
            language,
        } => {
            let q = quoted(value);
            if let Some(l) = language {
                format!("{q}@{l}")
            } else if datatype == &format!("{XSD}string") {
                q
            } else {
                format!("{q}^^<{datatype}>")
            }
        }
    }
}

#[derive(Debug)]
pub struct Canonical {
    pub labels: BTreeMap<Term, String>,
    pub triples: Vec<String>,
}

pub fn canonicalize(graph: &Graph) -> Result<Canonical, Error> {
    let mut pending: BTreeSet<Term> = graph
        .triples
        .iter()
        .flat_map(|t| [&t.subject, &t.object])
        .filter(|n| matches!(n, Term::Blank(_)))
        .cloned()
        .collect();
    let mut edges: BTreeMap<Term, Vec<&crate::Triple>> = BTreeMap::new();
    for t in &graph.triples {
        edges.entry(t.subject.clone()).or_default().push(t);
    }
    let mut forms = BTreeMap::new();
    let mut named_tails = BTreeMap::new();
    for node in &pending {
        if edges.get(node).into_iter().flatten().any(|t| {
            t.predicate == format!("{RDF}rest")
                && matches!(t.object, Term::Iri(_))
                && t.object != Term::iri(format!("{RDF}nil"))
        }) {
            named_tails.insert(node.clone(), graph.list(node)?);
        }
    }
    // Resolve each dependency edge once. Scanning every unresolved node for
    // every list tail made a valid 4096-item collection quadratic before any
    // structural serialization, and violated the fuzz per-input deadline.
    let mut remaining = BTreeMap::new();
    let mut dependents: BTreeMap<Term, BTreeSet<Term>> = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for node in &pending {
        let mut dependencies = BTreeSet::new();
        for t in edges.get(node).into_iter().flatten() {
            if matches!(t.object, Term::Blank(_)) {
                dependencies.insert(t.object.clone());
            }
        }
        for t in named_tails.get(node).into_iter().flatten() {
            if matches!(t, Term::Blank(_)) {
                dependencies.insert(t.clone());
            }
        }
        remaining.insert(node.clone(), dependencies.len());
        if dependencies.is_empty() {
            ready.insert(node.clone());
        }
        for dependency in dependencies {
            dependents
                .entry(dependency)
                .or_default()
                .insert(node.clone());
        }
    }
    let mut bytes = 0usize;
    while !pending.is_empty() {
        if ready.is_empty() {
            return Err(Error::new("PLG-3207", "cyclic blank-node structure", 0, 0));
        }
        let batch = std::mem::take(&mut ready);
        for node in batch {
            let outgoing: Vec<_> = edges.get(&node).into_iter().flatten().copied().collect();
            let list = outgoing.iter().any(|t| {
                t.predicate == format!("{RDF}first") || t.predicate == format!("{RDF}rest")
            });
            let form = if list {
                let first: Vec<_> = outgoing
                    .iter()
                    .filter(|t| t.predicate == format!("{RDF}first"))
                    .collect();
                let rest: Vec<_> = outgoing
                    .iter()
                    .filter(|t| t.predicate == format!("{RDF}rest"))
                    .collect();
                if first.len() != 1 || rest.len() != 1 {
                    return Err(Error::new("PLG-3207", "malformed canonical list", 0, 0));
                }
                let head = term(&first[0].object, &forms);
                if let Some(items) = named_tails.get(&node) {
                    format!(
                        "({})",
                        items
                            .iter()
                            .map(|t| term(t, &forms))
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                } else if rest[0].object == Term::iri(format!("{RDF}nil")) {
                    format!("({head})")
                } else {
                    let tail = forms
                        .get(&rest[0].object)
                        .and_then(|s| s.strip_prefix('('))
                        .and_then(|s| s.strip_suffix(')'))
                        .ok_or_else(|| Error::new("PLG-3207", "list tail is not a list", 0, 0))?;
                    format!("({head} {tail})")
                }
            } else {
                let mut fields: Vec<_> = outgoing
                    .iter()
                    .map(|t| format!("<{}> {} ;", t.predicate, term(&t.object, &forms)))
                    .collect();
                fields.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
                format!("[{}]", fields.concat())
            };
            bytes = bytes.saturating_add(form.len());
            if bytes > 64 * 1024 * 1024 {
                return Err(Error::new(
                    "PLG-2006",
                    "canonical blank-node forms exceed memory budget",
                    0,
                    0,
                ));
            }
            forms.insert(node.clone(), form);
            pending.remove(&node);
            for dependent in dependents.get(&node).into_iter().flatten() {
                let count = remaining
                    .get_mut(dependent)
                    .expect("known blank dependency");
                *count -= 1;
                if *count == 0 {
                    ready.insert(dependent.clone());
                }
            }
        }
    }
    let mut siblings = BTreeSet::new();
    for t in &graph.triples {
        if let Some(form) = forms.get(&t.object) {
            if t.predicate != format!("{RDF}first")
                && t.predicate != format!("{RDF}rest")
                && !siblings.insert((t.subject.clone(), t.predicate.clone(), form.clone()))
            {
                let p = graph.positions.get(t);
                return Err(Error::new(
                    "PLG-3110",
                    "duplicate structural sibling value object",
                    p.map_or(0, |p| p.line),
                    p.map_or(0, |p| p.column),
                ));
            }
        }
    }
    let labels: BTreeMap<_, _> = forms
        .into_iter()
        .map(|(n, f)| {
            (
                n,
                format!(
                    "_:b{}",
                    &format!("{:x}", Sha256::digest(f.as_bytes()))[..16]
                ),
            )
        })
        .collect();
    let mut triples: Vec<_> = graph
        .triples
        .iter()
        .map(|t| {
            format!(
                "{} <{}> {}",
                term(&t.subject, &labels),
                t.predicate,
                term(&t.object, &labels)
            )
        })
        .collect();
    triples.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    Ok(Canonical { labels, triples })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn graph(s: &str) -> Graph {
        crate::parse(
            format!("@prefix ex:<https://example.org/#>. {s}").as_bytes(),
            "a.ttl",
            "https://example.org/",
        )
        .unwrap()
    }
    #[test]
    fn nested_lists_relabel_and_reorder_are_canonical() {
        let a = graph("ex:a ex:value _:x. _:x ex:z ( [ ex:n 2 ] [ ex:n 1 ] ); ex:a \"a\".");
        let b = graph("_:other ex:a \"a\"; ex:z ( [ ex:n 2 ] [ ex:n 1 ] ). ex:a ex:value _:other.");
        let x = canonicalize(&a).unwrap();
        let y = canonicalize(&b).unwrap();
        assert_eq!(x.triples, y.triples);
        assert!(
            x.labels
                .values()
                .all(|l| l.len() == 19 && l.starts_with("_:b"))
        );
        let different = graph("ex:a ex:value [ex:z ([ex:n 1] [ex:n 2]);ex:a \"a\"].");
        assert_ne!(x.triples, canonicalize(&different).unwrap().triples);
        let named_tail = graph(
            "ex:a ex:v _:head. _:head <http://www.w3.org/1999/02/22-rdf-syntax-ns#first> 1; <http://www.w3.org/1999/02/22-rdf-syntax-ns#rest> ex:tail. ex:tail <http://www.w3.org/1999/02/22-rdf-syntax-ns#first> [ex:n 2]; <http://www.w3.org/1999/02/22-rdf-syntax-ns#rest> <http://www.w3.org/1999/02/22-rdf-syntax-ns#nil>.",
        );
        assert!(canonicalize(&named_tail).is_ok());
    }
    #[test]
    fn exact_digest_and_duplicate_siblings_vs_repeated_list_values() {
        let g = graph("ex:a ex:v [ex:n 1].");
        let c = canonicalize(&g).unwrap();
        let expected=format!("_:b{}",&format!("{:x}",Sha256::digest(b"[<https://example.org/#n> \"1\"^^<http://www.w3.org/2001/XMLSchema#integer> ;]"))[..16]);
        assert_eq!(c.labels.values().next().unwrap(), &expected);
        assert_eq!(
            canonicalize(&graph("ex:a ex:v [ex:n 1], [ex:n 1]."))
                .unwrap_err()
                .code,
            "PLG-3110"
        );
        let repeated = graph("ex:a ex:v ([ex:n 1] [ex:n 1]). ex:b ex:v [ex:n 1].");
        assert!(canonicalize(&repeated).is_ok());
        assert_eq!(
            repeated
                .list(
                    repeated
                        .objects(
                            &Term::iri("https://example.org/#a"),
                            "https://example.org/#v"
                        )
                        .next()
                        .unwrap()
                )
                .unwrap()
                .len(),
            2
        );
    }
}
