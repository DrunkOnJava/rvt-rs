//! Every element's drawn meshes, one at a time, as the glTF export draws them.
//!
//! [`for_each_element_mesh`] walks `model.entities` and hands its callback one
//! [`ElementMesh`] per mesh [`super::gltf::build_gltf`] writes as a node: the
//! same body, matrix and base colour, with the element's entity index, its
//! Revit ElementId and where its body came from ([`GeometrySource`]). A
//! viewer that builds its own buffers (a WebGPU one, for one) reads the model
//! through it instead of parsing a GLB back.
//!
//! What is visited, and how, is what the glTF export draws, because
//! `build_gltf` is written over the same walk:
//!
//! - an element with no body, or one whose body yields no triangle, is not
//!   visited (`build_gltf` gives it a node with no mesh);
//! - an opening is a void in its host and no mesh of its own, and the element
//!   it voids is drawn with it cut out (#2341);
//! - a plain rectangular extrusion with no opening is the shared unit cube
//!   ([`ElementBody::UnitCube`]) scaled, turned and moved by its matrix;
//! - every other body is its own mesh in element-local feet;
//! - a layered element (RE-53) is one mesh per layer, each in its layer's
//!   colour;
//! - a body whose parts are of see-through and of other materials (#2112) is
//!   one mesh per material, each over the body's positions with its own span
//!   of the indices.
//!
//! The visit holds one element's meshes at a time: the slices an
//! [`ElementMesh`] borrows live until the callback returns.

use super::body_geometry::{self, Body, Placement, element_body};
use super::entities::{IfcEntity, SolidShape};
use super::gltf::{category_colour, material_for};
use super::opening_voids::{Cut, Steps, openings_by_host, subtract};
use super::{IfcModel, MaterialInfo};
use std::collections::BTreeMap;

/// Where an element's body came from, as rvt-rs records it in the element's
/// `BodySource` property and in the body's own shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GeometrySource {
    /// Drawn from the mesh Revit saved for the element's display
    /// (`BodySource` [`super::saved_meshes::SAVED_MESH_BODY_SOURCE`]).
    SavedMesh,
    /// An extrusion: a profile pushed along a direction, or a compound of
    /// extrusions only (a family's extrusions, a wall, a slab, a plain box
    /// that is not the record's bounding box).
    Extrusion,
    /// Only the element record's bounding box, with no recovered plan
    /// profile: placed and sized right, but not the element's shape. The
    /// bodies the export diagnostics count as `bounding_box_bodies` (#409).
    BoundingBox,
    /// Any other body: a revolution, a sweep, a brep, a boolean result.
    Other,
}

/// One mesh of one element, as [`super::gltf::build_gltf`] draws it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElementMesh<'a> {
    /// Index of the element in `model.entities`, the glTF node's
    /// `extras.entityIndex`.
    pub entity_index: usize,
    /// The element's Revit ElementId (its IFC `Tag`), where it is known.
    pub element_id: Option<u32>,
    /// Column-major matrix from the body's frame to the model's: feet, +Z
    /// up. It is the glTF node's matrix; the glTF root node's
    /// [`super::gltf::Z_UP_FEET_TO_Y_UP_METRES`] is not applied.
    pub matrix: [f32; 16],
    /// The positions and triangles to draw.
    pub body: ElementBody<'a>,
    /// Base colour and alpha, linear RGB as glTF's `baseColorFactor`: the
    /// colour of the material the glTF export gives this mesh.
    pub color: [f32; 4],
    /// Where the element's body came from.
    pub provenance: GeometrySource,
    /// Whether the element is drawn whole although openings void it, because
    /// cutting them out would take more work than one body may (#2341). The glTF
    /// export says so in the mesh's name ([`super::gltf::OPENINGS_NOT_CUT`]).
    pub openings_not_cut: bool,
}

/// The geometry of an [`ElementMesh`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ElementBody<'a> {
    /// The unit cube `[-0.5, 0.5]³` (12 triangles), which the mesh's matrix
    /// scales to the extrusion's width, depth and height.
    UnitCube,
    /// A mesh in the body's frame, feet: `positions` are `x, y, z` triples,
    /// `indices` counter-clockwise triangles into them. `indices` may name
    /// only some of the positions (a span of a body drawn per material).
    Mesh {
        positions: &'a [f32],
        indices: &'a [u32],
    },
}

/// Visit every mesh the glTF export draws for `model`, in `model.entities`
/// order. See the [module documentation](self) for what is visited.
pub fn for_each_element_mesh(model: &IfcModel, mut f: impl FnMut(ElementMesh<'_>)) {
    visit_elements(model, |draw| {
        let Some(geometry) = &draw.geometry else {
            return;
        };
        if !draw.drawn {
            return;
        }
        for part in &draw.parts {
            let body = match geometry {
                DrawGeometry::UnitCube => ElementBody::UnitCube,
                DrawGeometry::Mesh(mesh) => {
                    let indices = mesh.indices();
                    ElementBody::Mesh {
                        positions: &mesh.positions,
                        indices: match part.span {
                            None => indices,
                            Some((first, count)) => &indices[first * 3..(first + count) * 3],
                        },
                    }
                }
            };
            f(ElementMesh {
                entity_index: draw.entity_index,
                element_id: draw.element_id,
                matrix: draw.matrix,
                body,
                color: material_for(&part.material, model)
                    .pbr_metallic_roughness
                    .base_color_factor,
                provenance: draw.provenance,
                openings_not_cut: draw.openings_not_cut,
            });
        }
    });
}

// ---- The walk `build_gltf` and `for_each_element_mesh` share ----

/// The material a drawn mesh takes, as the glTF export names it: one of the
/// model's own, or one the export makes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum MaterialKey<'m> {
    /// `model.materials[index]`.
    Model(usize),
    /// The category's colour and alpha.
    Category(&'m str),
    /// The category's colour at an alpha read from the element's materials
    /// (#2109), as `f32` bits.
    CategoryAlpha(&'m str, u32),
    /// The category's colour, opaque (#2112).
    OpaqueCategory(&'m str),
    /// A layer's colour (`0xRRGGBB`) and alpha bits (RE-53).
    Layer(u32, u32),
}

/// A body's mesh ready to draw: `f32` positions, all finite and each once, and
/// triangles indexing them.
#[derive(Debug, Clone)]
pub(crate) struct MeshData {
    pub positions: Vec<f32>,
    pub triangles: Vec<[u32; 3]>,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl MeshData {
    /// `mesh` as `f32`, or `None` for an empty mesh, one past `u32` indexing,
    /// one whose positions are not finite as `f32`, or one with a triangle that
    /// points outside it.
    fn new(mesh: body_geometry::Mesh) -> Option<MeshData> {
        if mesh.is_empty() || u32::try_from(mesh.vertices.len()).is_err() {
            return None;
        }
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        // Adding 0 makes one place of 0 and -0.
        let place = |v: &[f64; 3]| v.map(|c| (c as f32 + 0.0).to_bits());
        let places = super::shared_corners::places(mesh.vertices.iter().map(place));
        let positions: Vec<f32> = places
            .first
            .iter()
            .flat_map(|&corner| {
                let p = mesh.vertices[corner].map(|c| c as f32);
                for axis in 0..3 {
                    min[axis] = min[axis].min(p[axis]);
                    max[axis] = max[axis].max(p[axis]);
                }
                p
            })
            .collect();
        if !positions.iter().all(|v| v.is_finite()) {
            return None;
        }
        let at = |corner: u32| places.of_corner.get(corner as usize).copied();
        let triangles = mesh.triangles.iter();
        let triangles = triangles.map(|&[a, b, c]| Some([at(a)?, at(b)?, at(c)?]));
        Some(MeshData {
            positions,
            triangles: triangles.collect::<Option<_>>()?,
            min,
            max,
        })
    }

    pub fn vertex_count(&self) -> usize {
        self.positions.len() / 3
    }

    pub fn indices(&self) -> &[u32] {
        self.triangles.as_flattened()
    }
}

/// What a drawn node shows.
pub(crate) enum DrawGeometry {
    /// The shared unit cube.
    UnitCube,
    /// A mesh of its own.
    Mesh(MeshData),
}

/// A span of a drawn body in one material.
pub(crate) struct DrawPart<'m> {
    /// `(first triangle, triangle count)`, `None` for the whole body.
    pub span: Option<(usize, usize)>,
    pub material: MaterialKey<'m>,
}

/// One step of the walk: an element's node and what it draws.
pub(crate) struct ElementDraw<'m> {
    pub entity_index: usize,
    pub ifc_type: &'m str,
    pub name: &'m str,
    pub element_id: Option<u32>,
    pub provenance: GeometrySource,
    /// `None` for a node with no mesh.
    pub geometry: Option<DrawGeometry>,
    /// Whether the element's openings are left in its mesh
    /// ([`ElementMesh::openings_not_cut`]).
    pub openings_not_cut: bool,
    /// `false` for a mesh whose matrix is not finite: the glTF export still
    /// writes its buffers, then gives its node no mesh (#1845).
    pub drawn: bool,
    pub matrix: [f32; 16],
    /// The element's own material, which the glTF export makes before its
    /// parts' (`None` for a layer, which has its own).
    pub element_material: Option<MaterialKey<'m>>,
    /// One per mesh drawn: one whole-body part, or one per material span.
    pub parts: Vec<DrawPart<'m>>,
}

/// The materials elements take from their sets, computed once per model.
struct ElementMaterials {
    /// An element drawn in one material (RE-82, RE-105) whose colour was read.
    single_material: BTreeMap<usize, usize>,
    /// The alpha an element made only of transparent materials takes (#2109).
    element_alpha: BTreeMap<usize, f32>,
}

impl ElementMaterials {
    fn new(model: &IfcModel) -> ElementMaterials {
        // A family instance whose type draws in one material (RE-82) takes that
        // material's colour, when the colour was read (RE-53). One drawn in
        // several keeps its category's: a single body cannot show which part is
        // which.
        let single_material: BTreeMap<usize, usize> = model
            .material_constituent_sets
            .iter()
            .filter_map(|set| match set.material_indices.as_slice() {
                [material]
                    if model
                        .materials
                        .get(*material)
                        .is_some_and(|info| info.color_packed.is_some()) =>
                {
                    Some(
                        set.elements
                            .iter()
                            .map(move |&element| (element, *material)),
                    )
                }
                _ => None,
            })
            .flatten()
            // A member written with a material profile set of one material
            // (RE-105) takes it the same way.
            .chain(
                model
                    .entities
                    .iter()
                    .enumerate()
                    .filter_map(|(index, entity)| match entity {
                        IfcEntity::BuildingElement {
                            material_profile_set_index: Some(set),
                            ..
                        } => match model.material_profile_sets.get(*set)?.profiles.as_slice() {
                            [profile]
                                if model
                                    .materials
                                    .get(profile.material_index)
                                    .is_some_and(|info| info.color_packed.is_some()) =>
                            {
                                Some((index, profile.material_index))
                            }
                            _ => None,
                        },
                        _ => None,
                    }),
            )
            .collect();

        // A body this exporter draws whole, the shared box or its own mesh, cannot
        // show one material per part. One made only of transparent materials, a
        // glass panel, keeps its category's colour and takes their alpha instead of
        // the category's (#2109). One that also holds an opaque material, or a
        // material whose transparency was not read, keeps its category's alpha:
        // drawn at its glass's, a door with a glass panel would look all glass.
        let mut element_alpha: BTreeMap<usize, f32> = Default::default();
        for set in &model.material_constituent_sets {
            // An index past the model's materials names no material, so its
            // elements keep their category's alpha.
            let Some(materials) = set
                .material_indices
                .iter()
                .map(|index| model.materials.get(*index))
                .collect::<Option<Vec<&MaterialInfo>>>()
            else {
                continue;
            };
            // A set of one material whose colour was read is used outright by
            // `single_material` above, alpha included. Every other shape (several
            // materials, or one whose colour was not read) keeps the category's
            // colour and takes the alpha here.
            let used_outright =
                matches!(materials.as_slice(), [material] if material.color_packed.is_some());
            if used_outright {
                continue;
            }
            if let Some(alpha) = all_transparent_alpha(materials) {
                for &element in &set.elements {
                    element_alpha.insert(element, alpha);
                }
            }
        }
        // A member with a single-profile material set whose colour was not read
        // takes the same alpha (RE-105); a set of several profiles cannot name one
        // part, so it keeps the category's opaque material.
        for (index, entity) in model.entities.iter().enumerate() {
            let IfcEntity::BuildingElement {
                material_profile_set_index: Some(set),
                ..
            } = entity
            else {
                continue;
            };
            let Some(profile) = model.material_profile_sets.get(*set).and_then(|set| {
                match set.profiles.as_slice() {
                    [profile] => Some(profile),
                    _ => None,
                }
            }) else {
                continue;
            };
            let Some(material) = model.materials.get(profile.material_index) else {
                continue;
            };
            if material.color_packed.is_some() {
                continue;
            }
            if let Some(alpha) = all_transparent_alpha([material]) {
                element_alpha.entry(index).or_insert(alpha);
            }
        }
        // A layered element whose body is not drawn in layers takes the same
        // opacity from its layer set's materials.
        for (index, entity) in model.entities.iter().enumerate() {
            let IfcEntity::BuildingElement {
                material_layer_set_index: Some(set),
                ..
            } = entity
            else {
                continue;
            };
            let Some(set) = model.material_layer_sets.get(*set) else {
                continue;
            };
            // A layer with no material, or one past the model's, keeps the
            // element at its category's alpha.
            let Some(materials) = set
                .layers
                .iter()
                .map(|layer| {
                    layer
                        .material_index
                        .and_then(|index| model.materials.get(index))
                })
                .collect::<Option<Vec<&MaterialInfo>>>()
            else {
                continue;
            };
            if let Some(alpha) = all_transparent_alpha(materials) {
                element_alpha.entry(index).or_insert(alpha);
            }
        }
        ElementMaterials {
            single_material,
            element_alpha,
        }
    }

    /// The material of an element drawn whole: its own, else its set's single
    /// material, else its category's, at its materials' alpha where they are
    /// all transparent.
    fn element_material<'m>(
        &self,
        model: &IfcModel,
        entity_index: usize,
        ifc_type: &'m str,
        material_index: Option<usize>,
    ) -> MaterialKey<'m> {
        // An index past the model's materials names none, as the STEP
        // writer drops it: in glTF it would point past `materials[]`
        // and make the whole file invalid.
        let own_material = material_index
            .filter(|&index| index < model.materials.len())
            .or_else(|| self.single_material.get(&entity_index).copied());
        match own_material {
            Some(material) => MaterialKey::Model(material),
            None => {
                // Windows and curtain panels already draw in a translucent
                // category colour, and keep it, as rooms keep theirs.
                let alpha = self
                    .element_alpha
                    .get(&entity_index)
                    .copied()
                    .filter(|_| category_colour(ifc_type).1 >= 1.0);
                match alpha {
                    None => MaterialKey::Category(ifc_type),
                    Some(alpha) => MaterialKey::CategoryAlpha(ifc_type, alpha.to_bits()),
                }
            }
        }
    }
}

/// The alpha a body drawn whole takes from the materials it is made of, where
/// every one was read as transparent: the least transparent one's, so no part is
/// drawn fainter than it is (#2109). `None` for no material, for one whose
/// transparency was not read or lies outside 0 to 1, and for one read as
/// opaque: that body keeps its category's alpha.
pub(crate) fn all_transparent_alpha<'a>(
    materials: impl IntoIterator<Item = &'a MaterialInfo>,
) -> Option<f32> {
    let mut alpha: Option<f32> = None;
    for material in materials {
        let transparency = material.transparency.filter(|t| (0.0..=1.0).contains(t))?;
        if transparency <= 0.0 {
            return None;
        }
        let candidate = super::pbr::PbrMaterial::from_material_info(material).alpha;
        alpha = Some(alpha.map_or(candidate, |current: f32| current.max(candidate)));
    }
    alpha.filter(|alpha| *alpha < 1.0)
}

/// Whether the body of `entity` is its saved mesh, or is cut by it (RE-588).
fn is_from_saved_mesh(entity: &IfcEntity) -> bool {
    let IfcEntity::BuildingElement { property_set, .. } = entity else {
        return false;
    };
    let mut properties = property_set.iter().flat_map(|set| &set.properties);
    properties.any(|property| {
        let is_source = ["BodySource", super::wall_columns::WALL_CUT_SOURCE_PROPERTY]
            .contains(&property.name.as_str());
        is_source
            && matches!(&property.value, super::entities::PropertyValue::Text(text)
                if text == super::saved_meshes::SAVED_MESH_BODY_SOURCE)
    })
}

/// Where `entity`'s body came from: its `BodySource` property, else its
/// body's shape.
fn geometry_source(entity: &IfcEntity, body: Option<Body<'_>>) -> GeometrySource {
    let IfcEntity::BuildingElement { property_set, .. } = entity else {
        return GeometrySource::Other;
    };
    let mut source = None;
    let mut profile_resolved = false;
    for property in property_set.iter().flat_map(|set| &set.properties) {
        match (property.name.as_str(), &property.value) {
            ("BodySource", super::entities::PropertyValue::Text(text)) => {
                source = Some(text.as_str())
            }
            ("ProfileResolved", super::entities::PropertyValue::Boolean(true)) => {
                profile_resolved = true
            }
            _ => {}
        }
    }
    match source {
        Some(super::saved_meshes::SAVED_MESH_BODY_SOURCE) => return GeometrySource::SavedMesh,
        // As the export diagnostics count `bounding_box_bodies`: a beam drawn
        // as its record box along its line (RE-328) is still the record box.
        Some(
            super::export_content::RECORD_BBOX_BODY_SOURCE
            | super::export_content::BEAM_BOX_BODY_SOURCE,
        ) if !profile_resolved => return GeometrySource::BoundingBox,
        _ => {}
    }
    fn extruded(shape: &SolidShape) -> bool {
        match shape {
            SolidShape::ExtrudedArea(_) | SolidShape::PlacedExtrusion { .. } => true,
            SolidShape::Compound(shapes) => !shapes.is_empty() && shapes.iter().all(extruded),
            _ => false,
        }
    }
    match body {
        Some(Body::Extrusion(_)) => GeometrySource::Extrusion,
        Some(Body::Solid(shape)) if extruded(shape) => GeometrySource::Extrusion,
        _ => GeometrySource::Other,
    }
}

/// Column-major matrix of `placement`: turn about +Z, then move.
fn placement_matrix(placement: &Placement) -> [f32; 16] {
    let (c, s) = (placement.cos as f32, placement.sin as f32);
    let [tx, ty, tz] = placement.origin.map(|v| v as f32);
    [
        c,
        s,
        0.0,
        0.0,
        if s == 0.0 { 0.0 } else { -s },
        c,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        tx,
        ty,
        tz,
        1.0,
    ]
}

/// Walk `model.entities` as the glTF export draws them, handing `visit` one
/// [`ElementDraw`] per node it writes, in node order (a body drawn per
/// material lists its parts in its one draw).
pub(crate) fn visit_elements<'m>(model: &'m IfcModel, mut visit: impl FnMut(ElementDraw<'m>)) {
    let materials = ElementMaterials::new(model);
    let layers_of = super::body_styles::layers(model);
    // The openings each element is voided by, cut out of its body: neither the
    // GLB nor a mesh handed to a viewer has a void relation to subtract.
    let openings = openings_by_host(model);
    let steps = Steps::new(openings.len());
    // A mesh without its element's openings, or whole and `true` where the cut
    // would pass the work limit.
    let cut = |entity_index: usize, mesh: body_geometry::Mesh| {
        let Some(voids) = openings.get(&entity_index) else {
            return (mesh, false);
        };
        match subtract(&mesh, voids, &steps) {
            Cut::Body(cut) => (cut, false),
            Cut::Untouched => (mesh, false),
            Cut::Stopped => (mesh, true),
        }
    };
    let repeats = super::multistory_stairs::originals(model);
    for (entity_index, ent) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            material_index,
            location_feet,
            rotation_radians,
            extrusion,
            solid_shape,
            ..
        } = ent
        else {
            continue;
        };
        // An opening is a void in its host, not a solid (RE-84).
        if ifc_type == "IFCOPENINGELEMENT" {
            continue;
        }
        let ifc_type = ifc_type.as_str();
        // The copy of a repeated stair names no material of its own.
        let coloured_as = repeats.get(&entity_index).copied().unwrap_or(entity_index);
        let element_id = type_guid.as_deref().and_then(|tag| tag.parse::<u32>().ok());
        let placement = Placement::new(*location_feet, *rotation_radians);
        let body = element_body(ent, &model.representation_maps);
        let provenance = geometry_source(ent, body);
        // The saved mesh has the element's openings already. Cut again, it would lose the faces
        // inside them, which lie on the sides of what is cut out.
        let has_openings = is_from_saved_mesh(ent);
        let cut = |entity_index: usize, mesh: body_geometry::Mesh| {
            if has_openings {
                (mesh, false)
            } else {
                cut(entity_index, mesh)
            }
        };
        let body_matrix = placement_matrix(&placement);
        let draw =
            |geometry, openings_not_cut, drawn, matrix, element_material, parts| ElementDraw {
                entity_index,
                ifc_type,
                name: name.as_str(),
                element_id,
                provenance,
                geometry,
                openings_not_cut,
                drawn,
                matrix,
                element_material,
                parts,
            };
        // RE-53: a layered element is one node per layer, each in its
        // material's colour, all carrying the element's identity.
        let layered = element_id.and_then(|id| model.element_layers.get(&id));
        if let (Some(layers), Some(body)) = (layered, body) {
            let [nx, ny] = layers.exterior_normal;
            let local = [
                nx * placement.cos + ny * placement.sin,
                -nx * placement.sin + ny * placement.cos,
            ];
            let widths: Vec<f64> = layers.layers.iter().map(|l| l.width_feet).collect();
            let meshes = match body {
                Body::Extrusion(extrusion) if layers.stacked => {
                    body_geometry::stacked_extrusion_meshes(extrusion, &widths)
                }
                Body::Extrusion(extrusion) => {
                    body_geometry::layered_extrusion_meshes(extrusion, local, &widths)
                }
                Body::Solid(shape) if !layers.stacked => {
                    body_geometry::layered_stepped_meshes(shape, local, &widths)
                        .or_else(|| body_geometry::one_layer_solid_meshes(shape, local, &widths))
                }
                _ => None,
            };
            let meshes: Option<Vec<(body_geometry::Mesh, bool)>> = match meshes {
                Some(meshes) => {
                    let cut = meshes.into_iter().map(|mesh| cut(entity_index, mesh));
                    Some(cut.collect())
                }
                None => layers_of.get(&entity_index).and_then(|own| {
                    let solids =
                        own.solids_of_cut_wall(extrusion.as_ref(), solid_shape.as_ref())?;
                    let mut meshes = vec![body_geometry::Mesh::default(); widths.len()];
                    for (layer, solid) in &solids {
                        let mesh = body_geometry::body_mesh(Body::Solid(solid))?;
                        meshes.get_mut(*layer)?.append(mesh);
                    }
                    let cut = meshes.into_iter().map(|mesh| cut(entity_index, mesh));
                    Some(cut.collect())
                }),
            };
            if let Some(meshes) = meshes {
                let openings_not_cut = meshes.iter().any(|(_, stopped)| *stopped);
                for ((mesh, _), band) in meshes.into_iter().zip(&layers.layers) {
                    let Some(mesh) = MeshData::new(mesh) else {
                        continue;
                    };
                    let material = match band.color_packed {
                        Some(packed) => {
                            let rgb = ((packed & 0xff) << 16)
                                | (packed & 0xff00)
                                | ((packed >> 16) & 0xff);
                            let alpha = (1.0 - band.transparency.clamp(0.0, 1.0)) as f32;
                            MaterialKey::Layer(rgb, alpha.to_bits())
                        }
                        None => MaterialKey::Category(ifc_type),
                    };
                    visit(draw(
                        Some(DrawGeometry::Mesh(mesh)),
                        openings_not_cut,
                        true,
                        body_matrix,
                        None,
                        vec![DrawPart {
                            span: None,
                            material,
                        }],
                    ));
                }
                continue;
            }
        }
        // (geometry, matrix, the body's runs of triangles by material: empty
        // for one material over the whole body, whether its openings are left in)
        let drawn: Option<(DrawGeometry, [f32; 16], Vec<MaterialRun>, bool)> = match body {
            Some(Body::Extrusion(ex))
                if ex.profile_override.is_none()
                    && !openings.contains_key(&entity_index)
                    && [ex.width_feet, ex.depth_feet, ex.height_feet]
                        .iter()
                        .all(|v| v.is_finite() && *v > 0.0) =>
            {
                let (c, s) = (placement.cos as f32, placement.sin as f32);
                let [tx, ty, tz] = placement.origin.map(|v| v as f32);
                let (sx, sy, sz) = (
                    ex.width_feet as f32,
                    ex.depth_feet as f32,
                    ex.height_feet as f32,
                );
                // Translate · rotate about Z · scale the unit cube, whose
                // base sits half its height below its centre.
                Some((
                    DrawGeometry::UnitCube,
                    [
                        c * sx,
                        s * sx,
                        0.0,
                        0.0,
                        if s == 0.0 { 0.0 } else { -s * sy },
                        c * sy,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        sz,
                        0.0,
                        tx,
                        ty,
                        tz + sz * 0.5,
                        1.0,
                    ],
                    Vec::new(),
                    false,
                ))
            }
            Some(body) => body_geometry::body_mesh(body).and_then(|mesh| {
                // #2112, #2426 option 2: a body whose parts name materials is
                // drawn part by part, each part in its own material's alpha.
                // Its runs are of its triangles as read, so a body drawn in
                // parts is not cut.
                let (mesh, runs, stopped) = match model.part_materials.get(&coloured_as) {
                    Some(runs) => {
                        let mut mesh = mesh;
                        let runs = order_by_material(&mut mesh, runs);
                        (mesh, runs, false)
                    }
                    None => {
                        let (mesh, stopped) = cut(entity_index, mesh);
                        (mesh, Vec::new(), stopped)
                    }
                };
                let mesh = MeshData::new(mesh)?;
                Some((DrawGeometry::Mesh(mesh), body_matrix, runs, stopped))
            }),
            None => None,
        };
        let Some((geometry, matrix, runs, openings_not_cut)) = drawn else {
            visit(draw(None, false, false, body_matrix, None, Vec::new()));
            continue;
        };
        // The one place every element's transform reaches the file: a matrix
        // that is not finite is drawn as no geometry, as positions that are
        // not finite are, whatever upstream made it (#1845).
        if !matrix.iter().all(|v| v.is_finite()) {
            visit(draw(
                Some(geometry),
                openings_not_cut,
                false,
                matrix,
                None,
                Vec::new(),
            ));
            continue;
        }
        let material = materials.element_material(model, coloured_as, ifc_type, *material_index);
        let parts = if runs.is_empty() {
            vec![DrawPart {
                span: None,
                material: material.clone(),
            }]
        } else {
            // A part whose style names a material takes it, at its alpha; a
            // part that names none keeps the element's, drawn opaque in its
            // category's colour where that is see-through (a window's).
            let blended = material_for(&material, model).alpha_mode.as_deref() == Some("BLEND");
            runs.iter()
                .map(|run| DrawPart {
                    span: Some((run.first, run.count)),
                    material: match run.material {
                        Some(m) if m < model.materials.len() => MaterialKey::Model(m),
                        _ if blended => MaterialKey::OpaqueCategory(ifc_type),
                        _ => material.clone(),
                    },
                })
                .collect()
        };
        visit(draw(
            Some(geometry),
            openings_not_cut,
            true,
            matrix,
            Some(material),
            parts,
        ));
    }
}

/// A span of a body's triangles drawn in one material (#2112): `material` is
/// the model material its parts' render style names, `None` for the element's
/// own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MaterialRun {
    pub first: usize,
    pub count: usize,
    pub material: Option<usize>,
}

/// Reorder `mesh`'s triangles part by part into one span per material its parts
/// name (each part's triangles and material,
/// [`super::IfcModel::part_materials`]), and return the spans. Empty, and
/// `mesh` left as it was, when the runs do not cover its triangles exactly or
/// no part names a material (all parts keep the element's own). A body whose
/// parts all name one material is one span in that material (#2426 option 2).
pub(crate) fn order_by_material(
    mesh: &mut body_geometry::Mesh,
    runs: &[super::PartRun],
) -> Vec<MaterialRun> {
    let total: usize = runs.iter().map(|run| run.triangles).sum();
    // A face set is drawn two-sided: its triangles, then each again wound the
    // other way, in the same order (`body_geometry::solid_mesh`).
    let copies = if total == 0 {
        0
    } else if mesh.triangles.len() == total {
        1
    } else if mesh.triangles.len() == 2 * total {
        2
    } else {
        0
    };
    if copies == 0 {
        return Vec::new();
    }
    let mut groups: BTreeMap<Option<usize>, Vec<[u32; 3]>> = Default::default();
    for copy in 0..copies {
        let mut at = copy * total;
        for run in runs {
            groups
                .entry(run.material_index)
                .or_default()
                .extend_from_slice(&mesh.triangles[at..at + run.triangles]);
            at += run.triangles;
        }
    }
    if groups.len() == 1 && groups.contains_key(&None) {
        return Vec::new();
    }
    let mut triangles = Vec::with_capacity(total * copies);
    let mut spans = Vec::with_capacity(groups.len());
    for (material, group) in groups {
        spans.push(MaterialRun {
            first: triangles.len(),
            count: group.len(),
            material,
        });
        triangles.extend(group);
    }
    mesh.triangles = triangles;
    spans
}
