//! glTF 2.0 exporter — dep-free binary GLB emission.
//!
//! Produces a `.glb` file ready to load into Three.js, BabylonJS,
//! Blender, or any glTF 2.0 viewer. Each `BuildingElement` is drawn as the
//! body the STEP writer gives it ([`super::body_geometry`]), at its
//! `location_feet` turned by its `rotation_radians`. A plain rectangular
//! extrusion shares one unit cube, scaled by its node's matrix; every
//! other body (a sketched profile, a steel section, a swept or revolved
//! solid, a brep) has its own mesh, whose positions and indices are in the
//! binary buffer once however many elements have the same. An element with
//! no body gets a node with no mesh. Each element gets a material drawn from
//! `PbrMaterial::from_material_info`, and each material says in its
//! `extras` whether its colour, and its alpha, are the file's or rvt-rs's
//! ([`MaterialExtras`]).
//! A view's visibility and graphics overrides are not read: Revit's own IFC
//! export does not apply them either.
//!
//! Element nodes are in the model's frame, feet with +Z up. glTF is
//! metres with +Y up, so they hang under one root node whose matrix
//! ([`Z_UP_FEET_TO_Y_UP_METRES`]) converts; without it every model lay on
//! its side, ten times too large, in any glTF viewer.
//!
//! GLB file layout (per the glTF 2.0 spec):
//!
//! ```text
//! [u32 magic=0x46546C67 "glTF"] [u32 version=2] [u32 total_length]
//! [u32 json_chunk_length] [u32 chunk_type=0x4E4F534A "JSON"]
//! [json_chunk_length bytes UTF-8 JSON, padded to 4-byte boundary with 0x20]
//! [u32 bin_chunk_length] [u32 chunk_type=0x004E4942 "BIN\0"]
//! [bin_chunk_length bytes binary buffer, padded to 4-byte with 0x00]
//! ```
// Tracker: VW1-04, VW1-06.

use super::element_meshes::{DrawGeometry, MaterialKey, MeshData, visit_elements};
use super::pbr::PbrMaterial;
use super::{IfcModel, MaterialInfo};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

/// Top-level glTF 2.0 JSON document.
///
/// Matches the glTF spec field names exactly (camelCase) so the
/// serialized JSON is a valid glTF file.
// Tracker: VW1-04.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GltfDocument {
    pub asset: Asset,
    pub scene: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Scene>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Node>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub meshes: Vec<Mesh>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<Material>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buffers: Vec<Buffer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[serde(rename = "bufferViews")]
    pub buffer_views: Vec<BufferView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessors: Vec<Accessor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Asset {
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generator: Option<String>,
}

impl Default for Asset {
    fn default() -> Self {
        Self {
            version: "2.0".into(),
            generator: Some("rvt-rs VW1-04".into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub nodes: Vec<usize>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<usize>,
    /// 16-element column-major transformation matrix. `None` =
    /// identity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matrix: Option<[f32; 16]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<usize>,
    /// Application-specific payload. glTF loaders surface this as
    /// the object's `userData`, which is how the viewer maps a
    /// picked mesh back to its entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extras: Option<NodeExtras>,
}

/// Identity the viewer needs on every drawable node: the
/// `model.entities` index behind it and its IFC type. The viewer
/// reads these as `userData.entityIndex` / `userData.ifcType` to
/// drive picking, selection highlight, and category visibility —
/// all three of which were inert while the nodes carried no
/// extras at all.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeExtras {
    #[serde(rename = "entityIndex")]
    pub entity_index: usize,
    #[serde(rename = "ifcType")]
    pub ifc_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mesh {
    pub primitives: Vec<Primitive>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Primitive {
    pub attributes: std::collections::BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub indices: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<usize>,
    /// 4 = triangle list (the default per the glTF spec).
    #[serde(default)]
    pub mode: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Material {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(rename = "pbrMetallicRoughness")]
    pub pbr_metallic_roughness: PbrMetallicRoughness,
    #[serde(default, rename = "doubleSided")]
    pub double_sided: bool,
    #[serde(default, rename = "alphaMode", skip_serializing_if = "Option::is_none")]
    pub alpha_mode: Option<String>,
    /// Where the base colour and its alpha come from (#1812).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extras: Option<MaterialExtras>,
}

/// Where a material's colour and its alpha come from, each [`SOURCE_FILE`] or
/// [`SOURCE_RVT_RS`]. glTF loaders surface it as the material's `userData`.
/// A consumer that stores colour or opacity as the model's data keeps only
/// what is marked `"file"`. Metallic and roughness are always rvt-rs's,
/// guessed from the material's name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaterialExtras {
    /// `"file"` where the base colour is the Revit material's own (RE-53), and
    /// `"rvt-rs"` where rvt-rs chose it: the category colour
    /// ([`category_colour`]) an element with no material of its own is drawn
    /// in, or the grey of a material whose colour was not read.
    #[serde(rename = "colourSource")]
    pub colour_source: String,
    /// `"file"` where the alpha is one minus the Revit material's own
    /// transparency, on a category's colour too where every material an element
    /// is made of is transparent (the least transparent one's, #2109), and
    /// `"rvt-rs"` where rvt-rs chose it: a category's, or the opaque 1 of a
    /// material whose transparency was not read, whether or not its colour was.
    #[serde(rename = "alphaSource")]
    pub alpha_source: String,
}

/// A [`MaterialExtras`] value read from the file.
pub const SOURCE_FILE: &str = "file";
/// A [`MaterialExtras`] value rvt-rs chose.
pub const SOURCE_RVT_RS: &str = "rvt-rs";

fn sources(colour: &str, alpha: &str) -> Option<MaterialExtras> {
    Some(MaterialExtras {
        colour_source: colour.into(),
        alpha_source: alpha.into(),
    })
}

fn read_or_chosen(read: bool) -> &'static str {
    if read { SOURCE_FILE } else { SOURCE_RVT_RS }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PbrMetallicRoughness {
    /// `[r, g, b, a]` linear 0-1.
    #[serde(rename = "baseColorFactor")]
    pub base_color_factor: [f32; 4],
    #[serde(rename = "metallicFactor")]
    pub metallic_factor: f32,
    #[serde(rename = "roughnessFactor")]
    pub roughness_factor: f32,
}

impl Default for PbrMetallicRoughness {
    fn default() -> Self {
        Self {
            base_color_factor: [0.75, 0.75, 0.75, 1.0],
            metallic_factor: 0.0,
            roughness_factor: 0.6,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Buffer {
    #[serde(rename = "byteLength")]
    pub byte_length: usize,
    /// `None` = embedded in the GLB binary chunk (the common case
    /// for single-file .glb output).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BufferView {
    pub buffer: usize,
    #[serde(rename = "byteOffset", default)]
    pub byte_offset: usize,
    #[serde(rename = "byteLength")]
    pub byte_length: usize,
    /// glTF target: 34962 = ARRAY_BUFFER (vertex attrs),
    /// 34963 = ELEMENT_ARRAY_BUFFER (indices). `None` for
    /// unspecified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Accessor {
    #[serde(rename = "bufferView")]
    pub buffer_view: usize,
    #[serde(rename = "byteOffset", default)]
    pub byte_offset: usize,
    /// 5120..5126 per glTF component-type enum:
    /// 5120=i8, 5121=u8, 5122=i16, 5123=u16, 5125=u32, 5126=f32.
    #[serde(rename = "componentType")]
    pub component_type: u32,
    pub count: usize,
    /// `"SCALAR"`, `"VEC2"`, `"VEC3"`, `"VEC4"`, `"MAT4"`, etc.
    #[serde(rename = "type")]
    pub type_: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub max: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub min: Vec<f32>,
}

/// Unit-cube vertex positions ([-0.5, 0.5]³, 24 verts — 4 per
/// face for correct per-face normals). Shared across every
/// element in the first-pass export.
fn unit_cube_vertices() -> [f32; 24 * 3] {
    // 6 faces × 4 verts × 3 coords.
    let h = 0.5_f32;
    [
        // +X face
        h, -h, -h, h, h, -h, h, h, h, h, -h, h, // -X face
        -h, -h, h, -h, h, h, -h, h, -h, -h, -h, -h, // +Y face
        -h, h, -h, -h, h, h, h, h, h, h, h, -h, // -Y face
        h, -h, -h, h, -h, h, -h, -h, h, -h, -h, -h, // +Z face
        -h, -h, h, h, -h, h, h, h, h, -h, h, h, // -Z face
        -h, -h, -h, -h, h, -h, h, h, -h, h, -h, -h,
    ]
}

fn unit_cube_indices() -> [u16; 36] {
    // 2 triangles per face.
    [
        0, 1, 2, 0, 2, 3, // +X
        4, 5, 6, 4, 6, 7, // -X
        8, 9, 10, 8, 10, 11, // +Y
        12, 13, 14, 12, 14, 15, // -Y
        16, 17, 18, 16, 18, 19, // +Z
        20, 21, 22, 20, 22, 23, // -Z
    ]
}

/// Column-major matrix taking the model's frame (feet, +Z up) to glTF's
/// (metres, +Y up): model `(x, y, z)` feet is glTF `(x, z, -y)` metres.
pub const Z_UP_FEET_TO_Y_UP_METRES: [f32; 16] = [
    0.3048, 0.0, 0.0, 0.0, // model X stays X
    0.0, 0.0, -0.3048, 0.0, // model Y is glTF -Z
    0.0, 0.3048, 0.0, 0.0, // model Z (up) is glTF Y (up)
    0.0, 0.0, 0.0, 1.0,
];

/// Build a glTF document + binary buffer from an `IfcModel`
///. Returns `(document, binary_buffer)` — wire into
/// [`write_glb`] for a single-file `.glb` output.
///
/// Every `BuildingElement` becomes a node carrying its entity index and
/// IFC type, a child of the root node that converts the model's frame to
/// glTF's. Its mesh is its body in element-local feet, and its matrix
/// its placement: the shared unit cube scaled, turned and moved for a
/// plain rectangular extrusion, a per-element mesh turned and moved for
/// any other body, and no mesh for an element with none.
/// The elements and their meshes are the ones
/// [`super::element_meshes::for_each_element_mesh`] visits: both walk
/// `model.entities` the same way.
// Tracker: VW1-04.
pub fn build_gltf(model: &IfcModel) -> (GltfDocument, Vec<u8>) {
    let mut bin = Vec::<u8>::new();
    let mut doc = GltfDocument::default();

    // Binary layout:
    //   [positions: 24 * VEC3 f32 = 288 bytes]
    //   [indices: 36 * u16 = 72 bytes → pad to 4-aligned = 72]
    let positions = unit_cube_vertices();
    let pos_bytes = bytemuck_cast_f32(&positions);
    let pos_offset = 0;
    let pos_len = pos_bytes.len();
    bin.extend_from_slice(&pos_bytes);
    pad_to_4(&mut bin);

    let indices = unit_cube_indices();
    let idx_bytes = bytemuck_cast_u16(&indices);
    let idx_offset = bin.len();
    let idx_len = idx_bytes.len();
    bin.extend_from_slice(&idx_bytes);
    pad_to_4(&mut bin);

    // BufferView 0: positions.
    doc.buffer_views.push(BufferView {
        buffer: 0,
        byte_offset: pos_offset,
        byte_length: pos_len,
        target: Some(34962), // ARRAY_BUFFER
    });
    // BufferView 1: indices.
    doc.buffer_views.push(BufferView {
        buffer: 0,
        byte_offset: idx_offset,
        byte_length: idx_len,
        target: Some(34963), // ELEMENT_ARRAY_BUFFER
    });

    // Accessor 0: POSITION (VEC3 f32, 24 verts).
    doc.accessors.push(Accessor {
        buffer_view: 0,
        byte_offset: 0,
        component_type: 5126, // f32
        count: 24,
        type_: "VEC3".into(),
        min: vec![-0.5, -0.5, -0.5],
        max: vec![0.5, 0.5, 0.5],
    });
    // Accessor 1: indices (SCALAR u16, 36 indices).
    doc.accessors.push(Accessor {
        buffer_view: 1,
        byte_offset: 0,
        component_type: 5123, // u16
        count: 36,
        type_: "SCALAR".into(),
        ..Accessor {
            buffer_view: 0,
            byte_offset: 0,
            component_type: 0,
            count: 0,
            type_: String::new(),
            max: Vec::new(),
            min: Vec::new(),
        }
    });

    // Materials — one per model.materials entry via PbrMaterial.
    doc.materials
        .extend(model.materials.iter().map(model_material));

    // Materials the export makes, after the model's own, each made once:
    // a category's colour for an element with no material of its own; the
    // same at the alpha of a body made only of transparent materials (#2109),
    // keyed by category and alpha bits so two elements in one category cannot
    // overwrite each other, and opaque for the opaque parts of a body whose
    // category draws translucent (#2112); a layer's colour (RE-53).
    let mut category_materials: std::collections::BTreeMap<String, usize> = Default::default();
    let mut category_alpha_materials: std::collections::BTreeMap<(String, u32), usize> =
        Default::default();
    let mut layer_materials: std::collections::BTreeMap<(u32, u32), usize> = Default::default();
    let mut material_index = |doc: &mut GltfDocument, key: &MaterialKey<'_>| -> usize {
        let make = || {
            doc.materials.push(material_for(key, model));
            doc.materials.len() - 1
        };
        match key {
            MaterialKey::Model(index) => *index,
            MaterialKey::Category(ifc_type) => *category_materials
                .entry((*ifc_type).to_owned())
                .or_insert_with(make),
            MaterialKey::CategoryAlpha(ifc_type, alpha) => *category_alpha_materials
                .entry(((*ifc_type).to_owned(), *alpha))
                .or_insert_with(make),
            MaterialKey::OpaqueCategory(ifc_type) => *category_alpha_materials
                .entry(((*ifc_type).to_owned(), 1.0f32.to_bits()))
                .or_insert_with(make),
            MaterialKey::Layer(rgb, alpha) => {
                *layer_materials.entry((*rgb, *alpha)).or_insert_with(make)
            }
        }
    };

    // Per-element: a node carrying the entity's identity, with the shared
    // cube or its own mesh, as `visit_elements` lists them.
    let mut scene_nodes: Vec<usize> = Vec::new();
    let mut meshes = WrittenMeshes::default();
    visit_elements(model, |draw| {
        let extras = || {
            Some(NodeExtras {
                entity_index: draw.entity_index,
                ifc_type: draw.ifc_type.to_owned(),
            })
        };
        let name = || Some(draw.name.to_owned());
        let mesh_name = || {
            Some(if draw.openings_not_cut {
                format!("{}{OPENINGS_NOT_CUT}", draw.name)
            } else {
                draw.name.to_owned()
            })
        };
        // The positions' accessor and, but for the unit cube, the indices' view.
        let accessors = match &draw.geometry {
            None => None,
            Some(DrawGeometry::UnitCube) => Some((0, None)),
            Some(DrawGeometry::Mesh(mesh)) => {
                let (position, view) = meshes.push(&mut doc, &mut bin, mesh);
                Some((position, Some((view, mesh.triangles.len()))))
            }
        };
        let (mesh, matrix) = match accessors {
            Some((position, indices)) if draw.drawn => {
                if let Some(key) = &draw.element_material {
                    material_index(&mut doc, key);
                }
                let mut attributes = std::collections::BTreeMap::new();
                attributes.insert("POSITION".into(), position);
                // One primitive per part over the shared positions, each
                // reading its own span of the body's indices.
                let primitives: Vec<Primitive> = draw
                    .parts
                    .iter()
                    .map(|part| {
                        let accessor_index = match indices {
                            None => 1,
                            Some((view, triangles)) => {
                                let span = part.span.unwrap_or((0, triangles));
                                meshes.indices(&mut doc, view, span)
                            }
                        };
                        Primitive {
                            attributes: attributes.clone(),
                            indices: Some(accessor_index),
                            material: Some(material_index(&mut doc, &part.material)),
                            mode: 4, // TRIANGLES
                        }
                    })
                    .collect();
                // One node per part, as a layered element is drawn (RE-53),
                // each carrying the element's identity: the viewer picks and
                // hides an element by the node a mesh hangs on. The parts
                // after the first come first; the first is the element's own
                // node, below.
                let mut primitives = primitives.into_iter();
                let first = primitives.next();
                for primitive in primitives {
                    let mesh_idx = doc.meshes.len();
                    doc.meshes.push(Mesh {
                        primitives: vec![primitive],
                        name: mesh_name(),
                    });
                    let node_idx = doc.nodes.len();
                    doc.nodes.push(Node {
                        name: name(),
                        mesh: Some(mesh_idx),
                        matrix: Some(draw.matrix),
                        children: Vec::new(),
                        extras: extras(),
                    });
                    scene_nodes.push(node_idx);
                }
                let mesh_idx = doc.meshes.len();
                doc.meshes.push(Mesh {
                    primitives: first.into_iter().collect(),
                    name: mesh_name(),
                });
                (Some(mesh_idx), Some(draw.matrix))
            }
            _ => (None, None),
        };
        let node_idx = doc.nodes.len();
        doc.nodes.push(Node {
            name: name(),
            mesh,
            matrix,
            children: Vec::new(),
            extras: extras(),
        });
        scene_nodes.push(node_idx);
    });

    // Buffer (singular — GLB embeds the whole bin chunk as buffer 0).
    doc.buffers.push(Buffer {
        byte_length: bin.len(),
        uri: None,
    });
    let root = doc.nodes.len();
    doc.nodes.push(Node {
        name: Some("model".into()),
        mesh: None,
        matrix: Some(Z_UP_FEET_TO_Y_UP_METRES),
        children: scene_nodes,
        extras: None,
    });
    doc.scenes.push(Scene { nodes: vec![root] });
    doc.scene = Some(0);

    (doc, bin)
}

/// What the mesh's name ends with where a body is drawn whole because cutting
/// its openings out would take more work than one body may (#2341). No model
/// measured has such a body; a file built to make a reader work without end
/// does, and the GLB says so rather than leave the openings out quietly.
pub const OPENINGS_NOT_CUT: &str = " (openings not cut: past the work limit)";

/// How many elements of `document` are drawn whole for [`OPENINGS_NOT_CUT`].
pub fn bodies_not_cut(document: &GltfDocument) -> usize {
    document
        .nodes
        .iter()
        .filter_map(|node| {
            let name = document.meshes.get(node.mesh?)?.name.as_deref()?;
            let element = node.extras.as_ref()?.entity_index;
            name.ends_with(OPENINGS_NOT_CUT).then_some(element)
        })
        .collect::<BTreeSet<_>>()
        .len()
}

/// The sRGB colour, and the alpha, an element with no material of its own
/// is drawn in: its category's, from the viewer design system's gray, blue,
/// red, green and amber ramps, in the hues of the plan's palette
/// ([`super::sheet`]). Blue-6 is left to the viewer's selection highlight.
/// Glass-like categories are translucent, and spaces faint enough not to
/// hide the building they fill. None of it is read from the file: the GLB
/// marks both the colour and the alpha of these materials `"rvt-rs"`
/// ([`MaterialExtras`]).
pub fn category_colour(ifc_type: &str) -> (u32, f32) {
    match ifc_type {
        "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCCURTAINWALL" => (0xCDCED0, 1.0),
        "IFCSLAB" | "IFCROOF" | "IFCCOVERING" => (0x909398, 1.0),
        "IFCDOOR" => (0xF59E0B, 1.0),
        "IFCWINDOW" | "IFCPLATE" => (0x8FC1FF, 0.45),
        "IFCCOLUMN" => (0xDC2626, 1.0),
        "IFCBEAM" | "IFCMEMBER" => (0xF87171, 1.0),
        "IFCSTAIR" | "IFCSTAIRFLIGHT" | "IFCRAILING" | "IFCRAMP" | "IFCRAMPFLIGHT" => {
            (0x92400E, 1.0)
        }
        "IFCFURNITURE" | "IFCFURNISHINGELEMENT" | "IFCSYSTEMFURNITUREELEMENT" => (0x16A34A, 1.0),
        "IFCSPACE" => (0x3D94FF, 0.12),
        _ => (0xB2B4B8, 1.0),
    }
}

/// The glTF material of one of the model's own materials, via PbrMaterial.
fn model_material(m: &MaterialInfo) -> Material {
    let pbr = PbrMaterial::from_material_info(m);
    Material {
        name: Some(m.name.clone()),
        pbr_metallic_roughness: PbrMetallicRoughness {
            base_color_factor: [
                pbr.base_color_rgb[0],
                pbr.base_color_rgb[1],
                pbr.base_color_rgb[2],
                pbr.alpha,
            ],
            metallic_factor: pbr.metallic,
            roughness_factor: pbr.roughness,
        },
        double_sided: pbr.double_sided,
        alpha_mode: if pbr.alpha < 1.0 {
            Some("BLEND".into())
        } else {
            None
        },
        // A walker-decoded material reads its colour and its transparency
        // from two fields, so either may be read without the other.
        extras: sources(
            read_or_chosen(m.color_packed.is_some()),
            read_or_chosen(m.transparency.is_some()),
        ),
    }
}

/// The glTF material `key` names. `MaterialKey::Model` must index
/// `model.materials`.
pub(crate) fn material_for(key: &MaterialKey<'_>, model: &IfcModel) -> Material {
    match key {
        MaterialKey::Model(index) => model_material(&model.materials[*index]),
        MaterialKey::Category(ifc_type) => category_material(ifc_type),
        MaterialKey::CategoryAlpha(ifc_type, alpha) => {
            transparent_category_material(ifc_type, f32::from_bits(*alpha))
        }
        MaterialKey::OpaqueCategory(ifc_type) => opaque_category_material(ifc_type),
        MaterialKey::Layer(rgb, alpha) => colour_material(
            format!("Layer {rgb:06x}"),
            *rgb,
            f32::from_bits(*alpha),
            SOURCE_FILE,
        ),
    }
}

/// The material a category's colour makes, named for the category.
fn category_material(ifc_type: &str) -> Material {
    let (rgb, alpha) = category_colour(ifc_type);
    colour_material(format!("Category {ifc_type}"), rgb, alpha, SOURCE_RVT_RS)
}

/// A material of one sRGB colour (`0xRRGGBB`) and alpha, both from `source`.
/// glTF base colours are linear, so the colour is linearised.
fn colour_material(name: String, rgb: u32, alpha: f32, source: &str) -> Material {
    let linear = |shift: u32| {
        let c = ((rgb >> shift) & 0xff) as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Material {
        name: Some(name),
        pbr_metallic_roughness: PbrMetallicRoughness {
            base_color_factor: [linear(16), linear(8), linear(0), alpha],
            metallic_factor: 0.0,
            roughness_factor: 0.8,
        },
        double_sided: alpha < 1.0,
        alpha_mode: (alpha < 1.0).then(|| "BLEND".into()),
        extras: sources(source, source),
    }
}

/// A category's colour at the alpha of the transparent materials an element is
/// made of ([`all_transparent_alpha`]): the colour is rvt-rs's, the alpha one
/// minus a Revit material's own transparency, so the two are marked apart.
fn transparent_category_material(ifc_type: &str, alpha: f32) -> Material {
    let (rgb, _) = category_colour(ifc_type);
    let mut material = colour_material(
        format!("Category {ifc_type} transparent"),
        rgb,
        alpha,
        SOURCE_RVT_RS,
    );
    material.extras = sources(SOURCE_RVT_RS, SOURCE_FILE);
    material
}

/// A category's colour at full alpha, for the opaque parts of an element whose
/// category draws translucent (a window's frame, #2112).
fn opaque_category_material(ifc_type: &str) -> Material {
    let (rgb, _) = category_colour(ifc_type);
    colour_material(
        format!("Category {ifc_type} opaque"),
        rgb,
        1.0,
        SOURCE_RVT_RS,
    )
}

/// The meshes in the binary buffer so far. Two elements of one type that stand the same way
/// have the same mesh, and it's in the buffer once for all of them.
#[derive(Default)]
struct WrittenMeshes {
    /// The meshes by a hash of their numbers.
    by_hash: HashMap<u64, WrittenMesh>,
    /// The accessor of each span of indices, by their view, first triangle and triangle count.
    spans: HashMap<(usize, usize, usize), usize>,
}

/// One mesh in the binary buffer.
struct WrittenMesh {
    position: usize,
    index_view: usize,
    position_offset: usize,
    index_offset: usize,
}

impl WrittenMeshes {
    /// `mesh` in the binary buffer as f32 positions and u32 indices, with a buffer view for
    /// each. Returns the `POSITION` accessor and the view of the indices, those of an equal
    /// mesh where the buffer has one. [`MeshData`] holds only meshes that can be written: not
    /// empty, within `u32` indexing, finite.
    fn push(
        &mut self,
        doc: &mut GltfDocument,
        bin: &mut Vec<u8>,
        mesh: &MeshData,
    ) -> (usize, usize) {
        let positions = bytemuck_cast_f32(&mesh.positions);
        let indices: Vec<u8> = mesh
            .indices()
            .iter()
            .flat_map(|i| i.to_le_bytes())
            .collect();
        let mut hasher = DefaultHasher::new();
        positions.hash(&mut hasher);
        indices.hash(&mut hasher);
        let key = hasher.finish();
        if let Some(written) = self.by_hash.get(&key) {
            let holds =
                |offset: usize, bytes: &[u8]| bin.get(offset..offset + bytes.len()) == Some(bytes);
            // The two follow each other, so the indices' offset says how long the positions are.
            if written.index_offset - written.position_offset == positions.len()
                && doc.buffer_views[written.index_view].byte_length == indices.len()
                && holds(written.position_offset, &positions)
                && holds(written.index_offset, &indices)
            {
                return (written.position, written.index_view);
            }
        }

        let position_offset = bin.len();
        bin.extend_from_slice(&positions);
        let position_view = doc.buffer_views.len();
        doc.buffer_views.push(BufferView {
            buffer: 0,
            byte_offset: position_offset,
            byte_length: positions.len(),
            target: Some(34962), // ARRAY_BUFFER
        });
        pad_to_4(bin);
        let index_offset = bin.len();
        bin.extend_from_slice(&indices);
        let index_view = doc.buffer_views.len();
        doc.buffer_views.push(BufferView {
            buffer: 0,
            byte_offset: index_offset,
            byte_length: indices.len(),
            target: Some(34963), // ELEMENT_ARRAY_BUFFER
        });
        pad_to_4(bin);

        let position = doc.accessors.len();
        doc.accessors.push(Accessor {
            buffer_view: position_view,
            byte_offset: 0,
            component_type: 5126, // f32
            count: mesh.vertex_count(),
            type_: "VEC3".into(),
            min: mesh.min.to_vec(),
            max: mesh.max.to_vec(),
        });
        self.by_hash.entry(key).or_insert(WrittenMesh {
            position,
            index_view,
            position_offset,
            index_offset,
        });
        (position, index_view)
    }

    /// The accessor of `span`, a first triangle and a count, of the indices in `view`.
    fn indices(
        &mut self,
        doc: &mut GltfDocument,
        view: usize,
        (first, count): (usize, usize),
    ) -> usize {
        *self.spans.entry((view, first, count)).or_insert_with(|| {
            doc.accessors.push(Accessor {
                buffer_view: view,
                byte_offset: first * 12,
                component_type: 5125, // u32
                count: count * 3,
                type_: "SCALAR".into(),
                min: Vec::new(),
                max: Vec::new(),
            });
            doc.accessors.len() - 1
        })
    }
}

/// Write a GLB (binary glTF) file to `out` given a JSON document
/// + binary buffer.
///
/// Spec reference: <https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#glb-file-format-specification>
// Tracker: VW1-04.
pub fn write_glb(doc: &GltfDocument, bin: &[u8], out: &mut Vec<u8>) {
    let json_text = serde_json::to_string(doc).expect("serialize glTF doc");
    let mut json_bytes = json_text.into_bytes();
    // Pad JSON chunk to 4-byte boundary with ASCII space (per spec).
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let mut bin_padded = bin.to_vec();
    while !bin_padded.len().is_multiple_of(4) {
        bin_padded.push(0);
    }

    // Header: 12 bytes (magic + version + total length).
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin_padded.len();
    out.extend_from_slice(&0x4654_6C67_u32.to_le_bytes()); // "glTF"
    out.extend_from_slice(&2_u32.to_le_bytes()); // version
    out.extend_from_slice(&(total_len as u32).to_le_bytes());

    // JSON chunk.
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);

    // BIN chunk.
    out.extend_from_slice(&(bin_padded.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942_u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin_padded);
}

/// [`write_glb`] to any writer: the header, the JSON chunk and the binary
/// chunk go out in turn from where they are, so the binary buffer is neither
/// copied to be padded nor copied again into a `Vec` beside itself. The bytes
/// are the ones [`write_glb`] writes. A GLB whose length does not fit the
/// format's 32-bit lengths is an error here and not a file with a wrapped
/// length.
///
/// # Errors
///
/// The writer's error, or `InvalidInput` for a document that does not
/// serialize or a GLB over 4 GiB.
// Tracker: VW1-04.
pub fn write_glb_to<W: std::io::Write>(
    doc: &GltfDocument,
    bin: &[u8],
    out: &mut W,
) -> std::io::Result<()> {
    let json_text = serde_json::to_string(doc).map_err(std::io::Error::other)?;
    // The JSON chunk is padded with ASCII spaces and the binary chunk with
    // zeros, to 4-byte boundaries (per spec).
    let json_pad = (4 - json_text.len() % 4) % 4;
    let bin_pad = (4 - bin.len() % 4) % 4;
    let json_len = json_text.len() + json_pad;
    let bin_len = bin.len() + bin_pad;
    let too_long = |_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "a GLB is limited to 4 GiB by the 32-bit lengths of its format",
        )
    };
    let total_len = u32::try_from(12 + 8 + json_len + 8 + bin_len).map_err(too_long)?;
    // Header: 12 bytes (magic + version + total length).
    out.write_all(&0x4654_6C67_u32.to_le_bytes())?; // "glTF"
    out.write_all(&2_u32.to_le_bytes())?; // version
    out.write_all(&total_len.to_le_bytes())?;
    // JSON chunk. Its length is below the total, which fits.
    out.write_all(&(json_len as u32).to_le_bytes())?;
    out.write_all(&0x4E4F_534A_u32.to_le_bytes())?; // "JSON"
    out.write_all(json_text.as_bytes())?;
    out.write_all(&b"   "[..json_pad])?;
    // BIN chunk.
    out.write_all(&(bin_len as u32).to_le_bytes())?;
    out.write_all(&0x004E_4942_u32.to_le_bytes())?; // "BIN\0"
    out.write_all(bin)?;
    out.write_all(&[0_u8; 3][..bin_pad])
}

/// One-call convenience: `IfcModel` → GLB bytes.
///
/// # Examples
///
/// ```
/// use rvt::RevitFile;
/// use rvt::ifc::{Exporter, RvtDocExporter, gltf::model_to_glb};
///
/// let mut rf = RevitFile::open("corpus/tier1/architectural-2024/architectural-2024.rvt")?;
/// let glb = model_to_glb(&RvtDocExporter.export(&mut rf)?);
/// assert_eq!(&glb[..4], b"glTF");
/// # Ok::<(), rvt::Error>(())
/// ```
pub fn model_to_glb(model: &IfcModel) -> Vec<u8> {
    let (doc, bin) = build_gltf(model);
    let mut out = Vec::new();
    write_glb(&doc, &bin, &mut out);
    out
}

// ---- Internal: dep-free f32/u16 slice-to-bytes casts ----

fn bytemuck_cast_f32(src: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() * 4);
    for &v in src {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn bytemuck_cast_u16(src: &[u16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() * 2);
    for &v in src {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn pad_to_4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

// `write_glb_to` is a second writer of the format `write_glb` writes (#1883).
// The ways it can fail: a chunk padded with the wrong byte or to the wrong
// length, a length field that does not match the bytes, the two writers
// drifting apart on one remainder of the lengths mod 4, and a writer's error
// swallowed. Each is a case below; no file or other I/O is involved.
#[cfg(test)]
mod tests {
    use super::{GltfDocument, write_glb, write_glb_to};
    use std::io::{self, Write};

    /// A document whose JSON text is `extra` bytes longer than the empty one.
    fn document(extra: usize) -> GltfDocument {
        let mut doc = GltfDocument::default();
        doc.asset
            .generator
            .as_mut()
            .expect("the default has a generator")
            .push_str(&"x".repeat(extra));
        doc
    }

    fn written(doc: &GltfDocument, bin: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        write_glb_to(doc, bin, &mut out).expect("a Vec takes any write");
        out
    }

    fn le(bytes: &[u8]) -> usize {
        u32::from_le_bytes(bytes.try_into().expect("four bytes")) as usize
    }

    #[test]
    fn the_streaming_writer_writes_the_bytes_write_glb_writes_at_every_remainder() {
        for extra in 0..4 {
            for bin_len in 0..9 {
                let doc = document(extra);
                let bin: Vec<u8> = (1..=bin_len as u8).collect();
                let mut whole = Vec::new();
                write_glb(&doc, &bin, &mut whole);
                assert_eq!(
                    written(&doc, &bin),
                    whole,
                    "json +{extra} bytes, binary of {bin_len}"
                );
            }
        }
    }

    #[test]
    fn the_lengths_and_the_padding_are_the_formats() {
        for extra in 0..4 {
            for bin_len in 0..9 {
                let doc = document(extra);
                let bin = vec![0xAB_u8; bin_len];
                let out = written(&doc, &bin);
                assert_eq!(&out[..4], b"glTF");
                assert_eq!(le(&out[4..8]), 2);
                assert_eq!(le(&out[8..12]), out.len(), "total length");
                let json_len = le(&out[12..16]);
                assert_eq!(json_len % 4, 0);
                assert_eq!(&out[16..20], b"JSON");
                let json = &out[20..20 + json_len];
                let text = std::str::from_utf8(json).expect("JSON chunk is text");
                serde_json::from_str::<serde_json::Value>(text).expect("JSON chunk parses");
                let unpadded = text.trim_end_matches(' ').len();
                assert_eq!(
                    text.len() - unpadded,
                    (4 - unpadded % 4) % 4,
                    "the JSON is padded with spaces to a multiple of four, no more"
                );
                let bin_at = 20 + json_len;
                let bin_len_field = le(&out[bin_at..bin_at + 4]);
                assert_eq!(bin_len_field % 4, 0);
                assert_eq!(&out[bin_at + 4..bin_at + 8], b"BIN\0");
                let chunk = &out[bin_at + 8..];
                assert_eq!(chunk.len(), bin_len_field);
                assert_eq!(&chunk[..bin_len], &bin[..]);
                assert!(
                    chunk[bin_len..].iter().all(|&byte| byte == 0),
                    "the binary chunk is padded with zeros"
                );
            }
        }
    }

    /// A writer that takes `room` bytes and then fails.
    struct Full {
        room: usize,
    }

    impl Write for Full {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.room == 0 {
                return Err(io::Error::other("full"));
            }
            let taken = buf.len().min(self.room);
            self.room -= taken;
            Ok(taken)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn a_writer_that_fails_anywhere_fails_the_write() {
        let doc = document(1);
        let bin = [7_u8; 5];
        let total = written(&doc, &bin).len();
        for room in [0, 3, 11, 12, 19, 20, total - 9, total - 1] {
            let outcome = write_glb_to(&doc, &bin, &mut Full { room });
            assert!(outcome.is_err(), "a writer full after {room} of {total}");
        }
        assert!(write_glb_to(&doc, &bin, &mut Full { room: total }).is_ok());
    }
}

// `all_transparent_alpha` decides which bodies drawn whole are see-through
// (#2109). The ways it can fail: an element with no material, or with one whose
// transparency was not read, drawn see-through; a door whose frame is opaque
// drawn at its glass's alpha; a part drawn fainter than its own material; and a
// transparency outside 0 to 1, or not a number, taken as read. No I/O.
#[cfg(test)]
mod all_transparent_alpha_tests {
    use super::MaterialInfo;
    use crate::ifc::element_meshes::all_transparent_alpha;

    fn material(transparency: Option<f64>) -> MaterialInfo {
        MaterialInfo {
            name: "Glass".into(),
            color_packed: Some(0x00FF_FFFF),
            transparency,
        }
    }

    #[test]
    fn no_material_keeps_the_category_alpha() {
        let none: [&MaterialInfo; 0] = [];
        assert_eq!(all_transparent_alpha(none), None);
    }

    #[test]
    fn an_unread_transparency_keeps_the_category_alpha() {
        let glass = material(Some(0.7));
        let unread = material(None);
        assert_eq!(all_transparent_alpha([&glass, &unread]), None);
    }

    #[test]
    fn an_opaque_frame_keeps_the_category_alpha() {
        let glass = material(Some(0.9));
        let frame = material(Some(0.0));
        assert_eq!(all_transparent_alpha([&glass, &frame]), None);
    }

    #[test]
    fn the_least_transparent_material_sets_the_alpha() {
        let clear = material(Some(0.9));
        let tinted = material(Some(0.5));
        let alpha = all_transparent_alpha([&clear, &tinted]).expect("both are transparent");
        assert!((alpha - 0.5).abs() < 1e-6, "{alpha}");
    }

    #[test]
    fn a_transparency_outside_zero_to_one_is_not_read() {
        for t in [-0.2, 1.5, f64::NAN, f64::INFINITY] {
            let odd = material(Some(t));
            let glass = material(Some(0.6));
            assert_eq!(all_transparent_alpha([&odd, &glass]), None, "{t}");
        }
    }

    #[test]
    fn a_fully_transparent_material_alone_is_drawn_at_zero() {
        let clear = material(Some(1.0));
        assert_eq!(all_transparent_alpha([&clear]), Some(0.0));
    }
}
