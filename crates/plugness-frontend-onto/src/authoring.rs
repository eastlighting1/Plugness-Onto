//! Read-only authoring method plans. Only the core publishes returned files.
use crate::protocol::{RpcError, object, string};
use onto_graph::{PLG, Term};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid(message: impl Into<String>) -> RpcError {
    RpcError::new(-32602, "invalid_params", message)
}

fn annotate(kind: &str, path: &str, node: &mut Value, depth: usize) -> Vec<String> {
    if depth > 32 {
        return Vec::new();
    }
    let mut descendants = Vec::new();
    if let Some(properties) = node.get_mut("properties").and_then(Value::as_object_mut) {
        for (name, field) in properties {
            if field.is_boolean() {
                *field = json!({"allOf":[field.clone()]});
            }
            let field_path = format!("{path}.{name}");
            let mut terms = annotate(kind, &field_path, field, depth + 1);
            if let Some(row) = onto_project::field_row(kind, &field_path, field) {
                let mapped: Vec<_> = row["terms"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|s| format!("{PLG}{s}"))
                    .collect();
                if !mapped.is_empty() {
                    terms = mapped;
                }
            }
            if terms.is_empty() {
                // Identity fields derive from subject local names, not a hidden predicate.
                terms.push(format!("{PLG}{}", name));
            }
            terms.sort();
            terms.dedup();
            field["x-plugness-onto-term"] = if terms.len() == 1 {
                json!(terms[0])
            } else {
                json!(terms)
            };
            field["x-plugness-irPath"] = json!(format!("{kind}.{field_path}"));
            let vocabulary = onto_infer::vocabulary::graph();
            let mut components = BTreeSet::new();
            for term in &terms {
                for component in vocabulary.objects(&Term::iri(term), &format!("{PLG}component")) {
                    components.insert(component.text().to_owned());
                }
            }
            field["x-plugness-component"] = json!(components);
            descendants.extend(terms);
        }
    }
    if let Some(items) = node.get_mut("items") {
        descendants.extend(annotate(kind, &format!("{path}[]"), items, depth + 1));
    }
    if let Some(additional) = node
        .get_mut("additionalProperties")
        .filter(|v| v.is_object())
    {
        descendants.extend(annotate(
            kind,
            &format!("{path}{{}}"),
            additional,
            depth + 1,
        ));
    }
    if let Some(patterns) = node
        .get_mut("patternProperties")
        .and_then(Value::as_object_mut)
    {
        for field in patterns.values_mut() {
            descendants.extend(annotate(kind, &format!("{path}{{}}"), field, depth + 1));
        }
    }
    for key in ["allOf", "anyOf", "oneOf"] {
        if let Some(branches) = node.get_mut(key).and_then(Value::as_array_mut) {
            for branch in branches {
                descendants.extend(annotate(kind, path, branch, depth + 1));
            }
        }
    }
    for key in [
        "if",
        "then",
        "else",
        "not",
        "contains",
        "propertyNames",
        "unevaluatedProperties",
    ] {
        if let Some(child) = node.get_mut(key).filter(|v| v.is_object()) {
            descendants.extend(annotate(kind, path, child, depth + 1));
        }
    }
    if let Some(defs) = node.get_mut("$defs").and_then(Value::as_object_mut) {
        for (name, def) in defs {
            annotate(kind, &format!("$defs.{name}"), def, depth + 1);
        }
    }
    descendants
}
pub fn schema(params: &Value) -> Result<Value, RpcError> {
    object(params, &[])?;
    let mut schemas = Vec::new();
    for kind in iac_model::KINDS {
        let mut schema = plugness_ir::schema::schema_document(kind)
            .map_err(|_| invalid("unknown resource schema"))?;
        annotate(kind, "spec", &mut schema, 0);
        schemas.push(json!({"kind":kind,"file":format!("{}.schema.json",kind.to_ascii_lowercase()),"schema":schema}));
    }
    Ok(json!({"schemas":schemas}))
}
pub fn migrate(params: &Value) -> Result<Value, RpcError> {
    object(params, &["files", "targetVersion"])?;
    paths(params)?;
    if !["1", "plugness/v1alpha1"].contains(&string(params, "targetVersion")?) {
        return Err(RpcError::new(
            -32602,
            "unknown_target",
            "unknown vocabulary target",
        ));
    }
    Ok(json!({"plan":[],"diagnostics":[]}))
}
fn paths(params: &Value) -> Result<Vec<String>, RpcError> {
    params
        .get("files")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("files must be an array"))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| invalid("files must contain strings"))
        })
        .collect()
}
pub fn format(params: &Value) -> Result<Value, RpcError> {
    object(params, &["files"])?;
    let root = std::env::current_dir().map_err(|_| invalid("project root unavailable"))?;
    let mut paths = paths(params)?;
    let mut diagnostics = Vec::new();
    if paths.is_empty() {
        paths = crate::loader::source_files(&root).map_err(|e| invalid(e.message))?;
    }
    paths.sort();
    paths.dedup();
    let mut context =
        iac_loader::Context::new(&root).map_err(|_| invalid("project root unavailable"))?;
    let mut changes = Vec::new();
    for path in paths {
        let bytes = match context.read(&path, 4_194_304) {
            Ok(bytes) => bytes,
            Err(e) => {
                diagnostics.push(json!({"code":e.code,"severity":"error","message":e.message,"frontend":"onto","file":path}));
                continue;
            }
        };
        match crate::turtle_format::format(&bytes, &path) {
            Ok((content, warning)) => {
                if warning {
                    diagnostics.push(json!({"code":"PLG-2104","severity":"warning","message":"Formatter skipped a file because a comment cannot be kept","frontend":"onto","file":path,"more":"plugness explain PLG-2104"}));
                }
                let changed = content.as_bytes() != bytes;
                changes.push(json!({"path":path,"changed":changed,"content":if changed{Some(content)}else{None}}));
            }
            Err(e) => {
                diagnostics.push(crate::compile::diagnostic(&e, "error"));
                changes.push(json!({"path":path,"changed":false,"content":null}));
            }
        }
    }
    Ok(json!({"changes":changes,"diagnostics":diagnostics}))
}
