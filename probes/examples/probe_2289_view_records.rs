//! #2289: every record of the `DBView*` classes `rvt::research::views` reads, with whether its object graph
//! decoded and, where it did not, the reader's own reason.
//!
//! One `record <id> <class> <status> <diagnostic>` line per record, then a
//! `tally` line per class and outcome. Counts, ids and class names only.
//!
//! ```bash
//! cargo run --profile ci -p rvt-probes --example probe_2289_view_records -- project.rvt
//! ```

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_2289_view_records <file.rvt>"))?;
    let mut file = RevitFile::open(&path)?;
    let classes = [
        "DBViewPlan",
        "DBView3d",
        "DBViewSection",
        "DBViewDrafting",
        "DBViewAnonDrafting",
        "DBViewLegend",
        "DBViewSchedule",
        "DBViewProject",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<BTreeSet<_>>();
    // Ids after the path are read as well, whatever their class, and the
    // summary says what became of any that gave no record.
    let ids = std::env::args()
        .skip(2)
        .map(|id| id.parse::<u64>())
        .collect::<Result<BTreeSet<_>, _>>()?;
    let options = Options {
        selected_ids: ids.clone(),
        selected_classes: classes,
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut tally: BTreeMap<(String, &'static str), usize> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let summary = native_document::extract_graphs(&mut file, &options, |record| {
        seen.insert(record.identity.element_id);
        if ids.contains(&record.identity.element_id) {
            if let Some(root) = record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first())
            {
                println!(
                    "fields {} {} {}",
                    record.identity.element_id,
                    root.class_name,
                    root.fields.to_json()
                );
            }
        }
        let class = record.class_name.clone().unwrap_or_default();
        let outcome = if record.graph.is_some() {
            "graph"
        } else {
            "no_graph"
        };
        if record.graph.is_none() {
            println!(
                "record {} {} {} {}",
                record.identity.element_id,
                class,
                record.status,
                record.diagnostic.as_deref().unwrap_or("-")
            );
        }
        *tally.entry((class, outcome)).or_default() += 1;
        Ok(())
    })?;
    for ((class, outcome), count) in tally {
        println!("tally {class} {outcome} {count}");
    }
    for id in ids.difference(&seen) {
        println!(
            "missing {id} absent_from_index={} without_records={} routed_to_unread={}",
            summary.requested_ids_absent_from_index.contains(id),
            summary.selected_ids_without_records.contains(id),
            summary.routed_to_unread_partitions.contains(id)
        );
    }
    println!(
        "summary skipped_historical_records={} current_records_outside_route={}",
        summary.skipped_historical_records, summary.current_records_outside_route
    );
    Ok(())
}
