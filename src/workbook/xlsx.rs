//! The `.xlsx` file format: the parts of a workbook in a ZIP archive.

use super::Book;
use crate::Result;

pub(super) fn write(_book: &Book) -> Result<Vec<u8>> {
    Ok(Vec::new())
}
