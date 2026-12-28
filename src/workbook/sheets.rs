//! What the workbook's sheets hold.

use super::{Book, WorkbookOptions};
use crate::RevitFile;
use crate::ifc::IfcModel;
use crate::parse_mode::Diagnostics;

pub(super) fn book(
    _file: &mut RevitFile,
    _model: &IfcModel,
    _options: &WorkbookOptions,
    _diagnostics: &mut Diagnostics,
) -> Book {
    Book::default()
}
