//! RE-543: reinforcing bars, each along its own centre line, as Revit's own IFC4 exports
//! write them.
//!
//! The counts, names and GlobalIds are those of Revit 2024's own export of `rst_basic`'s
//! 2024 save. The 2023 save holds the same bars.
//!
//! And #1829: `ExportOptions::no_reinforcement` leaves them out, and nothing else.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The STEP text of `file`'s export, and how many bar elements it left out for want of a
/// centre line.
fn export(file: &str) -> Option<(String, usize)> {
    let mut rf = open(file)?;
    Some(run(
        &mut rf,
        false,
        "element_record_rebar_without_centre_line",
    ))
}

fn open(file: &str) -> Option<RevitFile> {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    Some(RevitFile::open(&path).expect("open"))
}

/// The STEP text of an export of `rf`, and how many elements it left out for `reason`.
fn run(rf: &mut RevitFile, no_reinforcement: bool, reason: &str) -> (String, usize) {
    let options = ExportOptions::default().with_no_reinforcement(no_reinforcement);
    let run = run_export(rf, &options).expect("export");
    let left_out = run
        .diagnostics
        .skipped
        .iter()
        .filter(|item| item.reason == reason)
        .map(|item| item.count)
        .sum();
    (write_step(&run.model), left_out)
}

/// The entity and GlobalId of everything in `step` that has one, but for the relations and
/// the sets of properties and quantities, which say something of the rest.
fn rooted(step: &str) -> BTreeSet<(&str, &str)> {
    step.lines()
        .filter_map(|line| {
            let (entity, rest) = line.split_once('=')?.1.split_once("('")?;
            let (id, _) = rest.split_once("',#")?;
            let says = ["IFCREL", "IFCPROPERTYSET", "IFCELEMENTQUANTITY"];
            (id.len() == 22 && !says.iter().any(|start| entity.starts_with(start)))
                .then_some((entity, id))
        })
        .collect()
}

fn count(step: &str, entity: &str) -> usize {
    let start = format!("={entity}(");
    step.lines().filter(|line| line.contains(&start)).count()
}

#[test]
fn rst_basic_2023_bars_are_revits() {
    let Some((step, left_out)) = export("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    assert_eq!(count(&step, "IFCREINFORCINGBAR"), 3680);
    assert_eq!(count(&step, "IFCREINFORCINGBARTYPE"), 2);
    assert_eq!(count(&step, "IFCSWEPTDISKSOLID"), 3680);
    assert_eq!(left_out, 0);
    // 80 sets of several bars laid by hand and 44 area reinforcements.
    assert_eq!(count(&step, "IFCGROUP"), 124);
    let holds = |text: &str| step.lines().any(|line| line.contains(text));
    let stirrup = "Rebar Bar:Structural Rebar 1 : Shape Stirrup - T1:1372293";
    // The first bar of a set, the group of the set, and the type.
    for text in [
        format!("=IFCREINFORCINGBAR('31MTlAyHT60PqHnpk3Izzm',#5,'{stirrup}: 1',$,"),
        "=IFCGROUP('31MTlAyHT60PqHnpw3Izzm',#5,'Rebar Bar:Structural Rebar 1',$,".to_string(),
        "=IFCREINFORCINGBARTYPE('1pnu8ZRnrDOhmFNA5XVz6B',#5,'Structural Rebar 1',$,".to_string(),
        "=IFCGROUP('1pnu8ZRnrDOhmFNA5XVz6E',#5,'Structural Area Reinforcement:".to_string(),
    ] {
        assert!(holds(&text), "no {text}");
    }
    // Its bent line starts and ends straight, with a radius of 4 mm.
    assert!(holds("IFCARCINDEX((14,15,16)),IFCLINEINDEX((16,17))),.F.)"));
    assert!(holds("=IFCSWEPTDISKSOLID(") && holds(",0.004000,$,$,$);"));
}

/// A file from before Revit 2023 saves no line for its bars, so none is written and all
/// are counted.
#[test]
fn rst_basic_2019_bars_are_left_out() {
    let Some((step, left_out)) = export("2019-rst_basic_sample_project.rvt") else {
        return;
    };
    assert_eq!(count(&step, "IFCREINFORCINGBAR"), 0);
    assert_eq!(left_out, 346);
}

/// Without its bars an export has everything else that it had, and says how many bar
/// elements it left out. The same handle gives them back.
#[test]
fn rst_basic_2023_without_its_bars_is_the_rest() {
    let Some(mut rf) = open("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let reason = "element_record_reinforcement_off";
    let (with, none) = run(&mut rf, false, reason);
    let (without, left_out) = run(&mut rf, true, reason);
    assert_eq!((none, left_out), (0, 346));
    assert_eq!(count(&without, "IFCREINFORCINGBAR"), 0);

    let (with_ids, without_ids) = (rooted(&with), rooted(&without));
    let lost: BTreeSet<&str> = with_ids
        .difference(&without_ids)
        .map(|(entity, _)| *entity)
        .collect();
    let bars = ["IFCGROUP", "IFCREINFORCINGBAR", "IFCREINFORCINGBARTYPE"];
    assert_eq!(lost, BTreeSet::from(bars));
    assert_eq!(without_ids.difference(&with_ids).count(), 0);
    assert_eq!(with_ids.len() - without_ids.len(), 3680 + 2 + 124);

    let (again, none) = run(&mut rf, false, reason);
    assert_eq!((rooted(&again), none), (with_ids, 0));
}
