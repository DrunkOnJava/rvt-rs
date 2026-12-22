//! RE-537 (#1444): a structural beam system is an `IfcElementAssembly` that holds its
//! beams, as in Revit's own IFC4 export of the same project's 2024 save.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The ids a STEP line refers to, in order.
fn references(line: &str) -> Vec<&str> {
    line.split('#')
        .skip(1)
        .map(|text| {
            let end = text.find(|c: char| !c.is_ascii_digit());
            &text[..end.unwrap_or(text.len())]
        })
        .collect()
}

/// Checks `rst_basic`'s 16 beam systems and their 198 beams in the export of `file`.
fn rst_basic_beam_systems(file: &str) {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
    let step = write_step(&export.model);
    let lines: BTreeMap<&str, &str> = step
        .lines()
        .filter_map(|line| line.strip_prefix('#')?.split_once('='))
        .collect();
    let assemblies: BTreeSet<&str> = lines
        .iter()
        .filter(|(_, line)| line.starts_with("IFCELEMENTASSEMBLY("))
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(assemblies.len(), 16, "{file}");
    // Revit's GlobalId, name and type of the first.
    let first = "Structural Beam System:Structural Framing System";
    assert!(
        assemblies.iter().any(|id| {
            let line = lines[id];
            line.contains("('3OY_LCHU9CGP6kw34g6$ac',")
                && line.contains(&format!("'{first}:1175801',$,'{first}',"))
                && line.contains("'1175801',.NOTDEFINED.,.BEAM_GRID.)")
        }),
        "{file}"
    );
    let mut parts: Vec<&str> = Vec::new();
    let mut contained: BTreeSet<&str> = BTreeSet::new();
    for line in lines.values() {
        if line.starts_with("IFCRELAGGREGATES(") {
            // The owner history, the whole, then its parts.
            let ids = references(line);
            if assemblies.contains(ids[1]) {
                parts.extend(&ids[2..]);
            }
        } else if line.starts_with("IFCRELCONTAINEDINSPATIALSTRUCTURE(") {
            contained.extend(references(line));
        }
    }
    assert_eq!(parts.len(), 198, "{file}");
    assert!(parts.iter().all(|id| lines[id].starts_with("IFCBEAM(")));
    // A part is where its whole is, and is in no storey itself (IFC4's
    // IfcRelContainedInSpatialStructure).
    assert!(parts.iter().all(|id| !contained.contains(id)), "{file}");
}

#[test]
fn rst_basic_2019_beam_systems_hold_their_beams() {
    rst_basic_beam_systems("2019-rst_basic_sample_project.rvt");
}

#[test]
fn rst_basic_2023_beam_systems_hold_their_beams() {
    rst_basic_beam_systems("2023-rstbasicsampleproject.rvt");
}
