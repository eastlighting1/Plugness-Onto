# Plugness Ontology Frontend (`plugness-onto`)

> Languages: **English** | [한국어](README.ko.md) | [简体中文](README.zh-CN.md)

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

Instead of repeating rules per tool, you can declare policies once over tool classes (such as all network or write tools) and let grounding expand them deterministically onto each Blueprint's actual tools with full derivation provenance. Whenever a requirement or rule is inferred, `plugness-onto explain` traces it back to the exact asserted triples, file path, and line number.

For security and governance reviews, the frontend includes 12 read-only SPARQL audit queries—and supports custom bounded `SELECT`/`ASK` queries—against both source and inferred graphs without altering project configuration.

Because `plugness-onto` compiles to the same 15 resource kinds and identical snapshot IDs as `plugness-iac`, teams can convert projects in either direction with `plugness convert --to yaml|onto` and verify round-trip equivalence.

## Quick Start

Requires Windows x64 with Python 3.11+ or Node.js 20+. Choose one installation method:

`uv add "plugness-core[onto]"` · `npm i plugness-core plugness-onto`

For the standalone `plugness-onto` command, use the [Windows ZIP](https://github.com/eastlighting1/Plugness/releases). For project-local installs, prefix commands with `uv run` or `npx`.

```sh
# Initialize an ontology project from a preset
plugness init --frontend onto --preset readonly
plugness pack lock
plugness validate

# Explain an inferred value or run an audit query
plugness-onto explain Blueprint/explorer --root .
plugness-onto query --list
plugness-onto query --root . --name reach-egress --json
```

## Documentation

Begin with the [User Guide (Levels 0–3)](docs/en/guide.md) ([한국어](docs/ko/guide.md) | [简体中文](docs/zh-CN/guide.md)) for hands-on authoring from presets to connectors and round-trip conversion. Dive into the embedded modules and rules in [Vocabulary, Rules & Invariants](docs/en/vocabulary-and-invariants.md) ([한국어](docs/ko/vocabulary-and-invariants.md) | [简体中文](docs/zh-CN/vocabulary-and-invariants.md)), explore governance checks in [Read-Only Audit Queries](docs/en/audit-queries.md) ([한국어](docs/ko/audit-queries.md) | [简体中文](docs/zh-CN/audit-queries.md)), and review cross-frontend guarantees in [Authoring Parity & IR Effects](docs/en/parity.md) ([한국어](docs/ko/parity.md) | [简体中文](docs/zh-CN/parity.md)).

## FEP Capabilities & Assets

`plugness-onto` implements the required FEP methods (`handshake`, `detect`, and `compile`) alongside optional authoring, explanation, and query methods (`init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`, and bounded `query`).

Embedded assets include 5 vocabulary modules (`spec/onto/vocabulary/`), SHACL shapes (`spec/onto/shapes/`), fixed inference rules (`plugness-onto/rules/`), 12 named audit queries (`plugness-onto/queries/`), optional project invariants (`plugness-onto/invariants/`), and conformance corpora (`plugness-onto/corpus/`, `conformance/onto/`).

## Build & Test

The frontend crates (`onto-graph`, `onto-shacl`, `onto-infer`, `onto-ground`, `onto-project`, `onto-query`, `plugness-frontend-onto`) live in `crates/` and build from the root Cargo workspace:

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
