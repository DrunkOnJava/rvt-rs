//! Wall lengths, tee reaches, butt joins and join trims.

use super::*;

/// Where each layer of a wall ends at its layered butt joins (RE-71).
#[derive(Debug, Clone, PartialEq)]
pub struct WallLayerEnds {
    /// Plan unit vector towards the wall's exterior face.
    pub exterior: [f64; 2],
    /// The layers' widths, exterior first, feet.
    pub widths: Vec<f64>,
    /// How far past its start and its end each layer reaches along its
    /// exterior-side and its interior-side edge, exterior first, where a
    /// layered or angled join decides it. The two are equal where the end
    /// is square.
    pub reach_feet: [Option<Vec<[f64; 2]>>; 2],
}

/// The [`WALL_JOIN_LAYER_EDGE_REACH_FIELDS`] or
/// [`WALL_JOIN_LAYER_REACH_FIELDS`] a wall carries, with its layers' widths
/// and exterior side. `None` without a layered or angled join at either
/// end, or where a reach list does not match the layers.
pub fn wall_layer_ends_from_fields(fields: &[(String, InstanceField)]) -> Option<WallLayerEnds> {
    layer_ends(fields).filter(|ends| ends.reach_feet.iter().any(Option::is_some))
}

/// The numbers of the list field `wanted`.
pub(super) fn floats(fields: &[(String, InstanceField)], wanted: &str) -> Option<Vec<f64>> {
    fields.iter().find_map(|(name, value)| match value {
        InstanceField::Vector(items) if name == wanted => items
            .iter()
            .map(|item| match item {
                InstanceField::Float { value, .. } => Some(*value),
                _ => None,
            })
            .collect::<Option<Vec<f64>>>(),
        _ => None,
    })
}

/// [`wall_layer_ends_from_fields`], with no reach where no join decides either end.
pub(super) fn layer_ends(fields: &[(String, InstanceField)]) -> Option<WallLayerEnds> {
    let square = WALL_JOIN_LAYER_REACH_FIELDS.map(|name| floats(fields, name));
    let slanted = WALL_JOIN_LAYER_EDGE_REACH_FIELDS.map(|name| floats(fields, name));
    let widths: Vec<f64> = fields
        .iter()
        .find_map(|(name, value)| {
            (name == WALL_LAYERS_FIELD).then(|| layer_bands_from_field(value))
        })
        .flatten()?
        .iter()
        .map(|band| band.width_feet)
        .collect();
    if square
        .iter()
        .flatten()
        .any(|reach| reach.len() != widths.len())
        || slanted
            .iter()
            .flatten()
            .any(|reach| reach.len() != 2 * widths.len())
    {
        return None;
    }
    let [start, end] = [0, 1].map(|slot| match (&slanted[slot], &square[slot]) {
        (Some(edges), _) => Some(edges.chunks(2).map(|pair| [pair[0], pair[1]]).collect()),
        (None, Some(reaches)) => Some(reaches.iter().map(|reach| [*reach, *reach]).collect()),
        (None, None) => None,
    });
    let reach_feet = [start, end];
    let float = |wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    let [Some(ex), Some(ey)] = WALL_EXTERIOR_FIELDS.map(float) else {
        return None;
    };
    Some(WallLayerEnds {
        exterior: [ex, ey],
        widths,
        reach_feet,
    })
}

/// A stretch of the height of a wall whose end changes with height (RE-521, RE-556) or whose
/// layers aren't all as high (RE-564).
#[derive(Debug, Clone, PartialEq)]
pub struct WallLayerBand {
    /// The height the stretch ends at, model feet; infinite for the last.
    pub top_feet: f64,
    /// The wall's ends there.
    pub ends: WallLayerEnds,
    /// Whether each of its layers is there, exterior first.
    pub present: Vec<bool>,
}

/// The stretches the [`WALL_JOIN_LAYER_BAND_FIELDS`] and the [`WALL_LAYER_HEIGHTS_FIELD`] a wall
/// carries cut its height into, lowest first. The lowest and the highest go on past the wall's
/// base and top. `None` without one, or where one does not match the wall's layers or its
/// stretches aren't in order.
pub fn wall_layer_bands_from_fields(
    fields: &[(String, InstanceField)],
) -> Option<Vec<WallLayerBand>> {
    let bands = WALL_JOIN_LAYER_BAND_FIELDS.map(|name| floats(fields, name));
    let heights = floats(fields, WALL_LAYER_HEIGHTS_FIELD);
    if bands.iter().all(Option::is_none) && heights.is_none() {
        return None;
    }
    let whole = layer_ends(fields)?;
    // Each layer's heights, those that start lowest or end highest with no end there.
    let heights: Vec<[f64; 2]> = match heights {
        None => vec![[f64::NEG_INFINITY, f64::INFINITY]; whole.widths.len()],
        Some(list) => {
            if list.len() != 2 * whole.widths.len() || list.iter().any(|at| !at.is_finite()) {
                return None;
            }
            let lowest = list
                .iter()
                .step_by(2)
                .copied()
                .fold(f64::INFINITY, f64::min);
            let highest = list.iter().skip(1).step_by(2).copied();
            let highest = highest.fold(f64::NEG_INFINITY, f64::max);
            let open = |at: f64, end: f64, past: f64| if at == end { past } else { at };
            list.chunks(2)
                .map(|at| {
                    [
                        open(at[0], lowest, f64::NEG_INFINITY),
                        open(at[1], highest, f64::INFINITY),
                    ]
                })
                .collect()
        }
    };
    let each = whole.widths.len() + 2;
    let most = each * crate::element_record_wall_joins::END_STRETCHES_MAX;
    if bands.iter().flatten().any(|band| {
        band.is_empty()
            || band.len() % each != 0
            || band.len() > most
            || band.iter().any(|value| !value.is_finite())
            || band
                .chunks(each)
                .zip(band.chunks(each).skip(1))
                .any(|(a, b)| a[0] >= b[0])
    }) {
        return None;
    }
    let mut limits: Vec<f64> = bands
        .iter()
        .flatten()
        .flat_map(|band| band.chunks(each).skip(1).map(|at| at[0]))
        .chain(heights.iter().flatten().copied())
        .filter(|at| at.is_finite())
        .chain([f64::INFINITY])
        .collect();
    limits.sort_by(f64::total_cmp);
    limits.dedup();
    let mut from = f64::NEG_INFINITY;
    let mut out = Vec::with_capacity(limits.len());
    for to in limits {
        let mut ends = whole.clone();
        for (slot, band) in bands.iter().enumerate() {
            let Some(band) = band else {
                continue;
            };
            let here = band
                .chunks(each)
                .enumerate()
                .rfind(|(index, at)| *index == 0 || at[0] <= from);
            ends.reach_feet[slot] =
                here.map(|(_, at)| at[2..].iter().map(|reach| [*reach, *reach]).collect());
        }
        out.push(WallLayerBand {
            top_feet: to,
            ends,
            present: heights
                .iter()
                .map(|[low, high]| *low <= from && to <= *high)
                .collect(),
        });
        from = to;
    }
    Some(out)
}

/// Give each wall with a centreline whose native curve, cut back where its
/// body meets the walls joined at its ends, is as long as the curve, that
/// length ([`WALL_LENGTH_FIELD`]): the centreline's length, which Revit's
/// export writes as its `Length` whether it measures the curve or the cut
/// back curve (RE-252). The reach each end's join lists give
/// ([`WALL_JOIN_REACH_FIELDS`], or the largest of its layers' where they end
/// apart, at whatever height) is the second reading the record's must agree with.
///
/// A curtain wall takes its location curve's length, from its record's
/// [`crate::native_walls::NativeWall`] or, where the record holds another
/// curve besides the one `VWallDriver.m_pCrv` names, from `located`: it is
/// not cut back at its joins, so its `Length` is that curve's (RE-252).
pub(super) fn attach_wall_lengths(
    walls: &mut [DecodedElement],
    native: &BTreeMap<u64, crate::native_walls::NativeWall>,
    located: &BTreeMap<u64, ([f64; 2], [f64; 2])>,
) {
    const SAME_LENGTH_FEET: f64 = 1e-4;
    let joined = crate::native_walls::joined_at_ends(native);
    let near = |a: [f64; 2], b: [f64; 2]| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= NATIVE_WALL_LINE_TOLERANCE_FEET
    };
    for wall in walls.iter_mut() {
        let Some(id) = wall.id.map(u64::from) else {
            continue;
        };
        if wall.class == CURTAIN_WALL_CLASS {
            let curve = native
                .get(&id)
                .map(|curve| (curve.start, curve.end))
                .or_else(|| located.get(&id).copied());
            if let Some((start, end)) = curve {
                let length = (end[0] - start[0]).hypot(end[1] - start[1]);
                if length.is_finite() && length > 0.0 {
                    wall.fields.push((
                        WALL_LENGTH_FIELD.into(),
                        InstanceField::Float {
                            value: length,
                            size: 8,
                        },
                    ));
                }
            }
            continue;
        }
        let (Some(axis), Some(curve)) = (wall_axis_from_fields(&wall.fields), native.get(&id))
        else {
            continue;
        };
        let ends = if near(curve.start, axis.start) && near(curve.end, axis.end) {
            [0, 1]
        } else if near(curve.start, axis.end) && near(curve.end, axis.start) {
            [1, 0]
        } else {
            continue;
        };
        let reach_of = |slot: usize| {
            wall.fields.iter().find_map(|(name, value)| match value {
                InstanceField::Float { value, .. } if name == WALL_JOIN_REACH_FIELDS[slot] => {
                    Some(*value)
                }
                _ => None,
            })
        };
        let layer_reach_of = |slot: usize| {
            wall.fields.iter().find_map(|(name, value)| match value {
                InstanceField::Vector(items) if name == WALL_JOIN_LAYER_REACH_FIELDS[slot] => items
                    .iter()
                    .map(|item| match item {
                        InstanceField::Float { value, .. } => Some(*value),
                        _ => None,
                    })
                    .collect::<Option<Vec<f64>>>()?
                    .into_iter()
                    .max_by(|a, b| a.abs().total_cmp(&b.abs())),
                _ => None,
            })
        };
        let bands = wall_layer_bands_from_fields(&wall.fields).unwrap_or_default();
        let band_reach_of = |slot: usize| {
            wall.fields
                .iter()
                .any(|(name, _)| name == WALL_JOIN_LAYER_BAND_FIELDS[slot])
                .then_some(&bands)?
                .iter()
                .filter_map(|band| band.ends.reach_feet[slot].as_ref())
                .flatten()
                .flatten()
                .copied()
                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
        };
        let mut reaches = [None, None];
        for (slot, end) in ends.into_iter().enumerate() {
            reaches[end] = reach_of(slot)
                .or_else(|| layer_reach_of(slot))
                .or_else(|| band_reach_of(slot));
        }
        let curve_length = (curve.end[0] - curve.start[0]).hypot(curve.end[1] - curve.start[1]);
        if curve_length.is_finite() && curve_length > 0.0 {
            wall.fields.push((
                WALL_CURVE_LENGTH_FIELD.into(),
                InstanceField::Float {
                    value: curve_length,
                    size: 8,
                },
            ));
        }
        let Some([start, end]) = crate::native_walls::trimmed_ends(id, native, &joined, reaches)
        else {
            continue;
        };
        let cutback = end - start;
        if cutback.is_finite() && cutback > 0.0 {
            wall.fields.push((
                WALL_CUTBACK_LENGTH_FIELD.into(),
                InstanceField::Float {
                    value: cutback,
                    size: 8,
                },
            ));
            let along = [
                (curve.end[0] - curve.start[0]) / curve_length,
                (curve.end[1] - curve.start[1]) / curve_length,
            ];
            let line = [start, end]
                .iter()
                .flat_map(|at| [0, 1].map(|k| curve.start[k] + along[k] * at))
                .map(|value| InstanceField::Float { value, size: 8 })
                .collect();
            wall.fields
                .push((WALL_CUTBACK_LINE_FIELD.into(), InstanceField::Vector(line)));
        }
        let length = (curve.end[0] - curve.start[0]).hypot(curve.end[1] - curve.start[1]);
        if ((end - start) - length).abs() <= SAME_LENGTH_FEET && length.is_finite() && length > 0.0
        {
            wall.fields.push((
                WALL_LENGTH_FIELD.into(),
                InstanceField::Float {
                    value: length,
                    size: 8,
                },
            ));
        }
    }
}

/// At each end of a wall with a centreline where its native record says
/// another wall meets that end with its middle, the body stops half that
/// wall's thickness short ([`crate::native_walls::tee_reach`], RE-222),
/// in place of the reach its join lists give. An end whose layers each end
/// on their own line (RE-71, RE-74) keeps them, and so does one whose other
/// wall's thickness is not known: its type's, or its record box's thin
/// extent where it runs along a model axis.
pub(super) fn attach_native_tee_reaches(
    walls: &mut [DecodedElement],
    native: &BTreeMap<u64, crate::native_walls::NativeWall>,
) {
    // A wall's type thickness, or, for a wall along a model axis, its record
    // box's thin extent, which is its thickness there (RE-26).
    let along_axis = |id: u64| {
        native.get(&id).is_some_and(|curve| {
            let (dx, dy) = (curve.end[0] - curve.start[0], curve.end[1] - curve.start[1]);
            dx.abs() <= 1e-9 || dy.abs() <= 1e-9
        })
    };
    let thickness: BTreeMap<u64, f64> = walls
        .iter()
        .filter_map(|wall| {
            let id = u64::from(wall.id?);
            let float = |wanted: &str| {
                wall.fields.iter().find_map(|(name, value)| match value {
                    InstanceField::Float { value, .. } if name == wanted => Some(*value),
                    _ => None,
                })
            };
            let thickness = float(WALL_TYPE_THICKNESS_FIELD).or_else(|| {
                float(crate::element_record_wall_joins::WALL_THICKNESS_FIELD)
                    .filter(|_| along_axis(id))
            })?;
            Some((id, thickness))
        })
        .collect();
    let near = |a: [f64; 2], b: [f64; 2]| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= NATIVE_WALL_LINE_TOLERANCE_FEET
    };
    for wall in walls.iter_mut() {
        let Some(id) = wall.id.map(u64::from) else {
            continue;
        };
        let (Some(axis), Some(curve)) = (wall_axis_from_fields(&wall.fields), native.get(&id))
        else {
            continue;
        };
        let ends = if near(curve.start, axis.start) && near(curve.end, axis.end) {
            [0, 1]
        } else if near(curve.start, axis.end) && near(curve.end, axis.start) {
            [1, 0]
        } else {
            continue;
        };
        for (slot, end) in ends.into_iter().enumerate() {
            let layered = [
                WALL_JOIN_LAYER_REACH_FIELDS[slot],
                WALL_JOIN_LAYER_BAND_FIELDS[slot],
                WALL_JOIN_LAYER_EDGE_REACH_FIELDS[slot],
            ];
            if wall
                .fields
                .iter()
                .any(|(name, _)| layered.contains(&name.as_str()))
            {
                continue;
            }
            if let Some(reach) = crate::native_walls::tee_reach(id, end, native, |other| {
                thickness.get(&other).copied()
            }) {
                wall.fields
                    .retain(|(name, _)| name != WALL_JOIN_REACH_FIELDS[slot]);
                wall.fields.push((
                    WALL_JOIN_REACH_FIELDS[slot].into(),
                    InstanceField::Float {
                        value: reach,
                        size: 8,
                    },
                ));
            }
        }
    }
}

/// Each wall with a centreline, with its type's layers, its exterior side and
/// its elevation range, which [`crate::element_record_wall_joins::butt_joins`]
/// and [`crate::element_record_wall_joins::corner_joins`] read.
fn wall_lines(
    walls: &[DecodedElement],
    type_layers: &BTreeMap<u32, Vec<crate::partition_compound_structure::CompoundLayer>>,
    native: &BTreeMap<u64, crate::native_walls::NativeWall>,
) -> Vec<crate::element_record_wall_joins::WallLine> {
    use crate::element_record_wall_joins as joins;
    let float = |wall: &DecodedElement, wanted: &str| {
        wall.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Float { value, .. } if name == wanted => Some(*value),
            _ => None,
        })
    };
    walls
        .iter()
        .filter_map(|wall| {
            let axis = wall_axis_from_fields(&wall.fields)?;
            let base = float(wall, "m_locationZ")?;
            let type_id = wall.fields.iter().find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
                _ => None,
            })?;
            let layers: Vec<(f64, u32)> = type_layers
                .get(&type_id)?
                .iter()
                .filter(|layer| layer.width_feet > 0.0)
                .map(|layer| (layer.width_feet, layer.function))
                .collect();
            let [Some(ex), Some(ey)] = WALL_EXTERIOR_FIELDS.map(|name| float(wall, name)) else {
                return None;
            };
            let near = |a: [f64; 2], b: [f64; 2]| {
                (a[0] - b[0]).hypot(a[1] - b[1]) <= NATIVE_WALL_LINE_TOLERANCE_FEET
            };
            // The record's join steps are indexed by its curve's ends.
            let omitted = native
                .get(&u64::from(wall.id?))
                .filter(|curve| !curve.roof_joined)
                .and_then(|curve| {
                    let [start, end] = curve.omitted.map(|target| target.is_some());
                    if near(curve.start, axis.start) && near(curve.end, axis.end) {
                        Some([start, end])
                    } else if near(curve.start, axis.end) && near(curve.end, axis.start) {
                        Some([end, start])
                    } else {
                        None
                    }
                })
                .unwrap_or([false, false]);
            Some(joins::WallLine {
                element_id: wall.id?,
                start: axis.start,
                end: axis.end,
                thickness_feet: axis.thickness_feet,
                layers,
                exterior: [ex, ey],
                base_feet: base,
                top_feet: base + float(wall, "m_bboxHeight")?,
                tapered: wall_is_tapered(&wall.fields),
                shells: native
                    .get(&u64::from(wall.id?))
                    .and_then(|native| native.shells),
                omitted,
            })
        })
        .collect()
}

/// What each wall's native record says about the joins at its two ends, by the
/// ends of its axis, for [`crate::element_record_wall_joins::corner_joins`]
/// (RE-322) and [`crate::element_record_wall_joins::butt_joins`] (RE-521).
fn native_ends(
    walls: &[DecodedElement],
    lines: &[crate::element_record_wall_joins::WallLine],
    native: &BTreeMap<u64, crate::native_walls::NativeWall>,
) -> BTreeMap<u32, crate::element_record_wall_joins::NativeEnds> {
    use crate::element_record_wall_joins as joins;
    let near = |a: [f64; 2], b: [f64; 2]| {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= NATIVE_WALL_LINE_TOLERANCE_FEET
    };
    // The record's joins are indexed by the end of its own curve, the
    // reaches by the end of the wall's axis: which of the two orders each
    // wall's ends are in. A wall whose curve is not its axis, either way
    // round, is left out, and so is any corner it is a member of.
    let reversed: BTreeMap<u32, bool> = lines
        .iter()
        .filter_map(|line| {
            let curve = native.get(&u64::from(line.element_id))?;
            if near(curve.start, line.start) && near(curve.end, line.end) {
                Some((line.element_id, false))
            } else if near(curve.start, line.end) && near(curve.end, line.start) {
                Some((line.element_id, true))
            } else {
                None
            }
        })
        .collect();
    let by_axis_end = |id: u32, end: u32| -> Option<u32> {
        if end > 1 {
            return Some(end);
        }
        Some(if *reversed.get(&id)? { 1 - end } else { end })
    };
    let drawn: BTreeMap<u32, &joins::WallLine> =
        lines.iter().map(|line| (line.element_id, line)).collect();
    let curtain: BTreeSet<u32> = walls
        .iter()
        .filter(|wall| wall.class == CURTAIN_WALL_CLASS)
        .filter_map(|wall| wall.id)
        .collect();
    // The join of wall `own`, without curtain walls. Where only the wall itself is left it's
    // no join.
    let narrow = |own: u32, join: &Option<Vec<(u64, u32)>>| -> Option<Vec<(u32, u32)>> {
        let mut members = join
            .as_ref()?
            .iter()
            .map(|&(id, end)| Some((u32::try_from(id).ok()?, end)))
            .filter(|member| member.is_none_or(|(id, _)| !curtain.contains(&id)))
            .map(|member| {
                let (id, end) = member?;
                Some((id, by_axis_end(id, end)?))
            })
            .collect::<Option<Vec<_>>>()?;
        if members.iter().all(|(id, _)| *id == own) {
            members.clear();
        }
        Some(members)
    };
    native
        .iter()
        .filter_map(|(&id, wall)| {
            let id = u32::try_from(id).ok()?;
            let flipped = *reversed.get(&id)?;
            let (first, second) = if flipped { (1, 0) } else { (0, 1) };
            Some((
                id,
                joins::NativeEnds {
                    own_feet: wall
                        .extended
                        .as_ref()
                        .zip(drawn.get(&id))
                        .map(|(extended, line)| {
                            let all = [line.base_feet, line.top_feet];
                            extended.own_heights(all, line.layers.len())
                        }),
                    members: [first, second].map(|end| narrow(id, &wall.joins[end])),
                    edited_profile: wall.edited_profile,
                    join_types: [wall.join_types[first], wall.join_types[second]],
                    omitted: [first, second]
                        .map(|end| Some(u32::try_from(wall.omitted[end]?).unwrap_or(u32::MAX))),
                    strong: [first, second].map(|end| {
                        let ids = wall.strong[end].iter();
                        ids.map(|id| u32::try_from(*id).unwrap_or(u32::MAX))
                            .collect()
                    }),
                    other_cutters: wall
                        .partners
                        .iter()
                        .any(|other| !native.contains_key(other)),
                },
            ))
        })
        .collect()
}

/// Where three or more walls meet end to end at a butt join, the end of each
/// wall the record's join order decides
/// ([`crate::element_record_wall_joins::corner_joins`], RE-322): how far past
/// its line's end the body reaches, every layer alike, in place of the reach a
/// join list or a T joint gave that end. It names the wall it stops at or runs
/// through only where one perpendicular wall alone decides it; at a corner
/// where several do, or where it meets a wall that continues it flush, there
/// is no one partner and none is named. Two walls of the same layers that meet at
/// a mitre get the slanted end it makes, along each layer's exterior-side and
/// interior-side edges, and no partner. A layered wall's end whose join leaves a wall
/// out is read by height instead
/// ([`crate::element_record_wall_joins::left_out_ends`], RE-556).
pub(super) fn attach_wall_corner_reaches(
    walls: &mut [DecodedElement],
    type_layers: &BTreeMap<u32, Vec<crate::partition_compound_structure::CompoundLayer>>,
    native: &BTreeMap<u64, crate::native_walls::NativeWall>,
) {
    use crate::element_record_wall_joins as joins;
    let lines = wall_lines(walls, type_layers, native);
    if lines.len() < 3 {
        return;
    }
    let ends = native_ends(walls, &lines, native);
    let mut found = joins::corner_joins(&lines, &ends);
    for (id, read) in joins::left_out_ends(&lines, &ends) {
        let slots = found.entry(id).or_insert([None, None]);
        for (slot, end) in slots.iter_mut().zip(read) {
            if let Some(end) = end {
                *slot = Some(joins::CornerEnd::LeftOut(end));
            }
        }
    }
    let layer_counts: BTreeMap<u32, usize> = lines
        .iter()
        .map(|line| (line.element_id, line.layers.len()))
        .collect();
    for wall in walls.iter_mut() {
        let Some((id, reaches)) = wall.id.and_then(|id| Some((id, found.get(&id)?))) else {
            continue;
        };
        for (slot, cut) in reaches.iter().enumerate() {
            let Some(cut) = cut.clone() else {
                continue;
            };
            let replaced = [
                WALL_JOIN_PARTNER_FIELDS[slot],
                WALL_JOIN_THROUGH_FIELDS[slot],
                WALL_JOIN_REACH_FIELDS[slot],
                WALL_JOIN_LAYER_REACH_FIELDS[slot],
                WALL_JOIN_LAYER_BAND_FIELDS[slot],
                WALL_JOIN_LAYER_EDGE_REACH_FIELDS[slot],
            ];
            wall.fields
                .retain(|(name, _)| !replaced.contains(&name.as_str()));
            let float = |value: f64| InstanceField::Float { value, size: 8 };
            match cut {
                joins::CornerEnd::Reach {
                    reach_feet: reach,
                    partner,
                } => {
                    push_partner(&mut wall.fields, slot, partner);
                    wall.fields
                        .push((WALL_JOIN_REACH_FIELDS[slot].into(), float(reach)));
                    let layers = layer_counts.get(&id).copied().unwrap_or(1);
                    if layers > 1 {
                        wall.fields.push((
                            WALL_JOIN_LAYER_REACH_FIELDS[slot].into(),
                            InstanceField::Vector(vec![float(reach); layers]),
                        ));
                    }
                }
                joins::CornerEnd::Mitre(edges) => {
                    wall.fields.push((
                        WALL_JOIN_LAYER_EDGE_REACH_FIELDS[slot].into(),
                        InstanceField::Vector(edges.into_iter().flatten().map(float).collect()),
                    ));
                }
                joins::CornerEnd::LeftOut(joins::LeftOutEnd { stretches, partner }) => {
                    push_partner(&mut wall.fields, slot, partner);
                    let [only] = &stretches[..] else {
                        push_stretches(&mut wall.fields, slot, &stretches);
                        continue;
                    };
                    let first = only.reach_feet.first().copied();
                    if let Some(reach) =
                        first.filter(|first| only.reach_feet.iter().all(|reach| reach == first))
                    {
                        wall.fields
                            .push((WALL_JOIN_REACH_FIELDS[slot].into(), float(reach)));
                    }
                    wall.fields.push((
                        WALL_JOIN_LAYER_REACH_FIELDS[slot].into(),
                        InstanceField::Vector(only.reach_feet.iter().copied().map(float).collect()),
                    ));
                }
            }
        }
    }
}

/// Write an end that changes with height as its [`WALL_JOIN_LAYER_BAND_FIELDS`].
pub(super) fn push_stretches(
    fields: &mut Vec<(String, InstanceField)>,
    slot: usize,
    stretches: &[crate::element_record_wall_joins::EndStretch],
) {
    let values = stretches
        .iter()
        .flat_map(|at| at.heights_feet.iter().chain(&at.reach_feet))
        .map(|&value| InstanceField::Float { value, size: 8 })
        .collect();
    fields.push((
        WALL_JOIN_LAYER_BAND_FIELDS[slot].into(),
        InstanceField::Vector(values),
    ));
}

/// Name the wall that `slot`'s end stops at (false) or runs through (true).
fn push_partner(
    fields: &mut Vec<(String, InstanceField)>,
    slot: usize,
    partner: Option<(u32, bool)>,
) {
    let Some((id, through)) = partner else {
        return;
    };
    fields.push((
        WALL_JOIN_PARTNER_FIELDS[slot].into(),
        InstanceField::ElementId { tag: 0, id },
    ));
    fields.push((
        WALL_JOIN_THROUGH_FIELDS[slot].into(),
        InstanceField::Bool(through),
    ));
}

/// Give each wall with a centreline the wall it butt-joins at each end and
/// whether it runs through there, where its and its partner's join lists
/// decide it, and, between single-layer walls, how far past the end its
/// body reaches ([`crate::element_record_wall_joins::butt_joins`], RE-70).
pub(super) fn attach_wall_butt_joins(
    rf: &mut RevitFile,
    revit_version: u32,
    walls: &mut [DecodedElement],
    type_layers: &BTreeMap<u32, Vec<crate::partition_compound_structure::CompoundLayer>>,
    native: &BTreeMap<u64, crate::native_walls::NativeWall>,
) {
    use crate::element_record_wall_joins as joins;
    let lines = wall_lines(walls, type_layers, native);
    if lines.len() < 2 {
        return;
    }
    let every: BTreeSet<u32> = walls.iter().filter_map(|wall| wall.id).collect();
    let read: BTreeSet<u32> = lines.iter().map(|line| line.element_id).collect();
    let Ok(partners) = crate::partition_compound_structure::scan_wall_join_partners(
        rf,
        revit_version,
        &every,
        &read,
    ) else {
        return;
    };
    // RE-127: the joined-wall lists decide the L joints the join lists do not.
    let joined = crate::partition_compound_structure::scan_wall_joined_entries(
        rf,
        revit_version,
        &every,
        &read,
    )
    .unwrap_or_default();
    let records = native_ends(walls, &lines, native);
    let found = joins::butt_joins(&lines, &partners, &joined, &records);
    for wall in walls.iter_mut() {
        let Some((id, ends)) = wall.id.and_then(|id| Some((id, found.get(&id)?))) else {
            continue;
        };
        for (slot, join) in ends.iter().enumerate() {
            // The join lists can be an older copy's: an end whose own record lists no wall
            // isn't joined (RE-559).
            let read = native
                .get(&u64::from(id))
                .is_some_and(|wall| wall.joins_read);
            let alone = read
                && records
                    .get(&id)
                    .and_then(|own| own.members[slot].as_ref())
                    .is_some_and(Vec::is_empty);
            let Some(join) = join.as_ref().filter(|_| !alone) else {
                continue;
            };
            wall.fields.push((
                WALL_JOIN_PARTNER_FIELDS[slot].into(),
                InstanceField::ElementId {
                    tag: 0,
                    id: join.partner,
                },
            ));
            wall.fields.push((
                WALL_JOIN_THROUGH_FIELDS[slot].into(),
                InstanceField::Bool(join.runs_through),
            ));
            if let Some(reach) = join.reach_feet {
                wall.fields.push((
                    WALL_JOIN_REACH_FIELDS[slot].into(),
                    InstanceField::Float {
                        value: reach,
                        size: 8,
                    },
                ));
            }
            if let Some(edges) = &join.layer_edge_reach_feet {
                wall.fields.push((
                    WALL_JOIN_LAYER_EDGE_REACH_FIELDS[slot].into(),
                    InstanceField::Vector(
                        edges
                            .iter()
                            .flatten()
                            .map(|value| InstanceField::Float {
                                value: *value,
                                size: 8,
                            })
                            .collect(),
                    ),
                ));
            }
            if let Some(stretches) = &join.stretches {
                push_stretches(&mut wall.fields, slot, stretches);
            } else if let Some(reaches) = &join.layer_reach_feet {
                wall.fields.push((
                    WALL_JOIN_LAYER_REACH_FIELDS[slot].into(),
                    InstanceField::Vector(
                        reaches
                            .iter()
                            .map(|value| InstanceField::Float {
                                value: *value,
                                size: 8,
                            })
                            .collect(),
                    ),
                ));
            }
        }
    }
}

/// Rewrite a wall's plan centre and plan extents to the trimmed body.
pub(super) fn apply_wall_join_trim(
    decoded: &mut DecodedElement,
    record: &crate::partition_element_records::PartitionElementRecord,
    trim: &crate::element_record_wall_joins::WallJoinTrim,
) {
    use crate::element_record_wall_joins as joins;

    let low = record.bbox_feet[trim.axis] + trim.start_feet;
    let high = record.bbox_feet[trim.axis + 3] - trim.end_feet;
    let (centre_field, extent_field) = if trim.axis == 0 {
        ("m_locationX", "m_bboxWidth")
    } else {
        ("m_locationY", "m_bboxDepth")
    };
    for (name, value) in decoded.fields.iter_mut() {
        if name == centre_field {
            *value = InstanceField::Float {
                value: (low + high) * 0.5,
                size: 8,
            };
        } else if name == extent_field {
            *value = InstanceField::Float {
                value: high - low,
                size: 8,
            };
        }
    }
    decoded.fields.push((
        joins::WALL_BODY_SOURCE_FIELD.into(),
        InstanceField::String(joins::WALL_BODY_JOIN_TRIMMED.into()),
    ));
    decoded.fields.push((
        joins::WALL_THICKNESS_FIELD.into(),
        InstanceField::Float {
            value: trim.thickness_feet,
            size: 8,
        },
    ));
    decoded.fields.push((
        joins::WALL_TRIM_START_FIELD.into(),
        InstanceField::Float {
            value: trim.start_feet,
            size: 8,
        },
    ));
    decoded.fields.push((
        joins::WALL_TRIM_END_FIELD.into(),
        InstanceField::Float {
            value: trim.end_feet,
            size: 8,
        },
    ));
}
