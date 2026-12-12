# Read-only ontology audit queries

`plugness-onto query --list` lists the twelve shipped questions. Use `--name`,
`--sparql`, or `--file` (exactly one). Example:

```text
plugness-onto query --name delegation-reach --format json
plugness-onto query --sparql "SELECT ?b WHERE {?b a plg:Blueprint}" --limit 100
```

CLI defaults: graph `both`, table output, 10,000 rows, five seconds. `source`
contains authored triples and loaded vocabulary/profile modules; `inferred`
contains only newly derived triples; `both` is their union. The FEP `query`
method and core `ir.query` use `source` or `inferred`, where FEP `inferred` means
CLI `both`. They return typed terms and default to 1,000 rows (maximum 10,000).

CLI accepts 16,384 query bytes, 100,000 result rows and up to 60 seconds; FEP
accepts 65,536 query bytes. The CLI supervises an isolated local worker process
so pure VALUES joins and sorting are also interrupted by the requested deadline.
The engine bounds dataset work during property-path evaluation at 1,000,000
steps; this shared budget includes matching triple scans in mixed path queries.
The FEP process is additionally bounded by the core's frontend timeout.
Only SELECT/ASK run. Updates, remote dataset clauses, GRAPH/SERVICE and
nondeterministic functions are rejected before evaluation. No network handler is
installed. Both command and FEP inspect the project through S5a, without running
S5b user invariants, so an invariant violation remains auditable.

Parameters use `--param '?bp=<https://example.org/acme#coder>'` or
`--param '?label="text"'`. They are RDF values, never interpolated query syntax.
Results with no ORDER BY are ordered by N-Triples values in variable order;
explicit ORDER BY uses that same deterministic tie-break. GROUP_CONCAT members
are sorted before aggregation. JSON/CSV/TSV/table are read-only output formats.

## Equivalent questions for YAML and the IR

The core method is `ir.query`; all examples below are JSON params for that method.
Use the same pinned `snapshot` for each query in a multi-call audit. These forms
operate on the projected IR and cannot recover ontology classes discarded by
projection. A resource inspection (`ir.get`) supplies full specs for joins or
negative membership checks that the core selection API cannot express directly.

| Named query | IR form and interpretation |
| --- | --- |
| delegation-reach | For each Blueprint, `{"snapshot":"latest","reachable":{"from":{"kind":"Blueprint","name":"lead"},"via":["delegate","links"]}}`. Filter reached nodes to Blueprint, exclude the starting node, and retain `(from,to)` pairs. |
| reach-egress | Use the same reachability call, including the starting Blueprint, then inspect each reached Blueprint for `web == "on"` or `fence.net == "egress"`. NetworkTool class evidence is not in the IR. |
| tools-without-rule | `{"snapshot":"latest","select":{"kind":"Policy"}}` locates policies. Read their ordered `rules`; compare rule tool names with each Blueprint's `tools` and Policy association. A tool absent from all its applicable rules is default-denied. Conditions still need runtime arguments to establish an actual decision. |
| shell-without-guard | Same Policy inspection, restricted to known shell tool names; report tools with no matching `ask` or `deny` rule. Class membership itself is unavailable in IR, so the caller supplies the shell-tool set. |
| write-with-web | `{"snapshot":"latest","select":{"kind":"Blueprint","where":[{"path":"web","op":"equals","value":"on"}]}}`, then intersect each Blueprint's `tools` with the caller's known mutating-tool names. |
| domain-members | `{"snapshot":"latest","select":{"kind":"Blueprint"}}`, inspect each selected Blueprint's projected `domains` and emit `(domain,Blueprint)` pairs. Ontology inheritance has already been resolved at projection. |
| secret-tools-by-role, unused-classes, secret-and-network, effects-by-role, required-levels, reach-secret | No complete IR equivalent: these need ontology classes, effects, or tool-level requirements omitted from IR. Use the ontology query surface for these questions. |

The named query files are in `queries/`. Each has an FX-ACME fixture and a
hand-authored expected-row file under `corpus/queries/<name>/`. Eleven queries
also run against source with equal results; `effects-by-role` is tested on both.
`TC-ONT-163` uses the spelling `uri` in its prose, while normative IF-FEP-34 and
OF-QRY-11 require `iri`; the implementation follows the interface contract.
