//! Expanded Turtle writer. Input is IR data only; no filesystem access.
use crate::{
    entry, error, field_row, map_schema, mapping, predicate, properties, range, resolved, row,
};
use onto_graph::Error;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
fn triple(s: &str) -> String {
    let escaped = s
        .chars()
        .map(|c| match c {
            '\\' => "\\\\".into(),
            '"' => "\\\"".into(),
            '\n' => "\n".into(),
            '\r' => "\\r".into(),
            '\t' => "\\t".into(),
            c if c.is_control() => format!("\\u{:04x}", c as u32),
            c => c.to_string(),
        })
        .collect::<String>();
    format!("\"\"\"{escaped}\"\"\"")
}
fn q(s: &str) -> String {
    if s.contains('\n') {
        triple(s)
    } else {
        serde_json::to_string(s).unwrap()
    }
}
fn safe_tool_name(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}
fn hashed_tool_name(name: &str) -> String {
    format!(
        "tool-{}",
        &format!("{:x}", Sha256::digest(name.as_bytes()))[..16]
    )
}
fn connector_tool_names(name: &str, spec: &Value) -> BTreeSet<String> {
    spec["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|tool| format!("{name}.{}", tool["name"].as_str().unwrap()))
        .collect()
}
struct Node {
    subject: String,
    class: String,
    props: Vec<(String, String)>,
}
struct Writer {
    base: String,
    names: BTreeMap<String, usize>,
    nodes: Vec<Node>,
    tools: BTreeSet<String>,
    connector_tools: BTreeSet<String>,
    origins: Value,
    owner_kind: String,
}
impl Writer {
    fn iri(&self, kind: &str, name: &str) -> String {
        let suffix = if self.names.get(name).copied().unwrap_or(0) > 1 {
            format!("__{}", kind.to_ascii_lowercase())
        } else {
            String::new()
        };
        let prefix = match kind {
            "Domain" => "dom",
            "Class" => "cls",
            "Tool" => "tool",
            _ => "ex",
        };
        format!(
            "{prefix}:{name}{}",
            if prefix == "ex" {
                suffix
            } else {
                String::new()
            }
        )
    }
    fn scalar(&mut self, value: &Value, r: &Value) -> Result<String, Error> {
        let role = range(r);
        if role == "JsonText" {
            let text = String::from_utf8(
                plugness_ir::canonical::to_vec(value)
                    .map_err(|e| error("PLG-3210", format!("{e:?}")))?,
            )
            .unwrap();
            return Ok(format!("{}^^plg:JsonText", triple(&text)));
        }
        if r["termKind"].as_str().unwrap_or("").contains("OP") && !role.is_empty() {
            let s = value
                .as_str()
                .ok_or_else(|| error("PLG-3106", "reference must be string"))?;
            if role == "Tool" {
                self.tools.insert(s.into());
                let safe = safe_tool_name(s) || self.connector_tools.contains(s);
                return Ok(self.iri("Tool", &if safe { s.into() } else { hashed_tool_name(s) }));
            }
            if role == "EnforcementLevel" {
                return Ok(format!("plg:{s}"));
            }
            if role == "Decision" {
                return Ok(format!(
                    "plg:{}",
                    match s {
                        "allow" => "Allow",
                        "ask" => "Ask",
                        "deny" => "Deny",
                        _ => return Err(error("PLG-3111", "unknown decision")),
                    }
                ));
            }
            return Ok(self.iri(
                if role == "BriefTemplate" {
                    "Brief"
                } else {
                    &role
                },
                s,
            ));
        }
        Ok(match value {
            Value::String(s) => q(s),
            Value::Bool(_) | Value::Number(_) => value.to_string(),
            _ => {
                return Err(error(
                    "PLG-3106",
                    format!("non-scalar property {}", r["paths"]),
                ));
            }
        })
    }
    fn fields(
        &mut self,
        kind: &str,
        path: &str,
        value: &Value,
        schema: &Value,
        root: &Value,
        owner: &str,
    ) -> Result<Vec<(String, String)>, Error> {
        let mut props = Vec::new();
        let shape = properties(schema, root);
        let fields = value
            .as_object()
            .ok_or_else(|| error("PLG-3106", format!("expected object at {path}")))?;
        let mut keys: Vec<_> = fields.keys().collect();
        keys.sort_by_key(|key| {
            mapping()
                .iter()
                .position(|r| {
                    r["kind"] == kind
                        && r["paths"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|p| p == &format!("{path}.{key}"))
                })
                .unwrap_or(usize::MAX)
        });
        for key in keys {
            let value = &fields[key];
            let p = format!("{path}.{key}");
            let s = resolved(shape.get(key).unwrap_or(&Value::Null), root);
            let r =
                field_row(kind, &p, &s).filter(|r| predicate(r).is_some() && r["termKind"] != "-");
            if let Some(ref r) = r {
                let term = predicate(r).unwrap();
                let is_map = entry(&p).is_some() || p == "spec.classes";
                let rendered = if s["type"] == "array" {
                    let list = value
                        .as_array()
                        .ok_or_else(|| error("PLG-3106", format!("expected array at {p}")))?;
                    let mut terms = Vec::new();
                    for v in list {
                        let item = if p == "spec.rules" || p == "spec.limits.deny_rules" {
                            let id = v["id"]
                                .as_str()
                                .ok_or_else(|| error("PLG-3105", "rule id required"))?;
                            let subject = format!(
                                "rule:{}.{}",
                                if p == "spec.limits.deny_rules" {
                                    "project"
                                } else {
                                    owner
                                },
                                id
                            );
                            let properties = self.rule(v)?;
                            self.nodes.push(Node {
                                subject: subject.clone(),
                                class: "Rule".into(),
                                props: properties,
                            });
                            subject
                        } else if p == "spec.links.allow" {
                            self.iri(
                                "Blueprint",
                                v["to"]
                                    .as_str()
                                    .ok_or_else(|| error("PLG-3105", "link target required"))?,
                            )
                        } else if v.is_object() && !properties(&s["items"], root).is_empty() {
                            let mut data = v.clone();
                            let named = if p == "spec.domains" {
                                let id = data
                                    .as_object_mut()
                                    .unwrap()
                                    .remove("id")
                                    .and_then(|v| v.as_str().map(str::to_owned))
                                    .ok_or_else(|| error("PLG-3105", "domain id required"))?;
                                Some((self.iri("Domain", &id), "Domain".to_owned()))
                            } else if p == "spec.tools" && kind == "Connector" {
                                let name = v["name"].as_str().ok_or_else(|| {
                                    error("PLG-3105", "connector tool name required")
                                })?;
                                Some((
                                    self.iri("Tool", &format!("{owner}.{name}")),
                                    "ConnectorTool".to_owned(),
                                ))
                            } else {
                                None
                            };
                            let nested = self.fields(
                                kind,
                                &format!("{p}[]"),
                                &data,
                                &s["items"],
                                root,
                                owner,
                            )?;
                            if let Some((subject, class)) = named {
                                self.nodes.push(Node {
                                    subject: subject.clone(),
                                    class,
                                    props: nested,
                                });
                                subject
                            } else {
                                blank(&nested)
                            }
                        } else {
                            self.scalar(v, r)?
                        };
                        terms.push(item);
                    }
                    if r["termKind"].as_str().unwrap_or("").starts_with("LP") {
                        if terms.is_empty() {
                            "( )".into()
                        } else {
                            format!("( {} )", terms.join(" "))
                        }
                    } else if terms.is_empty() {
                        "rdf:nil".into()
                    } else {
                        terms.join(", ")
                    }
                } else if is_map {
                    let mut terms = Vec::new();
                    let mut entries: Vec<_> = value
                        .as_object()
                        .ok_or_else(|| error("PLG-3106", "expected map"))?
                        .iter()
                        .collect();
                    entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
                    for (k, v) in entries {
                        let (kt, vt) = entry(&p).unwrap_or(("", ""));
                        let mut nested = Vec::new();
                        if !kt.is_empty() {
                            nested.push((
                                kt.into(),
                                if kt == "forConnector" {
                                    self.iri("Connector", k)
                                } else {
                                    q(k)
                                },
                            ));
                        }
                        if vt.is_empty() {
                            nested.extend(self.fields(
                                kind,
                                &format!("{p}{{}}"),
                                v,
                                map_schema(&s),
                                root,
                                owner,
                            )?);
                        } else if vt == "secretRef" {
                            let a = v.as_array().ok_or_else(|| {
                                error("PLG-3106", "secret references must be array")
                            })?;
                            nested.push((
                                vt.into(),
                                if a.is_empty() {
                                    "rdf:nil".into()
                                } else {
                                    a.iter()
                                        .map(|v| q(v.as_str().unwrap_or("")))
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                },
                            ));
                        } else if v.is_array() {
                            nested.push((
                                "valueList".into(),
                                format!(
                                    "( {} )",
                                    v.as_array()
                                        .unwrap()
                                        .iter()
                                        .map(|v| q(v.as_str().unwrap_or("")))
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                ),
                            ));
                        } else {
                            nested.push((
                                vt.into(),
                                if vt == "taskBlueprint" {
                                    self.iri("Blueprint", v.as_str().unwrap_or(""))
                                } else {
                                    match v {
                                        Value::String(s) => q(s),
                                        _ => v.to_string(),
                                    }
                                },
                            ));
                        }
                        if p == "spec.classes" {
                            let subject = self.iri("Class", k);
                            self.nodes.push(Node {
                                subject: subject.clone(),
                                class: "Class".into(),
                                props: nested,
                            });
                            terms.push(subject);
                        } else {
                            terms.push(blank(&nested));
                        }
                    }
                    if terms.is_empty() {
                        "rdf:nil".into()
                    } else {
                        terms.join(", ")
                    }
                } else if p.ends_with(".match") {
                    condition(value)?
                } else {
                    self.scalar(value, r)?
                };
                props.push((term.into(), rendered));
            } else if value.is_object() && !properties(&s, root).is_empty() {
                props.extend(self.fields(kind, &p, value, &s, root, owner)?);
            } else {
                return Err(error(
                    "PLG-3104",
                    format!("no ontology mapping for {kind}.{p}"),
                ));
            }
        }
        Ok(props)
    }
    fn rule(&mut self, v: &Value) -> Result<Vec<(String, String)>, Error> {
        let mut p = Vec::new();
        for (key, term) in [
            ("id", "ruleId"),
            ("tool", "appliesTo"),
            ("decide", "decide"),
            ("reason", "reason"),
        ] {
            if let Some(v) = v.get(key) {
                let r = row("Policy", &format!("spec.rules[].{key}")).unwrap();
                p.push((term.into(), self.scalar(v, r)?));
            }
        }
        if let Some(m) = v.get("match") {
            p.push(("match".into(), condition(m)?));
        }
        p.sort_by_key(|(term, _)| {
            ["ruleId", "appliesTo", "match", "decide", "reason"]
                .iter()
                .position(|t| t == term)
                .unwrap_or(5)
        });
        Ok(p)
    }
    fn resource(&mut self, kind: &str, name: &str, spec: &Value) -> Result<(), Error> {
        self.owner_kind = kind.into();
        let schema =
            iac_model::assets::schema(kind).ok_or_else(|| error("PLG-3103", "unknown kind"))?;
        let props = self.fields(kind, "spec", spec, schema, schema, name)?;
        self.nodes.push(Node {
            subject: self.iri(kind, name),
            class: kind.into(),
            props,
        });
        Ok(())
    }
    fn content(&mut self) -> String {
        let mut out = format!(
            "# Generated by plugness convert (frontend onto {}). Expanded form: packs, shorthand, and class-level rules are not restored.\n@prefix cls: <{}/class#> .\n@prefix dom: <{}/domain#> .\n@prefix ex: <{}#> .\n@prefix plg: <{}> .\n@prefix rdf: <{}> .\n@prefix rule: <{}/rule#> .\n@prefix tool: <{}/tool#> .\n\n",
            env!("CARGO_PKG_VERSION"),
            self.base,
            self.base,
            self.base,
            onto_graph::PLG,
            onto_graph::RDF,
            self.base,
            self.base
        );
        for n in self.nodes.drain(..) {
            out.push_str(&format!("{} a plg:{}", n.subject, n.class));
            for (p, v) in n.props {
                out.push_str(" ;\n");
                if let Some(comment) = origin_comment(&self.origins, &self.owner_kind, &p) {
                    out.push_str(&format!("    # from: {comment}\n"));
                }
                out.push_str(&format!("    plg:{p} {v}"));
            }
            out.push_str(" .\n\n");
        }
        out
    }
}
fn blank(p: &[(String, String)]) -> String {
    if p.len() > 2 {
        format!(
            "[\n{}\n    ]",
            p.iter()
                .map(|(p, v)| format!("        plg:{p} {}", v.replace('\n', "\n    ")))
                .collect::<Vec<_>>()
                .join(" ;\n")
        )
    } else {
        format!(
            "[ {} ]",
            p.iter()
                .map(|(p, v)| format!("plg:{p} {v}"))
                .collect::<Vec<_>>()
                .join(" ; ")
        )
    }
}
fn origin_comment(origins: &Value, kind: &str, predicate_name: &str) -> Option<String> {
    let path = mapping()
        .iter()
        .find(|r| r["kind"] == kind && predicate(r) == Some(predicate_name))
        .and_then(|r| r["paths"].as_array()?.first()?.as_str())
        .unwrap_or("spec");
    let mut current = path;
    let o = loop {
        if let Some(o) = origins.get(current) {
            break o;
        }
        if let Some((p, _)) = current.rsplit_once('.') {
            current = p;
        } else {
            return None;
        }
    };
    Some(
        match o["layer"].as_str()? {
            "pack" => o["source"].as_str()?.into(),
            "run" => "run:--set".into(),
            "inferred" => format!(
                "inferred {} {}",
                o["derivation"]["rule"].as_str().unwrap_or(""),
                o["subject"].as_str().unwrap_or("")
            ),
            _ => return None,
        }
        .replace(['\r', '\n'], " "),
    )
}
fn matcher(v: &Value) -> Result<Vec<(String, String)>, Error> {
    let mut p = Vec::new();
    for (k, v) in v
        .as_object()
        .ok_or_else(|| error("PLG-3106", "matcher must be object"))?
    {
        let term = match k.as_str() {
            "in" => "oneOf",
            "equals" => "equals",
            "glob" => "glob",
            "matches" => "matches",
            "pointer" => "pointer",
            _ => return Err(error("PLG-3104", "unknown matcher field")),
        };
        let value = if k == "in" {
            format!(
                "( {} )",
                v.as_array()
                    .ok_or_else(|| error("PLG-3106", "in must be array"))?
                    .iter()
                    .map(Value::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        } else {
            v.to_string()
        };
        p.push((term.into(), value));
    }
    Ok(p)
}
fn condition(v: &Value) -> Result<String, Error> {
    let mut p = Vec::new();
    for (k, v) in v
        .as_object()
        .ok_or_else(|| error("PLG-3106", "condition must be object"))?
    {
        let value = match k.as_str() {
            "all" | "any" => format!(
                "( {} )",
                v.as_array()
                    .ok_or_else(|| error("PLG-3106", "condition array required"))?
                    .iter()
                    .map(condition)
                    .collect::<Result<Vec<_>, _>>()?
                    .join(" ")
            ),
            "not" => condition(v)?,
            "argv" => format!(
                "( {} )",
                v.as_array()
                    .ok_or_else(|| error("PLG-3106", "argv must be array"))?
                    .iter()
                    .map(|v| if let Some(s) = v.as_str() {
                        Ok(q(s))
                    } else {
                        Ok(blank(&[(
                            "anyOf".into(),
                            format!(
                                "( {} )",
                                v["any"]
                                    .as_array()
                                    .ok_or_else(|| error("PLG-3106", "any token must be array"))?
                                    .iter()
                                    .map(Value::to_string)
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            ),
                        )]))
                    })
                    .collect::<Result<Vec<_>, Error>>()?
                    .join(" ")
            ),
            "path" => {
                let mut parts = Vec::new();
                for (k, v) in v
                    .as_object()
                    .ok_or_else(|| error("PLG-3106", "path must be object"))?
                {
                    parts.push((
                        if k == "glob" { "globs" } else { "within" }.into(),
                        if k == "glob" {
                            format!(
                                "( {} )",
                                v.as_array()
                                    .ok_or_else(|| error("PLG-3106", "path.glob must be array"))?
                                    .iter()
                                    .map(Value::to_string)
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            )
                        } else {
                            v.to_string()
                        },
                    ));
                }
                blank(&parts)
            }
            "url" => {
                let mut parts = Vec::new();
                for (k, v) in v
                    .as_object()
                    .ok_or_else(|| error("PLG-3106", "url must be object"))?
                {
                    parts.push((
                        if k == "path" { "urlPath" } else { k }.into(),
                        blank(&matcher(v)?),
                    ));
                }
                blank(&parts)
            }
            "arg" => blank(&matcher(v)?),
            _ => return Err(error("PLG-3104", "unknown condition field")),
        };
        p.push((k.clone(), value));
    }
    Ok(blank(&p))
}
pub fn render_resource(kind: &str, name: &str, spec: &Value) -> Result<String, Error> {
    let mut w = Writer {
        base: "https://example.org/pack".into(),
        names: BTreeMap::new(),
        nodes: vec![],
        tools: BTreeSet::new(),
        connector_tools: if kind == "Connector" {
            connector_tool_names(name, spec)
        } else {
            BTreeSet::new()
        },
        origins: Value::Null,
        owner_kind: String::new(),
    };
    w.resource(kind, name, spec)?;
    Ok(w.content())
}
pub fn export(ir: &Value) -> Result<Value, Error> {
    let errors = plugness_ir::document::schema_errors(ir);
    if !errors.is_empty() {
        return Err(error("PLG-3101", format!("invalid IR: {errors:?}")));
    }
    let resources = ir["resources"].as_array().unwrap();
    let project = resources
        .iter()
        .find(|r| r["kind"] == "Project")
        .ok_or_else(|| error("PLG-3105", "Project required"))?;
    let mut names = BTreeMap::new();
    for r in resources {
        *names
            .entry(r["name"].as_str().unwrap().to_owned())
            .or_insert(0) += 1;
    }
    let connector_tools: BTreeSet<String> = resources
        .iter()
        .filter(|r| r["kind"] == "Connector")
        .flat_map(|r| connector_tool_names(r["name"].as_str().unwrap(), &r["spec"]))
        .collect();
    let mut w = Writer {
        base: format!("https://example.org/{}", project["name"].as_str().unwrap()),
        names,
        nodes: vec![],
        tools: BTreeSet::new(),
        connector_tools: connector_tools.clone(),
        origins: Value::Null,
        owner_kind: String::new(),
    };
    let mut files = Vec::new();
    let folders = [
        ("Blueprint", "blueprints"),
        ("Policy", "policies"),
        ("Shield", "shields"),
        ("Brief", "briefs"),
        ("Check", "checks"),
        ("Connector", "connectors"),
        ("Egress", "egress"),
        ("Routes", "routes"),
        ("Budget", "budgets"),
        ("Operations", "operations"),
        ("Knowledge", "knowledge"),
        ("Cache", "caches"),
        ("Watch", "watch"),
        ("Extension", "extensions"),
    ];
    for r in resources {
        let kind = r["kind"].as_str().unwrap();
        let name = r["name"].as_str().unwrap();
        w.origins = r["origin"].clone();
        w.resource(kind, name, &r["spec"])?;
        let path = if kind == "Project" {
            "plugness.onto.ttl".into()
        } else {
            let reserved = ["con", "prn", "aux", "nul"].contains(&name)
                || name
                    .strip_prefix("com")
                    .or_else(|| name.strip_prefix("lpt"))
                    .is_some_and(|n| {
                        matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
                    });
            format!(
                ".plugness/onto/{}/{}{name}.ttl",
                folders.iter().find(|(k, _)| *k == kind).unwrap().1,
                if reserved { "_" } else { "" }
            )
        };
        files.push(json!({"path":path,"content":w.content()}));
    }
    for tool in w.tools.clone() {
        if connector_tools.contains(&tool) {
            continue;
        }
        let safe = safe_tool_name(&tool);
        let name = if safe {
            tool.clone()
        } else {
            hashed_tool_name(&tool)
        };
        w.nodes.push(Node {
            subject: w.iri("Tool", &name),
            class: "Tool".into(),
            props: if safe {
                vec![]
            } else {
                vec![("toolName".into(), q(&tool))]
            },
        });
    }
    files.push(json!({"path":".plugness/onto/tools.ttl","content":w.content()}));
    files.sort_by(|a, b| {
        a["path"]
            .as_str()
            .unwrap()
            .encode_utf16()
            .cmp(b["path"].as_str().unwrap().encode_utf16())
    });
    Ok(json!({"files":files,"diagnostics":[]}))
}
