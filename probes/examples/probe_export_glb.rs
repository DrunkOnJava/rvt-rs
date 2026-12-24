//! Write a file's GLB with the exporter of the commit this was built from.
//!
//! It states no FACT of its own. Built for one machine by `probe-binaries.yml`, it shows what a
//! change draws in the GLB of a file that can't leave that machine, as `probe_export_ifc` does
//! for the IFC.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_export_glb -- model.rvt out.glb
//! ```

use rvt::RevitFile;
use rvt::ifc::gltf::model_to_glb;
use rvt::ifc::{ExportOptions, run_export};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(out)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: probe_export_glb MODEL.rvt OUT.glb");
    };
    let mut rf = RevitFile::open(&model)?;
    let export = run_export(&mut rf, &ExportOptions::default())?;
    let glb = model_to_glb(&export.model);
    println!("{out}: {} bytes", glb.len());
    std::fs::write(&out, glb)?;
    Ok(())
}
