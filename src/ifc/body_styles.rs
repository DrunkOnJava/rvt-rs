//! What each item of an element's body looks like in the IFC file (RE-589).
//!
//! Revit's export gives every item of a body an `IfcStyledItem` with the surface style of its
//! material: on five of its exports that's so on 24,394 of the 25,339 bodies whose element has
//! one. A viewer reads a body's colour and transparency there. rvt-rs hung the
//! styles on the materials alone (`IfcMaterialDefinitionRepresentation`), which IFC4 allows
//! too, and which many viewers don't read, or read without the transparency: glass came out
//! black in one (#2357).
//!
//! An element of one material has it on every item. One drawn from a saved mesh whose faces
//! name several has its mesh in parts, one for each ([`BodyStyle::Parts`]). And a wall, floor or
//! ceiling of several layers is a solid for each layer ([`Layers`]), as Revit's export writes
//! it: on Snowdon Towers all 947 of them.

use super::body_geometry::{
    LAYER_THICKNESS_TOLERANCE_FEET, Placement, Point2, clip_ring_to_band, exact_section,
    signed_area,
};
use super::entities::{BrepTriangle, Extrusion, IfcEntity, ProfileDef, SolidShape};
use super::mesh_wall_layers::layers_of_mesh;
use super::wall_columns::wall_prisms;
use super::{IfcModel, MaterialInfo, PartRun};
use crate::vector_math::{cross, dot, sub};
use std::collections::{BTreeSet, HashMap, HashSet};

/// How far a solid may reach past the face of the layer it's in, feet: layers' widths may be off
/// the wall's by as much.
const LAYER_FACE_FEET: f64 = LAYER_THICKNESS_TOLERANCE_FEET;

/// How small a piece of a layer's plan is none, square feet.
const SLIVER_SQUARE_FEET: f64 = 1e-6;

/// How far a wall's layers may be off its volume, as a share of it.
const SAME_VOLUME: f64 = 1e-6;

/// The materials of an element's body, by index in `IfcModel::materials`. Each has a colour.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum BodyStyle {
    /// Every item is of this one.
    One(usize),
    /// Its mesh's triangles, in order: how many there are of a part, and the part's material,
    /// or none where that isn't known.
    Parts(Vec<(usize, Option<usize>)>),
}

/// Whether a material is see-through as the glTF writer draws it: an alpha below 1 in f32, so
/// that a transparency of 2.35e-38 (the "Render Material" ones) is opaque.
fn is_clear(material: &MaterialInfo) -> bool {
    let transparency = material.transparency.filter(|t| t.is_finite());
    transparency.is_some_and(|t| ((1.0 - t.clamp(0.0, 1.0)) as f32) < 1.0)
}

/// Of the materials `runs`, the parts of a body, are in and `may` allows, the one that covers
/// most of it: an opaque one before any other.
fn covering(
    entity: Option<&IfcEntity>,
    runs: &[PartRun],
    materials: &[MaterialInfo],
    may: impl Fn(usize) -> bool,
) -> Option<usize> {
    let mut covered: HashMap<usize, f64> = HashMap::new();
    for (run, area) in runs.iter().zip(areas(entity, runs)) {
        if let Some(material) = run.material_index.filter(|&material| may(material)) {
            *covered.entry(material).or_default() += area;
        }
    }
    let opaque = |index: usize| !materials.get(index).is_some_and(is_clear);
    let most = covered.into_iter().max_by(|&(a, covers), &(b, others)| {
        opaque(a)
            .cmp(&opaque(b))
            .then(covers.total_cmp(&others))
            .then(b.cmp(&a))
    });
    most.map(|(material, _)| material)
}

/// The elements that openings are cut out of, by index in `entities`.
fn voided(model: &IfcModel) -> HashSet<usize> {
    let hosts = model.entities.iter().filter_map(|entity| match entity {
        IfcEntity::BuildingElement {
            host_element_index, ..
        } => *host_element_index,
        IfcEntity::VoidOpening { host, .. }
        | IfcEntity::WallProfileOpening { host, .. }
        | IfcEntity::HostedCutOpening { host, .. }
        | IfcEntity::WallCutOpening { host, .. }
        | IfcEntity::WallProfilePocket { host, .. } => Some(*host),
        _ => None,
    });
    hosts.collect()
}

/// The style of each building element's body, by index in `entities`.
///
/// A body that openings are cut out of is never in parts: a part isn't closed, and what a viewer
/// cuts out of one that isn't is wrong. Such a mesh is in the material that covers most of it.
pub(super) fn of(model: &IfcModel) -> HashMap<usize, BodyStyle> {
    let coloured = |index: usize| {
        model
            .materials
            .get(index)
            .is_some_and(|material| material.color_packed.is_some())
    };
    let voided = voided(model);
    let mut found = HashMap::new();
    for (index, own) in materials(model) {
        let mut of_element = own.into_iter();
        // Their one material: none where it has several, or one of them isn't known.
        let whole = of_element
            .next()
            .flatten()
            .filter(|&index| coloured(index) && of_element.next().is_none());
        let one = of_one_mesh(model, index).filter(|&index| coloured(index));
        if let Some(one) = one {
            found.insert(index, BodyStyle::One(one));
            continue;
        }
        let style = match model.part_materials.get(&index) {
            Some(runs) if voided.contains(&index) => {
                let entity = model.entities.get(index);
                covering(entity, runs, &model.materials, coloured)
                    .or(whole)
                    .map(BodyStyle::One)
            }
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

/// The material of the top layer of a floor or roof with a layer set that's drawn from its saved
/// mesh: Revit's export writes such a one as a single item, too, in that layer's style,
/// whatever its faces name, on all 10 of three projects (RE-589).
fn of_one_mesh(model: &IfcModel, index: usize) -> Option<usize> {
    let IfcEntity::BuildingElement {
        ifc_type,
        material_layer_set_index: Some(set),
        solid_shape: Some(SolidShape::TriangulatedFaceSet { .. }),
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    if !matches!(ifc_type.as_str(), "IFCSLAB" | "IFCROOF") {
        return None;
    }
    let layers = &model.material_layer_sets.get(*set)?.layers;
    layers.iter().find_map(|layer| layer.material_index)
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
/// materials aren't known, or are the unnamed one alone, keeps what its faces name. That's right
/// on all 384 bodies of the first kind. So does a roof: a membrane is on a face of it but has no
/// thickness, and isn't among its materials for that.
pub(super) fn settle(model: &mut IfcModel) {
    let own: HashMap<usize, BTreeSet<Option<usize>>> = materials(model).into_iter().collect();
    let colourless: BTreeSet<usize> = model
        .materials
        .iter()
        .enumerate()
        .filter(|(_, material)| material.color_packed.is_none())
        .map(|(index, _)| index)
        .collect();
    for (index, runs) in &mut model.part_materials {
        let roof = matches!(model.entities.get(*index),
            Some(IfcEntity::BuildingElement { ifc_type, .. }) if ifc_type == "IFCROOF");
        if roof {
            continue;
        }
        let own: BTreeSet<usize> = own
            .get(index)
            .into_iter()
            .flatten()
            .copied()
            .flatten()
            .filter(|material| !colourless.contains(material))
            .collect();
        if own.is_empty() {
            continue;
        }
        let most = covering(
            model.entities.get(*index),
            runs,
            &model.materials,
            |material| own.contains(&material),
        );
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
fn areas(entity: Option<&IfcEntity>, runs: &[PartRun]) -> Vec<f64> {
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

/// The layers of a body that isn't drawn from a mesh.
pub(super) struct Layers {
    /// The plan direction to the wall's exterior face, in its own axes. None where the layers
    /// are stacked from the top down, as a floor's are.
    exterior: Option<[f64; 2]>,
    /// Each one's width, feet, and material: the exterior or the top one first.
    layers: Vec<(f64, Option<usize>)>,
}

/// The layers of each element of several, by its index in `entities`.
pub(super) fn layers(model: &IfcModel) -> HashMap<usize, Layers> {
    let mut by_name: HashMap<&str, usize> = HashMap::new();
    for (index, material) in model.materials.iter().enumerate() {
        if material.color_packed.is_some() {
            by_name.entry(material.name.as_str()).or_insert(index);
        }
    }
    let mut found = HashMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            location_feet,
            rotation_radians,
            ..
        } = entity
        else {
            continue;
        };
        let own = tag
            .parse()
            .ok()
            .and_then(|id: u32| model.element_layers.get(&id));
        let Some(own) = own.filter(|own| own.layers.len() > 1) else {
            continue;
        };
        if !super::step_writer::associates_material(ifc_type) {
            continue;
        }
        let exterior = (!own.stacked).then(|| {
            let placement = Placement::new(*location_feet, *rotation_radians);
            let [x, y] = own.exterior_normal;
            [
                x * placement.cos + y * placement.sin,
                y * placement.cos - x * placement.sin,
            ]
        });
        let layers = own.layers.iter().map(|layer| {
            let name = layer.name.as_deref();
            (
                layer.width_feet,
                name.and_then(|name| by_name.get(name).copied()),
            )
        });
        found.insert(
            index,
            Layers {
                exterior,
                layers: layers.collect(),
            },
        );
    }
    found
}

impl Layers {
    /// The material of the layer at `at`.
    pub(super) fn material(&self, at: usize) -> Option<usize> {
        self.layers.get(at)?.1
    }

    /// The body of `extrusion` and `solid` in its layers: a solid of each, or several where the
    /// wall is stepped, with the layer's place among them. None where the body isn't one that's
    /// made of layers this way, or they don't add up to it.
    pub(super) fn solids(
        &self,
        extrusion: Option<&Extrusion>,
        solid: Option<&SolidShape>,
    ) -> Option<Vec<(usize, SolidShape)>> {
        if let Some(found) = self.solids_of_cut_wall(extrusion, solid) {
            return Some(found);
        }
        let extrusion = extrusion?;
        let total: f64 = self.layers.iter().map(|&(width, _)| width).sum();
        let fits = |across: f64| (across - total).abs() <= LAYER_THICKNESS_TOLERANCE_FEET;
        let upright = |profile: ProfileDef, from: f64, to: f64| SolidShape::PlacedExtrusion {
            profile,
            origin_feet: [0.0, 0.0, from],
            axis: [0.0, 0.0, 1.0],
            ref_direction: [1.0, 0.0, 0.0],
            depth_feet: to - from,
        };
        let count = self.layers.len();
        let mut found = Vec::with_capacity(count);
        let Some(exterior) = self.exterior else {
            if solid.is_some() || !fits(extrusion.height_feet) {
                return None;
            }
            let profile = extrusion
                .profile_override
                .clone()
                .unwrap_or(ProfileDef::Rectangle {
                    width_feet: extrusion.width_feet,
                    depth_feet: extrusion.depth_feet,
                });
            let mut top = extrusion.height_feet;
            for (at, &(width, _)) in self.layers.iter().enumerate() {
                let bottom = if at + 1 == count { 0.0 } else { top - width };
                if bottom >= top {
                    return None;
                }
                found.push((at, upright(profile.clone(), bottom, top)));
                top = bottom;
            }
            return Some(found);
        };
        let offset = |p: &Point2| p.0 * exterior[0] + p.1 * exterior[1];
        let prisms = wall_prisms(extrusion, solid)?;
        let offsets = || prisms.iter().flat_map(|prism| &prism.ring).map(offset);
        let inside = offsets().fold(f64::INFINITY, f64::min);
        let outside = offsets().fold(f64::NEG_INFINITY, f64::max);
        if !fits(outside - inside) {
            return None;
        }
        let area = |ring: &[Point2]| signed_area(ring).abs();
        let mut volume = 0.0;
        let mut face = outside;
        for (at, &(width, _)) in self.layers.iter().enumerate() {
            // The first and the last take what the widths are off by.
            let from = if at + 1 == count {
                f64::NEG_INFINITY
            } else {
                face - width
            };
            let to = if at == 0 { f64::INFINITY } else { face };
            face -= width;
            for prism in &prisms {
                let band = clip_ring_to_band(&prism.ring, exterior, from, to);
                if band.len() < 3 || area(&band) <= SLIVER_SQUARE_FEET {
                    continue;
                }
                exact_section(&band, &[])?;
                volume += area(&band) * (prism.high - prism.low);
                let profile = ProfileDef::ArbitraryClosed { points: band };
                found.push((at, upright(profile, prism.low, prism.high)));
            }
        }
        let whole: f64 = prisms
            .iter()
            .map(|prism| area(&prism.ring) * (prism.high - prism.low))
            .sum();
        ((volume - whole).abs() <= SAME_VOLUME * whole).then_some(found)
    }

    /// [`Self::solids`] for a wall whose body isn't upright prisms: one closed surface, as its
    /// saved mesh or where a roof cuts its top, or solids that each lie within one layer
    /// (RE-588).
    pub(super) fn solids_of_cut_wall(
        &self,
        extrusion: Option<&Extrusion>,
        solid: Option<&SolidShape>,
    ) -> Option<Vec<(usize, SolidShape)>> {
        let exterior = self.exterior?;
        let items = match solid? {
            SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            }
            | SolidShape::FacetedBrep {
                vertices_feet,
                triangles,
            } => {
                let widths: Vec<f64> = self.layers.iter().map(|&(width, _)| width).collect();
                return layers_of_mesh(vertices_feet, triangles, exterior, &widths);
            }
            SolidShape::Compound(items) => items,
            _ => return None,
        };
        // The wall's two faces, also where a whole layer is cut away.
        let ring = wall_prisms(extrusion?, None)?.pop()?.ring;
        let offset = |x: f64, y: f64| x * exterior[0] + y * exterior[1];
        let outside = ring
            .iter()
            .map(|p| offset(p.0, p.1))
            .fold(f64::NEG_INFINITY, f64::max);
        let across = |item: &SolidShape| -> Option<[f64; 2]> {
            match item {
                SolidShape::PlacedExtrusion {
                    origin_feet: [x, y, _],
                    axis: [ax, ay, _],
                    depth_feet,
                    ..
                } if (offset(*ax, *ay).abs() - 1.0).abs() < 1e-6 => {
                    let from = offset(*x, *y);
                    let to = from + depth_feet * offset(*ax, *ay);
                    Some([from.min(to), from.max(to)])
                }
                SolidShape::FacetedBrep { vertices_feet, .. } => {
                    let offsets = || vertices_feet.iter().map(|&[x, y, _]| offset(x, y));
                    Some([
                        offsets().fold(f64::INFINITY, f64::min),
                        offsets().fold(f64::NEG_INFINITY, f64::max),
                    ])
                }
                _ => None,
            }
        };
        let mut found = Vec::with_capacity(items.len());
        for item in items {
            // The layer its middle is in, and then it may reach no further than that.
            let [from, to] = across(item)?;
            let middle = (from + to) / 2.0;
            let mut outer = outside;
            let mut own = None;
            for (at, &(width, _)) in self.layers.iter().enumerate() {
                let inner = outer - width;
                if middle >= inner || at + 1 == self.layers.len() {
                    own = Some((inner, outer, at));
                    break;
                }
                outer = inner;
            }
            let (inner, outer, layer) = own?;
            if from < inner - LAYER_FACE_FEET || to > outer + LAYER_FACE_FEET {
                return None;
            }
            found.push((layer, item.clone()));
        }
        Some(found)
    }
}
