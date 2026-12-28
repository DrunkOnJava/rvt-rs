//! The `.xlsx` file format: the parts of a workbook in a ZIP archive.
//!
//! Each part's XML is deflated straight into the archive as it is written, so
//! a sheet is never held whole. The archive has no ZIP64: a size or an offset
//! that would not fit in 32 bits is [`Error::TooLarge`].

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};

use super::{Book, Cell, Column, Format, Sheet};
use crate::error::{Error, Result};

// Excel's limits, and the ZIP limit below ZIP64.
const MAX_COLUMNS: usize = 16_384;
const MAX_ROWS: u64 = 1_048_576;
const MAX_CELL_UNITS: usize = 32_767;
const MAX_COLUMN_NAME: usize = 255;
const MAX_SHEET_NAME: usize = 31;
const ZIP_LIMIT: u64 = 0xFFFF_FFFF;
/// The largest integer Excel shows without rounding it.
const EXACT_INTEGER: u64 = 1 << 53;

const XML_DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

// Fixed cell styles, written in this order in `xl/styles.xml`.
const STYLE_TITLE: u32 = 1;
const STYLE_NOTE: u32 = 2;
const STYLE_HEADING: u32 = 3;
const STYLE_LINK: u32 = 4;
const STYLE_ID: u32 = 5;
const STYLE_TWO_DECIMALS: u32 = 6;
const STYLE_ONE_DECIMAL: u32 = 7;
const STYLE_THREE_DECIMALS: u32 = 8;
const STYLE_FOUR_DECIMALS: u32 = 9;
const STYLE_FIVE_DECIMALS: u32 = 10;
const STYLE_SIX_DECIMALS: u32 = 11;

/// A ZIP archive written by hand: one deflated part at a time, the central
/// directory at the end, the timestamp fixed so that the bytes are repeatable.
struct Zip {
    out: Vec<u8>,
    central: Vec<u8>,
    entries: u32,
}

impl Zip {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            central: Vec::new(),
            entries: 0,
        }
    }

    /// Deflate one part into the archive; `fill` writes the part's XML.
    fn add<F>(&mut self, name: &str, fill: F) -> Result<()>
    where
        F: FnOnce(&mut Part<'_>) -> Result<()>,
    {
        let offset = zip_u32(self.out.len() as u64, "the archive")?;
        let name_len = u16::try_from(name.len())
            .map_err(|_| Error::InvalidInput(format!("part name {name} is too long")))?;
        if self.entries >= u32::from(u16::MAX) {
            return Err(Error::TooLarge {
                what: "the number of parts in the archive".to_string(),
                size: u64::from(self.entries) + 1,
                limit: u64::from(u16::MAX),
            });
        }

        // The local header goes down first with a zeroed CRC and sizes, which
        // are patched in once the deflated length is known.
        let header_at = self.out.len();
        push_u32(&mut self.out, 0x0403_4b50);
        push_u16(&mut self.out, 20); // version needed to extract
        push_u16(&mut self.out, 0); // no flags
        push_u16(&mut self.out, 8); // deflate
        push_u16(&mut self.out, 0); // 00:00
        push_u16(&mut self.out, 0x0021); // 1 January 1980
        push_u32(&mut self.out, 0); // CRC, patched below
        push_u32(&mut self.out, 0); // compressed size, patched below
        push_u32(&mut self.out, 0); // uncompressed size, patched below
        push_u16(&mut self.out, name_len);
        push_u16(&mut self.out, 0); // no extra field
        self.out.extend_from_slice(name.as_bytes());
        let data_at = self.out.len();

        let (crc, raw_len) = {
            let mut part = Part {
                enc: DeflateEncoder::new(&mut self.out, Compression::default()),
                crc: Crc::new(),
                len: 0,
                gathered: Vec::with_capacity(GATHERED),
            };
            fill(&mut part)?;
            part.finish()?
        };
        let comp_len = self.out.len().saturating_sub(data_at);
        let comp32 = zip_u32(comp_len as u64, name)?;
        let raw32 = zip_u32(raw_len, name)?;

        put_u32(&mut self.out, header_at.saturating_add(14), crc);
        put_u32(&mut self.out, header_at.saturating_add(18), comp32);
        put_u32(&mut self.out, header_at.saturating_add(22), raw32);

        push_u32(&mut self.central, 0x0201_4b50);
        push_u16(&mut self.central, 20); // version made by
        push_u16(&mut self.central, 20); // version needed
        push_u16(&mut self.central, 0); // no flags
        push_u16(&mut self.central, 8); // deflate
        push_u16(&mut self.central, 0); // 00:00
        push_u16(&mut self.central, 0x0021); // 1 January 1980
        push_u32(&mut self.central, crc);
        push_u32(&mut self.central, comp32);
        push_u32(&mut self.central, raw32);
        push_u16(&mut self.central, name_len);
        push_u16(&mut self.central, 0); // no extra field
        push_u16(&mut self.central, 0); // no comment
        push_u16(&mut self.central, 0); // disk
        push_u16(&mut self.central, 0); // internal attributes
        push_u32(&mut self.central, 0); // external attributes
        push_u32(&mut self.central, offset);
        self.central.extend_from_slice(name.as_bytes());
        self.entries += 1;
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<u8>> {
        let central_at = zip_u32(self.out.len() as u64, "the archive")?;
        let central_len = zip_u32(self.central.len() as u64, "the archive")?;
        let count = u16::try_from(self.entries).map_err(|_| Error::TooLarge {
            what: "the number of parts in the archive".to_string(),
            size: u64::from(self.entries),
            limit: u64::from(u16::MAX),
        })?;
        let central = std::mem::take(&mut self.central);
        self.out.extend_from_slice(&central);
        push_u32(&mut self.out, 0x0605_4b50);
        push_u16(&mut self.out, 0); // this disk
        push_u16(&mut self.out, 0); // disk of the central directory
        push_u16(&mut self.out, count);
        push_u16(&mut self.out, count);
        push_u32(&mut self.out, central_len);
        push_u32(&mut self.out, central_at);
        push_u16(&mut self.out, 0); // no comment
        Ok(self.out)
    }
}

/// One part's bytes, deflated into the archive as they are written; the CRC
/// and the length are kept as it goes. A cell is written in many small pieces,
/// so they are gathered first: the encoder and the CRC cost by the call.
struct Part<'a> {
    enc: DeflateEncoder<&'a mut Vec<u8>>,
    crc: Crc,
    len: u64,
    gathered: Vec<u8>,
}

/// How much is gathered before it is deflated.
const GATHERED: usize = 1 << 16;

impl Part<'_> {
    fn put(&mut self, text: &str) -> Result<()> {
        self.write_all(text.as_bytes())?;
        Ok(())
    }

    fn deflate(&mut self) -> io::Result<()> {
        self.enc.write_all(&self.gathered)?;
        self.crc.update(&self.gathered);
        self.len = self.len.saturating_add(self.gathered.len() as u64);
        self.gathered.clear();
        Ok(())
    }

    fn finish(mut self) -> Result<(u32, u64)> {
        self.deflate()?;
        let crc = self.crc.sum();
        let len = self.len;
        self.enc.finish()?;
        Ok((crc, len))
    }
}

impl Write for Part<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.gathered.extend_from_slice(buf);
        if self.gathered.len() >= GATHERED {
            self.deflate()?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.deflate()
    }
}

/// A 32-bit ZIP size or offset, or `TooLarge` when it would not fit.
fn zip_u32(value: u64, what: &str) -> Result<u32> {
    if value > ZIP_LIMIT {
        return Err(Error::TooLarge {
            what: what.to_string(),
            size: value,
            limit: ZIP_LIMIT,
        });
    }
    u32::try_from(value).map_err(|_| Error::TooLarge {
        what: what.to_string(),
        size: value,
        limit: ZIP_LIMIT,
    })
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(buf: &mut [u8], at: usize, value: u32) {
    if let Some(slot) = buf.get_mut(at..at.saturating_add(4)) {
        slot.copy_from_slice(&value.to_le_bytes());
    }
}

/// The shared strings table: each text once, in the order of first use, so
/// that the part written last needs nothing but a list.
#[derive(Default)]
struct Strings {
    index: BTreeMap<String, u32>,
    items: Vec<String>,
    count: u64,
}

impl Strings {
    /// The index of `text`, adding it the first time it is seen.
    fn intern(&mut self, text: &str) -> Result<u32> {
        let known = self.index.get(text).copied();
        self.count = self.count.saturating_add(1);
        if let Some(index) = known {
            return Ok(index);
        }
        let index = u32::try_from(self.items.len()).map_err(|_| Error::TooLarge {
            what: "the number of shared strings".to_string(),
            size: self.items.len() as u64,
            limit: u64::from(u32::MAX),
        })?;
        let owned = text.to_string();
        self.index.insert(text.to_string(), index);
        self.items.push(owned);
        Ok(index)
    }
}

/// `\r\n` and `\r` become `\n`, and text longer than a cell holds is cut at
/// 32,767 UTF-16 units, never inside a surrogate pair, and ends with `…`.
fn cell_text(text: &str) -> String {
    let mut out = String::new();
    let mut units = 0usize;
    let mut cut = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let ch = if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            '\n'
        } else {
            ch
        };
        let width = ch.len_utf16();
        if units.saturating_add(width) > MAX_CELL_UNITS {
            cut = true;
            break;
        }
        units += width;
        out.push(ch);
    }
    if cut {
        out.pop();
        out.push('…');
    }
    out
}

/// Text XML takes: `&`, `<`, `>` and quotes escaped, characters XML 1.0
/// forbids written the way Excel writes them, and text that already reads as
/// `_x0041_` given an escaped first underscore so Excel does not decode it.
fn escape_into(out: &mut String, text: &str) {
    let mut start = 0usize;
    for (at, ch) in text.char_indices() {
        let literal = match ch {
            '&' => Some("&amp;"),
            '<' => Some("&lt;"),
            '>' => Some("&gt;"),
            '"' => Some("&quot;"),
            '_' if looks_like_excel_escape(text.get(at..).unwrap_or_default()) => Some("_x005F_"),
            _ => None,
        };
        let replacement = match literal {
            Some(literal) => literal.to_string(),
            None if is_forbidden(ch) => format!("_x{:04X}_", u32::from(ch)),
            None => continue,
        };
        if let Some(prefix) = text.get(start..at) {
            out.push_str(prefix);
        }
        out.push_str(&replacement);
        start = at.saturating_add(ch.len_utf8());
    }
    if let Some(rest) = text.get(start..) {
        out.push_str(rest);
    }
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    escape_into(&mut out, text);
    out
}

/// Whether `rest` starts with `_xHHHH_`, which Excel would read as an escaped
/// character.
fn looks_like_excel_escape(rest: &str) -> bool {
    let mut chars = rest.chars();
    let head = matches!(chars.next(), Some('_'))
        && matches!(chars.next(), Some('x') | Some('X'))
        && (0..4).all(|_| matches!(chars.next(), Some(c) if c.is_ascii_hexdigit()));
    head && matches!(chars.next(), Some('_'))
}

/// Characters XML 1.0 forbids in a document, which Excel stores as `_xHHHH_`.
fn is_forbidden(ch: char) -> bool {
    matches!(
        ch,
        '\u{0}'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}'
    )
}

/// Whether a shared string needs `xml:space="preserve"` to keep its spaces
/// and line breaks.
fn needs_space(text: &str) -> bool {
    text.starts_with(' ') || text.ends_with(' ') || text.contains('\n') || text.contains('\t')
}

/// How a sheet is named: Excel takes at most 31 UTF-16 units, none of
/// `: \ / ? * [ ]`, no `'` at either end, not empty and not `History`.
fn sheet_name_base(raw: &str) -> String {
    let mut text = String::new();
    for ch in raw.chars() {
        let mapped = match ch {
            ':' | '?' | '*' | '[' | ']' => ' ',
            '\\' | '/' => '-',
            ch if ch.is_control() => ' ',
            ch => ch,
        };
        text.push(mapped);
    }
    let mut out = String::new();
    let mut units = 0usize;
    for ch in text.trim_matches('\'').chars() {
        let width = ch.len_utf16();
        if units.saturating_add(width) > MAX_SHEET_NAME {
            break;
        }
        units += width;
        out.push(ch);
    }
    let out = out.trim_matches('\'').to_string();
    if out.is_empty() {
        return "Sheet".to_string();
    }
    out
}

/// A name no other sheet takes, whatever its case.
fn unique_sheet_name(raw: &str, taken: &mut BTreeSet<String>) -> String {
    let base = sheet_name_base(raw);
    let mut number = 1usize;
    loop {
        let candidate = if number == 1 {
            base.clone()
        } else {
            numbered(&base, number, MAX_SHEET_NAME)
        };
        if taken.insert(candidate.to_lowercase()) {
            return candidate;
        }
        number += 1;
    }
}

/// `base` with ` (n)` appended, the whole within `limit` UTF-16 units.
fn numbered(base: &str, number: usize, limit: usize) -> String {
    let suffix = format!(" ({number})");
    let keep = limit.saturating_sub(suffix.chars().count());
    let mut stem = String::new();
    let mut used = 0usize;
    for ch in base.chars() {
        let width = ch.len_utf16();
        if used.saturating_add(width) > keep {
            break;
        }
        used += width;
        stem.push(ch);
    }
    stem.push_str(&suffix);
    stem
}

/// A table's column names: line breaks become spaces, an empty heading
/// becomes `Column N`, and equal names are told apart with ` (2)`, ` (3)`.
fn column_names(columns: &[Column]) -> Vec<String> {
    let mut taken: BTreeSet<String> = BTreeSet::new();
    // The number the next heading of the same text begins at, so that a file
    // with thousands of equal captions does not try them all each time.
    let mut next: BTreeMap<String, usize> = BTreeMap::new();
    let mut names = Vec::with_capacity(columns.len());
    for (index, column) in columns.iter().enumerate() {
        let base = table_column_name(&column.heading, index + 1);
        let number = next.entry(base.to_lowercase()).or_insert(1);
        names.push(unique_heading(&base, number, &mut taken));
    }
    names
}

fn table_column_name(heading: &str, position: usize) -> String {
    let mut text: String = heading
        .chars()
        .map(|ch| {
            if ch == '\n' || ch == '\r' || ch.is_control() {
                ' '
            } else {
                ch
            }
        })
        .collect();
    if text.trim().is_empty() {
        text = format!("Column {position}");
    }
    if text.chars().count() > MAX_COLUMN_NAME {
        text = text.chars().take(MAX_COLUMN_NAME).collect();
    }
    text
}

fn unique_heading(base: &str, number: &mut usize, taken: &mut BTreeSet<String>) -> String {
    loop {
        let candidate = if *number == 1 {
            base.to_string()
        } else {
            numbered(base, *number, MAX_COLUMN_NAME)
        };
        *number += 1;
        if taken.insert(candidate.to_lowercase()) {
            return candidate;
        }
    }
}

/// A table's `displayName`: ASCII letters, digits and `_`, starting with a
/// letter, never reading as a cell address, and unique in the workbook.
fn unique_table_name(sheet: &str, taken: &mut BTreeSet<String>) -> String {
    let mut base = String::new();
    for ch in sheet.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            base.push(ch);
        } else {
            base.push('_');
        }
    }
    if !base.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
        base.insert_str(0, "T_");
    }
    if looks_like_cell(&base) || looks_like_r1c1(&base) {
        base.insert_str(0, "T_");
    }
    let mut number = 1usize;
    loop {
        let candidate = if number == 1 {
            base.clone()
        } else {
            format!("{base}_{number}")
        };
        if taken.insert(candidate.to_lowercase()) {
            return candidate;
        }
        number += 1;
    }
}

/// `AB12`: a column and a row that Excel reads as a cell. Letters and digits
/// past the last column or row are not a cell.
fn looks_like_cell(name: &str) -> bool {
    let letters: String = name
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let digits: String = name.chars().skip(letters.chars().count()).collect();
    if letters.is_empty() || letters.chars().count() > 3 || digits.is_empty() {
        return false;
    }
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let mut column = 0u32;
    for ch in letters.chars() {
        column = column * 26 + u32::from(ch.to_ascii_uppercase()) - u32::from(b'A') + 1;
    }
    let Ok(row) = digits.parse::<u32>() else {
        return false;
    };
    column <= 16_384 && (1..=MAX_ROWS).contains(&u64::from(row))
}

/// `R1C1`: the other way Excel reads a cell.
fn looks_like_r1c1(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix('r') else {
        return false;
    };
    let Some((rows, cols)) = rest.split_once('c') else {
        return false;
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits(rows) && digits(cols)
}

/// The style index for a column's numbers. `Decimals(0)` and `Id` share the
/// built-in `0`, and two decimals is the built-in `0.00`.
fn number_style(format: Format) -> u32 {
    match format {
        Format::General => 0,
        Format::Id => STYLE_ID,
        Format::Decimals(0) => STYLE_ID,
        Format::Decimals(1) => STYLE_ONE_DECIMAL,
        Format::Decimals(2) => STYLE_TWO_DECIMALS,
        Format::Decimals(3) => STYLE_THREE_DECIMALS,
        Format::Decimals(4) => STYLE_FOUR_DECIMALS,
        Format::Decimals(5) => STYLE_FIVE_DECIMALS,
        Format::Decimals(_) => STYLE_SIX_DECIMALS,
    }
}

/// A number as Rust prints it shortest, in exponent form when the plain
/// form would be very long.
fn number_text(value: f64) -> String {
    let plain = format!("{value}");
    if plain.len() > 24 {
        format!("{value:e}")
    } else {
        plain
    }
}

/// The letters Excel names a column by, counting from 0.
fn column_name(index: usize) -> String {
    let mut text = String::new();
    let mut n = index.saturating_add(1);
    while n > 0 {
        let digit = u8::try_from((n - 1) % 26).unwrap_or(0);
        text.push(char::from(b'A' + digit));
        n = (n - 1) / 26;
    }
    text.chars().rev().collect()
}

/// Where a sheet's rows land, once its title, notes, headings and rows are
/// counted, and what its table is called.
struct Plan<'a> {
    sheet: &'a Sheet,
    name: String,
    headings: Vec<String>,
    /// The table's `displayName`; `None` when there is no table.
    table: Option<String>,
    /// The row of the headings, or 0 when the sheet has none.
    header_row: u64,
    /// The row of the first data row; only read when there are rows.
    first_row: u64,
    /// The last row anything is written on, 0 for an empty sheet.
    last_row: u64,
    /// How many columns the sheet uses, title and notes included.
    width: usize,
}

fn plan_sheet<'a>(
    sheet: &'a Sheet,
    name: String,
    taken_tables: &mut BTreeSet<String>,
) -> Result<Plan<'a>> {
    if sheet.columns.len() > MAX_COLUMNS {
        return Err(Error::InvalidInput(format!(
            "sheet '{name}' has {} columns, more than Excel's {MAX_COLUMNS}",
            sheet.columns.len()
        )));
    }

    let mut next: u64 = 1;
    if sheet.title.is_some() {
        next += 1;
    }
    next += sheet.notes.len() as u64;
    if sheet.title.is_some() || !sheet.notes.is_empty() {
        next += 1; // the blank row under the title and notes
    }
    let header_row = if sheet.columns.is_empty() {
        0
    } else {
        let row = next;
        next += 1;
        row
    };
    let first_row = next;
    let rows = sheet.rows.len() as u64;
    let last_row = if rows == 0 {
        next.saturating_sub(1)
    } else {
        next.saturating_add(rows).saturating_sub(1)
    };
    if last_row > MAX_ROWS {
        return Err(Error::InvalidInput(format!(
            "sheet '{name}' needs {last_row} rows, more than Excel's {MAX_ROWS}"
        )));
    }

    let width = if sheet.columns.is_empty() {
        usize::from(sheet.title.is_some() || !sheet.notes.is_empty())
    } else {
        sheet.columns.len()
    };
    let headings = column_names(&sheet.columns);
    let table = if headings.is_empty() || sheet.rows.is_empty() {
        None
    } else {
        Some(unique_table_name(&name, taken_tables))
    };

    Ok(Plan {
        sheet,
        name,
        headings,
        table,
        header_row,
        first_row,
        last_row,
        width,
    })
}

/// A link a cell makes to another sheet, and the cell it sits in.
struct Hyperlink {
    at: String,
    location: String,
}

/// The links one sheet makes; a link to a sheet that is not there stays text.
struct Links<'a> {
    names: &'a [String],
    found: Vec<Hyperlink>,
}

impl Links<'_> {
    fn target(&self, sheet: usize) -> Option<String> {
        self.names.get(sheet).cloned()
    }

    fn add(&mut self, at: &str, target: &str) {
        // Excel doubles a quote in a sheet name it quotes.
        let location = format!("'{}'!A1", target.replace('\'', "''"));
        self.found.push(Hyperlink {
            at: at.to_string(),
            location,
        });
    }
}

fn write_sheet(
    part: &mut Part<'_>,
    plan: &Plan<'_>,
    names: &[String],
    strings: &mut Strings,
    index: usize,
) -> Result<()> {
    let sheet = plan.sheet;
    let letters: Vec<String> = (0..plan.width).map(column_name).collect();
    let widths = column_widths(plan);
    let frozen_columns = sheet.frozen_columns.min(plan.width);
    let frozen_rows = plan.header_row;
    let mut links = Links {
        names,
        found: Vec::new(),
    };

    part.put(XML_DECL)?;
    part.put(r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#)?;
    // fitToPage is what makes pageSetup's fitToWidth take effect.
    part.put(r#"<sheetPr><pageSetUpPr fitToPage="1"/></sheetPr>"#)?;

    let dimension = if plan.last_row == 0 {
        "A1".to_string()
    } else {
        let last = column_name(plan.width.max(1) - 1);
        format!("A1:{last}{}", plan.last_row)
    };
    write!(part, r#"<dimension ref="{dimension}"/>"#)?;

    part.put(r#"<sheetViews><sheetView workbookViewId="0""#)?;
    if index == 0 {
        part.put(r#" tabSelected="1""#)?;
    }
    part.put(">")?;
    if frozen_rows > 0 || frozen_columns > 0 {
        let top_left = format!("{}{}", column_name(frozen_columns), frozen_rows + 1);
        let active = match (frozen_rows > 0, frozen_columns > 0) {
            (true, true) => "bottomRight",
            (true, false) => "bottomLeft",
            (false, true) => "topRight",
            (false, false) => "topLeft",
        };
        part.put("<pane")?;
        if frozen_columns > 0 {
            write!(part, r#" xSplit="{frozen_columns}""#)?;
        }
        if frozen_rows > 0 {
            write!(part, r#" ySplit="{frozen_rows}""#)?;
        }
        write!(
            part,
            r#" topLeftCell="{top_left}" activePane="{active}" state="frozen"/>"#
        )?;
        write!(
            part,
            r#"<selection pane="{active}" activeCell="{top_left}" sqref="{top_left}"/>"#
        )?;
    }
    part.put("</sheetView></sheetViews>")?;
    part.put(r#"<sheetFormatPr defaultRowHeight="15"/>"#)?;

    if !widths.is_empty() {
        part.put("<cols>")?;
        for (index, width) in widths.iter().enumerate() {
            let n = index + 1;
            write!(
                part,
                r#"<col min="{n}" max="{n}" width="{width}" customWidth="1"/>"#
            )?;
        }
        part.put("</cols>")?;
    }

    part.put("<sheetData>")?;
    let mut row: u64 = 1;
    if let Some(title) = &sheet.title {
        write_text_row(part, row, title, STYLE_TITLE, strings)?;
        row += 1;
    }
    for note in &sheet.notes {
        write_text_row(part, row, note, STYLE_NOTE, strings)?;
        row += 1;
    }

    if plan.header_row > 0 {
        write!(part, r#"<row r="{h}">"#, h = plan.header_row)?;
        for (letter, heading) in letters.iter().zip(&plan.headings) {
            let text = cell_text(heading);
            let shared = strings.intern(&text)?;
            write!(
                part,
                r#"<c r="{letter}{h}" s="{STYLE_HEADING}" t="s"><v>{shared}</v></c>"#,
                h = plan.header_row
            )?;
        }
        part.put("</row>")?;
    }

    for (offset, cells) in sheet.rows.iter().enumerate() {
        let row = plan.first_row.saturating_add(offset as u64);
        write!(part, r#"<row r="{row}">"#)?;
        for (column, cell) in cells.iter().enumerate() {
            let (Some(letter), Some(number_format)) = (
                letters.get(column),
                sheet.columns.get(column).map(|c| c.format),
            ) else {
                continue;
            };
            let at = format!("{letter}{row}");
            write_cell(part, &at, cell, number_format, strings, &mut links)?;
        }
        part.put("</row>")?;
    }
    part.put("</sheetData>")?;

    if !links.found.is_empty() {
        part.put("<hyperlinks>")?;
        for link in &links.found {
            write!(
                part,
                r#"<hyperlink ref="{}" location="{}"/>"#,
                escaped(&link.at),
                escaped(&link.location)
            )?;
        }
        part.put("</hyperlinks>")?;
    }

    part.put(
        r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>"#,
    )?;
    part.put(r#"<pageSetup orientation="landscape" fitToWidth="1" fitToHeight="0"/>"#)?;
    if plan.table.is_some() {
        part.put(r#"<tableParts count="1"><tablePart r:id="rId1"/></tableParts>"#)?;
    }
    part.put("</worksheet>")?;
    Ok(())
}

/// A row of one text cell in column A: the title, or a note.
fn write_text_row(
    part: &mut Part<'_>,
    row: u64,
    text: &str,
    style: u32,
    strings: &mut Strings,
) -> Result<()> {
    let shared = strings.intern(&cell_text(text))?;
    write!(
        part,
        r#"<row r="{row}"><c r="A{row}" s="{style}" t="s"><v>{shared}</v></c></row>"#
    )?;
    Ok(())
}

fn write_cell(
    part: &mut Part<'_>,
    at: &str,
    cell: &Cell,
    format: Format,
    strings: &mut Strings,
    links: &mut Links<'_>,
) -> Result<()> {
    match cell {
        Cell::Empty => Ok(()),
        Cell::Text(text) => {
            let shared = strings.intern(&cell_text(text))?;
            write!(part, r#"<c r="{at}" t="s"><v>{shared}</v></c>"#)?;
            Ok(())
        }
        Cell::Number(value) => {
            if !value.is_finite() {
                return Ok(());
            }
            write_number(part, at, &number_text(*value), number_style(format))
        }
        Cell::Integer(value) => {
            if value.unsigned_abs() > EXACT_INTEGER {
                // Excel would round it, so it goes in as text.
                let shared = strings.intern(&value.to_string())?;
                write!(part, r#"<c r="{at}" t="s"><v>{shared}</v></c>"#)?;
                return Ok(());
            }
            write_number(part, at, &value.to_string(), number_style(format))
        }
        Cell::Flag(value) => {
            write!(part, r#"<c r="{at}" t="b"><v>{}</v></c>"#, u8::from(*value))?;
            Ok(())
        }
        Cell::Link { text, sheet } => {
            let shared = strings.intern(&cell_text(text))?;
            match links.target(*sheet) {
                Some(target) => {
                    write!(
                        part,
                        r#"<c r="{at}" s="{STYLE_LINK}" t="s"><v>{shared}</v></c>"#
                    )?;
                    links.add(at, &target);
                }
                None => write!(part, r#"<c r="{at}" t="s"><v>{shared}</v></c>"#)?,
            }
            Ok(())
        }
    }
}

fn write_number(part: &mut Part<'_>, at: &str, text: &str, style: u32) -> Result<()> {
    if style == 0 {
        write!(part, r#"<c r="{at}"><v>{text}</v></c>"#)?;
    } else {
        write!(part, r#"<c r="{at}" s="{style}"><v>{text}</v></c>"#)?;
    }
    Ok(())
}

/// Column widths in characters: the longest text in the column, the heading
/// with room for its filter button, between 8 and 60. The title and the notes
/// don't count: they run over the empty cells beside them.
fn column_widths(plan: &Plan<'_>) -> Vec<usize> {
    let mut widths = vec![8usize; plan.width];
    let sheet = plan.sheet;
    for (column, heading) in plan.headings.iter().enumerate() {
        bump(&mut widths, column, heading.chars().count() + 3);
    }
    for cells in &sheet.rows {
        for (column, cell) in cells.iter().enumerate() {
            bump(&mut widths, column, cell_width(cell));
        }
    }
    for width in &mut widths {
        *width = (*width).clamp(8, 60);
    }
    widths
}

fn bump(widths: &mut [usize], column: usize, width: usize) {
    if let Some(existing) = widths.get_mut(column) {
        *existing = (*existing).max(width);
    }
}

fn cell_width(cell: &Cell) -> usize {
    match cell {
        Cell::Empty => 0,
        Cell::Text(text) => text.chars().count(),
        Cell::Link { text, .. } => text.chars().count(),
        Cell::Number(value) => number_text(*value).chars().count(),
        Cell::Integer(value) => value.to_string().chars().count(),
        Cell::Flag(_) => 5,
    }
}

/// The table of a sheet: its columns and the range the headings and rows
/// cover, exactly.
fn write_table(part: &mut Part<'_>, plan: &Plan<'_>, number: usize) -> Result<()> {
    let Some(name) = plan.table.as_deref() else {
        return Ok(());
    };
    let last = column_name(plan.width.max(1) - 1);
    let area = format!("A{}:{last}{}", plan.header_row, plan.last_row);
    let name = escaped(name);

    part.put(XML_DECL)?;
    write!(
        part,
        r#"<table xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" id="{number}" name="{name}" displayName="{name}" ref="{area}" totalsRowShown="0">"#
    )?;
    write!(part, r#"<autoFilter ref="{area}"/>"#)?;
    write!(part, r#"<tableColumns count="{}">"#, plan.headings.len())?;
    for (index, heading) in plan.headings.iter().enumerate() {
        write!(
            part,
            r#"<tableColumn id="{}" name="{}"/>"#,
            index + 1,
            escaped(heading)
        )?;
    }
    part.put("</tableColumns>")?;
    part.put(r#"<tableStyleInfo name="TableStyleMedium2" showFirstColumn="0" showLastColumn="0" showRowStripes="1" showColumnStripes="0"/>"#)?;
    part.put("</table>")?;
    Ok(())
}

fn sheet_rels(part: &mut Part<'_>, number: usize) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    )?;
    write!(
        part,
        r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/table" Target="../tables/table{number}.xml"/>"#
    )?;
    part.put("</Relationships>")?;
    Ok(())
}

fn content_types(part: &mut Part<'_>, plans: &[Plan<'_>]) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#)?;
    part.put(r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#)?;
    part.put(r#"<Default Extension="xml" ContentType="application/xml"/>"#)?;
    part.put(r#"<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>"#)?;
    part.put(r#"<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>"#)?;
    part.put(r#"<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>"#)?;
    part.put(r#"<Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>"#)?;
    part.put(r#"<Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/>"#)?;
    for (index, plan) in plans.iter().enumerate() {
        let number = index + 1;
        write!(
            part,
            r#"<Override PartName="/xl/worksheets/sheet{number}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        )?;
        if plan.table.is_some() {
            write!(
                part,
                r#"<Override PartName="/xl/tables/table{number}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml"/>"#
            )?;
        }
    }
    part.put("</Types>")?;
    Ok(())
}

fn root_rels(part: &mut Part<'_>) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    )?;
    part.put(r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>"#)?;
    part.put(r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>"#)?;
    part.put(r#"<Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/>"#)?;
    part.put("</Relationships>")?;
    Ok(())
}

/// No dates: the same book must give the same bytes whenever it is written.
fn core_props(part: &mut Part<'_>) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:creator>rvt-rs</dc:creator></cp:coreProperties>"#)?;
    Ok(())
}

fn app_props(part: &mut Part<'_>) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(r#"<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><Application>rvt-rs</Application></Properties>"#)?;
    Ok(())
}

fn workbook_xml(part: &mut Part<'_>, plans: &[Plan<'_>]) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#)?;
    part.put(r#"<bookViews><workbookView xWindow="0" yWindow="0" windowWidth="28800" windowHeight="18000" activeTab="0"/></bookViews>"#)?;
    part.put("<sheets>")?;
    for (index, plan) in plans.iter().enumerate() {
        let id = index + 1;
        write!(
            part,
            r#"<sheet name="{}" sheetId="{id}" r:id="rId{id}"/>"#,
            escaped(&plan.name)
        )?;
    }
    part.put("</sheets>")?;

    // The headings repeat on every printed page: print titles name the rows.
    if plans.iter().any(|plan| plan.header_row > 0) {
        part.put("<definedNames>")?;
        for (index, plan) in plans.iter().enumerate() {
            if plan.header_row == 0 {
                continue;
            }
            let range = format!(
                "'{}'!$1:${}",
                plan.name.replace('\'', "''"),
                plan.header_row
            );
            write!(
                part,
                r#"<definedName name="_xlnm.Print_Titles" localSheetId="{index}">{}</definedName>"#,
                escaped(&range)
            )?;
        }
        part.put("</definedNames>")?;
    }
    part.put(r#"<calcPr calcId="191029"/>"#)?;
    part.put("</workbook>")?;
    Ok(())
}

fn workbook_rels(part: &mut Part<'_>, sheets: usize) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    )?;
    for index in 0..sheets {
        let id = index + 1;
        write!(
            part,
            r#"<Relationship Id="rId{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{id}.xml"/>"#
        )?;
    }
    let styles = sheets + 1;
    let strings = sheets + 2;
    write!(
        part,
        r#"<Relationship Id="rId{styles}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>"#
    )?;
    write!(
        part,
        r#"<Relationship Id="rId{strings}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>"#
    )?;
    part.put("</Relationships>")?;
    Ok(())
}

/// The fixed list of styles: everything a sheet can ask for, and nothing more.
fn styles_xml(part: &mut Part<'_>) -> Result<()> {
    part.put(XML_DECL)?;
    part.put(r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#)?;
    part.put(r#"<numFmts count="5"><numFmt numFmtId="164" formatCode="0.0"/><numFmt numFmtId="165" formatCode="0.000"/><numFmt numFmtId="166" formatCode="0.0000"/><numFmt numFmtId="167" formatCode="0.00000"/><numFmt numFmtId="168" formatCode="0.000000"/></numFmts>"#)?;
    part.put(r#"<fonts count="5">"#)?;
    part.put(
        r#"<font><sz val="11"/><color theme="1"/><name val="Calibri"/><family val="2"/></font>"#,
    )?;
    part.put(r#"<font><b/><sz val="16"/><color theme="1"/><name val="Calibri"/><family val="2"/></font>"#)?;
    part.put(r#"<font><sz val="11"/><color rgb="FF595959"/><name val="Calibri"/><family val="2"/></font>"#)?;
    // Only Excel draws a table's own style, so the headings carry their colours
    // themselves: white on dark blue.
    part.put(r#"<font><b/><sz val="11"/><color rgb="FFFFFFFF"/><name val="Calibri"/><family val="2"/></font>"#)?;
    part.put(r#"<font><u/><sz val="11"/><color rgb="FF0563C1"/><name val="Calibri"/><family val="2"/></font>"#)?;
    part.put("</fonts>")?;
    part.put(r#"<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FF1F4E78"/><bgColor indexed="64"/></patternFill></fill></fills>"#)?;
    part.put(r#"<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>"#)?;
    part.put(r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#)?;
    part.put(r#"<cellXfs count="12">"#)?;
    part.put(r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>"#)?;
    part.put(r#"<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>"#)?;
    part.put(r#"<xf numFmtId="0" fontId="2" fillId="0" borderId="0" xfId="0" applyFont="1"/>"#)?;
    part.put(r#"<xf numFmtId="0" fontId="3" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/>"#)?;
    part.put(r#"<xf numFmtId="0" fontId="4" fillId="0" borderId="0" xfId="0" applyFont="1"/>"#)?;
    part.put(
        r#"<xf numFmtId="1" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put(
        r#"<xf numFmtId="2" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put(
        r#"<xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put(
        r#"<xf numFmtId="165" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put(
        r#"<xf numFmtId="166" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put(
        r#"<xf numFmtId="167" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put(
        r#"<xf numFmtId="168" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>"#,
    )?;
    part.put("</cellXfs>")?;
    part.put(
        r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>"#,
    )?;
    part.put("</styleSheet>")?;
    Ok(())
}

fn shared_strings(part: &mut Part<'_>, strings: &Strings) -> Result<()> {
    part.put(XML_DECL)?;
    write!(
        part,
        r#"<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="{}" uniqueCount="{}">"#,
        strings.count,
        strings.items.len()
    )?;
    for item in &strings.items {
        if needs_space(item) {
            write!(
                part,
                r#"<si><t xml:space="preserve">{}</t></si>"#,
                escaped(item)
            )?;
        } else {
            write!(part, r#"<si><t>{}</t></si>"#, escaped(item))?;
        }
    }
    part.put("</sst>")?;
    Ok(())
}

pub(super) fn write(book: &Book) -> Result<Vec<u8>> {
    // An empty book still opens: one sheet, named Empty, with nothing on it.
    let fallback = Sheet {
        name: "Empty".to_string(),
        ..Sheet::default()
    };
    let sheets: Vec<&Sheet> = if book.sheets.is_empty() {
        vec![&fallback]
    } else {
        book.sheets.iter().collect()
    };

    // Names and rows are settled before any sheet is written: links and the
    // workbook's list of sheets use the final names.
    let mut taken_sheets: BTreeSet<String> = BTreeSet::new();
    taken_sheets.insert("history".to_string());
    let mut taken_tables: BTreeSet<String> = BTreeSet::new();
    let mut names: Vec<String> = Vec::new();
    let mut plans: Vec<Plan<'_>> = Vec::new();
    for &sheet in &sheets {
        let name = unique_sheet_name(&sheet.name, &mut taken_sheets);
        let plan = plan_sheet(sheet, name, &mut taken_tables)?;
        names.push(plan.name.clone());
        plans.push(plan);
    }

    let mut zip = Zip::new();
    let mut strings = Strings::default();

    zip.add("[Content_Types].xml", |part| content_types(part, &plans))?;
    zip.add("_rels/.rels", root_rels)?;
    zip.add("docProps/core.xml", core_props)?;
    zip.add("docProps/app.xml", app_props)?;
    zip.add("xl/workbook.xml", |part| workbook_xml(part, &plans))?;
    zip.add("xl/_rels/workbook.xml.rels", |part| {
        workbook_rels(part, plans.len())
    })?;
    zip.add("xl/styles.xml", styles_xml)?;

    for (index, plan) in plans.iter().enumerate() {
        let number = index + 1;
        let sheet = format!("xl/worksheets/sheet{number}.xml");
        zip.add(&sheet, |part| {
            write_sheet(part, plan, &names, &mut strings, index)
        })?;
        if plan.table.is_some() {
            let rels = format!("xl/worksheets/_rels/sheet{number}.xml.rels");
            zip.add(&rels, |part| sheet_rels(part, number))?;
            let table = format!("xl/tables/table{number}.xml");
            zip.add(&table, |part| write_table(part, plan, number))?;
        }
    }

    zip.add("xl/sharedStrings.xml", |part| {
        shared_strings(part, &strings)
    })?;
    zip.finish()
}
