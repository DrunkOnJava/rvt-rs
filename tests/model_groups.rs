//! RE-599 (#2495): a model group is an `IfcGroup` of what it holds, as in Revit's own IFC4
//! exports of the same projects.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding BIM4LCA / Nordic LCA
//! `ARK_NordicLCA_Office_Concrete_As-Built.rvt` (Revit 2024; CC BY-SA 4.0,
//! <https://cris.vtt.fi/en/publications/bim-files-to-download/>), and `RVT_SAMPLE_PROJECTS_DIR`
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How many elements, openings and other groups a group holds.
type Held = [usize; 3];

/// Each model group of `file`'s export by its GlobalId: its name and what it holds.
fn model_groups(folder: &str, file: &str) -> Option<BTreeMap<String, (String, Held)>> {
    let Some(dir) = std::env::var_os(folder).map(PathBuf::from) else {
        eprintln!("skipping: {folder} is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
    let step = write_step(&export.model);
    let lines: BTreeMap<&str, &str> = step
        .lines()
        .filter_map(|line| line.strip_prefix('#')?.split_once('='))
        .collect();
    let mut groups = BTreeMap::new();
    for line in lines.values() {
        if !line.starts_with("IFCRELASSIGNSTOGROUP(") {
            continue;
        }
        // The owner history, what it holds, then the group.
        let ids: Vec<&str> = line
            .split('#')
            .skip(1)
            .map(|text| {
                text.split(|c: char| !c.is_ascii_digit())
                    .next()
                    .unwrap_or("")
            })
            .collect();
        let [_, members @ .., group] = ids.as_slice() else {
            continue;
        };
        let text: Vec<&str> = lines[group].split('\'').collect();
        if text[0] != "IFCGROUP(" || !text[3].starts_with("Model Group:") {
            continue;
        }
        let mut held = [0; 3];
        for member in members {
            let kind = match lines[member].split('(').next() {
                Some("IFCOPENINGELEMENT") => 1,
                Some("IFCGROUP") => 2,
                _ => 0,
            };
            held[kind] += 1;
        }
        groups.insert(text[1].to_string(), (text[3].to_string(), held));
    }
    Some(groups)
}

/// Revit's GlobalId of each of the office's groups, with what it holds. In Revit's export two of
/// them, those of 68 elements that end in `c8H` and `cD8`, have one opening less: it has no
/// opening where rvt-rs writes the one of 1815871 and that of 1892067.
#[test]
fn nordic_office_groups_hold_what_revits_do() {
    let file = "ARK_NordicLCA_Office_Concrete_As-Built.rvt";
    let Some(groups) = model_groups("RVT_NORDIC_LCA_DIR", file) else {
        return;
    };
    let held: BTreeMap<&str, Held> = groups
        .iter()
        .map(|(global_id, (_, held))| (global_id.as_str(), *held))
        .collect();
    let revit = BTreeMap::from([
        ("0F1LBg1grFoezdxqV4kIjI", [431, 24, 0]),
        ("0fcLrK_$PEx9LbnFtS4Qdu", [12, 0, 0]),
        ("0tFV_exj55YRZRVXCr6imp", [435, 25, 0]),
        ("1ajpe7oFr3yfBMgdVSMXeb", [84, 0, 0]),
        ("1ajpe7oFr3yfBMgdVSMXgh", [84, 0, 0]),
        ("1ajpe7oFr3yfBMgdVSMXqt", [83, 0, 0]),
        ("1ajpe7oFr3yfBMgdVSMc8H", [68, 6, 0]),
        ("1ajpe7oFr3yfBMgdVSMcAG", [456, 25, 0]),
        ("1ajpe7oFr3yfBMgdVSMcD8", [68, 6, 0]),
        ("2Vb5rA_q9B5B5D3$j3rHEI", [68, 6, 0]),
    ]);
    assert_eq!(held, revit);
    assert_eq!(
        groups["1ajpe7oFr3yfBMgdVSMXqt"].0,
        "Model Group:2.kerros_Ikkunat:1458971"
    );
}

/// An array of arrays: three groups hold four others each.
#[test]
fn rac_basic_groups_hold_groups() {
    let file = "2023-racbasicsampleproject.rvt";
    let Some(groups) = model_groups("RVT_SAMPLE_PROJECTS_DIR", file) else {
        return;
    };
    assert_eq!(groups.len(), 21);
    let outer: Vec<&(String, Held)> = groups.values().filter(|(_, held)| held[2] > 0).collect();
    assert_eq!(outer.len(), 3);
    assert!(outer.iter().all(|(_, held)| *held == [0, 0, 4]));
    assert_eq!(
        groups["3LY1kdnlj6bgwyZNgs$1ae"].0,
        "Model Group:Array Group 2:800331"
    );
}
