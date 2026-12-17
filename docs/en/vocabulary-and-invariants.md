# Vocabulary, Inference Rules & Built-In Invariants

> Languages: **English** | [한국어](../ko/vocabulary-and-invariants.md) | [简体中文](../zh-CN/vocabulary-and-invariants.md)

`plugness-onto` ships embedded RDF/OWL vocabulary modules, SHACL structural shapes, a fixed 27-rule inference profile, and 13 optional project invariants. Everything runs offline without network access.

```mermaid
flowchart LR
  V["Embedded Vocabulary & Turtle"] --> S["SHACL Shapes"]
  S --> I["Bounded Inference (27 Rules)"]
  I --> G["Class Grounding & Invariants"]
  G --> IR["Canonical IR"]
  I --> Q["SPARQL Audit"]
```

## 1. Embedded Vocabulary Modules (`spec/onto/vocabulary/`)

The ontology vocabulary is organized into five embedded modules so every Plugness resource kind has a clean, modular RDF model. `plg-core.ttl` defines the core namespace (`https://plugness.dev/onto/core#`) along with foundational resources including `Project`, `Domain`, `Blueprint`, `Brief`, `Class`, `Connector`, `Extension`, `Knowledge`, and `Cache`. `plg-policy.ttl` models `Policy`, `Rule`, match conditions (`argv`, `path`, `url`, `arg`, `all`, `any`, `not`), `Shield`, `Check`, and enforcement decisions.

Capability and enforcement semantics live in two dedicated modules: `plg-capability.ttl` provides the standard tool taxonomy (`Tool`, `ReadTool`, `WriteTool`, `ShellTool`, `NetworkTool`, `ConnectorTool`) and effect classifications, while `plg-enforcement.ttl` defines enforcement levels (`L0`–`L3`), the `plg:levelBelow` ordering, Fence properties, `Egress`, and `requires` predicates. Finally, `plg-ops.ttl` covers operating resources—`Budget`, `Routes`, `Operations`, `Watch`, scaling, and delegation links. Standard host tool individuals are imported explicitly via `owl:imports <https://plugness.dev/onto/plg-tools>`, which resolves offline to an embedded module.

## 2. Fixed Inference Profile (`plugness-onto/rules/plugness-rules.json`)

The inference engine executes **27 fixed deterministic rules** (`R1`–`R22b`) that projects cannot modify or disable. These rules compute subclass and subproperty closures, propagate tool-class memberships, strengthen enforcement requirements monotonically along `plg:levelBelow`, and ground class-level Policy rules deterministically onto each Blueprint's actual tools. Every derived triple retains its rule ID and premise evidence, which you can inspect at any time with `plugness-onto explain`.

## 3. Optional Built-In Invariants (`plugness-onto/invariants/builtin.ttl`)

Project teams can opt into 13 built-in invariants by enabling them explicitly on `Project` via `plg:enableInvariant <IRI>` (using the prefix `inv: <https://plugness.dev/onto/invariant/>`). Unused invariants never execute; enabled invariants tighten compile-time diagnostics and never grant permissions.

For **secrets and network isolation**, `inv:secret-no-web` ensures Blueprints holding secrets do not enable `web: on`, `inv:secret-no-network-tool` prevents those Blueprints from using network-capable tools, `inv:no-broad-egress` rejects overly broad wildcard Egress destinations, and `inv:egress-requires-l2` requires Blueprints with Egress to demand at least `L2` enforcement.

For **Blueprint governance and execution guardrails**, `inv:blueprint-has-budget` and `inv:blueprint-has-check` verify that every Blueprint attaches a `Budget` and an Output `Check`, `inv:no-unconditional-shell-allow` blocks shell rules that allow commands without match guards, `inv:shield-has-pii` confirms active Shields include PII protection, and `inv:class-turn-cap` enforces a bounded `max_turns` cap on every Agent Class.

For **structural and tool hygiene**, `inv:connector-write-idempotent` checks that mutating Connector tools declare idempotency configuration, `inv:tool-classified` ensures custom tools are placed under the standard tool hierarchy, `inv:handle-needs-domain` requires Blueprints with a fixed Handle to declare an explicit Domain, and `inv:knowledge-no-global-glob` catches overly broad global glob patterns in Knowledge sources.
