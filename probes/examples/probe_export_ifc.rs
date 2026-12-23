//! Write a file's IFC with the exporter of the commit this was built from.
//!
//! It states no FACT of its own. Built for one machine by `probe-binaries.yml`, it holds
//! a change that isn't in a release to a file that can't leave that machine, such as the
//! ones a page marks "local only".
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_export_ifc -- model.rvt out.ifc
//! ```
//!
//! With `--no-reinforcement` after them it leaves the reinforcing bars out, as `rvt-ifc` does
//! (#1829), and says how long the export took either way.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(model), Some(out)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: probe_export_ifc MODEL.rvt OUT.ifc [--no-reinforcement]");
    };
    let no_reinforcement = args.next().is_some_and(|arg| arg == "--no-reinforcement");
    let options = ExportOptions::default().with_no_reinforcement(no_reinforcement);
    let start = Instant::now();
    let mut rf = RevitFile::open(&model)?;
    let export = run_export(&mut rf, &options)?;
    std::fs::write(&out, write_step(&export.model))?;
    println!(
        "{out}: {} entities in {:.1} s",
        export.model.entities.len(),
        start.elapsed().as_secs_f64()
    );
    Ok(())
}
