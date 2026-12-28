//! RE-534 (#2395): on Revit 2015 to 2023 a stair holds its runs, landings, stringers
//! and railings, each named by it, as on the same project's 2024 save.
//!
//! The parts and names below are those of the projects' 2024 saves.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue, SolidShape};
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

/// What a legacy sketched `Stairs` exports as: its body in the element's own frame,
/// where the element stands in the model (feet), and the properties it carries.
struct LegacyStair {
    name: String,
    global_id: String,
    storey: Option<usize>,
    origin: [f64; 3],
    local_lo: [f64; 3],
    local_hi: [f64; 3],
    triangles: usize,
    properties: Vec<(String, PropertyValue)>,
}

impl LegacyStair {
    fn property(&self, name: &str) -> Option<&PropertyValue> {
        self.properties
            .iter()
            .find(|(each, _)| each == name)
            .map(|(_, value)| value)
    }

    fn world_z(&self) -> (f64, f64) {
        (
            self.local_lo[2] + self.origin[2],
            self.local_hi[2] + self.origin[2],
        )
    }
}

/// Every stair of `model` that draws a body, and the number of flights. A stair
/// without a triangulated body fails the test rather than counting as zero.
fn stairs_of(model: &IfcModel) -> (Vec<LegacyStair>, usize) {
    let mut stairs = Vec::new();
    let mut flights = 0;
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            storey_index,
            property_set,
            location_feet,
            solid_shape,
            ..
        } = entity
        else {
            continue;
        };
        if ifc_type == "IFCSTAIRFLIGHT" {
            flights += 1;
            continue;
        }
        if ifc_type != "IFCSTAIR" {
            continue;
        }
        let Some(SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }) = solid_shape
        else {
            panic!("{name}: a stair without its triangulated body");
        };
        let Some(origin) = *location_feet else {
            panic!("{name}: a stair without a placement");
        };
        let Some(set) = property_set else {
            panic!("{name}: a stair without properties");
        };
        assert!(
            !vertices_feet.is_empty(),
            "{name}: a stair without body vertices"
        );
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for v in vertices_feet {
            for axis in 0..3 {
                lo[axis] = lo[axis].min(v[axis]);
                hi[axis] = hi[axis].max(v[axis]);
            }
        }
        stairs.push(LegacyStair {
            name: name.clone(),
            global_id: model
                .global_ids
                .elements
                .get(&index)
                .cloned()
                .unwrap_or_default(),
            storey: *storey_index,
            origin,
            local_lo: lo,
            local_hi: hi,
            triangles: triangles.len(),
            properties: set
                .properties
                .iter()
                .map(|property| (property.name.clone(), property.value.clone()))
                .collect(),
        });
    }
    (stairs, flights)
}

/// Issue #2559: the 2019 RAC advanced sample saves five pre-assembled, sketched
/// `Stairs` instances with a second storey of copies in `meshes.placed`. Each of
/// those is one IFCSTAIR body of its own, holding only its storey's primitives.
/// Each storey stair also gets the two `IfcStairFlight` parts of its legacy
/// symbol's run records (#2559, slice 3) and the legacy stair's `IfcRailing`
/// children from that storey (slice 4). Landings and stringers are still to
/// come for this kind of stair.
#[test]
fn rac_advanced_2019_sketched_stairs_are_split_by_storey() {
    let Some(model) = model("2019-rac_advanced_sample_project.rvt") else {
        return;
    };
    let (stairs, flights) = stairs_of(&model);
    assert_eq!(
        flights, 20,
        "each of the ten storey stairs gets its two flights (#2559)"
    );
    assert_eq!(
        stairs.len(),
        10,
        "five stairs, each drawn at the ground storey and again at the second"
    );
    let storeys: Vec<&str> = model
        .building_storeys
        .iter()
        .map(|storey| storey.name.as_str())
        .collect();
    assert_eq!(
        &storeys[..3],
        ["01 - Entry Level", "02 - Floor", "03 - Floor"]
    );
    let base = model.building_storeys[0].elevation_feet;
    let second = model.building_storeys[1].elevation_feet;
    let third = model.building_storeys[2].elevation_feet;
    // 3.8 m: 12.4672 ft per storey.
    let height = third - second;
    assert!((second - base - 12.4671916).abs() < 1e-3);
    assert!((height - 12.4671916).abs() < 1e-3);
    let triangles = [
        (172987_u64, 938_usize),
        (173290, 968),
        (180746, 968),
        (181184, 968),
        (181700, 938),
    ];
    let mut seen = std::collections::BTreeSet::new();
    let mut originals = 0;
    let mut copies = 0;
    let mut original_triangles = 0;
    let mut copy_triangles = 0;
    for stair in &stairs {
        assert!(
            seen.insert(stair.global_id.clone()),
            "{}: duplicate GlobalId",
            stair.name
        );
        assert_eq!(stair.global_id.len(), 22, "{}: GlobalId", stair.name);
        let copy = stair.property("MultistoryCopyOf").is_some();
        let stem = stair.name.as_str();
        let (prefix, suffix) = stem.rsplit_once(':').expect("the ElementId suffix");
        assert_eq!(prefix, "Stair:150mm max riser 300mm tread");
        let id: u64 = suffix.parse().expect("a numeric ElementId");
        let expected = triangles
            .iter()
            .find(|(each, _)| *each == id)
            .map(|(_, count)| *count);
        assert_eq!(Some(stair.triangles), expected, "{}: triangles", stair.name);

        let (storey, bottom, top) = if copy {
            (1, second, third)
        } else {
            (0, base, second)
        };
        assert_eq!(stair.storey, Some(storey), "{}: storey", stair.name);
        assert!(
            stair.local_lo[2].abs() < 1e-4,
            "{}: body starts at its own origin",
            stair.name
        );
        assert!(
            (stair.local_hi[2] - height).abs() < 1e-4,
            "{}: body is one storey high, not {:.4} ft",
            stair.name,
            stair.local_hi[2]
        );
        assert!(
            (stair.origin[2] - bottom).abs() < 1e-3,
            "{}: base at {:.4} ft, expected {bottom:.4}",
            stair.name,
            stair.origin[2]
        );
        let (world_lo, world_hi) = stair.world_z();
        assert!(
            (world_lo - bottom).abs() < 1e-3 && (world_hi - top).abs() < 1e-3,
            "{}: body spans {world_lo:.4}..{world_hi:.4} ft world, expected {bottom:.4}..{top:.4}",
            stair.name
        );
        assert!(
            matches!(
                stair.property("BodySource"),
                Some(PropertyValue::Text(source)) if source == "saved_graphics_mesh"
            ),
            "{}: BodySource",
            stair.name
        );
        assert!(
            matches!(
                stair.property("RevitClass"),
                Some(PropertyValue::Text(class)) if class == "Stairs"
            ),
            "{}: RevitClass",
            stair.name
        );
        assert!(
            matches!(
                stair.property("SourceStream"),
                Some(PropertyValue::Text(stream)) if stream == "Partitions/6"
            ),
            "{}: SourceStream",
            stair.name
        );

        let copy_of = stair.property("MultistoryCopyOf");
        if copy {
            let original = stairs
                .iter()
                .find(|each| each.name == stem && each.property("MultistoryCopyOf").is_none())
                .expect("the original of a copy");
            assert_eq!(
                stair.name, original.name,
                "a legacy storey copy keeps its stair's name without a :2 suffix"
            );
            assert!(
                matches!(copy_of, Some(PropertyValue::Integer(value)) if *value == id as i64),
                "{}: MultistoryCopyOf should name {id}",
                stair.name
            );
            // The record's own properties come over whole; the copy marker is
            // the only addition, as for a stair Revit itself saves copied.
            assert_eq!(stair.properties.len(), original.properties.len() + 1);
            for (name, value) in &original.properties {
                let copied = stair
                    .property(name)
                    .unwrap_or_else(|| panic!("{}: lacks property {name}", stair.name));
                assert_eq!(
                    serde_json::to_string(value).unwrap(),
                    serde_json::to_string(copied).unwrap(),
                    "{}: property {name}",
                    stair.name
                );
            }
            // The same cell at the next storey: same footprint and placement
            // in XY, same local body, its own GlobalId.
            for axis in 0..2 {
                assert!((stair.origin[axis] - original.origin[axis]).abs() < 1e-6);
                assert!((stair.local_lo[axis] - original.local_lo[axis]).abs() < 1e-6);
                assert!((stair.local_hi[axis] - original.local_hi[axis]).abs() < 1e-6);
            }
            assert!((stair.origin[2] - original.origin[2] - height).abs() < 1e-3);
            assert_ne!(stair.global_id, original.global_id);
            copies += 1;
            copy_triangles += stair.triangles;
        } else {
            assert!(
                copy_of.is_none(),
                "{}: an original has no copy marker",
                stair.name
            );
            originals += 1;
            original_triangles += stair.triangles;
        }
    }
    assert_eq!(originals, 5);
    assert_eq!(copies, 5);
    assert_eq!(original_triangles, 4780);
    assert_eq!(copy_triangles, 4780);
    assert_eq!(original_triangles + copy_triangles, 9560);

    // The flights hang off their stair as its parts and carry the counts and
    // rise/going the legacy stair symbol's run records give. A storey copy is
    // named after the original stair, as Revit's export names its flights:
    // both copies of a stair carry the same two flight names, so every name
    // below occurs twice.
    let mut flight_names: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut part_counts, mut railing_parts, mut framed_parts) = (0, 0, 0);
    let mut aggregated = vec![false; model.entities.len()];
    for (index, entity) in model.entities.iter().enumerate() {
        match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                name,
                type_guid,
                storey_index,
                ..
            } if ifc_type == "IFCSTAIRFLIGHT" => {
                assert_eq!(
                    *storey_index, None,
                    "{name}: a flight hangs off its stair, not off a storey"
                );
                let (prefix, suffix) = name.rsplit_once(':').expect("the flight suffix");
                assert!(
                    prefix.starts_with("Stair:150mm max riser 300mm tread:"),
                    "{name}: a flight's name starts with its stair's name"
                );
                assert!(type_guid.is_some(), "{name}: a flight's type object");
                let measures = model
                    .stair_flight_measures
                    .get(&index)
                    .unwrap_or_else(|| panic!("{name}: no riser and tread measures"));
                if suffix == "1" {
                    assert_eq!((measures.risers, measures.treads), (13, 12), "{name}");
                } else {
                    assert_eq!(suffix, "2", "{name}");
                    assert_eq!((measures.risers, measures.treads), (12, 12), "{name}");
                }
                *flight_names.entry(name.as_str()).or_default() += 1;
            }
            IfcEntity::Aggregate { whole, parts } => {
                let Some(IfcEntity::BuildingElement {
                    ifc_type,
                    type_guid,
                    solid_shape: stair_shape,
                    ..
                }) = model.entities.get(*whole)
                else {
                    continue;
                };
                if ifc_type != "IFCSTAIR" {
                    continue;
                }
                let stair_guid = type_guid.as_deref().unwrap_or("");
                let Some(SolidShape::TriangulatedFaceSet {
                    vertices_feet: body_vertices,
                    ..
                }) = stair_shape
                else {
                    panic!("{stair_guid}: a stair without its triangulated body");
                };
                let (mut body_lo, mut body_hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                for vertex in body_vertices {
                    for axis in 0..3 {
                        body_lo[axis] = body_lo[axis].min(vertex[axis]);
                        body_hi[axis] = body_hi[axis].max(vertex[axis]);
                    }
                }
                let (mut flights, mut railings) = (0, 0);
                for part in parts {
                    let Some(IfcEntity::BuildingElement {
                        ifc_type,
                        name,
                        storey_index,
                        solid_shape: part_shape,
                        ..
                    }) = model.entities.get(*part)
                    else {
                        panic!("a stair part is not a building element: {part}");
                    };
                    match ifc_type.as_str() {
                        "IFCSTAIRFLIGHT" => {
                            assert_eq!(
                                *storey_index, None,
                                "{name}: a flight hangs off its stair, not off a storey"
                            );
                            flights += 1;
                            // Flights use the same rvt-rs local frame as the
                            // stair body, not Revit's stair-symbol origin.
                            let Some(SolidShape::TriangulatedFaceSet {
                                vertices_feet: part_vertices,
                                ..
                            }) = part_shape
                            else {
                                panic!("{name}: a flight without its triangulated body");
                            };
                            assert!(
                                !part_vertices.is_empty(),
                                "{name}: a flight without vertices"
                            );
                            for vertex in part_vertices {
                                for axis in 0..3 {
                                    assert!(
                                        vertex[axis] >= body_lo[axis] - 1e-4
                                            && vertex[axis] <= body_hi[axis] + 1e-4,
                                        "{name}: vertex[{axis}] = {:.5} ft lies outside its stair body's local frame {:.5}..{:.5} ft",
                                        vertex[axis],
                                        body_lo[axis],
                                        body_hi[axis]
                                    );
                                }
                            }
                            framed_parts += 1;
                        }
                        "IFCRAILING" => railings += 1,
                        other => panic!("unexpected stair part {other}: {name}"),
                    }
                    aggregated[*part] = true;
                }
                assert_eq!(flights, 2, "{stair_guid}: a stair's two flights");
                // Two railings on the first and fifth stairs, three on the other three.
                let expected_railings = if matches!(stair_guid, "172987" | "181700") {
                    2
                } else {
                    3
                };
                assert_eq!(railings, expected_railings, "{stair_guid}: railings");
                railing_parts += railings;
                part_counts += 1;
            }
            _ => {}
        }
    }
    assert_eq!(part_counts, 10, "ten storey stairs with flight parts");
    assert_eq!(
        railing_parts, 26,
        "thirteen legacy railings on both storeys"
    );
    assert_eq!(
        framed_parts, 20,
        "twenty flights checked in their parent's local frame"
    );
    assert_eq!(
        model
            .entities
            .iter()
            .filter(|entity| matches!(
                entity,
                IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCRAILING"
            ))
            .count(),
        35,
        "twenty-six aggregated and nine standalone railings"
    );
    let standalone: Vec<_> = model
        .entities
        .iter()
        .enumerate()
        .filter(|(index, entity)| {
            !aggregated[*index]
                && matches!(
                    entity,
                    IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCRAILING"
                )
        })
        .collect();
    assert_eq!(
        standalone.len(),
        9,
        "railings without a stair parent stay directly in their storey"
    );
    assert!(
        standalone.iter().all(|(_, entity)| matches!(
            entity,
            IfcEntity::BuildingElement {
                storey_index: Some(_),
                ..
            }
        )),
        "a standalone railing keeps its storey"
    );
    assert_eq!(flight_names.len(), 10, "two flights per original stair");
    for (name, count) in &flight_names {
        assert_eq!(*count, 2, "{name}: original and storey copy");
    }
    assert!(flight_names.contains_key("Stair:150mm max riser 300mm tread:172987:1"));
    assert!(flight_names.contains_key("Stair:150mm max riser 300mm tread:172987:2"));
}

/// Issue #2559 only touches pre-2024 sketched stairs. The assembled stairs of
/// the 2022 and 2024 RAC advanced saves still contain their flights and keep
/// their body-less stair elements and railings.
#[test]
fn rac_advanced_2022_and_2024_assembled_stairs_are_unchanged() {
    for file in [
        "2022-racadvancedsampleproject.rvt",
        "2024-racadvancedsampleproject.rvt",
    ] {
        let Some(model) = model(file) else {
            continue;
        };
        let mut stairs = 0;
        let mut flights = 0;
        let mut railings = 0;
        for entity in &model.entities {
            let IfcEntity::BuildingElement { ifc_type, .. } = entity else {
                continue;
            };
            match ifc_type.as_str() {
                "IFCSTAIR" => stairs += 1,
                "IFCSTAIRFLIGHT" => flights += 1,
                "IFCRAILING" => railings += 1,
                _ => {}
            }
        }
        assert_eq!((stairs, flights, railings), (10, 20, 35), "{file}");
    }
}
