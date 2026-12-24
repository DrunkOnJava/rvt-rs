//! RE-102: a room's outline comes from the solid that Revit stores for it (#1983).
//!
//! `corpus/original-rooms-2020` has a room with six corners and a rectangular one, saved by
//! Revit 2020. The corners below are those of Revit's own IFC4 export of it, in millimetres.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, ProfileDef, PropertySet, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use std::path::Path;

/// The corners of the room numbered 101.
const L_SHAPED: [(f64, f64); 6] = [
    (100.0, 100.0),
    (4900.0, 100.0),
    (4900.0, 6100.0),
    (13900.0, 6100.0),
    (13900.0, 9900.0),
    (100.0, 9900.0),
];

/// The corners of the room numbered 102.
const RECTANGULAR: [(f64, f64); 4] = [
    (5100.0, 100.0),
    (13900.0, 100.0),
    (13900.0, 5900.0),
    (5100.0, 5900.0),
];

/// The text of the property `name` in `set`.
fn text<'a>(set: &'a PropertySet, name: &str) -> Option<&'a str> {
    set.properties
        .iter()
        .find_map(|property| match &property.value {
            PropertyValue::Text(value) if property.name == name => Some(value.as_str()),
            _ => None,
        })
}

#[test]
fn rooms_have_the_corners_of_revits_export() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus/original-rooms-2020/rooms-lshape-2020.rvt");
    let mut rf = RevitFile::open(path).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
    for (number, corners) in [("101", &L_SHAPED[..]), ("102", &RECTANGULAR[..])] {
        let (origin, body, set) = model
            .entities
            .iter()
            .find_map(|entity| match entity {
                IfcEntity::BuildingElement {
                    ifc_type,
                    location_feet: Some(origin),
                    extrusion: Some(body),
                    property_set: Some(set),
                    ..
                } if ifc_type == "IFCSPACE" && text(set, "RoomNumber") == Some(number) => {
                    Some((origin, body, set))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no room {number} with a body"));
        assert_eq!(
            text(set, "SpaceOutlineSource"),
            Some("stored_solid"),
            "room {number} takes its outline from elsewhere"
        );
        let Some(ProfileDef::ArbitraryClosed { points }) = &body.profile_override else {
            panic!("room {number} isn't drawn from its outline");
        };
        let mut found: Vec<(f64, f64)> = points
            .iter()
            .map(|(x, y)| ((origin[0] + x) * 304.8, (origin[1] + y) * 304.8))
            .collect();
        // A ring can end with its first corner again.
        if found.len() > 1 && near(found[0], found[found.len() - 1]) {
            found.pop();
        }
        assert_eq!(found.len(), corners.len(), "room {number}: {found:?}");
        for &corner in corners {
            assert!(
                found.iter().any(|&at| near(at, corner)),
                "room {number} has no corner at {corner:?}: {found:?}"
            );
        }
    }
}
