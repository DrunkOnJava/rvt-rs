//! Reinforcing bars, as Revit's IFC4 exports write them (RE-543).
//!
//! Up to Revit 2024 each bar is an `IfcReinforcingBar` of its own, named by its element and
//! its place in the set, and an `IfcGroup` stands for the set or, in an area reinforcement,
//! for that. From revit-ifc 25.4 on a set is one element with a solid for each bar. The
//! rules are those of Revit's exports of `rst_basic` by Revit 2024 and 2026; revit-ifc's
//! `RebarExporter` says where the two forms part (CLEANROOM.md source 5; read and cited, no
//! code copied).

use super::entities::{CurveSegment, IfcEntity, Property, PropertySet, PropertyValue, SolidShape};
use super::{MaterialInfo, RevitGlobalIds, Storey};
use crate::RevitFile;
use crate::built_in_names::Names;
use crate::native_rebar::{Bar, BarSet, BarSystem, CentreLine};
use crate::revit_global_ids::{hashed_global_id, sub_element_global_id};
use std::collections::BTreeMap;

const BAR: &str = "IFCREINFORCINGBAR";

/// The set the length of a bar goes in.
const BAR_COMMON: &str = "Pset_ReinforcingBarCommon";

/// `BodySource` of a bar drawn along its saved centre line.
const BODY_SOURCE: &str = "native_rebar_centre_line";

/// The first file release whose exporter writes a set as one element.
const ONE_ELEMENT_FROM: u32 = 2025;

/// revit-ifc's sub-element index of the bar in the first place of a set
/// (`IFCReinforcingBarSubElements.BarStart`), and how many places have one.
const FIRST_PLACE: u32 = 5;
const NUMBERED_PLACES: u32 = 1024;

/// How much the lengths of bars Revit takes for alike may differ, in feet.
const ALIKE: f64 = 1e-6;

/// How far below a storey, in feet, a bar on it may start.
const ON_STOREY: f64 = 1e-3;

/// What the record set of a bar beyond the first of its set keeps: what types it and says
/// where its body is from. The rest is of the element, which the first bar stands for.
const KEPT: [&str; 3] = [
    super::export_content::FAMILY_NAME_PROPERTY,
    super::export_content::TYPE_NAME_PROPERTY,
    "BodySource",
];

/// Which GlobalId a bar's entity has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BarId {
    /// The element's own.
    Element(u32),
    /// Made from the element's for the bar in this place.
    Place(u32, u32),
}

fn swept(line: &CentreLine, radius_feet: f64) -> SolidShape {
    let mut segments = Vec::with_capacity(line.arcs.len());
    let mut at = 0;
    for arc in &line.arcs {
        if *arc {
            segments.push(CurveSegment::Arc([at, at + 1, at + 2]));
            at += 2;
        } else {
            segments.push(CurveSegment::Line([at, at + 1]));
            at += 1;
        }
    }
    SolidShape::SweptDisk {
        points_feet: line.points.clone(),
        segments,
        radius_feet,
    }
}

/// The highest storey at or below `z`, or else the lowest.
fn storey_of(storeys: &[Storey], z: f64) -> Option<usize> {
    let height = |index: &usize| storeys[*index].elevation_feet;
    let by_height = |a: &usize, b: &usize| height(a).total_cmp(&height(b));
    (0..storeys.len())
        .filter(|index| height(index) <= z + ON_STOREY)
        .max_by(by_height)
        .or_else(|| (0..storeys.len()).min_by(by_height))
}

/// `sets` with the length of a bar in the one that holds it.
fn with_length(sets: &[PropertySet], length_feet: f64) -> Vec<PropertySet> {
    let mut sets = sets.to_vec();
    for set in sets.iter_mut().filter(|set| set.name == BAR_COMMON) {
        set.properties.push(Property {
            name: "BarLength".into(),
            value: PropertyValue::PositiveLengthFeet(length_feet),
        });
    }
    sets
}

/// Write every reinforcing bar of `entities`, each an element with its set's box so far, as
/// its bars. A bar beyond the first of a set is a new entity at the end, and so is each
/// group. Returns the GlobalId each bar's entity takes.
pub(super) fn attach(
    rf: &mut RevitFile,
    entities: &mut Vec<IfcEntity>,
    storeys: &[Storey],
    materials: &mut Vec<MaterialInfo>,
    revit_version: Option<u32>,
) -> BTreeMap<usize, BarId> {
    let mut given = BTreeMap::new();
    let elements: BTreeMap<usize, u32> = entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if ifc_type == BAR => Some((index, tag.parse().ok()?)),
            _ => None,
        })
        .collect();
    if elements.is_empty() {
        return given;
    }
    let mut sets = rf.take_bar_sets().unwrap_or_else(|| {
        let ids = elements.values().map(|id| u64::from(*id)).collect();
        crate::native_rebar::bar_sets(rf, &ids).unwrap_or_default()
    });
    let built_in = Names::of(rf);
    // The property sets of each, which every bar of it has with its own length.
    let mut places: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, entity) in entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, .. } = entity {
            if elements.contains_key(element) {
                places.entry(*element).or_default().push(index);
            }
        }
    }
    let one_element = revit_version.is_some_and(|version| version >= ONE_ELEMENT_FROM);
    let mut systems: BTreeMap<BarSystem, Vec<usize>> = BTreeMap::new();
    for (index, id) in elements {
        let Some(BarSet {
            type_name,
            material,
            radius_feet,
            bars,
            system,
            ..
        }) = sets.remove(&u64::from(id))
        else {
            // Its box holds the whole set, so it isn't drawn.
            if let IfcEntity::BuildingElement { extrusion, .. } = &mut entities[index] {
                *extrusion = None;
            }
            continue;
        };
        // Its type's material, the element's own as in Revit's exports.
        if let IfcEntity::BuildingElement { material_index, .. } = &mut entities[index] {
            *material_index = material.map(|name| {
                let known = materials.iter().position(|held| held.name == name);
                known.unwrap_or_else(|| {
                    materials.push(MaterialInfo {
                        name,
                        color_packed: None,
                        transparency: None,
                    });
                    materials.len() - 1
                })
            });
        }
        let held = places.remove(&index).unwrap_or_default();
        let sets_of: Vec<PropertySet> = held
            .iter()
            .filter_map(|at| match &entities[*at] {
                IfcEntity::ElementPropertySet { set, .. } => Some(set.clone()),
                _ => None,
            })
            .collect();
        if let Some(first) = bars.first() {
            for (at, set) in held.iter().zip(with_length(&sets_of, first.length_feet)) {
                entities[*at] = IfcEntity::ElementPropertySet {
                    element: index,
                    set,
                };
            }
        }
        // Bars of several lengths are elements of their own on every release.
        let alike = bars
            .windows(2)
            .all(|pair| (pair[0].length_feet - pair[1].length_feet).abs() < ALIKE);
        let written = if one_element && alike {
            // Revit gives a set of an area reinforcement the GlobalId of its last bar.
            let last = bars.last().map_or(1, |bar| bar.place);
            let whole = if system.is_some() {
                BarId::Place(id, last)
            } else {
                BarId::Element(id)
            };
            given.insert(index, whole);
            let mut solids: Vec<SolidShape> = bars
                .iter()
                .map(|bar| swept(&bar.line, radius_feet))
                .collect();
            let body = match solids.len() {
                1 => solids.remove(0),
                _ => SolidShape::Compound(solids),
            };
            draw(&mut entities[index], body, None, storeys);
            vec![index]
        } else {
            let alone = bars.len() == 1 && system.is_none();
            let mut whole = entities[index].clone();
            if let IfcEntity::BuildingElement {
                property_set: Some(set),
                ..
            } = &mut whole
            {
                set.properties
                    .retain(|property| KEPT.contains(&property.name.as_str()));
            }
            let mut written = Vec::with_capacity(bars.len());
            for Bar {
                place,
                line,
                length_feet,
            } in &bars
            {
                let at = if written.is_empty() {
                    index
                } else {
                    entities.push(whole.clone());
                    let at = entities.len() - 1;
                    let sets = with_length(&sets_of, *length_feet).into_iter();
                    entities
                        .extend(sets.map(|set| IfcEntity::ElementPropertySet { element: at, set }));
                    at
                };
                draw(
                    &mut entities[at],
                    swept(line, radius_feet),
                    Some(*place),
                    storeys,
                );
                written.push(at);
                given.insert(
                    at,
                    if alone {
                        BarId::Element(id)
                    } else {
                        BarId::Place(id, *place)
                    },
                );
            }
            if system.is_none() && written.len() > 1 {
                let name = format!("{}:{type_name}", built_in.name("Rebar Bar"));
                entities.push(IfcEntity::Group {
                    id,
                    name: name.clone(),
                    object_type: Some(name),
                    members: written.clone(),
                });
            }
            written
        };
        if let Some(system) = system {
            systems.entry(system).or_default().extend(written);
        }
    }
    for (system, members) in systems {
        let Ok(id) = u32::try_from(system.id) else {
            continue;
        };
        // One bar alone stands for the reinforcement itself.
        if let [bar] = members[..] {
            given.insert(bar, BarId::Element(id));
            continue;
        }
        let family = built_in.name("Structural Area Reinforcement");
        let name = format!("{family}:{}", system.type_name);
        entities.push(IfcEntity::Group {
            id,
            name: name.clone(),
            object_type: Some(name),
            members,
        });
    }
    given
}

/// Give a bar's entity its body, in model coordinates, its name with its `place` where it
/// has one, and the storey its set's box stands on.
fn draw(entity: &mut IfcEntity, body: SolidShape, place: Option<u32>, storeys: &[Storey]) {
    let IfcEntity::BuildingElement {
        name,
        storey_index,
        property_set,
        location_feet,
        rotation_radians,
        extrusion,
        solid_shape,
        ..
    } = entity
    else {
        return;
    };
    if let Some(place) = place {
        *name = format!("{name}: {place}");
    }
    *storey_index = location_feet.and_then(|[_, _, bottom]| storey_of(storeys, bottom));
    *location_feet = Some([0.0; 3]);
    *rotation_radians = None;
    *extrusion = None;
    *solid_shape = Some(body);
    if let Some(set) = property_set {
        set.properties
            .retain(|property| !matches!(property.name.as_str(), "BodySource" | "ProfileResolved"));
        set.properties.push(Property {
            name: "BodySource".into(),
            value: PropertyValue::Text(BODY_SOURCE.into()),
        });
    }
}

/// Give the bars of `given` their GlobalIds, as Revit's exporter makes them.
pub(super) fn give_global_ids(
    rf: &mut RevitFile,
    given: &BTreeMap<usize, BarId>,
    global_ids: &mut RevitGlobalIds,
) {
    if given.is_empty() {
        return;
    }
    let own = crate::revit_global_ids::revit_global_ids(rf).unwrap_or_default();
    for (index, id) in given {
        let global_id = match id {
            BarId::Element(id) => own.get(id).cloned(),
            BarId::Place(id, place) => own.get(id).and_then(|own| {
                if *place >= NUMBERED_PLACES {
                    return Some(hashed_global_id(&format!("{own}Sub-element:{place}")));
                }
                let index = u16::try_from(FIRST_PLACE + place - 1).ok()?;
                sub_element_global_id(own, index)
            }),
        };
        global_ids
            .elements
            .extend(global_id.map(|global_id| (*index, global_id)));
    }
}
