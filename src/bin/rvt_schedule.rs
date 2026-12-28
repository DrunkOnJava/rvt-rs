//! `rvt-schedule` — element and room schedules of a Revit file as an Excel
//! workbook (`.xlsx`) or CSV, ready for Excel, Google Sheets or LibreOffice.
//!
//! An output named `.xlsx` writes the workbook, and `--schedule workbook`
//! does too: an overview sheet first, then a sheet for each kind of element
//! the IFC export writes, with every element's quantities and parameters
//! (`rvt::workbook`). Any other output writes one row per decoded element,
//! or per room, as CSV (`rvt::ifc::schedule_csv`): the elements the IFC
//! export writes, each on the storey the export puts it on. Only decoded
//! values are written; unknowns are empty cells.
//!
//! ```bash
//! rvt-schedule model.rvt -o model.xlsx             # the model as a workbook
//! rvt-schedule model.rvt --schedule workbook       # writes model.xlsx next to the input
//! rvt-schedule model.rvt                           # writes model.elements.csv
//! rvt-schedule model.rvt --schedule rooms          # writes model.rooms.csv
//! rvt-schedule model.rvt --metric --excel -o schedule.csv
//! rvt-schedule model.rvt --schedule workbook -o -  # the workbook to stdout
//! rvt-schedule model.rvt --schedule workbook --feet
//! rvt-schedule model.rvt --phase "Existing"        # the schedule of another phase
//! ```

#[path = "../allocator.rs"]
mod allocator;

use clap::{Parser, ValueEnum};
use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::schedule_csv::{CsvOptions, LengthUnit, elements_csv, rooms_csv};
use rvt::ifc::step_writer::{Placement, placements};
use rvt::ifc::{ExportOptions, Exporter, IfcModel, RvtDocExporter, run_export};
use rvt::workbook::{WorkbookOptions, workbook_lossy};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "rvt-schedule",
    version,
    about = "Export a Revit file's elements and rooms as an Excel workbook (.xlsx) or CSV",
    after_help = "Examples:\n  \
        rvt-schedule model.rvt -o model.xlsx       writes the model as an Excel workbook\n  \
        rvt-schedule model.rvt --schedule workbook writes model.xlsx next to the input\n  \
        rvt-schedule model.rvt                     writes model.elements.csv next to the input\n  \
        rvt-schedule model.rvt --schedule rooms    writes model.rooms.csv\n  \
        rvt-schedule model.rvt --metric --excel -o schedule.csv\n  \
        rvt-schedule model.rvt --schedule workbook -o -   the workbook bytes to stdout\n  \
        rvt-schedule model.rvt --phase \"Existing\"  the schedule of that phase, not the last"
)]
struct Cli {
    /// Revit file (.rvt / .rfa / .rte / .rft).
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Which schedule to write: `elements`, `rooms`, or `workbook` (an Excel
    /// `.xlsx`). Without it, an output ending in `.xlsx` writes the workbook
    /// and any other output the elements as CSV.
    #[arg(long, value_enum)]
    schedule: Option<Kind>,

    /// Output path, or `-` for stdout. Default: `<input>.elements.csv` /
    /// `<input>.rooms.csv` for a CSV, `<input>.xlsx` for the workbook.
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,

    /// Lengths in metres instead of feet (columns end in `_m`). A workbook is
    /// in feet where the project shows feet or inches, and in metres otherwise
    /// or where that isn't read (Revit 2020 and earlier).
    #[arg(long, conflicts_with = "feet")]
    metric: bool,

    /// Lengths in feet, which is what a CSV has without it.
    #[arg(long, conflicts_with = "metric")]
    feet: bool,

    /// Start the CSV file with a UTF-8 byte-order mark so Excel on Windows
    /// reads non-ASCII names correctly. Does nothing to a workbook.
    #[arg(long)]
    excel: bool,

    /// Schedule this phase, by its name (exactly) or its ElementId, instead of
    /// the project's last, as `rvt-ifc --phase` does: an element that does
    /// not exist in it, and a room whose own phase is not it, are left out.
    /// Without it, a project whose last phase holds no room schedules the
    /// rooms of the latest phase that holds any, and says so; naming the
    /// last phase schedules none. An unknown phase is an error that lists
    /// the file's phases.
    #[arg(long, value_name = "NAME|ID")]
    phase: Option<String>,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Every building element the IFC export writes, on the storey it
    /// puts it on: type, level, material, placement, size, host.
    Elements,
    /// Every room: number, name, level.
    Rooms,
    /// The model as an Excel workbook: an overview sheet and a sheet for
    /// each kind of element, with every element's quantities and parameters.
    Workbook,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Elements => "elements",
            Kind::Rooms => "rooms",
            Kind::Workbook => "workbook",
        }
    }

    fn noun(self) -> &'static str {
        match self {
            Kind::Elements => "element",
            Kind::Rooms => "room",
            Kind::Workbook => "element",
        }
    }
}

fn main() -> ExitCode {
    rvt::cli::exit_quietly_on_broken_pipe();
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

/// Which schedule this run writes: `--schedule` when given, otherwise an
/// output whose extension is `.xlsx` (in any case) is the workbook and every
/// other output the elements CSV. A CSV schedule named with an `.xlsx`
/// output would write CSV bytes into a workbook's name, so it is refused.
fn resolve_schedule(cli: &Cli) -> Result<Kind, String> {
    let Some(schedule) = cli.schedule else {
        let workbook = cli.output.as_deref().is_some_and(has_xlsx_extension);
        return Ok(if workbook {
            Kind::Workbook
        } else {
            Kind::Elements
        });
    };
    if matches!(schedule, Kind::Elements | Kind::Rooms)
        && cli.output.as_deref().is_some_and(has_xlsx_extension)
    {
        return Err(format!(
            "--schedule {} writes a CSV, not an Excel workbook; leave --schedule off with an \
             .xlsx output, or pass --schedule workbook",
            schedule.as_str()
        ));
    }
    Ok(schedule)
}

fn has_xlsx_extension(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xlsx"))
}

fn default_output(input: &Path, schedule: Kind) -> PathBuf {
    match schedule {
        Kind::Workbook => input.with_extension("xlsx"),
        Kind::Elements | Kind::Rooms => input.with_extension(format!("{}.csv", schedule.as_str())),
    }
}

/// Lengths for the workbook: `--metric` metres, `--feet` feet, and neither
/// what the project shows.
fn workbook_options(cli: &Cli) -> WorkbookOptions {
    let mut options = WorkbookOptions::new();
    if cli.metric {
        options = options.with_unit(LengthUnit::Metres);
    } else if cli.feet {
        options = options.with_unit(LengthUnit::Feet);
    }
    options
}

/// How many elements the IFC export writes: every building element
/// [`placements`] places, leaving out the pieces it folds into another
/// element's body and the ground surfaces written into the `IfcSite`.
/// The workbook has one row for each of them.
fn written_elements(model: &IfcModel) -> usize {
    model
        .entities
        .iter()
        .zip(placements(model))
        .filter(|(entity, placed)| {
            matches!(entity, IfcEntity::BuildingElement { .. })
                && placed.is_none_or(Placement::is_element)
        })
        .count()
}

fn run(cli: Cli) -> Result<(), String> {
    let schedule = resolve_schedule(&cli)?;
    let output = cli
        .output
        .clone()
        .unwrap_or_else(|| default_output(&cli.input, schedule));
    let to_stdout = output.as_os_str() == "-";
    if !to_stdout && rvt::cli::same_file(&output, &cli.input) {
        return Err(format!(
            "refusing to overwrite the input {}; pass -o <path>",
            cli.input.display()
        ));
    }
    // Open errors from the library already name the file.
    let mut rf = RevitFile::open(&cli.input).map_err(|e| e.to_string())?;
    if let Some(phase) = &cli.phase {
        rf.set_export_phase(phase).map_err(|e| e.to_string())?;
    }
    let model = match schedule {
        // The workbook's quantities are added by the later steps of the
        // export, so it is the full export `rvt-ifc` runs by default.
        Kind::Workbook => {
            let run = run_export(&mut rf, &ExportOptions::default())
                .map_err(|e| format!("export {}: {e}", cli.input.display()))?;
            run.model
        }
        // The CSV needs only the document exporter.
        Kind::Elements | Kind::Rooms => RvtDocExporter
            .export(&mut rf)
            .map_err(|e| format!("export {}: {e}", cli.input.display()))?,
    };
    // #1359: where no phase is named and the last holds no room, the rooms
    // are those of the latest phase that holds any.
    if let Some(fallback) = rf.room_phase_fallback() {
        let phase = fallback
            .name
            .unwrap_or_else(|| format!("ElementId {}", fallback.id));
        eprintln!(
            "rvt-schedule: the project's last phase holds no room, so the rooms of {phase:?}, the latest phase that holds any, are scheduled; --phase NAME|ID chooses the phase exactly (naming the last writes no room)"
        );
    }
    match schedule {
        Kind::Workbook => {
            let workbook = workbook_lossy(&mut rf, &model, &workbook_options(&cli))
                .map_err(|e| format!("write workbook: {e}"))?;
            for warning in &workbook.diagnostics.warnings {
                eprintln!("warning: {}", warning.message);
            }
            if to_stdout {
                std::io::stdout()
                    .write_all(&workbook.value)
                    .map_err(|e| format!("write stdout: {e}"))?;
                return Ok(());
            }
            std::fs::write(&output, &workbook.value)
                .map_err(|e| format!("write {}: {}", output.display(), e))?;
            let elements = written_elements(&model);
            eprintln!(
                "rvt-schedule: wrote the workbook of {elements} element{} to {}",
                if elements == 1 { "" } else { "s" },
                output.display()
            );
        }
        Kind::Elements | Kind::Rooms => {
            let options = CsvOptions {
                unit: if cli.metric {
                    LengthUnit::Metres
                } else {
                    LengthUnit::Feet
                },
                excel_bom: cli.excel,
            };
            let csv = if schedule == Kind::Elements {
                elements_csv(&model, &options)
            } else {
                rooms_csv(&model, &options)
            };
            let rows = csv.matches("\r\n").count().saturating_sub(1);
            if to_stdout {
                std::io::stdout()
                    .write_all(csv.as_bytes())
                    .map_err(|e| format!("write stdout: {e}"))?;
                return Ok(());
            }
            std::fs::write(&output, csv.as_bytes())
                .map_err(|e| format!("write {}: {}", output.display(), e))?;
            eprintln!(
                "rvt-schedule: wrote {rows} {} row{} to {}",
                schedule.noun(),
                if rows == 1 { "" } else { "s" },
                output.display()
            );
            if rows == 0 {
                eprintln!(
                    "rvt-schedule: no {} decoded from this file — `rvt-inspect {}` explains what was recovered",
                    schedule.as_str(),
                    cli.input.display()
                );
            }
        }
    }
    Ok(())
}
