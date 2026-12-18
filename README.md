<h1 align="center">Plugness Onto</h1>

<p align="center">
  <strong>An ontology frontend for Plugness with Turtle, SHACL validation, and bounded inference.</strong>
</p>

<p align="center">
  <a href="https://pypi.org/project/plugness-onto/"><img src="https://img.shields.io/pypi/v/plugness-onto" alt="PyPI version"></a>
  <a href="https://www.npmjs.com/package/plugness-onto"><img src="https://img.shields.io/npm/v/plugness-onto" alt="npm version"></a>
  <img src="https://img.shields.io/badge/status-alpha-D97706" alt="Alpha">
  <img src="https://img.shields.io/badge/engine-Rust-CE412B" alt="Rust">
  <img src="https://img.shields.io/badge/focus-RDF_OWL-0F766E" alt="RDF/OWL">
  <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/LICENSE.md"><img src="https://img.shields.io/badge/license-MIT_OR_Apache--2.0-4B5563" alt="MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/actions/workflows/release.yml"><img src="https://github.com/eastlighting1/Plugness-Onto/actions/workflows/release.yml/badge.svg" alt="Test and release"></a>
</p>

<p align="center">
  <a href="#why-use-the-ontology-frontend">Why Use the Ontology Frontend?</a> |
  <a href="#quick-start">Quick Start</a> |
  <a href="#documentation">Documentation</a> |
  <a href="#fep-capabilities--repository-assets">FEP Capabilities &amp; Repository Assets</a> |
  <a href="#build--test">Build &amp; Test</a>
</p>

<p align="center">
  <strong>English</strong> · <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/README.ko.md">한국어</a> · <a href="https://github.com/eastlighting1/Plugness-Onto/blob/main/README.zh-CN.md">简体中文</a>
</p>

`plugness-onto` is the RDF/OWL ontology configuration frontend for Plugness. It parses project-local Turtle files and local import catalogs into an RDF graph, validates SHACL shapes, applies a fixed bounded inference profile and class-level policy grounding, and emits the shared canonical Intermediate Representation (IR) consumed by the `plugness` core.

```mermaid
flowchart LR
  T["Turtle & Catalogs"] --> S["SHACL Validation"]
  S --> I["Bounded Inference"]
  I --> G["Class Grounding"]
  G --> IR["Canonical IR"]
```

Compilation never fetches over HTTP; all standard vocabulary modules and profiles are embedded in the binary.

## Why Use the Ontology Frontend?

- **Class-level policy authoring**: instead of repeating rules per tool, declare policies once over tool classes (such as all network or write tools) and let grounding expand them deterministically onto each Blueprint's actual tools with full derivation provenance.
- **Full derivation explainability**: whenever a requirement or rule is inferred, `plugness-onto explain` traces it back to the exact asserted triples, file path, and line number.
- **Read-only governance audits**: run 12 built-in SPARQL audit queries—or custom bounded `SELECT`/`ASK` queries—against source and inferred graphs without modifying project configuration.
- **Lossless YAML parity**: `plugness-onto` compiles to the same 15 resource kinds and identical snapshot IDs as `plugness-iac`, so teams can convert projects in either direction with `plugness convert --to yaml|onto` and verify round-trip equivalence.

## Quick Start

Prebuilt packages require **Windows x64** with **Python 3.11+** or **Node.js 20+**. Install the package that matches your workflow:

| Workflow | Python | Node.js |
| --- | --- | --- |
| Turtle + JSON IR | `uv add "plugness-core[onto]"` | `npm i plugness-core plugness-onto` |
| Turtle + YAML + JSON IR (for conversion) | `uv add plugness` | `npm i plugness` |

For project-local installs, prefix the `plugness` commands below with `uv run` or `npx`. Python and npm packages do not put `plugness-onto` on `PATH`, so `uv run plugness-onto` and `npx plugness-onto` do not find it. Use the [Windows ZIP](https://github.com/eastlighting1/Plugness/releases), or call the file that the package installed: `.venv\Lib\site-packages\plugness\bin\plugness-onto.exe` (Python) or `node_modules\plugness-onto\bin\plugness-onto.exe` (npm).

```sh
# 1. Initialize an ontology project from a preset and lock packs
plugness init --frontend onto --preset readonly
plugness pack lock
plugness validate

# 2. Explain an inferred value or run a built-in audit query
plugness-onto explain Blueprint/explorer --root .
plugness-onto query --list
plugness-onto query --root . --name reach-egress --json
```

## Documentation

Start with the user guide for hands-on authoring, then explore the vocabulary, audit queries, and parity guarantees:

- [User Guide (Levels 0–3)](docs/en/guide.md): presets, concrete policies, local imports, connectors, and round-trip conversion.
- [Vocabulary, Rules & Invariants](docs/en/vocabulary-and-invariants.md): 5 embedded vocabulary modules, 27 fixed inference rules, and 13 optional invariants.
- [Read-Only Audit Queries](docs/en/audit-queries.md): 12 built-in SPARQL queries, resource limits, and IR equivalents.
- [Authoring Parity & IR Effects](docs/en/parity.md): how YAML and Ontology constructs project to identical canonical IR.

## FEP Capabilities & Repository Assets

`plugness-onto` speaks the Frontend Execution Protocol (FEP) with the `plugness` core.

- **FEP methods**
  - Required: `handshake`, `detect`, `compile`
  - Optional authoring, explanation, and query: `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`, bounded `query`
- **Embedded assets**
  - `spec/onto/vocabulary/`: 5 embedded RDF/OWL vocabulary modules
  - `spec/onto/shapes/`: SHACL structural validation shapes
  - `plugness-onto/rules/`: 27 fixed deterministic inference rules
  - `plugness-onto/queries/`: 12 named SPARQL audit queries
  - `plugness-onto/invariants/`: 13 optional project invariants
  - `plugness-onto/corpus/`, `conformance/onto/`: syntax, query, and conformance corpora
- **Frontend crates (`crates/`)**
  - `onto-graph`, `onto-shacl`: offline Turtle/catalog loader and SHACL shape validator
  - `onto-infer`, `onto-ground`: fixed 27-rule inference engine and deterministic class-rule grounding
  - `onto-project`, `onto-query`, `plugness-frontend-onto`: IR projection, bounded SPARQL audit engine, and FEP binary

## Build & Test

Build and test from the root Cargo workspace:

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
