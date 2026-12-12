//! Read-only, bounded SPARQL evaluation. No network or filesystem capabilities.
use onto_graph::{Graph, Term};
use oxrdf::{Literal, NamedNode, Variable};
use spareval::{InternalQuad, QueryEvaluator, QueryResults, QueryableDataset};
use spargebra::{
    Query,
    algebra::{
        AggregateExpression, AggregateFunction, Expression, Function, GraphPattern, OrderExpression,
    },
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    rc::Rc,
    time::{Duration, Instant},
};

#[derive(Debug, Clone)]
pub struct QueryError {
    pub code: &'static str,
    pub message: String,
    pub timeout: bool,
}
impl std::fmt::Display for QueryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for QueryError {}
fn err(code: &'static str, message: impl Into<String>) -> QueryError {
    QueryError {
        code,
        message: message.into(),
        timeout: false,
    }
}
#[derive(Debug, Clone)]
pub struct Options {
    pub max_bytes: usize,
    pub limit: usize,
    pub timeout: Duration,
    pub path_steps: usize,
    pub bindings: BTreeMap<String, Term>,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            max_bytes: 16384,
            limit: 10000,
            timeout: Duration::from_secs(5),
            path_steps: 1_000_000,
            bindings: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryResult {
    pub variables: Vec<String>,
    pub rows: Vec<Vec<Option<Term>>>,
    pub boolean: Option<bool>,
    pub truncated: bool,
}
const NT: &str = "urn:plugness:query:nt";
/// Lexical guard skips comments, string literals, IRIs, variables and prefixed names.
/// It runs before parsing/evaluation; no update or remote dataset is ever executed.
pub fn validate(text: &str, max_bytes: usize) -> Result<(), QueryError> {
    if text.len() > max_bytes {
        return Err(err("PLG-5302", "query byte limit exceeded"));
    }
    let b = text.as_bytes();
    let mut i = 0;
    let mut depth = 0usize;
    while i < b.len() {
        match b[i] {
            b'#' => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'\'' | b'"' => {
                let q = b[i];
                let long = b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q);
                i += if long { 3 } else { 1 };
                while i < b.len() {
                    if b[i] == b'\\' {
                        i = (i + 2).min(b.len());
                        continue;
                    }
                    if b[i] == q
                        && (!long || (b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q)))
                    {
                        i += if long { 3 } else { 1 };
                        break;
                    }
                    i += 1;
                }
            }
            b'<' => {
                if b.get(i + 1)
                    .is_some_and(|c| !c.is_ascii_whitespace() && *c != b'=')
                    && b[i + 1..].contains(&b'>')
                {
                    i += 1;
                    while i < b.len() && b[i] != b'>' {
                        i += 1;
                    }
                    i = (i + 1).min(b.len());
                } else {
                    i += 1;
                }
            }
            b'?' | b'$' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
            }
            b'(' | b'{' => {
                depth += 1;
                if depth > 128 {
                    return Err(err("PLG-5302", "query nesting limit exceeded"));
                }
                i += 1;
            }
            b')' | b'}' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            c if c.is_ascii_alphabetic() || c == b'_' => {
                let start = i;
                while i < b.len()
                    && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b':' | b'-'))
                {
                    i += 1;
                }
                let word = &text[start..i];
                if !word.contains(':')
                    && [
                        "INSERT",
                        "DELETE",
                        "LOAD",
                        "CLEAR",
                        "CREATE",
                        "DROP",
                        "COPY",
                        "MOVE",
                        "ADD",
                        "WITH",
                        "USING",
                        "SERVICE",
                        "FROM",
                        "GRAPH",
                        "RAND",
                        "NOW",
                        "UUID",
                        "STRUUID",
                        "BNODE",
                        "SAMPLE",
                        "CONSTRUCT",
                        "DESCRIBE",
                    ]
                    .contains(&word.to_ascii_uppercase().as_str())
                {
                    return Err(err(
                        "PLG-5301",
                        format!("forbidden SPARQL construct {word} at byte {start}"),
                    ));
                }
            }
            _ => i += 1,
        }
    }
    Ok(())
}
fn ox(t: &Term) -> Result<oxrdf::Term, QueryError> {
    Ok(match t {
        Term::Iri(v) => NamedNode::new(v)
            .map_err(|e| err("PLG-5303", e.to_string()))?
            .into(),
        Term::Blank(v) => oxrdf::BlankNode::new_unchecked(format!(
            "b{}",
            v.as_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        ))
        .into(),
        Term::Literal {
            value,
            datatype,
            language,
        } => if let Some(lang) = language {
            Literal::new_language_tagged_literal(value, lang)
                .map_err(|e| err("PLG-5303", e.to_string()))?
        } else {
            Literal::new_typed_literal(
                value,
                NamedNode::new(datatype).map_err(|e| err("PLG-5303", e.to_string()))?,
            )
        }
        .into(),
    })
}
fn native(t: &oxrdf::Term) -> Term {
    match t {
        oxrdf::Term::NamedNode(n) => Term::iri(n.as_str()),
        oxrdf::Term::BlankNode(n) => Term::Blank(n.as_str().into()),
        oxrdf::Term::Literal(l) => Term::Literal {
            value: l.value().into(),
            datatype: l.datatype().as_str().into(),
            language: l.language().map(str::to_owned),
        },
    }
}
pub fn ntriples(t: &Term) -> String {
    if let Term::Blank(v) = t {
        format!("_:{v}")
    } else {
        ox(t).map(|x| x.to_string()).unwrap_or_default()
    }
}
#[derive(Clone)]
struct Budget {
    end: Instant,
    steps: Rc<Cell<usize>>,
    max: usize,
}
impl Budget {
    fn check(&self) -> Result<(), QueryError> {
        if Instant::now() >= self.end {
            return Err(QueryError {
                code: "PLG-5302",
                message: "query deadline exceeded".into(),
                timeout: true,
            });
        }
        if self.steps.get() > self.max {
            return Err(err("PLG-5302", "query path/scan step limit exceeded"));
        }
        Ok(())
    }
    fn step(&self) -> Result<(), QueryError> {
        self.steps.set(self.steps.get().saturating_add(1));
        self.check()
    }
}
#[derive(Clone)]
struct Dataset {
    triples: Rc<Vec<(oxrdf::Term, oxrdf::Term, oxrdf::Term)>>,
    budget: Budget,
}
impl QueryableDataset for Dataset {
    type InternalTerm = oxrdf::Term;
    type Error = QueryError;
    fn internalize_term(&self, t: oxrdf::Term) -> Result<oxrdf::Term, QueryError> {
        self.budget.check()?;
        Ok(t)
    }
    fn externalize_term(&self, t: oxrdf::Term) -> Result<oxrdf::Term, QueryError> {
        self.budget.check()?;
        Ok(t)
    }
    fn internal_quads_for_pattern(
        &self,
        s: Option<&oxrdf::Term>,
        p: Option<&oxrdf::Term>,
        o: Option<&oxrdf::Term>,
        g: Option<Option<&oxrdf::Term>>,
    ) -> Box<dyn Iterator<Item = Result<InternalQuad<Self>, QueryError>>> {
        if matches!(g, Some(Some(_))) {
            return Box::new(std::iter::empty());
        }
        let (s, p, o) = (s.cloned(), p.cloned(), o.cloned());
        let data = self.clone();
        let mut i = 0;
        let mut done = false;
        Box::new(std::iter::from_fn(move || {
            if done {
                return None;
            }
            while i < data.triples.len() {
                if let Err(e) = data.budget.check() {
                    done = true;
                    return Some(Err(e));
                }
                let (a, b, c) = &data.triples[i];
                i += 1;
                if s.as_ref().is_none_or(|x| x == a)
                    && p.as_ref().is_none_or(|x| x == b)
                    && o.as_ref().is_none_or(|x| x == c)
                {
                    if let Err(e) = data.budget.step() {
                        done = true;
                        return Some(Err(e));
                    }
                    return Some(Ok(InternalQuad {
                        subject: a.clone(),
                        predicate: b.clone(),
                        object: c.clone(),
                        graph_name: None,
                    }));
                }
            }
            None
        }))
    }
}
fn nt_expr(v: &Variable) -> OrderExpression {
    OrderExpression::Asc(Expression::FunctionCall(
        Function::Custom(NamedNode::new_unchecked(NT)),
        vec![Expression::Variable(v.clone())],
    ))
}
fn deterministic(pattern: &mut GraphPattern) {
    match pattern {
        GraphPattern::Join { left, right }
        | GraphPattern::Union { left, right }
        | GraphPattern::Minus { left, right }
        | GraphPattern::LeftJoin { left, right, .. } => {
            deterministic(left);
            deterministic(right);
        }
        GraphPattern::Project { inner, variables } => {
            deterministic(inner);
            let tie: Vec<_> = variables.iter().map(nt_expr).collect();
            if let GraphPattern::OrderBy { expression, .. } = inner.as_mut() {
                expression.extend(tie);
            } else {
                let old = std::mem::replace(inner.as_mut(), GraphPattern::Bgp { patterns: vec![] });
                **inner = GraphPattern::OrderBy {
                    inner: Box::new(old),
                    expression: tie,
                };
            }
        }
        GraphPattern::Group {
            inner,
            variables,
            aggregates,
        } => {
            deterministic(inner);
            let concats: Vec<_> = aggregates
                .iter()
                .filter(|(_, a)| {
                    matches!(
                        a,
                        AggregateExpression::FunctionCall {
                            name: AggregateFunction::GroupConcat { .. },
                            ..
                        }
                    )
                })
                .cloned()
                .collect();
            if !concats.is_empty() {
                let rest: Vec<_> = aggregates
                    .iter()
                    .filter(|(_, a)| {
                        !matches!(
                            a,
                            AggregateExpression::FunctionCall {
                                name: AggregateFunction::GroupConcat { .. },
                                ..
                            }
                        )
                    })
                    .cloned()
                    .collect();
                let mut combined = GraphPattern::Group {
                    inner: inner.clone(),
                    variables: variables.clone(),
                    aggregates: rest,
                };
                for agg in concats {
                    let AggregateExpression::FunctionCall { expr, .. } = &agg.1 else {
                        unreachable!()
                    };
                    let sorted = GraphPattern::OrderBy {
                        inner: inner.clone(),
                        expression: vec![OrderExpression::Asc(Expression::FunctionCall(
                            Function::Custom(NamedNode::new_unchecked(NT)),
                            vec![expr.clone()],
                        ))],
                    };
                    let group = GraphPattern::Group {
                        inner: Box::new(sorted),
                        variables: variables.clone(),
                        aggregates: vec![agg],
                    };
                    combined = GraphPattern::Join {
                        left: Box::new(combined),
                        right: Box::new(group),
                    };
                }
                *pattern = combined;
            }
        }
        GraphPattern::Filter { inner, .. }
        | GraphPattern::Extend { inner, .. }
        | GraphPattern::OrderBy { inner, .. }
        | GraphPattern::Distinct { inner }
        | GraphPattern::Reduced { inner }
        | GraphPattern::Slice { inner, .. }
        | GraphPattern::Graph { inner, .. }
        | GraphPattern::Service { inner, .. } => deterministic(inner),
        _ => {}
    }
}
pub fn execute(graph: &Graph, text: &str, options: &Options) -> Result<QueryResult, QueryError> {
    validate(text, options.max_bytes)?;
    if options.limit == 0
        || options.limit > 100000
        || options.timeout.is_zero()
        || options.timeout > Duration::from_secs(60)
    {
        return Err(err("PLG-5302", "invalid query limit/timeout"));
    }
    let prefixes = format!(
        "PREFIX plg: <{}> PREFIX rdf: <{}> PREFIX rdfs: <{}> PREFIX xsd: <{}>\n",
        onto_graph::PLG,
        onto_graph::RDF,
        onto_graph::RDFS,
        onto_graph::XSD
    );
    let mut query = Query::parse(&format!("{prefixes}{text}"), None).map_err(|e| {
        let message = e.to_string();
        let message = if let Some(rest) = message.strip_prefix("error at ") {
            if let Some((line, rest)) = rest.split_once(':') {
                if let Ok(line) = line.parse::<usize>() {
                    format!("error at {}:{rest}", line.saturating_sub(1).max(1))
                } else {
                    message
                }
            } else {
                message
            }
        } else {
            message
        };
        err("PLG-5303", message)
    })?;
    match &mut query {
        Query::Select {
            dataset, pattern, ..
        }
        | Query::Ask {
            dataset, pattern, ..
        } => {
            if dataset.is_some() {
                return Err(err("PLG-5301", "external dataset forbidden"));
            }
            safe_pattern(pattern)?;
            deterministic(pattern);
        }
        _ => return Err(err("PLG-5301", "only SELECT and ASK allowed")),
    }
    let budget = Budget {
        end: Instant::now() + options.timeout,
        steps: Rc::new(Cell::new(0)),
        max: if query.to_sse().contains("(path ") {
            options.path_steps
        } else {
            usize::MAX
        },
    };
    let mut triples = Vec::new();
    for t in &graph.triples {
        budget.check()?;
        triples.push((
            ox(&t.subject)?,
            ox(&Term::iri(&t.predicate))?,
            ox(&t.object)?,
        ));
    }
    let data = Dataset {
        triples: Rc::new(triples),
        budget: budget.clone(),
    };
    let substitutions = options
        .bindings
        .iter()
        .map(|(v, t)| {
            Ok((
                Variable::new(v.trim_start_matches('?'))
                    .map_err(|e| err("PLG-5303", e.to_string()))?,
                ox(t)?,
            ))
        })
        .collect::<Result<Vec<_>, QueryError>>()?;
    let evaluator = QueryEvaluator::new()
        .without_optimizations()
        .with_custom_function(NamedNode::new_unchecked(NT), |args| {
            args.first()
                .map(|t| Literal::new_simple_literal(t.to_string()).into())
        });
    let evaluation = evaluator
        .execute_with_substituted_variables(data, &query, substitutions)
        .map_err(|e| {
            budget
                .check()
                .err()
                .unwrap_or_else(|| err("PLG-5303", e.to_string()))
        })?;
    let mut result = QueryResult {
        variables: vec![],
        rows: vec![],
        boolean: None,
        truncated: false,
    };
    match evaluation {
        QueryResults::Boolean(b) => result.boolean = Some(b),
        QueryResults::Solutions(rows) => {
            result.variables = rows
                .variables()
                .iter()
                .map(|v| v.as_str().to_owned())
                .collect();
            for row in rows {
                budget.check()?;
                let row = row.map_err(|e| {
                    budget
                        .check()
                        .err()
                        .unwrap_or_else(|| err("PLG-5303", e.to_string()))
                })?;
                if result.rows.len() == options.limit {
                    result.truncated = true;
                    break;
                }
                result.rows.push(
                    result
                        .variables
                        .iter()
                        .map(|v| row.get(v.as_str()).map(native))
                        .collect(),
                );
            }
        }
        _ => return Err(err("PLG-5301", "non-read-only result")),
    }
    budget.check()?;
    Ok(result)
}
fn safe_expression(e: &Expression) -> Result<(), QueryError> {
    use Expression::*;
    match e {
        FunctionCall(f, args) => {
            if matches!(
                f,
                Function::Rand
                    | Function::Now
                    | Function::Uuid
                    | Function::StrUuid
                    | Function::BNode
            ) {
                return Err(err("PLG-5301", "nondeterministic function forbidden"));
            }
            for a in args {
                safe_expression(a)?;
            }
        }
        Or(a, b)
        | And(a, b)
        | Equal(a, b)
        | SameTerm(a, b)
        | Greater(a, b)
        | GreaterOrEqual(a, b)
        | Less(a, b)
        | LessOrEqual(a, b)
        | Add(a, b)
        | Subtract(a, b)
        | Multiply(a, b)
        | Divide(a, b) => {
            safe_expression(a)?;
            safe_expression(b)?;
        }
        In(a, values) => {
            safe_expression(a)?;
            for v in values {
                safe_expression(v)?;
            }
        }
        UnaryPlus(a) | UnaryMinus(a) | Not(a) => safe_expression(a)?,
        Exists(p) => safe_pattern(p)?,
        If(a, b, c) => {
            safe_expression(a)?;
            safe_expression(b)?;
            safe_expression(c)?;
        }
        Coalesce(values) => {
            for v in values {
                safe_expression(v)?;
            }
        }
        _ => {}
    }
    Ok(())
}
fn safe_pattern(p: &GraphPattern) -> Result<(), QueryError> {
    use GraphPattern::*;
    match p {
        Graph { .. } | Service { .. } => {
            return Err(err("PLG-5301", "named graph or SERVICE forbidden"));
        }
        Join { left, right } | Union { left, right } | Minus { left, right } => {
            safe_pattern(left)?;
            safe_pattern(right)?;
        }
        LeftJoin {
            left,
            right,
            expression,
        } => {
            safe_pattern(left)?;
            safe_pattern(right)?;
            if let Some(e) = expression {
                safe_expression(e)?;
            }
        }
        Filter { expr, inner } => {
            safe_expression(expr)?;
            safe_pattern(inner)?;
        }
        Extend {
            inner, expression, ..
        } => {
            safe_pattern(inner)?;
            safe_expression(expression)?;
        }
        OrderBy { inner, expression } => {
            safe_pattern(inner)?;
            for e in expression {
                let (OrderExpression::Asc(e) | OrderExpression::Desc(e)) = e;
                safe_expression(e)?;
            }
        }
        Group {
            inner, aggregates, ..
        } => {
            safe_pattern(inner)?;
            for (_, a) in aggregates {
                if let AggregateExpression::FunctionCall { name, expr, .. } = a {
                    if matches!(name, AggregateFunction::Sample) {
                        return Err(err("PLG-5301", "SAMPLE forbidden"));
                    }
                    safe_expression(expr)?;
                }
            }
        }
        Project { inner, .. } | Distinct { inner } | Reduced { inner } | Slice { inner, .. } => {
            safe_pattern(inner)?
        }
        _ => {}
    }
    Ok(())
}
pub const NAMED_QUERIES: &[(&str, &str, &str)] = &[
    (
        "reach-egress",
        "Which roles can reach the outside?",
        include_str!("../../../plugness-onto/queries/reach-egress.rq"),
    ),
    (
        "secret-tools-by-role",
        "Which role uses which secret-bearing tool?",
        include_str!("../../../plugness-onto/queries/secret-tools-by-role.rq"),
    ),
    (
        "unused-classes",
        "Which tool classes are unused?",
        include_str!("../../../plugness-onto/queries/unused-classes.rq"),
    ),
    (
        "secret-and-network",
        "Which roles combine network and secret tools?",
        include_str!("../../../plugness-onto/queries/secret-and-network.rq"),
    ),
    (
        "effects-by-role",
        "Which effects can roles cause, by how many tools?",
        include_str!("../../../plugness-onto/queries/effects-by-role.rq"),
    ),
    (
        "delegation-reach",
        "Which roles can reach other roles?",
        include_str!("../../../plugness-onto/queries/delegation-reach.rq"),
    ),
    (
        "tools-without-rule",
        "Which role tools have no matching rule?",
        include_str!("../../../plugness-onto/queries/tools-without-rule.rq"),
    ),
    (
        "shell-without-guard",
        "Which shell tools have no ask or deny guard?",
        include_str!("../../../plugness-onto/queries/shell-without-guard.rq"),
    ),
    (
        "write-with-web",
        "Which roles combine web and mutation?",
        include_str!("../../../plugness-onto/queries/write-with-web.rq"),
    ),
    (
        "domain-members",
        "Which roles belong to which domains?",
        include_str!("../../../plugness-onto/queries/domain-members.rq"),
    ),
    (
        "required-levels",
        "Which tools require L2 or higher?",
        include_str!("../../../plugness-onto/queries/required-levels.rq"),
    ),
    (
        "reach-secret",
        "Which roles can reach secret-bearing tools?",
        include_str!("../../../plugness-onto/queries/reach-secret.rq"),
    ),
];
pub fn named(name: &str) -> Result<&'static str, QueryError> {
    NAMED_QUERIES
        .iter()
        .find(|q| q.0 == name)
        .map(|q| q.2)
        .ok_or_else(|| {
            err(
                "PLG-4001",
                format!(
                    "unknown query {name}; available: {}",
                    NAMED_QUERIES
                        .iter()
                        .map(|q| q.0)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )
        })
}
pub fn term_json(t: &Term) -> serde_json::Value {
    use serde_json::json;
    match t {
        Term::Iri(v) => json!({"type":"iri","value":v,"datatype":null,"lang":null}),
        Term::Blank(v) => json!({"type":"bnode","value":v,"datatype":null,"lang":null}),
        Term::Literal {
            value,
            datatype,
            language,
        } => json!({"type":"literal","value":value,"datatype":datatype,"lang":language}),
    }
}
impl QueryResult {
    pub fn fep_json(&self) -> serde_json::Value {
        use serde_json::json;
        let rows: Vec<_> = self
            .rows
            .iter()
            .map(|r| {
                self.variables
                    .iter()
                    .zip(r)
                    .filter_map(|(v, t)| t.as_ref().map(|t| (v.clone(), term_json(t))))
                    .collect::<serde_json::Map<_, _>>()
            })
            .collect();
        json!({"variables":self.variables,"rows":rows,"boolean":self.boolean,"truncated":self.truncated,"diagnostics":[]})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn graph() -> Graph {
        onto_graph::parse(
            b"@prefix : <https://ex/> . :a :p 2 . :b :p 1 . :c :p 1 .",
            "test.ttl",
            "https://ex/",
        )
        .unwrap()
    }
    #[test]
    fn order_ties_and_limits_are_deterministic() {
        let o = Options {
            limit: 2,
            ..Options::default()
        };
        let r = execute(
            &graph(),
            "SELECT ?s ?v WHERE { ?s <https://ex/p> ?v } ORDER BY ?v",
            &o,
        )
        .unwrap();
        assert_eq!(r.rows[0][0], Some(Term::iri("https://ex/b")));
        assert_eq!(r.rows[1][0], Some(Term::iri("https://ex/c")));
        assert!(r.truncated);
        assert_eq!(
            r,
            execute(
                &graph(),
                "SELECT ?s ?v WHERE { ?s <https://ex/p> ?v } ORDER BY ?v",
                &o
            )
            .unwrap()
        );
    }
    #[test]
    fn forbidden_constructs_are_rejected_but_literal_words_are_allowed() {
        for q in [
            "INSERT DATA {<urn:s> <urn:p> <urn:o>}",
            "SELECT * WHERE { SERVICE <https://example.test/> {?s ?p ?o} }",
            "SELECT (RAND() AS ?v) WHERE {}",
            "SELECT * FROM <https://example.test/> WHERE {?s ?p ?o}",
            "ASK { GRAPH ?g {?s ?p ?o} }",
            "SELECT (SAMPLE(?v) AS ?s) WHERE {?a ?b ?v}",
            "SELECT * WHERE {?s ?p ?v FILTER(?v <1) SERVICE <https://example.test/> {?a ?b ?c}}",
        ] {
            assert_eq!(
                execute(&graph(), q, &Options::default()).unwrap_err().code,
                "PLG-5301",
                "{q}"
            );
        }
        assert_eq!(
            execute(
                &graph(),
                "ASK { VALUES ?x {\"SERVICE RAND FROM\"} }",
                &Options::default()
            )
            .unwrap()
            .boolean,
            Some(true)
        );
    }
    #[test]
    fn concatenation_members_sorted_and_multiple_aggregates() {
        let q = "SELECT (GROUP_CONCAT(?x; separator=\",\") AS ?a) (GROUP_CONCAT(?y; separator=\",\") AS ?b) WHERE { VALUES (?x ?y) {(\"b\" \"a\") (\"a\" \"b\")} }";
        let r = execute(&Graph::default(), q, &Options::default()).unwrap();
        assert_eq!(r.rows[0][0].as_ref().unwrap().text(), "a,b");
        assert_eq!(r.rows[0][1].as_ref().unwrap().text(), "a,b");
    }
    #[test]
    fn bounded_deadline_steps_and_syntax() {
        let mut o = Options {
            path_steps: 1,
            ..Options::default()
        };
        assert_eq!(
            execute(&graph(), "SELECT * WHERE {?s <https://ex/p>* ?o}", &o)
                .unwrap_err()
                .code,
            "PLG-5302"
        );
        o.path_steps = 1_000_000;
        o.timeout = Duration::from_nanos(1);
        assert!(execute(&graph(), "ASK {?s ?p ?o}", &o).unwrap_err().timeout);
        let e = execute(&graph(), "SELECT WHERE {", &Options::default()).unwrap_err();
        assert_eq!(e.code, "PLG-5303");
        assert!(e.message.contains("line") || e.message.contains(':'));
    }
}
#[cfg(test)]
mod named_corpus {
    use super::*;
    #[test]
    fn twelve_named_queries_match_expected_on_both_and_source() {
        assert_eq!(NAMED_QUERIES.len(), 12);
        for (name, _, query) in NAMED_QUERIES {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("../../plugness-onto/corpus/queries/{name}"));
            let mut g = onto_graph::parse(
                &std::fs::read(root.join("project.ttl")).unwrap(),
                "project.ttl",
                "https://example.test/",
            )
            .unwrap();
            g.merge(onto_infer::builtin_graph(true));
            let full = onto_infer::infer(&g, false).unwrap().graph;
            let expected: serde_json::Value =
                serde_json::from_slice(&std::fs::read(root.join("expected.json")).unwrap())
                    .unwrap();
            let r = execute(&full, query, &Options::default()).unwrap();
            let rows = serde_json::json!(
                r.rows
                    .iter()
                    .map(|row| row
                        .iter()
                        .map(|t| t.as_ref().map(ntriples))
                        .collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            );
            assert_eq!(rows, expected, "{name}");
            if *name != "effects-by-role" {
                assert_eq!(
                    execute(&g, query, &Options::default()).unwrap(),
                    r,
                    "source/{name}"
                );
            }
        }
    }
}
#[cfg(test)]
mod boundary_cases {
    use super::*;
    #[test]
    fn tc156_157_every_forbidden_keyword_and_not_literal_false_positives() {
        for construct in [
            "INSERT",
            "DELETE",
            "LOAD",
            "CLEAR",
            "CREATE",
            "DROP",
            "COPY",
            "MOVE",
            "ADD",
            "WITH",
            "USING",
            "SERVICE",
            "FROM",
            "GRAPH",
            "CONSTRUCT",
            "DESCRIBE",
            "RAND",
            "NOW",
            "UUID",
            "STRUUID",
            "BNODE",
            "SAMPLE",
        ] {
            assert_eq!(
                validate(&format!("SELECT * WHERE {{ {construct} }}"), 16384)
                    .unwrap_err()
                    .code,
                "PLG-5301",
                "{construct}"
            );
            assert!(
                validate(
                    &format!(
                        "SELECT ?{construct} WHERE {{VALUES ?{construct} {{\"{construct}\"}}}}"
                    ),
                    16384
                )
                .is_ok()
            );
        }
    }
    #[test]
    fn tc158_159_163_exact_byte_limits_and_original_syntax_position() {
        for max in [16384, 65536] {
            let mut text = "ASK {} #".to_owned();
            text.push_str(&"x".repeat(max - text.len()));
            let options = Options {
                max_bytes: max,
                ..Options::default()
            };
            assert!(
                execute(&Graph::default(), &text, &options)
                    .unwrap()
                    .boolean
                    .unwrap()
            );
            text.push('x');
            assert_eq!(
                execute(&Graph::default(), &text, &options)
                    .unwrap_err()
                    .code,
                "PLG-5302"
            );
        }
        let q = "SELECT ?bp WHERE { ?bp a plg:Blueprint ";
        let e = execute(&Graph::default(), q, &Options::default()).unwrap_err();
        assert!(
            e.message.contains(&format!("1:{}", q.len() + 1)),
            "{}",
            e.message
        );
        for limit in [0, 100001] {
            assert_eq!(
                execute(
                    &Graph::default(),
                    "ASK{}",
                    &Options {
                        limit,
                        ..Options::default()
                    }
                )
                .unwrap_err()
                .code,
                "PLG-5302"
            );
        }
    }
    #[test]
    fn tc169_shell_without_guard_variant() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../plugness-onto/corpus/queries/shell-without-guard/project.ttl");
        let mut g = onto_graph::parse(
            &std::fs::read(path).unwrap(),
            "project.ttl",
            "https://example.org/acme#",
        )
        .unwrap();
        g.triples
            .retain(|t| t.subject != Term::iri("https://example.org/acme#shell-ask"));
        g.merge(onto_infer::builtin_graph(true));
        let both = onto_infer::infer(&g, false).unwrap().graph;
        let r = execute(
            &both,
            named("shell-without-guard").unwrap(),
            &Options::default(),
        )
        .unwrap();
        assert_eq!(
            r.rows,
            vec![vec![
                Some(Term::iri("https://example.org/acme#coder")),
                Some(Term::iri(format!("{}Bash", onto_graph::PLG)))
            ]]
        );
    }
}
