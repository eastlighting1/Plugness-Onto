use crate::protocol::{Operations, RpcError, object, string};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::PathBuf};
pub struct Frontend {
    binary: String,
}
impl Frontend {
    pub fn new() -> std::io::Result<Self> {
        let mut input = std::fs::File::open(std::env::current_exe()?)?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 65536];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(Self {
            binary: format!("{:x}", hasher.finalize()),
        })
    }
}
fn root(params: &Value) -> Result<PathBuf, RpcError> {
    let path = PathBuf::from(string(params, "root")?);
    if !path.is_absolute() {
        return Err(RpcError::new(
            -32602,
            "invalid_params",
            "absolute root required",
        ));
    }
    Ok(path)
}
fn nullable(params: &Value, key: &str) -> Result<Option<String>, RpcError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        _ => Err(RpcError::new(
            -32602,
            "invalid_params",
            "selector must be string or null",
        )),
    }
}
impl Operations for Frontend {
    fn capabilities(&self) -> &[&str] {
        &[
            "export",
            "init",
            "packs.list",
            "packs.show",
            "query",
            "explain",
            "schema",
            "fmt",
            "migrate",
            "packs.eject",
        ]
    }
    fn call(&mut self, method: &str, params: &Value) -> Result<Value, RpcError> {
        match method {
            "schema" => crate::authoring::schema(params),
            "fmt" => crate::authoring::format(params),
            "migrate" => crate::authoring::migrate(params),
            "packs.eject" => {
                object(params, &["name", "version"])?;
                let name = string(params, "name")?;
                let version = params
                    .get("version")
                    .map(|v| {
                        v.as_u64().filter(|n| *n > 0).ok_or_else(|| {
                            RpcError::new(-32602, "unknown_pack", "invalid pack version")
                        })
                    })
                    .transpose()?;
                crate::profiles::eject(name, version)
                    .map_err(|e| RpcError::new(-32602, "unknown_pack", e.message))
            }
            "query" => crate::query_cli::fep(params),
            "explain" => {
                object(params, &["code"])?;
                let code = string(params, "code")?;
                let number = code
                    .strip_prefix("PLG-")
                    .and_then(|n| n.parse::<u32>().ok())
                    .filter(|n| (1000..6000).contains(n));
                let entry = number
                    .and_then(|_| plugness_ir::explain::lookup(code))
                    .ok_or_else(|| {
                        RpcError::new(-32602, "unknown_code", "unknown ontology diagnostic code")
                    })?;
                Ok(
                    json!({"code":entry.code,"cause":entry.cause,"resolution":entry.fix,"example":entry.example}),
                )
            }

            "init" => {
                object(params, &["preset"])?;
                let preset = string(params, "preset")?;
                let root = std::env::current_dir().map_err(|_| {
                    RpcError::new(-32004, "frontend_failure", "current directory unavailable")
                })?;
                crate::profiles::preset(preset, &root.to_string_lossy())
                    .map_err(|e| RpcError::new(-32602, "unknown_preset", e.message))
            }
            "packs.list" => {
                object(params, &[])?;
                let mut packs = Vec::new();
                for pack in &iac_packs::bundled().packs {
                    let content = crate::profiles::profile(
                        &pack.descriptor.id.name,
                        Some(pack.descriptor.id.version),
                    )
                    .map_err(|e| RpcError::new(-32004, "profile_failed", e.message))?;
                    packs.push(json!({"name":pack.descriptor.id.name,"version":pack.descriptor.id.version,"contentSha256":format!("{:x}",Sha256::digest(content.as_bytes())),"description":pack.description}));
                }
                Ok(json!({"packs":packs}))
            }
            "packs.show" => {
                object(params, &["name", "version"])?;
                let name = string(params, "name")?;
                let version = match params.get("version") {
                    None => None,
                    Some(v) => Some(v.as_u64().filter(|n| *n > 0).ok_or_else(|| {
                        RpcError::new(-32602, "unknown_pack", "invalid pack version")
                    })?),
                };
                let pack = iac_packs::bundled()
                    .get(name, version)
                    .map_err(|_| RpcError::new(-32602, "unknown_pack", "unknown pack"))?;
                let content = crate::profiles::profile(name, version)
                    .map_err(|e| RpcError::new(-32004, "profile_failed", e.message))?;
                Ok(
                    json!({"name":name,"version":pack.descriptor.id.version,"contentSha256":format!("{:x}",Sha256::digest(content.as_bytes())),"files":[{"path":"profile.ttl","content":content}]}),
                )
            }
            "detect" => {
                object(params, &["root"])?;
                let root = root(params)?;
                let mut context = iac_loader::Context::new(&root).map_err(|_| {
                    RpcError::new(-32602, "invalid_params", "project root unavailable")
                })?;
                let entry = context
                    .check_readable("plugness.onto.ttl")
                    .ok()
                    .map(|_| "plugness.onto.ttl");
                Ok(json!({"entry":entry}))
            }
            "compile" => {
                object(params, &["root", "selector", "args"])?;
                let root = root(params)?;
                let selector = params.get("selector").cloned().unwrap_or(json!({}));
                object(&selector, &["blueprint", "domain"])?;
                let blueprint = nullable(&selector, "blueprint")?;
                let domain = nullable(&selector, "domain")?;
                let args = params.get("args").cloned().unwrap_or(json!({}));
                object(&args, &["set"])?;
                let sets = match args.get("set") {
                    None => vec![],
                    Some(Value::Array(a)) => a
                        .iter()
                        .map(|v| {
                            v.as_str().map(str::to_owned).ok_or_else(|| {
                                RpcError::new(
                                    -32602,
                                    "invalid_params",
                                    "args.set must be string array",
                                )
                            })
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                    _ => {
                        return Err(RpcError::new(
                            -32602,
                            "invalid_params",
                            "args.set must be string array",
                        ));
                    }
                };
                Ok(crate::compile::compile(
                    &root,
                    &self.binary,
                    blueprint.as_deref(),
                    domain.as_deref(),
                    &sets,
                ))
            }
            "export" => {
                object(params, &["ir"])?;
                plugness_ir::document::normalize(&params["ir"]).map_err(|_| {
                    RpcError::new(-32602, "invalid_params", "export requires valid IR")
                })?;
                let exported = onto_project::export::export(&params["ir"])
                    .map_err(|e| RpcError::new(-32004, "export_failed", e.message))?;
                let mut graph = onto_graph::Graph::default();
                let mut inputs = BTreeMap::new();
                for file in exported["files"].as_array().unwrap() {
                    let path = file["path"].as_str().unwrap();
                    let content = file["content"].as_str().unwrap();
                    graph.merge(
                        onto_graph::parse(
                            content.as_bytes(),
                            path,
                            &format!("https://plugness.local/project/{path}"),
                        )
                        .map_err(|e| RpcError::new(-32004, "export_roundtrip_failed", e.message))?,
                    );
                    inputs.insert(
                        path.to_owned(),
                        format!("{:x}", Sha256::digest(content.as_bytes())),
                    );
                }
                graph.merge(onto_infer::builtin_graph(false));
                let compiled =
                    crate::compile::graph(&graph, &inputs, &self.binary, None, None, &[]);
                let expected = plugness_ir::snapshot::candidate(&params["ir"])
                    .map_err(|_| RpcError::new(-32602, "invalid_params", "invalid source IR"))?;
                let actual = plugness_ir::snapshot::candidate(&compiled["ir"]).map_err(|_| {
                    let mut e = RpcError::new(
                        -32004,
                        "export_roundtrip_failed",
                        "exported project did not compile",
                    );
                    e.details = json!({"diagnostics":compiled["diagnostics"]});
                    e
                })?;
                if actual.id != expected.id {
                    return Err(RpcError::new(
                        -32004,
                        "export_roundtrip_failed",
                        "exported resources differ",
                    ));
                }
                Ok(exported)
            }
            _ => Err(RpcError::new(
                -32601,
                "method_not_found",
                "unsupported method",
            )),
        }
    }
}
