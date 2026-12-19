//! Task presets with hand-written Turtle. The small presets are generated from the
//! YAML definitions; a task preset is also reading material, so it is authored.
//! Each one must compile to the same snapshot as the YAML preset of the same name
//! (tests/dual_frontend.rs).
use serde_json::{Value, json};

/// The name that the files use for the Project and its namespaces.
const PLACEHOLDER: &str = "my-app";

macro_rules! preset_files {
    ($name:literal: $($path:literal),+ $(,)?) => {
        &[$((
            $path,
            include_str!(concat!("../../../plugness-onto/presets/", $name, "/", $path)),
        )),+]
    };
}

const PAPER_WRITING: &[(&str, &str)] = preset_files!("paper-writing":
    ".plugness/onto/blueprints/lead.ttl",
    ".plugness/onto/blueprints/researcher.ttl",
    ".plugness/onto/blueprints/reviewer.ttl",
    ".plugness/onto/blueprints/writer.ttl",
    ".plugness/onto/briefs/paper.ttl",
    ".plugness/onto/checks/draft.ttl",
    ".plugness/onto/checks/literature.ttl",
    ".plugness/onto/checks/review.ttl",
    ".plugness/onto/connectors/crossref.ttl",
    ".plugness/onto/egress/scholarly-net.ttl",
    ".plugness/onto/knowledge/my-sources.ttl",
    ".plugness/onto/policies/lead.ttl",
    ".plugness/onto/policies/researcher.ttl",
    ".plugness/onto/policies/reviewer.ttl",
    ".plugness/onto/policies/writer.ttl",
    ".plugness/onto/shields/web-shield.ttl",
    ".plugness/onto/tools.ttl",
    "plugness.onto.ttl",
);
const MARKET_RESEARCH: &[(&str, &str)] = preset_files!("market-research":
    ".plugness/onto/blueprints/lead.ttl",
    ".plugness/onto/blueprints/scout.ttl",
    ".plugness/onto/blueprints/writer.ttl",
    ".plugness/onto/briefs/market.ttl",
    ".plugness/onto/caches/research.ttl",
    ".plugness/onto/checks/report.ttl",
    ".plugness/onto/checks/research.ttl",
    ".plugness/onto/egress/market-net.ttl",
    ".plugness/onto/knowledge/company-notes.ttl",
    ".plugness/onto/policies/lead.ttl",
    ".plugness/onto/policies/scout.ttl",
    ".plugness/onto/policies/writer.ttl",
    ".plugness/onto/shields/web-shield.ttl",
    ".plugness/onto/tools.ttl",
    "plugness.onto.ttl",
);
const BUG_FIX: &[(&str, &str)] = preset_files!("bug-fix":
    ".plugness/onto/blueprints/implementer.ttl",
    ".plugness/onto/blueprints/lead.ttl",
    ".plugness/onto/blueprints/reviewer.ttl",
    ".plugness/onto/briefs/bug.ttl",
    ".plugness/onto/checks/fix.ttl",
    ".plugness/onto/checks/review.ttl",
    ".plugness/onto/policies/implementer.ttl",
    ".plugness/onto/policies/lead.ttl",
    ".plugness/onto/policies/reviewer.ttl",
    ".plugness/onto/shields/code-shield.ttl",
    ".plugness/onto/tools.ttl",
    "plugness.onto.ttl",
);
const DATA_ANALYSIS: &[(&str, &str)] = preset_files!("data-analysis":
    ".plugness/onto/blueprints/analyst.ttl",
    ".plugness/onto/blueprints/lead.ttl",
    ".plugness/onto/blueprints/writer.ttl",
    ".plugness/onto/briefs/analysis.ttl",
    ".plugness/onto/checks/analysis.ttl",
    ".plugness/onto/checks/report.ttl",
    ".plugness/onto/connectors/sales-db.ttl",
    ".plugness/onto/policies/analyst.ttl",
    ".plugness/onto/policies/lead.ttl",
    ".plugness/onto/policies/writer.ttl",
    ".plugness/onto/shields/privacy-shield.ttl",
    ".plugness/onto/tools.ttl",
    "plugness.onto.ttl",
);
const TRANSLATION: &[(&str, &str)] = preset_files!("translation":
    ".plugness/onto/blueprints/lead.ttl",
    ".plugness/onto/blueprints/reviewer.ttl",
    ".plugness/onto/blueprints/translator.ttl",
    ".plugness/onto/briefs/document.ttl",
    ".plugness/onto/checks/review.ttl",
    ".plugness/onto/checks/translation.ttl",
    ".plugness/onto/knowledge/glossary.ttl",
    ".plugness/onto/policies/lead.ttl",
    ".plugness/onto/policies/reviewer.ttl",
    ".plugness/onto/policies/translator.ttl",
    ".plugness/onto/shields/translation-shield.ttl",
    ".plugness/onto/tools.ttl",
    "plugness.onto.ttl",
);
const CUSTOMER_SUPPORT: &[(&str, &str)] = preset_files!("customer-support":
    ".plugness/onto/blueprints/order-support.ttl",
    ".plugness/onto/blueprints/product-support.ttl",
    ".plugness/onto/briefs/ticket.ttl",
    ".plugness/onto/checks/reply.ttl",
    ".plugness/onto/connectors/helpdesk.ttl",
    ".plugness/onto/connectors/orders.ttl",
    ".plugness/onto/egress/support-net.ttl",
    ".plugness/onto/knowledge/help-center.ttl",
    ".plugness/onto/policies/order.ttl",
    ".plugness/onto/policies/product.ttl",
    ".plugness/onto/routes/tickets.ttl",
    ".plugness/onto/shields/support-shield.ttl",
    ".plugness/onto/tools.ttl",
    "plugness.onto.ttl",
);

/// The files of a task preset, or None when `name` is not one.
pub fn init(name: &str, root: &str) -> Option<Value> {
    let files = match name {
        "paper-writing" => PAPER_WRITING,
        "market-research" => MARKET_RESEARCH,
        "bug-fix" => BUG_FIX,
        "data-analysis" => DATA_ANALYSIS,
        "translation" => TRANSLATION,
        "customer-support" => CUSTOMER_SUPPORT,
        _ => return None,
    };
    let project = iac_packs::presentation::project_name(root);
    let files: Vec<Value> = files
        .iter()
        .map(|(path, content)| {
            let content = content.replace("\r\n", "\n").replace(PLACEHOLDER, &project);
            json!({"path": path, "content": content})
        })
        .collect();
    Some(json!({"files": files}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, fs, path::Path};

    fn walk(root: &Path, dir: &Path, found: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                let relative = path.strip_prefix(root).unwrap();
                found.insert(relative.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    #[test]
    fn every_authored_file_is_embedded_and_takes_the_project_name() {
        let presets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugness-onto/presets");
        for entry in fs::read_dir(presets).unwrap() {
            let root = entry.unwrap().path();
            let name = root.file_name().unwrap().to_str().unwrap();
            let mut authored = BTreeSet::new();
            walk(&root, &root, &mut authored);
            let plan = init(name, "C:\\Work\\My Project").expect(name);
            let files = plan["files"].as_array().unwrap();
            let embedded: BTreeSet<String> = files
                .iter()
                .map(|f| f["path"].as_str().unwrap().to_owned())
                .collect();
            assert_eq!(embedded, authored, "{name}");
            for file in files {
                let content = file["content"].as_str().unwrap();
                assert!(!content.contains(PLACEHOLDER), "{name} {}", file["path"]);
                if file["path"] == "plugness.onto.ttl" {
                    assert!(content.contains("project:my-project a plg:Project"));
                }
            }
        }
        assert!(init("starter", "x").is_none());
    }
}
