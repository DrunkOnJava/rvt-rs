//! What each item of an element's body looks like in the IFC file (RE-589).
//!
//! Revit's export gives every item of a body an `IfcStyledItem` with the surface style of its
//! material: on two of the reference exports all of the 5,850 bodies whose element has a
//! material but 230. A viewer reads a body's colour and transparency there. rvt-rs hung the
//! styles on the materials alone (`IfcMaterialDefinitionRepresentation`), which IFC4 allows
//! too, and which many viewers don't read, or read without the transparency: glass came out
//! black in one (#2357).
//!
//! An element of one material has it on every item. One drawn from a saved mesh whose faces
//! name several has its mesh in parts, one for each ([`BodyStyle::Parts`]).

use super::IfcModel;
use super::entities::{BrepTriangle, IfcEntity, SolidShape};
use crate::vector_math::{cross, dot, sub};
use std::collections::{BTreeSet, HashMap};

/// The materials of an element's body, by index in `IfcModel::materials`. Each has a colour.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum BodyStyle {
    /// Every item is of this one.
    One(usize),
    /// Its mesh's triangles, in order: how many there are of a part, and the part's material,
    /// or none where that isn't known.
    Parts(Vec<(usize, Option<usize>)>),
}

/// The style of each building element's body, by index in `entities`.
pub(super) fn of(model: &IfcModel) -> HashMap<usize, BodyStyle> {
    let coloured = |index: usize| {
        model
            .materials
            .get(index)
            .is_some_and(|material| material.color_packed.is_some())
    };
    let mut found = HashMap::new();
    for (index, own) in materials(model) {
        let mut of_element = own.into_iter();
        // Their one material: none where it has several, or one of them isn't known.
        let whole = of_element
            .next()
            .flatten()
            .filter(|&index| coloured(index) && of_element.next().is_none());
        let style = match model.part_materials.get(&index) {
            Some(runs) => Some(BodyStyle::Parts(
                runs.iter()
                    .map(|run| {
                        let own = run.material_index.filter(|&index| coloured(index));
                        (run.triangles, own.or(whole))
                    })
                    .collect(),
            )),
            None => whole.map(BodyStyle::One),
        };
        found.extend(style.map(|style| (index, style)));
    }
    found
}

/// The materials each building element is made of, by its index in `entities`: none in a set
/// for one of its layers that has no material. Empty for an element with none.
fn materials(model: &IfcModel) -> Vec<(usize, BTreeSet<Option<usize>>)> {
    let mut constituents: HashMap<usize, &[usize]> = HashMap::new();
    for set in &model.material_constituent_sets {
        for &element in &set.elements {
            constituents.insert(element, &set.material_indices);
        }
    }
    let mut found = Vec::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            material_index,
            material_layer_set_index,
            material_profile_set_index,
            ..
        } = entity
        else {
            continue;
        };
        if !super::step_writer::associates_material(ifc_type) {
            continue;
        }
        let layers = material_layer_set_index.and_then(|set| model.material_layer_sets.get(set));
        let profiles =
            material_profile_set_index.and_then(|set| model.material_profile_sets.get(set));
        let own: BTreeSet<Option<usize>> = if let Some(set) = layers {
            set.layers
                .iter()
                .map(|layer| layer.material_index)
                .collect()
        } else if let Some(set) = profiles {
            let profiles = set.profiles.iter();
            profiles
                .map(|profile| Some(profile.material_index))
                .collect()
        } else if material_index.is_some() {
            BTreeSet::from([*material_index])
        } else {
            let own = constituents.get(&index).copied().unwrap_or_default();
            own.iter().copied().map(Some).collect()
        };
        found.push((index, own));
    }
    found
}

/// Give each part of a body in `model.part_materials` a material that its element is made of.
///
/// A saved face names the material Revit draws it in, and Revit's export gives it that one where
/// the element is made of it. A face that names another, or none, has there the opaque one of
/// the element's materials that covers most of it: white steel on the plain steel of the
/// BIM4LCA office's doors, and a television's black on its screen. Where none of the element's
/// materials is on a face, a single one is on all of them.
///
/// That's Revit's own on 20,682 of 20,740 bodies of five projects (RE-589). An element whose
/// materials aren't known keeps what its faces name, which is right on all 384 such bodies.
pub(super) fn settle(model: &mut IfcModel) {
    let own: HashMap<usize, BTreeSet<Option<usize>>> = materials(model).into_iter().collect();
    // As the glTF writer draws it: an alpha below 1 in f32, so that a transparency of 2.35e-38
    // (the "Render Material" ones) is opaque.
    let clear: BTreeSet<usize> = model
        .materials
        .iter()
        .enumerate()
        .filter(|(_, material)| {
            let transparency = material.transparency.filter(|t| t.is_finite());
            transparency.is_some_and(|t| ((1.0 - t.clamp(0.0, 1.0)) as f32) < 1.0)
        })
        .map(|(index, _)| index)
        .collect();
    for (index, runs) in &mut model.part_materials {
        let own: BTreeSet<usize> = match own.get(index) {
            Some(own) if !own.is_empty() => own.iter().copied().flatten().collect(),
            _ => continue,
        };
        let mut covered: HashMap<usize, f64> = HashMap::new();
        for (run, area) in runs.iter().zip(areas(model.entities.get(*index), runs)) {
            if let Some(material) = run.material_index.filter(|material| own.contains(material)) {
                *covered.entry(material).or_default() += area;
            }
        }
        let most = covered
            .into_iter()
            .max_by(|(a, covers), (b, others)| {
                let opaque = |material: &usize| !clear.contains(material);
                opaque(a)
                    .cmp(&opaque(b))
                    .then(covers.total_cmp(others))
                    .then(b.cmp(a))
            })
            .map(|(material, _)| material);
        let single = own.first().copied().filter(|_| own.len() == 1);
        for run in runs {
            if !run
                .material_index
                .is_some_and(|material| own.contains(&material))
            {
                run.material_index = most.or(single);
            }
        }
    }
}

/// The area of each of `runs` on the mesh of `entity`, square feet: zero for each where its body
/// isn't the mesh they're of.
fn areas(entity: Option<&IfcEntity>, runs: &[super::PartRun]) -> Vec<f64> {
    let none = || vec![0.0; runs.len()];
    let Some(IfcEntity::BuildingElement {
        solid_shape:
            Some(SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            }),
        ..
    }) = entity
    else {
        return none();
    };
    if runs.iter().map(|run| run.triangles).sum::<usize>() != triangles.len() {
        return none();
    }
    let area = |triangle: &BrepTriangle| {
        let [a, b, c] = [triangle.0, triangle.1, triangle.2]
            .map(|corner| vertices_feet.get(corner as usize).copied());
        let (Some(a), Some(b), Some(c)) = (a, b, c) else {
            return 0.0;
        };
        let normal = cross(sub(b, a), sub(c, a));
        dot(normal, normal).sqrt() / 2.0
    };
    let mut rest = triangles.as_slice();
    runs.iter()
        .map(|run| {
            let (own, others) = rest.split_at(run.triangles);
            rest = others;
            own.iter().map(area).sum()
        })
        .collect()
}

/// The one material of all the bodies each of the model's representation maps stands for, by the
/// map's index. None for a map whose elements differ, since its items have one style.
pub(super) fn of_maps(
    model: &IfcModel,
    styles: &HashMap<usize, BodyStyle>,
) -> HashMap<usize, usize> {
    let mut found: HashMap<usize, Option<usize>> = HashMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::BuildingElement {
            representation_map_index: Some(map),
            ..
        } = entity
        {
            let own = styles.get(&index).and_then(BodyStyle::whole);
            found
                .entry(*map)
                .and_modify(|known| {
                    if *known != own {
                        *known = None;
                    }
                })
                .or_insert(own);
        }
    }
    found
        .into_iter()
        .filter_map(|(map, material)| Some((map, material?)))
        .collect()
}

impl BodyStyle {
    /// The one material of the whole body: that of all its parts, where they have one.
    pub(super) fn whole(&self) -> Option<usize> {
        match self {
            BodyStyle::One(material) => Some(*material),
            BodyStyle::Parts(parts) => {
                let mut parts = parts.iter().map(|&(_, material)| material);
                let first = parts.next()??;
                parts
                    .all(|material| material == Some(first))
                    .then_some(first)
            }
        }
    }

    /// The parts of a mesh of `triangles` triangles, by material in the order each first
    /// comes: its triangles' places. None where the whole mesh is of one material, or the
    /// parts aren't those of this mesh.
    pub(super) fn by_material(&self, triangles: usize) -> Option<Vec<(Option<usize>, Vec<usize>)>> {
        let BodyStyle::Parts(parts) = self else {
            return None;
        };
        if self.whole().is_some()
            || parts.iter().map(|&(count, _)| count).sum::<usize>() != triangles
        {
            return None;
        }
        let mut found: Vec<(Option<usize>, Vec<usize>)> = Vec::new();
        let mut at = 0;
        for &(count, material) in parts {
            let places = at..at + count;
            at += count;
            match found.iter_mut().find(|(known, _)| *known == material) {
                Some((_, held)) => held.extend(places),
                None => found.push((material, places.collect())),
            }
        }
        Some(found)
    }
}
