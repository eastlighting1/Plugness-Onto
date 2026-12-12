//! D2 S2c shorthands become the same graph as their explicit Condition/JSON form.
use crate::{Error, Graph, PLG, RDF, Term, Triple, XSD};
use std::collections::BTreeSet;
pub fn expand(source: &Graph) -> Result<Graph, Error> {
    let mut graph = source.clone();
    let subjects: BTreeSet<_> = source
        .triples
        .iter()
        .filter(|t| {
            ["match", "matchArgv", "matchPath"]
                .iter()
                .any(|p| t.predicate == format!("{PLG}{p}"))
        })
        .map(|t| t.subject.clone())
        .collect();
    let mut used: BTreeSet<_> = source
        .triples
        .iter()
        .flat_map(|t| [&t.subject, &t.object])
        .filter_map(|t| {
            if let Term::Blank(s) = t {
                Some(s.clone())
            } else {
                None
            }
        })
        .collect();
    let mut next = 0;
    for subject in subjects {
        let matches: Vec<_> = source
            .triples
            .iter()
            .filter(|t| {
                t.subject == subject
                    && ["match", "matchArgv", "matchPath"]
                        .iter()
                        .any(|p| t.predicate == format!("{PLG}{p}"))
            })
            .collect();
        if matches.len() > 1 {
            return Err(Error::new(
                "PLG-3114",
                "match, matchArgv and matchPath are mutually exclusive",
                0,
                0,
            ));
        }
        let triple = matches[0];
        if triple.predicate == format!("{PLG}match") {
            continue;
        }
        let node = loop {
            let label = format!("desugar-condition-{next}");
            next += 1;
            if used.insert(label.clone()) {
                break Term::Blank(label);
            }
        };
        let position = source.positions.get(triple).cloned();
        graph.triples.remove(triple);
        graph.positions.remove(triple);
        graph.insert(
            Triple {
                subject: subject.clone(),
                predicate: format!("{PLG}match"),
                object: node.clone(),
            },
            position.clone(),
        );
        graph.insert(
            Triple {
                subject: node,
                predicate: format!(
                    "{PLG}{}",
                    if triple.predicate.ends_with("matchArgv") {
                        "argv"
                    } else {
                        "path"
                    }
                ),
                object: triple.object.clone(),
            },
            position,
        );
    }
    for triple in source
        .triples
        .iter()
        .filter(|t| t.predicate == format!("{PLG}requiredFields"))
    {
        if source
            .objects(&triple.subject, &format!("{PLG}checkSchema"))
            .next()
            .is_some()
        {
            return Err(Error::new(
                "PLG-3114",
                "requiredFields and checkSchema are mutually exclusive",
                0,
                0,
            ));
        }
        let items = source.list(&triple.object)?;
        let mut names = BTreeSet::new();
        for item in items {
            match item {
                Term::Literal {
                    value,
                    datatype,
                    language: None,
                } if datatype == format!("{XSD}string") => {
                    names.insert(value);
                }
                _ => {
                    return Err(Error::new(
                        "PLG-3106",
                        "requiredFields members must be strings",
                        0,
                        0,
                    ));
                }
            }
        }
        let value = serde_json::json!({"required":names,"type":"object"}).to_string();
        graph.triples.remove(triple);
        graph.positions.remove(triple);
        graph.insert(
            Triple {
                subject: triple.subject.clone(),
                predicate: format!("{PLG}checkSchema"),
                object: Term::literal(value, format!("{PLG}JsonText")),
            },
            source.positions.get(triple).cloned(),
        );
        // The shorthand list no longer has an owner. Remove only its cells;
        // shared cells remain an error in the pre-expansion graph validation.
        let mut cell = triple.object.clone();
        while cell != Term::iri(format!("{RDF}nil")) {
            let rest = source
                .objects(&cell, &format!("{RDF}rest"))
                .next()
                .cloned()
                .ok_or_else(|| Error::new("PLG-3205", "malformed requiredFields list", 0, 0))?;
            graph.triples.retain(|t| t.subject != cell);
            graph.positions.retain(|t, _| t.subject != cell);
            cell = rest;
        }
    }
    Ok(graph)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shorthands_are_semantic_and_exclusive() {
        let parse = |s: &str| {
            crate::parse(
                format!("@prefix p: <{PLG}> . @prefix ex: <https://ex/> . {s}").as_bytes(),
                "test",
                "https://ex/",
            )
            .unwrap()
        };
        let source = parse(
            "ex:r p:matchArgv ( \"git\" \"status\" ) . ex:c p:requiredFields ( \"z\" \"a\" ) .",
        );
        let expanded = expand(&source).unwrap();
        let explicit = parse(
            "ex:r p:match [ p:argv ( \"git\" \"status\" ) ] . ex:c p:checkSchema '{\"required\":[\"a\",\"z\"],\"type\":\"object\"}'^^p:JsonText .",
        );
        assert_eq!(
            crate::canonical::canonicalize(&expanded).unwrap().triples,
            crate::canonical::canonicalize(&explicit).unwrap().triples
        );
        assert_eq!(expand(&expanded).unwrap().triples, expanded.triples);
        assert_eq!(
            expand(&parse(
                "ex:r p:matchArgv ( \"git\" ) ; p:matchPath [ p:within \"workcell\" ] ."
            ))
            .unwrap_err()
            .code,
            "PLG-3114"
        );
    }
}
