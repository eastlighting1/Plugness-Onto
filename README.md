# Plugness Ontology Frontend (`plugness-onto`)

> Languages: **English** | [한국어](README.ko.md) | [简体中文](README.zh-CN.md)

`plugness-onto` is the RDF/OWL ontology configuration frontend for Plugness. It parses project-local Turtle files and local import catalogs into an RDF graph, validates SHACL shapes, applies a fixed bounded inference profile and class-level policy grounding, and emits the shared canonical Intermediate Representation (IR) consumed by the `plugness` core.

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

| Document | English | 한국어 | 简体中文 |
| --- | --- | --- | --- |
| User Guide (Levels 0–3) | [guide.md](docs/en/guide.md) | [guide.md](docs/ko/guide.md) | [guide.md](docs/zh-CN/guide.md) |
| Vocabulary, Rules & Invariants | [vocabulary-and-invariants.md](docs/en/vocabulary-and-invariants.md) | [vocabulary-and-invariants.md](docs/ko/vocabulary-and-invariants.md) | [vocabulary-and-invariants.md](docs/zh-CN/vocabulary-and-invariants.md) |
| Read-Only Audit Queries | [audit-queries.md](docs/en/audit-queries.md) | [audit-queries.md](docs/ko/audit-queries.md) | [audit-queries.md](docs/zh-CN/audit-queries.md) |
| Authoring Parity & IR Effects | [parity.md](docs/en/parity.md) | [parity.md](docs/ko/parity.md) | [parity.md](docs/zh-CN/parity.md) |

## FEP Capabilities & Assets

- Required FEP methods: `handshake`, `detect`, `compile`
- Optional FEP methods: `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, `explain`, and bounded `query`
- Embedded assets include 5 vocabulary modules (`spec/onto/vocabulary/`), SHACL shapes (`spec/onto/shapes/`), fixed inference rules (`plugness-onto/rules/`), 12 named audit queries (`plugness-onto/queries/`), optional project invariants (`plugness-onto/invariants/`), and conformance corpora (`plugness-onto/corpus/`, `conformance/onto/`).

## Build & Test

The frontend crates (`onto-graph`, `onto-shacl`, `onto-infer`, `onto-ground`, `onto-project`, `onto-query`, `plugness-frontend-onto`) live in `crates/` and build from the root Cargo workspace:

```sh
python assemble.py
cargo build --locked -p plugness-frontend-onto
cargo test --release --locked --workspace --lib
```
