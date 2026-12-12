# Ontology fuzz entry points

Executable targets and seeded corpora are in `../../fuzz`: `fuzz_turtle`, `fuzz_onto_catalog`, `fuzz_onto_sparql`, `fuzz_onto_set`. The same assertion functions back libFuzzer and the portable supervised runner. JSON-LD has no parser in this profile and therefore has no fictitious parser harness. See `../../tracking/M6-CATALOG-FUZZ.md` for observed runs and remaining hosted judgments.
