# Vocabulary, Inference Rules & Built-In Invariants

> Languages: **English** | [한국어](../ko/vocabulary-and-invariants.md) | [简体中文](../zh-CN/vocabulary-and-invariants.md)

`plugness-onto` ships 5 embedded RDF/OWL vocabulary modules, SHACL structural shapes, a fixed 27-rule inference profile, and 13 optional project invariants. Everything runs offline without network access.

```mermaid
flowchart LR
  V["Embedded Vocabulary & Turtle"] --> S["SHACL Shapes"]
  S --> I["Bounded Inference (27 Rules)"]
  I --> G["Class Grounding & Invariants"]
  G --> IR["Canonical IR"]
  I --> Q["SPARQL Audit"]
```

## 1. Embedded Vocabulary Modules (`spec/onto/vocabulary/`)

The ontology vocabulary is split into five embedded modules covering all Plugness resource kinds, plus an embedded host-tool module:

- **Core and policy**
  - `plg-core.ttl`: core namespace (`https://plugness.dev/onto/core#`) and foundational resources (`Project`, `Domain`, `Blueprint`, `Brief`, `Class`, `Connector`, `Extension`, `Knowledge`, `Cache`).
  - `plg-policy.ttl`: `Policy`, `Rule`, match conditions (`argv`, `path`, `url`, `arg`, `all`, `any`, `not`), `Shield`, `Check`, and decisions.
- **Capabilities and enforcement**
  - `plg-capability.ttl`: standard tool taxonomy (`Tool`, `ReadTool`, `WriteTool`, `ShellTool`, `NetworkTool`, `ConnectorTool`) and effect classifications.
  - `plg-enforcement.ttl`: enforcement levels (`L0`–`L3`), `plg:levelBelow` ordering, Fence properties, `Egress`, and `requires` predicates.
- **Operations and standard host tools**
  - `plg-ops.ttl`: operating resources (`Budget`, `Routes`, `Operations`, `Watch`), scaling, and delegation links.
  - `https://plugness.dev/onto/plg-tools`: embedded standard host tool individuals imported explicitly via `owl:imports`.

## 2. Fixed Inference Profile (`plugness-onto/rules/plugness-rules.json`)

The inference engine executes **27 fixed deterministic rules** (`R1`–`R22b`) that projects cannot modify or disable. These rules compute subclass and subproperty closures, propagate tool-class memberships, strengthen enforcement requirements monotonically along `plg:levelBelow`, and ground class-level Policy rules deterministically onto each Blueprint's actual tools.

Every derived triple retains its rule ID and premise evidence, which you can inspect at any time with `plugness-onto explain`.

## 3. Optional Built-In Invariants (`plugness-onto/invariants/builtin.ttl`)

Enable any of the 13 built-in invariants explicitly on `Project` via `plg:enableInvariant <IRI>` (using prefix `inv: <https://plugness.dev/onto/invariant/>`). Unused invariants never execute; enabled invariants tighten compile-time diagnostics and never grant permissions.

- **Secrets and network isolation**
  - `inv:secret-no-web`: blocks `web: on` on Blueprints that hold secrets.
  - `inv:secret-no-network-tool`: prevents secret-holding Blueprints from using network-capable tools.
  - `inv:no-broad-egress`: rejects overly broad wildcard Egress destinations.
  - `inv:egress-requires-l2`: requires Blueprints with Egress to demand at least `L2` enforcement.
- **Blueprint governance and execution guardrails**
  - `inv:blueprint-has-budget`: requires every Blueprint to attach a `Budget`.
  - `inv:blueprint-has-check`: requires every Blueprint to attach an Output `Check`.
  - `inv:no-unconditional-shell-allow`: blocks shell rules that allow commands without match guards.
  - `inv:shield-has-pii`: confirms active Shields include PII protection.
  - `inv:class-turn-cap`: enforces a bounded `max_turns` cap on every Agent Class.
- **Structural and tool hygiene**
  - `inv:connector-write-idempotent`: checks that mutating Connector tools declare idempotency configuration.
  - `inv:tool-classified`: requires custom tools to be placed under the standard tool hierarchy.
  - `inv:handle-needs-domain`: requires Blueprints with a fixed Handle to declare an explicit Domain.
  - `inv:knowledge-no-global-glob`: catches overly broad global glob patterns in Knowledge sources.
