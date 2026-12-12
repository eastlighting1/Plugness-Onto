# Plugness ontology frontend

This frontend implements the ontology FEP executable and its pure graph,
inference, projection, shape and grounding crates (`onto-*`, `plugness-frontend-onto`
in [`crates/`](../crates/), built by the root Cargo workspace). It reads project-local Turtle
and local import catalogs, expands embedded profiles, and produces the shared IR.
Remote fetching is not part of compilation.

Build with `cargo build --locked --offline -p plugness-frontend-onto`.
For the complete bundle and verification commands see [M3 CI](../ci/M3.md).

Start with the [user guide](../docs/user/ontology.md). The [parity notes](docs/parity.md)
describe notation differences, export guarantees and current optional FEP methods.
Completion evidence and remaining external verdicts are kept in the
[current closure ledger](../tracking/WBS-CLOSURE.md).

The authoring tool and query methods are implemented. Shipped vocabulary (five modules), structural shape data and audit/invariant data are versioned under [`spec/onto/vocabulary/`](../spec/onto/vocabulary/) and [`spec/onto/shapes/`](../spec/onto/shapes/); scenarios are in [`conformance/onto/`](../conformance/onto/). Source edits after the last recorded run remain unverified; see tracking/WBS-SOURCE-ONLY-FRONTENDS-DOCS.md.
