//! TC-ONT-220 corpus layout references resolve to actual checked fixtures.
use std::path::Path;
#[test]
fn corpus_indexes_reference_actual_valid_invalid_rows_invariants_and_queries() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugness-onto");
    for (name, min) in [("valid", 272), ("invalid", 175), ("rows", 272)] {
        let dir = root.join("corpus").join(name);
        let value: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
        let cases = value["cases"].as_array().unwrap();
        assert!(cases.len() >= min);
        for item in cases {
            assert!(dir.join(item["input"].as_str().unwrap()).is_file());
            assert!(dir.join(item["expected"].as_str().unwrap()).is_file());
        }
    }
    assert_eq!(
        std::fs::read_dir(root.join("corpus/invariants"))
            .unwrap()
            .count(),
        13
    );
    assert_eq!(
        std::fs::read_dir(root.join("queries"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|p| p.path().extension().is_some_and(|e| e == "rq"))
            .count(),
        12
    );
    assert!(root.join("fuzz/README.md").is_file());
    assert!(root.join("scenarios/index.json").is_file());
}
