//! Ordered ontology compilation. Each failed stage stops later stages.
use onto_graph::{Error, Graph};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};
pub fn diagnostic(error: &Error, severity: &str) -> Value {
    json!({"code":error.code,"severity":error.severity.unwrap_or(severity),"message":error.message,"frontend":"onto","file":error.file.as_deref().unwrap_or("plugness.onto.ttl"),"subject":error.subject,
        "line":if error.line==0{Value::Null}else{json!(error.line)},"column":if error.column==0{Value::Null}else{json!(error.column)},"more":format!("plugness explain {}",error.code)})
}
fn failed(errors: impl IntoIterator<Item = Error>) -> Value {
    json!({"ir":null,"diagnostics":errors.into_iter().map(|e|diagnostic(&e,"error")).collect::<Vec<_>>()})
}
fn result<T>(value: Result<T, Error>) -> Result<T, Value> {
    value.map_err(|e| failed([e]))
}
#[derive(Default)]
struct InferenceReport {
    elapsed_ms: u128,
    rounds: usize,
    inferred_triples: usize,
}
impl Drop for InferenceReport {
    fn drop(&mut self) {
        eprintln!(
            "inference elapsed_ms={} rounds={} inferred_triples={}",
            self.elapsed_ms, self.rounds, self.inferred_triples
        );
    }
}
pub fn graph(
    source: &Graph,
    inputs: &BTreeMap<String, String>,
    binary: &str,
    selector: Option<&str>,
    domain: Option<&str>,
    sets: &[String],
) -> Value {
    let mut report = InferenceReport::default();
    let mut compile = || -> Result<Value, Value> {
        result(onto_graph::validate_blank_nodes(source))?;
        let expanded = result(onto_graph::desugar::expand(source))?;
        let source = &expanded;
        let _canonical = result(onto_graph::canonical::canonicalize(source))?;
        let pre = result(onto_infer::infer(source, true))?;
        let mut warnings = match onto_shacl::check(&pre.graph, onto_shacl::Phase::Pre) {
            Ok(v) => v,
            Err(e) => return Err(failed(e)),
        };
        let resolved = onto_project::references::resolve_with_roles(source,&pre.graph).map_err(failed)?;
        let source=&resolved;
        let started = std::time::Instant::now();
        let inference_result = onto_infer::infer(source, false);
        report.elapsed_ms = started.elapsed().as_millis();
        report.rounds = inference_result.as_ref().map_or(0, |i| i.rounds);
        report.inferred_triples = inference_result.as_ref().map_or(0, |i| i.derivations.len());
        let inferred = result(inference_result)?;
        result(crate::provenance::conflicts(&inferred))?;
        warnings.extend(inferred.warnings.clone());
        match onto_shacl::check(&inferred.graph, onto_shacl::Phase::PostShapes) {
            Ok(v) => warnings.extend(v),
            Err(e) => return Err(failed(e)),
        };
        for name in onto_shacl::inactive_invariants(&inferred.graph) {
            eprintln!("info: invariant {name} is not enabled; ignored");
        }
        match onto_shacl::check(&inferred.graph, onto_shacl::Phase::Invariants) {
            Ok(v) => warnings.extend(v),
            Err(e) => return Err(failed(e)),
        };
        let mut resources = result(onto_project::project(&inferred.graph))?;
        crate::provenance::attach(&inferred, &mut resources);
        warnings.extend(result(onto_ground::ground(
            &inferred.graph,
            &mut resources,
        ))?);
        if let Some(name) = selector {
            if !resources
                .iter()
                .any(|r| r["kind"] == "Blueprint" && r["name"] == name)
            {
                return Err(failed([Error::new(
                    "PLG-4003",
                    "selected Blueprint missing",
                    0,
                    0,
                )]));
            }
        }
        if let Some(domain) = domain {
            if !resources.iter().any(|r| {
                r["kind"] == "Project"
                    && r["spec"]["domains"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|d| d["id"] == domain))
            }) {
                return Err(failed([Error::new(
                    "PLG-4004",
                    "selected Domain missing",
                    0,
                    0,
                )]));
            }
        }
        if !sets.is_empty() {
            let mut tracked: BTreeMap<_, _> = resources
                .iter()
                .map(|r| {
                    (
                        (
                            r["kind"].as_str().unwrap().to_owned(),
                            r["name"].as_str().unwrap().to_owned(),
                        ),
                        iac_merge::kernel::Tracked {
                            value: r["spec"].clone(),
                            origins: BTreeMap::new(),
                        },
                    )
                })
                .collect();
            iac_merge::run::apply(&mut tracked, selector, sets)
                .map_err(|e| failed([Error::new(e.code, e.message, 0, 0)]))?;
            for resource in &mut resources {
                let t = &tracked[&(
                    resource["kind"].as_str().unwrap().to_owned(),
                    resource["name"].as_str().unwrap().to_owned(),
                )];
                resource["spec"] = t.value.clone();
                for (path, origin) in &t.origins {
                    resource["origin"][path] = json!({"layer":origin.layer,"source":origin.source});
                }
            }
        }
        let ir = json!({"irVersion":plugness_types::IR_VERSION,"frontend":{"name":"onto","version":env!("CARGO_PKG_VERSION"),"binarySha256":binary},"inputs":inputs.iter().map(|(path,sha256)|json!({"path":path,"sha256":sha256})).collect::<Vec<_>>(),"resources":resources});
        // The frontend checks structural/origin shape; the core owns defaults and
        // host-dependent semantic acceptance after this FEP boundary.
        if let Err(errors) = plugness_ir::document::normalize(&ir) {
            return Err(failed(errors.into_iter().map(|e| {
                Error::new(e.code, format!("invalid projected IR at {}", e.path), 0, 0)
            })));
        }
        Ok(
            json!({"ir":ir,"diagnostics":warnings.iter().map(|e|diagnostic(e,"warning")).collect::<Vec<_>>()}),
        )
    };
    let mut output = compile().unwrap_or_else(|e| e);
    crate::diagnostics::finish(&mut output, source);
    output
}
pub fn compile(
    root: &Path,
    binary: &str,
    selector: Option<&str>,
    domain: Option<&str>,
    sets: &[String],
) -> Value {
    match crate::loader::load(root) {
        Ok(loaded) => {
            let mut result = graph(
                &loaded.graph,
                &loaded.inputs,
                binary,
                selector,
                domain,
                sets,
            );
            if !result["ir"].is_null() {
                result["diagnostics"]
                    .as_array_mut()
                    .unwrap()
                    .extend(loaded.warnings.iter().map(|e| diagnostic(e, "warning")));
                crate::diagnostics::finish(&mut result, &loaded.graph);
            }
            result
        }
        Err(error) => {
            let _report = InferenceReport::default();
            failed([error])
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimal_project_and_export_are_real_graph_compilations() {
        let raw = json!({"irVersion":plugness_types::IR_VERSION,"frontend":{"name":"ir","version":"0.1.0","binarySha256":"a".repeat(64)},"inputs":[],"resources":[{"kind":"Project","name":"demo","spec":{"domains":[{"id":"default"}],"default_domain":"default","classes":{"standard":{"model":"m","max_turns":20}}}}]});
        let raw =
            plugness_ir::document::normalize_direct_ir(&raw, &"fixture.json".parse().unwrap())
                .unwrap()
                .value;
        let exported = onto_project::export::export(&raw).unwrap();
        let mut source = Graph::default();
        for file in exported["files"].as_array().unwrap() {
            source.merge(
                onto_graph::parse(
                    file["content"].as_str().unwrap().as_bytes(),
                    file["path"].as_str().unwrap(),
                    "https://example.org/project",
                )
                .unwrap(),
            );
        }
        source.merge(onto_infer::builtin_graph(false));
        let compiled = graph(
            &source,
            &BTreeMap::from([("plugness.onto.ttl".into(), "b".repeat(64))]),
            &"a".repeat(64),
            None,
            None,
            &[],
        );
        assert!(!compiled["ir"].is_null(), "{compiled}");
        assert_eq!(
            plugness_ir::snapshot::candidate(&raw).unwrap().id,
            plugness_ir::snapshot::candidate(&compiled["ir"])
                .unwrap()
                .id
        );
    }
}
