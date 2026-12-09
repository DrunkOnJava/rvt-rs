//! #1189: the record classes of a family file, counted, with the root fields
//! of each; with a filter, only the classes whose name contains it are read.
//!
//! With `ALL` set in the environment, every matching record's objects are
//! printed, not only the first of each class.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_1189_family_census -- FAMILY.rfa [FILTER]

use rvt::RevitFile;
use rvt::research::native_document::{self, Options, read_single};
use rvt::research::schema_registry;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args
        .first()
        .ok_or_else(|| anyhow::anyhow!("usage: FAMILY.rfa [FILTER]"))?;
    let filter = args.get(1).cloned();
    let mut file = RevitFile::open(path)?;
    let registry = schema_registry::parse(&read_single(&mut file, "Formats/Latest")?)?;
    let options = Options {
        // With a filter, only the classes it matches are read: a project's
        // every record is more than a small machine holds.
        selected_classes: registry
            .classes
            .iter()
            .filter(|c| filter.as_ref().is_none_or(|f| c.name.contains(f.as_str())))
            .map(|c| c.name.clone())
            .collect(),
        releases: native_document::NATIVE_RELEASES,
        ..Default::default()
    };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut shown = BTreeSet::new();
    native_document::extract(&mut file, &options, |record| {
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let root = &graph.objects[0];
        *counts.entry(root.class_name.clone()).or_default() += 1;
        if filter
            .as_ref()
            .is_some_and(|f| root.class_name.contains(f.as_str()))
        {
            let classes: Vec<&str> = graph
                .objects
                .iter()
                .map(|o| o.class_name.as_str())
                .collect();
            let first = shown.insert(root.class_name.clone());
            println!(
                "rec {} {} objects={:?}",
                record.identity.element_id, root.class_name, classes
            );
            if first || std::env::var_os("ALL").is_some() {
                for object in graph.objects.iter().take(12) {
                    println!(
                        "  obj {} {}",
                        object.class_name,
                        serde_json::to_string(&object.fields)?
                            .chars()
                            .take(usize::MAX)
                            .collect::<String>()
                    );
                }
            }
        }
        Ok(())
    })?;
    for (class, count) in &counts {
        println!("census {class} {count}");
    }
    Ok(())
}
