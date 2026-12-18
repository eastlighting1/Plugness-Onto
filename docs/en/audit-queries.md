# Read-Only Ontology Audit Queries

> Languages: **English** | [한국어](../ko/audit-queries.md) | [简体中文](../zh-CN/audit-queries.md)

`plugness-onto query --list` lists the twelve shipped audit questions. Supply exactly one of `--name`, `--sparql`, or `--file`:

```sh
plugness-onto query --name delegation-reach --format json
plugness-onto query --sparql "SELECT ?b WHERE {?b a plg:Blueprint}" --limit 100
```

Python and npm packages do not put `plugness-onto` on `PATH`, so `uv run plugness-onto` and `npx plugness-onto` do not find it. Use the [Windows ZIP](https://github.com/eastlighting1/Plugness/releases), or call the file that the package installed: `.venv\Lib\site-packages\plugness\bin\plugness-onto.exe` (Python) or `node_modules\plugness-onto\bin\plugness-onto.exe` (npm).

## Graphs, Limits & Safety

Audit queries inspect your project graph without modifying configuration or opening network connections:

- **Target graphs**
  - `source`: authored triples plus loaded vocabulary and profile modules.
  - `inferred`: only newly derived triples from the inference engine.
  - `both` (CLI default): union of `source` and `inferred`.
  - FEP `query` and `ir.query` accept `source` or `inferred` (where FEP `inferred` corresponds to CLI `both`), returning typed RDF terms with a default of 1,000 rows and a maximum of 10,000 rows.
- **Resource bounds**
  - CLI defaults: tabular output, 10,000-row cap, and a 5-second timeout; hard maximums allow 16,384 query bytes, 100,000 result rows, and a 60-second supervised worker deadline.
  - FEP limits: up to 65,536 query bytes; property-path evaluation is bounded at 1,000,000 steps.
- **Read-only enforcement and execution order**
  - Only `SELECT` and `ASK` queries are permitted; updates, remote datasets, `GRAPH`/`SERVICE`, and nondeterministic functions are rejected before evaluation, and no network handler is installed.
  - Queries run immediately after SHACL shape checks and before user invariants, so a graph violating an enabled invariant remains inspectable.

Supply typed RDF parameters with `--param` rather than string interpolation:

```sh
plugness-onto query --name delegation-reach --param '?from=<https://example.org/pack#lead>'
plugness-onto query --sparql 'SELECT ?rule ?id WHERE { ?rule plg:ruleId ?id }' --param '?id="block-curl"'
```

The variable name must be one that the query selects (`?from` and `?to` in `delegation-reach`). Pass a resource as `<IRI>` and a literal in double quotes.

Results are deterministically ordered with N-Triples tie-breaks, and `GROUP_CONCAT` members are sorted before aggregation.

## Equivalent Questions for YAML & Canonical IR

The core `ir.query` method operates on projected IR using a pinned `snapshot` (paired with `ir.get` when full resource specs are needed). Because ontology classes are not carried into IR, some audit questions have no complete IR-only equivalent:

| Named Query | IR Form and Interpretation |
| --- | --- |
| `delegation-reach` | `{"snapshot":"latest","reachable":{"from":{"kind":"Blueprint","name":"lead"},"via":["delegate","links"]}}`, filtered to reached Blueprints (excluding start). |
| `reach-egress` | Same reachability call (including start), inspecting each Blueprint for `web == "on"` or `fence.net == "egress"`. (`NetworkTool` class evidence is not in IR.) |
| `tools-without-rule` | `{"snapshot":"latest","select":{"kind":"Policy"}}` and compare rule tool names against each Blueprint's `tools`. Absent tools are default-denied. |
| `shell-without-guard` | Same Policy inspection restricted to the caller's known shell-tool set; report tools with no `ask` or `deny` rule. |
| `write-with-web` | `{"snapshot":"latest","select":{"kind":"Blueprint","where":[{"path":"web","op":"equals","value":"on"}]}}`, intersected with the caller's known mutating tools. |
| `domain-members` | `{"snapshot":"latest","select":{"kind":"Blueprint"}}`, reading each Blueprint's projected `domains`. |
| `secret-tools-by-role`, `unused-classes`, `secret-and-network`, `effects-by-role`, `required-levels`, `reach-secret` | No complete IR equivalent: these require ontology classes, effect taxonomy, or tool-level requirements omitted from IR. Use the ontology query surface instead. |

Named query files live in `plugness-onto/queries/` with expected fixtures under `plugness-onto/corpus/queries/<name>/`.
