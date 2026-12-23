//! A wall whose end changes with height (RE-521, RE-556), or whose layers do (RE-564).
//!
//! At a corner of two layered walls Revit's export ends each layer on the layer
//! of the other wall it pairs up with
//! ([`crate::element_record_wall_joins::layer_reaches`]). It does so only over
//! the height the two walls share: where one goes on above or below the other, its
//! end is flat there, at the other's far or near face. Where three walls meet, it
//! depends on which of them stand at a height
//! ([`crate::element_record_wall_joins::left_out_ends`]). And a wall can have layers that
//! start or end at another height than it does. One outline cannot say
//! all that, so the wall is drawn as pieces standing on each other, one for each
//! stretch of its height, as a wall under a floor in part is (RE-267).
//!
//! The pass runs after every other pass over the walls, which all see the wall as one
//! extrusion, its tallest piece ([`tallest`]). A wall one of them has given another
//! body, or another plan, is left as it is.

use super::super::entities::{
    Extrusion, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape,
};
use super::{
    ELEMENT_RECORD_PROPERTY_SET, WALL_LAYER_HEIGHT_SOURCE, WALL_LAYER_JOIN_BODY_SOURCE,
    WALL_LAYER_JOIN_HEIGHT_SOURCE, WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY,
};
use crate::partition_schema_mvp::WallLayerBand;
use std::ops::Range;

/// How low, feet, a stretch of a wall may be and not be drawn on its own.
const LOWEST_STRETCH_FEET: f64 = 1e-3;

/// The runs of layers next to each other among those `present` marks.
pub(super) fn runs(present: &[bool]) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::new();
    for (layer, _) in present.iter().enumerate().filter(|(_, there)| **there) {
        match out.last_mut() {
            Some(run) if run.end == layer => run.end += 1,
            _ => out.push(layer..layer + 1),
        }
    }
    out
}

/// The stretch of `bands` that most of a wall from `base` to `top` is in, of those that have all
/// its layers where any does.
pub(super) fn tallest(bands: &[WallLayerBand], base: f64, top: f64) -> Option<&WallLayerBand> {
    let mut from = base;
    bands
        .iter()
        .map(|band| {
            let to = band.top_feet.min(top);
            let high = to - from;
            from = from.max(to);
            let whole = high > LOWEST_STRETCH_FEET && band.present.iter().all(|there| *there);
            (whole, high, band)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(.., band)| band)
}

/// A stretch of a wall's height.
pub(super) struct Band {
    /// The height it ends at, model feet; infinite for the last.
    pub top_feet: f64,
    /// The outlines of the layers the wall has there, in its body's frame: one, but where a
    /// layer between two others is missing, or all are.
    pub outlines: Vec<Vec<(f64, f64)>>,
    /// Whether it has all its layers there.
    pub whole: bool,
}

/// The stretches of one wall's height.
pub(super) struct Bands {
    /// Each stretch, lowest first.
    pub bands: Vec<Band>,
    /// The body the wall was made with.
    pub body: Extrusion,
}

impl Bands {
    /// The outlines the wall has between `level` and `top`, model feet.
    pub(super) fn outlines_over(
        &self,
        level: f64,
        top: f64,
    ) -> impl Iterator<Item = &[(f64, f64)]> {
        let pieces = self.pieces(level, top);
        let outlines = pieces.into_iter().flat_map(|(_, band)| &band.outlines);
        outlines.map(Vec::as_slice)
    }

    /// The pieces of a wall from `base` to `top`: where each ends, model feet, and the
    /// stretch whose outline it has.
    fn pieces(&self, base: f64, top: f64) -> Vec<(f64, &Band)> {
        let mut limits: Vec<f64> = self
            .bands
            .iter()
            .map(|band| band.top_feet)
            .filter(|&at| at > base + LOWEST_STRETCH_FEET && at < top - LOWEST_STRETCH_FEET)
            .collect();
        limits.push(top);
        limits.dedup_by(|a, b| *a - *b <= LOWEST_STRETCH_FEET);
        let mut out: Vec<(f64, &Band)> = Vec::with_capacity(limits.len());
        let mut from = base;
        for to in limits {
            let middle = (from + to) / 2.0;
            let Some(band) = self.bands.iter().find(|band| middle < band.top_feet) else {
                break;
            };
            match out.last_mut() {
                Some(last) if last.1.outlines == band.outlines => last.0 = to,
                _ => out.push((to, band)),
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
        let pieces = bands.pieces(base, base + height);
        let profile = |outline: &Vec<(f64, f64)>| ProfileDef::ArbitraryClosed {
            points: outline.clone(),
        };
        let Some((first_top, first)) = pieces
            .first()
            .and_then(|(to, band)| Some((*to, band.outlines.first()?)))
        else {
            continue;
        };
        if pieces.len() == 1 && pieces[0].1.outlines.len() == 1 {
            body.profile_override = Some(profile(first));
        } else {
            let mut items = vec![SolidShape::ExtrudedArea(Extrusion {
                height_feet: first_top - base,
                profile_override: Some(profile(first)),
                ..body.clone()
            })];
            let mut from = base;
            for (at, (to, band)) in pieces.iter().enumerate() {
                for outline in band.outlines.iter().skip(usize::from(at == 0)) {
                    items.push(SolidShape::PlacedExtrusion {
                        profile: profile(outline),
                        origin_feet: [0.0, 0.0, from - base],
                        axis: [0.0, 0.0, 1.0],
                        ref_direction: [1.0, 0.0, 0.0],
                        depth_feet: to - from,
                    });
                }
                from = *to;
            }
            *solid_shape = Some(SolidShape::Compound(items));
            let source = if pieces.iter().all(|(_, band)| band.whole) {
                WALL_LAYER_JOIN_HEIGHT_SOURCE
            } else {
                WALL_LAYER_HEIGHT_SOURCE
            };
            own.properties.push(Property {
                name: WALL_LAYER_JOIN_HEIGHT_SOURCE_PROPERTY.into(),
                value: PropertyValue::Text(source.into()),
            });
        }
        for property in &mut own.properties {
            if property.name == "BodySource" {
                property.value = PropertyValue::Text(WALL_LAYER_JOIN_BODY_SOURCE.into());
            }
        }
    }
}
