<h1 align="center">Plugness Onto</h1>

<p align="center">
  <strong>Offline RDF/Turtle Ontology Frontend, Bounded Inference, SHACL Validation, and SPARQL Audit Queries for Plugness.</strong>
</p>

<p align="center">
  <a href="https://github.com/eastlighting1/Plugness-Onto/releases"><img src="https://img.shields.io/github/v/release/eastlighting1/Plugness-Onto" alt="Release"></a>
  <img src="https://img.shields.io/badge/status-alpha-D97706" alt="alpha">
  <img src="https://img.shields.io/badge/engine-Rust-CE412B" alt="rust-engine">
  <img src="https://img.shields.io/badge/protocol-FEP_JSON--RPC-0F766E" alt="FEP JSON-RPC">
  <a href="LICENSE.md"><img src="https://img.shields.io/badge/license-MIT_OR_Apache--2.0-4B5563" alt="MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <a href="#why-plugness-onto">Why Plugness Onto</a> |
  <a href="#quickstart">Quickstart</a> |
  <a href="#cli-and-audit-queries">CLI &amp; Queries</a> |
  <a href="#architecture">Architecture</a>
</p>

<p align="center">
  <strong>English</strong> | <a href="README.ko.md">한국어</a>
</p>

`Plugness Onto` is the RDF/Turtle ontology frontend (`plugness-frontend-onto`) and inspection CLI (`plugness-onto`) for [Plugness](https://github.com/eastlighting1/plugness). Rather than wrapping YAML in RDF syntax, **Plugness Onto parses project-local Turtle into a bounded RDF graph, runs deterministic fixed-profile inference and SHACL checks, grounds class-level policies into concrete per-tool IR rules, and supports bounded SPARQL security auditing — all offline**.

## Quickstart

### Install

Prebuilt `plugness-frontend-onto` and `plugness-onto` binaries are bundled with the core CLI in the [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness/releases) Windows x64 archive, PyPI wheel, and npm package (hash-pinned via `frontends.lock`):

```bash
pip install plugness
```

or

```bash
npm install -g plugness
```

To build `plugness-frontend-onto` and `plugness-onto` from source, see [Building from Source](#building-from-source).

## 30-Second Quickstart

```bash
# Scaffold an ontology project from a built-in preset
plugness init --frontend onto --preset code-worker

# Pin pack hashes and validate through inference, SHACL, and IR projection
plugness pack lock
plugness validate

# Run a built-in SPARQL audit query on the inferred graph
plugness-onto query --name shell-without-guard --format table
```

Or author a minimal two-file Turtle project directly:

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

## Start Here

- Ontology frontend user guide (English): [`plugness-onto/USER-GUIDE.md`](plugness-onto/USER-GUIDE.md)
- Technical overview: [`plugness-onto/README.md`](plugness-onto/README.md)
- YAML / Ontology parity notes: [`plugness-onto/docs/parity.md`](plugness-onto/docs/parity.md)
- Ontology authoring guide (Korean): [`docs/user/ontology.md`](https://github.com/eastlighting1/plugness/blob/main/docs/user/ontology.md)
- Inference & audit queries guide (Korean): [`docs/user/ontology-advanced.md`](https://github.com/eastlighting1/plugness/blob/main/docs/user/ontology-advanced.md)
- Vocabulary & SHACL shapes: [`spec/onto/vocabulary/`](spec/onto/vocabulary/) · [`spec/onto/shapes/`](spec/onto/shapes/)

## Why Plugness Onto

Plugness Onto models agent environments as a typed, queryable RDF graph before projecting to Plugness's canonical IR:

```mermaid
flowchart LR
    A["Turtle (.ttl)<br/>& local catalog"] --> B["onto-graph<br/>Bounded RDF parser"]
    B --> C["onto-infer<br/>Fixed-profile rules"]
    C --> D["onto-shacl<br/>Structural & shape checks"]
    D --> E["onto-ground<br/>Class-to-tool Policy"]
    E --> F["onto-project<br/>Canonical IR & export"]
    F --> G["Plugness Core<br/>Runtime & Trail"]
    D --> H["onto-query<br/>Bounded SPARQL audit"]
```

- **Strictly offline.** `owl:imports` resolves only bundled vocabulary modules, embedded profiles, or project-local catalog entries — HTTP IRIs identify resources and are never fetched over the network.
- **Deterministic fixed-profile inference.** Forward chaining runs a fixed rule set (`plugness-rules.json`) with deterministic first derivations and conflict detection, rather than an unbounded OWL reasoner.
- **Class-level policy grounding.** Policies written over tool classes (e.g. shell, write, secret-bearing tools) are grounded deterministically into concrete per-tool IR policies based on inferred classifications.
- **Graph-native security auditing.** Run built-in or custom read-only SPARQL queries across the source or inferred graph to verify invariants before deployment.
- **Lossless IR round-trip.** Converts cleanly to and from YAML (`plugness convert`) through the shared canonical IR without direct format-to-format shortcuts.

## CLI and Audit Queries

### `plugness-onto` (Standalone Read-Only Inspection CLI)

```bash
# List all built-in audit queries
plugness-onto query --list

# Run a named audit query as a table or JSON
plugness-onto query --name secret-and-network --format table
plugness-onto query --name write-with-web --json

# Run a custom read-only SPARQL query over the inferred graph
plugness-onto query --sparql "SELECT ?bp WHERE { ?bp a <https://plugness.dev/onto/core#Blueprint> }" --graph inferred

# Trace provenance and derivations for a compiled resource
plugness-onto explain Blueprint/worker --trace
```

### Conversion via `plugness`

```bash
# Convert an ontology project to YAML via canonical IR
plugness convert --to yaml --out converted-yaml
```

### Vocabulary, Shapes & Built-in Queries

| Asset | Location | Contents |
| --- | --- | --- |
| Vocabulary modules (5) | [`spec/onto/vocabulary/`](spec/onto/vocabulary/) | `plg-core.ttl`, `plg-capability.ttl`, `plg-policy.ttl`, `plg-enforcement.ttl`, `plg-ops.ttl` |
| SHACL shapes (3) | [`spec/onto/shapes/`](spec/onto/shapes/) | `core.shapes.ttl`, `policy.shapes.ttl`, `ops.shapes.ttl` |
| Inference rules | [`plugness-onto/rules/`](plugness-onto/rules/) | `plugness-rules.json` (fixed-profile forward chaining) |
| Audit queries (12) | [`plugness-onto/queries/`](plugness-onto/queries/) | `delegation-reach`, `domain-members`, `effects-by-role`, `reach-egress`, `reach-secret`, `required-levels`, `secret-and-network`, `secret-tools-by-role`, `shell-without-guard`, `tools-without-rule`, `unused-classes`, `write-with-web` |

## FEP Capabilities

`plugness-frontend-onto` implements the read-only Frontend Extension Protocol (FEP) over JSON-RPC:

| Method | Role |
| --- | --- |
| `handshake` / `detect` | Advertise capabilities and detect ontology projects (`plugness.onto.ttl`) |
| `compile` | Load Turtle, infer, validate SHACL, ground class rules, and project canonical IR |
| `export` | Project canonical IR into deterministic Turtle file plans |
| `query` | Execute bounded read-only SPARQL over `source` or `inferred` graph |
| `init` / `packs.*` / `fmt` / `migrate` / `schema` / `explain` | Preset scaffolding, pack plans, Turtle formatting, diagnostics, and derivation traces |

## Architecture

Plugness Onto contributes seven Rust crates plus normative vocabulary modules, SHACL shapes, inference rules, audit queries, and conformance scenarios in its own workspace:

```text
crates/
  onto-graph/             ← Bounded RDF graph model, canonicalization, desugaring, offline Turtle parser
  onto-infer/             ← Fixed-profile, bounded forward-chaining inference with derivation tracking
  onto-shacl/             ← Structural shape checks and bounded SHACL validation
  onto-ground/            ← Deterministic class-level to concrete IR policy grounding
  onto-project/           ← Pure graph-to-IR projection and deterministic IR-to-Turtle export
  onto-query/             ← Read-only, bounded SPARQL evaluator (no network or filesystem access)
  plugness-frontend-onto/ ← Offline loader, profile expansion, FEP server & `plugness-onto` CLI

plugness-onto/
  rules/                  ← Fixed inference rule profile (`plugness-rules.json`)
  queries/                ← 12 built-in SPARQL audit queries (`.rq`)
  invariants/             ← Built-in ontology invariants (`builtin.ttl`)
  docs/                   ← YAML/Ontology parity notes
  corpus/, fuzz/, tools/  ← Test corpora, fuzz harnesses, and verification scripts
  vendor/sparesults/      ← Vendored query-results patch

spec/onto/                ← Vocabulary modules, SHACL shapes, and resource JSON Schemas
conformance/onto/         ← Field-level conformance vectors and end-to-end / round-trip scenarios
```

### Compilation Pipeline

```text
plugness.onto.ttl + .plugness/onto/*.ttl + bundled profiles
    │
    ▼
loader::load ──► onto-graph (canonicalize & desugar)
    │
    ▼
onto-infer (pre-pass) ──► onto-shacl (Pre) ──► onto-project::references::resolve
    │
    ▼
onto-infer (full pass) ──► provenance::conflicts ──► onto-shacl (PostShapes)
    │                                                       │
    ▼                                                       ▼
onto-ground (class rules -> concrete policies)         onto-query (SPARQL audit)
    │
    ▼
onto-project (graph -> Canonical IR)
```

### Crate Dependency Graph

```text
plugness-frontend-onto ──┬──► onto-ground ──┬──► onto-project ──► onto-graph
                         ├──► onto-shacl ───┘         │               ▲
                         ├──► onto-infer ─────────────┼───────────────┘
                         ├──► onto-query ─────────────┘
                         └──► (pinned dependencies: plugness-ir, plugness-types, iac-*)
```

## Repositories

| Repository | Role | Primary Artifacts |
| --- | --- | --- |
| [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness) | Core runtime, CLI, IR, Python & Node bindings, docs, release packaging | `plugness`, PyPI `plugness`, npm `plugness`, Windows x64 bundle |
| [`eastlighting1/plugness-iac`](https://github.com/eastlighting1/plugness-iac) | Strict YAML declarative frontend, JSON schemas, packs & presets | `plugness-frontend-yaml` |
| [`eastlighting1/plugness-onto`](https://github.com/eastlighting1/plugness-onto) | RDF/Turtle ontology frontend, vocabulary, SHACL shapes & audit queries | `plugness-frontend-onto`, `plugness-onto` |

## Building from Source

This repository owns its Cargo workspace and release version. `python assemble.py` prepares pinned build dependencies in `.sdk/`. Install with `uv add "plugness-core[onto]"`. Node.js: `npm i plugness-core plugness-onto`.

**Prerequisites:** Python 3.11+, Rust 1.85+ (edition 2024), Git.

Code changes run the library suite and wheel installation checks. Packaging-only changes run build and installation checks.

```bash
git clone https://github.com/eastlighting1/plugness-onto.git plugness-onto-build
cd plugness-onto-build
python assemble.py

# Build the FEP server and standalone inspection CLI
cargo build --release --locked -p plugness-frontend-onto --bin plugness-frontend-onto --bin plugness-onto

# Run all Ontology frontend crate tests
cargo test --release --locked --workspace --lib
```

## Non-goals

- **No arbitrary OWL-DL reasoner.** Inference is deliberately restricted to a bounded, fixed rule profile so compilation stays deterministic and auditable.
- **No remote ontology or vocabulary fetching.** All imports resolve strictly from bundled modules or project-local catalogs.
- **No direct disk mutations.** `plugness-frontend-onto` returns file plans over JSON-RPC; file writes and backups are owned by the Plugness core.
- **No ungrounded runtime enforcement.** Classifying a tool in the RDF graph defines declarative policy; actual runtime enforcement remains the responsibility of Plugness Core and the measured host boundary.

## Contributing

Contributions follow the guidelines in [`eastlighting1/plugness`](https://github.com/eastlighting1/plugness):

- [Contributing Guide](https://github.com/eastlighting1/plugness/blob/main/CONTRIBUTING.md)
- [Security Policy](https://github.com/eastlighting1/plugness/blob/main/SECURITY.md)
- [Code of Conduct](https://github.com/eastlighting1/plugness/blob/main/CODE_OF_CONDUCT.md)

Core constraints for `plugness-onto`:

1. Keep `onto-graph`, `onto-infer`, `onto-shacl`, `onto-ground`, `onto-project`, and `onto-query` completely free of network and filesystem I/O.
2. Keep inference, SHACL validation, and SPARQL evaluation strictly bounded and deterministic.
3. Preserve round-trip IR parity with `plugness-iac` through the shared conformance scenarios.

## License

Dual-licensed under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your option. See [LICENSE.md](LICENSE.md).
