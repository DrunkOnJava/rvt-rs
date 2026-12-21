//! A wall that stands above or below the wall it meets at a corner (RE-521).
//!
//! At a corner of two layered walls Revit's export ends each layer on the layer
//! of the other wall it pairs up with
//! ([`crate::element_record_wall_joins::layer_reaches`]). It does so only over
//! the height the two walls share: where one goes on above or below the other, its
//! end is flat there, at the other's far or near face. One outline cannot say
//! both, so the wall is drawn as pieces standing on each other, one for each
//! stretch of its height, as a wall under a floor in part is (RE-267).
//!
//! The pass runs after every other pass over the walls, which all see the wall as
//! one extrusion with that end flat. A wall one of them has given another body, or
//! another plan, is left as it is.

use super::super::entities::{
    Extrusion, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape,
};
use super::{
    ELEMENT_RECORD_PROPERTY_SET, WALL_LAYER_JOIN_BODY_SOURCE, WALL_LAYER_JOIN_HEIGHT_SOURCE,
    WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY,
};

/// How low, feet, a stretch of a wall may be and not be drawn on its own.
const LOWEST_STRETCH_FEET: f64 = 1e-3;

/// The plans of one wall, in its body's frame.
pub(super) struct Bands {
    /// The heights, model feet, between which the layers interlock at the wall's
    /// start and at its end; `None` where that end is the same over its height.
    pub heights_feet: [Option<[f64; 2]>; 2],
    /// The wall's outline with neither of the two interlocked, the start, the
    /// end, and both.
    pub plans: [Vec<(f64, f64)>; 4],
    /// The body the wall was made with.
    pub body: Extrusion,
}

impl Bands {
    /// The stretches of a wall from `base` to `top`: where each ends, model
    /// feet, and which of [`Self::plans`] it has.
    fn stretches(&self, base: f64, top: f64) -> Vec<(f64, usize)> {
        let mut limits: Vec<f64> = self
            .heights_feet
            .iter()
            .flatten()
            .flatten()
            .copied()
            .filter(|&at| at > base + LOWEST_STRETCH_FEET && at < top - LOWEST_STRETCH_FEET)
            .collect();
        limits.push(top);
        limits.sort_by(f64::total_cmp);
        limits.dedup_by(|a, b| *a - *b <= LOWEST_STRETCH_FEET);
        let mut out: Vec<(f64, usize)> = Vec::with_capacity(limits.len());
        let mut from = base;
        for to in limits {
            let middle = (from + to) / 2.0;
            let plan = self
                .heights_feet
                .iter()
                .enumerate()
                .filter(|(_, heights)| {
                    heights.is_some_and(|[low, high]| middle > low && middle < high)
                })
                .map(|(end, _)| 1 << end)
                .sum();
            match out.last_mut() {
                Some(last) if last.1 == plan => last.0 = to,
                _ => out.push((to, plan)),
            }
            from = to;
        }
        out
    }
}

/// Draw each wall of `pending`, an index into `entities` and its [`Bands`], with
/// its layers interlocked over the heights it shares with the walls it meets.
pub(super) fn stack_corner_bands(entities: &mut [IfcEntity], pending: &[(usize, Bands)]) {
    for (index, bands) in pending {
        let Some(IfcEntity::BuildingElement {
            location_feet: Some(location),
            extrusion: Some(body),
            solid_shape: solid_shape @ None,
            property_set: Some(own),
            ..
        }) = entities.get_mut(*index)
        else {
            continue;
        };
        let planned = body.width_feet == bands.body.width_feet
            && body.depth_feet == bands.body.depth_feet
            && body.profile_override == bands.body.profile_override;
        let (base, height) = (location[2], body.height_feet);
        if !planned
            || own.name != ELEMENT_RECORD_PROPERTY_SET
            || !(base.is_finite() && height.is_finite() && height > LOWEST_STRETCH_FEET)
        {
            continue;
        }
        let stretches = bands.stretches(base, base + height);
        if stretches.iter().all(|(_, plan)| *plan == 0) {
            continue;
        }
        let outline = |plan: usize| ProfileDef::ArbitraryClosed {
            points: bands.plans[plan].clone(),
        };
        let [first, rest @ ..] = &stretches[..] else {
            continue;
        };
        if rest.is_empty() {
            body.profile_override = Some(outline(first.1));
        } else {
            let mut items = vec![SolidShape::ExtrudedArea(Extrusion {
                height_feet: first.0 - base,
                profile_override: Some(outline(first.1)),
                ..body.clone()
            })];
            let mut from = first.0;
            for (to, plan) in rest {
                items.push(SolidShape::PlacedExtrusion {
                    profile: outline(*plan),
                    origin_feet: [0.0, 0.0, from - base],
                    axis: [0.0, 0.0, 1.0],
                    ref_direction: [1.0, 0.0, 0.0],
                    depth_feet: to - from,
                });
                from = *to;
            }
            *solid_shape = Some(SolidShape::Compound(items));
            own.properties.push(Property {
                name: WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY.into(),
                value: PropertyValue::Text(WALL_LAYER_JOIN_HEIGHT_SOURCE.into()),
            });
        }
        for property in &mut own.properties {
            if property.name == "BodySource" {
                property.value = PropertyValue::Text(WALL_LAYER_JOIN_BODY_SOURCE.into());
            }
        }
    }
}
