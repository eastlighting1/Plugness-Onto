# Ontology Frontend User Guide

> Languages: **English** | [한국어](docs/ko/guide.md) | [简体中文](docs/zh-CN/guide.md)

The ontology frontend runs as the `plugness-frontend-onto` FEP executable alongside the `plugness` core, the YAML frontend, and a hash-verified `frontends.lock`. It reads project-local Turtle files offline without network access. The entry file is `plugness.onto.ttl`, and additional Turtle files live under `.plugness/onto/`.

## Level 0: Start from a Preset or Verified Conversion

Initialize a workspace from a preset, lock bundled pack hashes, and validate:

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

The ontology presets mirror the reusable packs shipped with `plugness-iac`. You can also start from any validated YAML project by running `plugness convert --to onto --out ontology-copy`, which compiles the converted output to verify round-trip equivalence and gives you a field-by-field reference.

To author a minimal project by hand, declare a Domain and Project using the core namespace:

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/project#> .

ex:default a plg:Domain .
ex:demo a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:hasDomain ex:default ;
    plg:use ( <plugness:pack/starter@1> ) .
```

Resource names come from IRI local names and follow the same lowercase `Name` rules as YAML. IRIs such as `example.org` identify RDF nodes and are never fetched over the network. Standard host tools are imported explicitly from `https://plugness.dev/onto/plg-tools`, which resolves to the embedded module.

## Level 1: Express a Concrete Policy

Policy rules are evaluated in order, so `plg:rulesOrdered` takes an RDF list `( ... )`. Below is a policy that blocks `curl` through `Bash`:

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/project#> .

ex:no-curl a plg:Policy ; plg:rulesOrdered ( ex:block-curl ) .
ex:block-curl a plg:Rule ;
    plg:ruleId "block-curl" ;
    plg:appliesTo plg:Bash ;
    plg:match [ plg:argv ( "curl" "**" ) ] ;
    plg:decide plg:Deny ;
    plg:reason "Network access is not part of this task." .
```

Add the Policy IRI to the Blueprint's ordered `plg:policies` list while keeping existing pack policies. RDF separates ordered lists from unordered sets:

- **Ordered lists** use parenthesized RDF lists `( ... )`, preserving author order (use `( )` for an empty list).
- **Unordered sets** repeat the same predicate—for example, repeated `plg:uses` assertions on a Blueprint—and use `rdf:nil` to express an explicitly empty set.

Unordered class rules expand deterministically over the Blueprint's actual tools—ordered by priority, strictness, specificity, rule IRI, and tool name—and never grant new tools. Unknown or unsupported authority constructs fail validation instead of turning into guessed permissions.

```sh
plugness validate
plugness freeze
```

Diagnostics report the source location and RDF subject when available, and generated rules record their inference and grounding premises. The core still owns defaults, resource schemas, limits, semantic validation, and final authority.

## Level 2: Operating Resources, Local Imports & Invariants

`Egress`, `Budget`, `Routes`, `Operations`, and `Watch` map to the same IR fields and references as their YAML counterparts. Inspect a verified expanded export or the embedded vocabulary modules under `spec/onto/vocabulary/` (summarized in [Vocabulary, Rules & Invariants](docs/en/vocabulary-and-invariants.md)) for exact predicates.

Because compilation never fetches remote URLs, map team-shared local Turtle files in `.plugness/onto/catalog.xml`:

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

Catalog targets are relative to the catalog file and must stay inside the project root. `owl:imports <https://example.org/team>` resolves through this mapping; unmapped imports, remote targets, XML entities, and DOCTYPE declarations are rejected. The frontend hashes every source, catalog, and pack input, while `plugness pack lock` manages lock updates.

To add extra compile-time guardrails, enable shipped invariants explicitly on `Project` via `plg:enableInvariant <https://plugness.dev/onto/invariant/<name>>`. Unused invariants never execute, and enabled invariants tighten compile-time checks without relaxing SHACL shapes, granting tools, or overriding core enforcement. For read-only graph inspection, see [Read-Only Audit Queries](docs/en/audit-queries.md).

## Level 3: Connectors & Implementation Extensions

Declare Connector tools as named RDF nodes typed `plg:ConnectorTool`, attach them with `plg:hasTool`, and reference them from a Blueprint with `plg:uses`. They project as `<connector>.<tool>` in IR and follow the same core schema and `secret://` credential reference rules as YAML. Extensions and backend services still require core admission and runtime availability; ontology declarations describe configuration rather than executable hooks.

The default security posture remains deny/web-off, with writes scoped to the Workcell when the chosen preset permits them. Adding class facts or inference rules never raises host capabilities: required but unavailable enforcement fails validation, and `doctor --probe` distinguishes declared settings from measured host capabilities.

## Portable Images & Conversion

Freeze validated settings into an immutable golden image or convert to YAML:

```sh
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

A golden image embeds the resolved IR together with the exact profile bytes matching the recorded pack hashes. `golden verify` exits `0` when resources match and `10` on source drift. Conversion runs through canonical IR and the destination exporter, writes expanded concrete resources, and recompiles the result before reporting `roundtrip_verified` (see [Authoring Parity & IR Effects](docs/en/parity.md)).
