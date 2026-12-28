//! The schedules saved in a project, in the workbook (RE-652): the Planting Schedule of Autodesk's
//! sample house, on its saves by Revit 2019 to 2023.
//!
//! Revit saved the counts of its rows as text: 8, 1, 1, 2, 2, 1 and 1. The type marks and the names
//! are parameters that can be edited, whose text it doesn't save, so they come from the plants' types.
//!
//! Run against `RVT_SAMPLE_PROJECTS_DIR` (tools/fetch-autodesk-samples.sh). Absent files skip locally
//! and fail under `RVT_REQUIRE_CORPUS=1`, which CI sets.

use rvt::RevitFile;
use rvt::ifc::IfcModel;
use rvt::workbook::{WorkbookOptions, workbook_lossy};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::PathBuf;

const FILES: [&str; 5] = [
    "2019-rac_basic_sample_project.rvt",
    "2020-racbasicsampleproject.rvt",
    "2021-racbasicsampleproject.rvt",
    "2022-racbasicsampleproject.rvt",
    "2023-racbasicsampleproject.rvt",
];

const ROWS: [[&str; 3]; 8] = [
    ["Type Mark", "Common Name", "Count"],
    ["T1", "Honey Locust", "8"],
    ["T2", "Hawthorn", "1"],
    ["T3", "Large Tooth Aspen", "1"],
    ["T4", "Red Maple", "2"],
    ["T5", "Scarlet Oak", "2"],
    ["T6", "Red Ash", "1"],
    ["T7", "Lombardy Poplar", "1"],
];

/// The parts of a workbook by name. The sizes are in the header before each part.
fn parts(archive: &[u8]) -> BTreeMap<String, String> {
    let number = |at: usize, len: usize| {
        let bytes = archive[at..at + len].iter().rev();
        bytes.fold(0, |sum, byte| (sum << 8) | usize::from(*byte))
    };
    let mut parts = BTreeMap::new();
    let mut at = 0;
    while archive[at..].starts_with(b"PK\x03\x04") {
        let (packed, name) = (number(at + 18, 4), number(at + 26, 2));
        let data = at + 30 + name + number(at + 28, 2);
        let mut text = String::new();
        flate2::read::DeflateDecoder::new(&archive[data..data + packed])
            .read_to_string(&mut text)
            .expect("a part is deflated text");
        let name = String::from_utf8_lossy(&archive[at + 30..at + 30 + name]).into_owned();
        parts.insert(name, text);
        at = data + packed;
    }
    parts
}

fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let rest = text.split_once(from).map_or("", |(_, rest)| rest);
    rest.split_once(to).map_or("", |(inside, _)| inside)
}

/// A sheet's rows, with the text of each cell.
fn rows(sheet: &str, texts: &[&str]) -> Vec<Vec<String>> {
    let cell = |cell: &str| {
        let value = between(cell, "<v>", "</v>");
        if cell.contains(r#"t="s""#) {
            texts[value.parse::<usize>().expect("the number of a text")].to_string()
        } else {
            value.to_string()
        }
    };
    let rows = sheet.split("<row ").skip(1);
    rows.map(|row| row.split("<c ").skip(1).map(cell).collect())
        .collect()
}

#[test]
fn the_planting_schedule_has_the_rows_of_revits_own_table() {
    let strict = std::env::var_os("RVT_REQUIRE_CORPUS").is_some();
    let dir = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from);
    let absent = |file: &&str| !dir.as_ref().is_some_and(|dir| dir.join(file).is_file());
    let missing: Vec<&str> = FILES.into_iter().filter(absent).collect();
    if !missing.is_empty() {
        assert!(
            !strict,
            "RVT_REQUIRE_CORPUS is set, and there is no {missing:?}"
        );
        eprintln!("skipping: there is no {missing:?} in RVT_SAMPLE_PROJECTS_DIR");
        return;
    }
    for file in FILES {
        let path = dir.as_ref().expect("checked above").join(file);
        let mut project = RevitFile::open(path).expect("the project opens");
        // Without the elements of an export, the workbook has the saved schedules alone.
        let workbook = workbook_lossy(&mut project, &IfcModel::default(), &WorkbookOptions::new())
            .expect("the workbook is written");
        let parts = parts(&workbook.value);
        let shared = parts["xl/sharedStrings.xml"].split("<si>").skip(1);
        let texts: Vec<&str> = shared
            .map(|text| between(text, "<t", "</t>"))
            .map(|text| text.split_once('>').map_or("", |(_, text)| text))
            .collect();
        let schedule = parts
            .iter()
            .filter(|(name, _)| name.starts_with("xl/worksheets/sheet"))
            .map(|(_, sheet)| rows(sheet, &texts))
            .find(|rows| rows[0] == ["Planting Schedule"])
            .unwrap_or_else(|| panic!("{file}: no Planting Schedule in {texts:?}"));
        let table = &schedule[schedule.len() - ROWS.len()..];
        assert_eq!(table, ROWS, "{file}");
    }
}
