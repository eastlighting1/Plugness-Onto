# Authoring Parity and IR Effects

> Languages: **English** | [한국어](../ko/parity.md) | [简体中文](../zh-CN/parity.md)

Both `plugness-iac` (YAML) and `plugness-onto` (Ontology) target the same 15 resource kinds and the same core schema. Snapshot equality compares normalized resource meaning; frontend identity, source hashes, and origin positions stay in separate provenance metadata.

## How Authoring Facilities Project to Canonical IR

Composition and layering constructs always collapse into concrete resource fields before the core sees them. YAML packs and ontology profiles expand into ordinary resource specifications while their source hashes remain recorded as inputs and lock entries. Similarly, YAML kind directories and `include` lists—along with Turtle `plg:include` directives and local catalog imports—simply supply additional source documents or graphs; import layout itself is never an IR field. Layering operators such as YAML `$append`/`$prepend` and ontology layer merge modes fold into ordered arrays, and scalar replacement and map merges produce identical resource values across both notations.

Higher-level abstractions expand deterministically before projection so the core stays simple and reasoner-free. YAML `rules:` shorthand and explicit ontology properties map directly to ordinary Fence, required capability, Brief, tools, and Output Check fields. Ontology classes and bounded inference resolve into explicit resource types, tool memberships, and property assertions prior to projection, and class-targeted Policy rules ground into ordered per-tool Policy rules with retained derivation origins—no class target ever reaches the core.

Diagnostics, audits, and CLI overrides follow the same strict boundary. Ontology invariants and SHACL shapes emit compile-time diagnostics only; they never inject hidden runtime enforcement or prove host controls. Ontology audit queries provide bounded read-only `query` and `explain` inspection without altering session authority. Finally, `--set` applies typed overrides after expansion, and `--golden` execution rejects overrides outright so frozen configurations remain immutable.

## Export & Round-Trip Guarantees

`export` emits expanded concrete resources. It intentionally drops comments, packs/profiles, class hierarchies, and import organization as executable structure while keeping attribution in origin comments. Recompiling exported files must yield the identical normalized snapshot ID; export refuses any document it cannot represent faithfully rather than silently dropping values.

Omitting `default_domain` in YAML derives a single-domain authoring default, so exporting valid IR with `default_domain` absent writes `default_domain: null` (stripped before IR emission), whereas Ontology represents the same absence by omitting `plg:defaultDomain`. Both frontends implement `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, and `explain` alongside `handshake`, `detect`, and `compile`, while Ontology additionally advertises bounded `query`.
