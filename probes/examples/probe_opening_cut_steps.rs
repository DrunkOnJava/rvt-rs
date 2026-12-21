//! Scratch, never to land: how many steps cutting the openings out of each body takes (#2341).
//! `build_gltf` on this branch prints one line for each body it cuts.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_opening_cut_steps -- MODEL.rvt
//! ```

use rvt::RevitFile;
use rvt::ifc::gltf::build_gltf;
use rvt::ifc::{ExportOptions, run_export};

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_opening_cut_steps MODEL.rvt"))?;
    let mut rf = RevitFile::open(&path)?;
    let model = run_export(&mut rf, &ExportOptions::default())?.model;
    let (document, _) = build_gltf(&model);
    println!("opening cut done nodes={}", document.nodes.len());
    Ok(())
}
