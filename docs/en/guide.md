# Ontology Frontend User Guide

> Languages: **English** | [한국어](../ko/guide.md) | [简体中文](../zh-CN/guide.md)

The ontology frontend (`plugness-frontend-onto`) reads project-local Turtle files offline without network access. The entry file is `plugness.onto.ttl` at the project root, and additional Turtle files live under `.plugness/onto/`.

## Level 0: Start from a Preset or Verified Conversion

The fastest way to begin is to scaffold a workspace from a preset, lock bundled pack hashes, and validate:

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

You can also start from any validated YAML project by running `plugness convert --to onto --out ontology-copy`. To author a minimal project by hand, declare a Domain and Project using the core namespace:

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

Resource names come from IRI local names and follow the same lowercase `Name` rules as YAML. Standard host tools resolve offline from the embedded `https://plugness.dev/onto/plg-tools` module.

## Level 1: Concrete Policy, Lists & Sets

Policy rules are evaluated in declared order, so `plg:rulesOrdered` uses a parenthesized RDF list `( ... )`. Below is a policy that blocks `curl` invocations through `Bash`:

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

RDF distinguishes ordered collections from unordered sets:

- **Ordered lists** use parenthesized RDF lists `( ... )` to preserve author order (use `( )` for an empty list).
- **Unordered sets** repeat the same predicate—for example, repeated `plg:uses` assertions on a Blueprint—and use `rdf:nil` to express an explicitly empty set.

When you author class-level rules instead of per-tool rules, bounded grounding expands them deterministically onto each Blueprint's actual tools and never grants new tools.

## Level 2: Local Imports & Invariants

Because compilation never fetches remote URLs, register team-shared local Turtle files in `.plugness/onto/catalog.xml`:

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

Catalog targets must stay inside the project root; unmapped imports, remote targets, XML entities, and DOCTYPE declarations are rejected. To add extra compile-time guardrails, enable shipped invariants explicitly on `Project` via `plg:enableInvariant` (for example, `https://plugness.dev/onto/invariant/secret-no-web`).

## Level 3: Connectors, Freeze & Conversion

Declare Connector tools with type `plg:ConnectorTool`, attach them with `plg:hasTool`, and reference them from a Blueprint with `plg:uses`. They project as `<connector>.<tool>` in canonical IR.

Freeze validated settings into an immutable golden image or convert to YAML:

```sh
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

## Next Steps

- Embedded modules, 27 inference rules, and 13 invariants: [Vocabulary, Rules & Invariants](vocabulary-and-invariants.md)
- Built-in SPARQL governance checks: [Read-Only Audit Queries](audit-queries.md)
- Cross-frontend equivalence guarantees: [Authoring Parity & IR Effects](parity.md)
