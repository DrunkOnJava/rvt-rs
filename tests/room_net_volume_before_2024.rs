//! #1158: Revit 2016, 2019 and 2022 saves give a room's
//! `Qto_SpaceBaseQuantities.NetVolume` the volume of the room, as the 2024 save
//! does. The 2023 save stays the baseline it is: its stepped-ceiling rooms
//! keep the saved-mesh bodies they had, and its five prism rooms gain the
//! volume they lacked.
//!
//! Autodesk's `rac_basic_sample_project` of 2016 to 2024 holds the same
//! fourteen rooms. The 2024 export writes `NetVolume` on all fourteen. Before
//! 2024 an uneven (stepped- or sloped-ceiling) room keeps the body its outline
//! draws (RE-529), and reads only the volume from its saved mesh shell; a
//! prism room reads it from its outline and height. Run against
//! `RVT_SAMPLE_PROJECTS_DIR` (tools/fetch-autodesk-samples.sh). Absent fixtures
//! skip locally and fail under `RVT_REQUIRE_CORPUS=1`, which CI sets.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue, SolidShape};
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The basic-sample projects whose room bodies keep their outline blocks; the
/// 2023 save below is the release where the room bodies move to their meshes.
const FIXTURES: [&str; 4] = [
    "2016-rac_basic_sample_project.rvt",
    "2019-rac_basic_sample_project.rvt",
    "2022-racbasicsampleproject.rvt",
    "2023-racbasicsampleproject.rvt",
];
/// The project whose export is the baseline for the four.
const BASELINE: &str = "2024-racbasicsampleproject.rvt";
/// The rooms whose ceiling steps or slopes, drawn from their saved mesh on
/// 2023 and 2024 and from their outline block before 2023 (RE-529).
const UNEVEN_ROOMS: [&str; 9] = [
    "105", "201", "202", "203", "204", "205", "206", "207", "208",
];
/// Room number and `Qto_SpaceBaseQuantities.NetVolume` (m³) on the 2024 RAC
/// baseline.
const ROOM_VOLUMES_METRES_CUBED: [(&str, f64); 14] = [
    ("101", 195.925704),
    ("102", 5.564230),
    ("103", 7.423705),
    ("104", 13.952371),
    ("105", 63.488518),
    ("106", 154.704000),
    ("201", 123.419045),
    ("202", 64.323323),
    ("203", 14.827588),
    ("204", 63.973346),
    ("205", 21.830467),
    ("206", 118.317392),
    ("207", 31.468681),
    ("208", 6.672814),
];
const METRES_PER_FOOT: f64 = 0.3048;

/// One room of the export model.
struct Room {
    /// `Qto_SpaceBaseQuantities.NetVolume` in cubic feet; `None` when absent.
    net_volume_cubic_feet: Option<f64>,
    /// Whether the room's body is the saved-mesh tessellation.
    mesh_body: bool,
}

/// Each `IFCSPACE`'s room number and its volume and body source, from the
/// export model.
fn room_volumes(rvt: &Path) -> BTreeMap<String, Room> {
    let mut file = RevitFile::open(rvt).unwrap_or_else(|e| panic!("open {}: {e}", rvt.display()));
    let model = run_export(&mut file, &ExportOptions::default())
        .unwrap_or_else(|e| panic!("export {}: {e}", rvt.display()))
        .model;
    let mut out = BTreeMap::new();
    for (at, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            solid_shape,
            ..
        } = entity
        else {
            continue;
        };
        if !ifc_type.eq_ignore_ascii_case("IFCSPACE") {
            continue;
        }
        let mesh_body = matches!(solid_shape, Some(SolidShape::TriangulatedFaceSet { .. }));
        let mut number = None;
        let mut volume = None;
        for (index, other) in model.entities.iter().enumerate() {
            let set = match other {
                IfcEntity::BuildingElement {
                    property_set: Some(set),
                    ..
                } if index == at => set,
                IfcEntity::ElementPropertySet { element, set } if *element == at => set,
                _ => continue,
            };
            for property in &set.properties {
                if set.name == "RvtElementRecordGeometry" && property.name == "RoomNumber" {
                    if let PropertyValue::Text(value) = &property.value {
                        number = Some(value.clone());
                    }
                }
                if set.name == "Qto_SpaceBaseQuantities" && property.name == "NetVolume" {
                    if let PropertyValue::VolumeCubicFeet(cubic_feet) = &property.value {
                        volume = Some(*cubic_feet);
                    }
                }
            }
        }
        let number = number.unwrap_or_else(|| {
            panic!(
                "{}: IFCSPACE #{at} has no RoomNumber property",
                rvt.display()
            )
        });
        assert!(
            out.insert(
                number.clone(),
                Room {
                    net_volume_cubic_feet: volume,
                    mesh_body,
                }
            )
            .is_none(),
            "{}: duplicate room number {number}",
            rvt.display()
        );
    }
    out
}

#[test]
fn basic_sample_rooms_have_their_net_volume_before_2024() {
    let strict =
        std::env::var("RVT_REQUIRE_CORPUS").is_ok_and(|value| value == "1" || value == "true");
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        let message = "RVT_SAMPLE_PROJECTS_DIR is unset";
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    };
    let missing: Vec<&str> = FIXTURES
        .into_iter()
        .filter(|file| !dir.join(file).is_file())
        .collect();
    if !missing.is_empty() {
        let message = format!("{}: absent {missing:?}", dir.display());
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    }

    let mut earlier = BTreeMap::new();
    for file in FIXTURES {
        let rooms = room_volumes(&dir.join(file));
        let actual_numbers: Vec<&str> = rooms.keys().map(String::as_str).collect();
        let expected_numbers: Vec<&str> = ROOM_VOLUMES_METRES_CUBED
            .iter()
            .map(|(number, _)| *number)
            .collect();
        assert_eq!(
            actual_numbers, expected_numbers,
            "{file}: IFCSPACE room numbers"
        );
        assert_eq!(
            rooms.len(),
            ROOM_VOLUMES_METRES_CUBED.len(),
            "{file}: IFCSPACE count"
        );
        for (number, volume_metres_cubed) in ROOM_VOLUMES_METRES_CUBED {
            let room = &rooms[number];
            let Some(cubic_feet) = room.net_volume_cubic_feet else {
                panic!("{file}: room {number}: Qto_SpaceBaseQuantities.NetVolume is missing");
            };
            let expected =
                volume_metres_cubed / (METRES_PER_FOOT * METRES_PER_FOOT * METRES_PER_FOOT);
            assert!(
                (cubic_feet - expected).abs() < 1e-3,
                "{file}: room {number}: NetVolume {cubic_feet} ft³, expected the 2024 baseline \
                 {expected} ft³ ({volume_metres_cubed} m³)"
            );
            // RE-529: the uneven rooms only reach for their saved mesh on 2023
            // and later; before then, and for every prism room, their body is
            // the outline block, never the mesh tessellation.
            let expected_mesh_body = file.starts_with("2023-") && UNEVEN_ROOMS.contains(&number);
            assert_eq!(
                room.mesh_body, expected_mesh_body,
                "{file}: room {number}: saved-mesh room body"
            );
        }
        earlier.insert(file, rooms);
    }

    // Compare the values themselves with the 2024 export when its project is
    // present. The assertion above already pins the same baseline value, so a
    // host without the 2024 file still checks every room of the earlier files.
    let baseline = dir.join(BASELINE);
    if baseline.is_file() {
        let reference = room_volumes(&baseline);
        let reference_numbers: Vec<&str> = reference.keys().map(String::as_str).collect();
        let expected_numbers: Vec<&str> = ROOM_VOLUMES_METRES_CUBED
            .iter()
            .map(|(number, _)| *number)
            .collect();
        assert_eq!(
            reference_numbers, expected_numbers,
            "{BASELINE}: IFCSPACE room numbers"
        );
        for file in FIXTURES {
            for (number, _) in ROOM_VOLUMES_METRES_CUBED {
                let Some(old) = earlier[file][number].net_volume_cubic_feet else {
                    panic!("{file}: room {number}: Qto_SpaceBaseQuantities.NetVolume is missing");
                };
                let Some(new) = reference[number].net_volume_cubic_feet else {
                    panic!(
                        "{BASELINE}: room {number}: Qto_SpaceBaseQuantities.NetVolume is missing"
                    );
                };
                assert!(
                    (old - new).abs() < 1e-3,
                    "{file} vs {BASELINE}: room {number}: Qto_SpaceBaseQuantities.NetVolume \
                     {old} ft³ vs {new} ft³"
                );
            }
        }
    }
}
