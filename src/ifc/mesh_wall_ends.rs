//! Where a wall of one layer stands, from the mesh Revit saved for it (RE-520).
//!
//! rvt-rs draws a wall from its line, its type's thickness, its joins and its
//! record box, and some joins it gets wrong. The mesh Revit saves for the wall
//! is the wall as it last drew it, joins cut, and for a wall of one layer that
//! is the body Revit's export writes. For a wall of several layers it is not:
//! the export cuts each layer at its own place at a corner (RE-71), where the
//! mesh ends flat, so such a wall is made of its layers and takes only the cuts
//! of its mesh ([`super::mesh_wall_layers`]). Where all its layers are drawn to end
//! together it has no corner to lose. Then it's read as a wall of one layer is, and
//! divided into its layers afterwards (RE-593, [`ends_flat`], [`shows_a_cut`]).
//!
//! So where the mesh of such a wall is one closed piece, between the two
//! faces of the wall's own box ([`read`]):
//!
//! - **A mesh with upright sides and straight ends** stands the wall where the
//!   mesh does: each end on the mesh's end face, square or slanted, and its base
//!   and top at the mesh's. An end moves only where the mesh ends in one whole
//!   face, over the wall's full thickness and height. One that is cut away over a
//!   part of its height would be drawn too long. A wall drawn with a step in its
//!   top or its base loses it, unless an opening is written in it and the mesh's
//!   own top and base are not whole.
//! - **Any other mesh** that is not the body drawn (a sloped top, a stepped end,
//!   a hole nothing explains) is the wall's body, and the wall is drawn from it.
//!   So is a wall whose body is right but in several pieces, as one cut along a
//!   sloped roof is: Revit's export writes one mesh. Not, on Revit 2025 to 2027,
//!   where a floor runs into the wall through its whole thickness and out of its
//!   end ([`cut_through_end`]): Revit 2026's own export leaves that cut out.
//!
//! An opening written in the wall, for a door, a window or anything else, is a hole
//! the mesh has already. Revit's export writes such a wall as that mesh with the
//! opening beside it (RE-584), and so is it written here where cutting every opening
//! out of the mesh again takes nothing. Where it does take something the wall keeps
//! the body it has.
//!
//! On the eight large BIM4LCA models, Snowdon Towers and Autodesk's `rst_basic`
//! and `rme_basic` samples saved by Revit 2023, 2024 and 2026, against Revit's
//! own exports, the first moves 208 walls. 193 of them become Revit's within
//! 0.001 ft at five heights, and none ends further from Revit's than before. Of
//! the 77 other walls whose mesh is one closed piece, the mesh is Revit's body
//! in every cut and in volume on 71, and has its volume on five of the rest.

use super::IfcModel;
use super::body_geometry::{Mesh, Placement, Point2, body_mesh, element_body};
use super::entities::{IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::export_content::{
    WALL_BASE_REFUSAL_PROPERTY, WALL_CENTRELINE_BODY_SOURCE, WALL_END_REFUSAL_PROPERTY,
    WALL_END_SOURCE_PROPERTY, WALL_LAYER_JOIN_BODY_SOURCE, WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY,
    WALL_TAPERED_BODY_SOURCE,
};
use super::mesh_wall_quantities::{
    ClosedPiece, Triangle, closed_pieces, oriented, with_shared_corners,
};
use super::opening_voids::OpeningCutter;
use super::saved_meshes::{
    BODY_ENDS_SOURCE_PROPERTY, BUILT_WALL_PROPERTIES, SAVED_MESH_BODY_SOURCE,
};
use super::wall_columns::{WallPlace, stopped_ends};
use crate::element_record_wall_joins::WALL_BODY_JOIN_TRIMMED;
use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, dot, sub};
use std::collections::HashMap;

/// How far apart, feet, two points may lie and be one: the bar the scorers hold
/// a body to.
const SAME_FEET: f64 = 1e-3;

/// A face is upright where its normal is this close to level, and level where
/// its normal is within [`LEVEL_COSINE`] of the vertical.
const UPRIGHT_COSINE: f64 = 1e-3;
const LEVEL_COSINE: f64 = 1.0 - 1e-6;

/// The share of an end's area that the mesh's faces on it must cover for the
/// wall to end there over its whole thickness and height.
const WHOLE_FACE: f64 = 1.0 - 1e-3;

/// How far apart, relative, the volumes of two bodies may be and be one.
const SAME_VOLUME: f64 = 1e-3;

/// The most level triangles, over all its cuts, a wall's mesh may have and its
/// cuts still be read ([`cut_through_end`] sets each against the rest).
const MOST_LEVEL_TRIANGLES: usize = 2048;

/// What the saved mesh of a one-layer wall says of a body that is not it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum WallMesh {
    /// The same wall, standing elsewhere.
    Stands(WallPrism),
    /// Another shape: the mesh itself is the wall's body.
    Other,
}

/// Where the saved mesh stands a wall between two straight ends, feet: along the
/// wall from the middle of its box, on its right face and on its left one, and
/// above its base. What is within [`SAME_FEET`] of the box is the box's.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WallPrism {
    start: [f64; 2],
    end: [f64; 2],
    heights: [f64; 2],
    /// Whether the mesh's base and its top each cover the wall's whole plan, so
    /// that no part of it stands higher or lower.
    level: bool,
}

impl WallPrism {
    fn is_box(&self, wall: &WallBox) -> bool {
        self.plan_is_box(wall) && self.heights == [0.0, wall.height]
    }

    fn plan_is_box(&self, wall: &WallBox) -> bool {
        self.start == [-wall.half_length; 2] && self.end == [wall.half_length; 2]
    }

    /// The surface of the wall standing there.
    fn triangles(&self, wall: &WallBox) -> Vec<Triangle> {
        let half = wall.half_width;
        let plan = [
            [self.start[0], -half],
            [self.end[0], -half],
            [self.end[1], half],
            [self.start[1], half],
        ];
        let [base, top] = self.heights;
        let at = |i: usize, up: f64| [plan[i % 4][0], plan[i % 4][1], up];
        let sides = (0..4).flat_map(|i| {
            let (a, b) = (at(i, base), at(i + 1, base));
            let (c, d) = (at(i + 1, top), at(i, top));
            [(a, b, c), (a, c, d)]
        });
        let levels = [
            (at(0, base), at(2, base), at(1, base)),
            (at(0, base), at(3, base), at(2, base)),
            (at(0, top), at(1, top), at(2, top)),
            (at(0, top), at(2, top), at(3, top)),
        ];
        sides.chain(levels).collect()
    }
}

/// The box a wall is drawn from, and the run of it: along its longer side, from
/// its middle.
pub(super) struct WallBox {
    placement: Placement,
    along_x: bool,
    half_length: f64,
    half_width: f64,
    height: f64,
    /// Whether the wall is drawn as this box, not in another plan inside it.
    boxed: bool,
    /// Whether every layer ends flat at both ends of the box, one no further than another.
    flat_ends: bool,
    /// Whether the box is the body, with nothing cut from it.
    plain: bool,
}

impl WallBox {
    /// The box of the wall at `index`, one drawn from its line or its record, or none.
    pub(super) fn of(model: &IfcModel, index: usize) -> Option<WallBox> {
        let IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            extrusion: Some(body),
            solid_shape,
            property_set: Some(own),
            ..
        } = model.entities.get(index)?
        else {
            return None;
        };
        let source = own.properties.iter().find_map(|property| {
            let PropertyValue::Text(source) = &property.value else {
                return None;
            };
            (property.name == "BodySource").then_some(source.as_str())
        })?;
        let tapered = source == WALL_TAPERED_BODY_SOURCE;
        let straight = [WALL_BODY_JOIN_TRIMMED, WALL_CENTRELINE_BODY_SOURCE].contains(&source);
        if !tapered && !straight && source != WALL_LAYER_JOIN_BODY_SOURCE {
            return None;
        }
        let rectangle = body.profile_override.is_none();
        let ends_by_layer = own.properties.iter().any(|property| {
            [
                WALL_END_SOURCE_PROPERTY,
                WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY,
            ]
            .contains(&property.name.as_str())
        });
        let boxed = straight && rectangle;
        let along_x = body.width_feet >= body.depth_feet;
        let (length, width) = if along_x {
            (body.width_feet, body.depth_feet)
        } else {
            (body.depth_feet, body.width_feet)
        };
        let sized = [length, width, body.height_feet]
            .iter()
            .all(|size| size.is_finite() && *size > SAME_FEET);
        sized.then(|| WallBox {
            placement: Placement::new(*location_feet, *rotation_radians),
            along_x,
            half_length: length / 2.0,
            half_width: width / 2.0,
            height: body.height_feet,
            boxed,
            flat_ends: (tapered || straight) && rectangle && !ends_by_layer,
            plain: boxed && solid_shape.is_none(),
        })
    }

    /// A point of the model along the wall, to its left and above its base.
    pub(super) fn local(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, y, up] = sub(p, self.placement.origin);
        let (sin, cos) = (self.placement.sin, self.placement.cos);
        let (x, y) = (cos * x + sin * y, cos * y - sin * x);
        if self.along_x {
            [x, y, up]
        } else {
            [y, -x, up]
        }
    }

    /// The mesh of `triangles`, given along the wall, in the element's axes.
    fn mesh(&self, triangles: &[Triangle]) -> Mesh {
        let mut mesh = Mesh::default();
        for &(a, b, c) in triangles {
            let Ok(first) = u32::try_from(mesh.vertices.len()) else {
                break;
            };
            mesh.vertices.extend([a, b, c].map(|[along, left, up]| {
                let (x, y) = self.plan_point(along, left);
                [x, y, up]
            }));
            mesh.triangles.push([first, first + 1, first + 2]);
        }
        mesh
    }

    /// `body`, given along the wall, less the openings written in it: the one at `index`.
    pub(super) fn less_openings(
        &self,
        index: usize,
        openings: &OpeningCutter,
        body: &[Triangle],
    ) -> Option<Vec<Triangle>> {
        self.triangles(&openings.cut(index, self.mesh(body))?)
    }

    /// The triangles of `mesh`, given in the element's axes, along the wall.
    pub(super) fn triangles(&self, mesh: &Mesh) -> Option<Vec<Triangle>> {
        let at = |i: u32| {
            let [x, y, up] = *mesh.vertices.get(i as usize)?;
            Some(if self.along_x {
                [x, y, up]
            } else {
                [y, -x, up]
            })
        };
        mesh.triangles
            .iter()
            .map(|&[a, b, c]| Some((at(a)?, at(b)?, at(c)?)))
            .collect()
    }

    /// A plan point, along the wall and to its left, in the element's axes.
    pub(super) fn plan_point(&self, along: f64, left: f64) -> Point2 {
        if self.along_x {
            (along, left)
        } else {
            (0.0 - left, along)
        }
    }

    /// Which of the ends of `entity`, whose box this is, stop at a wall that it meets squarely:
    /// the lower one along it and the higher.
    pub(super) fn stopped_ends(
        &self,
        entity: &IfcEntity,
        places: &HashMap<u32, WallPlace>,
    ) -> [bool; 2] {
        let ends = [-self.half_length, self.half_length];
        stopped_ends(entity, places, self.along_x, ends)
    }

    /// A plan point of the element's axes, along the wall and to its left.
    pub(super) fn along_and_left(&self, (x, y): Point2) -> [f64; 2] {
        if self.along_x { [x, y] } else { [y, 0.0 - x] }
    }
}

/// `value`, or `held` where the two are one.
fn settled(value: f64, held: f64) -> f64 {
    if (value - held).abs() <= SAME_FEET {
        held
    } else {
        value
    }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_FEET
}

/// The least and the greatest of `values`.
fn span(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
        (low.min(v), high.max(v))
    })
}

/// The volume the surface `triangles` holds.
pub(super) fn volume_of(triangles: &[Triangle]) -> f64 {
    let doubled: f64 = triangles.iter().map(|&(a, b, c)| dot(a, cross(b, c))).sum();
    doubled.abs() / 6.0
}

/// The most closed pieces a wall's mesh is read in. A wall cut through by beams or by
/// openings of its full height has a few.
const MOST_PIECES: usize = 64;

/// The volume of a wall whose surface is `triangles`, given along it: closed, in one piece
/// or in several that stand beside or over each other. Revit's export writes an item for
/// each.
pub(super) fn wall_volume(triangles: &[Triangle]) -> Option<f64> {
    let pieces = closed_pieces(triangles)?;
    if pieces.len() > MOST_PIECES {
        return None;
    }
    let apart = |a: &ClosedPiece, b: &ClosedPiece| {
        (0..3).any(|axis| {
            a.low[axis] >= b.high[axis] - SAME_FEET || b.low[axis] >= a.high[axis] - SAME_FEET
        })
    };
    let all_apart = pieces
        .iter()
        .enumerate()
        .all(|(i, a)| pieces[..i].iter().all(|b| apart(a, b)));
    let one_way = pieces.iter().all(|piece| piece.volume > 0.0)
        || pieces.iter().all(|piece| piece.volume < 0.0);
    let volume = pieces.iter().map(|piece| piece.volume.abs()).sum::<f64>();
    (all_apart && one_way && volume.is_finite()).then_some(volume)
}

/// What the saved mesh `primitives` of the wall at `index`, whose layers all end where
/// it does, says of the
/// body it is drawn as (see the module's documentation): none where the mesh cannot
/// say, or is that body. `openings` cuts what is written in the walls, and is none
/// where the wall's go once its mesh is its body. `through_left_out` says that Revit's
/// export of the file's release leaves out a cut that [`cut_through_end`] finds.
pub(super) fn read(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: Option<&OpeningCutter>,
    through_left_out: bool,
) -> Option<WallMesh> {
    let wall = WallBox::of(model, index)?;
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        for (a, b, c) in oriented(primitive)? {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let triangles = with_shared_corners(triangles);
    let (right, left) = span(corners(&triangles).map(|p| p[1]));
    if !same(right, -wall.half_width) || !same(left, wall.half_width) {
        return None;
    }
    let openings = openings.filter(|openings| openings.opens(index));
    let less_openings = |body: &[Triangle]| match openings {
        Some(openings) => wall.less_openings(index, openings, body),
        None => Some(body.to_vec()),
    };
    // What a wall's openings take is off its mesh, so one drawn with a step in its top
    // or base stands where its mesh does only if the mesh's own are level.
    let stands = prism(&wall, &triangles)
        .filter(|found| wall.boxed && (wall.plain || openings.is_none() || found.level));
    let drawn = |found: &WallPrism| wall.plain && found.is_box(&wall);
    let stand = |found: WallPrism| (!drawn(&found)).then_some(WallMesh::Stands(found));
    // Asked once the rest leaves something to say: it costs the most.
    let volume = wall_volume(&triangles)?;
    let mut standing = None;
    if let Some(found) = stands {
        let left = less_openings(&found.triangles(&wall)).map(|body| volume_of(&body));
        if left.is_none_or(|left| same_volume(left, volume)) {
            return stand(found);
        }
        // The body it would have there is not the mesh. It still ends where the mesh does.
        let through = through_left_out && cut_through_end(&wall, &found, &triangles);
        standing = openings.is_some().then(|| stand(found)).flatten();
        if through {
            return standing;
        }
    }
    let is_drawn = drawn_triangles(model, index, &wall)
        .and_then(|body| less_openings(&body))
        .is_some_and(|body| same_body(&body, &triangles, volume));
    if is_drawn && !in_pieces(model, index) {
        return None;
    }
    let has_openings =
        less_openings(&triangles).is_some_and(|mesh| same_body(&mesh, &triangles, volume));
    if has_openings {
        Some(WallMesh::Other)
    } else {
        standing
    }
}

/// Whether the wall `entity` carries a wall join at either end.
fn has_wall_join(entity: &IfcEntity) -> bool {
    let IfcEntity::BuildingElement {
        property_set: Some(own),
        ..
    } = entity
    else {
        return false;
    };
    own.properties.iter().any(|property| {
        matches!(
            property.name.as_str(),
            "JoinStartWallElementId" | "JoinEndWallElementId"
        )
    })
}

/// Whether every layer of the wall at `index` is drawn to end where the wall does, with no
/// joined corner that its monolithic saved mesh could cut short (RE-593, RE-586).
pub(super) fn ends_flat(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    places: &HashMap<u32, WallPlace>,
) -> bool {
    let Some(wall) = WallBox::of(model, index).filter(|wall| wall.flat_ends) else {
        return false;
    };
    let Some(entity) = model.entities.get(index) else {
        return false;
    };
    // RE-593: a layered wall that stops squarely at another wall can have layers extending into
    // that wall's corner; leave it to `mesh_wall_layers`, which pins stopped ends.
    if wall
        .stopped_ends(entity, places)
        .iter()
        .any(|&stopped| stopped)
    {
        return false;
    }
    if !has_wall_join(entity) {
        return true;
    }
    // For another wall join (e.g., `RunsThrough == true` or an oblique/mitered join), refuse
    // the one-layer mesh shortcut if either long face of the saved mesh stops shorter than the
    // drawn wall (RE-586: at a mitre or wrapped corner one or both faces are shorter).
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        let Some(oriented) = oriented(primitive) else {
            return false;
        };
        for (a, b, c) in oriented {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let triangles = with_shared_corners(triangles);
    [-wall.half_width, wall.half_width].iter().all(|&side| {
        let (start, end) = span(
            corners(&triangles)
                .filter(|p| same(p[1], side))
                .map(|p| p[0]),
        );
        start <= -wall.half_length + SAME_FEET && end >= wall.half_length - SAME_FEET
    })
}

/// Whether the saved mesh `primitives` of the wall of several layers at `index` is its body
/// (RE-586): a cut takes something off the wall, and there's no corner to lose.
///
/// The mesh ends flat, where each layer of Revit's body ends at its own place at a corner. So
/// it's the body only of a wall that is drawn with flat ends, and only where both faces of the
/// mesh run from one of them to the other: at a mitre one is shorter. It must have every
/// opening written in the wall already. `through_left_out` is as in [`read`].
pub(super) fn shows_a_cut(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: &OpeningCutter,
    through_left_out: bool,
) -> bool {
    let Some(wall) = WallBox::of(model, index).filter(|wall| wall.flat_ends) else {
        return false;
    };
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        let Some(oriented) = oriented(primitive) else {
            return false;
        };
        for (a, b, c) in oriented {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let triangles = with_shared_corners(triangles);
    let whole_faces = [-wall.half_width, wall.half_width].iter().all(|&side| {
        let (start, end) = span(
            corners(&triangles)
                .filter(|p| same(p[1], side))
                .map(|p| p[0]),
        );
        same(start, -wall.half_length) && same(end, wall.half_length)
    });
    if !whole_faces {
        return false;
    }
    let less_openings = |body: &[Triangle]| wall.less_openings(index, openings, body);
    let (Some(drawn), Some(volume)) = (
        drawn_triangles(model, index, &wall).and_then(|body| less_openings(&body)),
        wall_volume(&triangles),
    ) else {
        return false;
    };
    let held = volume_of(&drawn);
    volume < held
        && !same_volume(held, volume)
        && less_openings(&triangles).is_some_and(|left| same_body(&left, &triangles, volume))
        && !(through_left_out && cut_left_out(&wall, &triangles))
}

/// Whether `triangles`, the mesh of `wall`, has a cut that Revit's export of Revit 2025 to
/// 2027 leaves out: a floor through its whole thickness and out of its end.
pub(super) fn cut_left_out(wall: &WallBox, triangles: &[Triangle]) -> bool {
    prism(wall, triangles).is_some_and(|stands| cut_through_end(wall, &stands, triangles))
}

/// Whether one of the cuts in `triangles`, the mesh of a wall that stands as
/// `stands` says, is a plain box through its whole thickness and out of one of its
/// ends, with the wall whole above and below: a floor that runs into the wall.
///
/// Revit 2026's export of such a wall leaves that cut out, though Revit draws it
/// and Revit 2024's export writes it. On `rme_basic`'s 2026 save 573592 and 573593
/// are written uncut and 573663 without one of its two cuts, the one of this kind.
/// A cut that takes the whole thickness over a part of its length and half of it
/// over the rest is written (573317, 573318 and 573378), and so is a wall whose top
/// or base is stepped, whatever its cuts (573324; `rac_advanced`'s 144344).
fn cut_through_end(wall: &WallBox, stands: &WallPrism, triangles: &[Triangle]) -> bool {
    if !stands.level {
        return false;
    }
    let (low, high) = span(corners(triangles).map(|p| p[2]));
    let normal = |&(a, b, c): &Triangle| cross(sub(b, a), sub(c, a));
    let area = |triangle: &Triangle| {
        let normal = normal(triangle);
        dot(normal, normal).sqrt() / 2.0
    };
    // The faces of the cuts that look up or down: triangles that share a corner.
    let level: Vec<Triangle> = triangles
        .iter()
        .filter(|triangle| {
            normal(triangle)[2].abs() >= LEVEL_COSINE * 2.0 * area(triangle)
                && !same(triangle.0[2], low)
                && !same(triangle.0[2], high)
        })
        .copied()
        .collect();
    if level.len() > MOST_LEVEL_TRIANGLES {
        return false;
    }
    let mut faces: Vec<Vec<Triangle>> = Vec::new();
    for triangle in level {
        let mut face = vec![triangle];
        faces.retain_mut(|other| {
            let touches = corners(&[triangle])
                .any(|p| corners(other).any(|q| (0..3).all(|axis| same(p[axis], q[axis]))));
            if touches {
                face.append(other);
            }
            !touches
        });
        faces.push(face);
    }
    let half = wall.half_width;
    faces.iter().any(|face| {
        // Where the cut runs along the wall, on its right face and on its left.
        let [right, left] = [-half, half]
            .map(|side| span(corners(face).filter(|p| same(p[1], side)).map(|p| p[0])));
        let out_of_start = same(right.0, stands.start[0])
            && same(left.0, stands.start[1])
            && same(right.1, left.1);
        let out_of_end =
            same(right.1, stands.end[0]) && same(left.1, stands.end[1]) && same(right.0, left.0);
        let covered: f64 = face.iter().map(area).sum();
        let whole = (right.1 - right.0 + left.1 - left.0) * half;
        (out_of_start || out_of_end) && whole.is_finite() && covered >= WHOLE_FACE * whole
    })
}

pub(super) fn same_volume(held: f64, volume: f64) -> bool {
    (held - volume).abs() <= SAME_VOLUME * volume
}

fn corners(triangles: &[Triangle]) -> impl Iterator<Item = [f64; 3]> + '_ {
    triangles.iter().flat_map(|&(a, b, c)| [a, b, c])
}

/// Whether the wall at `index` is drawn in several pieces, where Revit's export writes one
/// mesh.
fn in_pieces(model: &IfcModel, index: usize) -> bool {
    matches!(model.entities.get(index), Some(IfcEntity::BuildingElement {
        solid_shape: Some(SolidShape::Compound(pieces)),
        ..
    }) if pieces.len() > 1)
}

/// The body the wall at `index` is drawn as, along the wall.
pub(super) fn drawn_triangles(
    model: &IfcModel,
    index: usize,
    wall: &WallBox,
) -> Option<Vec<Triangle>> {
    let entity = model.entities.get(index)?;
    let body = element_body(entity, &model.representation_maps).and_then(body_mesh)?;
    wall.triangles(&body)
}

/// Whether `body` has the box of `mesh` and its volume, `volume`.
fn same_body(body: &[Triangle], mesh: &[Triangle], volume: f64) -> bool {
    same_volume(volume_of(body), volume)
        && (0..3).all(|axis| {
            let (low, high) = span(corners(mesh).map(|p| p[axis]));
            let (from, to) = span(corners(body).map(|p| p[axis]));
            same(low, from) && same(high, to)
        })
}

/// Where `triangles`, the mesh of `wall` in the wall's own axes, stand it: none
/// where a side is not upright, an end is not straight, or one that is not the
/// box's is not one whole face.
fn prism(wall: &WallBox, triangles: &[Triangle]) -> Option<WallPrism> {
    let corners = || corners(triangles);
    let half = wall.half_width;
    // Where the two faces start and end along the wall: the ends run straight
    // between them.
    let on_right = span(corners().filter(|p| same(p[1], -half)).map(|p| p[0]));
    let on_left = span(corners().filter(|p| same(p[1], half)).map(|p| p[0]));
    let (low, high) = span(corners().map(|p| p[2]));
    let start = [on_right.0, on_left.0].map(|at| settled(at, -wall.half_length));
    let end = [on_right.1, on_left.1].map(|at| settled(at, wall.half_length));
    let heights = [settled(low, 0.0), settled(high, wall.height)];
    let at =
        |line: [f64; 2], p: [f64; 3]| line[0] + (p[1] + half) / (2.0 * half) * (line[1] - line[0]);
    if corners().any(|p| p[0] < at(start, p) - SAME_FEET || p[0] > at(end, p) + SAME_FEET) {
        return None;
    }
    let mut on_start = 0.0;
    let mut on_end = 0.0;
    let (mut on_base, mut on_top) = (0.0, 0.0);
    for &(a, b, c) in triangles {
        let normal = cross(sub(b, a), sub(c, a));
        let doubled = dot(normal, normal).sqrt();
        let rise = normal[2].abs();
        if rise > UPRIGHT_COSINE * doubled {
            if rise < LEVEL_COSINE * doubled {
                return None;
            }
            if same(a[2], low) {
                on_base += doubled / 2.0;
            } else if same(a[2], high) {
                on_top += doubled / 2.0;
            }
            continue;
        }
        let lies = |line: [f64; 2]| [a, b, c].iter().all(|&p| same(p[0], at(line, p)));
        if lies(start) {
            on_start += doubled / 2.0;
        } else if lies(end) {
            on_end += doubled / 2.0;
        }
    }
    let whole = |line: [f64; 2], boxed: f64, held: f64| {
        line == [boxed; 2]
            || held >= WHOLE_FACE * (line[1] - line[0]).hypot(2.0 * half) * (high - low)
    };
    let along = (end[0] - start[0] + end[1] - start[1]) / 2.0;
    let plan = WHOLE_FACE * along * 2.0 * half;
    (whole(start, -wall.half_length, on_start) && whole(end, wall.half_length, on_end)).then_some(
        WallPrism {
            start,
            end,
            heights,
            level: on_base >= plan && on_top >= plan,
        },
    )
}

/// Stand each wall of `found`, an index into the entities and what [`read`]
/// gave for it, where its mesh does, and say so in its record's properties. The
/// wall keeps its placement, which its openings are placed by, and its
/// quantities, which the mesh gives already (RE-388).
pub(super) fn stand(model: &mut IfcModel, found: &[(usize, WallPrism)]) {
    for (index, stands) in found {
        let Some(wall) = WallBox::of(model, *index).filter(|wall| wall.boxed) else {
            continue;
        };
        let Some(IfcEntity::BuildingElement {
            extrusion: Some(body),
            solid_shape,
            property_set: Some(own),
            ..
        }) = model.entities.get_mut(*index)
        else {
            continue;
        };
        let half = wall.half_width;
        let outline = (!stands.plan_is_box(&wall)).then(|| ProfileDef::ArbitraryClosed {
            points: vec![
                wall.plan_point(stands.start[0], -half),
                wall.plan_point(stands.end[0], -half),
                wall.plan_point(stands.end[1], half),
                wall.plan_point(stands.start[1], half),
            ],
        });
        let [base, top] = stands.heights;
        if base == 0.0 {
            body.height_feet = top;
            body.profile_override = outline;
            *solid_shape = None;
        } else {
            *solid_shape = Some(SolidShape::PlacedExtrusion {
                profile: outline.unwrap_or(ProfileDef::Rectangle {
                    width_feet: body.width_feet,
                    depth_feet: body.depth_feet,
                }),
                origin_feet: [0.0, 0.0, base],
                axis: [0.0, 0.0, 1.0],
                ref_direction: [1.0, 0.0, 0.0],
                depth_feet: top - base,
            });
        }
        // Why the box kept its ends or its base no longer holds: the mesh gives
        // both. Nor does what a body that was no plain box was cut at.
        own.properties.retain(|property| {
            property.name != WALL_END_REFUSAL_PROPERTY
                && property.name != WALL_BASE_REFUSAL_PROPERTY
                && (wall.plain || !BUILT_WALL_PROPERTIES.contains(&property.name.as_str()))
        });
        own.properties.push(Property {
            name: BODY_ENDS_SOURCE_PROPERTY.into(),
            value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
        });
    }
}
