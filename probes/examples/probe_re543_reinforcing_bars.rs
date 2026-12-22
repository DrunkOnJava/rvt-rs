//! RE-543 FACT: a reinforcing bar element's own record holds how many bars its set has, where
//! each is and, from Revit 2023 on, the line the first runs along. That gives every bar of
//! Revit's own exports of `rst_basic` by Revit 2024 and 2026.
//!
//! Prints how many bar elements the file has, how many are read, by hand and in an area
//! reinforcement, how many bars and places their sets have, and how many bars turn. Counts
//! only. The bars of an export are held to Revit's by `tools/re/bars_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re543_reinforcing_bars -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_rebar::bar_sets;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re543_reinforcing_bars MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let mut classes: BTreeMap<u64, &str> = BTreeMap::new();
    let options = Options {
        selected_classes: BTreeSet::from(["Rebar", "RebarInSystem"].map(str::to_string)),
        graph_classes: Some(BTreeSet::new()),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let class = match record.class_name.as_deref() {
            Some("Rebar") => "Rebar",
            _ => "RebarInSystem",
        };
        classes.insert(record.identity.element_id, class);
        Ok(())
    })?;
    let sets = bar_sets(&mut rf, &classes.keys().copied().collect())?;
    for class in ["Rebar", "RebarInSystem"] {
        let of_class = || classes.iter().filter(move |(_, of)| **of == class);
        let read: Vec<_> = of_class().filter_map(|(id, _)| sets.get(id)).collect();
        let bars = || read.iter().flat_map(|set| &set.bars);
        println!(
            "{class}: {} elements, {} read, {} places, {} bars, {} of them with a bend, {} with a shape",
            of_class().count(),
            read.len(),
            read.iter().map(|set| u64::from(set.places)).sum::<u64>(),
            bars().count(),
            bars().filter(|bar| bar.line.arcs.contains(&true)).count(),
            read.iter().filter(|set| set.shape.is_some()).count(),
        );
    }
    let systems: BTreeSet<u64> = sets
        .values()
        .filter_map(|set| Some(set.system.as_ref()?.id))
        .collect();
    let types: BTreeSet<u64> = sets.values().map(|set| set.type_id).collect();
    println!(
        "area reinforcements {}, bar types {}",
        systems.len(),
        types.len()
    );
    Ok(())
}
