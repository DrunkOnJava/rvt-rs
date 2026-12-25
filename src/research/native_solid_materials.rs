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
use crate::cores;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_graphics_traversal::{
    NESTED_DETAIL_FILTER_DIAGNOSTIC, VIEW_COMPONENT_DIAGNOSTIC, select_solids,
};
use crate::native_json::identifier_i64;
use crate::native_parameters::{GraphObject, ObjectGraph};
use crate::native_saved_mesh::{Primitive, graphics_impl, pointer};
use crate::native_saved_scene::graphics_of;
use std::collections::{BTreeMap, BTreeSet};

/// The channel elements' graphics are on.
const GRAPHICS: u64 = 103;
/// The elements whose graphics are held at once, and those whose graphics are held whole.
const CHUNK: usize = 1000;
const WHOLE_CHUNK: usize = 200;
/// The detail level Revit's exports draw an element at.
const FINE: i64 = 3;
/// `STRUCTURAL_MATERIAL_PARAM`, the BuiltInParameter of a structural member's material.
const STRUCTURAL_MATERIAL: i64 = -1_005_500;
/// How near two areas are alike, as a part of their sum (`MathUtil.IsAlmostEqual`).
const ALIKE: f64 = 1e-9;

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

/// Whether the face at `at` is a plane with no boundary, which is what a cut leaves of a face
/// it takes away: it has no area.
fn cut_away(graph: &ObjectGraph, at: usize) -> Option<bool> {
    let face = &graph.objects.get(at)?.fields;
    if pointer(graph, at, face.get("m_pFirstLoop")?)
        .ok()?
        .is_some()
    {
        return Some(false);
    }
    let surface = pointer(graph, at, face.get("m_pSurf")?).ok()??;
    Some(graph.objects.get(surface)?.class_name == "Plane")
}

/// How many faces of a solid name each material.
type Faces = BTreeMap<i64, usize>;

/// How many faces of the solid at `at` name each material.
fn faces_by_material(graph: &ObjectGraph, at: usize) -> Option<Faces> {
    let solid = graph.objects.get(at)?;
    let mut faces = BTreeMap::new();
    if solid.class_name == "GPolyMesh" {
        faces.insert(identifier_i64(solid.fields.get("m_materialID")?)?, 1);
        return Some(faces);
    }
    for face in solid.fields.get("m_pFaces")?.as_array()? {
        let face = pointer(graph, at, face).ok()??;
        if cut_away(graph, face)? {
            continue;
        }
        let material = graph.objects.get(face)?.fields.get("m_renderStyleId")?;
        *faces.entry(identifier_i64(material)?).or_default() += 1;
    }
    Some(faces)
}

/// The graphics of the elements read, by ElementId, and of the symbols that draw them.
type Graphics = BTreeMap<u64, Record>;

fn graph(records: &Graphics, id: u64) -> Option<&ObjectGraph> {
    records.get(&id)?.graph.as_ref()
}

/// Whether a branch that isn't walked leaves nothing out of the element: one drawn in some
/// views alone, a nested detail item or a part whose owner decides it.
fn in_views_alone(message: &str) -> bool {
    [NESTED_DETAIL_FILTER_DIAGNOSTIC, VIEW_COMPONENT_DIAGNOSTIC].contains(&message)
}

/// The materials of the solids `element` is drawn by, and those of its solids that have
/// several, with how many faces of each are drawn. `None` where a branch isn't read. `read`
/// holds the faces of the solids met so far, by the owner of the graphics and the solid's
/// place in them, so that one drawn many times is read once.
fn of_element(
    records: &Graphics,
    element: u64,
    pre2023: bool,
    read: &mut BTreeMap<(u64, usize), Option<Faces>>,
) -> Option<(SolidMaterials, BTreeMap<Solid, usize>)> {
    let root = graph(records, element)?;
    let drawn = select_solids(root, &|id| graph(records, id), pre2023);
    // A branch that isn't read may hold a solid.
    if !drawn
        .diagnostics
        .iter()
        .all(|gap| in_views_alone(&gap.message))
    {
        return None;
    }
    let mut found = SolidMaterials::default();
    let mut several: BTreeMap<Solid, usize> = BTreeMap::new();
    for solid in &drawn.selected {
        if solid.rendered_asset_mesh {
            found.unset = true;
            continue;
        }
        let owner = solid.source_owner_id.unwrap_or(element);
        let faces = read.entry((owner, solid.object_index)).or_insert_with(|| {
            graph(records, owner).and_then(|graph| faces_by_material(graph, solid.object_index))
        });
        let faces = faces.as_ref()?;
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
    Some((found, several))
}

/// The material that covers the most of each of the solids `several` of `element`; `None`
/// where a face of one isn't meshed, whose area isn't known.
fn by_area(
    records: &Graphics,
    element: u64,
    several: &BTreeMap<Solid, usize>,
    pre2023: bool,
) -> Option<BTreeSet<u32>> {
    let resolver = |id| graph(records, id);
    let root = graph(records, element)?;
    let meshes = graphics_impl(root, &resolver, FINE, false, false, false, pre2023);
    let mut measured: BTreeMap<Solid, (usize, BTreeMap<i64, f64>)> = BTreeMap::new();
    for face in &meshes.primitives {
        let solid = (face.source_owner_id, face.object_index);
        if several.contains_key(&solid) {
            let (faces, areas) = measured.entry(solid).or_default();
            *faces += 1;
            *areas.entry(face.render_style_id).or_default() += face_area(face);
        }
    }
    let mut found = BTreeSet::new();
    for (solid, drawn) in several {
        let (faces, areas) = measured.remove(solid)?;
        if faces != *drawn {
            return None;
        }
        // Of two that cover as much, the one with the smaller id, which comes first.
        let (mut most, mut covered) = (None, 0.0);
        for (id, area) in areas.into_iter().filter(|(id, _)| *id > 0) {
            if most.is_none() || area - covered > (area + covered) * ALIKE {
                (most, covered) = (Some(id), area);
            }
        }
        found.insert(u32::try_from(most?).ok()?);
    }
    Some(found)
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
        graph_fields: Some(|_| Some(&["m_id"])),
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

/// The objects of `record`, whatever it is of.
fn objects(record: &Record) -> impl Iterator<Item = &GraphObject> {
    record.graph.iter().flat_map(|graph| &graph.objects)
}

/// The Structural Material of each of `instances` that has one, its own or else its type's.
/// Revit's exports give it to a solid of the element that has no material
/// (`BodyExporter.CalcBestMaterialIdFromParameter` of revit-ifc).
pub fn structural_materials(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, u32>> {
    let mut found = BTreeMap::new();
    let mut of_type: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let material = |record: &Record| {
        objects(record)
            .filter(|object| object.class_name == "FamilyParams")
            .filter_map(|object| object.fields.get("m_params")?.as_array())
            .flatten()
            .find_map(|value| {
                let id = |name: &str| value.get(name).and_then(identifier_i64);
                let set = id("m_elemId").filter(|id| *id > 0)?;
                (id("m_paramId") == Some(STRUCTURAL_MATERIAL)).then_some(set)
            })
            .and_then(|id| u32::try_from(id).ok())
    };
    let options = |selected_ids: BTreeSet<u64>| Options {
        selected_ids,
        graph_fields: Some(|_| Some(&["m_id", "m_params", "m_masterSymbolId"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    if instances.is_empty() {
        return Ok(found);
    }
    extract_graphs(rf, &options(instances.clone()), |record| {
        let id = record.identity.element_id;
        let master = objects(&record)
            .next()
            .and_then(|root| identifier_i64(root.fields.get("m_masterSymbolId")?))
            .and_then(|id| u64::try_from(id).ok());
        if let Some(material) = material(&record) {
            found.insert(id, material);
        } else if let Some(master) = master.filter(|id| *id > 0) {
            of_type.entry(master).or_default().push(id);
        }
        Ok(())
    })?;
    if of_type.is_empty() {
        return Ok(found);
    }
    extract_graphs(rf, &options(of_type.keys().copied().collect()), |record| {
        if let Some(material) = material(&record) {
            let of = of_type.remove(&record.identity.element_id);
            found.extend(of.into_iter().flatten().map(|id| (id, material)));
        }
        Ok(())
    })?;
    Ok(found)
}

/// Whether the type of a duct or pipe system has a material. revit-ifc gives it to a solid
/// with none of a duct or a pipe of such a system. No file at hand has one, so what Revit
/// writes there isn't measured.
pub fn a_system_has_a_material(rf: &mut RevitFile) -> anyhow::Result<bool> {
    let mut found = false;
    let options = Options {
        selected_classes: ["RbsPipingSystemType", "RbsHvacSystemType"]
            .map(str::to_string)
            .into(),
        graph_fields: Some(|_| Some(&["m_id", "m_materialId"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        found |= objects(&record)
            .filter(|object| object.class_name == "GMaterialOverrider")
            .filter_map(|object| identifier_i64(object.fields.get("m_materialId")?))
            .any(|id| id > 0);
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
    let mut found: BTreeMap<u64, SolidMaterials> = BTreeMap::new();
    // The elements with a solid of several materials, whose faces have to be measured.
    let mut measured: Vec<(u64, BTreeMap<Solid, usize>)> = Vec::new();
    for chunk in elements.chunks(CHUNK) {
        let records = graphics_of(rf, chunk.iter().copied().collect(), false)?;
        let drawn = cores::map(chunk, cores::count(), BTreeMap::new, |faces, id| {
            of_element(&records, *id, pre2023, faces)
        });
        for (id, drawn) in chunk.iter().zip(drawn) {
            let Some((materials, several)) = drawn else {
                continue;
            };
            found.insert(*id, materials);
            if !several.is_empty() {
                measured.push((*id, several));
            }
        }
    }
    for chunk in measured.chunks(WHOLE_CHUNK) {
        let ids = chunk.iter().map(|(id, _)| *id).collect();
        let records = graphics_of(rf, ids, true)?;
        let most = cores::map(
            chunk,
            cores::count(),
            || (),
            |_, (id, several)| by_area(&records, *id, several, pre2023),
        );
        for ((id, _), most) in chunk.iter().zip(most) {
            match (most, found.get_mut(id)) {
                (Some(most), Some(found)) => found.materials.extend(most),
                _ => {
                    found.remove(id);
                }
            }
        }
    }
    let drawn =
        |found: &SolidMaterials| !found.materials.is_empty() || found.unset || found.built_in;
    found.retain(|_, found| drawn(found));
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
        graph_fields: Some(|_| Some(&["m_id", "m_symbolId"])),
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
