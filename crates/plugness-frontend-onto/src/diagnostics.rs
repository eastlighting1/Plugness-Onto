//! Deterministic bounded diagnostic publication, with source-literal masking.
use onto_graph::{Graph, PLG, Term};
use serde_json::{Value, json};
pub fn finish(result: &mut Value, source: &Graph) {
    let Some(diagnostics) = result["diagnostics"].as_array_mut() else {
        return;
    };
    let mut replacements = Vec::new();
    for triple in &source.triples {
        if let Term::Literal { value, .. } = &triple.object {
            if value.is_empty() {
                continue;
            }
            let secret = triple.predicate.strip_prefix(PLG).is_some_and(|p| {
                [
                    "optionValue",
                    "paramValue",
                    "headerValue",
                    "envSecret",
                    "authSecret",
                    "target",
                    "instructions",
                    "briefTemplate",
                ]
                .contains(&p)
            });
            if secret {
                replacements.push((value.clone(), "[redacted]".to_owned()));
            } else if value.chars().count() > 64 {
                replacements.push((
                    value.clone(),
                    format!("{}…", value.chars().take(64).collect::<String>()),
                ));
            }
        }
    }
    replacements.sort_by_key(|(s, _)| std::cmp::Reverse(s.len()));
    replacements.dedup();
    for diagnostic in diagnostics.iter_mut() {
        for key in ["message", "hint"] {
            if let Some(text) = diagnostic[key].as_str() {
                let mut safe = text.to_owned();
                for (needle, replacement) in &replacements {
                    safe = safe.replace(needle, replacement);
                }
                diagnostic[key] = json!(safe);
            }
        }
    }
    diagnostics.sort_by(|a, b| {
        for key in ["file", "line", "column", "code", "subject"] {
            let order = if matches!(key, "line" | "column") {
                a[key].as_u64().cmp(&b[key].as_u64())
            } else {
                a[key]
                    .as_str()
                    .unwrap_or("")
                    .encode_utf16()
                    .cmp(b[key].as_str().unwrap_or("").encode_utf16())
            };
            if !order.is_eq() {
                return order;
            }
        }
        std::cmp::Ordering::Equal
    });
    // Invariant reports have the more specific (name, focus) order. Preserve
    // their engine-ordered subsequence without a non-transitive mixed comparator.
    let mut invariants: Vec<_> = diagnostics
        .iter()
        .filter(|d| d["code"] == "PLG-3203")
        .cloned()
        .collect();
    invariants.sort_by(|a, b| {
        a["message"]
            .as_str()
            .unwrap_or("")
            .encode_utf16()
            .cmp(b["message"].as_str().unwrap_or("").encode_utf16())
            .then_with(|| {
                a["subject"]
                    .as_str()
                    .unwrap_or("")
                    .encode_utf16()
                    .cmp(b["subject"].as_str().unwrap_or("").encode_utf16())
            })
    });
    let mut invariants = invariants.into_iter();
    for entry in diagnostics.iter_mut().filter(|d| d["code"] == "PLG-3203") {
        *entry = invariants.next().unwrap();
    }
    if diagnostics.len() > 500 {
        let omitted = diagnostics.len() - 500;
        diagnostics.truncate(500);
        diagnostics.push(json!({"code":"PLG-2006","severity":"error","frontend":"onto","message":format!("{omitted} additional diagnostics omitted"),"file":null,"line":null,"column":null,"subject":null,"more":"plugness explain PLG-2006"}));
        result["ir"] = Value::Null;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn count_boundary_sorting_and_sensitive_literals() {
        let secret = "TESTSECRET-prompt";
        let long = "x".repeat(100);
        let graph = onto_graph::parse(
            format!("<urn:s> <{PLG}instructions> \"{secret}\"; <urn:other> \"{long}\" .")
                .as_bytes(),
            "a.ttl",
            "urn:test:",
        )
        .unwrap();
        for n in [500, 501] {
            let mut value = json!({"ir":null,"diagnostics":(0..n).rev().map(|i|json!({"code":"PLG-3105","file":"a.ttl","line":i+1,"column":1,"message":format!("{secret} {long}")})).collect::<Vec<_>>()});
            finish(&mut value, &graph);
            assert_eq!(value["diagnostics"][0]["line"], 1);
            assert_eq!(value["diagnostics"].as_array().unwrap().len(), n);
            assert!(!value.to_string().contains(secret));
            assert!(!value.to_string().contains(&long));
            assert!(
                value["diagnostics"][0]["message"]
                    .as_str()
                    .unwrap()
                    .contains('…')
            );
            if n == 501 {
                assert_eq!(value["diagnostics"][500]["code"], "PLG-2006");
                assert!(
                    value["diagnostics"][500]["message"]
                        .as_str()
                        .unwrap()
                        .starts_with("1 ")
                );
            }
        }
    }
}
