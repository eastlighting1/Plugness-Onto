//! Executable TC-ONT-008/013/014/224 boundary/security assertions.
use onto_graph::parse;
fn turtle(s: &[u8]) -> Result<onto_graph::Graph, onto_graph::Error> {
    parse(s, "security.ttl", "https://example.test/")
}
#[test]
fn tc_008_invalid_utf8_reports_byte_offset() {
    let error = turtle(&[b'#', b'a', b'\n', 0xff]).unwrap_err();
    assert_eq!(error.code, "PLG-2007");
    assert!(error.message.contains('3'), "{}", error.message);
    assert_eq!(error.line, 2);
}
#[test]
fn tc_013_literal_and_iri_limits_preserve_exact_boundary() {
    for n in [131072, 131073] {
        let text = format!(
            "<https://example.test/s> <https://example.test/p> \"{}\" .",
            "a".repeat(n)
        );
        let result = turtle(text.as_bytes());
        if n == 131072 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().code, "PLG-2006");
        }
    }
    for n in [2048, 2049] {
        let iri = format!("https://example.test/{}", "a".repeat(n - 21));
        assert_eq!(iri.len(), n);
        let text = format!("<{iri}> <https://example.test/p> <https://example.test/o> .");
        let result = turtle(text.as_bytes());
        if n == 2048 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().code, "PLG-2006");
        }
    }
}
#[test]
fn tc_014_collections_length_and_nesting_limits() {
    for n in [4096, 4097] {
        let text = format!(
            "<https://example.test/s> <https://example.test/p> ({}) .",
            vec!["\"x\""; n].join(" ")
        );
        let result = turtle(text.as_bytes());
        if n == 4096 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().code, "PLG-2006");
        }
    }
    for n in [32, 33] {
        let text = format!(
            "<https://example.test/s> <https://example.test/p> {}\"x\"{} .",
            "(".repeat(n),
            ")".repeat(n)
        );
        let result = turtle(text.as_bytes());
        if n == 32 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().code, "PLG-2006");
        }
    }
}
#[test]
fn tc_224_catalog_dtd_entities_remote_and_escape_are_rejected() {
    for text in [
        "<!DOCTYPE catalog [<!ENTITY e SYSTEM 'https://example.test'>]><catalog/>",
        "<catalog><uri name='https://example.test/v' uri='https://example.test/remote'/></catalog>",
        "<catalog><uri name='https://example.test/v' uri='../escape'/></catalog>",
    ] {
        assert!(
            plugness_frontend_onto::loader::catalog(text.as_bytes()).is_err(),
            "{text}"
        );
    }
    assert_eq!(turtle(&vec![b' '; 4_194_305]).unwrap_err().code, "PLG-1005");
}
#[test]
fn canonical_long_collection_regression_preserves_relabeling() {
    let bytes = include_bytes!("../../../fuzz/regressions/fuzz_turtle/a3280fa21d1b.bin");
    let g = turtle(bytes).unwrap();
    let a = onto_graph::canonical::canonicalize(&g).unwrap();
    let other = parse(bytes, "renamed.ttl", "https://example.test/").unwrap();
    let b = onto_graph::canonical::canonicalize(&other).unwrap();
    assert_eq!(a.triples, b.triples);
}
