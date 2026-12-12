# D2 field corpus

The 272 `valid-*.ttl` files correspond one-to-one to D2 mapping rows.
For 270 projected rows, the adjacent expected file pins the authored field value
from independently written, schema-valid resource specifications in
`crates/onto-project/tests/field_fixtures.rs`. Connector conditional forms and
both Brief forms are separate oracles. A fixture includes its valid resource
context; its expected fragment isolates the mapped field.

Project row 05 and Blueprint row 01 are authoring directives rather than IR
fields. `shared_scenarios.rs` compiles their profiles, includes and class rules
through the actual ontology FEP and compares independent expanded fragments.

The 175 `invalid-*.ttl` fixtures each mutate a distinct D2 data-property field
in a valid context. Mutations exercise scalar/element datatype mismatch,
invalid dollar-amount lexical values and malformed JsonText. Expected diagnostic
codes are selected from the violated contract before projection is executed;
they are not captured from a compiler run. These are field-level tests of
projection plus the core schema, not standalone complete-project scenarios.

`contracts/vocab-map.json` pins 238 core-schema leaf or opaque-value mappings.
The audit fails for an unmapped leaf or an unreviewed additive vocabulary term.
Recursive Condition and JSON Schema payloads are covered at their explicit
encoding boundary. The only reviewed T2 extensions are Project approvals
`grant_ttl` and control `stop_grace`.

Run `cargo test -p onto-project` and the frontend `shared_scenarios` integration
test. To intentionally regenerate projection corpus files and the vocabulary
map after reviewing the independent oracles, set `UPDATE_ONTO_CORPUS=1` for the
onto-project tests; normal tests compare the checked-in bytes without writing.
