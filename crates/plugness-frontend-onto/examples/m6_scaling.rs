//! TC-ONT-226 measurement, not a throughput acceptance gate.
use std::{collections::BTreeMap, time::Instant};
fn main() {
    for n in [1000, 10000, 100000] {
        let mut text = String::from(
            "@prefix p: <https://plugness.dev/onto/core#> . <https://example.test/project> a p:Project ; p:hasDomain <https://example.test/main> ; p:hasClass <https://example.test/std> . <https://example.test/main> a p:Domain . <https://example.test/std> a p:Class ; p:model \"synthetic\" ; p:maxTurns 10 .\n",
        );
        let initial = onto_graph::parse(text.as_bytes(), "scale.ttl", "https://example.test/")
            .unwrap()
            .triples
            .len();
        for i in initial..n {
            text.push_str(&format!(
                "<https://example.test/s{i}> <https://example.test/p> <https://example.test/o> .\n"
            ));
        }
        let began = Instant::now();
        let mut graph = onto_graph::parse(text.as_bytes(), "scale.ttl", "https://example.test/");
        // The 100000-triple project exceeds a single-file byte limit; faithfully
        // split the source into files below 4 MiB rather than bypassing that limit.
        if text.len() > 4_194_304 {
            let mut assembled = onto_graph::Graph::default();
            let mut part = String::new();
            let mut index = 0;
            for line in text.lines() {
                if part.len() + line.len() + 1 > 4_000_000 {
                    assembled.merge(
                        onto_graph::parse(
                            part.as_bytes(),
                            &format!("scale-{index}.ttl"),
                            "https://example.test/",
                        )
                        .unwrap(),
                    );
                    part.clear();
                    index += 1;
                }
                part.push_str(line);
                part.push('\n');
            }
            if !part.is_empty() {
                assembled.merge(
                    onto_graph::parse(
                        part.as_bytes(),
                        &format!("scale-{index}.ttl"),
                        "https://example.test/",
                    )
                    .unwrap(),
                );
            }
            graph = Ok(assembled);
        }
        let mut graph = graph.unwrap();
        assert_eq!(graph.triples.len(), n);
        graph.merge(onto_infer::builtin_graph(false));
        graph.merge(onto_shacl::builtin_graph());
        let inference = onto_infer::infer(&graph, false).unwrap();
        let inferred = inference.derivations.len();
        let rounds = inference.rounds;
        let result = plugness_frontend_onto::compile::graph(
            &graph,
            &BTreeMap::from([(
                "scale.ttl".into(),
                plugness_ir::canonical::sha256_hex(text.as_bytes()),
            )]),
            &"a".repeat(64),
            None,
            None,
            &[],
        );
        assert!(!result["ir"].is_null(), "{result}");
        println!(
            "{}",
            serde_json::json!({"asserted_project_triples":n,"source_bytes":text.len(),"elapsed_ms":began.elapsed().as_millis(),"inferred_triples":inferred,"rounds":rounds,"compile_succeeded":true})
        );
    }
}
