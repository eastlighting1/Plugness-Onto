# Vocabulary, Inference Rules & Built-In Invariants

> Languages: **English** | [한국어](../ko/vocabulary-and-invariants.md) | [简体中文](../zh-CN/vocabulary-and-invariants.md)

`plugness-onto` ships embedded RDF/OWL vocabulary modules, SHACL structural shapes, a fixed 27-rule inference profile, and 13 optional project invariants. Everything runs offline without network access.

## 1. Embedded Vocabulary Modules (`spec/onto/vocabulary/`)

| Module File | Scope |
| --- | --- |
| `plg-core.ttl` | Core namespace (`https://plugness.dev/onto/core#`), `Project`, `Domain`, `Blueprint`, `Brief`, `Class`, `Connector`, `Extension`, `Knowledge`, `Cache` |
| `plg-policy.ttl` | `Policy`, `Rule`, match conditions (`argv`, `path`, `url`, `arg`, `all`, `any`, `not`), `Shield`, `Check`, decisions |
| `plg-capability.ttl` | Standard tool taxonomy (`Tool`, `ReadTool`, `WriteTool`, `ShellTool`, `NetworkTool`, `ConnectorTool`) and effects |
| `plg-enforcement.ttl` | Enforcement levels (`L0`–`L3`), `plg:levelBelow` ordering, Fence, `Egress`, `requires` predicates |
| `plg-ops.ttl` | Operating resources: `Budget`, `Routes`, `Operations`, `Watch`, scaling, and delegation links |

Standard host tool individuals are imported explicitly via `owl:imports <https://plugness.dev/onto/plg-tools>`, which resolves to an embedded module.

## 2. Fixed Inference Profile (`plugness-onto/rules/plugness-rules.json`)

- Contains **27 fixed deterministic rules** (`R1`–`R22b`). Projects cannot modify or disable embedded inference rules.
- Covers subclass/subproperty closure, tool-class membership propagation, enforcement-level strengthening along `plg:levelBelow`, and deterministic class-level Policy rule grounding onto each Blueprint's actual tools.
- Every derived triple records its rule ID and premise evidence, inspectable via `plugness-onto explain`.

## 3. Optional Built-In Invariants (`plugness-onto/invariants/builtin.ttl`)

Enable any invariant explicitly on `Project` with `plg:enableInvariant <IRI>` (prefix `inv: <https://plugness.dev/onto/invariant/>`). Unused invariants never execute; enabled invariants tighten compile diagnostics and never grant permissions.

| Invariant IRI | What It Checks |
| --- | --- |
| `inv:secret-no-web` | Blueprints holding secrets do not enable `web: on` |
| `inv:secret-no-network-tool` | Blueprints holding secrets do not use network-capable tools |
| `inv:no-broad-egress` | Egress rules avoid overly broad wildcard destinations |
| `inv:egress-requires-l2` | Blueprints with Egress require at least `L2` enforcement |
| `inv:blueprint-has-budget` | Every Blueprint attaches a `Budget` resource |
| `inv:blueprint-has-check` | Every Blueprint attaches an Output `Check` resource |
| `inv:no-unconditional-shell-allow` | Shell tools are not allowed unconditionally without match guards |
| `inv:shield-has-pii` | Active Shields include PII protection |
| `inv:class-turn-cap` | Agent Classes declare a bounded `max_turns` cap |
| `inv:connector-write-idempotent` | Mutating Connector tools declare idempotency configuration |
| `inv:tool-classified` | Custom tools are classified under the standard tool hierarchy |
| `inv:handle-needs-domain` | Blueprints with a fixed Handle declare an explicit Domain |
| `inv:knowledge-no-global-glob` | Knowledge source patterns avoid overly broad global globs |
