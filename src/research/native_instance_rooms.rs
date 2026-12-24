//! The room Revit has a family instance in (RE-551).
//!
//! An element Revit's MEP tools know, a light, a terminal, a fixture or a fitting among them,
//! stores it: `FamInstDesignPropertyManager` of its record, or the electrical one, names a
//! room (`m_idRoom`) and an MEP space (`m_idSpace`). Revit's exports put the element in the
//! room, or, where it names none, in the space.
//!
//! One that stores neither is in the room whose saved solid holds the centre of its box, or
//! the point its family carries for this, its room calculation point:
//! `Family.m_hasRoomCalculationPoint` says whether it does, and the family's own document has
//! it in a `RoomCalculationPoint`.

use crate::RevitFile;
use crate::element_record_plan_profiles::{PlanProfile, inside};
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::identifier_i64;
use crate::native_saved_mesh::level_faces::{self, LevelFace};
use crate::native_saved_scene::{GRAPH_VALUES, extract_at_detail, graphics_of};
use std::collections::{BTreeMap, BTreeSet};

fn options(selected_ids: BTreeSet<u64>, fields: crate::native_document::GraphFields) -> Options {
    Options {
        selected_ids,
        graph_fields: Some(fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    }
}

/// The id `fields` names at `name`, where it's one of an element.
fn named(fields: &Fv, name: &str) -> Option<u64> {
    let id = u64::try_from(identifier_i64(fields.get(name)?)?).ok()?;
    (id > 0).then_some(id)
}

/// The fields of the first object of `record` of class `class`.
fn object<'a>(record: &'a Record, class: &str) -> Option<&'a Fv> {
    let objects = &record.graph.as_ref()?.objects;
    objects
        .iter()
        .find(|object| object.class_name == class)
        .map(|object| &object.fields)
}

/// Where an element's own record has it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StoredPlace {
    /// The room a family instance stores, or else its MEP space.
    pub room: Option<u32>,
    /// The Level it's on (`m_assocLevelId`), RE-553. `None` for one that's on none.
    pub level: Option<u32>,
    /// The Schedule Level of a family instance on a work plane (`m_scheduleOnlyLevelId`), RE-598.
    pub schedule_level: Option<u32>,
    /// Whether it's a family instance based on a work plane (`m_workPlaneBased`), RE-598.
    pub on_work_plane: bool,
    /// What a family instance is placed on (`m_hostId`), such as a sketch plane.
    pub host: Option<u32>,
    /// The family instance it's nested in (`m_superInstanceId`), RE-598.
    pub owner: Option<u32>,
}

/// Where each of `elements` is by its own record, by ElementId. One whose record isn't read is
/// left out.
pub fn stored_places(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, StoredPlace>> {
    let mut found = BTreeMap::new();
    if elements.is_empty() {
        return Ok(found);
    }
    let options = options(elements.clone(), |_| {
        Some(&[
            "m_id",
            "m_assocLevelId",
            "m_idRoom",
            "m_idSpace",
            "m_scheduleOnlyLevelId",
            "m_workPlaneBased",
            "m_hostId",
            "m_superInstanceId",
        ])
    });
    extract_graphs(rf, &options, |record| {
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let room = graph
            .objects
            .iter()
            .filter(|object| object.class_name.ends_with("FamInstDesignPropertyManager"))
            .find_map(|object| {
                named(&object.fields, "m_idRoom").or(named(&object.fields, "m_idSpace"))
            });
        let own = graph.objects.first();
        let id = |id: Option<u64>| id.and_then(|id| u32::try_from(id).ok());
        let own_id = |name: &str| id(own.and_then(|own| named(&own.fields, name)));
        found.insert(
            record.identity.element_id,
            StoredPlace {
                room: id(room),
                level: own_id("m_assocLevelId"),
                schedule_level: own_id("m_scheduleOnlyLevelId"),
                on_work_plane: own
                    .and_then(|own| own.fields.get("m_workPlaneBased")?.as_bool())
                    .unwrap_or(false),
                host: own_id("m_hostId"),
                owner: own_id("m_superInstanceId"),
            },
        );
        Ok(())
    })?;
    Ok(found)
}

/// What each of the sketch planes `planes` lies on where that's a datum, such as a Level, by
/// ElementId. One on the face of an element, or whose record isn't read, is left out.
pub fn datums_of_planes(
    rf: &mut RevitFile,
    planes: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u32, u32>> {
    let mut found = BTreeMap::new();
    if planes.is_empty() {
        return Ok(found);
    }
    let options = options(planes.clone(), |_| Some(&["m_id", "m_datumPlaneId"]));
    extract_graphs(rf, &options, |record| {
        let datum = object(&record, "OnDatumPlaneRef").and_then(|on| named(on, "m_datumPlaneId"));
        let plane = u32::try_from(record.identity.element_id).ok();
        let datum = datum.and_then(|id| u32::try_from(id).ok());
        if let (Some(plane), Some(datum)) = (plane, datum) {
            found.insert(plane, datum);
        }
        Ok(())
    })?;
    Ok(found)
}

/// Three finite numbers.
fn triple(value: &Fv) -> Option<[f64; 3]> {
    let [x, y, z] = value.as_array()? else {
        return None;
    };
    let read = [x.as_f64()?, y.as_f64()?, z.as_f64()?];
    read.iter().all(|v| v.is_finite()).then_some(read)
}

/// The rotation, by its rows, and the origin of a placement.
fn placement(value: &Fv) -> Option<([[f64; 3]; 3], [f64; 3])> {
    let [a, b, c] = value.get("m_3x3")?.as_array()? else {
        return None;
    };
    Some((
        [triple(a)?, triple(b)?, triple(c)?],
        triple(value.get("m_or")?)?,
    ))
}

/// The room calculation point of each of `families` whose document has one, in the family's
/// coordinates.
fn points_of_families(
    rf: &mut RevitFile,
    families: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, [f64; 3]>> {
    const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let class = BTreeSet::from(["RoomCalculationPoint".to_string()]);
    let records = crate::native_family_forms::family_records_in(
        rf,
        families,
        &class,
        &NATIVE_RELEASES,
        None,
    )?;
    let point = |graph: &crate::native_parameters::ObjectGraph| {
        let object = |class: &str| {
            let object = graph.objects.iter().find(|o| o.class_name == class)?;
            Some(&object.fields)
        };
        let own = placement(object("RoomCalculationPoint")?.get("m_trf")?)?;
        (own == (IDENTITY, [0.0; 3])).then_some(())?;
        triple(object("GPoint")?.get("m_coord")?)
    };
    Ok(records
        .iter()
        .filter_map(|(family, records)| {
            // A record may be held in several partitions, the newest copy last.
            let copies: BTreeMap<u64, _> = records.iter().map(|(id, of)| (*id, of)).collect();
            let graph = copies.values().next().filter(|_| copies.len() == 1)?;
            Some((*family, point(graph)?))
        })
        .collect())
}

/// Where each of `instances`, by ElementId with its family type, has its family's room
/// calculation point, in the project's coordinates: `None` for one that isn't read. An
/// instance whose family carries none is left out.
pub fn own_points(
    rf: &mut RevitFile,
    instances: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, Option<[f64; 3]>>> {
    let mut found = BTreeMap::new();
    if instances.is_empty() {
        return Ok(found);
    }
    let mut families: BTreeSet<u64> = BTreeSet::new();
    let of_class = Options {
        selected_classes: BTreeSet::from(["Family".to_string()]),
        ..options(BTreeSet::new(), |_| {
            Some(&["m_id", "m_hasRoomCalculationPoint"])
        })
    };
    extract_graphs(rf, &of_class, |record| {
        let has = object(&record, "Family")
            .and_then(|family| family.get("m_hasRoomCalculationPoint")?.as_bool());
        if has == Some(true) {
            families.insert(record.identity.element_id);
        }
        Ok(())
    })?;
    if families.is_empty() {
        return Ok(found);
    }
    let mut family_of: BTreeMap<u64, u64> = BTreeMap::new();
    let types = instances.values().copied().collect();
    let options_of_types = options(types, |_| Some(&["m_id", "m_familyId"]));
    extract_graphs(rf, &options_of_types, |record| {
        let family = object(&record, "FamilySymbol").and_then(|of| named(of, "m_familyId"));
        if let Some(family) = family.filter(|family| families.contains(family)) {
            family_of.insert(record.identity.element_id, family);
        }
        Ok(())
    })?;
    let with_one: BTreeSet<u64> = instances
        .iter()
        .filter(|(_, of)| family_of.contains_key(of))
        .map(|(id, _)| *id)
        .collect();
    if with_one.is_empty() {
        return Ok(found);
    }
    let points = points_of_families(rf, &families)?;
    found.extend(with_one.iter().map(|id| (*id, None)));
    // The parts of a placement are listed too: a field is kept by its own name alone.
    let placed = options(with_one, |_| {
        Some(&["m_id", "m_flippedX", "m_flippedY", "m_Trf", "m_3x3", "m_or"])
    });
    extract_graphs(rf, &placed, |record| {
        let id = record.identity.element_id;
        let point = || {
            let [x, y, z] = *points.get(family_of.get(instances.get(&id)?)?)?;
            let instance = object(&record, "FamilyInstance")?;
            let (rows, origin) = placement(object(&record, "InstanceInfo")?.get("m_Trf")?)?;
            // A flipped instance is drawn by a mirrored symbol, which the point isn't.
            let flip = |name: &str| {
                Some(if instance.get(name)?.as_bool()? {
                    -1.0
                } else {
                    1.0
                })
            };
            let (x, y) = (x * flip("m_flippedX")?, y * flip("m_flippedY")?);
            let at = |row: usize| {
                let [a, b, c] = rows[row];
                origin[row] + a * x + b * y + c * z
            };
            Some([at(0), at(1), at(2)])
        };
        found.insert(id, point());
        Ok(())
    })?;
    Ok(found)
}

/// A room's or an MEP space's solid, model feet.
#[derive(Debug, Clone)]
pub struct RoomSolid {
    pub id: u32,
    /// Whether it's only the room's outline, of one whose solid isn't even: a ceiling or a
    /// step may end the room before the outline's top or bottom does.
    pub uneven: bool,
    /// The widest gap that was closed between two edges of a floor or a ceiling, feet, where
    /// it's read by those.
    pub gap_feet: Option<f64>,
    shape: Shape,
    low: [f64; 3],
    high: [f64; 3],
}

#[derive(Debug, Clone)]
enum Shape {
    /// The triangles of its saved solid.
    Mesh(Vec<[[f64; 3]; 3]>),
    /// The floors and ceilings of its saved solid, where a wall of it isn't meshed.
    Levels(Vec<LevelFace>),
    /// Its outline, from the floor to the top.
    Prism(PlanProfile),
}

impl RoomSolid {
    /// The room of `outline` from `bottom` to `top`, for one whose saved solid isn't read.
    pub fn prism(
        id: u32,
        uneven: bool,
        outline: PlanProfile,
        [bottom, top]: [f64; 2],
    ) -> Option<Self> {
        let [low_x, low_y, high_x, high_y] = outline.plan_extent_feet()?;
        Some(Self {
            id,
            uneven,
            gap_feet: None,
            shape: Shape::Prism(outline),
            low: [low_x, low_y, bottom],
            high: [high_x, high_y, top],
        })
    }

    /// The solid that has these floors and ceilings, whose edges left a gap of `gap_feet`.
    fn of_levels(id: u32, (faces, gap_feet): (Vec<LevelFace>, f64)) -> Self {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for face in &faces {
            for corner in face.loops.iter().flatten() {
                let at = [corner[0], corner[1], face.height(*corner)];
                for axis in 0..3 {
                    low[axis] = low[axis].min(at[axis]);
                    high[axis] = high[axis].max(at[axis]);
                }
            }
        }
        Self {
            id,
            uneven: false,
            gap_feet: Some(gap_feet),
            shape: Shape::Levels(faces),
            low,
            high,
        }
    }

    /// Whether it's the mesh of the saved solid.
    pub fn is_meshed(&self) -> bool {
        matches!(self.shape, Shape::Mesh(_))
    }

    /// The solid's extents.
    pub fn extents(&self) -> ([f64; 3], [f64; 3]) {
        (self.low, self.high)
    }

    /// Whether the box around the solid holds `point`.
    pub fn box_holds(&self, point: [f64; 3]) -> bool {
        (0..3).all(|axis| (self.low[axis]..=self.high[axis]).contains(&point[axis]))
    }

    /// How many triangles or corners [`Self::holds`] looks at.
    pub fn work(&self) -> usize {
        match &self.shape {
            Shape::Mesh(triangles) => triangles.len(),
            Shape::Levels(faces) => faces
                .iter()
                .flat_map(|face| &face.loops)
                .map(Vec::len)
                .sum(),
            Shape::Prism(outline) => outline.vertex_count(),
        }
    }

    /// Whether it's no more than the room's outline up to its height, where its solid isn't read.
    pub fn is_outline(&self) -> bool {
        matches!(self.shape, Shape::Prism(_))
    }

    /// Whether the solid holds `point`. Of a mesh, a ray from it leaves the solid an odd
    /// number of times. The ray's direction is one no wall or floor runs along.
    pub fn holds(&self, point: [f64; 3]) -> bool {
        const RAY: [f64; 3] = [0.577_31, 0.211_317, 0.788_733];
        let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let crossed = |[a, b, c]: &[[f64; 3]; 3]| {
            let (ab, ac) = (less(*b, *a), less(*c, *a));
            let across = cross(RAY, ac);
            let turn = dot(ab, across);
            if turn == 0.0 {
                return false;
            }
            let from = less(point, *a);
            let u = dot(from, across) / turn;
            let along = cross(from, ab);
            let v = dot(RAY, along) / turn;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dot(ac, along) / turn > 0.0
        };
        let around = |outer: &[(f64, f64)], voids: &[Vec<(f64, f64)>]| {
            let at = (point[0], point[1]);
            inside(outer, at) && !voids.iter().any(|void| inside(void, at))
        };
        match &self.shape {
            Shape::Mesh(triangles) => triangles.iter().filter(|t| crossed(t)).count() % 2 == 1,
            Shape::Levels(faces) => level_faces::holds(faces, point),
            Shape::Prism(outline) => {
                self.box_holds(point)
                    && (around(&outline.outer_xy, &outline.inner_xy)
                        || outline
                            .pieces
                            .iter()
                            .any(|piece| around(&piece.outer_xy, &piece.inner_xy)))
            }
        }
    }
}

/// Each of `rooms` by the floors and ceilings of its saved solid, or why it can't be read so.
pub fn solids_by_their_levels(
    rf: &mut RevitFile,
    rooms: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, Result<RoomSolid, String>>> {
    if rooms.is_empty() {
        return Ok(BTreeMap::new());
    }
    let records = graphics_of(rf, rooms.clone(), true)?;
    let graph = |id: u64| records.get(&id)?.graph.as_ref();
    let read = |id: u64| -> Result<RoomSolid, String> {
        let own = graph(id).ok_or("no saved solid")?;
        let faces = level_faces::level_faces(own, &graph).map_err(|error| format!("{error:#}"))?;
        let id = u32::try_from(id).map_err(|error| error.to_string())?;
        Ok(RoomSolid::of_levels(id, faces))
    };
    Ok(rooms.iter().map(|id| (*id, read(*id))).collect())
}

/// The saved solid of each of `rooms`, the ElementIds of rooms and MEP spaces, in their
/// order. One with a face that isn't meshed is read by its floors and ceilings
/// ([`solids_by_their_levels`]), and left out where that can't be done either.
pub fn room_solids(rf: &mut RevitFile, rooms: &BTreeSet<u64>) -> anyhow::Result<Vec<RoomSolid>> {
    if rooms.is_empty() {
        return Ok(Vec::new());
    }
    let options = Options {
        selected_ids: rooms.clone(),
        releases: NATIVE_RELEASES,
        max_graph_values: GRAPH_VALUES,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = extract_at_detail(rf, &options, 3)?;
    let solid = |element: &crate::native_saved_scene::SavedElement| {
        let meshes = &element.meshes;
        if !meshes.diagnostics.is_empty() || meshes.unbounded_faces > 0 {
            return None;
        }
        let mut triangles = Vec::new();
        for face in &meshes.primitives {
            for corners in &face.triangles {
                let corner = |i: usize| face.vertices.get(corners[i] as usize).copied();
                triangles.push([corner(0)?, corner(1)?, corner(2)?]);
            }
        }
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for corner in triangles.iter().flatten() {
            for axis in 0..3 {
                low[axis] = low[axis].min(corner[axis]);
                high[axis] = high[axis].max(corner[axis]);
            }
        }
        (!triangles.is_empty()).then_some(())?;
        Some(RoomSolid {
            id: u32::try_from(element.identity.element_id).ok()?,
            uneven: false,
            gap_feet: None,
            shape: Shape::Mesh(triangles),
            low,
            high,
        })
    };
    let mut solids: Vec<RoomSolid> = scene.elements.iter().filter_map(solid).collect();
    let meshed: BTreeSet<u64> = solids.iter().map(|solid| u64::from(solid.id)).collect();
    let others = rooms.difference(&meshed).copied().collect();
    let others = solids_by_their_levels(rf, &others)?;
    solids.extend(others.into_values().filter_map(Result::ok));
    solids.sort_by_key(|solid| solid.id);
    Ok(solids)
}
