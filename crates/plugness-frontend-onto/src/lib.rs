//! Offline ontology frontend: bounded source loading and a read-only FEP server.
pub mod compile;
pub mod loader;
pub mod operations;
pub mod profiles;
pub mod protocol;
pub mod task_presets;

pub mod provenance;

pub mod cli;

pub mod query_cli;

pub mod authoring;
pub mod diagnostics;
pub mod turtle_format;
