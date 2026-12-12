//! #2281: why the old-save foundation class pass (`attach_native_foundation_classes`)
//! changed no export on Autodesk's structural samples of 2015 to 2023, where
//! `probe_2281_old_save_foundations` read a native class for every foundation.
//!
//! FACT under test: after `recover_partition_schema_mvp`, each Structural
//! Foundations element of a save before 2024 carries `m_native_record_class`;
//! and `extract_graphs` over the same ids and releases returns each id's record
//! with its class both with no graph decoded (`graph_classes` empty) and with
//! graphs decoded.
//!
//! Output, counts and schema class names only, so the held-out results'
//! scrubber keeps its `native readers:` lines (no ElementId, no error text):
//!   native readers: foundations <n> revit-class <n> native-record-class <n>
//!   native readers: extract graph_classes=<empty|none> ok|error records <n> wanted-ids <n> classes <class>=<n> ...
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2281_attach_check -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::partition_schema_mvp as mvp;

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let recovered =
        mvp::recover_partition_schema_mvp(&mut rf, version, rvt::walker::WalkerLimits::default())?;
    let foundations: Vec<_> = recovered
        .products
        .iter()
        .chain(recovered.slabs.iter())
        .filter(|e| e.class == "StructuralFoundation")
        .collect();
    let has =
        |e: &&rvt::walker::DecodedElement, field: &str| e.fields.iter().any(|(n, _)| n == field);
    println!(
        "native readers: foundations {} revit-class {} native-record-class {}",
        foundations.len(),
        foundations
            .iter()
            .filter(|e| has(e, mvp::REVIT_CLASS_FIELD))
            .count(),
        foundations
            .iter()
            .filter(|e| has(e, mvp::NATIVE_RECORD_CLASS_FIELD))
            .count()
    );
    let wanted: BTreeSet<u64> = foundations
        .iter()
        .filter_map(|e| e.id.map(u64::from))
        .collect();
    for skip in [true, false] {
        let mut classes: BTreeMap<String, usize> = BTreeMap::new();
        let mut records = 0usize;
        let mut ids = BTreeSet::new();
        let read = extract_graphs(
            &mut rf,
            &Options {
                selected_ids: wanted.clone(),
                releases: NATIVE_RELEASES,
                graph_classes: skip.then(BTreeSet::new),
                ..Options::default()
            },
            |record| {
                records += 1;
                if wanted.contains(&record.identity.element_id) {
                    ids.insert(record.identity.element_id);
                    *classes
                        .entry(record.class_name.clone().unwrap_or_else(|| "-".into()))
                        .or_default() += 1;
                }
                Ok(())
            },
        );
        let state = match read {
            Ok(_) => "ok".to_string(),
            Err(_) => "error".to_string(),
        };
        let shown: Vec<String> = classes.iter().map(|(c, n)| format!("{c}={n}")).collect();
        println!(
            "native readers: extract graph_classes={} {state} records {records} wanted-ids {} classes {}",
            if skip { "empty" } else { "none" },
            ids.len(),
            shown.join(" ")
        );
    }
    Ok(())
}
