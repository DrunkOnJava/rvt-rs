//! Whether the shape that Revit saved for a floor or a ceiling is what its sketch gives (RE-609).
//!
//! rvt-rs draws a floor or a ceiling as the outline of its sketch, pushed through the height of
//! its record's box. That's its body while it is level, ends at its sketch and has no cut that
//! the sketch doesn't show. A floor that slopes fills its whole box that way, eight times its own
//! volume on one deck, and a structural floor can go on past its sketch. Revit saves a shape for
//! each of them, for its 3D views, which has the slope, the edges and every cut. Where that
//! shape is closed and isn't what the sketch gives, it's the body.

use super::body_geometry::{Ring, extrusion_rings, signed_area};
use super::entities::{CurveSegment, IfcEntity, IndexedCurve, ProfileDef};
use super::mesh_volume::solids_volume;
use super::saved_meshes::local_mesh;
use crate::native_saved_mesh::Primitive;

/// How far apart, feet, a side of the saved shape and one of the drawn body may lie and be the
/// same, and how much of its volume a body may differ by: the bars the scorers hold a body to.
const SAME: Tolerance = Tolerance {
    plan_feet: 1e-3,
    volume: 1e-3,
};

/// The same for an outline with an arc in it, which Revit's mesh and [`extrusion_rings`] cut
/// into chords of their own. A full circle in 24 chords lacks 1.1% of its area, and one in 16
/// 2.6%.
const SAME_WITH_ARCS: Tolerance = Tolerance {
    plan_feet: 0.1,
    volume: 0.03,
};

struct Tolerance {
    plan_feet: f64,
    volume: f64,
}

/// Whether the saved mesh `primitives` of the floor or ceiling `entity` is another body than
/// the outline it's drawn as. No where the mesh isn't closed and so can't say, or where the
/// element isn't drawn as an outline.
pub(super) fn is_another_body(entity: &IfcEntity, primitives: &[Primitive]) -> bool {
    let IfcEntity::BuildingElement {
        location_feet: Some(origin),
        rotation_radians,
        extrusion: Some(body),
        solid_shape: None,
        ..
    } = entity
    else {
        return false;
    };
    let Some((outer, voids)) = extrusion_rings(body) else {
        return false;
    };
    let (vertices, triangles) = local_mesh(primitives, *origin, *rotation_radians);
    let Some(saved) = solids_volume(&vertices, &triangles) else {
        return false;
    };
    let same = if body.profile_override.as_ref().is_some_and(has_arc) {
        SAME_WITH_ARCS
    } else {
        SAME
    };
    let area = |ring: &Ring| signed_area(ring).abs();
    let drawn = (area(&outer) - voids.iter().map(area).sum::<f64>()) * body.height_feet;
    if !drawn.is_finite() || (saved - drawn).abs() > same.volume * drawn {
        return true;
    }
    let along = |axis: usize| span(vertices.iter().map(|v| v[axis]));
    let x = span(outer.iter().map(|p| p.0));
    let y = span(outer.iter().map(|p| p.1));
    apart(along(0), x, same.plan_feet)
        || apart(along(1), y, same.plan_feet)
        || apart(along(2), [0.0, body.height_feet], SAME.plan_feet)
}

/// The least and the greatest of `values`.
fn span(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| {
        [low.min(v), high.max(v)]
    })
}

fn apart(a: [f64; 2], b: [f64; 2], feet: f64) -> bool {
    (a[0] - b[0]).abs() > feet || (a[1] - b[1]).abs() > feet
}

fn has_arc(profile: &ProfileDef) -> bool {
    let arcs = |segments: &[CurveSegment]| {
        segments
            .iter()
            .any(|segment| matches!(segment, CurveSegment::Arc(_)))
    };
    match profile {
        ProfileDef::Circle { .. } => true,
        ProfileDef::IndexedPolyCurve { segments, .. } => arcs(segments),
        ProfileDef::IndexedPolyCurveWithVoids { outer, voids } => {
            let any = |curve: &IndexedCurve| arcs(&curve.segments);
            any(outer) || voids.iter().any(any)
        }
        _ => false,
    }
}
