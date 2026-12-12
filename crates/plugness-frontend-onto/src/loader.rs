//! Root-contained ontology loading. Imports resolve only through a local catalog.
use onto_graph::{Error, Graph, OWL, PLG, Term};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub struct Loaded {
    pub graph: Graph,
    pub inputs: BTreeMap<String, String>,
    pub warnings: Vec<Error>,
}
fn err(code: &'static str, message: &str) -> Error {
    Error::new(code, message, 0, 0)
}
fn load_error(e: iac_loader::LoadError) -> Error {
    err(e.code, &e.message)
}
fn normalize_catalog(path: &str) -> Result<String, Error> {
    if path.contains(':') || path.starts_with('/') || path.contains('\\') || path.contains('\0') {
        return Err(err(
            "PLG-1401",
            "catalog target must be local relative path",
        ));
    }
    let mut parts = vec![".plugness", "onto"];
    for part in path.split('/') {
        match part {
            "." | "" => (),
            ".." => {
                if parts.pop().is_none() {
                    return Err(err("PLG-1002", "catalog path escapes root"));
                }
            }
            p => parts.push(p),
        }
    }
    let path = parts.join("/");
    iac_loader::secure::validate_path(&path).map_err(load_error)
}
/// Deliberately bounded XML catalog subset; no DTD, entity expansion or external IO.
pub fn catalog(bytes: &[u8]) -> Result<BTreeMap<String, String>, Error> {
    if bytes.len() > 65536 {
        return Err(err("PLG-2102", "catalog byte limit"));
    }
    let mut text = std::str::from_utf8(bytes)
        .map_err(|_| err("PLG-2102", "catalog UTF-8"))?
        .trim_start_matches('\u{feff}')
        .trim();
    if text.starts_with("<?xml ") {
        let end = text
            .find("?>")
            .ok_or_else(|| err("PLG-2102", "catalog XML declaration"))?;
        text = text[end + 2..].trim();
    }
    let root = "<catalog xmlns=\"urn:oasis:names:tc:entity:xmlns:xml:catalog\">";
    text = text
        .strip_prefix(root)
        .and_then(|s| s.strip_suffix("</catalog>"))
        .ok_or_else(|| err("PLG-2102", "catalog namespace or root"))?;
    let mut entries = BTreeMap::new();
    while !text.trim().is_empty() {
        text = text.trim_start();
        if let Some(comment) = text.strip_prefix("<!--") {
            let end = comment
                .find("-->")
                .ok_or_else(|| err("PLG-2102", "catalog comment"))?;
            text = &comment[end + 3..];
            continue;
        }
        let body = text
            .strip_prefix("<uri ")
            .ok_or_else(|| err("PLG-2102", "catalog child must be uri"))?;
        let end = body
            .find("/>")
            .ok_or_else(|| err("PLG-2102", "catalog uri must close"))?;
        let mut attributes = &body[..end];
        let mut attrs = BTreeMap::new();
        while !attributes.trim().is_empty() {
            attributes = attributes.trim_start();
            let equal = attributes
                .find('=')
                .ok_or_else(|| err("PLG-2102", "catalog attribute"))?;
            let key = attributes[..equal].trim();
            let rest = attributes[equal + 1..].trim_start();
            let quote = rest
                .chars()
                .next()
                .filter(|c| *c == '\'' || *c == '"')
                .ok_or_else(|| err("PLG-2102", "catalog quote"))?;
            let rest = &rest[1..];
            let close = rest
                .find(quote)
                .ok_or_else(|| err("PLG-2102", "catalog quote"))?;
            let value = &rest[..close];
            if value.contains(['&', '<', '>'])
                || !matches!(key, "name" | "uri")
                || attrs.insert(key, value).is_some()
            {
                return Err(err("PLG-2102", "catalog attribute or entity"));
            }
            attributes = &rest[close + 1..];
        }
        let name = *attrs
            .get("name")
            .ok_or_else(|| err("PLG-2102", "catalog name"))?;
        let path = *attrs
            .get("uri")
            .ok_or_else(|| err("PLG-2102", "catalog uri"))?;
        if !name.contains(':')
            || name.starts_with("https://plugness.dev/onto/")
            || name.starts_with("plugness:")
        {
            return Err(err("PLG-1402", "catalog IRI invalid or reserved"));
        }
        if entries
            .insert(name.to_owned(), normalize_catalog(path)?)
            .is_some()
        {
            return Err(err("PLG-2102", "catalog duplicate IRI"));
        }
        if entries.len() > 1024 {
            return Err(err("PLG-2102", "catalog entry limit"));
        }
        text = &body[end + 2..];
    }
    Ok(entries)
}
struct Loader {
    context: iac_loader::Context,
    graph: Graph,
    inputs: BTreeMap<String, String>,
    catalog: BTreeMap<String, String>,
    seen: BTreeSet<String>,
    active: BTreeSet<String>,
}
impl Loader {
    fn bytes(&mut self, path: &str) -> Result<Vec<u8>, Error> {
        let bytes = self.context.read(path, 4_194_304).map_err(load_error)?;
        self.inputs
            .insert(path.into(), format!("{:x}", Sha256::digest(&bytes)));
        Ok(bytes)
    }
    fn file(&mut self, path: &str, depth: usize) -> Result<(), Error> {
        if self.active.contains(path) {
            return Err(err("PLG-1003", "ontology import/include cycle"));
        }
        if self.seen.contains(path) {
            return Ok(());
        }
        if depth > 8 {
            return Err(err("PLG-2006", "ontology import depth"));
        }
        if self.seen.len() >= 256 {
            return Err(err("PLG-2006", "ontology file limit"));
        }
        self.seen.insert(path.into());
        self.active.insert(path.into());
        let bytes = self.bytes(path)?;
        let parsed = onto_graph::parse(
            &bytes,
            path,
            &format!("https://plugness.local/project/{path}"),
        )?;
        let mut children = BTreeSet::new();
        for triple in &parsed.triples {
            if triple.predicate == format!("{OWL}imports") {
                let iri = triple
                    .object
                    .as_iri()
                    .ok_or_else(|| err("PLG-1402", "import must be IRI"))?;
                if let Some(module) = iri.strip_prefix("https://plugness.dev/onto/") {
                    if [
                        "plg-core",
                        "plg-capability",
                        "plg-policy",
                        "plg-enforcement",
                        "plg-ops",
                        "plg-tools",
                    ]
                    .contains(&module)
                    {
                        continue;
                    }
                }
                children.insert(
                    self.catalog
                        .get(iri)
                        .ok_or_else(|| err("PLG-1402", "import absent from local catalog"))?
                        .clone(),
                );
            }
            if triple.predicate == format!("{PLG}include") {
                let Term::Literal {
                    value,
                    language: None,
                    ..
                } = &triple.object
                else {
                    return Err(err("PLG-3106", "include must be string"));
                };
                children.insert(iac_loader::secure::validate_path(value).map_err(load_error)?);
            }
        }
        self.graph.merge(parsed);
        for child in children {
            self.file(&child, depth + 1)?;
        }
        self.active.remove(path);
        Ok(())
    }
    fn instructions(&mut self) -> Result<(), Error> {
        let triples: Vec<_> = self
            .graph
            .triples
            .iter()
            .filter(|t| t.predicate == format!("{PLG}instructionsFile"))
            .cloned()
            .collect();
        for triple in triples {
            if self
                .graph
                .objects(&triple.subject, &format!("{PLG}instructions"))
                .next()
                .is_some()
            {
                return Err(err(
                    "PLG-3114",
                    "instructions and instructionsFile are exclusive",
                ));
            }
            let Term::Literal {
                value,
                language: None,
                ..
            } = &triple.object
            else {
                return Err(err("PLG-3106", "instructionsFile must be string"));
            };
            let bytes = self.bytes(value)?;
            let text = std::str::from_utf8(&bytes)
                .map_err(|_| err("PLG-1004", "instruction UTF-8"))?
                .trim_start_matches('\u{feff}')
                .replace("\r\n", "\n");
            let position = self.graph.positions.get(&triple).cloned();
            self.graph.triples.remove(&triple);
            self.graph.positions.remove(&triple);
            self.graph.insert(
                onto_graph::Triple {
                    subject: triple.subject,
                    predicate: format!("{PLG}instructions"),
                    object: Term::literal(text, format!("{}string", onto_graph::XSD)),
                },
                position,
            );
        }
        Ok(())
    }
}
fn discover(
    root: &iac_loader::secure::SecureRoot,
    path: &str,
    depth: usize,
    files: &mut Vec<String>,
) -> Result<(), Error> {
    for child in root.list(path).map_err(load_error)? {
        if root.is_dir(&child).map_err(load_error)? {
            if depth >= 4 {
                return Err(err("PLG-2006", "ontology directory depth"));
            }
            discover(root, &child, depth + 1, files)?;
        } else if child.ends_with(".ttl") {
            files.push(child);
            if files.len() > 256 {
                return Err(err("PLG-2006", "ontology file limit"));
            }
        }
    }
    Ok(())
}
/// Discover authoring documents without compilation or model/host activity.
pub fn source_files(root: &Path) -> Result<Vec<String>, Error> {
    let secure = iac_loader::secure::SecureRoot::new(root).map_err(load_error)?;
    let mut files = vec!["plugness.onto.ttl".to_owned()];
    if secure.is_dir(".plugness/onto").unwrap_or(false) {
        discover(&secure, ".plugness/onto", 0, &mut files)?;
    }
    files.sort();
    files.dedup();
    Ok(files)
}
pub fn load(root: &Path) -> Result<Loaded, Error> {
    let secure = iac_loader::secure::SecureRoot::new(root).map_err(load_error)?;
    let mut loader = Loader {
        context: iac_loader::Context::new(root).map_err(load_error)?,
        graph: Graph::default(),
        inputs: BTreeMap::new(),
        catalog: BTreeMap::new(),
        seen: BTreeSet::new(),
        active: BTreeSet::new(),
    };
    // Inspect directory entries through the same handle-based path resolver.
    let has_plugness = secure
        .list("")
        .map_err(load_error)?
        .iter()
        .any(|p| p == ".plugness");
    let mut files = vec!["plugness.onto.ttl".to_owned()];
    if has_plugness && secure.is_dir(".plugness").map_err(load_error)? {
        let has_onto = secure
            .list(".plugness")
            .map_err(load_error)?
            .iter()
            .any(|p| p == ".plugness/onto");
        if has_onto {
            let names = secure.list(".plugness/onto").map_err(load_error)?;
            if names.iter().any(|p| p == ".plugness/onto/catalog.xml") {
                loader.catalog = catalog(&loader.bytes(".plugness/onto/catalog.xml")?)?;
            }
            discover(&secure, ".plugness/onto", 0, &mut files)?;
        }
    }
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    for file in files {
        loader.file(&file, 0)?;
    }
    loader.graph = crate::profiles::apply(loader.graph, &mut loader.inputs)?;
    let lock = if has_plugness
        && secure
            .list(".plugness")
            .map_err(load_error)?
            .iter()
            .any(|p| p == ".plugness/packs.lock")
    {
        let bytes = loader.bytes(".plugness/packs.lock")?;
        Some(iac_packs::lock::parse(&bytes).map_err(|e| {
            err(
                "PLG-1201",
                &format!(
                    "invalid packs.lock: {}",
                    e.first()
                        .map(|e| e.message.as_str())
                        .unwrap_or("invalid lock")
                ),
            )
        })?)
    } else {
        None
    };
    let effective: Vec<_> = loader
        .inputs
        .iter()
        .filter_map(|(path, hash)| {
            path.strip_prefix("plugness:pack/")
                .and_then(|s| s.rsplit_once('@'))
                .map(|(name, version)| iac_packs::lock::LockEntry {
                    name: name.into(),
                    version: version.parse().expect("resolved profile version"),
                    content_sha256: hash.clone(),
                })
        })
        .collect();
    let warnings = iac_packs::lock::compare(&effective, lock.as_ref())
        .into_iter()
        .map(|w| err(w.code, &format!("{}; {}", w.message, w.hint)))
        .collect();
    let tools = loader.graph.triples.iter().any(|t| {
        t.predicate == format!("{OWL}imports")
            && t.object.as_iri() == Some("https://plugness.dev/onto/plg-tools")
    });
    loader.graph.merge(onto_infer::builtin_graph(tools));
    loader.graph.merge(onto_shacl::builtin_graph());
    loader.instructions()?;
    onto_graph::validate_blank_nodes(&loader.graph)?;
    loader.graph = onto_graph::desugar::expand(&loader.graph)?;
    Ok(Loaded {
        graph: loader.graph,
        inputs: loader.inputs,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_never_expands_entities_or_allows_external_targets() {
        let wrap = |s: &str| {
            format!("<catalog xmlns=\"urn:oasis:names:tc:entity:xmlns:xml:catalog\">{s}</catalog>")
        };
        assert_eq!(
            catalog(wrap("<uri uri='../../local.ttl' name='https://example.org/x'/>").as_bytes())
                .unwrap()["https://example.org/x"],
            "local.ttl"
        );
        for value in ["../../../escape.ttl", "https://example.org/x", "/absolute"] {
            assert!(
                catalog(
                    wrap(&format!(
                        "<uri name='https://example.org/x' uri='{value}'/>"
                    ))
                    .as_bytes()
                )
                .is_err()
            );
        }
        for value in [
            "<!DOCTYPE a>",
            "<foreign/>",
            "<uri name='&external;' uri='a.ttl'/>",
        ] {
            assert!(catalog(wrap(value).as_bytes()).is_err());
        }
    }
}
