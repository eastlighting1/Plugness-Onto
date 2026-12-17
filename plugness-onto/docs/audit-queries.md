# Read-Only Ontology Audit Queries

`plugness-onto query --list` lists the twelve shipped audit questions. Supply exactly one of `--name`, `--sparql`, or `--file`:

```sh
plugness-onto query --name delegation-reach --format json
plugness-onto query --sparql "SELECT ?b WHERE {?b a plg:Blueprint}" --limit 100
```

## Graphs, Limits & Safety

By default, the CLI queries the `both` graph, formats results as a table, caps output at 10,000 rows, and enforces a 5-second timeout. `source` contains authored triples plus loaded vocabulary and profile modules; `inferred` contains only newly derived triples; `both` is their union. The FEP `query` method and core `ir.query` accept `source` or `inferred` (where FEP `inferred` corresponds to CLI `both`), returning typed terms with a default of 1,000 rows (maximum 10,000).

The CLI accepts up to 16,384 query bytes, 100,000 result rows, and a 60-second deadline; FEP accepts up to 65,536 query bytes. To make sure even pure `VALUES` joins and sorting respect the deadline, the CLI supervises an isolated local worker process. Property-path evaluation is bounded at 1,000,000 steps across the dataset (including matching triple scans in mixed path queries), and the FEP process is additionally bounded by the core's frontend timeout.

Only `SELECT` and `ASK` queries run. Updates, remote dataset clauses, `GRAPH`/`SERVICE`, and nondeterministic functions are rejected before evaluation, and no network handler is installed. Both the CLI and FEP inspect the project through stage S5a (after SHACL shape checks, before S5b user invariants), so a graph that violates an enabled invariant remains auditable.

Pass typed RDF parameters with `--param '?bp=<https://example.org/acme#coder>'` or `--param '?label="text"'`; values are bound as RDF terms rather than interpolated into query syntax. Queries without an `ORDER BY` clause are ordered deterministically by N-Triples values in variable order, and explicit `ORDER BY` uses the same tie-break. `GROUP_CONCAT` members are sorted before aggregation. JSON, CSV, TSV, and table outputs are all read-only.

## Equivalent Questions for YAML and the IR

The core `ir.query` method operates on projected IR—every example below shows JSON params for that method. Pin the same `snapshot` across calls in a multi-query audit. Because projection drops ontology classes, `ir.query` cannot recover them; pair it with `ir.get` when you need full resource specs for joins or negative membership checks that the selection API cannot express directly.

| Named Query | IR Form and Interpretation |
| --- | --- |
| `delegation-reach` | For each Blueprint, `{"snapshot":"latest","reachable":{"from":{"kind":"Blueprint","name":"lead"},"via":["delegate","links"]}}`. Filter reached nodes to Blueprint, exclude the starting node, and retain `(from, to)` pairs. |
| `reach-egress` | Run the same reachability call (including the starting Blueprint), then check each reached Blueprint for `web == "on"` or `fence.net == "egress"`. `NetworkTool` class evidence is not in the IR. |
| `tools-without-rule` | `{"snapshot":"latest","select":{"kind":"Policy"}}` locates policies. Compare their ordered `rules` tool names against each Blueprint's `tools` and Policy association; a tool absent from all applicable rules is default-denied. Conditions still require runtime arguments to determine an actual decision. |
| `shell-without-guard` | Same Policy inspection restricted to known shell tool names; report tools with no matching `ask` or `deny` rule. Because class membership is unavailable in IR, the caller supplies the shell-tool set. |
| `write-with-web` | `{"snapshot":"latest","select":{"kind":"Blueprint","where":[{"path":"web","op":"equals","value":"on"}]}}`, then intersect each Blueprint's `tools` with the caller's known mutating-tool names. |
| `domain-members` | `{"snapshot":"latest","select":{"kind":"Blueprint"}}`, inspect each Blueprint's projected `domains`, and emit `(domain, Blueprint)` pairs. Ontology inheritance is already resolved at projection. |
| `secret-tools-by-role`, `unused-classes`, `secret-and-network`, `effects-by-role`, `required-levels`, `reach-secret` | No complete IR equivalent: these require ontology classes, effects, or tool-level requirements omitted from IR. Use the ontology query surface instead. |

Named query files live in `queries/`, with FX-ACME fixtures and expected-row files under `corpus/queries/<name>/`. Eleven queries also run against `source` with equal results; `effects-by-role` is tested on both. Where `TC-ONT-163` prose writes `uri`, normative `IF-FEP-34` and `OF-QRY-11` require `iri`, and the implementation follows the interface contract.
