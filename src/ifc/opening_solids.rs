//! The solid a door's or window's family cuts out of its wall, as the body of its opening
//! (RE-558).
//!
//! Where a family cuts no outline it holds the solid it cuts, and Revit's own export writes the
//! opening as that solid. A step in the sill or a splayed reveal makes it smaller than the box
//! rvt-rs cuts otherwise, by up to 28%, and the wall with it larger.

use super::IfcModel;
use super::entities::{BrepTriangle, IfcEntity, SolidShape};
use crate::native_symbol_cuts::CutSolid;
use std::collections::BTreeMap;

/// Gives the opening of each door and window of `model` the one of `solids`, by ElementId and
/// in the model's frame, that its family cuts. An opening it cuts in a second wall is the same
/// solid (RE-572), in that wall's frame.
pub(super) fn attach(model: &mut IfcModel, solids: &BTreeMap<u32, CutSolid>) {
    let mut found = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let (tag, placed) = match entity {
            IfcEntity::BuildingElement {
                type_guid: Some(tag),
                host_element_index: Some(_),
                ..
            } => (tag, entity),
            IfcEntity::WallCutOpening { host, tag, .. } => match model.entities.get(*host) {
                Some(wall) => (tag, wall),
                None => continue,
            },
            _ => continue,
        };
        let IfcEntity::BuildingElement {
            location_feet: Some(location),
            rotation_radians,
            ..
        } = placed
        else {
            continue;
        };
        let solid = tag.parse().ok().and_then(|id: u32| solids.get(&id));
        let body =
            solid.and_then(|solid| body(solid, *location, rotation_radians.unwrap_or_default()));
        if let Some(body) = body {
            found.insert(index, body);
        }
    }
    model.opening_solids = found;
}

/// `solid` in the frame of an element at `location`, turned by `rotation` about its Z axis,
/// with its faces outwards. `None` where it has no volume.
fn body(solid: &CutSolid, location: [f64; 3], rotation: f64) -> Option<SolidShape> {
    let (sin, cos) = rotation.sin_cos();
    let vertices: Vec<[f64; 3]> = solid
        .vertices
        .iter()
        .map(|vertex| {
            let [x, y, z] = [0, 1, 2].map(|axis| vertex[axis] - location[axis]);
            [x * cos + y * sin, y * cos - x * sin, z]
        })
        .collect();
    let corner = |index: u32| vertices.get(index as usize);
    let mut volume = 0.0;
    for [a, b, c] in &solid.triangles {
        let (a, b, c) = (corner(*a)?, corner(*b)?, corner(*c)?);
        volume += a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    if !volume.is_finite() || volume == 0.0 {
        return None;
    }
    let triangles = solid
        .triangles
        .iter()
        .map(|&[a, b, c]| {
            if volume > 0.0 {
                BrepTriangle(a, b, c)
            } else {
                BrepTriangle(a, c, b)
            }
        })
        .collect();
    Some(SolidShape::TriangulatedFaceSet {
        vertices_feet: vertices,
        triangles,
    })
}
