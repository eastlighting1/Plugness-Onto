# Ontology frontend user guide

> Languages: **English** ([docs/en/guide.md](docs/en/guide.md)) | [한국어](docs/ko/guide.md) | [简体中文](docs/zh-CN/guide.md)

The ontology frontend is the actual `plugness-frontend-onto` FEP executable. Bundle it with the core, YAML frontend and a hash-verified `frontends.lock`. It reads Turtle locally; it does not fetch ontology documents from the network. The entry is `plugness.onto.ttl`; additional Turtle files live under `.plugness/onto/`.

## Level 0 — start from a preset or a verified conversion

```powershell
plugness init --frontend onto --preset code-worker
plugness pack lock
plugness validate
```

The ontology presets correspond to the same six reusable packs as YAML. Alternatively, in a validated YAML project run `plugness convert --to onto --out ontology-copy`; the core invokes the real ontology compiler to verify the result. This expanded form is also a useful field-by-field example.

A small resource declaration uses the core namespace:

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/project#> .
ex:default a plg:Domain .
ex:demo a plg:Project ; plg:hasDomain ex:default .
```

Resource names come from IRI local names and follow the same lowercase `Name` rules as YAML. `example.org` here identifies nodes; it is not fetched. Standard host tools are imported explicitly from `https://plugness.dev/onto/plg-tools`, which resolves to the embedded module.

## Level 1 — express a concrete Policy

```turtle
@prefix plg: <https://plugness.dev/onto/core#> .
@prefix ex: <https://example.org/project#> .
ex:no-curl a plg:Policy ; plg:rulesOrdered (ex:block-curl) .
ex:block-curl a plg:Rule ;
  plg:ruleId "block-curl" ;
  plg:appliesTo plg:Bash ;
  plg:match [ plg:argv ("curl" "**") ] ;
  plg:decide plg:Deny ;
  plg:reason "Network access is not part of this task." .
```

Import the standard tool module and add the Policy IRI to the Blueprint's ordered `plg:policies` list, preserving its existing pack policies. An RDF list preserves author order. Unordered class rules are expanded over the Blueprint's actual tools and ordered by priority, strictness, specificity, rule IRI and tool name. A class rule does not grant new tools. Unknown or unsupported authority constructs fail rather than becoming guessed permissions.

```powershell
plugness validate
plugness freeze
```

Diagnostics identify the source location and RDF subject when available. A generated rule records its inference/grounding premises. The core still owns defaults, resource schemas, limits, semantic validation and final authority.

## Level 2 — operating resources and local imports

Egress, Budget, Routes, Operations and Watch use the same IR fields and references as their YAML counterparts. Use a verified expanded export or the vocabulary mapping in `docs/design/SRS-Annexes/D2-ontology-frontend-specification.md` to choose exact predicates. Ordered collections use RDF lists; sets use repeated predicates. In particular, Blueprint tools use repeated `plg:uses`, not an RDF list.

Local imported ontologies are registered in `.plugness/onto/catalog.xml`:

```xml
<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
  <uri name="https://example.org/team" uri="team.ttl"/>
</catalog>
```

The target is relative to the catalog and must stay in the project. `owl:imports <https://example.org/team>` resolves through this mapping. Unmapped imports, remote file targets, entities and DOCTYPE declarations are rejected. The frontend records every source/catalog/pack input hash. Pack lock changes are performed by `plugness pack lock`.

An enabled invariant can tighten a configuration check. It cannot relax a built-in shape, grant a tool or override core enforcement. Shipped invariant IRIs use `https://plugness.dev/onto/invariant/<name>` and are enabled through Project `plg:enableInvariant`; an unused invariant does not execute. Query/report facilities have separate milestone acceptance and are not authority checks.

## Level 3 — connectors and implementation extensions

Connector tools are named RDF nodes typed `plg:ConnectorTool`, attached with `plg:hasTool`. A Blueprint references the same node through `plg:uses`. Their projected names are `<connector>.<tool>`, with configuration and credential references governed by the same core schema as YAML. Extensions and backend services require actual core admission and runtime availability; ontology declarations are configuration, not executable hooks.

The default security posture stays deny/web-off, with writes restricted to the Workcell where the selected preset permits them. Adding class facts or inference rules does not raise host capabilities. Required unavailable enforcement is rejected, and doctor/probe results distinguish declared and measured capabilities.

## Portable images and conversion

```powershell
plugness freeze
plugness golden verify sha256:<golden-id>
plugness convert --to yaml --out yaml-copy
```

The golden image includes resolved IR and the exact embedded profile bytes corresponding to the pack hashes. Verification returns `0` for equal resources and `10` for source drift. Conversion goes through IR and the destination exporter, writes expanded concrete resources, then recompiles the result. `roundtrip_verified` is the completion signal; exported text alone is not parity evidence. The Windows integration runner `tools/product-tests/m3-product-parity.ps1` exercises both genuine products, image verification and source-drift detection with captured command results.
