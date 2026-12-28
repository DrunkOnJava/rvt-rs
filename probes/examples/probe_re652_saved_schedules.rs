//! RE-652: the schedules saved in a project, worked out again and held against Revit's own table.
//!
//! FACT: a `DBViewSchedule` record holds the definition of a schedule and its table as Revit last
//! drew it. The text of every cell is saved but for the parameters that can be edited. Worked out
//! from the definition and the elements of the file, the rows are Revit's.
//!
//! Writes a workbook of the schedules alone, without the elements of an export. Its overview names
//! each schedule, with its rows or with what stood in the way. With `--elements` it is the whole
//! workbook, as `rvt-schedule` writes it.
//!
//! ```bash
//! cargo run --profile ci -p rvt-probes --example probe_re652_saved_schedules -- model.rvt out.xlsx
//! ```
//!
//! Verify it on Autodesk's `rac_advanced` (`tools/fetch-autodesk-samples.sh`): the Door Schedule has
//! 100 rows in the order of the doors' marks.

use anyhow::{Context, Result};
use rvt::RevitFile;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use rvt::workbook::{WorkbookOptions, workbook_lossy};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let model = args
        .next()
        .context("usage: probe_re652_saved_schedules model.rvt out.xlsx")?;
    let out = args.next().context("no path for the workbook")?;
    let mut file = RevitFile::open(model)?;
    let elements = match args.next().as_deref() {
        Some("--elements") => run_export(&mut file, &ExportOptions::default())?.model,
        _ => IfcModel::default(),
    };
    let workbook = workbook_lossy(&mut file, &elements, &WorkbookOptions::new())?;
    for warning in &workbook.diagnostics.warnings {
        eprintln!("{}", warning.message);
    }
    std::fs::write(out, workbook.value)?;
    Ok(())
}
