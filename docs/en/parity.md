# Authoring Parity and IR Effects

> Languages: **English** | [한국어](../ko/parity.md) | [简体中文](../zh-CN/parity.md)

Both `plugness-iac` (YAML) and `plugness-onto` (Ontology) target the same 15 resource kinds and the same core schema. Snapshot equality compares normalized resource meaning; frontend identity, source hashes, and origin positions stay in separate provenance metadata.

## How Authoring Facilities Project to Canonical IR

Every authoring construct collapses into concrete IR fields before the core sees it, keeping the runtime simple and reasoner-free:

- **Composition and layering**
  - YAML packs and ontology profiles expand into ordinary resource specifications while their source hashes stay recorded as inputs and lock entries.
  - YAML kind directories, `include` lists, Turtle `plg:include`, and local catalog imports supply additional source documents or graphs; import layout itself is never an IR field.
  - YAML `$append`/`$prepend` and ontology layer merge modes fold into ordered arrays, while scalar replacement and map merges produce identical resource values across both notations.
- **Higher-level abstractions**
  - YAML `rules:` shorthand and explicit ontology properties map directly to ordinary Fence, required capability, Brief, tools, and Output Check fields.
  - Ontology classes and bounded inference resolve into explicit resource types, tool memberships, and property assertions prior to projection.
  - Class-targeted Policy rules ground into ordered per-tool Policy rules with retained derivation origins—no class target ever reaches the core.
- **Diagnostics, audits, and overrides**
  - Ontology invariants and SHACL shapes emit compile-time diagnostics only; they never inject hidden runtime enforcement or prove host controls.
  - Ontology audit queries provide bounded read-only `query` and `explain` inspection without altering session authority.
  - `--set` applies typed overrides after expansion, and `--golden` execution rejects overrides outright so frozen configurations remain immutable.

## Export & Round-Trip Guarantees

`export` emits expanded concrete resources. It intentionally drops comments, packs/profiles, class hierarchies, and import organization as executable structure while keeping attribution in origin comments. Recompiling exported files must yield the identical normalized snapshot ID; `export` refuses any document it cannot represent faithfully rather than silently dropping values.

Omitting `default_domain` in YAML derives a single-domain authoring default, so exporting valid IR with `default_domain` absent writes `default_domain: null` (stripped before IR emission). Ontology represents the same absence by omitting `plg:defaultDomain`.

Both frontends implement `handshake`, `detect`, `compile`, `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, and `explain`, while Ontology additionally advertises bounded `query`.
