//! Type and instance materials, and the material list.

use super::*;
use crate::partition_name_candidates::{NameBucket, classify_name};

/// Give each element the materials its type's geometry uses (RE-82).
pub(super) fn attach_type_materials(
    materials: &BTreeMap<u32, Vec<String>>,
    elements: &mut [DecodedElement],
) {
    for element in elements.iter_mut() {
        // A type read from the element's own native record has no scanned map
        // that is the type's (RE-477).
        if element
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_FROM_NATIVE_RECORD_FIELD)
        {
            continue;
        }
        let type_id = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        });
        let Some(names) = type_id.and_then(|id| materials.get(&id)) else {
            continue;
        };
        if names.is_empty() {
            element.fields.push((
                TYPE_WITHOUT_GEOMETRY_FIELD.into(),
                InstanceField::Bool(true),
            ));
        }
        for name in names {
            element.fields.push((
                TYPE_MATERIAL_FIELD.into(),
                InstanceField::String(name.clone()),
            ));
        }
    }
}

/// Replace each family type's scanned materials with those its native
/// `m_geomTag2MaterialId` names ([`crate::native_type_materials`], RE-203)
/// where that names any and every one is named, for the types of columns,
/// doors, windows and products. The scanned order is kept where the two
/// name the same set. Returns the replaced types that also map geometry to
/// no material that their family shows ([`crate::native_family_forms`]),
/// whose instances take their own material parameters' or
/// `<Unnamed>` for it ([`attach_partly_unset_materials`]). A type the scan
/// found no map for whose native map holds geometry loses its empty list
/// (RE-299). On a release the native records are read on, a type keeps an
/// empty list only where its native record was read: one the read did not
/// reach, or every type where the read or the material names failed, loses
/// it, so its doors and windows are not written as openings alone on no
/// evidence (#1247). A type whose own map names none of the file's materials
/// loses what the scan read for it (RE-525). Left as scanned on other
/// releases.
pub(super) fn refine_type_materials(
    rf: &mut RevitFile,
    revit_version: u32,
    type_materials: &mut BTreeMap<u32, Vec<String>>,
    out: &PartitionSchemaMvp,
) -> RefinedTypes {
    let mut refined = RefinedTypes::default();
    if type_materials.is_empty() {
        return refined;
    }
    let types: BTreeSet<u64> = out
        .columns
        .iter()
        .chain(&out.doors)
        .chain(&out.windows)
        .chain(&out.products)
        .filter_map(|element| {
            element.fields.iter().find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => {
                    Some(u64::from(*id))
                }
                _ => None,
            })
        })
        .collect();
    let native = crate::native_document::Options::default()
        .releases
        .contains(&revit_version);
    let unproven = |type_materials: &mut BTreeMap<u32, Vec<String>>| -> BTreeSet<u32> {
        if !native {
            return BTreeSet::new();
        }
        let empty = type_materials
            .iter()
            .filter(|(_, list)| list.is_empty())
            .map(|(id, _)| *id)
            .collect();
        type_materials.retain(|_, list| !list.is_empty());
        empty
    };
    let Ok(records) = crate::elem_table::parse_records(rf) else {
        refined.unread = unproven(type_materials);
        return refined;
    };
    let declared = crate::elem_table::declared_ids(&records);
    let Ok(names) = crate::partition_materials::scan_material_names(rf, revit_version, &declared)
    else {
        refined.unread = unproven(type_materials);
        return refined;
    };
    let materials: BTreeSet<u32> = names.keys().copied().collect();
    let Ok((found, mapped, read)) =
        crate::native_type_materials::geometry_maps(rf, &types, &materials)
    else {
        refined.unread = unproven(type_materials);
        return refined;
    };
    // A family whose geometry with no material is all hidden or void has
    // no `<Unnamed>` in Revit's export (RE-204), and a material only its
    // hidden forms have is not exported (RE-205).
    let families: BTreeSet<u64> = found
        .values()
        .filter_map(|found| found.family)
        .chain(mapped.values().filter_map(|map| map.family))
        .collect();
    let forms = crate::native_family_forms::family_forms(rf, &families).unwrap_or_default();
    // RE-299: a type whose native map holds entries has geometry, though the
    // scan read no map in its block, every value being −1 or a material whose
    // name it did not read. Left with no list it would read as a type that
    // draws nothing, whose hosted doors and windows are written as their
    // openings alone (RE-84). One whose map is all −1 and whose family shows
    // none of that geometry (RE-204: every such form hidden or void, or none)
    // still draws nothing, and keeps the empty list.
    let draws = |type_id: u32| {
        mapped.get(&u64::from(type_id)).is_some_and(|map| {
            !map.all_unset
                || map
                    .family
                    .and_then(|family| forms.get(&family))
                    .and_then(|forms| forms.shows_unset)
                    != Some(false)
        })
    };
    type_materials.retain(|type_id, list| {
        let own = mapped.get(&u64::from(*type_id));
        if !list.is_empty() {
            // RE-525: the type's own map names none of the file's materials.
            let Some(map) = own.filter(|_| !found.contains_key(&u64::from(*type_id))) else {
                return true;
            };
            if map.all_unset && draws(*type_id) {
                refined.unset.insert(*type_id);
            }
            if !map.all_unset || draws(*type_id) {
                return false;
            }
            list.clear();
            return true;
        }
        if draws(*type_id) {
            return false;
        }
        if native && !read.contains(&u64::from(*type_id)) {
            refined.unread.insert(*type_id);
            return false;
        }
        true
    });
    for (type_id, found) in found {
        let Ok(type_id) = u32::try_from(type_id) else {
            continue;
        };
        let family = found.family.and_then(|family| forms.get(&family));
        let ids: Vec<u32> = found
            .materials
            .iter()
            .copied()
            .filter(|id| !family.is_some_and(|family| family.hidden_only.contains(id)))
            .collect();
        let shown = family.and_then(|family| family.shows_unset).unwrap_or(true);
        if ids.is_empty() {
            // Only hidden forms had materials: what is shown is the
            // geometry with none (RE-206).
            if found.unset && shown {
                type_materials.insert(
                    type_id,
                    vec![crate::partition_type_materials::UNNAMED_MATERIAL.to_string()],
                );
            }
            continue;
        }
        let resolved: Vec<String> = ids.iter().filter_map(|id| names.get(id).cloned()).collect();
        if resolved.len() != ids.len() {
            continue;
        }
        let scanned = type_materials.entry(type_id).or_default();
        let same: BTreeSet<&String> = scanned.iter().collect();
        if found.unset && shown {
            refined.partly_unset.insert(type_id);
        }
        if found.unset || same != resolved.iter().collect::<BTreeSet<_>>() {
            *scanned = resolved;
        }
    }
    refined
}

/// What [`refine_type_materials`] tells of the types beside the lists it corrects.
#[derive(Default)]
pub(super) struct RefinedTypes {
    /// The types that also map geometry their family shows to no material, whose
    /// instances take their own material parameters' or `<Unnamed>` for it.
    pub partly_unset: BTreeSet<u32>,
    /// The types that lost their empty list for want of a read.
    pub unread: BTreeSet<u32>,
    /// The types that map all the geometry their family shows to no material, for
    /// which the scan had read one (RE-525).
    pub unset: BTreeSet<u32>,
}

/// On Revit 2015 to 2023, hold what the scan read of each type's materials to the map
/// in the type's own record (RE-525, RE-473). A material that map does not name is not
/// the type's: the type takes the map's materials where the map gives every geometry
/// one and each has a name, and none otherwise. A type whose record or map is not read
/// keeps the scan's.
pub(super) fn hold_type_materials_to_records(
    rf: &mut RevitFile,
    revit_version: u32,
    type_materials: &mut BTreeMap<u32, Vec<String>>,
) {
    if type_materials.is_empty() {
        return;
    }
    let Ok(declared) = crate::elem_table::cached_declared_ids(rf) else {
        return;
    };
    let (materials, names) =
        crate::partition_materials::scan_materials_32(rf, revit_version, &declared);
    let types = type_materials.keys().copied().map(u64::from).collect();
    let Ok((found, mapped, _)) =
        crate::native_type_materials::geometry_maps(rf, &types, &materials)
    else {
        return;
    };
    type_materials.retain(|type_id, list| {
        let type_id = u64::from(*type_id);
        if !mapped.contains_key(&type_id) {
            return true;
        }
        let Some(own) = found.get(&type_id) else {
            return false;
        };
        let named: Option<Vec<String>> = own
            .materials
            .iter()
            .map(|id| names.get(id).cloned())
            .collect();
        let named = named.unwrap_or_default();
        if list.iter().all(|name| named.contains(name)) {
            return true;
        }
        *list = named;
        !own.unset && !list.is_empty()
    });
}

/// Give each instance of a type in `partly_unset`, which maps some geometry
/// to no material, the materials its own material parameters name
/// (`instance_materials`, RE-200), or else `<Unnamed>` (RE-149), alongside
/// its type's (RE-203): Revit's export does, on Snowdon Towers' 31 "Sink
/// Vanity-Round", 21 refrigerators and RE1 Architecture's microwave. A type
/// whose forms with no material are all hidden or void is not in
/// `partly_unset` (RE-204: Snowdon's 21 washer-dryers, where Revit writes no
/// `<Unnamed>`).
pub(super) fn attach_partly_unset_materials(
    partly_unset: &BTreeSet<u32>,
    instance_materials: &BTreeMap<u32, Vec<String>>,
    elements: &mut [DecodedElement],
) {
    for element in elements.iter_mut() {
        let type_id = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        });
        if !type_id.is_some_and(|id| partly_unset.contains(&id)) {
            continue;
        }
        let names = element
            .id
            .and_then(|id| instance_materials.get(&id))
            .cloned()
            .unwrap_or_else(|| vec![crate::partition_type_materials::UNNAMED_MATERIAL.into()]);
        for name in names {
            let present = element.fields.iter().any(|(field, value)| {
                field == TYPE_MATERIAL_FIELD
                    && matches!(value, InstanceField::String(s) if *s == name)
            });
            if !present {
                element
                    .fields
                    .push((TYPE_MATERIAL_FIELD.into(), InstanceField::String(name)));
            }
        }
    }
}

/// The material names the instance parameters of each column, door, window
/// and product whose type is one of `unset_types` give it, by the instance's ElementId
/// ([`crate::native_instance_materials`], RE-200). Empty where the native
/// record path or the material names are not read.
pub(super) fn instance_parameter_material_names(
    rf: &mut RevitFile,
    revit_version: u32,
    unset_types: &BTreeSet<u32>,
    out: &PartitionSchemaMvp,
) -> BTreeMap<u32, Vec<String>> {
    let instances: BTreeSet<u64> = out
        .columns
        .iter()
        .chain(&out.doors)
        .chain(&out.windows)
        .chain(&out.products)
        .filter(|element| {
            element.fields.iter().any(|(name, value)| {
                matches!(value, InstanceField::ElementId { id, .. }
                    if name == TYPE_ID_FIELD && unset_types.contains(id))
            })
        })
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    if instances.is_empty() {
        return BTreeMap::new();
    }
    let Ok(declared) = crate::elem_table::cached_declared_ids(rf) else {
        return BTreeMap::new();
    };
    let Ok(names) = crate::partition_materials::scan_material_names(rf, revit_version, &declared)
    else {
        return BTreeMap::new();
    };
    let materials: BTreeSet<u32> = names.keys().copied().collect();
    let Ok(found) =
        crate::native_instance_materials::instance_parameter_materials(rf, &instances, &materials)
    else {
        return BTreeMap::new();
    };
    found
        .into_iter()
        .filter_map(|(instance, ids)| {
            let instance = u32::try_from(instance).ok()?;
            let resolved: Vec<String> =
                ids.iter().filter_map(|id| names.get(id).cloned()).collect();
            // Every value named, or none taken: a set missing a material
            // would be a wrong set, where `<Unnamed>` is Revit's fallback.
            (resolved.len() == ids.len()).then_some((instance, resolved))
        })
        .collect()
}

/// Give each element whose type draws its geometry with no material of its
/// own, and that has no type material yet, the materials its own material
/// parameters name (`instance_materials`, RE-200), or else the material
/// Revit's export writes for such geometry,
/// [`crate::partition_type_materials::UNNAMED_MATERIAL`] (RE-149). Doors,
/// windows, walls and slabs are left alone: a door or window type without a
/// material map is written as its opening (RE-84).
pub(super) fn attach_unnamed_materials(
    unset_types: &BTreeSet<u32>,
    instance_materials: &BTreeMap<u32, Vec<String>>,
    elements: &mut [DecodedElement],
) {
    for element in elements.iter_mut() {
        if element
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_MATERIAL_FIELD)
        {
            continue;
        }
        let type_id = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        });
        if type_id.is_some_and(|id| unset_types.contains(&id)) {
            // The type draws geometry, so it is not a type without
            // geometry (RE-84), which `attach_type_materials` took its empty
            // map to mean; a hosted instance would otherwise be written as
            // its opening alone (reported by Cursor Bugbot on #580).
            element
                .fields
                .retain(|(name, _)| name != TYPE_WITHOUT_GEOMETRY_FIELD);
            let names = element
                .id
                .and_then(|id| instance_materials.get(&id))
                .cloned()
                .unwrap_or_else(|| vec![crate::partition_type_materials::UNNAMED_MATERIAL.into()]);
            for name in names {
                element
                    .fields
                    .push((TYPE_MATERIAL_FIELD.into(), InstanceField::String(name)));
            }
        }
    }
}

/// Give each family instance that has a Structural Material of its own that one, in place of
/// its type's, where its type draws in nothing else
/// ([`crate::native_instance_materials::structural_types`], RE-547): Revit's exports write
/// it for 1,471 of 1,471 such elements of six projects. A wall foundation is given its
/// type's.
pub(super) fn attach_structural_materials(
    rf: &mut RevitFile,
    elements: [&mut Vec<DecodedElement>; 2],
) {
    use crate::native_instance_materials as structural;
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(u64::from(*id)),
            _ => None,
        })
    };
    let types: BTreeSet<u64> = elements
        .iter()
        .flat_map(|elements| elements.iter().filter_map(type_of))
        .collect();
    let Ok(types) = structural::structural_types(rf, &types) else {
        return;
    };
    let instances: BTreeMap<u64, bool> = elements
        .iter()
        .flat_map(|elements| elements.iter())
        .filter_map(|element| {
            let set = types.by_parameter.get(&type_of(element)?)?;
            Some((element.id.map(u64::from)?, *set))
        })
        .collect();
    let records = crate::partition_materials::material_records(rf);
    let materials = records.keys().copied().collect();
    let Ok(own) = structural::own_structural_materials(rf, &instances, &materials) else {
        return;
    };
    for element in elements.into_iter().flatten() {
        let material = element
            .id
            .and_then(|id| own.get(&u64::from(id)))
            .or_else(|| types.foundations.get(&type_of(element)?))
            .and_then(|material| records.get(material));
        if let Some(material) = material {
            // An unset type map is taken for a type without geometry (RE-84), which this
            // one isn't.
            element.fields.retain(|(field, _)| {
                field != TYPE_MATERIAL_FIELD && field != TYPE_WITHOUT_GEOMETRY_FIELD
            });
            element.fields.push((
                TYPE_MATERIAL_FIELD.into(),
                InstanceField::String(material.name.clone()),
            ));
        }
    }
}

/// Put the materials a family instance sets for its own parameters in the place of its type's
/// ([`crate::native_instance_materials::own_parameter_materials`], RE-549), as Revit's exports
/// do: `rac_basic`'s windows, whose frames are another aluminium than their type's.
pub(super) fn attach_own_parameter_materials(
    rf: &mut RevitFile,
    elements: [&mut Vec<DecodedElement>; 4],
) {
    let instances: BTreeMap<u64, u64> = elements
        .iter()
        .flat_map(|elements| elements.iter())
        .filter_map(|element| {
            let mut type_id = None;
            let mut drawn = false;
            for (name, value) in &element.fields {
                match value {
                    InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => {
                        type_id = Some(u64::from(*id));
                    }
                    _ => drawn |= name == TYPE_MATERIAL_FIELD,
                }
            }
            Some((u64::from(element.id?), type_id.filter(|_| drawn)?))
        })
        .collect();
    let records = crate::partition_materials::material_records(rf);
    let materials = records.keys().copied().collect();
    let Ok(replaced) =
        crate::native_instance_materials::own_parameter_materials(rf, &instances, &materials)
    else {
        return;
    };
    let name = |id: &u32| records.get(id).map(|material| material.name.clone());
    for element in elements.into_iter().flatten() {
        let Some(replaced) = element.id.and_then(|id| replaced.get(&u64::from(id))) else {
            continue;
        };
        // Every one from the type's list, so that one replacement isn't replaced again.
        let by_name: BTreeMap<String, _> = replaced
            .iter()
            .filter_map(|(material, replacement)| Some((name(material)?, replacement)))
            .collect();
        let mut names: Vec<String> = Vec::new();
        for (field, value) in &element.fields {
            let InstanceField::String(of_type) = value else {
                continue;
            };
            if field != TYPE_MATERIAL_FIELD {
                continue;
            }
            let (kept, own) = match by_name.get(of_type) {
                Some(replacement) => (replacement.kept, Some(&replacement.own)),
                None => (true, None),
            };
            let own = own.into_iter().flatten().filter_map(name);
            for drawn in kept.then(|| of_type.clone()).into_iter().chain(own) {
                if !names.contains(&drawn) {
                    names.push(drawn);
                }
            }
        }
        set_type_materials(element, names);
    }
}

/// Give each family instance the materials its solids are drawn in
/// ([`crate::native_solid_materials`], RE-550), in place of what its type's map and its
/// parameters gave: Revit's exports list those for every one of 30,238 elements of 17
/// projects. A curtain wall's mullions and panels keep their type's or their category's
/// (RE-166, RE-377).
pub(super) fn attach_solid_materials(rf: &mut RevitFile, elements: [&mut Vec<DecodedElement>; 4]) {
    use crate::native_solid_materials::{family_instances, solid_materials};
    use crate::partition_type_materials::UNNAMED_MATERIAL;
    let ids: BTreeSet<u64> = elements
        .iter()
        .flat_map(|elements| elements.iter())
        .filter(|element| !CURTAIN_AXES_CLASSES.contains(&element.class.as_str()))
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let found = family_instances(rf, &ids).and_then(|ids| solid_materials(rf, &ids));
    let Ok(found) = found else {
        return;
    };
    let records = crate::partition_materials::material_records(rf);
    for element in elements.into_iter().flatten() {
        let Some(found) = element.id.and_then(|id| found.get(&u64::from(id))) else {
            continue;
        };
        let names: Option<Vec<String>> = found
            .materials
            .iter()
            .map(|id| Some(records.get(id)?.name.clone()))
            .chain(found.unset.then(|| Some(UNNAMED_MATERIAL.to_string())))
            .collect();
        if let Some(names) = names {
            set_type_materials(element, names);
        }
    }
}

/// Give each run, landing and support of a stair, and each railing, the materials its type
/// and its parts are drawn in ([`crate::native_stair_materials`],
/// [`crate::native_railing_materials`], RE-548), `<Unnamed>` for one that is unset. A railing
/// whose parts aren't read has none: a railing type's own data holds no map of them.
pub(super) fn attach_stair_and_railing_materials(
    rf: &mut RevitFile,
    products: &mut [DecodedElement],
) {
    use crate::partition_type_materials::UNNAMED_MATERIAL;
    let mut parts: BTreeMap<u64, u64> = BTreeMap::new();
    let mut railings: BTreeSet<u64> = BTreeSet::new();
    for element in products.iter() {
        let Some(id) = element.id.map(u64::from) else {
            continue;
        };
        if element.class == "Railing" {
            railings.insert(id);
        } else if STAIR_PART_CLASSES.contains(&element.class.as_str()) {
            let type_id = element.fields.iter().find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
                _ => None,
            });
            parts.extend(type_id.map(|type_id| (id, u64::from(type_id))));
        }
    }
    let mut found =
        crate::native_stair_materials::stair_part_materials(rf, &parts).unwrap_or_default();
    found.extend(
        crate::native_railing_materials::railing_materials(rf, &railings).unwrap_or_default(),
    );
    let records = crate::partition_materials::material_records(rf);
    for element in products.iter_mut() {
        let id = element.id.map(u64::from);
        let names: Option<Vec<String>> = id.and_then(|id| found.get(&id)).and_then(|materials| {
            materials
                .iter()
                .map(|material| match material {
                    Some(id) => Some(records.get(id)?.name.clone()),
                    None => Some(UNNAMED_MATERIAL.to_string()),
                })
                .collect()
        });
        if names.is_some() || element.class == "Railing" {
            set_type_materials(element, names.unwrap_or_default());
        }
    }
}

/// Give each curtain wall mullion and panel ([`CURTAIN_AXES_CLASSES`]) the
/// material its type holds ([`crate::partition_curtain_materials`], RE-166),
/// by name, as Revit's export associates it, in place of what a type map gave
/// (RE-367). A panel of Revit 2015 to 2023 is given the material the Object
/// Styles give the Curtain Panels category where they give one, as Revit's
/// export does, and its type's otherwise (RE-377).
pub(super) fn attach_curtain_materials(
    rf: &mut RevitFile,
    revit_version: u32,
    products: &mut [DecodedElement],
) {
    use crate::partition_curtain_materials as pcm;
    let is_part = |element: &DecodedElement| CURTAIN_AXES_CLASSES.contains(&element.class.as_str());
    let narrow = CURTAIN_32BIT_REVIT_VERSIONS.contains(&revit_version);
    if !(narrow || pcm::supports_revit_version(revit_version)) || !products.iter().any(is_part) {
        return;
    }
    let Ok(records) = crate::elem_table::parse_records(rf) else {
        return;
    };
    let declared = crate::elem_table::declared_ids(&records);
    let names = if narrow {
        crate::partition_materials::scan_materials_32(rf, revit_version, &declared).1
    } else {
        let Ok(names) =
            crate::partition_materials::scan_material_names(rf, revit_version, &declared)
        else {
            return;
        };
        names
    };
    let materials: BTreeSet<u32> = names.keys().copied().collect();
    let Ok(type_materials) = pcm::scan_curtain_type_materials(rf, revit_version, &materials) else {
        return;
    };
    // Revit's export gives the 67 plates of the one Revit 2018 project whose
    // Curtain Panels category holds a material, in the category's two graphics
    // styles, that material, where their type's `m_renderStyleId` is another; on
    // every other model with plates the category holds none and Revit gives the
    // type's (RE-377). Measured on Revit 2015 to 2023 only: no model of 2024 or
    // later has a category that holds one, so those panels keep their type's.
    let panel_category_material = if narrow {
        pcm::category_material(
            rf,
            &materials,
            crate::partition_element_records::OST_CURTAIN_WALL_PANELS,
        )
        .ok()
        .flatten()
        .and_then(|material| names.get(&material))
    } else {
        None
    };
    // A part's type's own material replaces what its map gave, which on Autodesk's
    // `rac_advanced` 2024 is one wrong material on every part (RE-367), as it
    // does `<Unnamed>` (RE-201).
    for element in products.iter_mut().filter(|element| is_part(element)) {
        let type_id = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        });
        let from_category = (element.class == CURTAIN_WALL_PANEL_CLASS)
            .then_some(panel_category_material)
            .flatten();
        let Some(name) = from_category.or_else(|| {
            type_id
                .and_then(|id| type_materials.get(&id))
                .and_then(|material| names.get(material))
        }) else {
            continue;
        };
        element
            .fields
            .retain(|(field, _)| field != TYPE_MATERIAL_FIELD);
        element.fields.push((
            TYPE_MATERIAL_FIELD.into(),
            InstanceField::String(name.clone()),
        ));
    }
}

/// Whether `element`'s only type material is
/// [`crate::partition_type_materials::UNNAMED_MATERIAL`].
pub(super) fn has_unnamed_material_only(element: &DecodedElement) -> bool {
    use crate::partition_type_materials::UNNAMED_MATERIAL;
    let mut materials = element
        .fields
        .iter()
        .filter(|(name, _)| name == TYPE_MATERIAL_FIELD)
        .peekable();
    materials.peek().is_some()
        && materials
            .all(|(_, value)| matches!(value, InstanceField::String(s) if s == UNNAMED_MATERIAL))
}

/// Replace `element`'s type materials with `names`.
pub(super) fn set_type_materials(element: &mut DecodedElement, names: Vec<String>) {
    element
        .fields
        .retain(|(name, _)| name != TYPE_MATERIAL_FIELD);
    for name in names {
        element
            .fields
            .push((TYPE_MATERIAL_FIELD.into(), InstanceField::String(name)));
    }
}

/// A column with only `<Unnamed>` takes a layer of the wall it was first
/// joined to (RE-202, #355; [`crate::native_column_joins`]): the first join
/// among the walls that overlap it ([`COLUMN_JOINED_WALL_FIELD`]) where any
/// do, so that a foundation wall below it is passed over (RE-205). Its
/// exterior layer where the column stands out past both of the wall's faces
/// or its box centre is on the wall's exterior side, the interior layer
/// otherwise. Revit's export gives all 108 of Snowdon Towers' off-centre
/// columns that layer. The rule for a column past both faces rests on one
/// column whose wall's two faces differ (1366814): the other 50 such columns
/// are in walls with the same material on both faces. A column whose wall is
/// not straight, or whose layer on that side has no named material, is left
/// alone.
///
/// [`COLUMN_JOINED_WALL_FIELD`]: crate::element_record_column_cuts::COLUMN_JOINED_WALL_FIELD
pub(super) fn attach_first_join_materials(
    rf: &mut RevitFile,
    joined: Option<&BTreeMap<u64, Vec<u64>>>,
    columns: &mut [DecodedElement],
    walls: &[DecodedElement],
) {
    use crate::element_record_column_cuts::COLUMN_JOINED_WALL_FIELD;
    use crate::element_record_wall_joins::WALL_THICKNESS_FIELD;
    use crate::native_column_joins as joins;
    let float = |element: &DecodedElement, wanted: &str| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let Some(joined) = joined else {
        return;
    };
    let first: BTreeMap<u64, u64> = columns
        .iter()
        .filter(|column| has_unnamed_material_only(column))
        .filter_map(|column| {
            let id = u64::from(column.id?);
            let order = joined.get(&id)?;
            let overlapping: BTreeSet<u64> = column
                .fields
                .iter()
                .filter_map(|(name, value)| match value {
                    InstanceField::ElementId { id, .. } if name == COLUMN_JOINED_WALL_FIELD => {
                        Some(u64::from(*id))
                    }
                    _ => None,
                })
                .collect();
            let wall = order
                .iter()
                .find(|wall| overlapping.contains(wall))
                .or_else(|| order.first())?;
            Some((id, *wall))
        })
        .collect();
    // Each wall's layers, thickness and centreline point (RE-54).
    struct WallData {
        layers: Vec<Option<String>>,
        thickness: Option<f64>,
        axis: Option<[f64; 2]>,
    }
    let wall_data: BTreeMap<u64, WallData> = walls
        .iter()
        .filter_map(|wall| {
            let id = u64::from(wall.id?);
            if !first.values().any(|joined| *joined == id) {
                return None;
            }
            let bands = wall
                .fields
                .iter()
                .find_map(|(name, value)| (name == WALL_LAYERS_FIELD).then_some(value))
                .and_then(layer_bands_from_field)?;
            let names: Vec<Option<String>> = bands.into_iter().map(|band| band.name).collect();
            let [ax, ay] = WALL_AXIS_START_FIELDS.map(|name| float(wall, name));
            let axis = ax.zip(ay).map(|(x, y)| [x, y]);
            (!names.is_empty()).then_some((
                id,
                WallData {
                    layers: names,
                    thickness: float(wall, WALL_THICKNESS_FIELD),
                    axis,
                },
            ))
        })
        .collect();
    let Ok(sides) = joins::wall_sides(rf, &wall_data.keys().copied().collect()) else {
        return;
    };
    for column in columns.iter_mut() {
        let Some(id) = column.id.map(u64::from) else {
            continue;
        };
        let Some(wall) = first.get(&id) else {
            continue;
        };
        let (Some(x), Some(y)) = (float(column, "m_locationX"), float(column, "m_locationY"))
        else {
            continue;
        };
        let (Some(data), Some(side)) = (wall_data.get(wall), sides.get(wall)) else {
            continue;
        };
        let (layers, thickness, axis) = (&data.layers, data.thickness, data.axis);
        // How far the column's box reaches each way across the wall.
        let reach = match (float(column, "m_bboxWidth"), float(column, "m_bboxDepth")) {
            (Some(width), Some(depth)) => {
                (side.exterior[0].abs() * width + side.exterior[1].abs() * depth) / 2.0
            }
            _ => 0.0,
        };
        let centre = side.offset([x, y], axis.unwrap_or(side.origin));
        let past_both = thickness.is_some_and(|thickness| {
            axis.is_some() && centre - reach < -thickness / 2.0 && centre + reach > thickness / 2.0
        });
        let layer = if past_both || side.is_exterior([x, y]) {
            layers.first()
        } else {
            layers.last()
        };
        if let Some(Some(layer)) = layer {
            set_type_materials(column, vec![layer.clone()]);
        }
    }
}

/// An instance of rendered content (a family whose
/// `Family.m_eRenderModelType` is 4: RPC people and plants, Snowdon Towers'
/// Honey-Locust trees) has the one material `<Unnamed>`, as Revit's export
/// writes it (RE-202, #355; [`crate::native_rendered_content`]).
pub(super) fn attach_rendered_content_materials(
    rf: &mut RevitFile,
    products: &mut [DecodedElement],
) {
    use crate::partition_type_materials::UNNAMED_MATERIAL;
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(u64::from(*id)),
            _ => None,
        })
    };
    let types: BTreeSet<u64> = products.iter().filter_map(type_of).collect();
    let Ok(rendered) = crate::native_rendered_content::rendered_content_types(rf, &types) else {
        return;
    };
    for element in products.iter_mut() {
        if type_of(element).is_some_and(|id| rendered.contains(&id)) {
            set_type_materials(element, vec![UNNAMED_MATERIAL.to_string()]);
        }
    }
}

/// A column whose type draws with no material and that walls are joined to
/// takes the joined walls' material (#355): Revit's export gives the 149
/// columns of `2024_Core_Interior.rvt` that walls are joined to "Default
/// Wall", the material of those walls, and `<Unnamed>` to the 107 no wall
/// joins. Only when every joined wall's layers name the same one set of
/// materials; otherwise the column keeps `<Unnamed>`.
pub(super) fn attach_joined_wall_materials(
    columns: &mut [DecodedElement],
    walls: &[DecodedElement],
) {
    use crate::element_record_column_cuts::COLUMN_JOINED_WALL_FIELD;
    use crate::partition_type_materials::UNNAMED_MATERIAL;

    let wall_materials: BTreeMap<u32, BTreeSet<String>> = walls
        .iter()
        .filter_map(|wall| {
            let layers = element_layers_from_fields(&wall.fields)?;
            let names: Option<BTreeSet<String>> =
                layers.layers.iter().map(|band| band.name.clone()).collect();
            Some((wall.id?, names.filter(|n| !n.is_empty())?))
        })
        .collect();
    for column in columns.iter_mut() {
        let unnamed_only = column
            .fields
            .iter()
            .filter(|(name, _)| name == TYPE_MATERIAL_FIELD)
            .all(|(_, value)| matches!(value, InstanceField::String(s) if s == UNNAMED_MATERIAL));
        let has_material = column
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_MATERIAL_FIELD);
        if !(unnamed_only && has_material) {
            continue;
        }
        let joined: Vec<u32> = column
            .fields
            .iter()
            .filter_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == COLUMN_JOINED_WALL_FIELD => {
                    Some(*id)
                }
                _ => None,
            })
            .collect();
        let sets: Vec<&BTreeSet<String>> = joined
            .iter()
            .filter_map(|id| wall_materials.get(id))
            .collect();
        let Some(first) = sets.first() else {
            continue;
        };
        if sets.len() != joined.len() || sets.iter().any(|set| set != first) {
            continue;
        }
        let names = (*first).clone();
        column
            .fields
            .retain(|(name, _)| name != TYPE_MATERIAL_FIELD);
        for name in names {
            column
                .fields
                .push((TYPE_MATERIAL_FIELD.into(), InstanceField::String(name)));
        }
    }
}

/// Every material the file declares, from its `OST_Materials` record
/// (RE-28), with the name (RE-58) and shading colour (RE-53) read from its
/// own object, in ElementId order; on Revit 2023 from its material objects
/// (RE-113, RE-116). A record whose name is not found is left out. `None`
/// on a release those layouts are not measured on, where the partition
/// display-name strings stand in ([`materials_from_names`]).
pub(super) fn materials_from_records(
    rf: &mut RevitFile,
    revit_version: u32,
) -> Option<Vec<DecodedElement>> {
    use crate::partition_materials as pm;
    let revit_2023 = crate::partition_element_records_2023::is_32bit_release(revit_version);
    if !pm::MATERIALS_SUPPORTED_REVIT_VERSIONS.contains(&revit_version) && !revit_2023 {
        return None;
    }
    let declared = crate::elem_table::declared_ids(&crate::elem_table::parse_records(rf).ok()?);
    // Revit 2023 has no material records; its materials are the objects
    // carrying the 2023 material tag (RE-113).
    let (ids, names) = if revit_2023 {
        pm::scan_materials_32(rf, revit_version, &declared)
    } else {
        let ids: BTreeSet<u32> = crate::partition_type_records::scan_type_records(
            rf,
            revit_version,
            crate::partition_type_records::OST_MATERIALS,
            &declared,
        )
        .ok()?
        .iter()
        .map(|record| record.element_id)
        .collect();
        (
            ids,
            pm::scan_material_names(rf, revit_version, &declared).ok()?,
        )
    };
    let appearances = pm::scan_material_appearances(rf, revit_version, &declared).ok()?;
    Some(
        ids.into_iter()
            .filter_map(|id| {
                let name = names.get(&id)?;
                let mut fields = vec![("m_name".into(), InstanceField::String(name.clone()))];
                if let Some(appearance) = appearances.get(&id) {
                    fields.push((
                        "m_color".into(),
                        InstanceField::Integer {
                            value: i64::from(appearance.color_packed()),
                            signed: false,
                            size: 4,
                        },
                    ));
                    fields.push((
                        "m_transparency".into(),
                        InstanceField::Float {
                            value: f64::from(appearance.transparency),
                            size: 4,
                        },
                    ));
                }
                fields.push((
                    "m_source".into(),
                    InstanceField::String("partition_materials".into()),
                ));
                Some(DecodedElement {
                    id: Some(id),
                    class: "Material".into(),
                    fields,
                    byte_range: 0..0,
                    provenance: ElementProvenance::partition(
                        "partition",
                        0,
                        "partition_materials",
                        "partition_materials::material_record",
                        0.9,
                        None::<String>,
                    ),
                })
            })
            .collect(),
    )
}

pub(super) fn materials_from_names(
    name_set: &BTreeSet<(NameBucket, String)>,
) -> Vec<DecodedElement> {
    name_set
        .iter()
        .filter(|(b, n)| *b == NameBucket::MaterialLike && is_strict_material_name(n))
        .enumerate()
        .map(|(i, (_, name))| {
            DecodedElement {
                id: None,
                class: "Material".into(),
                fields: vec![
                    ("m_name".into(), InstanceField::String(name.clone())),
                    (
                        "m_source".into(),
                        InstanceField::String("partition_schema_mvp".into()),
                    ),
                ],
                byte_range: i..i,
                provenance: Default::default(),
            }
            .with_provenance(ElementProvenance::partition(
                "partition",
                i,
                "partition_schema_mvp",
                "partition_schema_mvp::material_name",
                0.6,
                None::<String>,
            ))
        })
        .collect()
}

/// Reject schedule / schema / compound material path noise.
pub fn is_strict_material_name(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 3 || t.len() > 48 {
        return false;
    }
    if t.contains(':') || t.contains('/') || t.contains('\\') || t.contains('.') {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if lower.contains("schema") || lower.ends_with(" material") || lower.contains("default") {
        return false;
    }
    // Keep classify_name's material bucket; just tighten.
    classify_name(t) == Some(NameBucket::MaterialLike)
}
