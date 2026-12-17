# `plugness-onto/` Assets and Tools

This directory holds the built-in inference rules, read-only SPARQL audit queries, optional invariants, test corpora, fuzz targets, and helper scripts for the `plugness-onto` Ontology frontend.

- **Rust crates (`onto-*`, `plugness-frontend-onto`)**: [`../crates/`](../crates/)
- **Vocabulary & SHACL shapes**: [`../spec/onto/`](../spec/onto/)
- **Conformance scenarios**: [`../conformance/onto/`](../conformance/onto/)
- **User guides**: [English](../docs/en/guide.md) | [한국어](../docs/ko/guide.md) | [简体中文](../docs/zh-CN/guide.md)
- **Repository overview**: [`../README.md`](../README.md)

## Contents

| Path | Description |
| --- | --- |
| `contracts/` | Projection field tables and vocabulary mappings |
| `rules/` | Fixed bounded inference rules (`plugness-rules.json`) |
| `queries/` | Twelve built-in read-only SPARQL audit queries (`*.rq`) |
| `invariants/` | Built-in optional invariants (`builtin.ttl`) |
| `corpus/` | Valid/invalid Turtle inputs, query fixtures, and parity rows |
| `scenarios/` | Ontology frontend scenarios |
| `fuzz/` | Fuzz targets ([`fuzz/README.md`](fuzz/README.md)) |
| `tools/` | Asset generation, schema export, and parity verification scripts |

## Building and Testing

From the repository root (after running `python assemble.py`):

```sh
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
