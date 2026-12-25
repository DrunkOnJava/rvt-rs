//! Level parameters, base and top Level resolution, and Level elements.

use super::*;
use crate::native_instance_rooms::StoredPlace;
use crate::partition_arc_walls::{self, PartitionArcWall};

/// The `Level` ElementIds the #219 / RE-27 reference-list join tests
/// against, or an empty set on a release / file with no proven Level
/// framing (the join then resolves nothing and every element keeps the
/// elevation join it already had).
pub fn level_element_ids(rf: &mut RevitFile, revit_version: u32) -> Result<BTreeSet<u32>> {
    if !crate::partition_level_records::supports_revit_version(revit_version) {
        return Ok(BTreeSet::new());
    }
    let Ok(declared) = crate::elem_table::cached_declared_ids(rf) else {
        return Ok(BTreeSet::new());
    };
    crate::partition_level_records::scan_partition_level_ids(rf, revit_version, &declared)
}

/// Give `element` its level fields (RE-172, RE-174, RE-175, RE-176).
pub(super) fn attach_level_parameters(
    rf: &mut RevitFile,
    element: &mut DecodedElement,
    parameters: &BTreeMap<u32, crate::partition_level_parameters::LevelParameters>,
    names: &BTreeMap<u32, String>,
    elevations: &BTreeMap<u32, f64>,
) {
    use crate::partition_level_parameters as lp;
    // A duct's own record named its reference level (RE-371).
    if element
        .fields
        .iter()
        .any(|(name, _)| name == lp::LEVEL_PARAMETER_FIELD)
    {
        return;
    }
    let found = element
        .id
        .and_then(|id| parameters.get(&id))
        // A stair's record is read as a stair's only for a stair.
        .filter(|p| p.stair.is_none() || element.class == "Stair");
    let push = |element: &mut DecodedElement, name: &str, value: String| {
        element
            .fields
            .push((name.into(), InstanceField::String(value)));
    };
    if let Some(found) = found {
        if let Some(level) = &found.level {
            push(element, lp::LEVEL_PARAMETER_FIELD, level.clone());
        }
        if let Some(top) = &found.top {
            push(element, lp::TOP_LEVEL_PARAMETER_FIELD, top.clone());
        }
        if let Some((_, top)) = &found.stair {
            push(element, lp::TOP_LEVEL_PARAMETER_FIELD, top.clone());
        }
        return;
    }
    // The Level an element names in its record's id lists (RE-174): the
    // second list's if it names any, else the first's, if exactly one
    // recovered Level is named. A beam or brace naming more than one also
    // lists the Level(s) below its own: its Reference Level is the highest
    // (RE-175), kept apart as it is proven for those classes only.
    let (Some(stream), Some(offset)) = (
        element.fields.iter().find_map(|(n, v)| match v {
            InstanceField::String(s) if n == "m_source_stream" => Some(s.clone()),
            _ => None,
        }),
        element.fields.iter().find_map(|(n, v)| match v {
            InstanceField::Integer { value, .. } if n == "m_source_offset" => {
                usize::try_from(*value).ok()
            }
            _ => None,
        }),
    ) else {
        return;
    };
    let Ok(inflated) = rf.inflated_partition(&stream) else {
        return;
    };
    let buf = inflated.bytes();
    let at = offset + crate::partition_element_records::REFERENCE_LIST_OFFSET;
    let Some(first) = crate::partition_element_records::decode_reference_list(buf, at) else {
        return;
    };
    let second = at
        .checked_add(4 + first.len() * 8)
        .and_then(|at| crate::partition_element_records::decode_reference_list(buf, at))
        .unwrap_or_default();
    let ids: BTreeSet<u32> = names.keys().copied().collect();
    let mut named = crate::element_record_level_refs::named_levels(&second, &ids);
    if named.is_empty() {
        named = crate::element_record_level_refs::named_levels(&first, &ids);
    }
    if named.len() > 1 && element.class == "Stair" {
        // A stair whose association record gives no Base and Top Level
        // lists them, and at most the Level above its top (RE-176).
        if let Some((base, top)) = stair_levels_from_list(&named, elevations) {
            push(element, lp::LEVEL_PARAMETER_FIELD, names[&base].clone());
            push(element, lp::TOP_LEVEL_PARAMETER_FIELD, names[&top].clone());
            element
                .fields
                .push((LEVEL_FROM_LIST_FIELD.into(), InstanceField::Bool(true)));
        }
        return;
    }
    if named.len() > 1 {
        if let Some(level) = highest_level(&named, elevations) {
            push(
                element,
                REFERENCE_LEVEL_FROM_LIST_FIELD,
                names[&level].clone(),
            );
        }
        return;
    }
    if let [only] = named[..] {
        push(element, lp::LEVEL_PARAMETER_FIELD, names[&only].clone());
        element
            .fields
            .push((LEVEL_FROM_LIST_FIELD.into(), InstanceField::Bool(true)));
    }
}

/// The fields of a record's graph [`attach_levels_32`] reads, by the
/// record's class: a wall's Top Constraint (`m_upToLevelId`), a roof's Base
/// Level (`m_baseLevelId`), a stair's Base and Top Level (`m_baseLevelId` and
/// `m_topLevelId`; `m_bottomId` and `m_topId` on a sketched `Stairs`), a
/// family instance's Schedule Level (`m_scheduleOnlyLevelId`), a beam's or
/// brace's Reference Level (`FamInstCurveDriver`'s `m_refLevelId`), the sketch
/// plane it lies on (`m_assocSketchPlaneId`) and its host, a beam system
/// (`m_hostId`), what a sketch plane lies on
/// (`OnDatumPlaneRef`'s `m_datumPlaneId`), and a duct's or pipe's start Level
/// (`m_idLevelStart`). Each list holds `m_id`, which the
/// check of a record against its identity reads; no other field of the graph
/// is built (#1335), and a record of another class builds none but `m_id`.
fn level_read_fields(class: &str) -> Option<&'static [&'static str]> {
    Some(match class {
        "SWall" | "ArcWall" => &["m_id", "m_upToLevelId"],
        "Roof" => &["m_id", "m_baseLevelId"],
        "StairsElement" => &["m_id", "m_baseLevelId", "m_topLevelId"],
        "Stairs" => &["m_id", "m_bottomId", "m_topId"],
        "FamilyInstance" => &[
            "m_id",
            "m_scheduleOnlyLevelId",
            "m_refLevelId",
            "m_assocSketchPlaneId",
            "m_hostId",
        ],
        "SketchPlane" => &["m_id", "m_datumPlaneId"],
        "RbsDuctCurve" | "RbsPipeCurve" => &["m_id", "m_idLevelStart"],
        _ => &["m_id"],
    })
}

/// What one record names: its Element base's Level, and from its graph a
/// roof's or stair's base Level, a wall's or stair's top Level, a Schedule
/// Level, an MEP curve's start Level and a framing member's reference Level, or
/// the sketch plane it lies on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct NamedLevels {
    base: Option<u32>,
    own_base: Option<u32>,
    top: Option<u32>,
    schedule: Option<u32>,
    curve_start: Option<u32>,
    reference: Option<u32>,
    sketch_plane: Option<u32>,
    hosted: bool,
}

/// What a sketch plane lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LiesOn {
    Level(u32),
    /// Nothing (`DummyPlaneRef`).
    Nothing,
    /// The face of an element (`GeomOnPlaneRef`), or a datum that is no Level.
    Other,
}

/// Keep `found` for `id`, or nothing where two copies of the record disagree.
fn agree_levels<T: PartialEq + Copy>(map: &mut BTreeMap<u32, Option<T>>, id: u32, found: T) {
    let slot = map.entry(id).or_insert(Some(found));
    if *slot != Some(found) {
        *slot = None;
    }
}

/// Give each element on Revit 2015 to 2023 the Level parameters its own
/// native record names (RE-369), as 2024's association record gives them
/// (RE-172): `m_assocLevelId` of its Element base, which the export writes as
/// `Level`, `Base Constraint` or `Base Level` by class; a wall's
/// `m_upToLevelId` (`Top Constraint`) and a stair's top Level (`Top Level`);
/// where the base names none, a roof's or stair's base Level (`Base Level`),
/// a family instance's `m_scheduleOnlyLevelId` (`Level`), a duct's or pipe's
/// `m_idLevelStart` and a beam's or brace's `FamInstCurveDriver.m_refLevelId`
/// (`Reference Level`). Each is written only where it is one of `levels`, the
/// Levels [`crate::partition_level_records`] recovers, and every copy of the
/// record names the same one. The graphs are read only for walls and for
/// elements whose base names no Level, projected to the fields
/// `level_read_fields` lists.
///
/// The Level so written is also the one the element stands on, whose storey the
/// export puts it in (#2395), where its element record's list names none and
/// where only its height or another element gave it one. A beam or brace takes it
/// whatever its list says: the list may name the Level it reaches up from
/// (RE-119). One whose own record names none has the Level its element record's
/// second list names (`listed_framing`), or, where that names none, as on 2015, the
/// one its sketch plane lies on. Either is its `Reference Level` too (RE-544). On a sketch
/// plane that lies on nothing the second list's Level isn't Revit's for 3,436 of 4,031 beams
/// of a contributor's project (#2414). Revit has all of them on the Level at height 0, which
/// is also the file's first. So such a beam is given that one where one Level is both, and
/// none otherwise, nor where it's in a beam system. One on a plane that lies on something
/// else, or that isn't read, is given none.
pub(super) fn attach_levels_32(
    rf: &mut RevitFile,
    revit_version: u32,
    levels: &[crate::partition_level_records::PartitionLevel],
    listed_framing: &BTreeSet<u32>,
    groups: [&mut Vec<DecodedElement>; 6],
) {
    use crate::element_record_level_refs as refs;
    use crate::native_document::{self, Options};
    use crate::native_json::identifier_i64;
    use crate::partition_level_parameters as lp;
    if !LEVEL_32BIT_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let mut groups = groups;
    let ids = |pick: &dyn Fn(&DecodedElement) -> bool, groups: &[&mut Vec<DecodedElement>; 6]| {
        groups
            .iter()
            .flat_map(|group| group.iter())
            .filter(|element| pick(element))
            .filter_map(|element| element.id.map(u64::from))
            .collect::<BTreeSet<u64>>()
    };
    let selected = ids(&|_| true, &groups);
    if selected.is_empty() {
        return;
    }
    let names: BTreeMap<u32, &str> = levels
        .iter()
        .map(|level| (level.element_id, level.name.as_str()))
        .collect();
    if names.is_empty() {
        return;
    }
    let level = |value: i64| {
        u32::try_from(value)
            .ok()
            .filter(|id| names.contains_key(id))
    };
    // Every element's Element base, its graph left undecoded: the id the base
    // names, as stored, so that one naming a Level that was not recovered is
    // told from one naming none.
    let mut bases: BTreeMap<u32, Option<i64>> = BTreeMap::new();
    let base_options = Options {
        selected_ids: selected,
        graph_classes: Some(BTreeSet::new()),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    if native_document::extract_graphs(rf, &base_options, |record| {
        if let (Some(base), Ok(id)) = (&record.base, u32::try_from(record.identity.element_id)) {
            agree_levels(&mut bases, id, base.associated_level_id);
        }
        Ok(())
    })
    .is_err()
    {
        return;
    }
    // The graphs of walls (including curtain walls, which `attach_curtain_walls`
    // has already renamed) and of the elements whose base names no Level.
    let graphed = ids(
        &|element| {
            element.class == "Wall"
                || element.class == CURTAIN_WALL_CLASS
                || element.id.is_some_and(|id| match bases.get(&id) {
                    Some(Some(raw)) => *raw <= 0,
                    // Copies that disagree, or a base that was not read, may name a
                    // Level: no other field stands in for it.
                    Some(None) | None => false,
                })
        },
        &groups,
    );
    let mut graphs: BTreeMap<u32, Option<NamedLevels>> = BTreeMap::new();
    // The Level each sketch plane lies on.
    let mut planes: BTreeMap<u32, Option<LiesOn>> = BTreeMap::new();
    if !graphed.is_empty() {
        let framing = !ids(&|element| element.class == "StructuralFraming", &groups).is_empty();
        let graph_options = Options {
            selected_ids: graphed,
            selected_classes: framing
                .then(|| "SketchPlane".to_string())
                .into_iter()
                .collect(),
            graph_fields: Some(level_read_fields),
            releases: native_document::NATIVE_RELEASES,
            ..Options::default()
        };
        let read = native_document::extract_graphs(rf, &graph_options, |record| {
            let (Some(graph), Ok(id)) = (
                record.graph.as_ref(),
                u32::try_from(record.identity.element_id),
            ) else {
                return Ok(());
            };
            let Some(root) = graph.objects.first() else {
                return Ok(());
            };
            let field = |object: &crate::native_parameters::GraphObject, name: &str| {
                object
                    .fields
                    .get(name)
                    .and_then(identifier_i64)
                    .and_then(level)
            };
            if record.class_name.as_deref() == Some("SketchPlane") {
                let on = graph
                    .objects
                    .iter()
                    .find_map(|object| match object.class_name.as_str() {
                        "OnDatumPlaneRef" => field(object, "m_datumPlaneId").map(LiesOn::Level),
                        "DummyPlaneRef" => Some(LiesOn::Nothing),
                        _ => None,
                    });
                agree_levels(&mut planes, id, on.unwrap_or(LiesOn::Other));
                return Ok(());
            }
            let mut drivers = graph
                .objects
                .iter()
                .filter(|object| object.class_name == "FamInstCurveDriver");
            let reference = match (drivers.next(), drivers.next()) {
                (Some(driver), None) => field(driver, "m_refLevelId"),
                _ => None,
            };
            agree_levels(
                &mut graphs,
                id,
                NamedLevels {
                    base: None,
                    own_base: field(root, "m_baseLevelId").or_else(|| field(root, "m_bottomId")),
                    top: field(root, "m_upToLevelId")
                        .or_else(|| field(root, "m_topLevelId"))
                        .or_else(|| field(root, "m_topId")),
                    schedule: field(root, "m_scheduleOnlyLevelId"),
                    curve_start: field(root, "m_idLevelStart"),
                    reference,
                    sketch_plane: root
                        .fields
                        .get("m_assocSketchPlaneId")
                        .and_then(identifier_i64)
                        .and_then(|id| u32::try_from(id).ok()),
                    hosted: root
                        .fields
                        .get("m_hostId")
                        .and_then(identifier_i64)
                        .is_some_and(|id| id > 0),
                },
            );
            Ok(())
        });
        if read.is_err() {
            graphs.clear();
            planes.clear();
        }
    }
    // The file's first Level, where that is at height 0.
    let first = levels
        .iter()
        .min_by_key(|level| level.element_id)
        .filter(|level| level.elevation_feet.abs() < 1e-6)
        .map(|level| level.element_id);
    for element in groups.iter_mut().flat_map(|group| group.iter_mut()) {
        let Some(id) = element.id else {
            continue;
        };
        let raw = bases.get(&id).copied().flatten();
        let named = NamedLevels {
            base: raw.and_then(level),
            ..graphs.get(&id).copied().flatten().unwrap_or_default()
        };
        // A base naming a Level that was not recovered says the element has
        // one, so no other field stands in for it.
        let base_unrecovered = raw.is_some_and(|raw| raw > 0 && level(raw).is_none());
        // A beam's or brace's Reference Level is its own field: its Schedule
        // Level is another parameter, and never stands in for it.
        let schedule = if element.class == "StructuralFraming" {
            None
        } else {
            named.schedule
        };
        // What the sketch plane of a beam or brace without a Level of its own lies on.
        let plane = named
            .sketch_plane
            .filter(|_| element.class == "StructuralFraming" && named.reference.is_none())
            .map(|plane| planes.get(&plane).copied().flatten())
            .map(|on| on.unwrap_or(LiesOn::Other));
        if matches!(plane, Some(LiesOn::Nothing | LiesOn::Other)) {
            element.fields.retain(|(name, _)| {
                name != refs::LEVEL_REFERENCE_FIELD && name != refs::LEVEL_BIND_SOURCE_FIELD
            });
        }
        let on_first = first.filter(|_| plane == Some(LiesOn::Nothing) && !named.hosted);
        let listed = record_level(element).filter(|_| listed_framing.contains(&id));
        let lies_on = match plane {
            Some(LiesOn::Level(level)) if listed.is_none() => Some(level),
            _ => None,
        };
        let mut push = |field: &str, level: u32| {
            if let Some(name) = names.get(&level) {
                // A duct's own record named its reference level (RE-371): the
                // same name is not pushed a second time.
                let held = element.fields.iter().any(|(key, value)| {
                    key == field && matches!(value, InstanceField::String(held) if held == *name)
                });
                if !held {
                    element
                        .fields
                        .push((field.into(), InstanceField::String((*name).into())));
                }
            }
        };
        let own = named
            .base
            .or(named.own_base)
            .or(schedule)
            .or(named.curve_start);
        if !base_unrecovered {
            if let Some(level) = own {
                push(lp::LEVEL_PARAMETER_FIELD, level);
            } else if let Some(level) = named.reference.or(listed).or(lies_on).or(on_first) {
                push(REFERENCE_LEVEL_FIELD, level);
            }
        }
        if let Some(level) = named.top {
            push(lp::TOP_LEVEL_PARAMETER_FIELD, level);
        }
        let stands_on = own
            .or(named.reference)
            .map(|level| (level, refs::NATIVE_LEVEL_SOURCE))
            .or(lies_on.map(|level| (level, refs::SKETCH_PLANE_LEVEL_SOURCE)))
            .or(on_first.map(|level| (level, refs::OWN_PLANE_LEVEL_SOURCE)))
            .filter(|_| !base_unrecovered);
        if let Some((level, source)) = stands_on.filter(|_| !names_its_level(element)) {
            rebind_record_level(element, level, source);
        }
    }
}

/// A stair's Base and Top Level from the Levels its record lists: the
/// lowest and the next above it (RE-176). `None` unless every named Level
/// has an elevation and the lowest three are at distinct elevations.
pub(super) fn stair_levels_from_list(
    named: &[u32],
    elevations: &BTreeMap<u32, f64>,
) -> Option<(u32, u32)> {
    let mut by_height: Vec<(f64, u32)> = named
        .iter()
        .map(|id| Some((*elevations.get(id)?, *id)))
        .collect::<Option<_>>()?;
    by_height.sort_by(|a, b| a.0.total_cmp(&b.0));
    let above = |low: f64, high: f64| high - low > 1e-6;
    match by_height[..] {
        [(b, base), (t, top)] if above(b, t) => Some((base, top)),
        [(b, base), (t, top), (n, _), ..] if above(b, t) && above(t, n) => Some((base, top)),
        _ => None,
    }
}

/// The Level of `named` with the highest elevation; `None` unless every
/// named Level has an elevation and the highest is unique (RE-175).
pub(super) fn highest_level(named: &[u32], elevations: &BTreeMap<u32, f64>) -> Option<u32> {
    let mut by_height: Vec<(f64, u32)> = named
        .iter()
        .map(|id| Some((*elevations.get(id)?, *id)))
        .collect::<Option<_>>()?;
    by_height.sort_by(|a, b| b.0.total_cmp(&a.0));
    match by_height[..] {
        [(top, id), (next, _), ..] if top - next > 1e-6 => Some(id),
        _ => None,
    }
}

/// The releases on which a column that names three or more Levels is given one
/// by its base (#1842, RE-469): 2027, the release of the one model it was
/// measured on (RE-353).
const BASE_LEVEL_REVIT_VERSIONS: &[u32] = &[2027];

/// RE-59: give each record-backed element whose record names two Levels
/// its base constraint ([`crate::element_record_level_refs::base_constraint_level`])
/// as its host Level, from the Levels' own elevations (RE-51). Nothing
/// changes where the Levels' elevations are not recovered.
///
/// A beam or brace takes the highest Level its record names instead, whatever
/// their number: its Reference Level (RE-175, [`highest_level`]), which is the
/// storey Revit's export puts it in. On the two BIM4LCA timber office files the
/// 47 beams that name two Levels are in the highest's storey and in the base
/// constraint's in none (RE-454).
pub(super) fn resolve_base_constraint_levels(
    revit_version: u32,
    elevations: &BTreeMap<u32, f64>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    if elevations.is_empty() {
        return;
    }
    let base_levels = BASE_LEVEL_REVIT_VERSIONS.contains(&revit_version);
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        let mut named = Vec::new();
        let mut base = None;
        for (name, value) in &element.fields {
            match (name.as_str(), value) {
                (refs::CONSTRAINT_LEVELS_FIELD, InstanceField::Vector(ids)) => {
                    named = ids
                        .iter()
                        .filter_map(|id| match id {
                            InstanceField::ElementId { id, .. } => Some(*id),
                            _ => None,
                        })
                        .collect();
                }
                ("m_locationZ", InstanceField::Float { value, .. }) => base = Some(*value),
                _ => {}
            }
        }
        // #1842, RE-469: on the release that is measured, a structural column
        // that names three or more Levels takes the highest at or below its
        // base. It rests on one model (docs/one-project-rules.md).
        if element.class == "StructuralColumn" && named.len() > 2 {
            let level = base
                .filter(|_| base_levels)
                .and_then(|z| refs::below_base_level(&named, elevations, z));
            if let Some(level) = level {
                bind_record_level(element, level, refs::COLUMN_BASE_LEVEL_SOURCE);
            }
            continue;
        }
        let (level, source) = if element.class == "StructuralFraming" {
            (
                highest_level(&named, elevations),
                refs::FRAMING_REFERENCE_LEVEL_SOURCE,
            )
        } else {
            (
                base.and_then(|z| refs::base_constraint_level(&named, elevations, z)),
                refs::BASE_CONSTRAINT_SOURCE,
            )
        };
        let Some(level) = level else {
            continue;
        };
        bind_record_level(element, level, source);
    }
}

/// Bind each Revit 2023 structural framing element whose record's second list
/// names no Level to the one Level at its record box's top, in place of the
/// Level its first list names (RE-119). `listed` holds the others, which keep the
/// Level the second list names, their Reference Level (RE-544). A
/// beam sits under its reference Level: on a 2023 project Revit's export
/// puts four beams spanning 3.2 to 4.0 m on the 4.0 m Level, and four
/// foundation beams spanning -0.8 to 0.0 m on the 0.0 m Level, where their
/// records name the 0.0 m Level and none. Nothing changes where no Level, or
/// more than one, is at the top. It runs on every release of the 32-bit
/// records, 2008 to 2023 (`REVIT_32BIT_RELEASES`). Only 2023 is measured
/// against Revit's export, on 8 beams of one file. Held to the project's 2024
/// save, whose beams are bound by another rule (RE-454), the 41 beams of
/// `rst_basic` 2016 and the 27 of each of its saves of 2017 to 2023 that this
/// rule binds have the same storey; the 2015 save shares no ElementId with
/// those, and 2008 to 2014 have no sample file (RE-461).
pub(super) fn resolve_framing_top_levels(
    elevations: &BTreeMap<u32, f64>,
    listed: &BTreeSet<u32>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    const TOLERANCE_FEET: f64 = 1e-3;
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        if element.class != "StructuralFraming" || element.id.is_some_and(|id| listed.contains(&id))
        {
            continue;
        }
        let float = |wanted: &str| {
            element.fields.iter().find_map(|(name, value)| match value {
                InstanceField::Float { value, .. } if name == wanted => Some(*value),
                _ => None,
            })
        };
        let (Some(base), Some(height)) = (float("m_locationZ"), float("m_bboxHeight")) else {
            continue;
        };
        let top = base + height;
        let mut at_top = elevations
            .iter()
            .filter(|(_, elevation)| (**elevation - top).abs() <= TOLERANCE_FEET)
            .map(|(id, _)| *id);
        let (Some(level), None) = (at_top.next(), at_top.next()) else {
            continue;
        };
        rebind_record_level(element, level, FRAMING_TOP_LEVEL_SOURCE);
    }
}

/// Whether `element` is bound to a Level that its element record's list names, or
/// that objects it names carry, and is no beam or brace.
fn names_its_level(element: &DecodedElement) -> bool {
    use crate::element_record_level_refs as refs;
    element.class != "StructuralFraming"
        && record_level(element).is_some()
        && !matches!(
            level_source(element),
            Some(
                refs::BASE_ELEVATION_SOURCE
                    | refs::BASE_AT_LEVEL_SOURCE
                    | refs::SAME_CLASS_HOST_SOURCE
            )
        )
}

/// [`bind_record_level`], in place of any Level `element` is bound to.
fn rebind_record_level(element: &mut DecodedElement, level: u32, source: &str) {
    use crate::element_record_level_refs as refs;
    element.fields.retain(|(name, _)| {
        name != refs::LEVEL_REFERENCE_FIELD && name != refs::LEVEL_BIND_SOURCE_FIELD
    });
    bind_record_level(element, level, source);
}

pub(super) fn bind_record_level(element: &mut DecodedElement, level: u32, source: &str) {
    use crate::element_record_level_refs as refs;
    for (name, value) in element.fields.iter_mut() {
        if name == "m_level_bound" {
            *value = InstanceField::Bool(true);
        }
    }
    element.fields.push((
        refs::LEVEL_REFERENCE_FIELD.into(),
        InstanceField::ElementId { tag: 0, id: level },
    ));
    element.fields.push((
        refs::LEVEL_BIND_SOURCE_FIELD.into(),
        InstanceField::String(source.into()),
    ));
}

pub(super) fn element_ids_field(element: &DecodedElement, field: &str) -> Vec<u32> {
    element
        .fields
        .iter()
        .find_map(|(name, value)| match value {
            InstanceField::Vector(ids) if name == field => Some(
                ids.iter()
                    .filter_map(|id| match id {
                        InstanceField::ElementId { id, .. } => Some(*id),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

pub(super) fn record_level(element: &DecodedElement) -> Option<u32> {
    element.fields.iter().find_map(|(name, value)| match value {
        InstanceField::ElementId { id, .. }
            if name == crate::element_record_level_refs::LEVEL_REFERENCE_FIELD =>
        {
            Some(*id)
        }
        _ => None,
    })
}

/// RE-60: a Level for record-backed elements whose record names none.
///
/// - A railing takes the Level of the one stair or ramp its record names,
///   where that has one.
/// - A plumbing fixture takes the Level the objects its record names carry
///   ([`crate::partition_level_records::scan_level_objects`]), where they
///   carry one (RE-68 §6). On Snowdon Towers that is Revit's storey for all
///   4 such fixtures, where their base elevation gives another.
/// - Any other element takes that Level only where it is also the highest
///   Level at or below the element's base
///   ([`crate::element_record_level_refs::level_at_or_below`]). For light
///   fixtures, slab edges and wall sweeps the objects alone name a Level
///   other than Revit's on 73 of the 214 that name one.
pub(super) fn resolve_hosted_levels(
    rf: &mut RevitFile,
    elevations: &BTreeMap<u32, f64>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    if elevations.is_empty() {
        return;
    }
    let pending = elements.iter().flat_map(|list| list.iter()).any(|element| {
        record_level(element).is_none()
            && !element_ids_field(element, refs::REFERENCES_FIELD).is_empty()
    });
    if !pending {
        return;
    }
    let hosts: BTreeMap<u32, Option<u32>> = elements
        .iter()
        .flat_map(|list| list.iter())
        .filter(|element| matches!(element.class.as_str(), "Stair" | "Ramp"))
        .filter_map(|element| Some((element.id?, record_level(element))))
        .collect();
    let declared = match crate::elem_table::parse_records(rf) {
        Ok(records) => crate::elem_table::declared_ids(&records),
        Err(_) => return,
    };
    let level_ids: BTreeSet<u32> = elevations.keys().copied().collect();
    let level_objects =
        crate::partition_level_records::scan_level_objects(rf, &declared, &level_ids);
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        if record_level(element).is_some() {
            continue;
        }
        let references = element_ids_field(element, refs::REFERENCES_FIELD);
        if references.is_empty() {
            continue;
        }
        if element.class == "Railing" {
            let named: Vec<&Option<u32>> =
                references.iter().filter_map(|id| hosts.get(id)).collect();
            if let [Some(level)] = named.as_slice() {
                bind_record_level(element, *level, refs::HOST_SOURCE);
            }
            continue;
        }
        let carried: BTreeSet<u32> = references
            .iter()
            .filter_map(|id| level_objects.get(id).copied())
            .collect();
        let base = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == "m_locationZ" => Some(*value),
            _ => None,
        });
        let (Some(&level), 1) = (carried.first(), carried.len()) else {
            continue;
        };
        if element.class == "PlumbingFixture" {
            bind_record_level(element, level, refs::PLUMBING_LEVEL_OBJECT_SOURCE);
            continue;
        }
        let Some(base) = base else {
            continue;
        };
        if refs::level_at_or_below(elevations, base) == Some(level) {
            bind_record_level(element, level, refs::LEVEL_OBJECT_SOURCE);
        }
    }
}

/// The building storeys of `levels` and their elevations.
pub(super) fn storeys_of(
    levels: &[crate::partition_level_records::PartitionLevel],
) -> BTreeMap<u32, f64> {
    levels
        .iter()
        .filter(|level| level.building_story != Some(false))
        .map(|level| (level.element_id, level.elevation_feet))
        .collect()
}

/// RE-553: put each ramp on the storey its bottom gives
/// ([`crate::element_record_level_refs::storey_at_base`]), in place of the Level its record
/// lists. That one is its Base Level, which can be far below it: a ramp is on no Level.
pub(super) fn resolve_ramp_levels(
    storeys: &BTreeMap<u32, f64>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        if element.class != "Ramp" {
            continue;
        }
        let storey = record_base_feet(element).and_then(|base| refs::storey_at_base(storeys, base));
        if let Some(storey) = storey {
            rebind_record_level(element, storey, refs::BASE_ELEVATION_SOURCE);
        }
    }
}

/// The elements of `elements` that have a record box and no Level yet, but for the parts of
/// another element, which are where their whole is.
pub(super) fn unplaced_elements(elements: &[&[DecodedElement]]) -> BTreeSet<u32> {
    elements
        .iter()
        .flat_map(|list| list.iter())
        .filter(|element| {
            record_level(element).is_none()
                && record_base_feet(element).is_some()
                && !STAIR_PART_CLASSES.contains(&element.class.as_str())
                && !element
                    .fields
                    .iter()
                    .any(|(name, _)| name == AGGREGATE_WHOLE_FIELD)
        })
        .filter_map(|element| element.id)
        .collect()
}

/// The elements of `elements` that were given one of several Levels their element record lists,
/// by the height of their base, and every column. Each may be on another one by its own record
/// ([`place_on_storeys`]).
pub(super) fn leveled_by_base(elements: &[&[DecodedElement]]) -> BTreeSet<u32> {
    elements
        .iter()
        .flat_map(|list| list.iter())
        .filter(|element| is_column_class(&element.class) || chosen_by_base(element))
        .filter_map(|element| element.id)
        .collect()
}

fn chosen_by_base(element: &DecodedElement) -> bool {
    use crate::element_record_level_refs as refs;
    matches!(
        level_source(element),
        Some(refs::BASE_CONSTRAINT_SOURCE | refs::COLUMN_BASE_LEVEL_SOURCE)
    )
}

/// What gave `element` its Level.
fn level_source(element: &DecodedElement) -> Option<&str> {
    use crate::element_record_level_refs as refs;
    element.fields.iter().find_map(|(name, value)| match value {
        InstanceField::String(source) if name == refs::LEVEL_BIND_SOURCE_FIELD => {
            Some(source.as_str())
        }
        _ => None,
    })
}

/// RE-553: put each of the [`unplaced_elements`] on the Level its own native record is on, or,
/// where it's on none, on the storey its bottom gives
/// ([`crate::element_record_level_refs::storey_at_base`]), as in Revit's exports. `stored` holds
/// what those records say; an element whose record isn't read isn't in it and stays without.
/// `levels` and `storeys` hold the elevations of every Level and of the building storeys.
///
/// An element given one of several Levels by its base ([`leveled_by_base`]) goes to the one its
/// own record is on. A column that starts far above its Base Level has the wrong one by its base
/// (RE-598). Then [`follow_work_planes_and_owners`].
pub(super) fn place_on_storeys(
    rf: &mut RevitFile,
    [levels, storeys]: [&BTreeMap<u32, f64>; 2],
    unplaced: &BTreeSet<u32>,
    stored: &BTreeMap<u32, StoredPlace>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    if stored.is_empty() || storeys.is_empty() {
        return;
    }
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        let Some((id, place)) = element.id.and_then(|id| Some((id, stored.get(&id)?))) else {
            continue;
        };
        let own = place.level.filter(|level| levels.contains_key(level));
        if !unplaced.contains(&id) {
            let other = own.filter(|level| record_level(element) != Some(*level));
            if let (Some(level), true) = (other, chosen_by_base(element)) {
                rebind_record_level(element, level, refs::ASSOCIATED_LEVEL_SOURCE);
            }
            continue;
        }
        let (level, source) = if place.level.is_some() {
            (own, refs::ASSOCIATED_LEVEL_SOURCE)
        } else {
            (
                record_base_feet(element).and_then(|base| refs::storey_at_base(storeys, base)),
                refs::BASE_ELEVATION_SOURCE,
            )
        };
        if let Some(level) = level {
            bind_record_level(element, level, source);
        }
    }
    follow_work_planes_and_owners(rf, levels, stored, elements);
}

/// RE-598: a Level for the family instances that have only the storey their height gives, where
/// Revit's export has another way to one (revit-ifc's `LevelUtil.GetBaseLevelIdForElement`,
/// CLEANROOM.md source 5).
///
/// - One on a work plane is on its Schedule Level, or on the Level that plane lies on.
/// - One nested directly in such an instance, or in a beam, a brace or a column, is on that
///   one's Level, however far from it the part is.
///
/// A part of a part has neither: Revit asks only the instance it's directly in, and a nested one
/// names no Level.
fn follow_work_planes_and_owners(
    rf: &mut RevitFile,
    levels: &BTreeMap<u32, f64>,
    stored: &BTreeMap<u32, StoredPlace>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    let by_height =
        |element: &DecodedElement| level_source(element) == Some(refs::BASE_ELEVATION_SOURCE);
    let place_of = |element: &DecodedElement| element.id.and_then(|id| stored.get(&id)).copied();
    let on_plane = |element: &DecodedElement| {
        place_of(element).filter(|place| place.on_work_plane && place.owner.is_none())
    };
    let planes: BTreeSet<u64> = elements
        .iter()
        .flat_map(|list| list.iter())
        .filter(|element| by_height(element))
        .filter_map(on_plane)
        .filter(|place| place.schedule_level.is_none())
        .filter_map(|place| place.host.map(u64::from))
        .collect();
    let datums = crate::native_instance_rooms::datums_of_planes(rf, &planes).unwrap_or_default();
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        let Some(place) = on_plane(element).filter(|_| by_height(element)) else {
            continue;
        };
        let level = place
            .schedule_level
            .or_else(|| datums.get(&place.host?).copied())
            .filter(|level| levels.contains_key(level));
        if let Some(level) = level {
            rebind_record_level(element, level, refs::WORK_PLANE_LEVEL_SOURCE);
        }
    }
    let owners: BTreeMap<u32, u32> = elements
        .iter()
        .flat_map(|list| list.iter())
        .filter(|element| {
            place_of(element).is_some_and(|place| {
                place.owner.is_none()
                    && (place.on_work_plane
                        || element.class == "StructuralFraming"
                        || is_column_class(&element.class))
            }) && !by_height(element)
        })
        .filter_map(|element| Some((element.id?, record_level(element)?)))
        .collect();
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        let owner = place_of(element)
            .filter(|_| by_height(element))
            .and_then(|place| place.owner);
        if let Some(level) = owner.and_then(|owner| owners.get(&owner)) {
            rebind_record_level(element, *level, refs::OWNER_LEVEL_SOURCE);
        }
    }
}

/// A record-backed element's base elevation, feet.
pub(super) fn record_base_feet(element: &DecodedElement) -> Option<f64> {
    element.fields.iter().find_map(|(name, value)| match value {
        InstanceField::Float { value, .. } if name == "m_locationZ" => Some(*value),
        _ => None,
    })
}

/// RE-68: a stair or ramp that names no Level, or several (a multistory
/// stair names three), takes the one Level its base sits exactly at, so
/// its railings can follow it (RE-60). On Snowdon Towers these are the
/// three multistory stairs, whose base is L3's elevation; Revit writes
/// each one on L3 and again on L4.
pub(super) fn resolve_base_at_level(
    elevations: &BTreeMap<u32, f64>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        if record_level(element).is_some() || !matches!(element.class.as_str(), "Stair" | "Ramp") {
            continue;
        }
        let Some(base) = record_base_feet(element) else {
            continue;
        };
        let mut at = elevations
            .iter()
            .filter(|(_, at)| (**at - base).abs() <= 1e-3);
        if let (Some((&level, _)), None) = (at.next(), at.next()) {
            bind_record_level(element, level, refs::BASE_AT_LEVEL_SOURCE);
        }
    }
}

/// RE-68: a Level for record-backed elements still without one after RE-59
/// and RE-60.
///
/// - An element takes the Level of the one element of its own class its
///   record names, where that has one: the parts of a nested light-fixture
///   family follow the fixture that holds them. Not a sub-division of a
///   toposolid, which names the one it divides and stands on its own (RE-524),
///   nor a surface of the ground, which names the ground it's set in (RE-643),
///   nor a foundation, which names the ones it joins (RE-553).
/// - Otherwise an element of [`ELEVATION_PLACED_CLASSES`] takes the storey
///   its base elevation gives
///   ([`crate::element_record_level_refs::storey_at_base`]). The other classes
///   are placed last ([`place_on_storeys`]).
///
/// Measured on Snowdon Towers against every copy Revit writes of each
/// element (a multistory stair and its railings appear once per storey).
pub(super) fn resolve_remaining_levels(
    storeys: &BTreeMap<u32, f64>,
    elements: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    if storeys.is_empty() {
        return;
    }
    let leveled: BTreeMap<u32, (String, u32)> = elements
        .iter()
        .flat_map(|list| list.iter())
        .filter_map(|element| Some((element.id?, (element.class.clone(), record_level(element)?))))
        .collect();
    for element in elements.iter_mut().flat_map(|list| list.iter_mut()) {
        if record_level(element).is_some() {
            continue;
        }
        let references = element_ids_field(element, refs::REFERENCES_FIELD);
        let same_class: BTreeSet<u32> = references
            .iter()
            .filter_map(|id| leveled.get(id))
            .filter(|(class, _)| *class == element.class)
            .map(|(_, level)| *level)
            .collect();
        let hosts = references
            .iter()
            .filter(|id| {
                leveled
                    .get(id)
                    .is_some_and(|(class, _)| *class == element.class)
            })
            .count();
        let apart = matches!(
            element.class.as_str(),
            "Toposolid" | "TopographySurface" | "StructuralFoundation"
        );
        if let (1, Some(&level), false) = (hosts, same_class.first(), apart) {
            bind_record_level(element, level, refs::SAME_CLASS_HOST_SOURCE);
            continue;
        }
        if !ELEVATION_PLACED_CLASSES.contains(&element.class.as_str()) {
            continue;
        }
        if let Some(level) =
            record_base_feet(element).and_then(|base| refs::storey_at_base(storeys, base))
        {
            bind_record_level(element, level, refs::BASE_ELEVATION_SOURCE);
        }
    }
}

pub(super) fn levels_from_storeys_and_names(
    walls: &[PartitionArcWall],
    level_names: &[String],
) -> Vec<DecodedElement> {
    let recovery = partition_arc_walls::recover_storeys_from_arc_walls(walls, level_names);
    // A name that no Level's elevation confirms is not a storey: the names
    // are candidates from partition strings, and on a file whose Levels are
    // not read they are often not the model's (a Revit 2026 house gave
    // `Ground floor`, `Level 1` and `Roof`, none of its four Levels, and a
    // family with no Levels gave `Level 1` and `Roof`), each written at
    // elevation 0 (RE-124). Such a file has no storeys (fail closed).
    if recovery.storeys.is_empty() {
        return Vec::new();
    }
    recovery
        .storeys
        .into_iter()
        .enumerate()
        .map(|(i, s)| level_decoded(&s.name, Some(s.elevation_feet), i))
        .collect()
}

pub(super) fn level_decoded(name: &str, elevation: Option<f64>, index: usize) -> DecodedElement {
    let mut fields = vec![
        ("m_name".into(), InstanceField::String(name.to_string())),
        ("m_isBuildingStory".into(), InstanceField::Bool(true)),
        (
            "m_source".into(),
            InstanceField::String("partition_schema_mvp".into()),
        ),
    ];
    if let Some(elev) = elevation {
        fields.push((
            "m_elevation".into(),
            InstanceField::Float {
                value: elev,
                size: 8,
            },
        ));
    }
    let confidence = if elevation.is_some() { 0.75 } else { 0.55 };
    DecodedElement {
        id: None,
        class: "Level".into(),
        fields,
        byte_range: index..index,
        provenance: ElementProvenance::partition(
            "partition",
            index,
            "partition_schema_mvp",
            "partition_schema_mvp::level",
            confidence,
            if elevation.is_none() {
                Some("elevation_unknown")
            } else {
                None
            },
        ),
    }
}
