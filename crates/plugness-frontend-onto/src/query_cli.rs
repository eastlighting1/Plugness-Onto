//! Read-only command/FEP adapter for the shared SPARQL evaluator.
use onto_graph::{Error, Graph, Term};
use onto_query::{Options, QueryResult};
use serde_json::{Value, json};
use std::{io::Read, path::Path, time::Duration};
pub fn graphs(root: &Path) -> Result<(Graph, Graph), Vec<Error>> {
    let loaded = crate::loader::load(root).map_err(|e| vec![e])?;
    onto_graph::canonical::canonicalize(&loaded.graph).map_err(|e| vec![e])?;
    let pre = onto_infer::infer(&loaded.graph, true).map_err(|e| vec![e])?;
    onto_shacl::check(&pre.graph, onto_shacl::Phase::Pre)?;
    let resolved = onto_project::references::resolve_with_roles(&loaded.graph,&pre.graph)?;
    let full = onto_infer::infer(&resolved, false).map_err(|e| vec![e])?;
    crate::provenance::conflicts(&full).map_err(|e| vec![e])?;
    onto_shacl::check(&full.graph, onto_shacl::Phase::PostShapes)?;
    Ok((loaded.graph, full.graph))
}
pub fn fep(params: &Value) -> Result<Value, crate::protocol::RpcError> {
    use crate::protocol::{RpcError, object, string};
    object(params, &["sparql", "graph", "limit"])?;
    let text = string(params, "sparql")?;
    let selected = match params.get("graph") {
        None => "inferred",
        Some(Value::String(g)) if matches!(g.as_str(), "source" | "inferred") => g,
        _ => {
            return Err(RpcError::new(
                -32602,
                "invalid_params",
                "graph must be source or inferred",
            ));
        }
    };
    let limit = match params.get("limit") {
        None => 1000,
        Some(v) => v
            .as_u64()
            .filter(|n| (1..=10000).contains(n))
            .ok_or_else(|| RpcError::new(-32602, "invalid_limit", "limit must be 1..10000"))?
            as usize,
    };
    let options = Options {
        max_bytes: 65536,
        limit,
        ..Options::default()
    };
    let map = |e: onto_query::QueryError| {
        let reason = if e.code == "PLG-5301" {
            "sparql_not_read_only"
        } else if e.timeout {
            "frontend_timeout"
        } else {
            "sparql_syntax"
        };
        let mut rpc = RpcError::new(-32602, reason, &e.message);
        rpc.details = json!({"diagnostic":{"code":e.code,"message":e.message}});
        rpc
    };
    onto_query::validate(text, 65536).map_err(map)?;
    let root = std::env::current_dir()
        .map_err(|e| RpcError::new(-32004, "frontend_failure", e.to_string()))?;
    let (source, both) = match graphs(&root) {
        Ok(g) => g,
        Err(errors) => {
            return Ok(
                json!({"variables":[],"rows":[],"boolean":null,"truncated":false,"diagnostics":errors.iter().map(|e|crate::compile::diagnostic(e,"error")).collect::<Vec<_>>()}),
            );
        }
    };
    onto_query::execute(
        if selected == "source" { &source } else { &both },
        text,
        &options,
    )
    .map(|r| r.fep_json())
    .map_err(map)
}
fn output(r: &QueryResult, graph: &str, format: &str) -> String {
    if format == "json" {
        let mut value = json!({"schema":1,"status":"ok","data":{"graph":graph,"vars":r.variables,"rows":r.rows.iter().map(|row|row.iter().map(|t|t.as_ref().map(onto_query::ntriples)).collect::<Vec<_>>()).collect::<Vec<_>>(),"truncated":r.truncated},"diagnostics":[]});
        if let Some(b) = r.boolean {
            value["data"]["boolean"] = json!(b);
        }
        return value.to_string();
    }
    if let Some(b) = r.boolean {
        return b.to_string();
    }
    let mut rows = vec![r.variables.clone()];
    rows.extend(r.rows.iter().map(|row| {
        row.iter()
            .map(|t| t.as_ref().map(onto_query::ntriples).unwrap_or_default())
            .collect()
    }));
    if format == "table" {
        let widths: Vec<_> = (0..r.variables.len())
            .map(|i| {
                rows.iter()
                    .map(|row| row[i].chars().count())
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        return rows
            .iter()
            .map(|row| {
                row.iter()
                    .zip(&widths)
                    .map(|(s, w)| format!("{s}{}", " ".repeat(w - s.chars().count())))
                    .collect::<Vec<_>>()
                    .join(" | ")
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    let csv = format == "csv";
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|s| {
                    if csv {
                        if s.contains([',', '"', '\n', '\r']) {
                            format!("\"{}\"", s.replace('"', "\"\""))
                        } else {
                            s.clone()
                        }
                    } else {
                        s.replace('\\', "\\\\")
                            .replace('\t', "\\t")
                            .replace('\n', "\\n")
                            .replace('\r', "\\r")
                    }
                })
                .collect::<Vec<_>>()
                .join(if csv { "," } else { "\t" })
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn problem(code: &str, message: &str, json_mode: bool, exit: i32) -> i32 {
    let v = json!({"schema":1,"status":"error","data":null,"diagnostics":[{"code":code,"severity":"error","message":message}]});
    if json_mode {
        println!("{v}");
    } else {
        eprintln!("{code}: {message}");
    }
    exit
}
/// Arguments exclude the leading `query` token. No command path writes files.
fn run_inner(args: &[String]) -> i32 {
    let mut root = std::env::current_dir().unwrap_or_default();
    let mut graph = "both".to_owned();
    let mut format = "table".to_owned();
    let mut json_mode = false;
    let mut list = false;
    let mut text = None;
    let mut file_path = None;
    let mut options = Options::default();
    let mut i = 0;
    let mut seen = std::collections::BTreeSet::new();
    while i < args.len() {
        let key = &args[i];
        i += 1;
        if key == "--json" {
            json_mode = true;
            format = "json".into();
            continue;
        }
        if key == "--list" {
            list = true;
            continue;
        }
        if key != "--param" && !seen.insert(key.clone()) {
            return problem("PLG-5301", "duplicate option", json_mode, 2);
        }
        let Some(value) = args.get(i) else {
            return problem("PLG-5301", "option needs a value", json_mode, 2);
        };
        i += 1;
        match key.as_str() {
            "--root" => root = value.into(),
            "--graph" if ["source", "inferred", "both"].contains(&value.as_str()) => {
                graph = value.clone()
            }
            "--format" if ["table", "json", "csv", "tsv"].contains(&value.as_str()) => {
                format = value.clone();
                json_mode = value == "json";
            }
            "--limit" => match value.parse::<usize>() {
                Ok(n) if (1..=100000).contains(&n) => options.limit = n,
                _ => return problem("PLG-5302", "limit must be 1..100000", json_mode, 2),
            },
            "--timeout" => match value.parse::<u64>() {
                Ok(n) if (1..=60).contains(&n) => options.timeout = Duration::from_secs(n),
                _ => return problem("PLG-5302", "timeout must be 1..60 seconds", json_mode, 2),
            },
            "--name" | "--file" | "--sparql" => {
                if text.is_some() {
                    return problem("PLG-5301", "choose exactly one query source", json_mode, 2);
                }
                let result = match key.as_str() {
                    "--name" => onto_query::named(value)
                        .map(str::to_owned)
                        .map_err(|e| (e.code, e.message)),
                    "--file" => {
                        file_path = Some(value.clone());
                        Ok(String::new())
                    }
                    _ => Ok(value.clone()),
                };
                match result {
                    Ok(q) => text = Some(q),
                    Err((code, msg)) => return problem(code, &msg, json_mode, 2),
                }
            }
            "--param" => {
                let Some((name, value)) = value.split_once('=') else {
                    return problem(
                        "PLG-5303",
                        "parameter must be ?name=<iri> or ?name=\"text\"",
                        json_mode,
                        2,
                    );
                };
                if !name.starts_with('?') || options.bindings.contains_key(name) {
                    return problem("PLG-5303", "invalid or duplicate parameter", json_mode, 2);
                }
                let ttl = format!("<urn:s> <urn:p> {value} .");
                let term = onto_graph::parse(ttl.as_bytes(), "query parameter", "urn:query:")
                    .ok()
                    .and_then(|g| {
                        if g.triples.len() == 1 {
                            g.triples.into_iter().next().map(|t| t.object)
                        } else {
                            None
                        }
                    });
                match term {
                    Some(t @ Term::Iri(_)) | Some(t @ Term::Literal { .. }) => {
                        options.bindings.insert(name.to_owned(), t);
                    }
                    _ => {
                        return problem(
                            "PLG-5303",
                            "parameter must be IRI or literal",
                            json_mode,
                            2,
                        );
                    }
                }
            }
            _ => return problem("PLG-5301", "unknown option or invalid value", json_mode, 2),
        }
    }
    if list {
        if text.is_some() {
            return problem("PLG-5301", "--list excludes a query", json_mode, 2);
        }
        if json_mode {
            println!(
                "{}",
                json!({"schema":1,"status":"ok","data":{"queries":onto_query::NAMED_QUERIES.iter().map(|(name,question,_)|json!({"name":name,"question":question})).collect::<Vec<_>>()},"diagnostics":[]})
            );
        } else {
            for (name, question, _) in onto_query::NAMED_QUERIES {
                println!("{name}\t{question}");
            }
        }
        return 0;
    }
    if let Some(file) = file_path {
        let read = (|| -> Result<String, (&str, String)> {
            let f =
                std::fs::File::open(root.join(file)).map_err(|e| ("PLG-5303", e.to_string()))?;
            let mut bytes = Vec::new();
            f.take(16385)
                .read_to_end(&mut bytes)
                .map_err(|e| ("PLG-5303", e.to_string()))?;
            if bytes.len() > 16384 {
                return Err(("PLG-5302", "query byte limit exceeded".into()));
            }
            String::from_utf8(bytes).map_err(|e| ("PLG-5303", e.to_string()))
        })();
        match read {
            Ok(q) => text = Some(q),
            Err((code, message)) => return problem(code, &message, json_mode, 2),
        }
    }
    let Some(text) = text else {
        return problem("PLG-5301", "query source required", json_mode, 2);
    };
    if let Err(e) = onto_query::validate(&text, options.max_bytes) {
        return problem(e.code, &e.message, json_mode, 2);
    }
    let (source, both) = match graphs(&root) {
        Ok(g) => g,
        Err(errors) => {
            if json_mode {
                println!(
                    "{}",
                    json!({"schema":1,"status":"error","data":null,"diagnostics":errors.iter().map(|e|crate::compile::diagnostic(e,"error")).collect::<Vec<_>>()})
                );
            } else {
                for e in errors {
                    eprintln!("{}: {}", e.code, e.message);
                }
            }
            return 3;
        }
    };
    let selected = match graph.as_str() {
        "source" => source,
        "both" => both,
        _ => Graph {
            triples: both.triples.difference(&source.triples).cloned().collect(),
            positions: both.positions,
        },
    };
    match onto_query::execute(&selected, &text, &options) {
        Ok(r) => {
            println!("{}", output(&r, &graph, &format));
            0
        }
        Err(e) => problem(e.code, &e.message, json_mode, if e.timeout { 6 } else { 2 }),
    }
}

/// The evaluator's dataset checks bound normal scans. A supervised process also
/// bounds pure VALUES joins, aggregate sorting and parsing before the first row.
pub fn run(args: &[String]) -> i32 {
    if args.first().is_some_and(|s| s == "--internal-worker") {
        return run_inner(&args[1..]);
    }
    if args.iter().any(|s| s == "--list") {
        return run_inner(args);
    }
    let seconds = args
        .windows(2)
        .find(|w| w[0] == "--timeout")
        .and_then(|w| w[1].parse::<u64>().ok())
        .filter(|n| (1..=60).contains(n))
        .unwrap_or(5);
    let json_mode = args.iter().any(|s| s == "--json")
        || args
            .windows(2)
            .any(|w| w[0] == "--format" && w[1] == "json");
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return problem("PLG-5303", &e.to_string(), json_mode, 2),
    };
    let mut command = std::process::Command::new(exe);
    command
        .arg("query")
        .arg("--internal-worker")
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return problem("PLG-5303", &e.to_string(), json_mode, 2),
    };
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let out = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let r = stdout.take(64 * 1024 * 1024 + 1).read_to_end(&mut bytes);
        (r, bytes)
    });
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(1024 * 1024 + 1).read_to_end(&mut bytes);
        bytes
    });
    let end = std::time::Instant::now() + Duration::from_secs(seconds);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        if std::time::Instant::now() >= end {
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    if status.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let output = out
        .join()
        .unwrap_or_else(|_| (Err(std::io::Error::other("query reader failed")), vec![]));
    let stderr = errors.join().unwrap_or_default();
    let Some(status) = status else {
        return problem("PLG-5302", "query deadline exceeded", json_mode, 6);
    };
    if output.0.is_err() || output.1.len() > 64 * 1024 * 1024 || stderr.len() > 1024 * 1024 {
        return problem("PLG-5302", "query output limit exceeded", json_mode, 2);
    }
    use std::io::Write;
    let _ = std::io::stdout().write_all(&output.1);
    let _ = std::io::stderr().write_all(&stderr);
    status.code().unwrap_or(2)
}
