//! The site model lines of an `OST_SITE` element's saved graphics, as an
//! IFC `FootPrint` representation (#2424).
//!
//! The sampled curves come from the element's `GLine`/`GArc` saved-graphics
//! leaves (see `crate::native_graphics_traversal::site_markings`). They
//! keep the style id their leaf names; the style's `GStyleElem` record gives
//! the colour. This module only turns the curves into the model data and
//! never writes a JSON property: the lines are IFC geometry.
use super::IfcModel;
use super::entities::{CurveSegment, IfcEntity, SiteFootprint, SiteFootprintCurve};
use crate::research::partition_element_records as per;
use std::collections::{BTreeMap, BTreeSet};

/// A `GArc` is sampled 24 steps of 4 points; a `GLine` has 2 points.
const ARC_SAMPLES: usize = 24 * 4 + 1;

/// The sampled site lines of each element: per element index, each style id
/// (`GStyleElem.m_id`) with its sampled points in the element's frame, feet.
pub(crate) type SiteLinePaths = BTreeMap<usize, Vec<(i64, Vec<[f64; 3]>)>>;

/// Attaches the lines read from each element's saved graphics to the model,
/// replacing any previous footprints of these elements.
pub(crate) fn attach(rf: &mut crate::RevitFile, model: &mut IfcModel, lines: SiteLinePaths) {
    if lines.is_empty() {
        return;
    }
    let ids: BTreeSet<u64> = lines
        .values()
        .flatten()
        .filter_map(|(style, _)| u64::try_from(*style).ok())
        .collect();
    let Some(colours) = style_colours(rf, &ids) else {
        return;
    };
    for (index, paths) in lines {
        let mut by_colour: BTreeMap<[u8; 3], Vec<SiteFootprintCurve>> = BTreeMap::new();
        for (style, points) in paths {
            let Some(Some(rgb)) = colours.get(&style) else {
                continue;
            };
            let Some(curve) = footprint_curve(&points) else {
                continue;
            };
            by_colour.entry(*rgb).or_default().push(curve);
        }
        if by_colour.is_empty()
            || !matches!(
                model.entities.get(index),
                Some(IfcEntity::BuildingElement { .. })
            )
        {
            continue;
        }
        model.site_footprints.insert(
            index,
            by_colour
                .into_iter()
                .map(|(rgb, curves)| SiteFootprint { rgb, curves })
                .collect(),
        );
    }
}

/// The colour of each style id named by a site line leaf. A style whose
/// colour is ambiguous (a repeated id, or none read) maps to `None`.
fn style_colours(
    rf: &mut crate::RevitFile,
    ids: &BTreeSet<u64>,
) -> Option<BTreeMap<i64, Option<[u8; 3]>>> {
    use crate::native_document as doc;
    use crate::native_metadata::identifier;
    let opts = doc::Options {
        selected_ids: ids.clone(),
        releases: doc::NATIVE_RELEASES,
        uncached_partitions: cfg!(target_arch = "wasm32"),
        ..Default::default()
    };
    let mut colours: BTreeMap<i64, Option<[u8; 3]>> = BTreeMap::new();
    let result = doc::extract_graphs(rf, &opts, |record| {
        let id = record.identity.element_id as i64;
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        if root.class_name != "GStyleElem"
            || identifier(&root.fields["m_id"]).ok() != Some(id)
            || identifier(&root.fields["m_categoryId"]).ok() != Some(per::OST_SITE)
            || root.fields["m_gstyleType"].as_i64() != Some(1)
        {
            return Ok(());
        }
        let mut styles = graph.objects.iter().filter(|o| o.class_name == "GStyle");
        let colour = styles
            .next()
            .filter(|_| styles.next().is_none())
            .and_then(|style| style.fields["m_color"].as_u64())
            .filter(|v| *v <= 0xffffff)
            // `GStyle.m_color` is packed as `0x00BBGGRR`, as the material
            // colours are.
            .map(|v| {
                [
                    (v & 0xff) as u8,
                    ((v >> 8) & 0xff) as u8,
                    ((v >> 16) & 0xff) as u8,
                ]
            });
        colours
            .entry(id)
            .and_modify(|entry| *entry = None)
            .or_insert(colour);
        Ok(())
    });
    result.ok()?;
    Some(colours)
}

/// One sampled path as the `IfcIndexedPolyCurve` points and segments that
/// draw the same curve: a line as one `IfcLineIndex`, an arc as one
/// `IfcArcIndex` through its middle sample, and a full circle sampled back
/// onto its first point as two half-circle arcs.
///
/// The points are in the element's own frame in feet; the writer converts to
/// metres. The sampled coordinates are the original analytic curve's points,
/// so the three points of an arc lie on its circle exactly (to rounding),
/// and no fitting is needed.
fn footprint_curve(points: &[[f64; 3]]) -> Option<SiteFootprintCurve> {
    let xy = |p: &[f64; 3]| (p[0], p[1]);
    let distance =
        |a: (f64, f64), b: (f64, f64)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    match points.len() {
        2 => {
            let (a, b) = (xy(&points[0]), xy(&points[1]));
            (distance(a, b) > 1e-9).then(|| SiteFootprintCurve {
                points: vec![a, b],
                segments: vec![CurveSegment::Line([0, 1])],
            })
        }
        n if n >= 3 => {
            let first = xy(&points[0]);
            let last = xy(&points[n - 1]);
            let closed = distance(first, last) < 1e-6;
            if closed {
                if n != ARC_SAMPLES {
                    return None;
                }
                let at = |step: usize| xy(&points[step * 4]);
                Some(SiteFootprintCurve {
                    points: vec![at(0), at(6), at(12), at(18), at(24)],
                    segments: vec![CurveSegment::Arc([0, 1, 2]), CurveSegment::Arc([2, 3, 4])],
                })
            } else {
                let mid = (n - 1) / 2;
                Some(SiteFootprintCurve {
                    points: vec![first, xy(&points[mid]), last],
                    segments: vec![CurveSegment::Arc([0, 1, 2])],
                })
            }
        }
        _ => None,
    }
}
