//! Write a file's IFC with the exporter of the commit this was built from.
//!
//! It states no FACT of its own. Built for one machine by `probe-binaries.yml`, it holds
//! a change that isn't in a release to a file that can't leave that machine, such as the
//! ones a page marks "local only".
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt out.ifc
//! ```

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(out)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: probe_export_ifc MODEL.rvt OUT.ifc");
    };
    let mut rf = RevitFile::open(&model)?;
    let export = run_export(
        &mut rf,
        &ExportOptions::default()
            .with_saved_meshes(rvt::ifc::SavedMeshChoice::All)
            .with_site_lines(true),
    )?;
    std::fs::write(&out, write_step(&export.model))?;
    println!("{out}: {} entities", export.model.entities.len());
    Ok(())
}
