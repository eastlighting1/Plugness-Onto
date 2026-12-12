# Plugness Onto

[![Release](https://img.shields.io/github/v/release/eastlighting1/plugness)](https://github.com/eastlighting1/plugness/releases)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE.md)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://github.com/eastlighting1/plugness/blob/main/Cargo.toml)

RDF/Turtle ontology frontend, normative vocabulary, bounded inference, SHACL validation, and audit queries for [Plugness](https://github.com/eastlighting1/plugness).

`plugness-onto` builds the `plugness-frontend-onto` FEP executable and the `plugness-onto` CLI. It parses project-local Turtle files into a bounded RDF graph, resolves embedded profiles and local import catalogs without network I/O, runs fixed-profile forward-chaining inference and SHACL structural checks, grounds class-level rules into concrete policies, and compiles to/from Plugness's shared canonical Intermediate Representation (IR).

## Highlights

- **Offline RDF/Turtle Graph Compilation** — Reads `plugness.onto.ttl` and `.plugness/onto/*.ttl` locally. `owl:imports` resolves only bundled modules or project-local catalogs; compilation never fetches remote URLs.
- **Normative Vocabulary & SHACL Shapes** — Ships five versioned vocabulary modules (`plg-core`, `plg-capability`, `plg-policy`, `plg-enforcement`, `plg-ops`) and three SHACL shape sets (`core`, `policy`, `ops`).
- **Bounded Inference & Class-Level Policy Grounding** — Deterministic forward chaining over a fixed rule profile (`plugness-rules.json`) infers tool classifications and grounds class-level rules into concrete per-tool IR policies.
- **Built-in SPARQL Audit Queries** — Evaluates read-only, bounded SPARQL queries over the compiled configuration graph to detect risky combinations (such as unguarded shell tools, secret-plus-network access, or write-plus-web exposure).
- **Bidirectional IR Conversion** — Compiles to the same canonical IR as `plugness-iac` and supports deterministic export from IR back into Turtle (`plugness convert`), with the Plugness core owning all file writes.

## Repositories

`plugness-onto` is part of the three-repository Plugness workspace:

| Repository | Role | Primary Artifacts |
| --- | --- | --- |
| [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness) | Core runtime, CLI, IR, Python & Node bindings, docs, release packaging | `plugness`, PyPI `plugness`, npm `plugness`, Windows x64 bundle |
| [`eastlighting1/plugness-iac`](https://github.com/eastlighting1/plugness-iac) | Strict YAML frontend, JSON schemas, reusable packs & presets | `plugness-frontend-yaml` |
| [`eastlighting1/plugness-onto`](https://github.com/eastlighting1/plugness-onto) | RDF/Turtle ontology frontend, vocabulary, SHACL shapes & audit queries | `plugness-frontend-onto`, `plugness-onto` |

## Usage

Prebuilt `plugness-frontend-onto` and `plugness-onto` binaries are distributed together with the core runtime in the [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness/releases) Windows x64 bundle, PyPI wheel, and npm package (hash-pinned via `frontends.lock`).

### Quick Start

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

To convert a validated Ontology project to YAML via the shared IR:

```sh
plugness convert --to yaml --out converted-yaml
```

### Minimal Example

`plugness.onto.ttl`

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/guide#> .

ex:guide a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:use ( <plugness:pack/starter@1> ) .
```

`.plugness/onto/blueprints/worker.ttl`

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/guide#> .

ex:worker a plg:Blueprint ;
    plg:use ( <plugness:pack/readonly@1> ) ;
    plg:instructions "Read the project and report findings." .
```

## Vocabulary, Shapes & Audit Queries

- **Vocabulary modules** ([`spec/onto/vocabulary/`](spec/onto/vocabulary/)): `plg-core.ttl`, `plg-capability.ttl`, `plg-policy.ttl`, `plg-enforcement.ttl`, `plg-ops.ttl`
- **SHACL shapes** ([`spec/onto/shapes/`](spec/onto/shapes/)): `core.shapes.ttl`, `policy.shapes.ttl`, `ops.shapes.ttl`
- **Built-in audit queries** ([`plugness-onto/queries/`](plugness-onto/queries/)): `delegation-reach`, `domain-members`, `effects-by-role`, `reach-egress`, `reach-secret`, `required-levels`, `secret-and-network`, `secret-tools-by-role`, `shell-without-guard`, `tools-without-rule`, `unused-classes`, `write-with-web`

## Building from Source

The Rust crates in this repository share a workspace `Cargo.toml` and `Cargo.lock` with [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness) and [`eastlighting1/plugness-iac`](https://github.com/eastlighting1/plugness-iac). Assemble the shared workspace in a **fresh disposable checkout** before building.

**Prerequisites:** Python 3.11+, Rust 1.85+ (edition 2024), Git.

```sh
git clone https://github.com/eastlighting1/plugness-onto.git plugness-onto-build
cd plugness-onto-build
python assemble.py
cargo build --release --locked -p plugness-frontend-onto --bin plugness-frontend-onto --bin plugness-onto
```

To run the Ontology frontend crate tests in the assembled workspace:

```sh
cargo test --locked \
  -p onto-graph -p onto-infer -p onto-shacl \
  -p onto-ground -p onto-project -p onto-query -p plugness-frontend-onto
```

## Architecture & Repository Structure

| Path | Description |
| --- | --- |
| [`crates/`](crates/) | Seven Rust crates implementing the RDF/Turtle ontology frontend pipeline |
| [`plugness-onto/`](plugness-onto/) | Inference rules (`rules/`), audit queries (`queries/`), invariants (`invariants/`), parity docs, corpus, fuzzing & tools |
| [`spec/onto/`](spec/onto/) | Versioned ontology vocabulary (`vocabulary/`), SHACL shapes (`shapes/`), and resource schemas |
| [`conformance/onto/`](conformance/onto/) | Conformance field vectors and end-to-end ontology/round-trip scenarios |

### Crates

| Crate | Purpose |
| --- | --- |
| `onto-graph` | Bounded RDF graph model, canonicalization, desugaring, and offline Turtle parser |
| `onto-infer` | Fixed-profile, bounded forward-chaining inference with deterministic derivations |
| `onto-shacl` | Structural shape checks and bounded SHACL validation for project invariants |
| `onto-ground` | Deterministic class-level to concrete IR policy grounding |
| `onto-project` | Pure graph-to-IR projection and deterministic IR-to-Turtle export |
| `onto-query` | Read-only, bounded SPARQL query evaluation with no network or filesystem access |
| `plugness-frontend-onto` | Offline source loader, profile expansion, FEP server (`plugness-frontend-onto`), and CLI (`plugness-onto`) |

## Documentation

- [Ontology Frontend User Guide (English)](plugness-onto/USER-GUIDE.md)
- [Technical Overview](plugness-onto/README.md) & [YAML/Ontology Parity Notes](plugness-onto/docs/parity.md)
- [Ontology Authoring Guide (Korean)](https://github.com/eastlighting1/plugness/blob/main/docs/user/ontology.md)
- [Ontology Inference & Audit Queries (Korean)](https://github.com/eastlighting1/plugness/blob/main/docs/user/ontology-advanced.md)
- [CLI & Schema Reference](https://github.com/eastlighting1/plugness/blob/main/docs/reference/cli-and-schema.md)

## Contributing & Security

Issues, pull requests, and security reports follow the project-wide guidelines in [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness):

- [Contributing Guide](https://github.com/eastlighting1/plugness/blob/main/CONTRIBUTING.md)
- [Security Policy](https://github.com/eastlighting1/plugness/blob/main/SECURITY.md)
- [Code of Conduct](https://github.com/eastlighting1/plugness/blob/main/CODE_OF_CONDUCT.md)

## License

Dual-licensed under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option. See [LICENSE.md](LICENSE.md) for details.
