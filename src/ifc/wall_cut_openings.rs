//! The openings Revit's export writes in a wall that nothing fills: a
//! rectangular wall opening's, a fire hose cabinet's, a door's in a second
//! wall and a curtain wall's (RE-321, RE-338, #1165).
//!
//! A wall's native record names each element that cuts it, in the order
//! revit-ifc numbers the wall's openings (CLEANROOM.md source 5,
//! `OpeningUtil.AddOpeningsToElement`): the step's kind says which of the
//! four it is. Each opening is a rectangle in the wall's vertical plane
//! extruded across the wall, as Revit's export draws it:
//!
//! - a rectangular opening (`WallRectOpeningGStep`): the rectangle its own
//!   record saves, across the wall's whole thickness;
//! - a cabinet (`WallCutoutGStep` naming an `IfcFireSuppressionTerminal`):
//!   the box of the solid its symbol cuts, as its instance places it,
//!   written where it reaches into the wall; it is a recess where its depth
//!   is less than the wall's thickness;
//! - a door's or window's further wall (`WallCutoutGStep` naming an `IfcDoor`
//!   or `IfcWindow` that stands in another wall): its own opening, where the
//!   wall runs across its wall or its family cuts a solid, and else 10 ft
//!   deep. A step whose `m_bCutSomething` is 1 has one wherever it reaches the
//!   wall (RE-572); one that is 0, a door's alone, where RE-471 says;
//! - a curtain wall (`WallEmbedWallGStep`): along the wall as far as its own
//!   location line, or as its panels and mullions where it's cut back at
//!   another wall ([`curtain_ends`], RE-554), up its record's box, and across
//!   the wall the wall's thickness and half a foot beyond each face.
//! - a wall in a wall (`WallEmbedWallGStep` naming an `IfcWall`): the same
//!   opening as a curtain wall's, along the embedded wall's location line and
//!   up its record box, as Revit 2020's and 2024's exports write it (#1158,
//!   RE-613). One whose own outline isn't a rectangle, or that turns a corner
//!   with a third wall, is left out.
//!
//! Every step that is not written is counted with its reason.

use super::body_geometry::{Placement, body_mesh, element_body};
use super::entities::{IfcEntity, OpeningCut, ProfileDef, Property, PropertySet, PropertyValue};
use super::export_content::CUTTER_OPENING_PROPERTY_PREFIX;
use crate::RevitFile;
use crate::native_symbol_cuts::CutSolid;
use crate::native_wall_cuts::{self, WallCutKind};
use std::collections::{BTreeMap, BTreeSet};

/// How far a curtain wall's opening runs past each face of its host, feet:
/// Revit extends the cut half a foot either side (RE-321).
const CURTAIN_OVERRUN_FEET: f64 = 0.5;
/// How far apart two ends of a curtain wall may lie and be one, feet.
const CURTAIN_END_FEET: f64 = 0.01;
/// The least a cabinet's box must reach into the wall for an opening, feet.
const MIN_REACH_FEET: f64 = 0.05;
/// The least extent of any side of an opening, feet.
const MIN_EXTENT_FEET: f64 = 0.01;
/// How far an opening's plane may lie outside its wall's body, feet.
const PLANE_TOLERANCE_FEET: f64 = 0.02;
/// How far a wall's turn may be from a multiple of a right angle for the
/// axis-aligned corners of its openings to lie across it.
const AXIS_TOLERANCE: f64 = 1e-6;
/// How much longer than thick a door's opening is, at the least, for the
/// door's wall to run along its long side.
const DOOR_SLENDERNESS: f64 = 2.0;
/// How far a door's opening box may lie from a second wall's body, on either
/// axis, for the wall to be the one it reaches, feet: Revit's export writes
/// the opening where the box only touches the wall's face or end, and on the
/// office where it lies up to 0.164 ft off.
const DOOR_REACH_FEET: f64 = 0.25;
/// How far a cabinet's or door's box may rise above its wall's top or fall
/// below its base, feet. A curtain wall's opening passes both, as in Revit's
/// exports.
const HEIGHT_TOLERANCE_FEET: f64 = 0.05;

/// Why a step of a wall's record writes no opening, as the diagnostics
/// count it (`exported.wall_cut_openings_left_out`).
pub(super) mod reason {
    pub const RECTANGLE_NOT_READ: &str = "rectangular_opening_not_read";
    pub const RECTANGLE_NOT_IN_WALL: &str = "rectangular_opening_not_in_wall";
    pub const CURTAIN_BOX_NOT_READ: &str = "curtain_wall_box_not_read";
    pub const CURTAIN_PARTS_NOT_READ: &str = "curtain_wall_parts_not_read";
    pub const CURTAIN_LINE_NOT_READ: &str = "curtain_wall_line_not_read";
    pub const CURTAIN_OUTLINE: &str = "curtain_wall_outline_not_a_rectangle";
    pub const CURTAIN_MESH: &str = "curtain_wall_in_a_wall_drawn_from_its_mesh";
    pub const EMBED_WALL_BOX_NOT_READ: &str = "embedded_wall_box_not_read";
    pub const EMBED_WALL_LINE_NOT_READ: &str = "embedded_wall_line_not_read";
    pub const EMBED_WALL_OUTLINE: &str = "embedded_wall_outline_not_a_rectangle";
    pub const EMBED_WALL_JOINED: &str = "embedded_wall_joined_to_another_wall";
    pub const CABINET_SOLID_NOT_READ: &str = "cabinet_cut_solid_not_read";
    pub const CABINET_NOT_IN_WALL: &str = "cabinet_not_reaching_wall";
    pub const DOOR_FLAG_NOT_READ: &str = "door_cut_flag_not_read";
    pub const DOOR_OPENING_NOT_READ: &str = "door_opening_box_not_read";
    pub const DOOR_WALL_AXIS_NOT_READ: &str = "door_wall_axis_not_read";
    pub const DOOR_WALL_PARALLEL: &str = "door_second_wall_parallel_to_door_wall";
    pub const DOOR_WALL_HEIGHTS_DIFFER: &str =
        "door_second_wall_spans_other_heights_than_door_wall";
    pub const DOOR_NOT_IN_WALL: &str = "door_opening_not_in_second_wall";
    pub const DEGENERATE: &str = "opening_extent_not_positive";
    pub const WALL_NOT_FRAMED: &str = "wall_body_not_an_axis_aligned_prism";
    pub const SHADOW_CUTOUT: &str = "shadow_cutout_step_not_read";
    pub const CABINET_FLAG: &str = "cabinet_cut_flag_not_set";
    pub const OUTSIDE_HEIGHT: &str = "opening_outside_wall_height";
    pub const WINDOW_FLAG: &str = "window_cut_flag_not_set";
    pub const FILLER_MESH: &str = "door_or_window_in_a_wall_drawn_from_its_mesh";
    pub const CUTTER_NAMED_AGAIN: &str = "cutter_named_again_in_wall";
}

/// The entity a door is hosted in, by index.
fn hosted_in(entity: &IfcEntity) -> Option<usize> {
    match entity {
        IfcEntity::BuildingElement {
            host_element_index, ..
        } => *host_element_index,
        _ => None,
    }
}

/// A wall the openings are cut in: its entity, name and frame, as the
/// writer places its body.
struct Host {
    index: usize,
    name: String,
    location: [f64; 3],
    local_turn: f64,
    axis: [f64; 2],
    left: [f64; 2],
    /// The body's extent along the wall's axis and across it, to the left
    /// of the placement's origin, feet.
    along: [f64; 2],
    band: [f64; 2],
    /// The body's height, feet.
    height: f64,
    /// Whether the wall runs along the model's X or Y axis.
    square: bool,
}

impl Host {
    /// How far a point lies along the wall's axis, across it (to the left) and
    /// up, relative to the wall's placement, feet.
    fn at(&self, point: [f64; 3]) -> [f64; 3] {
        let (dx, dy) = (point[0] - self.location[0], point[1] - self.location[1]);
        [
            dx * self.axis[0] + dy * self.axis[1],
            dx * self.left[0] + dy * self.left[1],
            point[2] - self.location[2],
        ]
    }

    /// The extents of `corners` along the wall's axis, across it and up.
    fn extents(&self, corners: &[[f64; 3]]) -> [[f64; 2]; 3] {
        let mut out = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
        for point in corners.iter().map(|corner| self.at(*corner)) {
            for (extent, value) in out.iter_mut().zip(point) {
                *extent = [extent[0].min(value), extent[1].max(value)];
            }
        }
        out
    }

    /// The extent of a world box along the wall's axis, across it (to the
    /// left) and up, relative to the wall's placement, feet.
    fn ranges(&self, world: &[f64; 6]) -> ([f64; 2], [f64; 2], [f64; 2]) {
        let mut along = [f64::INFINITY, f64::NEG_INFINITY];
        let mut left = [f64::INFINITY, f64::NEG_INFINITY];
        for x in [world[0], world[3]] {
            for y in [world[1], world[4]] {
                let (dx, dy) = (x - self.location[0], y - self.location[1]);
                let a = dx * self.axis[0] + dy * self.axis[1];
                let l = dx * self.left[0] + dy * self.left[1];
                along = [along[0].min(a), along[1].max(a)];
                left = [left[0].min(l), left[1].max(l)];
            }
        }
        (
            along,
            left,
            [world[2] - self.location[2], world[5] - self.location[2]],
        )
    }
}

/// The bottom and the top of the box of an element's record, feet.
fn record_heights(entity: &IfcEntity) -> Option<[f64; 2]> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        property_set: Some(set),
        ..
    } = entity
    else {
        return None;
    };
    let height = set
        .properties
        .iter()
        .find_map(|property| match property.value {
            PropertyValue::LengthFeet(height) if property.name == "BoundingBoxHeight" => {
                Some(height)
            }
            _ => None,
        })?;
    Some([location[2], location[2] + height])
}

/// Whether a wall's body is RE-320's stepped one, #1478's, cut along a sloped
/// roof, #1384's, cut at the top
/// of the floor it stands on, #1396's, drawn to the wall beneath it, or RE-521's,
/// whose layers interlock with another wall's over a part of its height: its
/// `extrusion` is still the whole prism, and an opening voids every piece of
/// the body.
fn is_stepped(set: Option<&PropertySet>) -> bool {
    set.is_some_and(|set| {
        set.properties
            .iter()
            .any(|property| match (property.name.as_str(), &property.value) {
                ("BodyHeightSource", PropertyValue::Text(source)) => {
                    source == super::export_content::WALL_TOP_STEPPED_BODY_HEIGHT_SOURCE
                        || source == super::export_content::WALL_TOP_SLOPED_BODY_HEIGHT_SOURCE
                }
                (name, PropertyValue::Text(_)) => {
                    name == super::export_content::WALL_BASE_SOURCE_PROPERTY
                        || name == super::export_content::WALL_END_SOURCE_PROPERTY
                        || name == super::export_content::WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY
                }
                _ => false,
            })
    })
}

fn host_of(index: usize, entity: &IfcEntity) -> Option<(u64, Host)> {
    let IfcEntity::BuildingElement {
        ifc_type,
        name,
        type_guid: Some(tag),
        location_feet: Some(location),
        rotation_radians,
        extrusion: Some(body),
        solid_shape,
        property_set,
        ..
    } = entity
    else {
        return None;
    };
    if ifc_type != "IFCWALL" || (solid_shape.is_some() && !is_stepped(property_set.as_ref())) {
        return None;
    }
    let id: u64 = tag.parse().ok()?;
    let (x0, x1, y0, y1) = match &body.profile_override {
        None => (
            -body.width_feet / 2.0,
            body.width_feet / 2.0,
            -body.depth_feet / 2.0,
            body.depth_feet / 2.0,
        ),
        Some(ProfileDef::Rectangle {
            width_feet,
            depth_feet,
        }) => (
            -width_feet / 2.0,
            width_feet / 2.0,
            -depth_feet / 2.0,
            depth_feet / 2.0,
        ),
        Some(ProfileDef::ArbitraryClosed { points }) => {
            let mut bounds = (
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
            );
            for (x, y) in points {
                bounds = (
                    bounds.0.min(*x),
                    bounds.1.max(*x),
                    bounds.2.min(*y),
                    bounds.3.max(*y),
                );
            }
            bounds
        }
        Some(_) => return None,
    };
    let (width, depth) = (x1 - x0, y1 - y0);
    if !(width.is_finite() && depth.is_finite() && width > 0.0 && depth > 0.0) {
        return None;
    }
    let rotation = rotation_radians.unwrap_or(0.0);
    let local_turn = if width >= depth {
        0.0
    } else {
        std::f64::consts::FRAC_PI_2
    };
    let turn = rotation + local_turn;
    let axis = [turn.cos(), turn.sin()];
    let left = [-turn.sin(), turn.cos()];
    let (sin, cos) = rotation.sin_cos();
    let mut along = [f64::INFINITY, f64::NEG_INFINITY];
    let mut band = [f64::INFINITY, f64::NEG_INFINITY];
    for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
        let (wx, wy) = (x * cos - y * sin, x * sin + y * cos);
        let a = wx * axis[0] + wy * axis[1];
        let l = wx * left[0] + wy * left[1];
        along = [along[0].min(a), along[1].max(a)];
        band = [band[0].min(l), band[1].max(l)];
    }
    Some((
        id,
        Host {
            index,
            name: name.clone(),
            location: *location,
            local_turn,
            axis,
            left,
            along,
            band,
            height: body.height_feet,
            square: (2.0 * turn).sin().abs() <= AXIS_TOLERANCE,
        },
    ))
}

/// An opening to write: its extent in the wall's frame and what it is.
struct Cut {
    along: [f64; 2],
    left: [f64; 2],
    up: [f64; 2],
    recess: bool,
    reference_from: usize,
    /// Whether it may reach past the wall's top and base, as a door's does
    /// where the wall ends below its head.
    past_ends: bool,
    /// Whether `Width` is written beside `Height` and `Depth`: the opening a
    /// door cuts in a second wall takes the two only, since Revit's `Width`
    /// there is the thickness of the wall the door stands in and this
    /// outline is not always that to the scorer's tolerance (#1165).
    quantities: bool,
}

fn overlap(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[1].min(b[1]) - a[0].max(b[0])
}

/// A rectangular wall opening of the wall: its record's rectangle, whose
/// corners lie in the wall's plane, across the wall's whole thickness.
fn rect_cut(host: &Host, corners: &[[f64; 3]; 2]) -> Result<Cut, &'static str> {
    let [along, plane, up] = host.extents(corners);
    // The rectangle lies in the wall's plane, so its corners' spread across
    // the wall is nil; a wall whose axis was not read fails it.
    let in_the_wall = plane[0] >= host.band[0] - PLANE_TOLERANCE_FEET
        && plane[1] <= host.band[1] + PLANE_TOLERANCE_FEET
        && plane[1] - plane[0] <= PLANE_TOLERANCE_FEET
        && overlap(along, host.along) > MIN_EXTENT_FEET;
    if !in_the_wall {
        return Err(reason::RECTANGLE_NOT_IN_WALL);
    }
    Ok(Cut {
        along,
        left: host.band,
        up,
        recess: false,
        reference_from: host.index,
        past_ends: false,
        quantities: true,
    })
}

/// A cabinet whose cut box reaches into the wall: the box itself, a recess
/// where it is not as deep as the wall is thick (revit-ifc's `OpeningUtil`
/// compares the opening's length with the host's width).
fn cabinet_cut(host: &Host, world: &[f64; 6], cabinet: usize) -> Result<Cut, &'static str> {
    let (along, left, up) = host.ranges(world);
    if overlap(left, host.band) < MIN_REACH_FEET || overlap(along, host.along) <= MIN_EXTENT_FEET {
        return Err(reason::CABINET_NOT_IN_WALL);
    }
    let recess = left[1] - left[0] < host.band[1] - host.band[0] - 1e-6;
    Ok(Cut {
        along,
        left,
        up,
        recess,
        reference_from: cabinet,
        past_ends: false,
        quantities: true,
    })
}

/// A panel or a mullion of a curtain wall, by the corners of its body in the
/// model's frame, feet.
struct CurtainPart {
    corners: Vec<[f64; 3]>,
    mullion: bool,
}

/// The panels and mullions that `entities` draws of each of the curtain walls
/// `wanted`, by the curtain wall's index.
fn curtain_parts(
    entities: &[IfcEntity],
    wanted: &BTreeSet<usize>,
) -> BTreeMap<usize, Vec<CurtainPart>> {
    let mut out: BTreeMap<usize, Vec<CurtainPart>> = BTreeMap::new();
    for (part, whole) in super::step_writer::aggregate_wholes(entities) {
        if !wanted.contains(&whole) {
            continue;
        }
        let IfcEntity::BuildingElement {
            ifc_type,
            location_feet,
            rotation_radians,
            ..
        } = &entities[part]
        else {
            continue;
        };
        let Some(mesh) = element_body(&entities[part], &[]).and_then(body_mesh) else {
            continue;
        };
        let placement = Placement::new(*location_feet, *rotation_radians);
        let corners: Vec<[f64; 3]> = mesh
            .vertices
            .iter()
            .map(|corner| placement.apply(*corner))
            .collect();
        if !corners.is_empty() && corners.iter().flatten().all(|value| value.is_finite()) {
            out.entry(whole).or_default().push(CurtainPart {
                corners,
                mullion: ifc_type.eq_ignore_ascii_case("IFCMEMBER"),
            });
        }
    }
    out
}

/// How far along `host` the opening of a curtain wall with these `parts` and
/// this location line reaches, at each end (RE-554).
///
/// Where a mullion stands upright at the end, that's the nearer of the two: a
/// curtain wall is cut back where it meets another wall, and its line isn't, and
/// a mullion can stand out past the line. Where glass or a rail ends there, it's
/// the line. On every end of the 320 openings that Revit's exports of six files
/// have, one of the two is Revit's, and this says which.
fn curtain_ends(host: &Host, parts: &[CurtainPart], line: [[f64; 3]; 2]) -> [f64; 2] {
    let extents: Vec<([[f64; 2]; 3], bool)> = parts
        .iter()
        .map(|part| (host.extents(&part.corners), part.mullion))
        .collect();
    let on_line = line.map(|point| host.at(point)[0]);
    [-1.0, 1.0].map(|outward: f64| {
        let side = usize::from(outward > 0.0);
        let line_end = (on_line[0] * outward).max(on_line[1] * outward);
        let part_end = extents
            .iter()
            .map(|([along, _, _], _)| along[side] * outward)
            .fold(f64::NEG_INFINITY, f64::max);
        let post = extents.iter().any(|([along, _, up], mullion)| {
            *mullion
                && along[side] * outward > part_end - CURTAIN_END_FEET
                && up[1] - up[0] > along[1] - along[0]
        });
        outward
            * if post {
                part_end.min(line_end)
            } else {
                line_end
            }
    })
}

/// A curtain wall embedded in the wall: along the wall as [`curtain_ends`] says,
/// between the `heights` of its record, and across the wall the wall's band and
/// half a foot more on each side.
fn curtain_cut(
    host: &Host,
    heights: [f64; 2],
    parts: &[CurtainPart],
    line: [[f64; 3]; 2],
    curtain: usize,
) -> Cut {
    Cut {
        along: curtain_ends(host, parts, line),
        left: [
            host.band[0] - CURTAIN_OVERRUN_FEET,
            host.band[1] + CURTAIN_OVERRUN_FEET,
        ],
        up: heights.map(|height| height - host.location[2]),
        recess: false,
        reference_from: curtain,
        past_ends: false,
        quantities: true,
    }
}

/// The world box of the opening a door cuts in its own wall, from its
/// placement and the cut rvt-rs writes it (`[min_x, min_y, min_z, max_x,
/// max_y, max_z]`, feet), where the door stands on a quarter turn.
fn door_box(door: &IfcEntity, cut: &OpeningCut) -> Option<[f64; 6]> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        rotation_radians,
        ..
    } = door
    else {
        return None;
    };
    let [z, height] = cut.z_range_feet?;
    let angle = rotation_radians.unwrap_or(0.0);
    if (2.0 * angle).sin().abs() > AXIS_TOLERANCE {
        return None;
    }
    let (sin, cos) = angle.sin_cos();
    let mut low = [f64::INFINITY; 2];
    let mut high = [f64::NEG_INFINITY; 2];
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            let x = cut.centre_feet[0] + sx * cut.x_dim_feet / 2.0;
            let y = cut.centre_feet[1] + sy * cut.y_dim_feet / 2.0;
            let wx = location[0] + x * cos - y * sin;
            let wy = location[1] + x * sin + y * cos;
            low = [low[0].min(wx), low[1].min(wy)];
            high = [high[0].max(wx), high[1].max(wy)];
        }
    }
    let world = [
        low[0],
        low[1],
        location[2] + z,
        high[0],
        high[1],
        location[2] + z + height,
    ];
    world.iter().all(|value| value.is_finite()).then_some(world)
}

/// How deep across a door's wall Revit's export cuts the opening the door
/// makes in a second wall that runs along its own (#1165, RE-471): 10 ft on
/// every one of the 82 such openings of the BIM4LCA models and the 24 of
/// Snowdon Towers Architectural.
const DOOR_PARALLEL_DEPTH_FEET: f64 = 10.0;

/// How far a second wall's base and top may lie from those of the wall a door
/// stands in for the door's opening in it to be written, feet (RE-471). Of the
/// BIM4LCA models' openings that lie within their second wall's height, Revit's
/// export writes each whose wall spans the door's wall's heights (23 of 23)
/// and not the one whose wall does not (3064459 in 1619525, office as built).
/// Of the openings that stand above or below a second wall of other heights,
/// Revit writes 42 on the BIM4LCA models and 1 on Snowdon Towers Architectural
/// and leaves out 4 and 3, which nothing read tells apart, so none of those is
/// written.
const DOOR_WALL_HEIGHT_TOLERANCE_FEET: f64 = 0.01;

/// The heights a wall's body spans, its base and top, feet.
fn body_heights(entity: &IfcEntity) -> Option<[f64; 2]> {
    match entity {
        IfcEntity::BuildingElement {
            location_feet: Some(location),
            extrusion: Some(body),
            ..
        } => Some([location[2], location[2] + body.height_feet]),
        _ => None,
    }
}

/// A door's local Y axis in plan, as its placement turns it: the writer's
/// `IfcAxis2Placement3D` takes its X from the rotation about Z, so its Y is
/// that turned a quarter turn further.
fn door_y_axis(door: &IfcEntity) -> [f64; 2] {
    let angle = match door {
        IfcEntity::BuildingElement {
            rotation_radians, ..
        } => rotation_radians.unwrap_or(0.0),
        _ => 0.0,
    };
    [-angle.sin(), angle.cos()]
}

/// A door or window whose record's step cuts a wall it does not stand in.
struct Filler {
    index: usize,
    /// The world box of its own opening.
    world: [f64; 6],
    /// Its local Y axis in plan.
    y_axis: [f64; 2],
    /// The heights of the wall it stands in, and whether that wall runs along
    /// the model's X axis, where rvt-rs frames it.
    own_heights: Option<[f64; 2]>,
    own_along_x: Option<bool>,
    /// Whether the step says it takes something out of the wall
    /// (`m_bCutSomething`).
    cuts: bool,
    /// Whether its family cuts a solid, and not an outline.
    solid: bool,
}

/// The opening a door or window makes in a second wall that it reaches.
///
/// Where that wall runs across its own, or its family cuts a solid, it is its own
/// opening again. Where the second wall runs along its own, it is as wide and
/// as tall as its own and [`DOOR_PARALLEL_DEPTH_FEET`] deep across the walls,
/// centred on the box's face on the side its local Y points away from
/// (RE-471); one whose Y lies along its wall is not written.
///
/// A step that says it takes something out of the wall has its opening whatever
/// the heights of the two walls, and past the wall's top and base (RE-572):
/// Revit writes 33 of the 34 different ones on Snowdon Towers Architectural
/// and the BIM4LCA models. One that does not is written along its wall where the second wall
/// spans the same heights (RE-471).
fn door_cut(host: &Host, filler: &Filler) -> Result<Cut, &'static str> {
    let mut world = filler.world;
    let (dx, dy) = (world[3] - world[0], world[4] - world[1]);
    let (long, thin) = if dx >= dy { (dx, dy) } else { (dy, dx) };
    let slender = thin > MIN_EXTENT_FEET && long >= DOOR_SLENDERNESS * thin;
    let Some(own_along_x) = filler.own_along_x.or(slender.then_some(dx >= dy)) else {
        return Err(reason::DOOR_WALL_AXIS_NOT_READ);
    };
    if own_along_x == (host.axis[0].abs() > 0.5) {
        let across = usize::from(own_along_x);
        let toward = filler.y_axis[across];
        if toward.abs() < 0.5 && !filler.solid {
            return Err(reason::DOOR_WALL_PARALLEL);
        }
        let wall = [host.location[2], host.location[2] + host.height];
        let same_heights = filler.own_heights.is_some_and(|own| {
            (0..2).all(|end| (own[end] - wall[end]).abs() <= DOOR_WALL_HEIGHT_TOLERANCE_FEET)
        });
        if !(filler.cuts || same_heights) {
            return Err(reason::DOOR_WALL_HEIGHTS_DIFFER);
        }
        if !filler.solid {
            let face = if toward > 0.0 {
                world[across]
            } else {
                world[across + 3]
            };
            world[across] = face - DOOR_PARALLEL_DEPTH_FEET / 2.0;
            world[across + 3] = face + DOOR_PARALLEL_DEPTH_FEET / 2.0;
        }
    }
    let (along, left, up) = host.ranges(&world);
    if overlap(left, host.band) < -DOOR_REACH_FEET || overlap(along, host.along) < -DOOR_REACH_FEET
    {
        return Err(reason::DOOR_NOT_IN_WALL);
    }
    Ok(Cut {
        along,
        left,
        up,
        recess: false,
        reference_from: filler.index,
        past_ends: filler.cuts,
        quantities: false,
    })
}

/// The world box of the solid a family cuts, as its instance `entity` places
/// it, where that stands on a quarter turn.
fn solid_box(entity: &IfcEntity, solid: &CutSolid) -> Option<[f64; 6]> {
    let IfcEntity::BuildingElement {
        rotation_radians, ..
    } = entity
    else {
        return None;
    };
    if (2.0 * rotation_radians.unwrap_or(0.0)).sin().abs() > AXIS_TOLERANCE {
        return None;
    }
    let mut world = [f64::INFINITY; 6];
    world[3..].fill(f64::NEG_INFINITY);
    for vertex in &solid.vertices {
        for (axis, &at) in vertex.iter().enumerate() {
            world[axis] = world[axis].min(at);
            world[axis + 3] = world[axis + 3].max(at);
        }
    }
    world.iter().all(|value| value.is_finite()).then_some(world)
}

/// Whether `entity` is a window.
fn is_window(entity: &IfcEntity) -> bool {
    matches!(entity, IfcEntity::BuildingElement { ifc_type, .. }
        if ifc_type.eq_ignore_ascii_case("IFCWINDOW"))
}

/// Write each opening the native records of the walls in `entities` name
/// that Revit's export writes with nothing to fill it (RE-321). A wall,
/// cutter or box that is not read, or is not as the rules above need it, is
/// left out and counted by its reason in the result. `handoffs` are the
/// properties the cutters' parameters name in an opening's set (RE-386), each
/// cutter's given to the openings it cuts as an
/// [`IfcEntity::CutterOpeningSet`].
pub(super) fn attach_wall_cut_openings(
    rf: &mut RevitFile,
    entities: &mut Vec<IfcEntity>,
    door_cuts: &BTreeMap<usize, OpeningCut>,
    handoffs: &BTreeMap<usize, Vec<Property>>,
) -> BTreeMap<String, usize> {
    let mut left_out: BTreeMap<String, usize> = BTreeMap::new();
    let mut hosts: BTreeMap<u64, Host> = BTreeMap::new();
    let mut curtains: BTreeMap<u64, usize> = BTreeMap::new();
    let mut cabinets: BTreeMap<u64, usize> = BTreeMap::new();
    let mut fillers: BTreeMap<u64, usize> = BTreeMap::new();
    let mut walls: BTreeSet<u64> = BTreeSet::new();
    // Every entity holding each wall's ElementId, so a door's step in a wall
    // that is not framed (one whose id two entities hold included) can be
    // told from its own opening, as it is in a framed one.
    let mut wall_entities: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    let mut repeated: BTreeSet<u64> = BTreeSet::new();
    for (index, entity) in entities.iter().enumerate() {
        if let Some((id, host)) = host_of(index, entity) {
            if hosts.insert(id, host).is_some() {
                repeated.insert(id);
            }
        }
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        let Ok(id) = tag.parse::<u64>() else {
            continue;
        };
        let table = if ifc_type.eq_ignore_ascii_case("IFCCURTAINWALL") {
            &mut curtains
        } else if ifc_type.eq_ignore_ascii_case("IFCFIRESUPPRESSIONTERMINAL") {
            &mut cabinets
        } else if ifc_type.eq_ignore_ascii_case("IFCDOOR") || is_window(entity) {
            &mut fillers
        } else {
            if ifc_type.eq_ignore_ascii_case("IFCWALL") {
                walls.insert(id);
                wall_entities.entry(id).or_default().push(index);
            }
            continue;
        };
        if table.insert(id, index).is_some() {
            repeated.insert(id);
        }
    }
    for id in &repeated {
        hosts.remove(id);
        curtains.remove(id);
        cabinets.remove(id);
        fillers.remove(id);
    }
    if hosts.is_empty() {
        return left_out;
    }
    let runs_along_x: BTreeMap<usize, bool> = hosts
        .values()
        .filter(|host| host.square)
        .map(|host| (host.index, host.axis[0].abs() > 0.5))
        .collect();
    let solids = rf.opening_solids().unwrap_or_default();
    let Ok(mut steps) = native_wall_cuts::wall_cut_steps(rf, &walls) else {
        return left_out;
    };
    // #1165: a shadow cutout step stands for the cut of the other wall it
    // names; it is read as that kind of step, with its own flag, so its wall's
    // opening is written by the same rule as any other wall the cutter reaches.
    native_wall_cuts::resolve_shadow_steps(&mut steps);
    // #1158 (RE-613): walls a `WallEmbedWallGStep` embeds in another wall. A
    // wall whose ElementId holds more than one wall entity is not read.
    let wall_cutters: BTreeMap<u64, usize> = walls
        .iter()
        .filter_map(|id| match wall_entities.get(id).map(Vec::as_slice) {
            Some([index]) => Some((*id, *index)),
            _ => None,
        })
        .collect();
    let mut framed: BTreeSet<u64> = BTreeSet::new();
    let mut rects: BTreeSet<u64> = BTreeSet::new();
    let mut placed: BTreeSet<u64> = BTreeSet::new();
    for step in steps.values().flatten() {
        match step.kind {
            WallCutKind::Embed
                if curtains.contains_key(&step.cutter)
                    || wall_cutters.contains_key(&step.cutter) =>
            {
                framed.insert(step.cutter);
            }
            WallCutKind::RectOpening => {
                rects.insert(step.cutter);
            }
            WallCutKind::Cutout if cabinets.contains_key(&step.cutter) => {
                placed.insert(step.cutter);
            }
            _ => {}
        }
    }
    let embedded: BTreeSet<usize> = framed
        .iter()
        .filter_map(|id| curtains.get(id).copied())
        .collect();
    let parts = curtain_parts(entities, &embedded);
    let lines = native_wall_cuts::wall_location_lines(rf, &framed).unwrap_or_default();
    let rectangles = native_wall_cuts::rect_opening_corners(rf, &rects).unwrap_or_default();
    let boxes = native_wall_cuts::instance_cut_boxes(rf, &placed).unwrap_or_default();
    let global_ids = crate::revit_global_ids::revit_global_ids(rf).unwrap_or_default();
    let global_id = |id: u64| {
        u32::try_from(id)
            .ok()
            .and_then(|id| global_ids.get(&id))
            .cloned()
    };

    // Whether a framed wall would write or count a step of its record (#1947):
    // every step the loop below does not pass over, a door's included unless it
    // is the door's own opening, and a shadow step of a cutter it reads.
    let named = |wall: u64, step: &native_wall_cuts::WallCutStep| match step.kind {
        WallCutKind::Embed => {
            curtains.contains_key(&step.cutter) || wall_cutters.contains_key(&step.cutter)
        }
        WallCutKind::Cutout => {
            cabinets.contains_key(&step.cutter)
                || fillers.get(&step.cutter).is_some_and(|filler| {
                    let holders = wall_entities.get(&wall).map_or(&[][..], Vec::as_slice);
                    let entity = &entities[*filler];
                    !((step.cuts_something == Some(true) || is_window(entity))
                        && hosted_in(entity).is_some_and(|own| holders.contains(&own)))
                })
        }
        WallCutKind::RectOpening => true,
        WallCutKind::ShadowCutout => {
            curtains.contains_key(&step.cutter)
                || cabinets.contains_key(&step.cutter)
                || fillers.contains_key(&step.cutter)
        }
    };
    // The opening a curtain wall cuts in the wall it is embedded in.
    let curtain_wall_cut = |id: u64, curtain: usize, host: &Host| {
        let line = lines.get(&id);
        let ends = line.and_then(|line| line.ends);
        match (
            record_heights(&entities[curtain]),
            parts.get(&curtain),
            ends,
        ) {
            (None, _, _) => Err(reason::CURTAIN_BOX_NOT_READ),
            (_, None, _) => Err(reason::CURTAIN_PARTS_NOT_READ),
            (_, _, None) => Err(reason::CURTAIN_LINE_NOT_READ),
            _ if !line.is_some_and(|line| line.rectangle) => Err(reason::CURTAIN_OUTLINE),
            (Some(heights), Some(parts), Some(ends)) => {
                Ok(curtain_cut(host, heights, parts, ends, curtain))
            }
        }
    };
    // The opening a wall embedded in the wall cuts in the wall it is embedded
    // in (#1158, RE-613): Revit 2020's export cuts it as it cuts a curtain
    // wall's opening, across the host's band and half a foot beyond each face,
    // along the embedded wall's location line and up its own record box. The
    // embedded wall's own cutouts do not shorten it (849032 has four), so its
    // outline is judged without them. Revit cuts one of another outline along
    // that outline, which isn't written. Nor is one with an end in a join that
    // the host isn't in: such a corner moves the end off the line, to either
    // side.
    let wall_in_wall_cut = |id: u64, cutter: usize, wall: u64, host: &Host| {
        let line = lines.get(&id);
        let ends = line.and_then(|line| line.ends);
        match (record_heights(&entities[cutter]), ends) {
            (None, _) => Err(reason::EMBED_WALL_BOX_NOT_READ),
            (_, None) => Err(reason::EMBED_WALL_LINE_NOT_READ),
            _ if !line.is_some_and(|line| line.own_outline_rectangle) => {
                Err(reason::EMBED_WALL_OUTLINE)
            }
            _ if !line.is_some_and(|line| {
                line.joined.iter().all(|end| {
                    end.as_ref()
                        .is_some_and(|others| others.is_empty() || others.contains(&wall))
                })
            }) =>
            {
                Err(reason::EMBED_WALL_JOINED)
            }
            (Some(heights), Some(ends)) => {
                let at = ends.map(|end| host.at(end)[0]);
                Ok(Cut {
                    along: [at[0].min(at[1]), at[0].max(at[1])],
                    left: [
                        host.band[0] - CURTAIN_OVERRUN_FEET,
                        host.band[1] + CURTAIN_OVERRUN_FEET,
                    ],
                    up: heights.map(|height| height - host.location[2]),
                    recess: false,
                    reference_from: cutter,
                    past_ends: false,
                    quantities: true,
                })
            }
        }
    };
    let not_framed = |left_out: &mut BTreeMap<String, usize>| {
        *left_out
            .entry(reason::WALL_NOT_FRAMED.to_string())
            .or_insert(0) += 1;
    };
    // The walls an opening is written in already, and those whose saved mesh, if they
    // have one layer, is better than what is written: those that hold curtain walls
    // alone and lack the opening of one of them, and those with nothing in them but
    // doors and windows of other walls (RE-572).
    let opened = super::saved_meshes::opened_hosts(entities);
    let mut cuts_left_out: BTreeSet<u32> = BTreeSet::new();
    let mut openings = Vec::new();
    for (wall, list) in &steps {
        let Some(host) = hosts.get(wall) else {
            // A wall rvt-rs does not frame as an axis-aligned prism (curved,
            // stepped otherwise than RE-320's, a body of several pieces, or an
            // ElementId held twice) has no opening written.
            for _ in list.iter().filter(|step| named(*wall, step)) {
                not_framed(&mut left_out);
            }
            continue;
        };
        let written_before = openings.len();
        let mut past_ends = 0;
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        for (position, step) in list.iter().enumerate() {
            // In a wall turned off the axes only a curtain wall's own cut and a
            // rectangular opening, whose corners are in the wall's plane
            // (RE-593), are written: the others are read as boxes along the
            // axes, and Revit's opening for a mirrored one is another there
            // (RE-554).
            let along_any_wall = match step.kind {
                WallCutKind::Embed => step.mirrors.is_none(),
                WallCutKind::RectOpening => true,
                WallCutKind::Cutout | WallCutKind::ShadowCutout => false,
            };
            if !host.square && !along_any_wall {
                if named(*wall, step) {
                    not_framed(&mut left_out);
                }
                continue;
            }
            let cut = match step.kind {
                WallCutKind::Embed => match curtains.get(&step.cutter) {
                    Some(curtain) => curtain_wall_cut(step.cutter, *curtain, host),
                    None => match wall_cutters.get(&step.cutter) {
                        Some(cutter) => wall_in_wall_cut(step.cutter, *cutter, *wall, host),
                        None => continue,
                    },
                },
                WallCutKind::Cutout => {
                    if let Some(cabinet) = cabinets.get(&step.cutter) {
                        match (step.cuts_something, boxes.get(&step.cutter)) {
                            (Some(true), Some(world)) => cabinet_cut(host, world, *cabinet),
                            (Some(true), None) => Err(reason::CABINET_SOLID_NOT_READ),
                            _ => Err(reason::CABINET_FLAG),
                        }
                    } else if let Some(&index) = fillers.get(&step.cutter) {
                        let filler = &entities[index];
                        let own = hosted_in(filler);
                        let window = is_window(filler);
                        if own == Some(host.index) && (window || step.cuts_something == Some(true))
                        {
                            continue;
                        }
                        let solid = u32::try_from(step.cutter)
                            .ok()
                            .and_then(|id| solids.get(&id));
                        let world = match solid {
                            Some(solid) => solid_box(filler, solid),
                            None => door_cuts.get(&index).and_then(|cut| door_box(filler, cut)),
                        };
                        match (step.cuts_something, world) {
                            (None, _) => Err(reason::DOOR_FLAG_NOT_READ),
                            (Some(false), _) if window => Err(reason::WINDOW_FLAG),
                            (_, None) => Err(reason::DOOR_OPENING_NOT_READ),
                            (Some(cuts), Some(world)) => door_cut(
                                host,
                                &Filler {
                                    index,
                                    world,
                                    y_axis: door_y_axis(filler),
                                    own_heights: own
                                        .and_then(|wall| entities.get(wall))
                                        .and_then(body_heights),
                                    own_along_x: own
                                        .and_then(|wall| runs_along_x.get(&wall).copied()),
                                    cuts,
                                    solid: solid.is_some(),
                                },
                            ),
                        }
                    } else {
                        continue;
                    }
                }
                WallCutKind::RectOpening => match rectangles.get(&step.cutter) {
                    Some(corners) => rect_cut(host, corners),
                    None => Err(reason::RECTANGLE_NOT_READ),
                },
                WallCutKind::ShadowCutout => {
                    if curtains.contains_key(&step.cutter)
                        || cabinets.contains_key(&step.cutter)
                        || fillers.contains_key(&step.cutter)
                    {
                        Err(reason::SHADOW_CUTOUT)
                    } else {
                        continue;
                    }
                }
            };
            let cut = match cut {
                Ok(cut) => cut,
                Err(why) => {
                    *left_out.entry(why.to_string()).or_insert(0) += 1;
                    continue;
                }
            };
            let outside = if cut.past_ends {
                overlap(cut.up, [0.0, host.height]) <= MIN_EXTENT_FEET
            } else {
                cut.up[0] < -HEIGHT_TOLERANCE_FEET
                    || cut.up[1] > host.height + HEIGHT_TOLERANCE_FEET
            };
            if !matches!(step.kind, WallCutKind::RectOpening | WallCutKind::Embed) && outside {
                *left_out
                    .entry(reason::OUTSIDE_HEIGHT.to_string())
                    .or_insert(0) += 1;
                continue;
            }
            let extents = [
                cut.along[1] - cut.along[0],
                cut.left[1] - cut.left[0],
                cut.up[1] - cut.up[0],
            ];
            if extents
                .iter()
                .any(|extent| !extent.is_finite() || *extent <= MIN_EXTENT_FEET)
            {
                *left_out.entry(reason::DEGENERATE.to_string()).or_insert(0) += 1;
                continue;
            }
            // A cutter a wall's record names twice gets one opening, at its
            // first place; the other step is counted rather than dropped
            // unseen (#1947).
            if !seen.insert(step.cutter) {
                *left_out
                    .entry(reason::CUTTER_NAMED_AGAIN.to_string())
                    .or_insert(0) += 1;
                continue;
            }
            past_ends += usize::from(cut.past_ends);
            openings.push(IfcEntity::WallCutOpening {
                host: host.index,
                number: (position + 1) as u32,
                tag: step.cutter.to_string(),
                name: host.name.clone(),
                cutter_global_id: global_id(step.cutter),
                reference_from: cut.reference_from,
                outline_feet: vec![
                    (cut.along[0], cut.up[0]),
                    (cut.along[1], cut.up[0]),
                    (cut.along[1], cut.up[1]),
                    (cut.along[0], cut.up[1]),
                ],
                axis_turn_radians: host.local_turn,
                plane_offset_feet: (cut.left[0] + cut.left[1]) / 2.0,
                thickness_feet: extents[1],
                recess: cut.recess,
                quantities: cut.quantities,
            });
        }
        let embedded: BTreeSet<u64> = list
            .iter()
            .filter(|step| step.kind == WallCutKind::Embed && curtains.contains_key(&step.cutter))
            .map(|step| step.cutter)
            .collect();
        let written = openings.len() - written_before;
        if opened.contains(&host.index) || written == 0 {
            continue;
        }
        let curtains_alone = written < embedded.len()
            && list
                .iter()
                .all(|step| step.kind == WallCutKind::Embed || !named(*wall, step));
        if curtains_alone || written == past_ends {
            cuts_left_out.extend(u32::try_from(*wall).ok());
        }
    }
    rf.remember_walls_with_cuts_left_out(cuts_left_out);
    // RE-386: Revit's export gives each opening the properties of its
    // cutter's own sets (revit-ifc's `OpeningUtil.CreateOpening`, CLEANROOM.md
    // source 5), so a door's `FireExit` is also its second-wall openings'.
    let cutters: BTreeSet<usize> = openings
        .iter()
        .filter_map(|opening| match opening {
            IfcEntity::WallCutOpening { reference_from, .. } => Some(*reference_from),
            _ => None,
        })
        .collect();
    let cutter_sets: Vec<IfcEntity> = cutters
        .into_iter()
        .filter_map(|cutter| {
            let properties: Vec<Property> = handoffs
                .get(&cutter)?
                .iter()
                .filter_map(|held| {
                    Some(Property {
                        name: held
                            .name
                            .strip_prefix(CUTTER_OPENING_PROPERTY_PREFIX)?
                            .to_string(),
                        value: held.value.clone(),
                    })
                })
                .collect();
            (!properties.is_empty()).then(|| IfcEntity::CutterOpeningSet {
                element: cutter,
                set: PropertySet {
                    name: "Pset_OpeningElementCommon".into(),
                    properties,
                },
            })
        })
        .collect();
    entities.extend(openings);
    entities.extend(cutter_sets);
    left_out
}
