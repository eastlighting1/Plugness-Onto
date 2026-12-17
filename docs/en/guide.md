# Ontology Frontend User Guide

> Languages: **English** | [한국어](../ko/guide.md) | [简体中文](../zh-CN/guide.md)

The ontology frontend (`plugness-frontend-onto`) reads project-local Turtle files offline without network access. The entry file is `plugness.onto.ttl`, and additional Turtle files live under `.plugness/onto/`.

## Level 0: Start from a Preset or Verified Conversion

```sh
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

You can also convert any validated YAML project with `plugness convert --to onto --out ontology-copy`.

Minimal declaration:

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix owl: <http://www.w3.org/2002/07/owl#> .
@prefix ex: <https://example.org/project#> .

ex:default a plg:Domain .
ex:demo a plg:Project ;
    owl:imports <https://plugness.dev/onto/plg-tools> ;
    plg:hasDomain ex:default .
```

Resource names come from IRI local names and follow lowercase `Name` rules. Standard host tools resolve from the embedded `https://plugness.dev/onto/plg-tools` module.

## Level 1: Concrete Policy & Ordered Lists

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

Ordered collections such as Policy rule lists use RDF lists `( ... )`, whereas unordered sets use repeated predicates (for example, repeated `plg:uses` assertions on a Blueprint). When you author class-level rules, bounded grounding expands them deterministically onto the Blueprint's actual tools and never grants new tools.

## Level 2: Local Imports & Invariants

Register local Turtle imports in `.plugness/onto/catalog.xml`:

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

Catalog targets must stay inside the project root; unmapped imports, remote targets, XML entities, and DOCTYPE declarations are rejected. Enable shipped invariants explicitly on `Project` via `plg:enableInvariant` (for example, `https://plugness.dev/onto/invariant/secret-no-web`).

## Level 3: Connectors, Freeze & Conversion

Connector tools are typed `plg:ConnectorTool`, attached via `plg:hasTool`, referenced via `plg:uses`, and projected as `<connector>.<tool>` in IR.

```sh
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

See also: [Read-Only Audit Queries](audit-queries.md) · [Authoring Parity & IR Effects](parity.md).
