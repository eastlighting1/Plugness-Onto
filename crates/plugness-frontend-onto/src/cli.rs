//! Human-facing, read-only ontology inspection commands.
use serde_json::json;
use std::path::PathBuf;

pub fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("query") => crate::query_cli::run(&args[1..]),
        Some("explain") => explain(&args[1..]),
        _ => {
            eprintln!(
                "usage: plugness-onto query ... | explain Kind/name[:keyPath] [--json|--trace] [--root DIR]"
            );
            2
        }
    }
}

fn explain(args: &[String]) -> i32 {
    let mut root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut target = None;
    let mut json_output = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" | "--trace" => json_output = true,
            "--root" => match args.next() {
                Some(path) => root = PathBuf::from(path),
                None => return 2,
            },
            s if !s.starts_with('-') && target.is_none() => target = Some(s.to_owned()),
            _ => return 2,
        }
    }
    let Some(target) = target else {
        return 2;
    };
    let (identity, path) = target
        .split_once(':')
        .map_or((target.as_str(), "spec"), |(a, b)| (a, b));
    let Some((kind, name)) = identity.split_once('/') else {
        return 2;
    };
    let loaded = match crate::loader::load(&root) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}: {}", e.code, e.message);
            return 3;
        }
    };
    let compiled = crate::compile::graph(
        &loaded.graph,
        &loaded.inputs,
        &"0".repeat(64),
        None,
        None,
        &[],
    );
    if compiled["ir"].is_null() {
        eprintln!("{}", compiled["diagnostics"]);
        return 3;
    }
    let resource = compiled["ir"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == kind && r["name"] == name);
    let Some(resource) = resource else {
        eprintln!("PLG-3104: unknown resource {identity}");
        return 2;
    };
    let path = if path == "spec" || path.starts_with("spec.") {
        path.to_owned()
    } else {
        format!("spec.{path}")
    };
    let origins = resource["origin"].as_object().unwrap();
    let requested = plugness_ir::key_path::parse(&path);
    let Ok(requested) = requested else {
        eprintln!("PLG-3104: invalid path");
        return 2;
    };
    let selected: Vec<_> = origins
        .iter()
        .filter(|(p, _)| {
            plugness_ir::key_path::parse(p).is_ok_and(|p| {
                plugness_ir::key_path::is_ancestor(&requested, &p)
                    || plugness_ir::key_path::is_ancestor(&p, &requested)
            })
        })
        .collect();
    // A container origin does not make a nonexistent requested leaf valid.
    let schema = plugness_ir::schema::resource_schema(kind).unwrap();
    let found = schema.value_at_path(&resource["spec"], &path);
    if found.is_none() || selected.is_empty() {
        eprintln!("PLG-3104: unknown path {path}");
        return 2;
    }
    let inference = match onto_infer::infer(&loaded.graph, false) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}: {}", e.code, e.message);
            return 3;
        }
    };
    let mut roots = Vec::new();
    for (key, origin) in selected {
        let mut record = json!({"path":key,"origin":origin});
        if let Some(subject) = origin["subject"].as_str() {
            let rule = onto_graph::Term::iri(subject);
            let rule_path = key.find(']').map(|end| &key[..=end]);
            if let Some(tool_name) = rule_path
                .and_then(|path| schema.value_at_path(&resource["spec"], path))
                .and_then(|v| v["tool"].as_str())
            {
                if let Some(tool) = inference
                    .graph
                    .triples
                    .iter()
                    .filter(|t| {
                        t.predicate == format!("{}type", onto_graph::RDF)
                            && t.object == onto_graph::Term::iri(format!("{}Tool", onto_graph::PLG))
                    })
                    .map(|t| &t.subject)
                    .find(|tool| {
                        onto_project::tool_name(&inference.graph, tool)
                            .is_ok_and(|name| name == tool_name)
                    })
                {
                    if let Ok(key) = onto_ground::ordering_key(&inference.graph, &rule, tool) {
                        record["orderingKey"] = key;
                    }
                }
            }
        }
        if json_output {
            println!("{record}");
        } else {
            println!("{key}: {origin}");
            if let Some(order) = record.get("orderingKey") {
                println!("  ordering: {order}");
            }
        }
        if let Some(premises) = origin["derivation"]["premises"].as_array() {
            for t in &inference.graph.triples {
                if premises
                    .iter()
                    .any(|p| p.as_str() == Some(&onto_infer::triple_text(t)))
                {
                    roots.push(t.clone());
                }
            }
            // Include the final inference rule, not merely its premises.
            for (t, d) in &inference.derivations {
                if origin["derivation"]["rule"] == d.rule
                    && d.premises.len() == premises.len()
                    && d.premises.iter().all(|p| {
                        premises
                            .iter()
                            .any(|v| v.as_str() == Some(&onto_infer::triple_text(p)))
                    })
                {
                    roots.push(t.clone());
                }
            }
        }
    }
    for line in crate::provenance::trace(&inference, &roots) {
        if json_output {
            println!("{line}");
        } else {
            println!(
                "  {} via {} sources {}",
                line["triple"], line["rule"], line["sources"]
            );
        }
    }
    0
}
