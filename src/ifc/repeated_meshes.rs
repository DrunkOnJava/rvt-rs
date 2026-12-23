//! The meshes that several elements have in common, which the IFC writer writes once.
//!
//! A family instance is drawn from the mesh Revit saved for it, in the element's own frame. Two
//! instances of one type that stand the same way up have the same mesh there: of the 7,425
//! bodies of a contributor's roof truss 543 are different, and the others took two thirds of
//! the file (#2357). IFC has a form for that, which Revit's own export uses: the mesh is an
//! `IfcRepresentationMap`, and each element's body an `IfcMappedItem` of it.

use super::body_styles::BodyStyle;
use super::entities::{BrepTriangle, IfcEntity, SolidShape};
use std::collections::HashMap;
use std::collections::hash_map::{DefaultHasher, Entry};
use std::hash::{Hash, Hasher};

/// A mesh's corners, feet, and its triangles.
type Mesh<'a> = (&'a [[f64; 3]], &'a [BrepTriangle]);

fn mesh(shape: &SolidShape) -> Option<Mesh<'_>> {
    match shape {
        SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        } => Some((vertices_feet, triangles)),
        _ => None,
    }
}

/// The meshes an element's body is made of. `None` where it is anything else, or is an opening,
/// which other elements' bodies are cut with.
fn meshes(entity: &IfcEntity) -> Option<Vec<Mesh<'_>>> {
    let IfcEntity::BuildingElement {
        ifc_type,
        solid_shape: Some(shape),
        representation_map_index: None,
        ..
    } = entity
    else {
        return None;
    };
    if ifc_type.eq_ignore_ascii_case("IFCOPENINGELEMENT") {
        return None;
    }
    match shape {
        SolidShape::Compound(items) if !items.is_empty() => items.iter().map(mesh).collect(),
        shape => mesh(shape).map(|mesh| vec![mesh]),
    }
}

/// A coordinate as the file has it, in micrometres: six decimals of a metre
/// (`push_f64_6` in `step_writer`). `None` for one that is no number or too large for this.
fn written(feet: f64) -> Option<i64> {
    let scaled = feet * 0.3048 * 1_000_000.0;
    if scaled.abs() >= 1e11 || !scaled.is_finite() {
        return None;
    }
    // At a tie the text decides, as it does for the writer.
    if ((scaled.abs() - scaled.abs().floor()) - 0.5).abs() > 1e-3 {
        return Some(scaled.round() as i64);
    }
    let mut text = String::new();
    super::step_writer::push_f64_6(&mut text, feet * 0.3048);
    let (whole, fraction) = text.split_once('.')?;
    format!("{whole}{fraction}").parse().ok()
}

/// A number for the meshes and their style that equal ones share. `None` where a coordinate
/// can't be compared.
fn fingerprint(meshes: &[Mesh<'_>], style: Option<&BodyStyle>) -> Option<u64> {
    let mut hasher = DefaultHasher::new();
    style.hash(&mut hasher);
    for (vertices, triangles) in meshes {
        vertices.len().hash(&mut hasher);
        for coordinate in vertices.iter().flatten() {
            written(*coordinate)?.hash(&mut hasher);
        }
        triangles.len().hash(&mut hasher);
        for BrepTriangle(a, b, c) in *triangles {
            (*a, *b, *c).hash(&mut hasher);
        }
    }
    Some(hasher.finish())
}

/// Whether the two are written alike, number for number.
fn same(a: &[Mesh<'_>], b: &[Mesh<'_>]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|((points, faces), (others, other_faces))| {
                points.len() == others.len()
                    && faces == other_faces
                    && points
                        .iter()
                        .flatten()
                        .zip(others.iter().flatten())
                        .all(|(x, y)| x == y || written(*x) == written(*y))
            })
}

/// The elements whose body is made of meshes that another element's is made of too, in the same
/// `styles`, each with the first element that has them, by index.
pub(super) fn find(
    entities: &[IfcEntity],
    styles: &HashMap<usize, BodyStyle>,
) -> HashMap<usize, usize> {
    let mut first_of: HashMap<u64, usize> = HashMap::new();
    let mut found = HashMap::new();
    for (index, entity) in entities.iter().enumerate() {
        let Some(own) = meshes(entity) else {
            continue;
        };
        let Some(key) = fingerprint(&own, styles.get(&index)) else {
            continue;
        };
        match first_of.entry(key) {
            Entry::Vacant(slot) => {
                slot.insert(index);
            }
            Entry::Occupied(slot) => {
                let first = *slot.get();
                let alike = styles.get(&first) == styles.get(&index);
                if alike && meshes(&entities[first]).is_some_and(|other| same(&own, &other)) {
                    found.insert(first, first);
                    found.insert(index, first);
                }
            }
        }
    }
    found
}
