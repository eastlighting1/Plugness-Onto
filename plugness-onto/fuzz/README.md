# Ontology Fuzz Entry Points

The executable fuzz targets and seeded corpora (`fuzz_turtle`, `fuzz_onto_catalog`, `fuzz_onto_sparql`, `fuzz_onto_set`) are hosted in the core `Plugness` repository under `fuzz/`. The same assertion functions back both libFuzzer and the portable supervised runner. JSON-LD has no parser in this profile and therefore has no parser harness. For recorded campaign runs and judgments, see `tracking/M6-CATALOG-FUZZ.md` in the `Plugness` core repository.
