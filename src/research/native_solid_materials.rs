//! What each solid of an element's saved body is drawn in (RE-550).
//!
//! Revit's exports list for an element the material of each of its solids. A solid's is the
//! one that covers the most area of its faces, a face with none left out of it
//! (`BodyExporter.GetBestMaterialIdForGeometry` of revit-ifc, CLEANROOM.md source 5). Each
//! face of a saved solid names its own in `m_renderStyleId`, whatever gave it: the form's
//! material, a parameter of the type or of the instance, or paint. An imported mesh has one,
//! `m_materialID`. So the faces have to be measured only where one solid has several, and an
//! element whose body isn't meshed whole is read too.
//!
//! An element with no solid of its own is drawn by a symbol, and every element of a symbol is
//! drawn in the same, so one is read for all of them.

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_graphics_traversal::select_graphics_impl;
use crate::native_json::identifier_i64;
use crate::native_parameters::ObjectGraph;
use crate::native_saved_mesh::{Primitive, graphics_impl, pointer};
use crate::native_saved_scene::graphics_of;
use std::collections::{BTreeMap, BTreeSet};

/// The channel elements' graphics are on.
const GRAPHICS: u64 = 103;
/// The elements whose graphics are held at once.
const CHUNK: usize = 500;
/// The detail level Revit's exports draw an element at.
const FINE: i64 = 3;

/// The materials of an element's solids.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SolidMaterials {
    /// Those of its solids that have one.
    pub materials: BTreeSet<u32>,
    /// Whether it has a solid no face of which has one, or rendered content: a tree, a person.
    pub unset: bool,
    /// Whether it has a solid whose faces name only a material of Revit's own, below -1.
    pub built_in: bool,
}

/// A solid by its owner, where that isn't the element itself, and its place in the owner's
/// graphics.
type Solid = (Option<u64>, usize);

/// The area of a face's triangles, square feet.
fn face_area(face: &Primitive) -> f64 {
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

/// How many faces of the solid at `at` name each material.
fn faces_by_material(graph: &ObjectGraph, at: usize) -> Option<BTreeMap<i64, usize>> {
    let solid = graph.objects.get(at)?;
    let mut faces = BTreeMap::new();
    if solid.class_name == "GPolyMesh" {
        faces.insert(identifier_i64(solid.fields.get("m_materialID")?)?, 1);
        return Some(faces);
    }
    for face in solid.fields.get("m_pFaces")?.as_array()? {
        let face = graph.objects.get(pointer(graph, at, face).ok()??)?;
        let material = identifier_i64(face.fields.get("m_renderStyleId")?)?;
        *faces.entry(material).or_default() += 1;
    }
    Some(faces)
}

/// The materials of the solids `element` is drawn by; `None` where it has none, or something
/// of it isn't read.
fn of_element(
    records: &BTreeMap<u64, Record>,
    element: u64,
    pre2023: bool,
) -> Option<SolidMaterials> {
    let graph = |id: u64| records.get(&id).and_then(|record| record.graph.as_ref());
    let root = graph(element)?;
    let drawn = select_graphics_impl(root, &graph, FINE, false, false, true, pre2023);
    // A branch that isn't read may hold a solid.
    if !drawn.diagnostics.is_empty() {
        return None;
    }
    let mut found = SolidMaterials::default();
    // The solids of several materials, and how many faces of each are drawn.
    let mut several: BTreeMap<Solid, usize> = BTreeMap::new();
    for solid in &drawn.selected {
        if solid.rendered_asset_mesh {
            found.unset = true;
            continue;
        }
        let owner = match solid.source_owner_id {
            Some(owner) => graph(owner)?,
            None => root,
        };
        let faces = faces_by_material(owner, solid.object_index)?;
        let mut materials = faces.keys().filter(|id| **id > 0);
        match (materials.next(), materials.next()) {
            (Some(one), None) => {
                found.materials.insert(u32::try_from(*one).ok()?);
            }
            (Some(_), Some(_)) => {
                let solid = (solid.source_owner_id, solid.object_index);
                *several.entry(solid).or_default() += faces.values().sum::<usize>();
            }
            (None, _) if faces.keys().any(|id| *id < -1) => found.built_in = true,
            (None, _) => found.unset |= !faces.is_empty(),
        }
    }
    if !several.is_empty() {
        let meshes = graphics_impl(root, &graph, FINE, false, false, false, pre2023);
        let mut measured: BTreeMap<Solid, (usize, BTreeMap<i64, f64>)> = BTreeMap::new();
        for face in &meshes.primitives {
            let solid = (face.source_owner_id, face.object_index);
            if several.contains_key(&solid) {
                let (faces, areas) = measured.entry(solid).or_default();
                *faces += 1;
                *areas.entry(face.render_style_id).or_default() += face_area(face);
            }
        }
        for (solid, drawn) in several {
            let (faces, areas) = measured.remove(&solid)?;
            // The area of a face that isn't meshed isn't known.
            if faces != drawn {
                return None;
            }
            let most = areas
                .into_iter()
                .filter(|(id, _)| *id > 0)
                .max_by(|a, b| a.1.total_cmp(&b.1))?;
            found.materials.insert(u32::try_from(most.0).ok()?);
        }
    }
    let any = !found.materials.is_empty() || found.unset || found.built_in;
    any.then_some(found)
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

/// The materials of the solids of each of `elements`, each read by itself.
pub fn solid_materials_of_each(
    rf: &mut RevitFile,
    elements: &[u64],
) -> anyhow::Result<BTreeMap<u64, SolidMaterials>> {
    let pre2023 = rf.layout_release()? < 2023;
    let mut found = BTreeMap::new();
    for chunk in elements.chunks(CHUNK) {
        let records = graphics_of(rf, chunk.iter().copied().collect())?.records;
        found.extend(
            chunk
                .iter()
                .filter_map(|id| Some((*id, of_element(&records, *id, pre2023)?))),
        );
    }
    Ok(found)
}

/// The materials of the solids of each of `elements`, by ElementId. One with no solid, or
/// with a part that isn't read, is left out.
pub fn solid_materials(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, SolidMaterials>> {
    if elements.is_empty() {
        return Ok(BTreeMap::new());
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
    read.extend(drawn_by.values().filter_map(|alike| alike.first()));
    let mut found = solid_materials_of_each(rf, &read)?;
    for alike in drawn_by.values() {
        let first = alike.first().and_then(|id| found.get(id)).cloned();
        if let Some(first) = first {
            found.extend(alike.iter().map(|id| (*id, first.clone())));
        }
    }
    Ok(found)
}
