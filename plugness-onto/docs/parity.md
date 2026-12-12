# Authoring parity and IR effects

Both frontends target the same fifteen resource kinds and the same core schema.
Snapshot equality compares normalized resource meaning; frontend identity,
source hashes and origin positions remain separate provenance.

| Authoring facility | Equivalent IR effect |
| --- | --- |
| YAML packs / ontology profiles | Expanded resource specifications. Pack/profile source hashes remain inputs and lock entries. |
| YAML kind directories and `include` / Turtle `plg:include` and local imports | Additional source graphs/documents; import layout is not an IR resource field. |
| YAML `$append` and `$prepend` / ontology layer merge modes | Ordered arrays after layering. Ordinary scalar replacement and map merge preserve the same resource values. |
| YAML `rules` shorthand / explicit ontology properties | Fence, required capability, Brief, tools and output-check fields of the ordinary resources. |
| Ontology classes and bounded inference | Explicit resource types, tool memberships and property assertions before projection. The core does not run an ontology reasoner. |
| Ontology class-target Policy rules | Grounded, ordered per-tool Policy rules. Generated rule identities and derivation origins are retained; no class target reaches the core. |
| Ontology invariants and shapes | Compile diagnostics, without adding hidden enforcement to a session. A successful shape check is not evidence of host control. |
| Ontology query authoring | Bounded read-only query/explain inspection is implemented; unsupported algebra is rejected and session authority is unchanged. |
| `--set` | Typed overrides applied after authoring expansion. Golden execution rejects overrides because the admitted frozen configuration must remain fixed. |

Export produces expanded resources. It deliberately loses comments, authoring
profiles, class definitions and import organization as executable structure;
origin comments retain useful attribution. Compiling the exported files must
return the same normalized snapshot. Export refuses a document it cannot
represent faithfully rather than silently dropping a value.

YAML omission of `default_domain` retains the single-domain authoring default. For valid IR with that field absent, YAML export writes `default_domain: null`, an authoring-only explicit absence marker. Compilation removes it before IR emission and does not derive a default, preserving headless-deny semantics. Ontology represents the same absence by omitting `plg:defaultDomain`.

Both FEPs implement `init`, `export`, `packs.list`, `packs.show`, `packs.eject`, `schema`, `fmt`, `migrate` and `explain` in addition to detection/compilation; ontology also supports bounded query inspection. Clients still negotiate the actual executable's capabilities. Migration of the current version is an empty plan; unsupported target versions are rejected. Ejection returns files for review, and the core owns writes. Ontology shipped vocabulary and structural shapes remain embedded and cannot be deactivated by project data.

The normative D2 field table supplies 272 mapping rows. Additive fields present
in the embedded core schema use D2 T2 lower-camel naming; tests must cover those
fields as well. Recursive Condition and JSON Schema values are handled by their
explicit encodings rather than an unbounded recursive vocabulary traversal.

Use the executable parity corpus and its result logs for coverage claims. A
successful seven-preset or fifteen-kind round trip alone does not establish every
field, every invalid constraint, the full catalogue, or later runtime behavior.
