//! The ground in the `IfcSite` (RE-643).
//!
//! Revit's export writes the ground of a project from before toposolids as the body of its
//! `IfcSite`, and names the site after it. Its surfaces are elements of the [`IfcModel`] all the
//! same, so that the viewer and the GLB draw them. The STEP writer makes them the site's.

use super::IfcModel;
use super::entities::{IfcEntity, PropertySet, PropertyValue, SolidShape};

fn ground(model: &IfcModel) -> Option<(&[usize], Option<usize>)> {
    model.entities.iter().find_map(|entity| match entity {
        IfcEntity::SiteGround {
            surfaces,
            named_after,
        } => Some((surfaces.as_slice(), *named_after)),
        _ => None,
    })
}

/// The surfaces that the site's body is made of, as indices into `IfcModel::entities`.
pub(super) fn surfaces(model: &IfcModel) -> &[usize] {
    ground(model).map_or(&[], |(surfaces, _)| surfaces)
}

/// The name of the surface that the site is named after.
pub(super) fn site_name(model: &IfcModel) -> Option<&str> {
    match model.entities.get(ground(model)?.1?)? {
        IfcEntity::BuildingElement { name, .. } => Some(name),
        _ => None,
    }
}

/// Whether an element is a surface of a ground from before toposolids, by the property set of its
/// record. Its material colours it, and Revit's export associates none with it.
pub(super) fn is_surface(record: Option<&PropertySet>) -> bool {
    record.is_some_and(|set| {
        set.properties.iter().any(|property| {
            property.name == "RevitClass"
                && matches!(&property.value, PropertyValue::Text(class) if class == "SiteSurface")
        })
    })
}

/// What a surface of the ground is, which its name says before its id: the `Reference` of the
/// element, or of the site named after it.
pub(super) fn what_it_is(name: &str) -> Option<&str> {
    name.rsplit_once(':').map(|(what, _)| what)
}

/// The mesh of the surface at `index`, in the axes of the model. None where Revit's couldn't be
/// read: the box of a ground would bury the building.
pub(super) fn mesh(model: &IfcModel, index: usize) -> Option<SolidShape> {
    let IfcEntity::BuildingElement {
        location_feet,
        rotation_radians,
        solid_shape:
            Some(SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            }),
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    let [x, y, z] = location_feet.unwrap_or_default();
    let (sin, cos) = rotation_radians.unwrap_or_default().sin_cos();
    Some(SolidShape::TriangulatedFaceSet {
        vertices_feet: vertices_feet
            .iter()
            .map(|[u, v, w]| [x + u * cos - v * sin, y + u * sin + v * cos, z + w])
            .collect(),
        triangles: triangles.clone(),
    })
}
