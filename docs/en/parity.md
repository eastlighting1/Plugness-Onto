# Authoring Parity and IR Effects

> Languages: **English** | [한국어](../ko/parity.md) | [简体中文](../zh-CN/parity.md)

Both `plugness-iac` (YAML) and `plugness-onto` (Ontology) target the same 15 resource kinds and the same core schema. Snapshot equality compares normalized resource meaning; frontend identity, source hashes, and origin positions stay in separate provenance metadata.

| Authoring Facility | Equivalent IR Effect |
| --- | --- |
| YAML packs / ontology profiles | Expanded resource specifications. Pack/profile source hashes remain inputs and lock entries. |
| YAML kind directories & `include` / Turtle `plg:include` & local imports | Additional source documents/graphs; import layout is not an IR field. |
| YAML `$append` & `$prepend` / ontology layer merge modes | Ordered arrays after layering. Scalar replacement and map merge produce the same resource values. |
| YAML `rules:` shorthand / explicit ontology properties | Ordinary Fence, required capability, Brief, tools, and Output Check fields. |
| Ontology classes & bounded inference | Explicit resource types, tool memberships, and property assertions before projection. The core runs no reasoner. |
| Ontology class-target Policy rules | Grounded, ordered per-tool Policy rules with retained derivation origins; no class target reaches the core. |
| Ontology invariants & shapes | Compile-time diagnostics only; never adds hidden runtime enforcement or proves host controls. |
| Ontology audit queries | Bounded read-only `query`/`explain` inspection; session authority is unchanged. |
| `--set` | Typed overrides applied after expansion. Golden execution rejects overrides to keep frozen configs immutable. |

## Export & Round-Trip Guarantees

- `export` emits expanded concrete resources. It intentionally drops comments, packs/profiles, class hierarchies, and import organization as executable structure while keeping attribution in origin comments.
- Recompiling exported files must yield the identical normalized snapshot ID. Export refuses any document it cannot represent faithfully rather than silently dropping values.
- Omitting `default_domain` in YAML derives a single-domain authoring default; exporting valid IR with `default_domain` absent writes `default_domain: null` (stripped before IR emission). Ontology represents the same absence by omitting `plg:defaultDomain`.
- Both frontends implement `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, and `explain` alongside `handshake`/`detect`/`compile`; Ontology additionally advertises bounded `query`.
