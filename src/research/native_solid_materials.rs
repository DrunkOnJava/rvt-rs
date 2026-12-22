//! What each solid of an element's saved body is drawn in (RE-550).
//!
//! Revit's exports list for an element the material of each of its solids. A solid's is the
//! one that covers the most area of its faces, a face with none left out of it
//! (`BodyExporter.GetBestMaterialIdForGeometry` of revit-ifc, CLEANROOM.md source 5). Each
//! face of a saved body names its own in `m_renderStyleId`, whatever gave it: the form's
//! material, a parameter of the type or of the instance, or paint.
//!
//! An element with no solid of its own is drawn by a symbol, and every element of a symbol is
//! drawn in the same, so one is read for all of them.

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::identifier_i64;
use crate::native_saved_mesh::Primitive;
use crate::native_saved_scene::extract_at_detail;
use std::collections::{BTreeMap, BTreeSet};

/// The channel elements' graphics are on.
const GRAPHICS: u64 = 103;
/// The elements whose bodies are held at once.
const CHUNK: usize = 1000;
/// The most values one element's graphics may hold, as in the saved-mesh pass.
const MAX_GRAPH_VALUES: usize = 1_000_000;
/// The detail level Revit's exports draw an element at.
const FINE: i64 = 3;

/// The materials of an element's solids.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SolidMaterials {
    /// Those of its solids that have one.
    pub materials: BTreeSet<u32>,
    /// Whether it has a solid no face of which has one.
    pub unset: bool,
}

/// The area of a face's triangles, square feet.
pub fn face_area(face: &Primitive) -> f64 {
    let corner = |i: u32| face.vertices.get(i as usize).copied();
    let of = |[a, b, c]: [[f64; 3]; 3]| {
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        n[0].hypot(n[1]).hypot(n[2]) / 2.0
    };
    face.triangles
        .iter()
        .filter_map(|t| Some(of([corner(t[0])?, corner(t[1])?, corner(t[2])?])))
        .sum()
}

/// The materials of the solids `faces` make up.
fn of_solids(faces: &[Primitive]) -> Option<SolidMaterials> {
    // By the solid's owner and place in the owner's graphics: each material's area.
    type Areas = BTreeMap<Option<u32>, f64>;
    let mut solids: BTreeMap<(Option<u64>, usize), Areas> = BTreeMap::new();
    for face in faces.iter().filter(|face| !face.hidden && !face.filtered) {
        let material = u32::try_from(face.render_style_id)
            .ok()
            .filter(|id| *id > 0);
        let solid = solids
            .entry((face.source_owner_id, face.object_index))
            .or_default();
        *solid.entry(material).or_default() += face_area(face);
    }
    let mut found = SolidMaterials::default();
    for areas in solids.values() {
        let most = areas
            .iter()
            .filter_map(|(material, area)| Some(((*material)?, area)))
            .max_by(|a, b| a.1.total_cmp(b.1));
        match most {
            Some((material, _)) => {
                found.materials.insert(material);
            }
            None => found.unset = true,
        }
    }
    (!solids.is_empty()).then_some(found)
}

/// Those of `elements` that are family instances.
pub fn family_instances(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<BTreeSet<u64>> {
    let mut found = BTreeSet::new();
    if elements.is_empty() {
        return Ok(found);
    }
    let options = Options {
        selected_ids: elements.clone(),
        graph_fields: Some(|_| Some(&[])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() == Some("FamilyInstance") {
            found.insert(record.identity.element_id);
        }
        Ok(())
    })?;
    Ok(found)
}

/// The materials of the solids of each of `elements`, by ElementId. One whose saved body has
/// no solid, or isn't read whole, is left out.
pub fn solid_materials(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, SolidMaterials>> {
    let mut found = BTreeMap::new();
    if elements.is_empty() {
        return Ok(found);
    }
    // The elements with solids of their own, and the others by the symbols that draw them.
    let mut read: Vec<u64> = Vec::new();
    let mut drawn_by: BTreeMap<BTreeSet<i64>, Vec<u64>> = BTreeMap::new();
    let options = Options {
        selected_ids: elements.clone(),
        channels: BTreeSet::from([GRAPHICS]),
        graph_fields: Some(|_| Some(&["m_symbolId"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let own = ["Geometry", "GPolyMesh"];
        if graph
            .objects
            .iter()
            .any(|object| own.contains(&object.class_name.as_str()))
        {
            read.push(id);
            return Ok(());
        }
        let symbols: BTreeSet<i64> = graph
            .objects
            .iter()
            .filter(|object| object.class_name == "InstanceInfo")
            .filter_map(|object| identifier_i64(object.fields.get("m_symbolId")?))
            .collect();
        if !symbols.is_empty() {
            drawn_by.entry(symbols).or_default().push(id);
        }
        Ok(())
    })?;
    let drawn_by: BTreeMap<u64, Vec<u64>> = drawn_by
        .into_values()
        .filter_map(|alike| Some((*alike.first()?, alike)))
        .collect();
    read.extend(drawn_by.keys());
    for chunk in read.chunks(CHUNK) {
        let options = Options {
            selected_ids: chunk.iter().copied().collect(),
            max_graph_values: MAX_GRAPH_VALUES,
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        for element in extract_at_detail(rf, &options, FINE)?.elements {
            if element.status != "decoded_saved_graphics" {
                continue;
            }
            let Some(materials) = of_solids(&element.meshes.primitives) else {
                continue;
            };
            let alone = [element.id];
            let alike = drawn_by.get(&element.id).map_or(&alone[..], Vec::as_slice);
            found.extend(alike.iter().map(|id| (*id, materials.clone())));
        }
    }
    Ok(found)
}
