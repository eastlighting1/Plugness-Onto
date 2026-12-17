# Authoring Parity and IR Effects

Both frontends target the same 15 resource kinds and the same core schema. Snapshot equality compares normalized resource meaning; frontend identity, source hashes, and origin positions stay in separate provenance metadata.

| Authoring Facility | Equivalent IR Effect |
| --- | --- |
| YAML packs / ontology profiles | Expanded resource specifications. Pack and profile source hashes remain inputs and lock entries. |
| YAML kind directories & `include` / Turtle `plg:include` & local imports | Additional source documents or graphs; import layout is not an IR resource field. |
| YAML `$append` & `$prepend` / ontology layer merge modes | Ordered arrays after layering. Scalar replacement and map merge produce the same resource values. |
| YAML `rules:` shorthand / explicit ontology properties | Ordinary Fence, required capability, Brief, tools, and Output Check fields. |
| Ontology classes & bounded inference | Explicit resource types, tool memberships, and property assertions before projection. The core does not run an ontology reasoner. |
| Ontology class-target Policy rules | Grounded, ordered per-tool Policy rules with retained rule IDs and derivation origins; no class target reaches the core. |
| Ontology invariants & shapes | Compile-time diagnostics only; they do not add hidden session enforcement or prove host controls. |
| Ontology query authoring | Bounded read-only `query`/`explain` inspection; unsupported algebra is rejected and session authority is unchanged. |
| `--set` | Typed overrides applied after authoring expansion. Golden execution rejects overrides so frozen configurations remain immutable. |

## Export & Round-Trip Guarantees

`export` writes expanded concrete resources. It intentionally drops comments, authoring profiles, class hierarchies, and import layout as executable structure while keeping attribution in origin comments. Recompiling the exported files must return the same normalized snapshot ID, and `export` refuses any document it cannot represent faithfully rather than silently dropping a value.

In YAML, omitting `default_domain` keeps the single-domain authoring default. When exporting valid IR with `default_domain` absent, YAML export writes `default_domain: null`—an authoring-only absence marker that compilation strips before IR emission without deriving a default, preserving headless-deny semantics. Ontology expresses the same absence by omitting `plg:defaultDomain`.

## FEP Capabilities & Coverage Notes

- **Shared FEP methods**: both frontends implement `handshake`, `detect`, `compile`, `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate`, and `explain`; the ontology frontend also supports bounded `query`.
- **Execution boundaries**: clients negotiate capabilities against the actual executable. Migrating the current version yields an empty plan, unsupported target versions are rejected, pack ejection returns files for review while the core owns all writes, and embedded ontology vocabulary and structural shapes cannot be deactivated by project data.
- **Mapping coverage**: the normative field mapping covers 272 rows, and additive fields in the embedded core schema use lower-camel naming. Recursive Condition and JSON Schema values use explicit encodings rather than unbounded vocabulary traversal. Use the executable parity corpus and its result logs when evaluating coverage: a passing seven-preset or fifteen-kind round trip alone does not establish every field, invalid constraint, or runtime behavior.
