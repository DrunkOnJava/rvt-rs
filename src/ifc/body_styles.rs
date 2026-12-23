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
use super::entities::IfcEntity;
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
    let mut constituents: HashMap<usize, &[usize]> = HashMap::new();
    for set in &model.material_constituent_sets {
        for &element in &set.elements {
            constituents.insert(element, &set.material_indices);
        }
    }
    // Their one material: none where they have several, or one of them isn't known.
    let one = |materials: BTreeSet<Option<usize>>| {
        let mut materials = materials.into_iter();
        let first = materials.next()?.filter(|&index| coloured(index))?;
        materials.next().is_none().then_some(first)
    };
    let mut found = HashMap::new();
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
        let whole = if let Some(set) = layers {
            one(set
                .layers
                .iter()
                .map(|layer| layer.material_index)
                .collect())
        } else if let Some(set) = profiles {
            one(set
                .profiles
                .iter()
                .map(|profile| Some(profile.material_index))
                .collect())
        } else if material_index.is_some() {
            one(BTreeSet::from([*material_index]))
        } else {
            constituents
                .get(&index)
                .and_then(|materials| one(materials.iter().copied().map(Some).collect()))
        };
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
