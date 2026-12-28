//! Door and window openings, sizes, cut loops, facings, original symbols and instance axes.

use super::*;
use crate::le_bytes;

/// Give each door and window whose transform (RE-87) is found its facing
/// ([`OPENING_FACING_FIELDS`]).
pub(super) fn attach_opening_facings(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 2],
) {
    let ids: BTreeSet<u32> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter_map(|element| element.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    let Ok(transforms) =
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
    else {
        return;
    };
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(transform) = element.id.and_then(|id| transforms.get(&id)) else {
            continue;
        };
        let [x, y, _] = transform.axes[1];
        for (name, value) in OPENING_FACING_FIELDS.iter().zip([x, y]) {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
    }
}

/// The plan facing [`OPENING_FACING_FIELDS`] record.
pub fn opening_facing_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [x, y] = OPENING_FACING_FIELDS.map(float);
    Some([x?, y?])
}

/// The hand flip and facing flip [`OPENING_FLIP_FIELDS`] record.
pub fn opening_flips_from_fields(fields: &[(String, InstanceField)]) -> Option<[bool; 2]> {
    let flag = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Bool(flag) if name == wanted => Some(*flag),
            _ => None,
        })
    };
    let [hand, facing] = OPENING_FLIP_FIELDS.map(flag);
    Some([hand?, facing?])
}

/// The plan direction of a straight wall's level line
/// [`WALL_NATIVE_DIRECTION_FIELDS`] record.
pub fn wall_native_direction_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [x, y] = WALL_NATIVE_DIRECTION_FIELDS.map(float);
    Some([x?, y?])
}

/// The plan direction of the X axis of a door's or window's Revit placement
/// [`OPENING_PLACEMENT_X_AXIS_FIELDS`] record.
pub fn opening_placement_x_axis_from_fields(
    fields: &[(String, InstanceField)],
) -> Option<[f64; 2]> {
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [x, y] = OPENING_PLACEMENT_X_AXIS_FIELDS.map(float);
    Some([x?, y?])
}

/// The least the dot product of a stored X axis and the straight wall's
/// direction (two unit vectors) may be, in absolute value, for the door or
/// window to be one RE-343's Rule 1 measures: its X runs along the wall
/// (RE-343 Rule 2). A door whose X is across the wall, or oblique to it, so
/// that its host is not its own wall, is left as it is. Every one of the 1,061
/// placed in the open models has 0.999999 or more (the rejects are about 1e-15).
const OPENING_ALONG_WALL_MIN: f64 = 0.999;

/// A host wall's plan direction, whether the stored X of a door or window set
/// in it is reversed, and the wall, where it is the one the element's own
/// native record names rather than one rvt-rs binds (RE-474).
type WallAndFlip = ([f64; 2], bool, Option<u32>);

/// Whether a door's or window's placement X axis was taken from the wall its
/// own native record names ([`OPENING_PLACEMENT_FROM_STORED_HOST_FIELD`]).
pub fn opening_placement_from_stored_host(fields: &[(String, InstanceField)]) -> bool {
    fields.iter().any(|(name, value)| {
        name == OPENING_PLACEMENT_FROM_STORED_HOST_FIELD
            && matches!(value, InstanceField::Bool(true))
    })
}

/// Give each door and window set in a plain wall the plan direction of the X
/// axis of its Revit placement ([`OPENING_PLACEMENT_X_AXIS_FIELDS`], RE-347):
/// its stored X axis (RE-87), reversed where `m_hand_flipped` differs from
/// `m_facing_flipped` (RE-343 Rule 1). Only for an element
///
/// - whose host (`OPENING_HOST_FIELD`) is a wall that is not a curtain wall
///   and whose native record gives a straight level line
///   ([`WALL_NATIVE_DIRECTION_FIELDS`]),
/// - whose two flips are read,
/// - whose stored transform is upright and whose X runs along that line
///   ([`OPENING_ALONG_WALL_MIN`]), and
/// - whose X is within [`INSTANCE_TURN_MIN_RADIANS`] of one of the model's
///   axes (one turned further keeps its turned box, RE-87).
///
/// A door or window rvt-rs binds to no such wall gets the same from the wall
/// its own native record's `m_hostId` names, where that is a curtain wall
/// whose native record gives a straight level line and a flip. On Revit 2023
/// to 2027 its stored X is reversed when exactly one of the two flips differing
/// and the curtain wall being flipped (`m_isFlipped`) is true, and it is
/// marked [`OPENING_PLACEMENT_FROM_STORED_HOST_FIELD`] (RE-474, RE-616).
/// Revit's export cuts no opening for a door in a curtain wall (RE-357), so
/// rvt-rs binds it to no wall. On the doors of the BIM4LCA office and RE1
/// Architecture whose `m_hostId` names such a curtain wall, that is Revit's
/// placement X on every one (273 of 273 over the office's four files, 1 of 1
/// on RE1), where the flips alone are wrong on 21 to 23 of them per file. The
/// wall's flip is no part of the rule for an element set in a plain wall:
/// there the flips alone are exact.
///
/// On Revit 2015 to 2022 the stored X of a door in a curtain wall is not
/// reversed at all, and is not marked as placed from a stored host (RE-616).
/// Revit's own IFC exports give the stored X itself on all five such doors in
/// the 2019 and 2020 saves of `rac_basic_sample_project` (four of them on a
/// flipped wall, one on an unflipped one), and on all 17 in the 2019
/// `rac_advanced_sample_project` (nine on flipped walls); 2022 has no
/// same-year oracle here. On the 2023
/// `rac_basic_sample_project` save, Revit 2023's own IFC2X3 and IFC4 exports
/// give the reversed axis on those four doors, as the 2024 file does: from
/// Revit 2023 the wall flip and the stored-host marker are part of the rule.
///
/// Run after `attach_cut_loop_sizes`, which gives the flips on Revit 2024 to
/// 2027 (`CUT_LOOP_REVIT_VERSIONS`) and may rebind the host (RE-245).
pub(super) fn attach_opening_placement_axes(
    rf: &mut RevitFile,
    revit_version: u32,
    walls: &[DecodedElement],
    groups: [&mut Vec<DecodedElement>; 2],
) {
    let directions: BTreeMap<u32, [f64; 2]> = walls
        .iter()
        .filter(|wall| wall.class != CURTAIN_WALL_CLASS)
        .filter_map(|wall| Some((wall.id?, wall_native_direction_from_fields(&wall.fields)?)))
        .collect();
    // RE-474: the doors rvt-rs binds to no wall are set in curtain walls,
    // which are read for this rule alone.
    let curtain_directions: BTreeMap<u32, [f64; 2]> = walls
        .iter()
        .filter(|wall| wall.class == CURTAIN_WALL_CLASS)
        .filter_map(|wall| Some((wall.id?, wall_native_direction_from_fields(&wall.fields)?)))
        .collect();
    let flipped: BTreeMap<u32, bool> = walls
        .iter()
        .filter_map(|wall| {
            let id = wall.id?;
            wall.fields.iter().find_map(|(name, value)| match value {
                InstanceField::Bool(flip) if name == WALL_NATIVE_FLIPPED_FIELD => Some((id, *flip)),
                _ => None,
            })
        })
        .collect();
    if directions.is_empty() {
        return;
    }
    let host_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == OPENING_HOST_FIELD => Some(*id),
            _ => None,
        })
    };
    // Each door and window set in such a wall: the wall's direction and
    // whether its two flips differ. For an element bound to no plain wall,
    // the last field is the curtain wall its native record names.
    let mut wanted: BTreeMap<u32, WallAndFlip> = BTreeMap::new();
    // RE-474: the ones bound to no such wall, by whether their flips differ.
    let mut unbound: BTreeMap<u64, bool> = BTreeMap::new();
    for element in groups.iter().flat_map(|elements| elements.iter()) {
        let (Some(id), Some([hand, facing])) =
            (element.id, opening_flips_from_fields(&element.fields))
        else {
            continue;
        };
        match host_of(element).and_then(|host| directions.get(&host)) {
            Some(wall) => {
                wanted.insert(id, (*wall, hand != facing, None));
            }
            None => {
                unbound.insert(u64::from(id), hand != facing);
            }
        }
    }
    if !unbound.is_empty() {
        let ids: BTreeSet<u64> = unbound.keys().copied().collect();
        if let Ok(stored) = crate::native_symbol_cuts::instance_hosts(rf, &ids) {
            for (id, differ) in &unbound {
                let Some(host) = stored.get(id).and_then(|host| u32::try_from(*host).ok()) else {
                    continue;
                };
                let (Some(wall), Some(flip), Ok(id)) = (
                    curtain_directions.get(&host),
                    flipped.get(&host),
                    u32::try_from(*id),
                ) else {
                    continue;
                };
                // Revit's own IFC exports of older saves (2019 and 2020
                // here; owner-reported 2017 and 2021) write the stored X
                // itself for a curtain-wall door, even when its two flips
                // differ and the wall is flipped. Revit 2023's IFC exports
                // include the wall flip as 2024 does: when both the two
                // flips and the wall flip are set, the reversals cancel.
                // 2022 has no same-year oracle; the rule covers 2015-2022.
                let includes_wall_flip = revit_version == 2023
                    || !CUT_LOOP_32BIT_REVIT_VERSIONS.contains(&revit_version);
                let reverse = includes_wall_flip && (*differ != *flip);
                wanted.insert(id, (*wall, reverse, Some(host)));
            }
        }
    }
    if wanted.is_empty() {
        return;
    }
    let ids: BTreeSet<u32> = wanted.keys().copied().collect();
    let Ok(mut transforms) =
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
    else {
        return;
    };
    // The 2024 to 2027 element-data headers this scan reads a transform from
    // are not in an older save's; there the instance's own `InstanceInfo.m_Trf`
    // holds it, as RE-450 reads it for the same doors' and windows' openings.
    if transforms.is_empty() && CUT_LOOP_32BIT_REVIT_VERSIONS.contains(&revit_version) {
        let native_ids: BTreeSet<u64> = ids.iter().map(|id| u64::from(*id)).collect();
        let Ok(cuts) = crate::native_symbol_cuts::instance_cuts_and_symbols(rf, &native_ids) else {
            return;
        };
        transforms = cuts
            .transforms
            .into_iter()
            .filter_map(|(id, transform)| u32::try_from(id).ok().map(|id| (id, transform)))
            .collect();
    }
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(id) = element.id else {
            continue;
        };
        let (Some(&(wall, differ, stored_host)), Some(transform)) =
            (wanted.get(&id), transforms.get(&id))
        else {
            continue;
        };
        if !transform.is_upright() {
            continue;
        }
        let [x, y, _] = transform.axes[0];
        if !(x.is_finite() && y.is_finite())
            || (x * wall[0] + y * wall[1]).abs() < OPENING_ALONG_WALL_MIN
        {
            continue;
        }
        let turn = y.abs().atan2(x.abs());
        if turn.min(std::f64::consts::FRAC_PI_2 - turn) >= INSTANCE_TURN_MIN_RADIANS {
            continue;
        }
        let sign = if differ { -1.0 } else { 1.0 };
        for (name, value) in OPENING_PLACEMENT_X_AXIS_FIELDS
            .iter()
            .zip([sign * x, sign * y])
        {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
        let includes_wall_flip =
            revit_version == 2023 || !CUT_LOOP_32BIT_REVIT_VERSIONS.contains(&revit_version);
        if stored_host.is_some() && includes_wall_flip {
            element.fields.push((
                OPENING_PLACEMENT_FROM_STORED_HOST_FIELD.into(),
                InstanceField::Bool(true),
            ));
        }
        // #1498: the host wall's native record holds the line the axis was
        // taken along.
        if let Some(host) = stored_host.or_else(|| host_of(element)) {
            rf.attribute_value_source(host, "native_wall", id, "opening_host_wall");
        }
    }
}

/// Give each family instance ([`REVIT_CLASS_FIELD`] `FamilyInstance`, and
/// each curtain mullion and panel) its original symbol ([`ORIGINAL_SYMBOL_FIELD`], RE-167): the ElementId its
/// `GElement` data object holds [`ORIGINAL_SYMBOL_FROM_END`] bytes before its
/// end, when the copies in the highest-numbered partition stream holding one
/// give the same one and it is an [`ORIGINAL_SYMBOL_CLASSES`] element's, or
/// [`INSTANCE_GEOMETRY`]. On the RE1 models that is the element whose GlobalId Revit
/// gives the type of every one of 162 family instances; it is the symbol
/// itself for most, another FamilySymbol (often the instance's id plus one)
/// for many furniture, fittings, mullions and panels. Revit 2024 and later; before,
/// [`attach_original_symbols_before_2024`].
///
/// An instance of an [`OWN_GEOMETRY_SUB_OBJECT_CLASSES`] class whose copies
/// there all hold both a `GInstance` and a `Geometry` sub-object
/// ([`gelement_sub_objects`]) uses its own geometry, whatever its slot holds
/// (#2299, RE-167 §5): on every model Measure reads with a Revit export, all
/// 1,543 family instances Revit writes as their own type hold both (columns,
/// beams and a casework element on the ten BIM4LCA files, Revit 2024 saves,
/// where the slot is not at that offset in their longer objects), and so do
/// Core Interior's 164 columns whose slot holds [`INSTANCE_GEOMETRY`]. The
/// sub-objects are necessary but not enough: revit-ifc
/// (`GeometryUtil.UsesInstanceGeometry`, CLEANROOM.md source 5) also compares
/// the instance's solids, faces and edges with its symbol's, which is not read
/// here, and on Autodesk's `rst_basic` 2024 save 26 foundation family instances
/// hold both while Revit's exports share their type, so the rule is held to
/// the classes where Revit's exports back it.
pub(super) fn attach_original_symbols<const N: usize>(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; N],
) {
    if revit_version < 2024 {
        return;
    }
    // Curtain mullions and panels are family instances too, of classes of
    // their own.
    let is_instance = |element: &DecodedElement| {
        CURTAIN_AXES_CLASSES.contains(&element.class.as_str())
            || element.fields.iter().any(|(name, value)| {
                name == REVIT_CLASS_FIELD
                    && matches!(value, InstanceField::String(class) if class == "FamilyInstance")
            })
    };
    let instances: BTreeSet<u32> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter(|element| is_instance(element))
        .filter_map(|element| element.id)
        .collect();
    if instances.is_empty() {
        return;
    }
    let Ok(classes) = rf.memoised_schema_classes() else {
        return;
    };
    let tag_of = |name: &str| {
        classes
            .classes
            .iter()
            .find(|class| class.name == name)
            .map(|class| u32::from(class.tag))
    };
    let Some(element_tag) = tag_of("GElement") else {
        return;
    };
    let own_geometry_tags = (tag_of("GInstance"), tag_of("Geometry"));
    let symbol_tags: BTreeSet<u32> = ORIGINAL_SYMBOL_CLASSES
        .iter()
        .filter_map(|name| tag_of(name))
        .collect();
    // Each instance's GElement values, by the number of the partition stream
    // holding the copy, and whether each copy holds its own geometry.
    let mut held: BTreeMap<u32, BTreeMap<u32, BTreeSet<u32>>> = BTreeMap::new();
    let mut own: BTreeMap<u32, BTreeMap<u32, BTreeSet<bool>>> = BTreeMap::new();
    let mut symbols: BTreeSet<u32> = BTreeSet::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let partition = stream
            .rsplit('/')
            .next()
            .and_then(|number| number.parse::<u32>().ok())
            .unwrap_or(0);
        let buf = inflated.bytes();
        let Ok(objects) = rf.memoised_partition_data_objects(&stream) else {
            continue;
        };
        for &(p, object) in objects.iter() {
            let class = object.class & 0xffff;
            if symbol_tags.contains(&class) {
                symbols.insert(object.element_id);
            } else if class == element_tag && instances.contains(&object.element_id) {
                let holds_own = match own_geometry_tags {
                    (Some(instance), Some(geometry)) => gelement_sub_objects(buf, p, object.end)
                        .is_some_and(|tags| {
                            let holds =
                                |wanted: u32| tags.iter().any(|&tag| u32::from(tag) == wanted);
                            holds(instance) && holds(geometry)
                        }),
                    _ => false,
                };
                own.entry(object.element_id)
                    .or_default()
                    .entry(partition)
                    .or_default()
                    .insert(holds_own);
                let Some(at) = object.end.checked_sub(ORIGINAL_SYMBOL_FROM_END) else {
                    continue;
                };
                if at < p {
                    continue;
                }
                let Some(value) = le_bytes::u32_at(buf, at) else {
                    continue;
                };
                held.entry(object.element_id)
                    .or_default()
                    .entry(partition)
                    .or_default()
                    .insert(value);
            }
        }
    }
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let own_geometry = OWN_GEOMETRY_SUB_OBJECT_CLASSES.contains(&element.class.as_str())
            && element
                .id
                .and_then(|id| own.get(&id))
                .and_then(|by_partition| by_partition.iter().next_back())
                .is_some_and(|(_, held_own)| held_own.len() == 1 && held_own.contains(&true));
        if own_geometry {
            element.fields.push((
                ORIGINAL_SYMBOL_FIELD.into(),
                InstanceField::ElementId {
                    tag: 0,
                    id: INSTANCE_GEOMETRY,
                },
            ));
            continue;
        }
        // Copies in two partitions can disagree; the copy in the highest-
        // numbered one is the one Revit's export goes by (Core Interior's
        // doors: Partitions/59 over 46 and 51).
        let Some((_, values)) = element
            .id
            .and_then(|id| held.get(&id))
            .and_then(|by_partition| by_partition.iter().next_back())
        else {
            continue;
        };
        let mut values = values.iter();
        if let (Some(&original), None) = (values.next(), values.next()) {
            if symbols.contains(&original) || original == INSTANCE_GEOMETRY {
                element.fields.push((
                    ORIGINAL_SYMBOL_FIELD.into(),
                    InstanceField::ElementId {
                        tag: 0,
                        id: original,
                    },
                ));
            }
        }
    }
}

/// [`attach_original_symbols`] on Revit 2015 to 2023, from what each family instance's own
/// record names ([`crate::native_instance_types::original_symbols`], RE-545).
///
/// Revit's exporters up to 2021 give the first type object they write of a type, that of its
/// lowest ElementId, the type's own GlobalId and make up the others'. There the first takes
/// the type in place of its symbol. Where another group is drawn by the type itself, it takes
/// that symbol, so that no two have one GlobalId. A door's or window's type is made from its
/// symbol on every release. Those exporters give a beam no type of its own.
pub(super) fn attach_original_symbols_before_2024<const N: usize>(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; N],
) {
    let ids: BTreeSet<u64> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let Ok(drawn_by) = crate::native_instance_types::original_symbols(rf, &ids) else {
        return;
    };
    let of_element = |element: &DecodedElement| {
        let mut drawn = *drawn_by.get(&u64::from(element.id?))?;
        drawn.own_shape &= revit_version > 2021 || element.class != "StructuralFraming";
        Some(drawn)
    };
    // Each type's first instance and the symbol that draws it.
    let mut first: BTreeMap<(String, u64), (u32, u64)> = BTreeMap::new();
    if revit_version <= 2021 {
        for element in groups.iter().flat_map(|elements| elements.iter()) {
            let (Some(id), Some(drawn)) = (element.id, of_element(element)) else {
                continue;
            };
            if drawn.own_shape || matches!(element.class.as_str(), "Door" | "Window") {
                continue;
            }
            let lowest = first
                .entry((element.class.clone(), drawn.master))
                .or_insert((id, drawn.symbol));
            if id < lowest.0 {
                *lowest = (id, drawn.symbol);
            }
        }
    }
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(drawn) = of_element(&*element) else {
            continue;
        };
        let symbol = match first.get(&(element.class.clone(), drawn.master)) {
            Some((_, of_first)) if drawn.symbol == *of_first => drawn.master,
            Some((_, of_first)) if drawn.symbol == drawn.master => *of_first,
            _ => drawn.symbol,
        };
        let id = if drawn.own_shape {
            Some(INSTANCE_GEOMETRY)
        } else {
            u32::try_from(symbol).ok()
        };
        if let Some(id) = id {
            element.fields.push((
                ORIGINAL_SYMBOL_FIELD.into(),
                InstanceField::ElementId { tag: 0, id },
            ));
        }
    }
}

/// The class tags of the sub-objects a `GElement` data object starting at
/// `start` holds (#2299): after its ElementId, a stamp and its class word, the
/// object holds `04 80` at +34, a u32 count at +38 and that many entries of a
/// u32 index and a u16 class tag from +42: one entry in a 320-byte object,
/// several in the long objects of instances that use their own geometry.
/// `None` where the object does not read that way (a different opening, a
/// count of 0 or over [`GELEMENT_SUB_OBJECTS_MAX`], or a list running past
/// `end`): about two thirds of the elements' highest copies on the BIM4LCA
/// housing files, a third to two fifths on the office files, none of the
/// family instances typed in both rvt-rs's and Revit's exports.
fn gelement_sub_objects(buf: &[u8], start: usize, end: usize) -> Option<Vec<u16>> {
    if buf.get(start.checked_add(34)?..start.checked_add(36)?)? != [0x04, 0x80] {
        return None;
    }
    let count = le_bytes::u32_at(buf, start.checked_add(38)?)?;
    if count == 0 || count > GELEMENT_SUB_OBJECTS_MAX {
        return None;
    }
    (0..count as usize)
        .map(|i| {
            let at = start.checked_add(42 + 6 * i)?;
            if at.checked_add(6)? > end {
                return None;
            }
            le_bytes::u16_at(buf, at + 4)
        })
        .collect()
}

/// The classes [`attach_original_symbols`] takes as using their own geometry
/// from their sub-objects (#2299): those where Revit's exports back it, by
/// Tag. On the BIM4LCA files 1,426 columns, 116 beams and 1 casework element
/// (written as `IfcFurniture`); on Autodesk's `rst_basic` 2024 save 24 beams
/// and a column, and on `rme_basic` 2024 four columns, against Revit's cloud
/// exports, with none broken. Other classes are left out: on `rst_basic` 2024
/// the rule gave 26 structural foundations their own type where Revit shares
/// it, and on the BIM4LCA office a mass written as a space.
const OWN_GEOMETRY_SUB_OBJECT_CLASSES: [&str; 4] = [
    "Column",
    "StructuralColumn",
    "StructuralFraming",
    "Casework",
];

/// The most sub-objects [`gelement_sub_objects`] reads (the most in the #2299
/// census is 11, on a slab).
const GELEMENT_SUB_OBJECTS_MAX: u32 = 32;

/// Give each family instance ([`REVIT_CLASS_FIELD`] `FamilyInstance`) with
/// a vertical axis that is turned off the model's axes by at least
/// [`INSTANCE_TURN_MIN_RADIANS`] its plan direction
/// ([`crate::partition_instance_transforms::InstanceTransform::plan_axis`],
/// RE-87, RE-90). Any other keeps its record box as it is.
pub(super) fn attach_instance_axes(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 3],
) {
    let is_instance = |element: &DecodedElement| {
        element.fields.iter().any(|(name, value)| {
            name == REVIT_CLASS_FIELD
                && matches!(value, InstanceField::String(class) if class == "FamilyInstance")
        })
    };
    let ids: BTreeSet<u32> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter(|element| is_instance(element))
        .filter_map(|element| element.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    let Ok(transforms) =
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
    else {
        return;
    };
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        if let Some(transform) = element.id.and_then(|id| transforms.get(&id)) {
            push_instance_turn(element, transform);
        }
    }
}

/// Record on `element` the plan direction of its X axis and its origin, where
/// `transform` has a vertical axis and turns it off the model's axes by at least
/// [`INSTANCE_TURN_MIN_RADIANS`].
fn push_instance_turn(
    element: &mut DecodedElement,
    transform: &crate::partition_instance_transforms::InstanceTransform,
) {
    let Some([x, y]) = transform.plan_axis() else {
        return;
    };
    let turn = y.abs().atan2(x.abs());
    if turn.min(std::f64::consts::FRAC_PI_2 - turn) < INSTANCE_TURN_MIN_RADIANS {
        return;
    }
    let [ox, oy, _] = transform.origin;
    for (name, value) in INSTANCE_X_AXIS_FIELDS
        .iter()
        .zip([x, y])
        .chain(INSTANCE_ORIGIN_FIELDS.iter().zip([ox, oy]))
    {
        element
            .fields
            .push(((*name).into(), InstanceField::Float { value, size: 8 }));
    }
}

/// A door's or window's opening as [`FILLER_OPENING_FIELDS`] records it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FillerOpening {
    /// Plan point the opening is centred on, model feet.
    pub centre: [f64; 2],
    /// Unit plan direction of its width.
    pub axis: [f64; 2],
    /// Elevation of its bottom, model feet.
    pub base_feet: f64,
    /// Feet.
    pub width_feet: f64,
    /// Feet.
    pub height_feet: f64,
}

/// Give each upright window whose type's Width, Height and Default Sill
/// Height are read its opening (RE-93,
/// [`crate::partition_type_parameters::type_window_openings`]).
pub(super) fn attach_window_openings(
    rf: &mut RevitFile,
    revit_version: u32,
    windows: &mut [DecodedElement],
) {
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        })
    };
    let types: BTreeSet<u32> = windows.iter().filter_map(type_of).collect();
    let openings =
        crate::partition_type_parameters::type_window_openings(rf, revit_version, &types);
    if openings.is_empty() {
        return;
    }
    let ids: BTreeSet<u32> = windows
        .iter()
        .filter(|element| type_of(element).is_some_and(|id| openings.contains_key(&id)))
        .filter_map(|element| element.id)
        .collect();
    let Ok(transforms) =
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
    else {
        return;
    };
    for element in windows.iter_mut() {
        let Some((opening, transform)) = type_of(element)
            .and_then(|id| openings.get(&id))
            .zip(element.id.and_then(|id| transforms.get(&id)))
        else {
            continue;
        };
        push_filler_opening(
            element,
            transform,
            0.0,
            opening.default_sill_feet,
            opening.width_feet,
            opening.height_feet,
        );
    }
}

pub(super) fn attach_door_openings(
    rf: &mut RevitFile,
    revit_version: u32,
    doors: &mut [DecodedElement],
) {
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        })
    };
    let box_height = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == "m_bboxHeight" => Some(*value),
            _ => None,
        })
    };
    let types: BTreeSet<u32> = doors.iter().filter_map(type_of).collect();
    let openings = crate::partition_type_parameters::type_door_openings(rf, revit_version, &types);
    // A door whose type draws no geometry (RE-84) is an opening alone, which
    // Revit does not cut at its rough size: RE1 Architecture's cased
    // opening is 1.0 m wide against a Rough Width of 1.1 m.
    let rough = |element: &DecodedElement| {
        if element
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_WITHOUT_GEOMETRY_FIELD)
        {
            return None;
        }
        let opening = type_of(element).and_then(|id| openings.get(&id))?;
        let height = box_height(element)?;
        ((height - opening.rough_height_feet).abs() <= DOOR_ROUGH_HEIGHT_TOLERANCE_FEET)
            .then_some(*opening)
    };
    let ids: BTreeSet<u32> = doors
        .iter()
        .filter(|element| rough(element).is_some())
        .filter_map(|element| element.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    let Ok(transforms) =
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
    else {
        return;
    };
    for element in doors.iter_mut() {
        let Some((opening, transform)) =
            rough(element).zip(element.id.and_then(|id| transforms.get(&id)))
        else {
            continue;
        };
        push_filler_opening(
            element,
            transform,
            0.0,
            0.0,
            opening.rough_width_feet,
            opening.rough_height_feet,
        );
    }
}

/// The Width and Height [`DRAWN_SIZE_FIELDS`] record, feet.
pub fn drawn_size_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let [width, height] = DRAWN_SIZE_FIELDS.map(|wanted| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    });
    Some([width?, height?])
}

/// Whether the fields mark the door or window's `Area` as left out
/// ([`DOOR_WINDOW_AREA_REVIT_VERSIONS`]).
pub fn drawn_area_left_out(fields: &[(String, InstanceField)]) -> bool {
    fields.iter().any(|(name, value)| {
        name == DRAWN_AREA_LEFT_OUT_FIELD && matches!(value, InstanceField::Bool(true))
    })
}

/// Give each door and window the Width and Height [`DRAWN_SIZE_FIELDS`]
/// record, where the symbol that draws it and its type have the same Width
/// and Height (#1016, RE-612) or where both are its own, instance parameters
/// of its family (RE-638), and record that a release whose Revit export
/// writes no `Area` leaves it out ([`DOOR_WINDOW_AREA_REVIT_VERSIONS`]),
/// except the measured 2020 equal-size case below.
fn attach_drawn_symbol_sizes(
    rf: &mut RevitFile,
    revit_version: u32,
    drawn_by: &BTreeMap<u64, u64>,
    elements: &mut [&mut DecodedElement],
    cut_loop_fallback: bool,
) {
    // #1016: its base quantities' size, where the symbol that draws it and
    // its type have the same Width and Height. revit-ifc reads the
    // instance's own Width and Height parameters before its type's: where
    // the family makes them instance parameters, the symbol that draws it
    // holds its own (RE-638, below).
    let ids: BTreeSet<u64> = elements
        .iter()
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        })
    };
    let symbols: BTreeSet<u32> = drawn_by
        .iter()
        .filter(|(instance, _)| ids.contains(*instance))
        .filter_map(|(_, symbol)| u32::try_from(*symbol).ok())
        .chain(elements.iter().filter_map(|element| type_of(element)))
        .collect();
    let sizes = crate::partition_type_parameters::type_door_sizes(rf, revit_version, &symbols);
    let mut unsized_by: BTreeMap<u32, u64> = BTreeMap::new();
    for element in elements.iter_mut() {
        let drawn = element
            .id
            .and_then(|id| drawn_by.get(&u64::from(id)))
            .and_then(|symbol| u32::try_from(*symbol).ok())
            .and_then(|symbol| sizes.get(&symbol).copied())
            .or_else(|| {
                // On older files a symbol can draw a door or window without
                // carrying its Width and Height themselves (the stock 2020
                // window's drawn symbol is one). Its cut loop is the extent
                // it draws; it is compared with the type's size as the read
                // symbol's own values are above.
                cut_loop_fallback
                    .then(|| cut_loop_size_from_fields(&element.fields))
                    .flatten()
                    .map(|[width_feet, height_feet]| {
                        crate::partition_type_parameters::DoorTypeSize {
                            width_feet,
                            height_feet,
                        }
                    })
            });
        let typed = type_of(element).and_then(|id| sizes.get(&id));
        let Some(size) = drawn.zip(typed).and_then(|(drawn, typed)| {
            ((drawn.width_feet - typed.width_feet).abs() < 1e-9
                && (drawn.height_feet - typed.height_feet).abs() < 1e-9)
                .then_some(drawn)
        }) else {
            if let Some((id, symbol)) = element
                .id
                .and_then(|id| Some((id, *drawn_by.get(&u64::from(id))?)))
            {
                unsized_by.insert(id, symbol);
            }
            continue;
        };
        push_drawn_size(element, [size.width_feet, size.height_feet]);
        // RE-612: Revit's own 2020 IFC export of original-door-window.rvt
        // gives Area = Width * Height on its 11 doors and 6 windows, all
        // type-sized instances whose drawn symbol's extents equal their
        // type's. It covers no drawn != type instance or other release, so
        // only this equal pair on 2020 leaves the marker out.
        let equal_pair_area_measured =
            DOOR_WINDOW_EQUAL_SIZE_AREA_REVIT_VERSIONS.contains(&revit_version);
        if !DOOR_WINDOW_AREA_REVIT_VERSIONS.contains(&revit_version) && !equal_pair_area_measured {
            element
                .fields
                .push((DRAWN_AREA_LEFT_OUT_FIELD.into(), InstanceField::Bool(true)));
        }
    }
    // RE-638: the ones whose family makes their Width and Height instance
    // parameters.
    let symbols: BTreeSet<u64> = unsized_by.values().copied().collect();
    let Ok(sizes) = crate::native_symbol_sizes::instance_sizes(rf, &symbols) else {
        return;
    };
    for element in elements.iter_mut() {
        let Some(size) = element
            .id
            .and_then(|id| sizes.get(unsized_by.get(&id)?).copied())
        else {
            continue;
        };
        push_drawn_size(element, size);
        if !DOOR_WINDOW_AREA_REVIT_VERSIONS.contains(&revit_version) {
            element
                .fields
                .push((DRAWN_AREA_LEFT_OUT_FIELD.into(), InstanceField::Bool(true)));
        }
    }
}

/// Record a door's or window's Width and Height, feet, in
/// [`DRAWN_SIZE_FIELDS`].
fn push_drawn_size(element: &mut DecodedElement, size: [f64; 2]) {
    for (name, value) in DRAWN_SIZE_FIELDS.iter().zip(size) {
        element
            .fields
            .push(((*name).into(), InstanceField::Float { value, size: 8 }));
    }
}

/// The size [`DOOR_TYPE_SIZE_FIELDS`] record.
pub fn door_type_size_from_fields(
    fields: &[(String, InstanceField)],
) -> Option<crate::partition_type_parameters::DoorTypeSize> {
    let [width, height] = DOOR_TYPE_SIZE_FIELDS.map(|wanted| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    });
    Some(crate::partition_type_parameters::DoorTypeSize {
        width_feet: width?,
        height_feet: height?,
    })
}

/// Give each door whose type's Width and Height are read
/// ([`crate::partition_type_parameters::type_door_sizes`]) that size (RE-187),
/// whether or not its opening is read. A door that is an opening alone
/// (RE-84) is written as that opening, and gets none.
pub(super) fn attach_door_sizes(
    rf: &mut RevitFile,
    revit_version: u32,
    doors: &mut [DecodedElement],
) {
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        })
    };
    let types: BTreeSet<u32> = doors.iter().filter_map(type_of).collect();
    let sizes = crate::partition_type_parameters::type_door_sizes(rf, revit_version, &types);
    for element in doors.iter_mut() {
        if element
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_WITHOUT_GEOMETRY_FIELD)
        {
            continue;
        }
        let Some(size) = type_of(element).and_then(|id| sizes.get(&id)).copied() else {
            continue;
        };
        for (name, value) in DOOR_TYPE_SIZE_FIELDS
            .iter()
            .zip([size.width_feet, size.height_feet])
        {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
    }
}

/// The width and height [`INSTANCE_BOX_SIZE_FIELDS`] record, feet.
pub fn instance_box_size_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let [width, height] = INSTANCE_BOX_SIZE_FIELDS.map(|wanted| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    });
    Some([width?, height?])
}

/// The width [`SYMBOL_WIRE_WIDTH_FIELD`] records, feet.
pub fn symbol_wire_width_from_fields(fields: &[(String, InstanceField)]) -> Option<f64> {
    fields.iter().find_map(|(name, value)| match value {
        InstanceField::Float { value, .. } if name == SYMBOL_WIRE_WIDTH_FIELD => Some(*value),
        _ => None,
    })
}

/// The extents [`CUT_SOLID_SIZE_FIELDS`] record, feet.
pub fn cut_solid_size_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 3]> {
    let [width, depth, height] = CUT_SOLID_SIZE_FIELDS.map(|wanted| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    });
    Some([width?, depth?, height?])
}

/// The width and height [`CUT_LOOP_SIZE_FIELDS`] record, feet.
pub fn cut_loop_size_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let [width, height] = CUT_LOOP_SIZE_FIELDS.map(|wanted| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    });
    Some([width?, height?])
}

/// How far the box edges in a symbol's saved graphics may reach past the
/// instance's record box along its width before the record box's width is
/// kept (RE-318). On the BIM4LCA office no symbol's edges reach past it (the
/// widest equals the box), so edges that do are lines the rule was not
/// measured on.
const SYMBOL_WIRE_BOX_SLACK_FEET: f64 = 1e-3;

/// Give each door and window the extents of the outline the symbol that
/// draws it cuts in its host
/// ([`crate::native_symbol_cuts::instance_cut_loops`]), which Revit's export
/// writes as its `OverallWidth` and `OverallHeight` (RE-215). A door that is
/// an opening alone (RE-84) is written as that opening, and gets none.
pub(super) fn attach_cut_loop_sizes(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 2],
    walls: &BTreeSet<u32>,
    plain_walls: &BTreeSet<u32>,
) {
    if !CUT_LOOP_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let has_geometry = |element: &DecodedElement| {
        !element
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_WITHOUT_GEOMETRY_FIELD)
    };
    let mut every: Vec<&mut DecodedElement> = groups
        .into_iter()
        .flat_map(|group| group.iter_mut())
        .collect();
    // The pass reads every door and window, those that are an opening alone
    // too, for their flips (RE-343); the rest is read for those with a body.
    let every_id: BTreeSet<u64> = every
        .iter()
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let Ok(crate::native_symbol_cuts::InstanceCuts {
        loops,
        uncut,
        drawn_by,
        hosts,
        solids,
        symbol_solids,
        flips,
        transforms: placed_at,
        ..
    }) = crate::native_symbol_cuts::instance_cuts_and_symbols(rf, &every_id)
    else {
        return;
    };
    // RE-343: the hand flip and facing flip of each door and window.
    push_opening_flips(&mut every, &flips);
    let mut elements: Vec<&mut DecodedElement> = every
        .into_iter()
        .filter(|element| has_geometry(element))
        .collect();
    // RE-245: a door or window set in a wall is set in the one its current
    // native record names, which the reference list's nearest wall
    // (`attach_host_candidates`) is not where the list names several.
    for element in elements.iter_mut() {
        let Some(native) = element
            .id
            .and_then(|id| hosts.get(&u64::from(id)))
            .and_then(|host| u32::try_from(*host).ok())
        else {
            continue;
        };
        let bound = element
            .fields
            .iter_mut()
            .find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == OPENING_HOST_FIELD => Some(id),
                _ => None,
            });
        if let Some(bound) = bound {
            if *bound != native && plain_walls.contains(&native) {
                *bound = native;
            }
        }
    }
    // RE-225: a door or window set in a wall whose symbol cuts a solid and
    // no loop carries the solid's extents, which Revit's export cuts its
    // opening to (the BIM4LCA office's windows). RE-558: the opening is that
    // solid itself, placed by the instance's own transform.
    let mut opening_solids = BTreeMap::new();
    for element in elements.iter_mut() {
        let Some((short_id, id)) = element.id.map(|id| (id, u64::from(id))) else {
            continue;
        };
        let in_wall = hosts
            .get(&id)
            .and_then(|host| u32::try_from(*host).ok())
            .is_some_and(|host| walls.contains(&host));
        let Some(solid) = solids.get(&id).filter(|_| in_wall) else {
            continue;
        };
        let cut = drawn_by
            .get(&id)
            .and_then(|symbol| symbol_solids.get(symbol));
        if let Some((cut, transform)) = cut.zip(placed_at.get(&id)) {
            opening_solids.insert(short_id, cut.placed(transform));
        }
        for (name, value) in
            CUT_SOLID_SIZE_FIELDS
                .iter()
                .zip([solid.x_feet, solid.y_feet, solid.z_feet])
        {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
    }
    rf.remember_opening_solids(opening_solids);
    for element in elements.iter_mut() {
        let Some(cut) = element.id.and_then(|id| loops.get(&u64::from(id))) else {
            continue;
        };
        for (name, value) in CUT_LOOP_SIZE_FIELDS
            .iter()
            .zip([cut.width_feet(), cut.height_feet()])
        {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
    }
    attach_drawn_symbol_sizes(rf, revit_version, &drawn_by, &mut elements, false);
    // #227: where no opening is read yet, the opening is the loop, carried
    // by the instance's transform (RE-87); across the wall it keeps the
    // host's band, which the loop's plane and its mirror bound.
    let has_opening =
        |element: &DecodedElement| filler_opening_from_fields(&element.fields).is_some();
    let open: BTreeSet<u32> = elements
        .iter()
        .filter(|element| !has_opening(element))
        .filter_map(|element| element.id)
        .filter(|id| loops.contains_key(&u64::from(*id)))
        .collect();
    // Only where the symbol cuts no outline at all: one whose outline is not
    // read (an arc, several loops) keeps the sizes it had.
    let loopless: BTreeSet<u32> = elements
        .iter()
        .filter_map(|element| element.id)
        .filter(|id| uncut.contains(&u64::from(*id)))
        .collect();
    if open.is_empty() && loopless.is_empty() {
        return;
    }
    let Ok(transforms) = crate::partition_instance_transforms::scan_instance_transforms(
        rf,
        revit_version,
        &open.union(&loopless).copied().collect(),
    ) else {
        return;
    };
    // RE-318: where the symbol cuts no loop, its width is the extent along X
    // of the lines of no category in its saved graphics, the edges of its
    // bounding boxes: the hatch doors' width, which the record box exceeds.
    let symbol_widths = crate::native_symbol_cuts::symbol_wire_widths(
        rf,
        &loopless
            .iter()
            .filter_map(|id| drawn_by.get(&u64::from(*id)).copied())
            .collect(),
    )
    .unwrap_or_default();
    // #810: a door or window whose symbol cuts no loop is sized by its
    // record box, as Revit's export sizes it: its width along its own X
    // axis and, in a wall or a curtain wall that its element record names,
    // its height through the box: all 269 windows of the BIM4LCA office, 71
    // of its doors and RE1's curtain-wall door. Any other's height is the
    // box's extent along its own Y axis, as revit-ifc's
    // `GetDoorWindowDimensionFromSymbol` measures the height of a family not
    // hosted by a wall (CLEANROOM.md source 5): the office's four roof
    // hatches and four doors of type 3267242. An instance turned off the
    // model's axes, whose box is not along its own, gets no size.
    let mut in_wall: BTreeSet<u32> = BTreeSet::new();
    for element in elements.iter() {
        let Some(id) = element.id.filter(|id| loopless.contains(id)) else {
            continue;
        };
        if let Some((references, _)) = record_references(rf, element) {
            if references
                .iter()
                .any(|r| u32::try_from(*r).is_ok_and(|r| walls.contains(&r)))
            {
                in_wall.insert(id);
            }
        }
    }
    for element in elements.iter_mut() {
        let Some(id) = element.id.filter(|id| loopless.contains(id)) else {
            continue;
        };
        let (Some(transform), Some(bbox)) = (transforms.get(&id), element_record_bbox(element))
        else {
            continue;
        };
        if !transform.is_upright() {
            continue;
        }
        let Some([ax, ay]) = transform.plan_axis() else {
            continue;
        };
        let (across_x, across_y) = (bbox[3] - bbox[0], bbox[4] - bbox[1]);
        let (width, along_y) = if (ax.abs() - 1.0).abs() <= INSTANCE_AXIS_TOLERANCE {
            (across_x, across_y)
        } else if (ay.abs() - 1.0).abs() <= INSTANCE_AXIS_TOLERANCE {
            (across_y, across_x)
        } else {
            continue;
        };
        let height = if in_wall.contains(&id) {
            bbox[5] - bbox[2]
        } else {
            along_y
        };
        if !(width > 0.0 && height > 0.0) {
            continue;
        }
        for (name, value) in INSTANCE_BOX_SIZE_FIELDS.iter().zip([width, height]) {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
        if let Some(value) = drawn_by
            .get(&u64::from(id))
            .and_then(|symbol| symbol_widths.get(symbol))
            .filter(|value| **value <= width + SYMBOL_WIRE_BOX_SLACK_FEET)
        {
            element.fields.push((
                SYMBOL_WIRE_WIDTH_FIELD.into(),
                InstanceField::Float {
                    value: *value,
                    size: 8,
                },
            ));
        }
    }
    for element in elements.iter_mut() {
        let Some(id) = element.id.filter(|id| open.contains(id)) else {
            continue;
        };
        if let (Some(cut), Some(transform)) = (loops.get(&u64::from(id)), transforms.get(&id)) {
            push_loop_opening(element, transform, cut);
        }
    }
}

/// Give each door and window of a Revit 2015 to 2023 file
/// ([`CUT_LOOP_32BIT_REVIT_VERSIONS`]) the outline the symbol that draws it
/// cuts in its host (RE-450): its extents as [`CUT_LOOP_SIZE_FIELDS`], which
/// Revit's export writes as its `OverallWidth` and `OverallHeight` (RE-215),
/// and the opening it cuts, the loop carried by the instance's transform
/// (`InstanceInfo.m_Trf`), as `attach_cut_loop_sizes` gives it on 2024 to
/// 2027 where no opening is read from the type. Without it the opening is
/// the element's record box, its frame and trim included. A door that is an
/// opening alone (RE-84) is written as that opening, and gets none.
///
/// One turned off the model's axes gets its turn from the same transform, as
/// [`attach_instance_axes`] gives it on 2024 to 2027: a record box along the
/// axes cuts a wall at an angle many times too wide (RE-593).
pub(super) fn attach_cut_loop_openings_32(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 2],
) {
    if !CUT_LOOP_32BIT_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let mut every: Vec<&mut DecodedElement> = groups
        .into_iter()
        .flat_map(|group| group.iter_mut())
        .collect();
    // As on 2024 to 2027, read every door and window for its flips, the
    // opening-only ones too (RE-343); their `InstanceInfo` record holds the
    // same transform and flips on 2015 to 2023 (RE-450).
    let every_id: BTreeSet<u64> = every
        .iter()
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let Ok(cuts) = crate::native_symbol_cuts::instance_cuts_and_symbols(rf, &every_id) else {
        return;
    };
    push_opening_flips(&mut every, &cuts.flips);
    let mut elements: Vec<&mut DecodedElement> = every
        .into_iter()
        .filter(|element| {
            !element
                .fields
                .iter()
                .any(|(name, _)| name == TYPE_WITHOUT_GEOMETRY_FIELD)
        })
        .collect();
    for element in elements.iter_mut() {
        let Some(id) = element.id.map(u64::from) else {
            continue;
        };
        if let Some(transform) = cuts.transforms.get(&id) {
            push_instance_turn(element, transform);
        }
        let Some(cut) = cuts.loops.get(&id) else {
            continue;
        };
        for (name, value) in CUT_LOOP_SIZE_FIELDS
            .iter()
            .zip([cut.width_feet(), cut.height_feet()])
        {
            element
                .fields
                .push(((*name).into(), InstanceField::Float { value, size: 8 }));
        }
        if filler_opening_from_fields(&element.fields).is_some() {
            continue;
        }
        if let Some(transform) = cuts.transforms.get(&id) {
            push_loop_opening(element, transform, cut);
        }
    }
    // The base quantities' size from the same symbol record (#1016, RE-612),
    // as the 2024 to 2027 branch gives it in `attach_cut_loop_sizes`.
    attach_drawn_symbol_sizes(rf, revit_version, &cuts.drawn_by, &mut elements, true);
}

/// Record the hand flip and facing flip of each door and window (RE-343).
fn push_opening_flips(elements: &mut [&mut DecodedElement], flips: &BTreeMap<u64, [bool; 2]>) {
    for element in elements.iter_mut() {
        let Some(flips) = element.id.and_then(|id| flips.get(&u64::from(id))) else {
            continue;
        };
        for (name, value) in OPENING_FLIP_FIELDS.iter().zip(*flips) {
            element
                .fields
                .push(((*name).into(), InstanceField::Bool(value)));
        }
    }
}

/// Record on an upright door or window the opening its symbol's own cut loop
/// makes, placed by its transform ([`FILLER_OPENING_OWN_LOOP_FIELD`]).
fn push_loop_opening(
    element: &mut DecodedElement,
    transform: &crate::partition_instance_transforms::InstanceTransform,
    cut: &crate::native_symbol_cuts::CutLoop,
) {
    push_filler_opening(
        element,
        transform,
        (cut.min[0] + cut.max[0]) / 2.0,
        cut.min[2],
        cut.width_feet(),
        cut.height_feet(),
    );
    element.fields.push((
        FILLER_OPENING_OWN_LOOP_FIELD.into(),
        InstanceField::Bool(true),
    ));
}

/// Record on an upright door or window the opening centred `along` its X
/// axis from its origin, `base` above the origin ([`FILLER_OPENING_FIELDS`]).
pub(super) fn push_filler_opening(
    element: &mut DecodedElement,
    transform: &crate::partition_instance_transforms::InstanceTransform,
    along: f64,
    base: f64,
    width: f64,
    height: f64,
) {
    if !transform.is_upright() {
        return;
    }
    let Some([ax, ay]) = transform.plan_axis() else {
        return;
    };
    let [ox, oy, oz] = transform.origin;
    let values = [
        ox + ax * along,
        oy + ay * along,
        ax,
        ay,
        oz + base,
        width,
        height,
    ];
    for (name, value) in FILLER_OPENING_FIELDS.iter().zip(values) {
        element
            .fields
            .push(((*name).into(), InstanceField::Float { value, size: 8 }));
    }
}

/// The opening [`FILLER_OPENING_FIELDS`] record.
pub fn filler_opening_from_fields(fields: &[(String, InstanceField)]) -> Option<FillerOpening> {
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [x, y, ax, ay, base, width, height] = FILLER_OPENING_FIELDS.map(float);
    Some(FillerOpening {
        centre: [x?, y?],
        axis: [ax?, ay?],
        base_feet: base?,
        width_feet: width?,
        height_feet: height?,
    })
}

/// Whether [`FILLER_OPENING_OWN_LOOP_FIELD`] is recorded.
pub fn filler_opening_is_own_loop(fields: &[(String, InstanceField)]) -> bool {
    fields.iter().any(|(name, value)| {
        name == FILLER_OPENING_OWN_LOOP_FIELD && matches!(value, InstanceField::Bool(true))
    })
}

/// The plan origin [`INSTANCE_ORIGIN_FIELDS`] record.
pub fn instance_origin_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [x, y] = INSTANCE_ORIGIN_FIELDS.map(float);
    Some([x?, y?])
}

/// The plan X axis [`INSTANCE_X_AXIS_FIELDS`] record.
pub fn instance_x_axis_from_fields(fields: &[(String, InstanceField)]) -> Option<[f64; 2]> {
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [x, y] = INSTANCE_X_AXIS_FIELDS.map(float);
    Some([x?, y?])
}
