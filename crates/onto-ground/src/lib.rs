//! Deterministic class-to-concrete Policy grounding (D2 G1/G2/G3).
use onto_graph::{Error, Graph, OWL, PLG, RDF, RDFS, Term, Triple};
use onto_project::{condition, resource_name, tool_name};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
fn p(name: &str) -> String {
    format!("{PLG}{name}")
}
fn values(graph: &Graph, node: &Term, name: &str) -> Vec<Term> {
    graph.objects(node, &p(name)).cloned().collect()
}
fn first(graph: &Graph, node: &Term, name: &str) -> Option<Term> {
    values(graph, node, name).into_iter().next()
}
fn error(code: &'static str, message: &str) -> Error {
    Error::new(code, message, 0, 0)
}
fn typed(graph: &Graph, node: &Term, name: &str) -> bool {
    graph.contains(node, &format!("{RDF}type"), &Term::iri(p(name)))
}
fn class(graph: &Graph, node: &Term) -> bool {
    graph.contains(
        node,
        &format!("{RDF}type"),
        &Term::iri(format!("{OWL}Class")),
    ) || graph.contains(
        node,
        &format!("{RDF}type"),
        &Term::iri(format!("{RDFS}Class")),
    ) || graph
        .objects(node, &format!("{RDFS}subClassOf"))
        .next()
        .is_some()
}
fn slug(value: &str) -> String {
    let mut out = String::new();
    let mut replaced = false;
    for c in value.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c);
            replaced = false;
        } else if !replaced {
            out.push('-');
            replaced = true;
        }
    }
    let out = out.trim_start_matches('-');
    if out.is_empty() {
        "x".into()
    } else {
        out.chars().take(40).collect()
    }
}
fn hash(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
fn local(node: &Term) -> Result<&str, Error> {
    let iri = node
        .as_iri()
        .ok_or_else(|| error("PLG-3202", "rule must be named IRI"))?;
    Ok(iri.rsplit(['#', '/']).next().unwrap_or(iri))
}
#[derive(Clone)]
struct Item {
    rule: Term,
    tool: Term,
    name: String,
    id: String,
    priority: i64,
    strictness: i64,
    specificity: usize,
}
fn specificity(graph: &Graph, target: &Term, tool: &Term) -> Option<usize> {
    if target == tool && !class(graph, target) {
        return Some(1000000);
    }
    if !graph.contains(tool, &format!("{RDF}type"), target) {
        return None;
    }
    Some(
        graph
            .objects(target, &format!("{RDFS}subClassOf"))
            .filter(|ancestor| {
                *ancestor != target
                    && (**ancestor == Term::iri(p("Tool"))
                        || graph.contains(
                            ancestor,
                            &format!("{RDFS}subClassOf"),
                            &Term::iri(p("Tool")),
                        ))
            })
            .collect::<BTreeSet<_>>()
            .len(),
    )
}
fn item(graph: &Graph, rule: &Term, tool: &Term) -> Result<Item, Error> {
    let name = tool_name(graph, tool)?;
    let targets = values(graph, rule, "appliesTo");
    let individual =
        targets.len() == 1 && !class(graph, &targets[0]) && typed(graph, &targets[0], "Tool");
    let rule_id = first(graph, rule, "ruleId")
        .map(|t| t.text().to_owned())
        .unwrap_or(local(rule)?.into());
    let id = if individual {
        rule_id
    } else {
        format!("{}_{}", slug(&rule_id), slug(&name))
    };
    let priority = first(graph, rule, "priority")
        .map(|t| {
            t.text()
                .parse::<i64>()
                .map_err(|_| error("PLG-3106", "priority must be integer"))
        })
        .transpose()?
        .unwrap_or(0);
    if !(-1000000..=1000000).contains(&priority) {
        return Err(error("PLG-3107", "priority outside allowed range"));
    }
    let decide =
        first(graph, rule, "decide").ok_or_else(|| error("PLG-3105", "rule decision missing"))?;
    let strictness = match decide.as_iri().and_then(|s| s.strip_prefix(PLG)) {
        Some("Deny") => 2,
        Some("Ask") => 1,
        Some("Allow") => 0,
        _ => return Err(error("PLG-3111", "invalid rule decision")),
    };
    let strictness_key = first(graph, rule, "strictnessKey")
        .ok_or_else(|| error("PLG-3105", "R21 strictness key missing"))?
        .text()
        .parse::<i64>()
        .map_err(|_| error("PLG-3106", "strictness key must be integer"))?;
    if strictness_key != strictness {
        return Err(error(
            "PLG-5203",
            "decision and inferred strictness key conflict",
        ));
    }
    let specificity = targets
        .iter()
        .filter_map(|target| specificity(graph, target, tool))
        .max()
        .unwrap_or(0);
    Ok(Item {
        rule: rule.clone(),
        tool: tool.clone(),
        name,
        id,
        priority,
        strictness,
        specificity,
    })
}
/// Explain-only ordering metadata; not an extra IR Origin member.
pub fn ordering_key(graph: &Graph, rule: &Term, tool: &Term) -> Result<Value, Error> {
    let item = item(graph, rule, tool)?;
    Ok(json!([
        item.priority,
        2 - item.strictness,
        item.specificity,
        item.rule.text(),
        item.name
    ]))
}
fn compare(a: &Item, b: &Item) -> std::cmp::Ordering {
    a.priority
        .cmp(&b.priority)
        .then_with(|| b.strictness.cmp(&a.strictness))
        .then_with(|| b.specificity.cmp(&a.specificity))
        .then_with(|| {
            a.rule
                .text()
                .encode_utf16()
                .cmp(b.rule.text().encode_utf16())
        })
        .then_with(|| a.name.encode_utf16().cmp(b.name.encode_utf16()))
}
fn sort(items: &mut [Item]) {
    items.sort_by(compare);
}
fn conditions_overlap(a: Option<&Value>, b: Option<&Value>) -> bool {
    if plugness_ir::coverage::covers(a, b) || plugness_ir::coverage::covers(b, a) {
        return true;
    }
    if let Some(items) = a.and_then(|a| a["any"].as_array()) {
        return items.iter().any(|a| conditions_overlap(Some(a), b));
    }
    if let Some(items) = b.and_then(|b| b["any"].as_array()) {
        return items.iter().any(|b| conditions_overlap(a, Some(b)));
    }
    false
}
fn overlap_warnings(graph: &Graph, items: &[Item], warnings: &mut Vec<Error>) -> Result<(), Error> {
    let mut seen = BTreeSet::new();
    for (i, a) in items.iter().enumerate() {
        for b in &items[i + 1..] {
            if a.name != b.name || a.priority != b.priority || a.strictness == b.strictness {
                continue;
            }
            let av = rule_value(graph, a)?;
            let bv = rule_value(graph, b)?;
            if conditions_overlap(av.get("match"), bv.get("match"))
                && seen.insert((a.rule.clone(), b.rule.clone()))
            {
                let first = if a.strictness > b.strictness { a } else { b };
                warnings.push(error(
                    "PLG-5207",
                    &format!(
                        "rules {} and {} overlap; {} placed first by strictness",
                        a.rule.text(),
                        b.rule.text(),
                        first.rule.text()
                    ),
                ));
            }
        }
    }
    Ok(())
}
fn rule_value(graph: &Graph, item: &Item) -> Result<Value, Error> {
    let mut value = json!({"id":item.id,"tool":item.name,"decide":match item.strictness{2=>"deny",1=>"ask",_=>"allow"}});
    if let Some(m) = first(graph, &item.rule, "match") {
        value["match"] = condition(graph, &m)?;
    }
    if let Some(reason) = first(graph, &item.rule, "reason") {
        match reason {
            Term::Literal {
                value: text,
                language: None,
                ..
            } => value["reason"] = json!(text),
            _ => return Err(error("PLG-3106", "rule reason must be string")),
        }
    }
    Ok(value)
}
fn term_text(t: &Term) -> String {
    match t {
        Term::Iri(s) => format!("<{s}>"),
        Term::Blank(s) => format!("_:{s}"),
        Term::Literal {
            value,
            datatype,
            language,
        } => {
            if let Some(lang) = language {
                format!("{}@{lang}", json!(value))
            } else {
                format!("{}^^<{datatype}>", json!(value))
            }
        }
    }
}
fn origin(graph: &Graph, item: &Item, rule: &str, blueprint: Option<&Term>) -> Value {
    let mut targets = values(graph, &item.rule, "appliesTo");
    targets.sort_by(|a, b| {
        specificity(graph, b, &item.tool)
            .cmp(&specificity(graph, a, &item.tool))
            .then_with(|| a.text().encode_utf16().cmp(b.text().encode_utf16()))
    });
    let selected = targets.first();
    let mut consumers = BTreeSet::new();
    if rule == "G2" {
        let mut policies: BTreeSet<_> = values(graph, &item.rule, "inPolicy").into_iter().collect();
        for t in &graph.triples {
            if t.predicate == p("rulesOrdered")
                && graph
                    .list(&t.object)
                    .is_ok_and(|rules| rules.contains(&item.rule))
            {
                policies.insert(t.subject.clone());
            }
        }
        for t in &graph.triples {
            if t.predicate == p("policies")
                && graph
                    .list(&t.object)
                    .is_ok_and(|listed| listed.iter().any(|p| policies.contains(p)))
            {
                consumers.insert(t.subject.clone());
            }
        }
    }
    let mut triples: Vec<&Triple> = graph
        .triples
        .iter()
        .filter(|t| {
            (t.subject == item.rule
                && ([p("decide"), p("scope")].contains(&t.predicate)
                    || (t.predicate == p("appliesTo") && selected == Some(&t.object))))
                || (t.subject == item.tool
                    && t.predicate == format!("{RDF}type")
                    && selected == Some(&t.object))
                || ((consumers.contains(&t.subject) || blueprint.is_some_and(|b| &t.subject == b))
                    && t.predicate == p("uses")
                    && t.object == item.tool)
        })
        .collect();
    triples.sort_by_key(|t| {
        format!(
            "{} <{}> {}",
            term_text(&t.subject),
            t.predicate,
            term_text(&t.object)
        )
        .encode_utf16()
        .collect::<Vec<_>>()
    });
    let position = triples
        .iter()
        .filter_map(|t| graph.positions.get(*t))
        .next();
    let source = position
        .map(|p| p.source.as_str())
        .unwrap_or("plugness.onto.ttl");
    let mut origin = json!({"layer":"inferred","source":source,"subject":item.rule.text(),"derivation":{"rule":rule,"premises":triples.iter().map(|t|format!("{} <{}> {}",term_text(&t.subject),t.predicate,term_text(&t.object))).collect::<Vec<_>>()}});
    if let Some(pos) = position {
        origin["line"] = json!(pos.line);
    }
    origin
}
fn render(
    graph: &Graph,
    mut items: Vec<Item>,
    rule: &str,
    blueprint: Option<&Term>,
    prefix: &str,
) -> Result<(Vec<Value>, Value), Error> {
    let mut counts = BTreeMap::new();
    for item in &items {
        *counts.entry(item.id.clone()).or_insert(0) += 1;
    }
    for item in &mut items {
        if item.id.len() > 64 || counts[&item.id] > 1 {
            item.id = format!(
                "{}_{}",
                item.id.chars().take(55).collect::<String>(),
                &hash(&format!("{}|{}", item.rule.text(), item.name))[..8]
            );
        }
    }
    let mut rules = Vec::new();
    let mut origins = json!({});
    let mut effects: BTreeMap<String, usize> = BTreeMap::new();
    let mut representatives: Vec<Item> = Vec::new();
    let mut ids = BTreeSet::new();
    for item in &items {
        let value = rule_value(graph, item)?;
        let mut effect = value.clone();
        effect.as_object_mut().unwrap().remove("id");
        let signature = serde_json::to_string(&effect).unwrap();
        let item_origin = origin(graph, item, rule, blueprint);
        if let Some(index) = effects.get(&signature) {
            let key = format!("{prefix}[{index}]");
            let mut premises: Vec<String> = origins[&key]["derivation"]["premises"]
                .as_array()
                .unwrap()
                .iter()
                .chain(item_origin["derivation"]["premises"].as_array().unwrap())
                .map(|p| p.as_str().unwrap().to_owned())
                .collect();
            premises.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            premises.dedup();
            if compare(item, &representatives[*index]).is_lt() {
                ids.remove(&representatives[*index].id);
                if !ids.insert(item.id.clone()) {
                    return Err(error("PLG-3109", "grounded rule id collision"));
                }
                representatives[*index] = item.clone();
                rules[*index] = value;
                origins[&key] = item_origin;
            }
            origins[&key]["derivation"]["premises"] = json!(premises);
            continue;
        }
        if !ids.insert(item.id.clone()) {
            return Err(error("PLG-3109", "grounded rule id collision"));
        }
        let index = rules.len();
        effects.insert(signature, index);
        rules.push(value);
        representatives.push(item.clone());
        origins[format!("{prefix}[{index}]")] = item_origin;
    }
    if rules.len() > 1024 {
        return Err(error("PLG-3107", "grounded Policy exceeds 1024 rules"));
    }
    fn leaves(value: &Value, path: String, out: &mut Vec<String>) {
        match value {
            Value::Object(values) => {
                for (key, value) in values {
                    leaves(value, format!("{path}.{key}"), out);
                }
            }
            Value::Array(values) => {
                for (i, value) in values.iter().enumerate() {
                    leaves(value, format!("{path}[{i}]"), out);
                }
            }
            _ => out.push(path),
        }
    }
    for (i, value) in rules.iter().enumerate() {
        let key = format!("{prefix}[{i}]");
        let mut paths = Vec::new();
        leaves(value, key.clone(), &mut paths);
        for path in paths {
            let mut value = origins[&key].clone();
            let suffix = path
                .strip_prefix(&key)
                .unwrap_or("")
                .trim_start_matches('.');
            let predicate = match suffix.split(['.', '[']).next().unwrap_or("") {
                "id" => "ruleId",
                "tool" => "appliesTo",
                "decide" => "decide",
                "reason" => "reason",
                _ => "match",
            };
            value["keyPath"] = json!(format!("plg:{predicate}"));
            origins[path] = value;
        }
    }
    Ok((rules, origins))
}
fn extend_origins(resource: &mut Value, origin: Value) {
    if !resource["origin"].is_object() {
        resource["origin"] = json!({});
    }
    resource["origin"]
        .as_object_mut()
        .unwrap()
        .extend(origin.as_object().unwrap().clone());
}
fn tool_items(
    graph: &Graph,
    rule: &Term,
    tools: &BTreeSet<Term>,
    individual_any: bool,
) -> Result<Vec<Item>, Error> {
    let targets = values(graph, rule, "appliesTo");
    let selected = if individual_any
        && targets.len() == 1
        && !class(graph, &targets[0])
        && typed(graph, &targets[0], "Tool")
    {
        vec![targets[0].clone()]
    } else {
        tools
            .iter()
            .filter(|t| graph.contains(rule, &p("matchesTool"), t))
            .cloned()
            .collect()
    };
    selected
        .iter()
        .map(|tool| item(graph, rule, tool))
        .collect()
}
/// Mutates projected resources only after the graph has passed inference/shapes.
pub fn ground(graph: &Graph, resources: &mut Vec<Value>) -> Result<Vec<Error>, Error> {
    let mut warnings = Vec::new();
    let blueprints: Vec<Term> = graph
        .triples
        .iter()
        .filter(|t| t.predicate == format!("{RDF}type") && t.object == Term::iri(p("Blueprint")))
        .map(|t| t.subject.clone())
        .collect();
    let rules: BTreeSet<Term> = graph
        .triples
        .iter()
        .filter(|t| t.predicate == format!("{RDF}type") && t.object == Term::iri(p("Rule")))
        .map(|t| t.subject.clone())
        .collect();
    let mut assigned = BTreeSet::new();
    let policies: Vec<Term> = graph
        .triples
        .iter()
        .filter(|t| t.predicate == format!("{RDF}type") && t.object == Term::iri(p("Policy")))
        .map(|t| t.subject.clone())
        .collect();
    for policy in policies {
        let name = resource_name(&policy, "Policy")?;
        let Some(index) = resources
            .iter()
            .position(|r| r["kind"] == "Policy" && r["name"] == name)
        else {
            continue;
        };
        let ordered = first(graph, &policy, "rulesOrdered")
            .map(|head| graph.list(&head))
            .transpose()?;
        let members = if let Some(list) = &ordered {
            list.clone()
        } else {
            rules
                .iter()
                .filter(|r| graph.contains(r, &p("inPolicy"), &policy))
                .cloned()
                .collect()
        };
        if members.is_empty() {
            continue;
        }
        let mut tools = BTreeSet::new();
        for blueprint in &blueprints {
            let used = first(graph, blueprint, "policies")
                .map(|head| graph.list(&head))
                .transpose()?
                .unwrap_or_default();
            if used.contains(&policy) {
                tools.extend(values(graph, blueprint, "uses"));
            }
        }
        let mut items = Vec::new();
        for rule in members {
            assigned.insert(rule.clone());
            let mut expanded = tool_items(graph, &rule, &tools, true)?;
            if ordered.is_some() {
                expanded.sort_by(|a, b| a.name.encode_utf16().cmp(b.name.encode_utf16()));
                if first(graph, &rule, "priority").is_some() {
                    warnings.push(error("PLG-3214", "priority ignored in ordered Policy"));
                }
            }
            if expanded.is_empty() {
                warnings.push(error(
                    "PLG-5205",
                    &format!("rule {} matches no tool", rule.text()),
                ));
            }
            items.extend(expanded);
        }
        if ordered.is_none() {
            overlap_warnings(graph, &items, &mut warnings)?;
            sort(&mut items);
        }
        let (values, origins) = render(graph, items, "G2", None, "spec.rules")?;
        resources[index]["spec"]["rules"] = json!(values);
        extend_origins(&mut resources[index], origins);
    }
    let projects: Vec<_> = graph
        .triples
        .iter()
        .filter(|t| t.predicate == format!("{RDF}type") && t.object == Term::iri(p("Project")))
        .map(|t| t.subject.clone())
        .collect();
    for project in projects {
        if let Some(head) = first(graph, &project, "limitsDenyRules") {
            let members = graph.list(&head)?;
            let tools = graph
                .triples
                .iter()
                .filter(|t| t.predicate == format!("{RDF}type") && t.object == Term::iri(p("Tool")))
                .map(|t| t.subject.clone())
                .collect();
            let mut items = Vec::new();
            for rule in members {
                assigned.insert(rule.clone());
                if first(graph, &rule, "decide") != Some(Term::iri(p("Deny"))) {
                    return Err(error("PLG-3107", "Project deny rule must decide deny"));
                }
                let mut expanded = tool_items(graph, &rule, &tools, false)?;
                if first(graph, &rule, "priority").is_some() {
                    warnings.push(error("PLG-3214", "priority ignored in ordered deny list"));
                }
                expanded.sort_by(|a, b| a.name.encode_utf16().cmp(b.name.encode_utf16()));
                items.extend(expanded);
            }
            let (values, origins) = render(graph, items, "G3", None, "spec.limits.deny_rules")?;
            if let Some(resource) = resources.iter_mut().find(|r| r["kind"] == "Project") {
                if resource["spec"].get("limits").is_none() {
                    resource["spec"]["limits"] = json!({});
                }
                resource["spec"]["limits"]["deny_rules"] = json!(values);
                extend_origins(resource, origins);
            }
        }
    }
    for blueprint in blueprints {
        let name = resource_name(&blueprint, "Blueprint")?;
        let tools = values(graph, &blueprint, "uses").into_iter().collect();
        let mut items = Vec::new();
        for rule in rules
            .iter()
            .filter(|r| !assigned.contains(*r) && values(graph, r, "inPolicy").is_empty())
        {
            if first(graph, rule, "scope").is_some()
                && !graph.contains(rule, &p("scopeResolved"), &blueprint)
            {
                continue;
            }
            items.extend(tool_items(graph, rule, &tools, false)?);
        }
        if items.is_empty() {
            continue;
        }
        overlap_warnings(graph, &items, &mut warnings)?;
        sort(&mut items);
        items.dedup_by(|a, b| a.rule == b.rule && a.tool == b.tool);
        let policy_name = if name.len() > 57 {
            format!("{}-{}-policy", &name[..48], &hash(&name)[..8])
        } else {
            format!("{name}-policy")
        };
        let mut policy_origin = origin(graph, &items[0], "G1", Some(&blueprint));
        policy_origin["derivation"]["premises"] = json!(
            graph
                .triples
                .iter()
                .filter(|t| t.subject == blueprint
                    && t.predicate == p("uses")
                    && t.object == items[0].tool)
                .map(|t| format!(
                    "{} <{}> {}",
                    term_text(&t.subject),
                    t.predicate,
                    term_text(&t.object)
                ))
                .collect::<Vec<_>>()
        );
        let (values, origins) = render(graph, items, "G1", Some(&blueprint), "spec.rules")?;
        let generated =
            json!({"kind":"Policy","name":policy_name,"spec":{"rules":values},"origin":origins});
        if let Some(existing) = resources
            .iter()
            .find(|r| r["kind"] == "Policy" && r["name"] == policy_name)
        {
            if existing == &generated {
                continue;
            }
            return Err(error("PLG-3109", "generated Policy name collides"));
        }
        resources.push(generated);
        let resource = resources
            .iter_mut()
            .find(|r| r["kind"] == "Blueprint" && r["name"] == name)
            .ok_or_else(|| error("PLG-4001", "projected Blueprint missing"))?;
        let last = first(graph, &blueprint, "groundedPolicyAt") == Some(Term::iri(p("Last")));
        let mut policies = resource["spec"]["policy"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let index = if last { policies.len() } else { 0 };
        policies.insert(index, json!(policy_name));
        resource["spec"]["policy"] = json!(policies);
        if !last {
            if let Some(origins) = resource["origin"].as_object_mut() {
                let mut renamed = Vec::new();
                let keys: Vec<_> = origins.keys().cloned().collect();
                for key in keys {
                    if let Some(rest) = key.strip_prefix("spec.policy[") {
                        if let Some((index, suffix)) = rest.split_once(']') {
                            if let Ok(index) = index.parse::<usize>() {
                                renamed.push((
                                    format!("spec.policy[{}]{suffix}", index + 1),
                                    origins.remove(&key).unwrap(),
                                ));
                            }
                        }
                    }
                }
                origins.extend(renamed);
            }
        }
        extend_origins(
            resource,
            json!({format!("spec.policy[{index}]"):policy_origin}),
        );
    }
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn graph(tail: &str) -> Graph {
        let mut graph = onto_graph::parse(
            format!("@prefix : <https://ex/> . @prefix plg: <{PLG}> . {tail}").as_bytes(),
            "test.ttl",
            "https://ex/",
        )
        .unwrap();
        graph.merge(onto_infer::builtin_graph(true));
        onto_infer::infer(&graph, false).unwrap().graph
    }
    fn resources() -> Vec<Value> {
        vec![
            json!({"kind":"Project","name":"p","spec":{}}),
            json!({"kind":"Blueprint","name":"worker","spec":{"tools":["Bash","Read"],"policy":[]}}),
        ]
    }
    // verifies: OF-INF-05
    #[test]
    fn classes_ground_into_deterministic_safe_order_with_origins() {
        let graph = graph(
            ":p a plg:Project . :worker a plg:Blueprint; plg:uses plg:Bash,plg:Read . :allow a plg:Rule;plg:appliesTo plg:Tool;plg:decide plg:Allow . :deny a plg:Rule;plg:appliesTo plg:ShellTool;plg:decide plg:Deny .",
        );
        let mut a = resources();
        ground(&graph, &mut a).unwrap();
        let policy = a.iter().find(|r| r["kind"] == "Policy").unwrap();
        assert_eq!(policy["name"], "worker-policy");
        assert_eq!(policy["spec"]["rules"][0]["decide"], "deny");
        assert_eq!(policy["spec"]["rules"][0]["tool"], "Bash");
        assert_eq!(policy["spec"]["rules"].as_array().unwrap().len(), 3);
        assert_eq!(
            policy["origin"]["spec.rules[0]"]["derivation"]["rule"],
            "G1"
        );
        let mut b = resources();
        ground(&graph, &mut b).unwrap();
        assert_eq!(a, b);
    }
    #[test]
    fn ordered_policy_preserves_author_order_and_warns_priority() {
        let graph = graph(
            ":p a plg:Project . :worker a plg:Blueprint;plg:uses plg:Bash;plg:policies (:policy) . :policy a plg:Policy;plg:rulesOrdered (:allow :deny) . :allow a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Allow;plg:priority 99 . :deny a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Deny .",
        );
        let mut resources = resources();
        resources.push(json!({"kind":"Policy","name":"policy","spec":{"rules":[]}}));
        let warnings = ground(&graph, &mut resources).unwrap();
        assert_eq!(warnings[0].code, "PLG-3214");
        let policy = resources.iter().find(|r| r["kind"] == "Policy").unwrap();
        assert_eq!(policy["spec"]["rules"][0]["decide"], "allow");
        assert_eq!(policy["spec"]["rules"][1]["decide"], "deny");
        assert_eq!(resources.len(), 3);
    }
    #[test]
    fn scope_and_declared_policy_collision_are_enforced() {
        let graph = graph(
            ":p a plg:Project . :worker a plg:Blueprint;plg:uses plg:Bash . :rule a plg:Rule;plg:appliesTo plg:ShellTool;plg:decide plg:Deny;plg:scope :other .",
        );
        let mut r = resources();
        ground(&graph, &mut r).unwrap();
        assert_eq!(r.len(), 2);
        let graph = self::graph(
            ":p a plg:Project . :worker a plg:Blueprint;plg:uses plg:Bash . :rule a plg:Rule;plg:appliesTo plg:ShellTool;plg:decide plg:Deny .",
        );
        r.push(json!({"kind":"Policy","name":"worker-policy","spec":{"rules":[]}}));
        assert_eq!(ground(&graph, &mut r).unwrap_err().code, "PLG-3109");
    }
    #[test]
    fn equal_effects_merge_all_provenance_and_leaf_origins() {
        let g = graph(
            ":worker a plg:Blueprint;plg:uses plg:Bash . :a a plg:Rule;plg:appliesTo plg:Tool;plg:decide plg:Deny . :b a plg:Rule;plg:appliesTo plg:ShellTool;plg:decide plg:Deny .",
        );
        let mut r = resources();
        ground(&g, &mut r).unwrap();
        let p = r.last().unwrap();
        assert_eq!(p["spec"]["rules"].as_array().unwrap().len(), 1);
        assert_eq!(p["spec"]["rules"][0]["id"], "b_bash");
        let o = &p["origin"]["spec.rules[0].decide"];
        assert_eq!(o["keyPath"], "plg:decide");
        let text = o["derivation"]["premises"].to_string();
        assert!(text.contains("https://ex/a"));
        assert!(text.contains("https://ex/b"));
    }
    #[test]
    fn multi_target_individual_specificity_and_unrelated_ancestors() {
        let g = graph(
            ":worker a plg:Blueprint;plg:uses plg:Bash . :r a plg:Rule;plg:appliesTo plg:ShellTool,plg:Bash;plg:decide plg:Deny . plg:ShellTool <http://www.w3.org/2000/01/rdf-schema#subClassOf> :Unrelated .",
        );
        assert_eq!(
            ordering_key(&g, &Term::iri("https://ex/r"), &Term::iri(p("Bash"))).unwrap()[2],
            1000000
        );
        let g = graph(
            ":r a plg:Rule;plg:appliesTo plg:ShellTool;plg:decide plg:Deny . plg:ShellTool <http://www.w3.org/2000/01/rdf-schema#subClassOf> :Unrelated .",
        );
        assert_eq!(
            ordering_key(&g, &Term::iri("https://ex/r"), &Term::iri(p("Bash"))).unwrap()[2],
            1
        );
    }
    #[test]
    fn shared_policy_unions_tools_and_warns_unmatched_class() {
        let g = graph(
            ":worker a plg:Blueprint;plg:uses plg:Bash;plg:policies (:policy) . :other a plg:Blueprint;plg:uses plg:Read;plg:policies (:policy) . :policy a plg:Policy . :r a plg:Rule;plg:inPolicy :policy;plg:appliesTo plg:Tool;plg:decide plg:Deny . :empty a plg:Rule;plg:inPolicy :policy;plg:appliesTo plg:NetworkTool;plg:decide plg:Ask .",
        );
        let mut r = resources();
        r.push(json!({"kind":"Policy","name":"policy","spec":{}}));
        let w = ground(&g, &mut r).unwrap();
        assert!(w.iter().any(|w| w.code == "PLG-5205"));
        assert_eq!(
            r.last().unwrap()["spec"]["rules"].as_array().unwrap().len(),
            2
        );
    }
    #[test]
    fn strictness_warning_names_both_rules_and_winner() {
        let g = graph(
            ":worker a plg:Blueprint;plg:uses plg:Bash . :allow a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Allow . :deny a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Deny .",
        );
        let w = ground(&g, &mut resources()).unwrap();
        let w = w.iter().find(|w| w.code == "PLG-5207").unwrap();
        assert!(w.message.contains("https://ex/allow"));
        assert!(w.message.contains("https://ex/deny placed first"));
    }
    #[test]
    fn unmatched_non_deny_operator_rule_is_rejected() {
        let g = graph(
            ":p a plg:Project;plg:limitsDenyRules (:r) . :r a plg:Rule;plg:appliesTo plg:NetworkTool;plg:decide plg:Allow .",
        );
        assert_eq!(ground(&g, &mut resources()).unwrap_err().code, "PLG-3107");
    }
    #[test]
    fn generated_policy_limit_is_enforced_after_deduplication() {
        let mut ttl = String::from(
            ":worker a plg:Blueprint . :r a plg:Rule;plg:appliesTo plg:Tool;plg:decide plg:Deny . ",
        );
        for i in 0..1025 {
            ttl.push_str(&format!(
                ":tool{i} a plg:Tool;plg:toolName \"tool{i}\" . :worker plg:uses :tool{i} . "
            ));
        }
        let g = graph(&ttl);
        assert_eq!(ground(&g, &mut resources()).unwrap_err().code, "PLG-3107");
        let mut boundary = g.clone();
        boundary.triples.retain(|t| {
            !(t.predicate == p("uses") && t.object == Term::iri("https://ex/tool1024"))
        });
        let mut r = resources();
        ground(&boundary, &mut r).unwrap();
        assert_eq!(
            r.last().unwrap()["spec"]["rules"].as_array().unwrap().len(),
            1024
        );
    }
    #[test]
    fn conditional_containment_overlap_and_disjoint_literals() {
        assert!(conditions_overlap(
            Some(&json!({"argv":["git","**"]})),
            Some(&json!({"argv":["git","status"]}))
        ));
        assert!(!conditions_overlap(
            Some(&json!({"argv":["git","status"]})),
            Some(&json!({"argv":["git","push"]}))
        ));
        assert!(conditions_overlap(
            Some(&json!({"any":[{"argv":["git","status"]},{"argv":["echo"]}]})),
            Some(&json!({"argv":["echo"]}))
        ));
    }
    #[test]
    fn ordered_duplicate_effect_uses_smallest_key_and_unions_sources() {
        let g = graph(
            ":policy a plg:Policy;plg:rulesOrdered (:z :a) . :z a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Deny . :a a plg:Rule;plg:appliesTo plg:Bash;plg:decide plg:Deny .",
        );
        let mut r = resources();
        r.push(json!({"kind":"Policy","name":"policy","spec":{}}));
        ground(&g, &mut r).unwrap();
        let p = r.last().unwrap();
        assert_eq!(p["spec"]["rules"].as_array().unwrap().len(), 1);
        assert_eq!(p["spec"]["rules"][0]["id"], "a");
        assert!(
            p["origin"]["spec.rules[0].id"]["derivation"]["premises"]
                .to_string()
                .contains("https://ex/z")
        );
    }
    #[test]
    fn g2_origins_use_only_consuming_blueprints() {
        let g = graph(
            ":worker a plg:Blueprint;plg:uses plg:Bash;plg:policies (:policy) . :other a plg:Blueprint;plg:uses plg:Bash . :policy a plg:Policy . :r a plg:Rule;plg:inPolicy :policy;plg:appliesTo plg:ShellTool;plg:decide plg:Deny .",
        );
        let mut r = resources();
        r.push(json!({"kind":"Policy","name":"policy","spec":{}}));
        ground(&g, &mut r).unwrap();
        let premises =
            r.last().unwrap()["origin"]["spec.rules[0].decide"]["derivation"]["premises"]
                .to_string();
        assert!(premises.contains("https://ex/worker"));
        assert!(!premises.contains("https://ex/other"));
    }
}
