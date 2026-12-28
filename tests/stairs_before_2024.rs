//! RE-534 (#2395): on Revit 2015 to 2023 a stair holds its runs, landings, stringers
//! and railings, each named by it, as on the same project's 2024 save.
//!
//! The parts and names below are those of the projects' 2024 saves.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The names of a stair's parts, and whether it has a body of its own.
type Stair = (Vec<String>, bool);

/// The model of `file`'s export.
fn model(file: &str) -> Option<IfcModel> {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
    Some(export.model)
}

/// The stairs of `file`'s export, by name.
fn stairs(file: &str) -> Option<BTreeMap<String, Stair>> {
    let step = write_step(&model(file)?);
    let lines: BTreeMap<&str, &str> = step
        .lines()
        .filter_map(|line| line.strip_prefix('#')?.split_once('='))
        .collect();
    let name = |id: &str| lines[id].split('\'').nth(3).unwrap_or("").to_string();
    let mut out: BTreeMap<String, Stair> = BTreeMap::new();
    for (id, line) in &lines {
        if line.starts_with("IFCSTAIR(") {
            // GlobalId, OwnerHistory, Name, Description, ObjectType, Placement, Representation.
            let after_type = line.rsplit(',').nth(2).unwrap_or("$");
            out.insert(name(id), (Vec::new(), after_type != "$"));
        }
    }
    for line in lines.values() {
        if !line.starts_with("IFCRELAGGREGATES(") {
            continue;
        }
        let mut ids = line.split('#').skip(1).map(|text| {
            let digits = text.find(|c: char| !c.is_ascii_digit());
            &text[..digits.unwrap_or(text.len())]
        });
        // The first is the owner history, the second the whole.
        let Some(whole) = ids.nth(1) else {
            continue;
        };
        if let Some((parts, _)) = out.get_mut(&name(whole)) {
            parts.extend(ids.map(&name));
            parts.sort();
        }
    }
    Some(out)
}

#[test]
fn rst_basic_2019_stair_holds_its_run_and_stringers() {
    let Some(stairs) = stairs("2019-rst_basic_sample_project.rvt") else {
        return;
    };
    let stair = "Assembled Stair:Stair:513254";
    let parts = [
        format!("{stair} Run 1"),
        format!("{stair} Stringer 1"),
        format!("{stair} Stringer 2"),
    ];
    assert_eq!(stairs.len(), 1);
    assert_eq!(stairs[stair], (parts.to_vec(), false));
}

#[test]
fn rac_basic_2023_stairs_hold_their_landing_and_railings() {
    let Some(stairs) = stairs("2023-racbasicsampleproject.rvt") else {
        return;
    };
    assert_eq!(stairs.len(), 3);
    let precast = "Precast Stair:Stair:725045";
    let parts = [
        format!("{precast} Landing 1"),
        format!("{precast} Run 1"),
        "Railing:SH_1100mm:932401".to_string(),
        "Railing:SH_1100mm:933811".to_string(),
    ];
    assert_eq!(stairs[precast], (parts.to_vec(), false));
    let assembled = "Assembled Stair:Stair:665557";
    let parts = [
        format!("{assembled} Run 1"),
        "Railing:SH_1100mm:665711".to_string(),
    ];
    assert_eq!(stairs[assembled], (parts.to_vec(), false));
}

/// A flight and a landing are on their stair's storey, whatever Level their own base or top
/// is at.
#[test]
fn rac_basic_2023_flights_and_landings_are_on_their_stairs_storey() {
    let Some(model) = model("2023-racbasicsampleproject.rvt") else {
        return;
    };
    let element = |index: usize| match model.entities.get(index) {
        Some(IfcEntity::BuildingElement {
            ifc_type,
            storey_index,
            ..
        }) => Some((ifc_type.as_str(), *storey_index)),
        _ => None,
    };
    let mut held = 0;
    for entity in &model.entities {
        let IfcEntity::Aggregate { whole, parts } = entity else {
            continue;
        };
        let Some(("IFCSTAIR", storey)) = element(*whole) else {
            continue;
        };
        assert!(storey.is_some());
        for (kind, own) in parts.iter().filter_map(|part| element(*part)) {
            if matches!(kind, "IFCSTAIRFLIGHT" | "IFCSLAB") {
                assert_eq!(own, storey, "{kind}");
                held += 1;
            }
        }
    }
    assert_eq!(held, 4);
}

/// The property sets of a saved model, by the tag of the element that holds them.
fn stair_properties(file: &str) -> Option<BTreeMap<String, BTreeMap<String, PropertyValue>>> {
    let model = model(file)?;
    let mut out: BTreeMap<String, BTreeMap<String, PropertyValue>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        let own = out.entry(tag.clone()).or_default();
        for other in &model.entities {
            let IfcEntity::ElementPropertySet { element, set } = other else {
                continue;
            };
            if *element != index {
                continue;
            }
            for property in &set.properties {
                own.insert(property.name.clone(), property.value.clone());
            }
        }
    }
    Some(out)
}

/// On Revit 2019 and 2022 saves `rac_basic`'s stairs report the risers, riser
/// height, tread depth and nosing Revit 2024's save reports, and all three
/// flights report the length Revit's `GetStairsPath` gives (RE-648): the two
/// straight flights 900 mm and the winder 6518.8 mm. Their saved bodies are
/// left alone.
#[test]
fn rac_basic_2019_and_2022_stairs_report_their_dimensions_and_flight_lengths() {
    for file in [
        "2019-rac_basic_sample_project.rvt",
        "2022-racbasicsampleproject.rvt",
    ] {
        let Some(properties) = stair_properties(file) else {
            continue;
        };
        let count = |tag: &str, name: &str, wanted: i64| match properties
            .get(tag)
            .and_then(|own| own.get(name))
        {
            Some(PropertyValue::CountValue(got)) => {
                assert_eq!(*got, wanted, "{file} {tag} {name}");
            }
            other => panic!("{file} {tag} {name}: {other:?}"),
        };
        let length = |tag: &str, name: &str, wanted: f64| {
            let got = match properties.get(tag).and_then(|own| own.get(name)) {
                Some(PropertyValue::PositiveLengthFeet(feet))
                | Some(PropertyValue::LengthFeet(feet)) => feet * 0.3048,
                other => panic!("{file} {tag} {name}: {other:?}"),
            };
            // The oracle values: six decimals of a metre, and 0.1 mm for
            // the winder's GetStairsPath length (6518.8 mm).
            assert!((got - wanted).abs() < 1e-4, "{file} {tag} {name}: {got}");
        };
        // The three stairs: risers, riser height, tread depth.
        for (tag, risers, rise, tread, nosing) in [
            ("513254", 3, 0.180556, 0.300000, Some(0.0)),
            ("665557", 16, 0.187500, 0.250000, Some(0.0)),
            ("725045", 3, 0.166667, 0.300000, Some(0.0)),
        ] {
            count(tag, "NumberOfRiser", risers);
            length(tag, "RiserHeight", rise);
            length(tag, "TreadLength", tread);
            length(tag, "TreadLengthAtOffset", tread);
            length(tag, "TreadLengthAtInnerSide", tread);
            assert_eq!(
                properties[tag].contains_key("NosingLength"),
                nosing.is_some(),
                "{file} {tag} NosingLength"
            );
            if let Some(nosing) = nosing {
                length(tag, "NosingLength", nosing);
            }
        }
        // All three flights: their risers, treads, nosing and stairs-path
        // length. The winder's top riser index overcounts its risers (17
        // against 16 ordered risers), but its riser height is the height
        // over those index steps, 187.5 mm as Revit exports it (RE-648).
        for (tag, risers, treads, rise, tread, nosing, path) in [
            ("513309", 3, 3, 0.180556, 0.300000, 0.0, 0.900000),
            ("665560", 16, 16, 0.187500, 0.250000, 0.0, 6.518800),
            ("725046", 3, 3, 0.166667, 0.300000, 0.0, 0.900000),
        ] {
            count(tag, "NumberOfRiser", risers);
            count(tag, "NumberOfTreads", treads);
            length(tag, "RiserHeight", rise);
            length(tag, "TreadLength", tread);
            length(tag, "NosingLength", nosing);
            length(tag, "Length", path);
        }
    }
}
