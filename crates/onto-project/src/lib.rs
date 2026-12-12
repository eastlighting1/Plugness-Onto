//! Pure graph projection using the normative D2 vocabulary field map.
pub mod conditions;
pub mod export;
pub mod references;
pub use conditions::condition;
use onto_graph::{Error, Graph, PLG, RDF, Term, XSD};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
pub fn mapping() -> &'static Vec<Value> {
    static M: OnceLock<Vec<Value>> = OnceLock::new();
    M.get_or_init(|| {
        serde_json::from_str(include_str!("../../../plugness-onto/contracts/projection-fields.json")).unwrap()
    })
}
pub(crate) fn row(kind: &str, path: &str) -> Option<&'static Value> {
    mapping()
        .iter()
        .find(|r| r["kind"] == kind && r["paths"].as_array().unwrap().iter().any(|p| p == path))
}
/// Annex D2 T2 supplies names for additive fields in the embedded core schema.
pub fn field_row(kind: &str, path: &str, schema: &Value) -> Option<Value> {
    if let Some(r) = row(kind, path) {
        return Some(r.clone());
    }
    if kind == "Project" {
        if let Some(suffix) = path.strip_prefix("spec.limits.deny_rules[]") {
            return row("Policy", &format!("spec.rules[]{suffix}")).cloned();
        }
    }
    if !matches!(
        schema["type"].as_str(),
        Some("string" | "integer" | "boolean" | "array")
    ) {
        return None;
    }
    let mut term = String::new();
    let mut upper = false;
    for c in path.strip_prefix("spec.").unwrap_or(path).chars() {
        if matches!(c, '.' | '_') {
            upper = true;
        } else if c.is_ascii_alphanumeric() {
            term.push(if upper { c.to_ascii_uppercase() } else { c });
            upper = false;
        }
    }
    Some(
        json!({"kind":kind,"paths":[path],"terms":[term],"termKind":if schema["type"]=="array" && schema["x-plugness-collection"]=="list"{"LP"}else{"DP"},"range":if schema["x-plugness-type"]=="UsdAmount"{"UsdAmount"}else{"xsd:string"},"extension":"D2-T2 embedded core field"}),
    )
}
pub fn known_terms(kind: &str) -> BTreeSet<String> {
    static CACHE: OnceLock<BTreeMap<String, BTreeSet<String>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            iac_model::KINDS
                .iter()
                .map(|kind| (kind.to_string(), build_terms(kind)))
                .collect()
        })
        .get(kind)
        .cloned()
        .unwrap_or_default()
}
fn build_terms(kind: &str) -> BTreeSet<String> {
    fn walk(
        kind: &str,
        path: &str,
        schema: &Value,
        root: &Value,
        out: &mut BTreeSet<String>,
        depth: usize,
    ) {
        if depth > 24 {
            return;
        }
        for (key, schema) in properties(schema, root) {
            if schema["$ref"]
                .as_str()
                .is_some_and(|r| r.contains("condition") || r.contains("jsonSchema"))
            {
                continue;
            }
            let p = format!("{path}.{key}");
            let schema = resolved(&schema, root);
            let r = field_row(kind, &p, &schema);
            if let Some(ref r) = r {
                if let Some(term) = predicate(r) {
                    out.insert(term.into());
                }
                if matches!(range(r).as_str(), "JsonText" | "Condition") {
                    continue;
                }
            }
            if schema["type"] == "array" {
                walk(
                    kind,
                    &format!("{p}[]"),
                    &schema["items"],
                    root,
                    out,
                    depth + 1,
                );
            } else if entry(&p).is_some() || p == "spec.classes" {
                walk(
                    kind,
                    &format!("{p}{{}}"),
                    map_schema(&schema),
                    root,
                    out,
                    depth + 1,
                );
            } else {
                walk(kind, &p, &schema, root, out, depth + 1);
            }
        }
    }
    let mut out = BTreeSet::new();
    if let Some(schema) = iac_model::assets::schema(kind) {
        walk(kind, "spec", schema, schema, &mut out, 0);
    }
    out
}
pub(crate) fn predicate(row: &Value) -> Option<&str> {
    row["terms"].as_array()?.first()?.as_str()
}
pub(crate) fn error(code: &'static str, message: impl Into<String>) -> Error {
    Error::new(code, message, 0, 0)
}
pub fn local(term: &Term) -> Result<&str, Error> {
    let iri = term
        .as_iri()
        .ok_or_else(|| error("PLG-3202", "expected named IRI"))?;
    let name = iri
        .rsplit_once('#')
        .or_else(|| iri.rsplit_once('/'))
        .map_or(iri, |(_, n)| n);
    if name.is_empty() {
        Err(error("PLG-3202", "empty IRI local name"))
    } else {
        Ok(name)
    }
}
pub fn resource_name(term: &Term, kind: &str) -> Result<String, Error> {
    if let Term::Literal { value, .. } = term {
        return Ok(value.clone());
    }
    let n = local(term)?;
    Ok(n.strip_suffix(&format!("__{}", kind.to_ascii_lowercase()))
        .unwrap_or(n)
        .into())
}
pub fn one(graph: &Graph, node: &Term, term: &str) -> Result<Option<Term>, Error> {
    let p = format!("{PLG}{term}");
    let v: Vec<_> = graph.objects(node, &p).cloned().collect();
    if v.len() > 1 {
        Err(error(
            "PLG-3201",
            format!("{} has multiple {term} values", node.text()),
        ))
    } else {
        Ok(v.into_iter().next())
    }
}
pub fn tool_name(graph: &Graph, node: &Term) -> Result<String, Error> {
    if let Some(t) = one(graph, node, "toolName")? {
        return Ok(t.text().into());
    }
    if let Some(t) = one(graph, node, "connectorToolName")? {
        if let Some(owner) = graph
            .triples
            .iter()
            .find(|t| t.predicate == format!("{PLG}hasTool") && &t.object == node)
        {
            return Ok(format!(
                "{}.{}",
                resource_name(&owner.subject, "Connector")?,
                t.text()
            ));
        }
    }
    resource_name(node, "Tool")
}
pub(crate) fn literal(t: &Term) -> Result<Value, Error> {
    match t {
        Term::Literal {
            value,
            datatype,
            language: None,
        } if datatype == &format!("{XSD}integer") => value
            .parse::<i64>()
            .map(|n| json!(n))
            .map_err(|_| error("PLG-3106", "integer is out of range")),
        Term::Literal {
            value,
            datatype,
            language: None,
        } if datatype == &format!("{XSD}boolean") => match value.as_str() {
            "true" | "1" => Ok(json!(true)),
            "false" | "0" => Ok(json!(false)),
            _ => Err(error("PLG-3106", "invalid boolean")),
        },
        Term::Literal {
            value,
            language: None,
            ..
        } => Ok(json!(value)),
        _ => Err(error("PLG-3106", "expected a literal without language tag")),
    }
}
pub(crate) fn range(row: &Value) -> String {
    let r = row["range"].as_str().unwrap_or("");
    r.split("plg:")
        .nth(1)
        .unwrap_or("")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("")
        .into()
}
fn scalar(graph: &Graph, node: &Term, r: &Value) -> Result<Value, Error> {
    let role = range(r);
    if role == "JsonText" {
        return serde_json::from_str(node.text())
            .map_err(|_| error("PLG-3210", "invalid JsonText"));
    }
    if role == "Tool" {
        return Ok(json!(tool_name(graph, node)?));
    }
    if !role.is_empty()
        && (r["termKind"].as_str().unwrap_or("").contains("OP")
            || r["termKind"].as_str().unwrap_or("").starts_with("LP"))
    {
        let n = resource_name(
            node,
            if role == "BriefTemplate" {
                "Brief"
            } else {
                &role
            },
        )?;
        return Ok(json!(match n.as_str() {
            "Allow" => "allow",
            "Ask" => "ask",
            "Deny" => "deny",
            _ => &n,
        }));
    }
    if r["range"].as_str().unwrap_or("").contains("UsdAmount") {
        return Ok(json!(node.text()));
    }
    literal(node)
}
pub(crate) fn resolved(schema: &Value, root: &Value) -> Value {
    if let Some(p) = schema["$ref"].as_str().and_then(|r| r.strip_prefix('#')) {
        root.pointer(p).cloned().unwrap_or_else(|| schema.clone())
    } else {
        schema.clone()
    }
}
pub(crate) fn properties(schema: &Value, root: &Value) -> BTreeMap<String, Value> {
    let schema = resolved(schema, root);
    let mut out = BTreeMap::new();
    if let Some(p) = schema["properties"].as_object() {
        out.extend(p.iter().map(|(k, v)| (k.clone(), v.clone())));
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        for branch in schema[key].as_array().into_iter().flatten() {
            for (k, v) in properties(branch, root) {
                if let Some(old) = out.get_mut(&k) {
                    merge_shape(old, &v, root);
                } else {
                    out.insert(k, v);
                }
            }
        }
    }
    out
}
fn merge_shape(a: &mut Value, b: &Value, root: &Value) {
    *a = resolved(a, root);
    let b = resolved(b, root);
    if let (Some(a), Some(b)) = (a.as_object_mut(), b.as_object()) {
        for (k, v) in b {
            if let Some(old) = a.get_mut(k) {
                if old.is_object() && v.is_object() {
                    merge_shape(old, v, root);
                } else if ["oneOf", "anyOf", "allOf"].contains(&k.as_str()) {
                    if let (Some(a), Some(b)) = (old.as_array_mut(), v.as_array()) {
                        a.extend(b.clone());
                    }
                }
            } else {
                a.insert(k.clone(), v.clone());
            }
        }
    }
}
pub(crate) fn entry(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path {
        "spec.backends" => ("backendKey", ""),
        "spec.backends{}.options" => ("optionName", "optionValue"),
        "spec.requires.hosts" => ("hostId", ""),
        "spec.secrets" => ("forConnector", "secretRef"),
        "spec.types" => ("varName", "varType"),
        "spec.values" => ("varName", "value"),
        "spec.tools[].params" | "spec.tools[].status.params" => ("paramName", "paramValue"),
        "spec.tools[].headers" => ("headerName", "headerValue"),
        "spec.env" | "spec.server.env" => ("envName", "envSecret"),
        "spec.intent.task_types" => ("taskType", "taskBlueprint"),
        "spec.pricing.models" => ("modelName", ""),
        "spec.export.otlp.headers" => ("headerName", "headerSecret"),
        _ => return None,
    })
}
fn values(graph: &Graph, node: &Term, r: &Value) -> Result<Vec<Term>, Error> {
    let p = predicate(r).unwrap();
    let v: Vec<_> = graph.objects(node, &format!("{PLG}{p}")).cloned().collect();
    if r["termKind"].as_str().unwrap_or("").starts_with("LP") {
        if v.len() > 1 {
            return Err(error("PLG-3201", format!("multiple list heads for {p}")));
        }
        if let Some(head) = v.first() {
            graph.list(head)
        } else {
            Ok(vec![])
        }
    } else {
        Ok(v)
    }
}
fn object(
    graph: &Graph,
    node: &Term,
    kind: &str,
    path: &str,
    schema: &Value,
    root: &Value,
    depth: usize,
) -> Result<Value, Error> {
    if depth > 24 {
        return Err(error("PLG-2006", "projection depth exceeded"));
    }
    let mut output = Map::new();
    for (key, s) in properties(schema, root) {
        let p = format!("{path}.{key}");
        let s = resolved(&s, root);
        let r = field_row(kind, &p, &s).filter(|r| predicate(r).is_some() && r["termKind"] != "-");
        if let Some(ref r) = r {
            let raw: Vec<_> = graph
                .objects(node, &format!("{PLG}{}", predicate(r).unwrap()))
                .cloned()
                .collect();
            if raw.is_empty() {
                continue;
            }
            let is_array = s["type"] == "array";
            let is_map = entry(&p).is_some() || p == "spec.classes";
            let value = if is_array {
                let nodes = values(graph, node, r)?;
                let nil = Term::iri(format!("{RDF}nil"));
                if nodes.contains(&nil) {
                    if nodes.len() != 1 {
                        return Err(error("PLG-3114", "empty-set marker combined with values"));
                    }
                    json!([])
                } else {
                    let mut items = Vec::new();
                    for n in nodes {
                        if p == "spec.rules" || p == "spec.limits.deny_rules" {
                            let targets: Vec<_> = graph
                                .objects(&n, &format!("{PLG}appliesTo"))
                                .cloned()
                                .collect();
                            if targets.len() > 1
                                || targets.iter().any(|target| {
                                    target == &Term::iri(format!("{PLG}Tool"))
                                        || graph
                                            .objects(
                                                target,
                                                "http://www.w3.org/2000/01/rdf-schema#subClassOf",
                                            )
                                            .next()
                                            .is_some()
                                        || [
                                            "http://www.w3.org/2000/01/rdf-schema#Class",
                                            "http://www.w3.org/2002/07/owl#Class",
                                        ]
                                        .iter()
                                        .any(|class| {
                                            graph.contains(
                                                target,
                                                &format!("{RDF}type"),
                                                &Term::iri(*class),
                                            )
                                        })
                                })
                            {
                                continue;
                            }
                        }
                        let v = if p == "spec.rules" || p == "spec.limits.deny_rules" {
                            project_rule(graph, &n)?
                        } else if p == "spec.links.allow" {
                            json!({"to":resource_name(&n,"Blueprint")?})
                        } else if !properties(&s["items"], root).is_empty() {
                            let mut v = object(
                                graph,
                                &n,
                                kind,
                                &format!("{p}[]"),
                                &s["items"],
                                root,
                                depth + 1,
                            )?;
                            if p == "spec.domains" {
                                v["id"] = json!(resource_name(&n, "Domain")?);
                            }
                            v
                        } else {
                            scalar(graph, &n, r)?
                        };
                        items.push(v);
                    }
                    if !r["termKind"].as_str().unwrap_or("").starts_with("LP") {
                        items.sort_by_key(Value::to_string);
                    }
                    Value::Array(items)
                }
            } else if is_map {
                let mut map = Map::new();
                let nil = Term::iri(format!("{RDF}nil"));
                if raw.contains(&nil) && raw.len() != 1 {
                    return Err(error("PLG-3114", "empty map marker mixed with values"));
                }
                for n in raw.into_iter().filter(|n| n != &nil) {
                    let (keyterm, valterm) = entry(&p).unwrap_or(("", ""));
                    let k = if keyterm.is_empty() {
                        resource_name(&n, "Class")?
                    } else {
                        let t = one(graph, &n, keyterm)?.ok_or_else(|| {
                            error("PLG-3105", format!("missing map key {keyterm}"))
                        })?;
                        if keyterm == "forConnector" {
                            resource_name(&t, "Connector")?
                        } else {
                            t.text().into()
                        }
                    };
                    let v = if valterm.is_empty() {
                        object(
                            graph,
                            &n,
                            kind,
                            &format!("{p}{{}}"),
                            map_schema(&s),
                            root,
                            depth + 1,
                        )?
                    } else if valterm == "secretRef" {
                        let list: Vec<_> = graph
                            .objects(&n, &format!("{PLG}{valterm}"))
                            .filter(|t| *t != &nil)
                            .map(literal)
                            .collect::<Result<_, _>>()?;
                        Value::Array(list)
                    } else if let Some(list) = one(graph, &n, "valueList")? {
                        Value::Array(
                            graph
                                .list(&list)?
                                .iter()
                                .map(literal)
                                .collect::<Result<_, _>>()?,
                        )
                    } else {
                        let t = one(graph, &n, valterm)?.ok_or_else(|| {
                            error("PLG-3105", format!("missing entry value {valterm}"))
                        })?;
                        if valterm == "taskBlueprint" {
                            json!(resource_name(&t, "Blueprint")?)
                        } else {
                            literal(&t)?
                        }
                    };
                    if map.insert(k.clone(), v).is_some() {
                        return Err(error("PLG-3110", format!("duplicate map key {k}")));
                    }
                }
                Value::Object(map)
            } else {
                if raw.len() != 1 {
                    return Err(error("PLG-3201", format!("multiple values at {p}")));
                }
                if p.ends_with(".match") {
                    condition(graph, &raw[0])?
                } else {
                    scalar(graph, &raw[0], r)?
                }
            };
            output.insert(key, value);
        } else if !properties(&s, root).is_empty() {
            let nested = object(graph, node, kind, &p, &s, root, depth + 1)?;
            if nested.as_object().is_some_and(|m| !m.is_empty()) {
                output.insert(key, nested);
            }
        }
    }
    Ok(Value::Object(output))
}
pub fn project_rule(graph: &Graph, node: &Term) -> Result<Value, Error> {
    let id = one(graph, node, "ruleId")?
        .map(|v| literal(&v))
        .transpose()?
        .unwrap_or_else(|| json!(local(node).unwrap_or("rule")));
    let tool = one(graph, node, "appliesTo")?
        .ok_or_else(|| error("PLG-3105", "rule missing appliesTo"))?;
    let decide =
        one(graph, node, "decide")?.ok_or_else(|| error("PLG-3105", "rule missing decide"))?;
    let mut result = json!({"id":id,"tool":tool_name(graph,&tool)?,"decide":local(&decide)?.to_ascii_lowercase()});
    if let Some(reason) = one(graph, node, "reason")? {
        result["reason"] = literal(&reason)?;
    }
    if let Some(m) = one(graph, node, "match")? {
        result["match"] = condition(graph, &m)?;
    }
    Ok(result)
}
pub fn project(graph: &Graph) -> Result<Vec<Value>, Error> {
    let mut resources = Vec::new();
    let mut identities = BTreeSet::new();
    for t in &graph.triples {
        if t.predicate != format!("{RDF}type") {
            continue;
        }
        let Some(kind) = t
            .object
            .as_iri()
            .and_then(|s| s.strip_prefix(PLG))
            .filter(|k| iac_model::KINDS.contains(k))
        else {
            continue;
        };
        let name = resource_name(&t.subject, kind)?;
        if !identities.insert((kind.to_owned(), name.clone())) {
            return Err(error("PLG-3109", "duplicate kind/name"));
        }
        let schema = iac_model::assets::schema(kind).unwrap();
        let mut spec = object(graph, &t.subject, kind, "spec", schema, schema, 0)?;
        if kind == "Blueprint" {
            for (suffix, field) in [
                ("Egress", "egress"),
                ("Fence", "fence"),
                ("Policy", "policy"),
            ] {
                if let Some(level) = requirement_triple(graph, &t.subject, suffix)? {
                    if spec.get("requires").is_none() {
                        spec["requires"] = json!({});
                    }
                    spec["requires"][field] = json!(local(&level.object)?);
                }
            }
        }
        if kind == "Blueprint" && spec.get("tools").is_none() {
            spec["tools"] = json!([]);
        }
        if kind == "Policy" && spec.get("rules").is_none() {
            spec["rules"] = json!([]);
        }
        let source = graph
            .positions
            .get(t)
            .map(|p| p.source.as_str())
            .unwrap_or("plugness.onto.ttl");
        let mut origin = json!({"layer":if source.starts_with("plugness:pack/"){"pack"}else{"project"},"source":source,"subject":t.subject.text()});
        if let Some(p) = graph.positions.get(t) {
            origin["line"] = json!(p.line.max(1));
        }
        let origins = if spec.as_object().is_some_and(Map::is_empty) {
            json!({})
        } else {
            json!({"spec":origin})
        };
        resources.push(json!({"kind":kind,"name":name,"spec":spec,"origin":origins}));
    }
    resources.sort_by_key(|r| (r["kind"].to_string(), r["name"].to_string()));
    Ok(resources)
}

/// OF-PRJ-08: the maximum is defined by levelBelow, with an asserted value
/// winning ties so inference cannot replace its provenance without strengthening.
pub fn requirement_triple<'a>(
    graph: &'a Graph,
    subject: &Term,
    suffix: &str,
) -> Result<Option<&'a onto_graph::Triple>, Error> {
    let asserted = format!("{PLG}requires{suffix}");
    let derived = format!("{PLG}derivedRequires{suffix}");
    let mut values: Vec<_> = graph
        .triples
        .iter()
        .filter(|t| &t.subject == subject && (t.predicate == asserted || t.predicate == derived))
        .collect();
    values.sort_by_key(|t| t.predicate != asserted);
    let mut maximum: Option<&onto_graph::Triple> = None;
    for t in values {
        match maximum {
            None => maximum = Some(t),
            Some(current) if current.object == t.object => (),
            Some(current)
                if graph.contains(&current.object, &format!("{PLG}levelBelow"), &t.object) =>
            {
                maximum = Some(t)
            }
            Some(current)
                if graph.contains(&t.object, &format!("{PLG}levelBelow"), &current.object) => {}
            Some(_) => {
                return Err(error(
                    "PLG-5203",
                    "incomparable required enforcement levels",
                ));
            }
        }
    }
    Ok(maximum)
}
#[cfg(test)]
mod tests;

pub(crate) fn map_schema(schema: &Value) -> &Value {
    schema["patternProperties"]
        .as_object()
        .and_then(|m| m.values().next())
        .or_else(|| {
            schema["properties"]
                .as_object()
                .and_then(|m| m.values().next())
        })
        .unwrap_or(&schema["additionalProperties"])
}

/// Concrete field-to-triple bindings, including named/list/map value objects.
/// Paths follow IR list/set semantics and never use a positional set selector.
pub fn provenance_bindings(
    graph: &Graph,
    kind: &str,
    subject: &Term,
    spec: &Value,
) -> Vec<(String, onto_graph::Triple, String)> {
    struct Walk<'a> {
        graph: &'a Graph,
        kind: &'a str,
        root: &'a Value,
        out: Vec<(String, onto_graph::Triple, String)>,
    }
    impl Walk<'_> {
        fn walk(
            &mut self,
            node: &Term,
            generic: &str,
            location: (&str, &str),
            schema: &Value,
            value: &Value,
            depth: usize,
        ) {
            let (concrete, chain) = location;
            if depth > 24 {
                return;
            }
            for (key, child) in properties(schema, self.root) {
                let Some(actual) = value.get(&key) else {
                    continue;
                };
                let generic_path = format!("{generic}.{key}");
                let path = format!("{concrete}.{key}");
                let child = resolved(&child, self.root);
                let row = field_row(self.kind, &generic_path, &child)
                    .filter(|r| predicate(r).is_some() && r["termKind"] != "-");
                let Some(row) = row else {
                    self.walk(
                        node,
                        &generic_path,
                        (&path, chain),
                        &child,
                        actual,
                        depth + 1,
                    );
                    continue;
                };
                let pred = format!("{PLG}{}", predicate(&row).unwrap());
                let key_path = format!("{chain}plg:{}", predicate(&row).unwrap());
                let triples: Vec<_> = self
                    .graph
                    .triples
                    .iter()
                    .filter(|t| &t.subject == node && t.predicate == pred)
                    .cloned()
                    .collect();
                if triples.len() == 1 {
                    self.out
                        .push((path.clone(), triples[0].clone(), key_path.clone()));
                }
                if child["type"] == "array" && !properties(&child["items"], self.root).is_empty() {
                    let Ok(nodes) = values(self.graph, node, &row) else {
                        continue;
                    };
                    for (index, n) in nodes.iter().enumerate() {
                        let Ok(mut item) = object(
                            self.graph,
                            n,
                            self.kind,
                            &format!("{generic_path}[]"),
                            &child["items"],
                            self.root,
                            depth + 1,
                        ) else {
                            continue;
                        };
                        if generic_path == "spec.domains" {
                            if let Ok(name) = resource_name(n, "Domain") {
                                item["id"] = json!(name);
                            }
                        }
                        let selector = if child["x-plugness-collection"] == "set" {
                            let key = child["x-plugness-unique-key"]
                                .as_str()
                                .and_then(|key| item.get(key))
                                .unwrap_or(&item);
                            match key.as_str() {
                                Some(key) => key.to_owned(),
                                None => key.to_string(),
                            }
                        } else {
                            index.to_string()
                        };
                        self.walk(
                            n,
                            &format!("{generic_path}[]"),
                            (&selected_path(&path, &selector), &format!("{key_path}/")),
                            &child["items"],
                            &item,
                            depth + 1,
                        );
                    }
                } else if child["type"] == "array" && child["x-plugness-collection"] == "set" {
                    for t in &triples {
                        // rdf:nil denotes an explicitly empty collection, not
                        // a member whose resource name happens to be "nil".
                        if t.object == Term::iri(format!("{RDF}nil")) {
                            continue;
                        }
                        if let Ok(value) = scalar(self.graph, &t.object, &row) {
                            let selector = value
                                .as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| value.to_string());
                            self.out.push((
                                selected_path(&path, &selector),
                                t.clone(),
                                key_path.clone(),
                            ));
                        }
                    }
                } else if entry(&generic_path).is_some() || generic_path == "spec.classes" {
                    for t in &triples {
                        let n = &t.object;
                        let (keyterm, valterm) = entry(&generic_path).unwrap_or(("", ""));
                        let key = if keyterm.is_empty() {
                            resource_name(n, "Class").ok()
                        } else {
                            one(self.graph, n, keyterm).ok().flatten().and_then(|t| {
                                if keyterm == "forConnector" {
                                    resource_name(&t, "Connector").ok()
                                } else {
                                    Some(t.text().to_owned())
                                }
                            })
                        };
                        let Some(key) = key else {
                            continue;
                        };
                        let Some(item) = actual.get(&key) else {
                            continue;
                        };
                        let concrete = format!("{path}.{key}");
                        if valterm.is_empty() {
                            self.walk(
                                n,
                                &format!("{generic_path}{{}}"),
                                (&concrete, &format!("{key_path}/")),
                                map_schema(&child),
                                item,
                                depth + 1,
                            );
                        } else {
                            for v in &self.graph.triples {
                                if &v.subject == n && v.predicate == format!("{PLG}{valterm}") {
                                    self.out.push((
                                        concrete.clone(),
                                        v.clone(),
                                        format!("{key_path}/plg:{valterm}"),
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let Some(schema) = iac_model::assets::schema(kind) else {
        return Vec::new();
    };
    let mut walk = Walk {
        graph,
        kind,
        root: schema,
        out: Vec::new(),
    };
    walk.walk(subject, "spec", ("spec", ""), schema, spec, 0);
    walk.out
}

fn selected_path(path: &str, selector: &str) -> String {
    let mut segments = plugness_ir::key_path::parse(path).unwrap_or_default();
    segments.push(plugness_ir::key_path::Segment::Selector(
        selector.to_owned(),
    ));
    plugness_ir::key_path::render(&segments).unwrap_or_else(|_| format!("{path}[{selector}]"))
}
