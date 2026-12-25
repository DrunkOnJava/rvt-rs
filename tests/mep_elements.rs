//! What Autodesk's `rme_basic` sample holds, saved by Revit 2023, as Revit 2024's own
//! IFC4 export of its 2024 save writes it: the GlobalIds, names and counts below are
//! that export's.
//!
//! RE-526 (#2400): conduits with their type, flexible ducts, and the ports of conduits
//! and their fittings, none where a conduit meets a panel. A conduit and a flexible duct
//! of a file saved before 2024 state no predefined type; their type objects do.
//!
//! RE-530 (#834): what each duct's, pipe's and circuit's port carries.
//!
//! RE-528: the 87 MEP spaces, beside the 76 rooms.
//!
//! RE-535: the names of its panels, its sketched stairs and its model text.
//!
//! RE-538: its 238 systems, as `IfcDistributionSystem`s.
//!
//! RE-541: its 51 HVAC zones.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the file
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

mod common;

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;
use std::sync::OnceLock;

/// The export's STEP text.
fn step() -> Option<&'static str> {
    static STEP: OnceLock<Option<String>> = OnceLock::new();
    STEP.get_or_init(|| {
        let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
            eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
            return None;
        };
        let path = dir.join("2023-rmebasicsampleproject.rvt");
        if !path.is_file() {
            eprintln!("skipping: 2023-rmebasicsampleproject.rvt is absent");
            return None;
        }
        let mut rf = RevitFile::open(&path).expect("open");
        let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
        Some(write_step(&export.model))
    })
    .as_deref()
}

/// The lines that write an `entity` and hold `text`.
fn lines<'s>(step: &'s str, entity: &str, text: &str) -> Vec<&'s str> {
    let start = format!("={entity}(");
    step.lines()
        .filter(|line| line.contains(&start) && line.contains(text))
        .collect()
}

#[test]
fn rme_basic_2023_conduits_and_flexible_ducts_are_revits() {
    let Some(step) = step() else {
        return;
    };
    let conduit = "Conduit without Fittings:Rigid Nonmetallic Conduit (RNC Sch 80)";
    let conduits = lines(step, "IFCCABLECARRIERSEGMENT", conduit);
    assert_eq!(conduits.len(), 20);
    assert!(conduits.iter().all(|line| line.ends_with(",$);")));
    let conduit_types = lines(step, "IFCCABLECARRIERSEGMENTTYPE", ".CONDUITSEGMENT.");
    assert_eq!(conduit_types.len(), 1);
    assert!(conduits.iter().any(|line| {
        line.contains("('2asTCmYYn3dx0cpA551qDg',") && line.contains(&format!("'{conduit}:683780'"))
    }));

    let ducts = lines(step, "IFCDUCTSEGMENT", "'Flex Duct Round:Flex - Round:");
    assert_eq!(ducts.len(), 113);
    assert!(ducts.iter().all(|line| line.ends_with(",$);")));
    let duct_types = lines(step, "IFCDUCTSEGMENTTYPE", ".FLEXIBLESEGMENT.");
    assert_eq!(duct_types.len(), 1);
    assert!(ducts.iter().any(|line| {
        line.contains("('06KwTXz657lg540QjITh$a',")
            && line.contains("'Flex Duct Round:Flex - Round:419070'")
    }));
}

#[test]
fn rme_basic_2023_conduit_ports_are_revits() {
    let Some(step) = step() else {
        return;
    };
    // Two for each of the 20 conduits but the eight ends at a panel, and 28 of their
    // fittings.
    let ports = lines(step, "IFCDISTRIBUTIONPORT", ".CABLECARRIER.");
    assert_eq!(ports.len(), 60);
    assert!(
        ports
            .iter()
            .all(|line| line.contains(".SOURCEANDSINK.,.CABLECARRIER.,.CONVEYING."))
    );
}

#[test]
fn rme_basic_2023_ports_name_their_system() {
    let Some(step) = step() else {
        return;
    };
    let ports = lines(step, "IFCDISTRIBUTIONPORT", "");
    let carrying = |system: &str| {
        let end = format!(".{system}.);");
        ports.iter().filter(|line| line.ends_with(&end)).count()
    };
    // The systems of the pipes and circuits of Revit's export.
    for system in [
        "HEATING",
        "SEWAGE",
        "DOMESTICHOTWATER",
        "DOMESTICCOLDWATER",
        "FIREPROTECTION",
        "ELECTRICAL",
        "CONVEYING",
    ] {
        assert!(carrying(system) > 0, "{system}");
    }
    let without = ports.iter().filter(|line| line.ends_with(",$);")).count();
    assert_eq!(without, 0, "every port names one");
}

#[test]
fn rme_basic_2023_spaces_are_revits() {
    let Some(step) = step() else {
        return;
    };
    assert_eq!(lines(step, "IFCSPACE", "").len(), 163);
    let kind = |kind: &str| {
        let property = format!("IFCPROPERTYSINGLEVALUE('SpaceKind',$,IFCTEXT('{kind}'),");
        common::sets_holding(step, &property)
    };
    assert_eq!((kind("mep_space"), kind("room")), (87, 76));
    // Number, name and Revit's NOTDEFINED on one of them.
    assert!(
        lines(step, "IFCSPACE", "'Leader',.ELEMENT.,.NOTDEFINED.,$)")
            .iter()
            .any(|line| line.contains("('0H0lczwkLFt9QlUmlO0LTA',") && line.contains(",'66',$,$,"))
    );
}

#[test]
fn rme_basic_2023_panels_stairs_and_model_text_have_revits_names() {
    let Some(step) = step() else {
        return;
    };
    let panel = "'M_Lighting and Appliance Panelboard - 208V MLO - Surface:EP-2:471580'";
    assert_eq!(lines(step, "IFCBUILDINGELEMENTPROXY", panel).len(), 1);
    let stair = "'Stair:Massiv - Stufen Naturstein:576198'";
    assert_eq!(lines(step, "IFCSTAIR", stair).len(), 1);
    let text = "'Model Text:Logo:577821'";
    assert_eq!(lines(step, "IFCBUILDINGELEMENTPROXY", text).len(), 1);
    for unnamed in ["'ElectricalEquipment-", "'Stair-", "'GenericModel-"] {
        assert!(!step.contains(unnamed), "{unnamed} has no name");
    }
}

#[test]
fn rme_basic_2023_systems_are_revits() {
    let Some(step) = step() else {
        return;
    };
    let systems = lines(step, "IFCDISTRIBUTIONSYSTEM", "");
    assert_eq!(systems.len(), 238);
    assert!(lines(step, "IFCSYSTEM", "").is_empty());
    let of_kind = |kind: &str| systems.iter().filter(|line| line.contains(kind)).count();
    assert_eq!(
        (of_kind(",.ELECTRICAL.)"), of_kind(",.VENTILATION.)")),
        (187, 42)
    );
    // The GlobalId, name, type and class of one of them.
    let supply = "'Mechanical Supply Air 1',$,'Supply Air',$,.VENTILATION.)";
    assert!(
        systems
            .iter()
            .any(|line| { line.contains("('2g3pwqJVH2Q89NwiSLsbmX',") && line.contains(supply) })
    );
    // Each holds its elements and, but for a circuit, its ports. The other groups are the
    // 51 zones of RE-541.
    let groups = lines(step, "IFCRELASSIGNSTOGROUP", "");
    assert_eq!(groups.len(), 238 + 51);
}

#[test]
fn rme_basic_2023_zones_are_revits() {
    let Some(step) = step() else {
        return;
    };
    let zones = lines(step, "IFCZONE", "");
    assert_eq!(zones.len(), 51);
    assert!(
        zones
            .iter()
            .any(|line| line.contains("('2oBLA5YgD2FBMABn8wAmXw',")
                && line.contains("'1:379574',$,$,$)"))
    );
}
