//! The model as an Excel workbook (`.xlsx`).
//!
//! An overview first, then a sheet for each kind of element the IFC export
//! writes: rooms, walls, doors and so on. Before those come the schedules
//! that the project's author saved in it, where their rows are those of
//! Revit's own table (RE-652). A sheet of a kind has one row per element,
//! with its ElementId, family, type, level and material, its quantities, the
//! Revit parameters saved on it and on its type, and last the standard
//! properties of the IFC export.
//!
//! Only what the file holds is written. A value that was not read is an empty
//! cell, never a guess, and the overview says what was left out. Numbers are
//! numbers, in the unit the column's heading names, so they add up and sort.
//! Text from the file is written as text: a spreadsheet does not run a cell
//! that begins with `=` when the cell is typed as text.
//!
//! The same file gives the same bytes every time.

mod schedules;
mod sheets;
mod xlsx;

use crate::ifc::IfcModel;
use crate::ifc::schedule_csv::LengthUnit;
use crate::parse_mode::{Decoded, Diagnostics};
use crate::{Result, RevitFile};

/// How a workbook is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkbookOptions {
    /// Lengths in this unit, areas and volumes in its square and cube. `None`
    /// takes feet where the project shows lengths in feet or inches, and
    /// metres otherwise. That is read from Revit 2021 on: an older file gets
    /// metres.
    pub unit: Option<LengthUnit>,
    /// What the overview calls the model, such as the file's name. `None`
    /// takes the project's name.
    pub title: Option<String>,
}

impl WorkbookOptions {
    /// The project's own units and name.
    pub fn new() -> Self {
        Self::default()
    }

    /// With lengths in `unit`.
    pub fn with_unit(mut self, unit: LengthUnit) -> Self {
        self.unit = Some(unit);
        self
    }

    /// With the overview headed `title`.
    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

/// `model`, exported from `file`, as the bytes of an `.xlsx` file.
///
/// The parameters are read from `file` here. Where they cannot be read, the
/// workbook is written without them, the overview says so, and the result
/// carries a `saved-parameters-unread` warning.
///
/// # Examples
///
/// ```no_run
/// use rvt::RevitFile;
/// use rvt::ifc::{Exporter, RvtDocExporter};
/// use rvt::workbook::{WorkbookOptions, workbook_lossy};
///
/// let mut file = RevitFile::open("house.rvt")?;
/// let model = RvtDocExporter.export(&mut file)?;
/// let workbook = workbook_lossy(&mut file, &model, &WorkbookOptions::new())?;
/// std::fs::write("house.xlsx", workbook.value)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// When the workbook would pass a limit of the format: more than 4 GiB, or
/// more columns in a sheet than Excel opens.
pub fn workbook_lossy(
    file: &mut RevitFile,
    model: &IfcModel,
    options: &WorkbookOptions,
) -> Result<Decoded<Vec<u8>>> {
    let mut diagnostics = Diagnostics::default();
    let book = sheets::book(file, model, options, &mut diagnostics);
    let bytes = xlsx::write(&book)?;
    Ok(if diagnostics.is_empty() {
        Decoded::complete(bytes)
    } else {
        Decoded::partial(bytes, diagnostics)
    })
}

/// A workbook before it is written: its sheets, in the order of their tabs.
#[derive(Debug, Clone, Default, PartialEq)]
struct Book {
    sheets: Vec<Sheet>,
}

/// One sheet: an optional title and notes, then one table.
#[derive(Debug, Clone, Default, PartialEq)]
struct Sheet {
    /// What the tab says. Any text: [`xlsx::write`] makes it one Excel takes,
    /// and tells two sheets of one name apart.
    name: String,
    /// The first row, in large type.
    title: Option<String>,
    /// One row each, under the title.
    notes: Vec<String>,
    /// The table's headings. Two may read alike: [`xlsx::write`] tells them
    /// apart, as a table must.
    columns: Vec<Column>,
    /// How many columns, from the left, stay in view when the sheet is
    /// scrolled sideways. The headings always stay.
    frozen_columns: usize,
    /// The table's rows, each with as many cells as there are columns.
    rows: Vec<Vec<Cell>>,
}

/// A column of a sheet's table.
#[derive(Debug, Clone, PartialEq)]
struct Column {
    /// The heading, with the unit in brackets where the numbers have one:
    /// `Net side area (m²)`.
    heading: String,
    format: Format,
}

/// How a column's numbers are shown. The cell holds the whole number either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Format {
    /// As Excel shows a number it is not told about.
    #[default]
    General,
    /// A whole number without separators: an ElementId.
    Id,
    /// This many decimals, at most 6.
    Decimals(u8),
}

/// What a cell holds.
#[derive(Debug, Clone, PartialEq, Default)]
enum Cell {
    /// Not read, or not there.
    #[default]
    Empty,
    /// Text, whatever it begins with.
    Text(String),
    Number(f64),
    Integer(i64),
    /// Shown as Excel's TRUE or FALSE.
    Flag(bool),
    /// Text that takes the reader to a sheet of this workbook, by its index in
    /// [`Book::sheets`].
    Link {
        text: String,
        sheet: usize,
    },
}
