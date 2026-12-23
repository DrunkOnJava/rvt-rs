//! The layers of a wall that start or end at another height than the wall (RE-564).
//!
//! A wall type can unlock layers at its base or its top, and each wall of it says how far those
//! go: a cladding that runs down past the floor's edge, or one that starts at the ground where
//! the core behind it goes on to the footing. The record box has all of them in it.

use super::wall_joins::{floats, layer_ends, push_stretches};
use super::*;
use crate::element_record_wall_joins::EndStretch;
use crate::native_walls::{LayerExtension, NativeWall};

/// How short, feet, a stretch of a wall's height is to be left to the one below it.
const SHORTEST_STRETCH_FEET: f64 = 1e-3;

/// The heights a wall whose layers aren't all as high lies between, model feet.
struct Heights {
    /// Its record box's.
    all: [f64; 2],
    /// Those of its layers that aren't extended.
    own: [f64; 2],
    /// Each layer's, exterior first.
    layers: Vec<[f64; 2]>,
}

impl Heights {
    /// `None` where the wall's layers aren't known, or are all as high.
    fn of(wall: &DecodedElement, extended: &LayerExtension) -> Option<Self> {
        let count = layer_ends(&wall.fields)?.widths.len();
        let all = stands(wall)?;
        let (base, top) = (&extended.base_layers, &extended.top_layers);
        if base.iter().chain(top).any(|layer| *layer >= count) {
            return None;
        }
        // Where every layer goes, it's the wall that does.
        let goes = |feet: f64, layers: &[usize]| if layers.len() < count { feet } else { 0.0 };
        let (down, up) = (goes(extended.base_feet, base), goes(extended.top_feet, top));
        let own = [all[0] - down.min(0.0), all[1] - up.max(0.0)];
        let layers: Vec<[f64; 2]> = (0..count)
            .map(|layer| {
                [
                    own[0] + if base.contains(&layer) { down } else { 0.0 },
                    own[1] + if top.contains(&layer) { up } else { 0.0 },
                ]
            })
            .collect();
        let differ = layers.iter().any(|heights| *heights != layers[0]);
        (differ && own[1] - own[0] > SHORTEST_STRETCH_FEET).then_some(Self { all, own, layers })
    }

    /// Whether each layer is there at `height`.
    fn there(&self, height: f64) -> impl Iterator<Item = bool> + '_ {
        self.layers
            .iter()
            .map(move |[low, high]| *low < height && height < *high)
    }
}

/// The heights a wall's record box lies between, model feet.
fn stands(wall: &DecodedElement) -> Option<[f64; 2]> {
    let base = float(wall, "m_locationZ")?;
    Some([base, base + float(wall, "m_bboxHeight")?])
}

fn float(wall: &DecodedElement, wanted: &str) -> Option<f64> {
    wall.fields.iter().find_map(|(name, value)| match value {
        InstanceField::Float { value, .. } if name == wanted => Some(*value),
        _ => None,
    })
}

/// The wall that `slot`'s end of `wall` meets and whether it runs through there, where a butt
/// join decides it.
fn met(wall: &DecodedElement, slot: usize) -> Option<(u32, bool)> {
    let partner = wall.fields.iter().find_map(|(name, value)| match value {
        InstanceField::ElementId { id, .. } if name == WALL_JOIN_PARTNER_FIELDS[slot] => Some(*id),
        _ => None,
    })?;
    let through = wall.fields.iter().find_map(|(name, value)| match value {
        InstanceField::Bool(through) if name == WALL_JOIN_THROUGH_FIELDS[slot] => Some(*through),
        _ => None,
    })?;
    Some((partner, through))
}

/// The end `slot` of a wall of `count` layers, from its base to its top, where each of them ends
/// square at a line of its own.
fn end_stretches(
    wall: &DecodedElement,
    slot: usize,
    all: [f64; 2],
    count: usize,
) -> Option<Vec<EndStretch>> {
    if let Some(band) = floats(&wall.fields, WALL_JOIN_LAYER_BAND_FIELDS[slot]) {
        let each = count + 2;
        return (!band.is_empty() && band.len() % each == 0).then(|| {
            band.chunks(each)
                .map(|at| EndStretch {
                    heights_feet: [at[0], at[1]],
                    reach_feet: at[2..].to_vec(),
                })
                .collect()
        });
    }
    let reach_feet = floats(&wall.fields, WALL_JOIN_LAYER_REACH_FIELDS[slot])?;
    (reach_feet.len() == count).then(|| {
        vec![EndStretch {
            heights_feet: all,
            reach_feet,
        }]
    })
}

/// The wall another one meets at a corner.
struct Met<'a> {
    /// Whether it's the other that runs through there.
    through: bool,
    /// Its [`Heights`], where its layers aren't all as high.
    heights: Option<&'a Heights>,
    /// The heights its record box lies between.
    stands: [f64; 2],
    /// How far past this wall's end its near face and its far face are, feet.
    faces: [f64; 2],
}

/// How far past the end `slot` of `wall` the near face and the far face of `other` are, which
/// it meets squarely, feet. The other's line need not pass through that end.
fn faces_past(wall: &WallAxis, slot: usize, other: &WallAxis) -> Option<[f64; 2]> {
    let [point, far] = if slot == 0 {
        [wall.start, wall.end]
    } else {
        [wall.end, wall.start]
    };
    let run = [far[0] - point[0], far[1] - point[1]];
    let length = run[0].hypot(run[1]);
    let past =
        ((point[0] - other.start[0]) * run[0] + (point[1] - other.start[1]) * run[1]) / length;
    let half = other.thickness_feet / 2.0;
    past.is_finite().then_some([past - half, past + half])
}

/// How far past its line's end every layer that a wall has at `height` reaches, where they end
/// together there and not each on its own line, `reach_feet`.
///
/// Below or above the wall itself, where only its extended layers are, they end at the far face
/// of a wall that has all its layers there, or at its near face where this one stops. Where the
/// other wall's layers are missing too, the wall that runs through goes as far as the farthest
/// of its own, and the one that stops as far as the nearest. Where a wall's extended layers start
/// higher or end lower than it does, the others end as they do beside them, but for the wall
/// that runs through past one whose layers are missing there too: all it has goes as far as the
/// farthest.
fn together(own: &Heights, met: &Met, height: f64, reach_feet: &[f64]) -> Option<f64> {
    let reaches = own
        .there(height)
        .zip(reach_feet)
        .filter_map(|(there, reach)| there.then_some(*reach));
    let (count, near, far) = reaches.fold(
        (0, f64::INFINITY, f64::NEG_INFINITY),
        |(count, near, far), reach| (count + 1, near.min(reach), far.max(reach)),
    );
    if count == 0 || count == reach_feet.len() {
        return None;
    }
    let missing = met
        .heights
        .is_some_and(|other| other.there(height).any(|there| !there));
    let beyond = height < own.own[0] || height > own.own[1];
    let beside = met.stands[0] < height && height < met.stands[1];
    let [near_face, far_face] = met.faces;
    match (beyond, met.through) {
        (true, through) if beside && !missing => Some(if through { far_face } else { near_face }),
        (true, true) => Some(far),
        (true, false) if missing => Some(near),
        (false, true) if missing => Some(far),
        _ => None,
    }
}

/// Give each wall with extended layers ([`NativeWall::extended`]) the heights they lie between
/// ([`WALL_LAYER_HEIGHTS_FIELD`]), and its ends over the stretches of its height where not all
/// of them are there ([`together`]).
///
/// It runs after the ends themselves are decided, and after the walls' lengths, which are those
/// of their curves.
pub(super) fn attach_layer_heights(
    walls: &mut [DecodedElement],
    native: &BTreeMap<u64, NativeWall>,
) {
    let heights: BTreeMap<u32, Heights> = walls
        .iter()
        .filter_map(|wall| {
            let id = wall.id?;
            let extended = native.get(&u64::from(id))?.extended.as_ref()?;
            Some((id, Heights::of(wall, extended)?))
        })
        .collect();
    if heights.is_empty() {
        return;
    }
    let bodies: BTreeMap<u32, ([f64; 2], WallAxis)> = walls
        .iter()
        .filter_map(|wall| {
            Some((
                wall.id?,
                (stands(wall)?, wall_axis_from_fields(&wall.fields)?),
            ))
        })
        .collect();
    for wall in walls.iter_mut() {
        let Some((id, own)) = wall.id.and_then(|id| Some((id, heights.get(&id)?))) else {
            continue;
        };
        for slot in [0, 1] {
            let Some((other, through)) = met(wall, slot) else {
                continue;
            };
            // End to end: at a T joint the wall's own end is the same all the way up.
            let corner = native.get(&u64::from(id)).is_some_and(|record| {
                let mut members = record.joins.iter().flatten().flatten();
                members.any(|(member, end)| *member == u64::from(other) && *end < 2)
            });
            let (true, Some((_, axis)), Some((stands, other_axis))) =
                (corner, bodies.get(&id), bodies.get(&other))
            else {
                continue;
            };
            let Some(faces) = faces_past(axis, slot, other_axis) else {
                continue;
            };
            let Some(ends) = end_stretches(wall, slot, own.all, own.layers.len()) else {
                continue;
            };
            let met = Met {
                through,
                heights: heights.get(&other),
                stands: *stands,
                faces,
            };
            let changed = own.ends_by_height(&ends, &met);
            let same = |at: &EndStretch| {
                let middle = (at.heights_feet[0] + at.heights_feet[1]) / 2.0;
                stretch_at(&ends, middle).is_some_and(|was| was.reach_feet == at.reach_feet)
            };
            if changed.iter().all(same) {
                continue;
            }
            let replaced = [
                WALL_JOIN_LAYER_REACH_FIELDS[slot],
                WALL_JOIN_LAYER_BAND_FIELDS[slot],
            ];
            wall.fields
                .retain(|(name, _)| !replaced.contains(&name.as_str()));
            push_stretches(&mut wall.fields, slot, &changed);
        }
        let values = own.layers.iter().flatten();
        wall.fields.push((
            WALL_LAYER_HEIGHTS_FIELD.into(),
            InstanceField::Vector(
                values
                    .map(|&value| InstanceField::Float { value, size: 8 })
                    .collect(),
            ),
        ));
    }
}

/// The one of `ends` that `height` is in: the first and the last go on past the wall's base and
/// top.
fn stretch_at(ends: &[EndStretch], height: f64) -> Option<&EndStretch> {
    ends.iter()
        .rfind(|at| at.heights_feet[0] <= height)
        .or(ends.first())
}

impl Heights {
    /// An end of the wall, `ends`, with [`together`] applied where not all its layers are there.
    fn ends_by_height(&self, ends: &[EndStretch], met: &Met) -> Vec<EndStretch> {
        let [base, top] = self.all;
        let mut limits: Vec<f64> = ends
            .iter()
            .skip(1)
            .map(|at| at.heights_feet[0])
            .chain(self.layers.iter().flatten().copied())
            .filter(|at| *at > base + SHORTEST_STRETCH_FEET && *at < top - SHORTEST_STRETCH_FEET)
            .collect();
        limits.sort_by(f64::total_cmp);
        limits.dedup_by(|a, b| *a - *b <= SHORTEST_STRETCH_FEET);
        limits.push(top);
        let mut from = base;
        let mut out: Vec<EndStretch> = Vec::with_capacity(limits.len());
        for to in limits {
            let middle = (from + to) / 2.0;
            // Past the wall's own base or top its layers end as they do just inside it.
            let [low, high] = self.own;
            let inside = middle.clamp(
                low + SHORTEST_STRETCH_FEET / 2.0,
                high - SHORTEST_STRETCH_FEET / 2.0,
            );
            let Some(at) = stretch_at(ends, inside) else {
                break;
            };
            let reach_feet = match together(self, met, middle, &at.reach_feet) {
                Some(reach) => vec![reach; at.reach_feet.len()],
                None => at.reach_feet.clone(),
            };
            match out.last_mut() {
                Some(last) if last.reach_feet == reach_feet => last.heights_feet[1] = to,
                _ => out.push(EndStretch {
                    heights_feet: [from, to],
                    reach_feet,
                }),
            }
            from = to;
        }
        out
    }
}
