//! Walls cut by the columns joined to them (RE-522).
//!
//! Where a wall's own record holds a cut pair with a column, Revit's export takes
//! the volume the two share out of the wall (`NativeWall::cut_by`).
//! `RevitFile::wall_columns` holds those pairs. rvt-rs draws a wall from its line,
//! its joins and its layers, which run on through such a column, so this step takes
//! the column's body out of the wall's: an end inside the column stops at the
//! column's face, every layer alike, and a wall the column stands in is in two parts.
//!
//! It runs after the saved-mesh pass, on what that pass leaves drawn: a wall that
//! stands where its mesh does already ends at the column, and the two bodies share
//! nothing. Read are a wall that is one extrusion, or several standing on each
//! other, and a column that is one upright box, an extrusion or a mesh, whose
//! sides run along and across the wall. Every other wall and column is left as it
//! is.
//!
//! The second step here ends a wall's layers at an opening that takes its whole end
//! (RE-521). Where a wall stops at another, each of its layers goes on to the layer of
//! the other it meets, past the wall's square end, but only where that end is: over the
//! height of such an opening Revit's exports have nothing of the wall beyond it. A column
//! that takes the end does the same, and so does a floor the wall's top is stepped under
//! (RE-565).

use super::IfcModel;
use super::body_geometry::{Placement, Point2, Ring, convex_hull, profile_rings, signed_area};
use super::entities::{
    BrepTriangle, Extrusion, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape,
};
use super::export_content::{
    ELEMENT_RECORD_PROPERTY_SET, WALL_LAYER_JOIN_BODY_SOURCE, WALL_LAYER_JOIN_END_AT_FLOOR,
    WALL_LAYER_JOIN_END_AT_OPENING, WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY,
    WALL_TOP_COVER_BODY_HEIGHT_SOURCE, WALL_TOP_STEPPED_BODY_HEIGHT_SOURCE,
};
use super::opening_voids::{OpeningPrism, Openings, openings_by_host};
use crate::vector_math::{cross, dot};
use std::collections::{BTreeMap, HashMap};

/// Property of a wall that says what its body gives way to
/// ([`WALL_CUT_AT_JOINED_COLUMNS`]); `CutByElementIds` names them.
pub const WALL_CUT_SOURCE_PROPERTY: &str = "BodyCutSource";

/// [`WALL_CUT_SOURCE_PROPERTY`]: the columns joined to the wall.
pub const WALL_CUT_AT_JOINED_COLUMNS: &str = "wall_cut_at_joined_columns";

/// How near two lines are one, feet.
const SAME_LINE_FEET: f64 = 1e-5;

/// How near a corner of a column's mesh, whose coordinates are single precision,
/// is to the corner it stands for, feet, and how near, relative, the mesh's volume
/// is to the box's.
const MESH_CORNER_FEET: f64 = 1e-3;
const SAME_VOLUME: f64 = 1e-3;

/// How low, feet, a stretch of a wall may be and not be drawn on its own.
const LOWEST_STRETCH_FEET: f64 = 1e-3;

/// How far short of a wall's faces an opening may stop and still go through it, feet.
const THROUGH_FEET: f64 = 0.02;
/// How far short of a wall's end an opening may stop and still take it, feet. One that
/// leaves 0.013 ft leaves the layers.
const REACHES_FEET: f64 = 1e-3;
/// The cosine below which two walls meet squarely.
const SQUARE_COSINE: f64 = 1e-6;

/// The most columns one wall is cut at, and the most lines its outline is read on
/// along each axis: a wall with more is left as it is.
const COLUMNS_MAX: usize = 64;
const LINES_MAX: usize = 512;

/// The most corners a wall's outline has, and the most work one wall's cuts take: the
/// cells its plan is laid out in times the corners each is held to, over all its cuts. A
/// wall past either is left as it is. A wall of twenty corners cut at three columns takes
/// about a thousandth of it.
const CORNERS_MAX: usize = 256;
const WORK_MAX: usize = 50_000_000;

/// The most corners the outline round a column's mesh is read with.
const HULL_MAX: usize = 64;

/// An upright prism in a wall's own frame: its outline, and its lowest and
/// highest point above the wall's base.
#[derive(Clone)]
pub(super) struct Prism {
    pub ring: Ring,
    pub low: f64,
    pub high: f64,
}

/// A rectangle along the axes of a wall's frame: its lowest and highest X, then Y.
type Rect = [f64; 4];

/// What is taken out of a wall: its number, its plan in the wall's frame, and its
/// lowest and highest point above the wall's base.
type Cutter = (u32, Rect, f64, f64);

/// A column's body in the model: the four corners of its plan, and its lowest and
/// highest point.
struct Column {
    corners: Ring,
    low: f64,
    high: f64,
}

/// Take the columns of `pairs` out of the walls they name, by ElementId. Returns
/// how many walls changed.
///
/// Where a column takes the whole end of a wall that stops at another, nothing of the wall
/// is beyond the column: the layers that would go on to the other's have no end left to go on
/// from (RE-565), as at an opening ([`end_layers_at_openings`]).
pub(super) fn cut_walls_at_columns(model: &mut IfcModel, pairs: &BTreeMap<u32, Vec<u32>>) -> usize {
    if pairs.is_empty() {
        return 0;
    }
    let columns: HashMap<u32, Column> = model
        .entities
        .iter()
        .filter_map(|entity| Some((tag(entity, "IFCCOLUMN")?, column_body(entity)?)))
        .collect();
    let places = wall_places(model);
    let mut changed = 0;
    for entity in &mut model.entities {
        let Some(id) = tag(entity, "IFCWALL") else {
            continue;
        };
        let Some(named) = pairs.get(&id).filter(|named| named.len() <= COLUMNS_MAX) else {
            continue;
        };
        if cut_wall(entity, named, &columns, &places).is_some() {
            changed += 1;
        }
    }
    changed
}

/// Where an opening takes the whole end of a wall that stops at another, and whose
/// layers go on to the other's, end them at the opening over its height. Returns how
/// many walls changed. An opening that leaves a sliver of the square end, 0.013 ft on
/// the BIM4LCA timber housing, leaves the layers too, as in Revit's export.
pub(super) fn end_layers_at_openings(model: &mut IfcModel) -> usize {
    let openings = openings_by_host(model);
    end_layers(model, WALL_LAYER_JOIN_END_AT_OPENING, |index, _| {
        let Some(Openings::Kept(found)) = openings.get(&index) else {
            return Vec::new();
        };
        found
            .iter()
            .filter_map(OpeningPrism::upright_box)
            .zip(0..)
            .map(|([[x0, x1], [y0, y1], [low, high]], at)| (at, [x0, x1, y0, y1], low, high))
            .collect()
    })
}

/// The same where a floor above takes it: a wall whose top is stepped down under a floor has
/// nothing over that step on the layers that go on past the floor's edge, where the floor
/// covers all of the wall's square end (RE-565). It runs before a column is taken out.
pub(super) fn end_layers_at_floors(model: &mut IfcModel) -> usize {
    end_layers(model, WALL_LAYER_JOIN_END_AT_FLOOR, |_, entity| {
        covered_runs(entity).unwrap_or_default()
    })
}

/// End the layers of each wall that stops at another at whichever of `boxes` takes its whole
/// end, over the box's height, and note `source`. Returns how many walls changed.
fn end_layers(
    model: &mut IfcModel,
    source: &str,
    boxes: impl Fn(usize, &IfcEntity) -> Vec<Cutter>,
) -> usize {
    let layered: Vec<usize> = model
        .entities
        .iter()
        .enumerate()
        .filter(|(_, entity)| tag(entity, "IFCWALL").is_some() && layers_joined(entity))
        .map(|(index, _)| index)
        .collect();
    if layered.is_empty() {
        return 0;
    }
    let places = wall_places(model);
    let mut changed = 0;
    for index in layered {
        let entity = &mut model.entities[index];
        let cutters = past_ends(entity, &boxes(index, entity), &places);
        if cutters.is_empty() || take_out(entity, &cutters).is_none() {
            continue;
        }
        changed += 1;
        let IfcEntity::BuildingElement {
            property_set: Some(own),
            ..
        } = entity
        else {
            continue;
        };
        let name = WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY;
        if !own.properties.iter().any(|property| property.name == name) {
            own.properties.push(Property {
                name: name.into(),
                value: PropertyValue::Text(source.into()),
            });
        }
    }
    changed
}

/// Where a wall that's in several parts has none over its lowest: along it, across it and
/// over the height of the parts beside them. `None` for a wall in one part, or in more than
/// this reads.
fn covered_runs(entity: &IfcEntity) -> Option<Vec<Cutter>> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape: Some(shape),
        ..
    } = entity
    else {
        return None;
    };
    let prisms = wall_prisms(body, Some(shape))?;
    let (lowest, upper) = prisms.split_first()?;
    if upper.is_empty() || upper.len() > COLUMNS_MAX {
        return None;
    }
    let whole = bounds(&lowest.ring);
    let along = if whole[3] - whole[2] > whole[1] - whole[0] {
        2
    } else {
        0
    };
    let mut limits: Vec<f64> = upper
        .iter()
        .flat_map(|part| [part.low, part.high])
        .collect();
    limits.sort_by(f64::total_cmp);
    limits.dedup_by(|a, b| *a - *b <= LOWEST_STRETCH_FEET);
    let mut out = Vec::new();
    for pair in limits.windows(2) {
        let middle = (pair[0] + pair[1]) / 2.0;
        let mut runs: Vec<[f64; 2]> = upper
            .iter()
            .filter(|part| part.low < middle && middle < part.high)
            .map(|part| bounds(&part.ring))
            .map(|part| [part[along], part[along + 1]])
            .collect();
        if runs.is_empty() {
            continue;
        }
        runs.push([whole[along + 1]; 2]);
        runs.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut from = whole[along];
        for [start, end] in runs {
            if start - from > SAME_LINE_FEET {
                let mut rect = whole;
                rect[along] = from;
                rect[along + 1] = start;
                out.push((0, rect, pair[0], pair[1]));
            }
            from = from.max(end);
        }
    }
    Some(out)
}

/// Whether the wall's layers end where they meet another wall's.
fn layers_joined(entity: &IfcEntity) -> bool {
    let IfcEntity::BuildingElement {
        property_set: Some(own),
        ..
    } = entity
    else {
        return false;
    };
    own.properties.iter().any(|property| {
        property.name == "BodySource"
            && matches!(&property.value, PropertyValue::Text(source)
                if source == WALL_LAYER_JOIN_BODY_SOURCE)
    })
}

/// Where a wall stands in plan: its line's middle, the direction it runs and half its
/// thickness.
pub(super) struct WallPlace {
    at: Point2,
    along: Point2,
    half: f64,
}

/// Where each wall of the model stands, by ElementId.
pub(super) fn wall_places(model: &IfcModel) -> HashMap<u32, WallPlace> {
    model
        .entities
        .iter()
        .filter_map(|entity| Some((tag(entity, "IFCWALL")?, wall_place(entity)?)))
        .collect()
}

/// See [`WallPlace`]. `None` for a wall with no outline of its own.
fn wall_place(entity: &IfcEntity) -> Option<WallPlace> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        rotation_radians,
        extrusion: Some(body),
        ..
    } = entity
    else {
        return None;
    };
    let (wide, deep) = match body.profile_override.as_ref() {
        Some(profile) => {
            let [x0, x1, y0, y1] = bounds(&profile_rings(profile)?.0);
            (x1 - x0, y1 - y0)
        }
        None => (body.width_feet, body.depth_feet),
    };
    let placement = Placement::new(Some(*location), *rotation_radians);
    let along = if wide >= deep {
        (placement.cos, placement.sin)
    } else {
        (-placement.sin, placement.cos)
    };
    Some(WallPlace {
        at: (location[0], location[1]),
        along,
        half: wide.min(deep) / 2.0,
    })
}

/// The walls this one stops at, in its own frame: where each lies, the direction it
/// runs and half its thickness.
fn stops_at(entity: &IfcEntity, places: &HashMap<u32, WallPlace>) -> Vec<WallPlace> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        rotation_radians,
        property_set: Some(own),
        ..
    } = entity
    else {
        return Vec::new();
    };
    let placement = Placement::new(Some(*location), *rotation_radians);
    let value = |name: String| {
        own.properties
            .iter()
            .find(|property| property.name == name)
            .map(|property| &property.value)
    };
    ["Start", "End"]
        .iter()
        .filter_map(|end| {
            let PropertyValue::Boolean(false) = value(format!("Join{end}RunsThrough"))? else {
                return None;
            };
            let PropertyValue::Integer(id) = value(format!("Join{end}WallElementId"))? else {
                return None;
            };
            let other = places.get(&u32::try_from(*id).ok()?)?;
            let turned = |(x, y): Point2| {
                (
                    placement.cos * x + placement.sin * y,
                    placement.cos * y - placement.sin * x,
                )
            };
            Some(WallPlace {
                at: turned((other.at.0 - location[0], other.at.1 - location[1])),
                along: turned(other.along),
                half: other.half,
            })
        })
        .collect()
}

/// Which of the wall's two ends stop at another wall: the one at `ends[0]` along it, and the
/// one at `ends[1]`. It runs along the first axis of its own frame, or else (`along_x` false)
/// along the second.
pub(super) fn stopped_ends(
    entity: &IfcEntity,
    places: &HashMap<u32, WallPlace>,
    along_x: bool,
    ends: [f64; 2],
) -> [bool; 2] {
    let along_and_across = |(x, y): Point2| if along_x { (x, y) } else { (y, x) };
    let mut stopped = [false; 2];
    for other in stops_at(entity, places) {
        let (at, off) = along_and_across(other.at);
        let (runs_along, runs_across) = along_and_across(other.along);
        // Where the other's line crosses this one's. Two that run alike have no such place.
        if runs_across.abs() <= SQUARE_COSINE {
            continue;
        }
        let crossing = at - off * runs_along / runs_across;
        let end = usize::from((crossing - ends[1]).abs() < (crossing - ends[0]).abs());
        stopped[end] = true;
    }
    stopped
}

/// What lies past each of `boxes` that takes a whole end at which the wall stops at another:
/// from the box on, across the wall's thickness, over the box's height, under its number. A box
/// is an opening, a column or what a floor covers. It takes the end where it reaches the line
/// the shortest layer stops at, or the near face of a wall that this one meets squarely: past
/// that face the layers only run into the other wall's own. A wall that goes on to the other's
/// line keeps what the box leaves of it.
fn past_ends(
    entity: &IfcEntity,
    boxes: &[Cutter],
    places: &HashMap<u32, WallPlace>,
) -> Vec<Cutter> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        ..
    } = entity
    else {
        return Vec::new();
    };
    let Some((ring, holes)) = body.profile_override.as_ref().and_then(profile_rings) else {
        return Vec::new();
    };
    if !holes.is_empty() || ring.len() > CORNERS_MAX || !runs_along_axes(&ring, SAME_LINE_FEET) {
        return Vec::new();
    }
    let [x0, x1, y0, y1] = bounds(&ring);
    let along = usize::from(y1 - y0 > x1 - x0);
    let on = |p: &Point2, axis: usize| if axis == 0 { p.0 } else { p.1 };
    let (ends, sides) = if along == 0 {
        ([x0, x1], [y0, y1])
    } else {
        ([y0, y1], [x0, x1])
    };
    // Which of its two ends, the lower and the higher along it, stop at another wall.
    let mut stops = [false; 2];
    let mut faces = [f64::NEG_INFINITY, f64::INFINITY];
    for other in stops_at(entity, places) {
        let at = on(&other.at, along);
        let end = usize::from((at - ends[1]).abs() < (at - ends[0]).abs());
        stops[end] = true;
        // A wall that ends on the other's line does so by itself, not layer by layer:
        // Revit keeps what lies between that line and the box.
        let to_line = (at - ends[end]).abs() <= REACHES_FEET;
        if on(&other.along, along).abs() <= SQUARE_COSINE && !to_line {
            faces[end] = if end == 0 {
                at + other.half
            } else {
                at - other.half
            };
        }
    }
    // Each layer runs between two of the lines along the wall. The square end is
    // where the shortest stops.
    let mut across: Vec<f64> = ring.iter().map(|p| on(p, 1 - along)).collect();
    across.sort_by(f64::total_cmp);
    across.dedup_by(|a, b| *a - *b <= SAME_LINE_FEET);
    let mut square = faces;
    for pair in across.windows(2) {
        let middle = (pair[0] + pair[1]) / 2.0;
        let [low, high] = (0..ring.len())
            .map(|at| (&ring[at], &ring[(at + 1) % ring.len()]))
            .filter(|(a, b)| (on(a, 1 - along) < middle) != (on(b, 1 - along) < middle))
            .map(|(a, _)| on(a, along))
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| {
                [low.min(at), high.max(at)]
            });
        square = [square[0].max(low), square[1].min(high)];
    }
    let mut out = Vec::new();
    for &(id, [x0, x1, y0, y1], low, high) in boxes {
        let (x, y) = ([x0, x1], [y0, y1]);
        let (run, width) = if along == 0 { (x, y) } else { (y, x) };
        if width[0] > sides[0] + THROUGH_FEET || width[1] < sides[1] - THROUGH_FEET {
            continue;
        }
        let beyond = |from: f64, to: f64| {
            let side = [sides[0] - 1.0, sides[1] + 1.0];
            if along == 0 {
                [from, to, side[0], side[1]]
            } else {
                [side[0], side[1], from, to]
            }
        };
        let mut push = |rect: Rect| out.push((id, rect, low, high));
        if stops[1]
            && run[1] >= square[1] - REACHES_FEET
            && run[0] < square[1]
            && ends[1] - run[1] > SAME_LINE_FEET
        {
            push(beyond(run[1], ends[1] + 1.0));
        }
        if stops[0]
            && run[0] <= square[0] + REACHES_FEET
            && run[1] > square[0]
            && run[0] - ends[0] > SAME_LINE_FEET
        {
            push(beyond(ends[0] - 1.0, run[0]));
        }
    }
    if out.len() > COLUMNS_MAX {
        out.clear();
    }
    out
}

/// The ElementId of `entity`, where it is a building element of `class`.
fn tag(entity: &IfcEntity, class: &str) -> Option<u32> {
    match entity {
        IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } if ifc_type == class => tag.parse().ok(),
        _ => None,
    }
}

/// A column that is one upright box: the extrusion of a rectangle, or a mesh of
/// one.
fn column_body(entity: &IfcEntity) -> Option<Column> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        rotation_radians,
        extrusion,
        solid_shape,
        representation_map_index: None,
        ..
    } = entity
    else {
        return None;
    };
    let (corners, low, high) = match (solid_shape, extrusion) {
        (
            Some(SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            }),
            _,
        ) => box_mesh(vertices_feet, triangles)?,
        (None, Some(body)) => {
            let (width, depth) = match &body.profile_override {
                None => (body.width_feet, body.depth_feet),
                Some(ProfileDef::Rectangle {
                    width_feet,
                    depth_feet,
                }) => (*width_feet, *depth_feet),
                Some(_) => return None,
            };
            let (x, y) = (width / 2.0, depth / 2.0);
            let corners = vec![(-x, -y), (x, -y), (x, y), (-x, y)];
            (corners, 0.0, body.height_feet)
        }
        _ => return None,
    };
    let placement = Placement::new(Some(*location), *rotation_radians);
    let corners: Ring = corners
        .into_iter()
        .map(|(x, y)| {
            let [x, y, _] = placement.apply([x, y, 0.0]);
            (x, y)
        })
        .collect();
    let (low, high) = (location[2] + low, location[2] + high);
    (corners.iter().all(|p| p.0.is_finite() && p.1.is_finite())
        && signed_area(&corners).abs() > SAME_LINE_FEET
        && low.is_finite()
        && high.is_finite()
        && high > low)
        .then_some(Column { corners, low, high })
}

/// The plan corners of a mesh that is one upright box, and its lowest and highest
/// point. Points along its sides, where a wall's faces meet them, are no corners.
/// `None` for any other mesh, one with something cut from it included.
fn box_mesh(vertices: &[[f64; 3]], triangles: &[BrepTriangle]) -> Option<(Ring, f64, f64)> {
    if vertices.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let corners = corners_round(vertices.iter().map(|v| (v[0], v[1])).collect());
    if corners.len() != 4 {
        return None;
    }
    let (low, high) = vertices
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
            (low.min(v[2]), high.max(v[2]))
        });
    let mut volume = 0.0;
    for &BrepTriangle(a, b, c) in triangles {
        let at = |i: u32| vertices.get(i as usize).copied();
        let (a, b, c) = (at(a)?, at(b)?, at(c)?);
        volume += dot(a, cross(b, c)) / 6.0;
    }
    let whole = signed_area(&corners).abs() * (high - low);
    ((volume.abs() - whole).abs() <= SAME_VOLUME * whole).then_some((corners, low, high))
}

/// The corners of the smallest convex outline round `points`, but for those within
/// [`MESH_CORNER_FEET`] of the line through their neighbours. None where it has
/// more than [`HULL_MAX`].
fn corners_round(points: Vec<Point2>) -> Ring {
    let mut ring = convex_hull(points);
    if ring.len() > HULL_MAX {
        return Vec::new();
    }
    let mut at = 0;
    while ring.len() > 3 && at < ring.len() {
        let n = ring.len();
        let (before, p, after) = (ring[(at + n - 1) % n], ring[at], ring[(at + 1) % n]);
        let (dx, dy) = (after.0 - before.0, after.1 - before.1);
        let off = dx * (p.1 - before.1) - dy * (p.0 - before.0);
        if off.abs() <= MESH_CORNER_FEET * dx.hypot(dy) {
            ring.remove(at);
            at = 0;
        } else {
            at += 1;
        }
    }
    ring
}

/// The wall's outline as prisms: one extrusion, or several standing on each other
/// in the form a wall under a floor in part has (RE-320).
pub(super) fn wall_prisms(body: &Extrusion, solid: Option<&SolidShape>) -> Option<Vec<Prism>> {
    let prism = |ring: Ring, low: f64, height: f64| {
        (ring.len() >= 3 && low.is_finite() && (low + height).is_finite() && height > 0.0)
            .then_some(Prism {
                ring,
                low,
                high: low + height,
            })
    };
    let outline = |profile: &ProfileDef| {
        let (outer, holes) = profile_rings(profile)?;
        holes.is_empty().then_some(outer)
    };
    let whole = |body: &Extrusion| {
        let ring = match &body.profile_override {
            Some(profile) => outline(profile)?,
            None => outline(&ProfileDef::Rectangle {
                width_feet: body.width_feet,
                depth_feet: body.depth_feet,
            })?,
        };
        prism(ring, 0.0, body.height_feet)
    };
    let Some(solid) = solid else {
        return Some(vec![whole(body)?]);
    };
    let items = match solid {
        SolidShape::Compound(items) => items.as_slice(),
        one => std::slice::from_ref(one),
    };
    items
        .iter()
        .map(|item| match item {
            SolidShape::ExtrudedArea(body) => whole(body),
            SolidShape::PlacedExtrusion {
                profile,
                origin_feet: [x, y, z],
                axis,
                ref_direction,
                depth_feet,
            } if *axis == [0.0, 0.0, 1.0] && *ref_direction == [1.0, 0.0, 0.0] => {
                let ring = outline(profile)?;
                prism(
                    ring.into_iter().map(|p| (p.0 + x, p.1 + y)).collect(),
                    *z,
                    *depth_feet,
                )
            }
            _ => None,
        })
        .collect()
}

/// Take `named`'s columns out of the wall `entity`. `None` where they take
/// nothing, or where the wall or what is left of it is not read.
fn cut_wall(
    entity: &mut IfcEntity,
    named: &[u32],
    columns: &HashMap<u32, Column>,
    places: &HashMap<u32, WallPlace>,
) -> Option<()> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    let placement = Placement::new(Some(*location), *rotation_radians);
    let mut cutters: Vec<Cutter> = named
        .iter()
        .filter_map(|id| {
            let column = columns.get(id)?;
            let (low, high) = (column.low - location[2], column.high - location[2]);
            Some((*id, rect_in(&placement, column)?, low, high))
        })
        .collect();
    cutters.sort_by_key(|cutter| cutter.0);
    cutters.dedup_by_key(|cutter| cutter.0);
    if layers_joined(entity) {
        cutters.extend(past_ends(entity, &cutters, places));
    }
    let cut_by = take_out(entity, &cutters)?;
    let IfcEntity::BuildingElement {
        property_set: Some(own),
        ..
    } = entity
    else {
        return None;
    };
    own.properties.push(Property {
        name: WALL_CUT_SOURCE_PROPERTY.into(),
        value: PropertyValue::Text(WALL_CUT_AT_JOINED_COLUMNS.into()),
    });
    own.properties.push(Property {
        name: "CutByElementIds".into(),
        value: PropertyValue::Text(
            cut_by
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ),
    });
    Some(())
}

/// Take `cutters` out of the wall `entity`, and return the numbers of those that took
/// something. `None` where none does, or where the wall or what is left of it is not
/// read.
fn take_out(entity: &mut IfcEntity, cutters: &[Cutter]) -> Option<Vec<u32>> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape,
        representation_map_index: None,
        property_set: Some(own),
        ..
    } = entity
    else {
        return None;
    };
    if own.name != ELEMENT_RECORD_PROPERTY_SET {
        return None;
    }
    let prisms = wall_prisms(body, solid_shape.as_ref())?;
    if prisms.iter().any(|prism| prism.ring.len() > CORNERS_MAX) {
        return None;
    }
    let mut work = WORK_MAX;
    let mut parts: Vec<Prism> = Vec::new();
    let mut cut_by: Vec<u32> = Vec::new();
    for prism in &prisms {
        let here: Vec<&Cutter> = cutters
            .iter()
            .filter(|(_, _, low, high)| {
                high.min(prism.high) - low.max(prism.low) > LOWEST_STRETCH_FEET
            })
            .collect();
        let mut limits: Vec<f64> = here
            .iter()
            .flat_map(|(_, _, low, high)| [*low, *high])
            .filter(|at| {
                *at > prism.low + LOWEST_STRETCH_FEET && *at < prism.high - LOWEST_STRETCH_FEET
            })
            .collect();
        limits.push(prism.high);
        limits.sort_by(f64::total_cmp);
        limits.dedup_by(|a, b| *a - *b <= LOWEST_STRETCH_FEET);
        let mut from = prism.low;
        let mut last: Option<(Vec<u32>, usize)> = None;
        for to in limits {
            let middle = (from + to) / 2.0;
            let mut rings = vec![prism.ring.clone()];
            let mut ids = Vec::new();
            for (id, rect, low, high) in &here {
                if middle <= *low || middle >= *high {
                    continue;
                }
                let mut left = Vec::with_capacity(rings.len() + 1);
                let mut took = false;
                for ring in &rings {
                    match without_rect(ring, rect, &mut work)? {
                        Some(rest) => {
                            took = true;
                            left.extend(rest);
                        }
                        None => left.push(ring.clone()),
                    }
                }
                if took {
                    ids.push(*id);
                    rings = left;
                }
            }
            cut_by.extend(&ids);
            // A stretch cut by the same columns as the one below it goes on from it.
            match &last {
                Some((below, count)) if *below == ids && *count == rings.len() => {
                    let start = parts.len() - count;
                    for part in &mut parts[start..] {
                        part.high = to;
                    }
                }
                _ => {
                    last = Some((ids, rings.len()));
                    parts.extend(rings.into_iter().map(|ring| Prism {
                        ring,
                        low: from,
                        high: to,
                    }));
                }
            }
            from = to;
        }
    }
    cut_by.sort_unstable();
    cut_by.dedup();
    if cut_by.is_empty() || parts.is_empty() {
        return None;
    }
    let closed = |ring: &Ring| ProfileDef::ArbitraryClosed {
        points: ring.clone(),
    };
    // The first part stands on the wall's base and, where one does, spans its
    // thickness: the layers are laid across it (`layered_stepped_meshes`).
    let first = (0..parts.len())
        .filter(|&at| parts[at].low.abs() <= 1e-9)
        .max_by(|&a, &b| extent(&parts[a].ring).total_cmp(&extent(&parts[b].ring)));
    if let Some(first) = first {
        parts.swap(0, first);
    }
    match (&parts[..], first) {
        ([part], Some(_)) => {
            // Where a floor stepped the wall's top and nothing is left over it, the wall is cut
            // whole there, and is as high as that.
            body.height_feet = part.high;
            body.profile_override = Some(closed(&part.ring));
            *solid_shape = None;
            for property in &mut own.properties {
                if property.name == "BodyHeightSource"
                    && matches!(&property.value, PropertyValue::Text(source)
                        if source == WALL_TOP_STEPPED_BODY_HEIGHT_SOURCE)
                {
                    property.value = PropertyValue::Text(WALL_TOP_COVER_BODY_HEIGHT_SOURCE.into());
                }
            }
        }
        _ => {
            let items = parts
                .iter()
                .enumerate()
                .map(|(at, part)| {
                    if at == 0 && first.is_some() {
                        SolidShape::ExtrudedArea(Extrusion {
                            height_feet: part.high,
                            profile_override: Some(closed(&part.ring)),
                            ..body.clone()
                        })
                    } else {
                        SolidShape::PlacedExtrusion {
                            profile: closed(&part.ring),
                            origin_feet: [0.0, 0.0, part.low],
                            axis: [0.0, 0.0, 1.0],
                            ref_direction: [1.0, 0.0, 0.0],
                            depth_feet: part.high - part.low,
                        }
                    }
                })
                .collect();
            *solid_shape = Some(SolidShape::Compound(items));
        }
    }
    Some(cut_by)
}

/// The smaller side of the box around `ring`, a wall's thickness where the ring
/// spans it.
fn extent(ring: &Ring) -> f64 {
    let [x0, x1, y0, y1] = bounds(ring);
    (x1 - x0).min(y1 - y0)
}

fn bounds(ring: &Ring) -> Rect {
    ring.iter().fold(
        [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ],
        |[x0, x1, y0, y1], p| [x0.min(p.0), x1.max(p.0), y0.min(p.1), y1.max(p.1)],
    )
}

/// `column`'s plan in the frame of `wall`. `None` where its sides don't run along
/// and across the wall.
fn rect_in(wall: &Placement, column: &Column) -> Option<Rect> {
    let corners: Ring = column
        .corners
        .iter()
        .map(|&(x, y)| {
            let (dx, dy) = (x - wall.origin[0], y - wall.origin[1]);
            (wall.cos * dx + wall.sin * dy, wall.cos * dy - wall.sin * dx)
        })
        .collect();
    runs_along_axes(&corners, MESH_CORNER_FEET).then(|| bounds(&corners))
}

/// Whether every side of `ring` runs along one of the two axes, within `slack`
/// feet from end to end.
fn runs_along_axes(ring: &Ring, slack: f64) -> bool {
    (0..ring.len()).all(|at| {
        let (a, b) = (ring[at], ring[(at + 1) % ring.len()]);
        (a.0 - b.0).abs() <= slack || (a.1 - b.1).abs() <= slack
    })
}

/// What `rect` leaves of `ring`: `Some(None)` where they share nothing, else the
/// outlines left, none where nothing is. `None` where it is not read.
fn without_rect(ring: &Ring, rect: &Rect, work: &mut usize) -> Option<Option<Vec<Ring>>> {
    let [x0, x1, y0, y1] = bounds(ring);
    let shares = rect[1].min(x1) - rect[0].max(x0) > SAME_LINE_FEET
        && rect[3].min(y1) - rect[2].max(y0) > SAME_LINE_FEET;
    if !shares {
        return Some(None);
    }
    if runs_along_axes(ring, SAME_LINE_FEET) {
        return square_without(ring, rect, work);
    }
    // A wall whose end is slanted (RE-74): read where the column takes its whole
    // thickness or its whole length, so that it is cut by one straight line on
    // either side.
    let beyond = |low: f64, high: f64, from: f64, to: f64| {
        from <= low + SAME_LINE_FEET && to >= high - SAME_LINE_FEET
    };
    let (axis, from, to) = if beyond(y0, y1, rect[2], rect[3]) {
        (0, rect[0], rect[1])
    } else if beyond(x0, x1, rect[0], rect[1]) {
        (1, rect[2], rect[3])
    } else {
        return None;
    };
    let below = one_side(ring, axis, from, true);
    let above = one_side(ring, axis, to, false);
    let left: Vec<Ring> = [below, above].into_iter().flatten().collect();
    Some(Some(left))
}

/// The part of `ring` at or below `at` on `axis`, or at or above it. `None` where
/// none is.
fn one_side(ring: &Ring, axis: usize, at: f64, below: bool) -> Option<Ring> {
    let on = |p: &Point2| if axis == 0 { p.0 } else { p.1 };
    let kept = |p: &Point2| if below { on(p) <= at } else { on(p) >= at };
    let mut out: Ring = Vec::with_capacity(ring.len() + 2);
    for index in 0..ring.len() {
        let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
        if kept(&a) {
            out.push(a);
        }
        if kept(&a) != kept(&b) {
            let t = (at - on(&a)) / (on(&b) - on(&a));
            out.push(if axis == 0 {
                (at, a.1 + t * (b.1 - a.1))
            } else {
                (a.0 + t * (b.0 - a.0), at)
            });
        }
    }
    let out = straightened(out);
    (out.len() >= 3 && signed_area(&out).abs() > SAME_LINE_FEET).then_some(out)
}

/// `ring` without a point twice, or one on the line through its neighbours.
fn straightened(mut ring: Ring) -> Ring {
    let mut index = 0;
    while ring.len() > 2 && index < ring.len() {
        let before = ring[(index + ring.len() - 1) % ring.len()];
        let at = ring[index];
        let after = ring[(index + 1) % ring.len()];
        let cross = (at.0 - before.0) * (after.1 - at.1) - (at.1 - before.1) * (after.0 - at.0);
        if cross.abs() <= 1e-12 {
            ring.remove(index);
            index = index.saturating_sub(1);
        } else {
            index += 1;
        }
    }
    ring
}

/// The lines `ring` and `rect` have on one axis, in order, each once.
fn lines(ring: &Ring, rect: &Rect, axis: usize) -> Vec<f64> {
    let mut out: Vec<f64> = ring
        .iter()
        .map(|p| if axis == 0 { p.0 } else { p.1 })
        .chain([rect[2 * axis], rect[2 * axis + 1]])
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup_by(|a, b| *a - *b <= SAME_LINE_FEET);
    out
}

/// [`without_rect`] of a ring whose sides all run along the axes: the plan is laid
/// out in cells between the lines the two have, and what is left is traced round.
/// `work` is what is left of [`WORK_MAX`].
fn square_without(ring: &Ring, rect: &Rect, work: &mut usize) -> Option<Option<Vec<Ring>>> {
    let (xs, ys) = (lines(ring, rect, 0), lines(ring, rect, 1));
    if xs.len() > LINES_MAX || ys.len() > LINES_MAX || xs.len() < 2 || ys.len() < 2 {
        return None;
    }
    let (columns, rows) = (xs.len() - 1, ys.len() - 1);
    *work = work.checked_sub(columns * rows * ring.len())?;
    let mut full = vec![false; columns * rows];
    let mut took = false;
    for i in 0..columns {
        for j in 0..rows {
            let centre = ((xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0);
            if !inside(ring, centre) {
                continue;
            }
            let cut = centre.0 > rect[0]
                && centre.0 < rect[1]
                && centre.1 > rect[2]
                && centre.1 < rect[3];
            took |= cut;
            full[i * rows + j] = !cut;
        }
    }
    if !took {
        return Some(None);
    }
    // A column inside the wall's thickness would leave a hole: the wall is in two
    // parts along the column's first side there.
    let rings = traced(&full, &xs, &ys, None);
    let holed = rings.iter().any(|ring| signed_area(ring) < 0.0);
    let rings = if holed {
        let split = xs
            .iter()
            .position(|x| (x - rect[0]).abs() <= SAME_LINE_FEET)?;
        traced(&full, &xs, &ys, Some(split))
    } else {
        rings
    };
    rings
        .iter()
        .all(|ring| signed_area(ring) > 0.0)
        .then_some(Some(rings))
}

/// Whether `at` lies inside `ring`.
fn inside(ring: &Ring, at: Point2) -> bool {
    let mut odd = false;
    for index in 0..ring.len() {
        let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
        if (a.1 > at.1) != (b.1 > at.1) && at.0 < a.0 + (at.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            odd = !odd;
        }
    }
    odd
}

/// The outlines of the `full` cells between the lines `xs` and `ys`, each with
/// what it encloses on its left. Two cells that touch only at a corner are not
/// joined, nor are two either side of the line `split` of `xs`.
fn traced(full: &[bool], xs: &[f64], ys: &[f64], split: Option<usize>) -> Vec<Ring> {
    type Corner = (usize, usize);
    let (columns, rows) = (xs.len() - 1, ys.len() - 1);
    let is_full = |i: Option<usize>, j: Option<usize>| match (i, j) {
        (Some(i), Some(j)) => i < columns && j < rows && full[i * rows + j],
        _ => false,
    };
    // Each side of a full cell with nothing full beyond it, from corner to corner.
    let mut sides: BTreeMap<Corner, Vec<Corner>> = BTreeMap::new();
    for i in 0..columns {
        for j in 0..rows {
            if !full[i * rows + j] {
                continue;
            }
            let left = split != Some(i) && is_full(i.checked_sub(1), Some(j));
            let right = split != Some(i + 1) && is_full(Some(i + 1), Some(j));
            for (joined, from, to) in [
                (is_full(Some(i), j.checked_sub(1)), (i, j), (i + 1, j)),
                (right, (i + 1, j), (i + 1, j + 1)),
                (is_full(Some(i), Some(j + 1)), (i + 1, j + 1), (i, j + 1)),
                (left, (i, j + 1), (i, j)),
            ] {
                if !joined {
                    sides.entry(from).or_default().push(to);
                }
            }
        }
    }
    let mut out = Vec::new();
    while let Some((&start, _)) = sides.iter().find(|(_, ends)| !ends.is_empty()) {
        let mut corners = vec![start];
        let mut at = start;
        let mut heading: Option<(isize, isize)> = None;
        while let Some(ends) = sides.get_mut(&at).filter(|ends| !ends.is_empty()) {
            let step = |to: &Corner| (to.0 as isize - at.0 as isize, to.1 as isize - at.1 as isize);
            // Where two outlines meet at a corner, the one that turns left stays
            // with the cell it goes round.
            let next = heading
                .and_then(|(dx, dy)| ends.iter().position(|to| step(to) == (-dy, dx)))
                .unwrap_or(0);
            let to = ends.swap_remove(next);
            heading = Some(step(&to));
            at = to;
            if at == start {
                break;
            }
            corners.push(at);
        }
        out.push(straightened(
            corners.into_iter().map(|(i, j)| (xs[i], ys[j])).collect(),
        ));
    }
    out
}
