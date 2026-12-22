//! RE-548 FACT: a stair's runs, landings and supports and a railing name the materials they
//! are drawn in through their types and parts, and so do a wall that is a curtain panel and a
//! floor or roof whose layers don't fill its box.
//!
//! Counts only, no name of the file. For each kind of element rvt-rs exports, how many there
//! are and how many have materials:
//!
//! - `<class> <n> with=<n>` for `StairsRun`, `StairsLanding`, `StairsStringer`, `Railing` and
//!   `CurtainPanelWall`;
//! - `unplaced <n>`: the floors, pads, roofs and foundation slabs whose layers are kept for
//!   their materials alone.
//!
//! Each element's materials are held to Revit's by `tools/re/element_materials_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re548_part_materials -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::research::partition_schema_mvp as mvp;
use rvt::walker::{DecodedElement, WalkerLimits};

const CLASSES: [&str; 5] = [
    "StairsRun",
    "StairsLanding",
    "StairsStringer",
    "Railing",
    mvp::CURTAIN_PANEL_WALL_CLASS,
];

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re548_part_materials MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let found = mvp::recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let has = |element: &DecodedElement, field: &str| {
        element.fields.iter().any(|(name, _)| name == field)
    };
    for class in CLASSES {
        let of = || {
            found
                .products
                .iter()
                .filter(move |product| product.class == class)
        };
        let with = of().filter(|product| has(product, mvp::TYPE_MATERIAL_FIELD));
        println!("{class} {} with={}", of().count(), with.count());
    }
    let unplaced = found
        .slabs
        .iter()
        .chain(&found.products)
        .filter(|element| has(element, mvp::SLAB_UNPLACED_LAYERS_FIELD))
        .count();
    println!("unplaced {unplaced}");
    Ok(())
}
