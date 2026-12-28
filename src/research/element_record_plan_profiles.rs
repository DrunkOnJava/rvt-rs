//! Plan profiles for sketched elements, from `OST_SketchLines`
//! partition element records (#31, RE-25).
//!
//! A Revit floor is a sketch: a set of boundary curves that close one
//! outer loop and zero or more inner loops. On Revit 2024 project
//! partitions each of those curves is framed as its **own** partition
//! element record — the same 88-byte prologue
//! [`crate::partition_element_records`] documents — carrying
//! `BuiltInCategory`
//! [`crate::partition_element_records::OST_SKETCH_LINES`] (-2000045),
//! its own bounding box, and the sketched element's ElementId in
//! [`crate::partition_element_records::PartitionElementRecord::owner_reference`].
//!
//! # The join
//!
//! `owner_reference` — the last slot of the *second* counted
//! reference list at `+0x88` — is an exact ElementId join. It uses no
//! geometry at all: a sketch line belongs to the element the byte
//! names, or to nothing.
//!
//! # The reconstruction
//!
//! A sketch-line record carries its segment's **bounding box**, not
//! its endpoints. For a segment parallel to an axis that is the same
//! thing; for a diagonal it leaves two candidate endpoint pairs (the
//! two diagonals of the box), and a handful of records carry a box
//! that is looser than the segment. Both are resolved by the loop
//! itself, never by the reference export:
//!
//! 1. Every segment whose box is degenerate on exactly one axis
//!    contributes its endpoints outright.
//! 2. Every remaining segment is placed only when exactly **one**
//!    pair of still-open vertices fits its box — first trying the
//!    corner pairs (the box's own diagonals), then, only when no
//!    corner pair is open, a pair that spans the box lengthwise and
//!    is degenerate across it.
//! 3. Placement repeats until nothing is left. A segment that never
//!    has exactly one candidate, a vertex that does not end at degree
//!    2, an unused edge, or a loop shorter than three vertices all
//!    reject the whole element — [`plan_profile_from_segments`]
//!    returns `None` rather than a guessed polygon.
//!
//! Collinear vertices are then merged, which is what makes the
//! recovered loop comparable to an exporter's: Revit splits one
//! straight boundary run into several sketch lines.
//!
//! # Honesty
//!
//! - Nothing here invents a vertex. Every coordinate emitted is a
//!   corner of a recorded bounding box, or (RE-50,
//!   [`plan_profile_from_lines`]) an end of the line a sketch line's own
//!   data records, used only where the boxes do not close and only when
//!   that end lies in the sketch line's box.
//! - The endpoint choice is a *closure* rule, not a fit: it accepts
//!   only when the choice is forced, and rejects the element
//!   otherwise. It is not scored against, or tuned to, the reference
//!   export — RE-25 measures it afterwards.
//! - Loops are ordered by absolute area, largest first, and the
//!   largest is named the outer loop. Containment is not tested; on
//!   the recorded edge every inner loop lies inside the outer one,
//!   and a sketch where it does not would need its own measurement.
//! - What Revit calls the second reference list is not claimed. Only
//!   that its last slot names the sketched element on the recorded
//!   edge.

use crate::ifc::element_provenance::{CopyRule, ValueSource};
use crate::le_bytes;
use crate::partition_element_records::PartitionElementRecord;
use crate::walker::InstanceField;
use std::collections::BTreeMap;

/// Vertex-coincidence tolerance, in feet.
///
/// Recorded plan coordinates carry the floating dust of Revit's own
/// transform (`177.00000000000011` for a nominal 177 ft), so vertices
/// are matched with a tolerance rather than by bit equality.
pub const VERTEX_EPS_FEET: f64 = 1e-6;

/// Relative cross-product below which three vertices are collinear.
pub const COLLINEAR_EPS: f64 = 1e-9;

/// Largest distance a sketch arc's chords may stray from the arc, feet
/// (RE-96), as a curved wall's are drawn (RE-75).
pub const SKETCH_ARC_TOLERANCE_FEET: f64 = 0.0005;

/// A sketch arc drawn as points from its start to its end, each chord
/// within [`SKETCH_ARC_TOLERANCE_FEET`] of the arc (RE-96). `None` for an arc
/// sweeping no angle or more than a full turn.
pub fn arc_points(arc: &crate::partition_beam_axes::BoundedArc) -> Option<Vec<[f64; 3]>> {
    let sweep = arc.end_angle - arc.start_angle;
    if !(sweep.is_finite() && sweep > 0.0 && sweep <= std::f64::consts::TAU) {
        return None;
    }
    let step = 2.0
        * (1.0 - SKETCH_ARC_TOLERANCE_FEET / arc.radius)
            .clamp(-1.0, 1.0)
            .acos();
    let count = ((sweep / step).ceil() as usize).clamp(1, 512);
    Some(
        (0..=count)
            .map(|index| arc.point(arc.start_angle + sweep * index as f64 / count as f64))
            .collect(),
    )
}

/// Value of [`PLAN_PROFILE_SOURCE_FIELD`] for this carrier.
pub const PLAN_PROFILE_SOURCE: &str = "partition_element_record_sketch_lines";

/// Field carrying the recovered outer boundary loop.
pub const PLAN_PROFILE_OUTER_FIELD: &str = "m_plan_profile_outer";
/// Field carrying the recovered inner boundary loops (voids).
pub const PLAN_PROFILE_INNER_FIELD: &str = "m_plan_profile_inner";
/// Field recording where the profile came from.
pub const PLAN_PROFILE_SOURCE_FIELD: &str = "m_plan_profile_source";
/// Field recording how many sketch-line records the profile used.
pub const PLAN_PROFILE_SEGMENTS_FIELD: &str = "m_plan_profile_segments";
/// Field carrying the further pieces of a sketch made of separate loops
/// (#331): each piece an outer loop followed by its voids.
pub const PLAN_PROFILE_PIECES_FIELD: &str = "m_plan_profile_pieces";
/// Field carrying [`PlanProfile::first_drawn_piece`] (#1209).
pub const PLAN_PROFILE_FIRST_PIECE_FIELD: &str = "m_plan_profile_first_piece";
/// Field carrying the void loops whose sketch lines tag them (RE-151): each
/// the piece it is in, its tag and the loop.
pub const PLAN_PROFILE_VOID_OPENINGS_FIELD: &str = "m_plan_profile_void_openings";

/// A void loop of a sketch and the sketch line that tags it (RE-151). Revit's
/// export writes a floor's void as an `IfcOpeningElement` voiding the floor,
/// with the loop's outline, and the `Tag` the ElementId of one of the sketch
/// lines on the loop (RE-339).
#[derive(Debug, Clone, PartialEq)]
pub struct VoidOpening {
    /// The piece the void is in: 0 the first, `n` the `n`th of
    /// [`PlanProfile::pieces`].
    pub piece: usize,
    /// The ElementId of the sketch line that tags the loop: the lowest of the
    /// lines on it, the highest where they are read to run clockwise in
    /// ElementId order.
    pub tag: u32,
    /// The loop, counter-clockwise.
    pub outline_xy: Vec<(f64, f64)>,
    /// How long the tag's line is, feet, where the direction the loop's first
    /// line is stored in says which line that is (RE-355, RE-655).
    pub tag_line_feet: Option<f64>,
}

/// One further piece of a plan profile whose sketch is several separate
/// loops (#331): an outer loop and the voids inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanPiece {
    /// Outer boundary loop, counter-clockwise.
    pub outer_xy: Vec<(f64, f64)>,
    /// Inner boundary loops (voids), clockwise, largest first.
    pub inner_xy: Vec<Vec<(f64, f64)>>,
}

/// A recovered plan profile: one outer loop and zero or more voids.
///
/// Vertices are in project plan coordinates (feet), in loop order,
/// without a repeated closing vertex. The outer loop is
/// counter-clockwise and every inner loop clockwise.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanProfile {
    /// Outer boundary loop, counter-clockwise.
    pub outer_xy: Vec<(f64, f64)>,
    /// Inner boundary loops (voids), clockwise, largest first.
    pub inner_xy: Vec<Vec<(f64, f64)>>,
    /// ElementIds of the sketch-line records the loops were built
    /// from, ascending.
    pub segment_ids: Vec<u32>,
    /// Further pieces, largest first, when the sketch is several separate
    /// loops rather than one outer loop with voids (#331). Revit's own
    /// export writes each piece as its own element with the element's
    /// `Tag`. Empty for a single-piece sketch.
    pub pieces: Vec<PlanPiece>,
    /// The voids whose sketch lines tag them (RE-151), by piece and then
    /// largest first.
    pub void_openings: Vec<VoidOpening>,
    /// Of a sketch of separate loops, the piece its two lowest-ElementId
    /// lines, the first drawn, both lie on: 0 for the outer loop's piece,
    /// `i + 1` for `pieces[i]` (#1209). Revit's export gives a ceiling in
    /// pieces the area of that piece as its `GrossArea`: 62 of 62 on the BIM4LCA
    /// offices, where the two lines lie on one piece (13 more ceilings, whose
    /// two lowest lines lie on two pieces, include one where the lowest
    /// line's piece is not Revit's). `None` for one piece, or where the two
    /// lines are not both on one outer loop.
    pub first_drawn_piece: Option<usize>,
}

impl PlanProfile {
    /// Total vertex count across every loop of every piece.
    pub fn vertex_count(&self) -> usize {
        let loops = |outer: &[(f64, f64)], inner: &[Vec<(f64, f64)>]| {
            outer.len() + inner.iter().map(Vec::len).sum::<usize>()
        };
        loops(&self.outer_xy, &self.inner_xy)
            + self
                .pieces
                .iter()
                .map(|piece| loops(&piece.outer_xy, &piece.inner_xy))
                .sum::<usize>()
    }

    /// The profile's plan bounding box `[min_x, min_y, max_x, max_y]`.
    pub fn plan_bounds_feet(&self) -> Option<[f64; 4]> {
        let mut bounds: Option<[f64; 4]> = None;
        for &(x, y) in &self.outer_xy {
            bounds = Some(match bounds {
                None => [x, y, x, y],
                Some(b) => [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)],
            });
        }
        bounds
    }

    /// Plan extent of every piece's outer loop, `[min x, min y, max x,
    /// max y]` feet (RE-96).
    pub fn plan_extent_feet(&self) -> Option<[f64; 4]> {
        self.outer_xy
            .iter()
            .chain(self.pieces.iter().flat_map(|piece| piece.outer_xy.iter()))
            .fold(None, |bounds, &(x, y)| {
                Some(match bounds {
                    None => [x, y, x, y],
                    Some(b) => [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)],
                })
            })
    }

    /// The `DecodedElement` fields carrying this profile.
    pub fn fields(&self) -> Vec<(String, InstanceField)> {
        let integer = |value: i64| InstanceField::Integer {
            value,
            signed: false,
            size: 8,
        };
        let mut fields = vec![
            (PLAN_PROFILE_OUTER_FIELD.into(), loop_field(&self.outer_xy)),
            (
                PLAN_PROFILE_INNER_FIELD.into(),
                InstanceField::Vector(self.inner_xy.iter().map(|l| loop_field(l)).collect()),
            ),
            (
                PLAN_PROFILE_SOURCE_FIELD.into(),
                InstanceField::String(PLAN_PROFILE_SOURCE.into()),
            ),
            (
                PLAN_PROFILE_SEGMENTS_FIELD.into(),
                InstanceField::Integer {
                    value: self.segment_ids.len() as i64,
                    signed: false,
                    size: 8,
                },
            ),
            (
                PLAN_PROFILE_PIECES_FIELD.into(),
                InstanceField::Vector(
                    self.pieces
                        .iter()
                        .map(|piece| {
                            InstanceField::Vector(vec![
                                loop_field(&piece.outer_xy),
                                InstanceField::Vector(
                                    piece.inner_xy.iter().map(|l| loop_field(l)).collect(),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
        ];
        if let Some(piece) = self.first_drawn_piece {
            fields.push((PLAN_PROFILE_FIRST_PIECE_FIELD.into(), integer(piece as i64)));
        }
        if !self.void_openings.is_empty() {
            fields.push((
                PLAN_PROFILE_VOID_OPENINGS_FIELD.into(),
                InstanceField::Vector(
                    self.void_openings
                        .iter()
                        .map(|void| {
                            let mut parts = vec![
                                integer(void.piece as i64),
                                integer(i64::from(void.tag)),
                                loop_field(&void.outline_xy),
                            ];
                            parts.extend(
                                void.tag_line_feet
                                    .map(|value| InstanceField::Float { value, size: 8 }),
                            );
                            InstanceField::Vector(parts)
                        })
                        .collect(),
                ),
            ));
        }
        fields
    }
}

/// Read back a profile written by [`PlanProfile::fields`].
///
/// Returns `None` unless [`PLAN_PROFILE_SOURCE_FIELD`] names this
/// carrier and the outer loop decodes to at least three vertices, so
/// a consumer never mistakes some other field set for a profile.
/// `segment_ids` is not round-tripped; the count is.
pub fn plan_profile_from_fields(fields: &[(String, InstanceField)]) -> Option<PlanProfile> {
    let mut source_ok = false;
    let mut outer = None;
    let mut inner = Vec::new();
    let mut segments = 0usize;
    let mut pieces = Vec::new();
    let mut void_openings = Vec::new();
    let mut first_drawn_piece = None;
    for (name, value) in fields {
        match (name.as_str(), value) {
            (PLAN_PROFILE_SOURCE_FIELD, InstanceField::String(text)) => {
                source_ok = text == PLAN_PROFILE_SOURCE
                    || crate::partition_room_boundaries::is_room_outline_source(text)
                    || text == crate::partition_area_records::AREA_BOUNDARY_SOURCE
                    || text == crate::partition_area_records::AREA_TOPOLOGY_SOURCE
                    || text == crate::partition_schema_mvp::LANDING_OUTLINE_SOURCE;
            }
            (PLAN_PROFILE_OUTER_FIELD, field) => outer = points_from_field(field),
            (PLAN_PROFILE_INNER_FIELD, InstanceField::Vector(loops)) => {
                inner = loops.iter().filter_map(points_from_field).collect();
            }
            (PLAN_PROFILE_SEGMENTS_FIELD, InstanceField::Integer { value, .. }) => {
                segments = (*value).max(0) as usize;
            }
            (PLAN_PROFILE_PIECES_FIELD, InstanceField::Vector(items)) => {
                pieces = items.iter().filter_map(piece_from_field).collect();
            }
            (PLAN_PROFILE_VOID_OPENINGS_FIELD, InstanceField::Vector(items)) => {
                void_openings = items.iter().filter_map(void_opening_from_field).collect();
            }
            (PLAN_PROFILE_FIRST_PIECE_FIELD, InstanceField::Integer { value, .. }) => {
                first_drawn_piece = usize::try_from(*value).ok();
            }
            _ => {}
        }
    }
    if !source_ok {
        return None;
    }
    let outer = outer?;
    if outer.len() < 3 {
        return None;
    }
    Some(PlanProfile {
        outer_xy: outer,
        inner_xy: inner,
        segment_ids: vec![0; segments],
        pieces,
        void_openings,
        first_drawn_piece,
    })
}

fn void_opening_from_field(field: &InstanceField) -> Option<VoidOpening> {
    let InstanceField::Vector(parts) = field else {
        return None;
    };
    let [
        InstanceField::Integer { value: piece, .. },
        InstanceField::Integer { value: tag, .. },
        outline,
        tag_line @ ..,
    ] = parts.as_slice()
    else {
        return None;
    };
    let outline_xy = points_from_field(outline)?;
    (outline_xy.len() >= 3).then_some(VoidOpening {
        piece: usize::try_from(*piece).ok()?,
        tag: u32::try_from(*tag).ok()?,
        outline_xy,
        tag_line_feet: match tag_line {
            [InstanceField::Float { value, .. }] => Some(*value),
            _ => None,
        },
    })
}

fn piece_from_field(field: &InstanceField) -> Option<PlanPiece> {
    let InstanceField::Vector(parts) = field else {
        return None;
    };
    let [outer, InstanceField::Vector(inner)] = parts.as_slice() else {
        return None;
    };
    let outer_xy = points_from_field(outer)?;
    if outer_xy.len() < 3 {
        return None;
    }
    Some(PlanPiece {
        outer_xy,
        inner_xy: inner.iter().filter_map(points_from_field).collect(),
    })
}

pub(crate) fn points_from_field(field: &InstanceField) -> Option<Vec<(f64, f64)>> {
    let InstanceField::Vector(points) = field else {
        return None;
    };
    let mut out = Vec::with_capacity(points.len());
    for point in points {
        let InstanceField::Vector(pair) = point else {
            return None;
        };
        match pair.as_slice() {
            [
                InstanceField::Float { value: x, .. },
                InstanceField::Float { value: y, .. },
            ] => out.push((*x, *y)),
            _ => return None,
        }
    }
    Some(out)
}

pub(crate) fn loop_field(points: &[(f64, f64)]) -> InstanceField {
    InstanceField::Vector(
        points
            .iter()
            .map(|&(x, y)| {
                InstanceField::Vector(vec![
                    InstanceField::Float { value: x, size: 8 },
                    InstanceField::Float { value: y, size: 8 },
                ])
            })
            .collect(),
    )
}

/// Group sketch-line records by the element they name and recover one
/// [`PlanProfile`] per element that closes.
///
/// Records that carry no [`PartitionElementRecord::owner_reference`]
/// are dropped. A single sketch line can be framed in more than one
/// partition stream — on `2024_Core_Interior.rvt` 3070 distinct
/// sketch-line ids are framed 3688 times (RE-25) and every duplicate agrees
/// on both the box and the owner — so records are de-duplicated by
/// ElementId, keeping the first by [`PartitionElementRecord::frame_order`]
/// (partition number, then offset).
///
/// Elements whose sketch does not close under
/// [`plan_profile_from_segments`] are absent from the result: there
/// is no partial or best-effort profile.
pub fn plan_profiles_from_sketch_line_records(
    records: &[PartitionElementRecord],
) -> BTreeMap<u32, PlanProfile> {
    let mut by_owner: BTreeMap<u32, BTreeMap<u32, PartitionElementRecord>> = BTreeMap::new();
    for record in records {
        let Some(owner) = record.owner_reference else {
            continue;
        };
        let segments = by_owner.entry(owner).or_default();
        let keep = match segments.get(&record.element_id) {
            None => true,
            Some(existing) => record.frame_order() < existing.frame_order(),
        };
        if keep {
            segments.insert(record.element_id, record.clone());
        }
    }
    let mut out = BTreeMap::new();
    for (owner, segments) in by_owner {
        let ids: Vec<u32> = segments.keys().copied().collect();
        let boxes: Vec<[f64; 4]> = segments
            .values()
            .map(|r| {
                [
                    r.bbox_feet[0],
                    r.bbox_feet[1],
                    r.bbox_feet[3],
                    r.bbox_feet[4],
                ]
            })
            .collect();
        if let Some(mut profile) = plan_profile_from_segments(&boxes) {
            let lines: Vec<(u32, (f64, f64), bool)> = ids
                .iter()
                .zip(&boxes)
                .map(|(id, b)| (*id, ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0), true))
                .collect();
            tag_voids(&mut profile, &lines, &StoredEnds::new());
            profile.first_drawn_piece = first_drawn_piece(&profile, &lines);
            profile.segment_ids = ids;
            out.insert(owner, profile);
        }
    }
    out
}

/// How far a sketch line's point may lie from a loop's edge and still be on
/// it (RE-151), feet.
pub const ON_LOOP_EPS_FEET: f64 = 1e-4;

/// The start and end in plan, feet, that a sketch line is stored with, by the
/// line's ElementId: the direction it runs in (RE-355).
pub type StoredEnds = BTreeMap<u32, ((f64, f64), (f64, f64))>;

/// How far a line's stored end may lie from the vertex of its loop it is read
/// against, feet (RE-355).
pub const STORED_END_EPS_FEET: f64 = 5e-3;

/// Tag each void of `profile` with the ElementId of the sketch line its loop
/// starts at (RE-151, RE-339, RE-355), `lines` each sketch line's ElementId, a
/// point of it on the edge it makes (a straight line's box centre, its
/// midpoint, or the midpoint of the first chord a curve is drawn with) and
/// whether it is straight, and `stored` the ends of the lines whose stored
/// direction is known. A line is on a loop where that point lies on one of the
/// loop's edges. The tag is `first_line_tag`'s where it reads the direction
/// of the loop's first line, and `void_tag`'s elsewhere. A void with no line
/// on it is left untagged.
pub fn tag_voids(
    profile: &mut PlanProfile,
    lines: &[(u32, (f64, f64), bool)],
    stored: &StoredEnds,
) {
    let voids = std::iter::once(&profile.inner_xy)
        .chain(profile.pieces.iter().map(|piece| &piece.inner_xy))
        .enumerate()
        .flat_map(|(piece, inner)| inner.iter().map(move |ring| (piece, ring)));
    let mut tagged = Vec::new();
    for (piece, ring) in voids {
        let read = first_line_tag(ring, lines, stored);
        if let Some(tag) = read.or_else(|| void_tag(ring, lines)) {
            let mut outline_xy = ring.clone();
            outline_xy.reverse();
            tagged.push(VoidOpening {
                piece,
                tag,
                outline_xy,
                tag_line_feet: read.and_then(|tag| line_length(ring, lines, tag)),
            });
        }
    }
    profile.void_openings = tagged;
}

/// The length, feet, of the edge of `ring` that the line `tag` makes.
fn line_length(ring: &[(f64, f64)], lines: &[(u32, (f64, f64), bool)], tag: u32) -> Option<f64> {
    lines
        .iter()
        .filter(|(id, _, _)| *id == tag)
        .find_map(|(_, point, _)| edge_of(ring, *point))
        .and_then(|edge| {
            let (from, to) = (ring.get(edge)?, ring.get((edge + 1) % ring.len())?);
            Some((from.0 - to.0).hypot(from.1 - to.1))
        })
}

/// The lowest ElementId on each void's loop of `profile`: the line whose stored
/// direction `first_line_tag` reads (RE-355). `lines` are as for
/// [`tag_voids`].
pub fn void_first_lines(profile: &PlanProfile, lines: &[(u32, (f64, f64), bool)]) -> Vec<u32> {
    std::iter::once(&profile.inner_xy)
        .chain(profile.pieces.iter().map(|piece| &piece.inner_xy))
        .flat_map(|inner| inner.iter())
        .filter_map(|ring| {
            lines
                .iter()
                .filter(|(_, point, _)| edge_of(ring, *point).is_some())
                .map(|(id, _, _)| *id)
                .min()
        })
        .collect()
}

/// The ElementId Revit's export tags a void with where the direction its first
/// line is stored in is read (RE-355): take the line with the lowest ElementId,
/// the first drawn, and walk the loop counter-clockwise. A first line stored
/// running against that walk is the tag; one stored running along it makes the
/// tag the line after it on the walk. That is Revit's tag on 133 of 133 voids of
/// the BIM4LCA office as built and at building permit and Core Interior.
///
/// `None`, so that [`void_tag`] decides, unless every edge of the loop has
/// exactly one line and all are straight (three or more of them), `stored` has
/// the first line's ends, and they lie at the two vertices of that line's edge,
/// in one order or the other, to within [`STORED_END_EPS_FEET`], the other order
/// further than that.
fn first_line_tag(
    ring: &[(f64, f64)],
    lines: &[(u32, (f64, f64), bool)],
    stored: &StoredEnds,
) -> Option<u32> {
    let mut on: Vec<(u32, usize, bool)> = lines
        .iter()
        .filter_map(|(id, point, straight)| {
            edge_of(ring, *point).map(|edge| (*id, edge, *straight))
        })
        .collect();
    on.sort_unstable();
    let edges = ring.len();
    if edges < 3 || on.len() != edges || on.iter().any(|&(_, _, straight)| !straight) {
        return None;
    }
    let mut taken = vec![false; edges];
    for &(_, edge, _) in &on {
        if std::mem::replace(taken.get_mut(edge)?, true) {
            return None;
        }
    }
    let &(first, edge, _) = on.first()?;
    let (start, end) = *stored.get(&first)?;
    let from = *ring.get(edge)?;
    let to = *ring.get((edge + 1) % edges)?;
    let gap = |p: (f64, f64), q: (f64, f64)| (p.0 - q.0).hypot(p.1 - q.1);
    let along_ring = gap(start, from).max(gap(end, to));
    let against_ring = gap(start, to).max(gap(end, from));
    let ring_order = if along_ring <= STORED_END_EPS_FEET && against_ring > STORED_END_EPS_FEET {
        true
    } else if against_ring <= STORED_END_EPS_FEET && along_ring > STORED_END_EPS_FEET {
        false
    } else {
        return None;
    };
    let counter_clockwise = signed_area(ring) > 0.0;
    if ring_order != counter_clockwise {
        return Some(first);
    }
    let next = if counter_clockwise {
        (edge + 1) % edges
    } else {
        (edge + edges - 1) % edges
    };
    on.iter()
        .find(|&&(_, on_edge, _)| on_edge == next)
        .map(|&(id, _, _)| id)
}

/// The ElementId Revit's export tags a void with (RE-151, RE-339): the lowest
/// of the lines on it, unless they run clockwise round it in ElementId order,
/// when it is the highest. Sketch lines are indexed in the order they were
/// drawn, which on every sketch measured is the order of their ElementIds,
/// and eight voids of one exporter show a clockwise loop starting at the line
/// drawn last. The direction is read only where there are at least three
/// lines, all straight, each on an edge of its own, and every step from one
/// line to the next in ElementId order, the closing step from the last to the
/// first included, is exactly the next edge round the loop or exactly the
/// previous one; anywhere else nothing says it is clockwise and the tag is
/// the lowest, as it is on all 62 voids of Core Interior.
fn void_tag(ring: &[(f64, f64)], lines: &[(u32, (f64, f64), bool)]) -> Option<u32> {
    let mut on: Vec<(u32, usize, bool)> = lines
        .iter()
        .filter_map(|(id, point, straight)| {
            edge_of(ring, *point).map(|edge| (*id, edge, *straight))
        })
        .collect();
    on.sort_unstable();
    let first = on.first()?.0;
    let last = on.last()?.0;
    let edges = ring.len();
    if on.len() < 3 || edges < 3 || on.iter().any(|&(_, _, straight)| !straight) {
        return Some(first);
    }
    let mut forward = true;
    let mut backward = true;
    for (at, &(_, edge, _)) in on.iter().enumerate() {
        let next = on[(at + 1) % on.len()].1;
        let step = (next + edges - edge) % edges;
        forward &= step == 1;
        backward &= step == edges - 1;
    }
    if forward == backward {
        return Some(first);
    }
    let ring_counter_clockwise = signed_area(ring) > 0.0;
    Some(if ring_counter_clockwise == forward {
        first
    } else {
        last
    })
}

/// [`PlanProfile::first_drawn_piece`]: the one outer loop of a profile in
/// pieces that the two lowest-ElementId lines of `lines` (each its id and a
/// point on its edge) both lie on.
fn first_drawn_piece(profile: &PlanProfile, lines: &[(u32, (f64, f64), bool)]) -> Option<usize> {
    if profile.pieces.is_empty() {
        return None;
    }
    let outers: Vec<&Vec<(f64, f64)>> = std::iter::once(&profile.outer_xy)
        .chain(profile.pieces.iter().map(|piece| &piece.outer_xy))
        .collect();
    let mut sorted: Vec<&(u32, (f64, f64), bool)> = lines.iter().collect();
    sorted.sort_by_key(|(id, _, _)| *id);
    let piece_of = |point: (f64, f64)| {
        let mut on = outers
            .iter()
            .enumerate()
            .filter(|(_, ring)| edge_of(ring, point).is_some())
            .map(|(index, _)| index);
        match (on.next(), on.next()) {
            (Some(index), None) => Some(index),
            _ => None,
        }
    };
    let first = piece_of(sorted.first()?.1)?;
    let second = piece_of(sorted.get(1)?.1)?;
    (first == second).then_some(first)
}

/// The first edge of the closed loop `ring` that `point` lies on, to within
/// [`ON_LOOP_EPS_FEET`].
fn edge_of(ring: &[(f64, f64)], point: (f64, f64)) -> Option<usize> {
    (0..ring.len()).find(|&index| {
        let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx * dx + dy * dy;
        if length == 0.0 {
            return false;
        }
        let t = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / length).clamp(0.0, 1.0);
        let (x, y) = (a.0 + t * dx, a.1 + t * dy);
        (point.0 - x).hypot(point.1 - y) <= ON_LOOP_EPS_FEET
    })
}

/// Recover one plan profile from a set of segment plan bounding boxes
/// `[min_x, min_y, max_x, max_y]`, or `None` when the set does not
/// close unambiguously.
pub fn plan_profile_from_segments(segments: &[[f64; 4]]) -> Option<PlanProfile> {
    profile_from_loops(solve_loops(segments)?)
}

/// Recover one plan profile from segments whose ends are known exactly,
/// `[x0, y0, x1, y1]` (RE-50: the ends a sketch line's own data carries).
/// Every end must be shared by exactly two segments, so the segments close
/// into loops with no choice left; otherwise `None`.
pub fn plan_profile_from_lines(lines: &[[f64; 4]]) -> Option<PlanProfile> {
    if lines.len() < 3 {
        return None;
    }
    let mut vertices = Vertices::default();
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(lines.len());
    for &[x0, y0, x1, y1] in lines {
        if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) {
            return None;
        }
        let (a, b) = (vertices.intern((x0, y0))?, vertices.intern((x1, y1))?);
        if a == b {
            return None;
        }
        vertices.degree[a] += 1;
        vertices.degree[b] += 1;
        edges.push((a, b));
    }
    if vertices.degree.iter().any(|&d| d != 2) {
        return None;
    }
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); vertices.points.len()];
    for (index, &(a, b)) in edges.iter().enumerate() {
        at[a].push(index);
        at[b].push(index);
    }
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for first in 0..edges.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let (start, mut current) = edges[first];
        let mut ring = vec![vertices.points[start]];
        while current != start {
            ring.push(vertices.points[current]);
            let next = at[current].iter().copied().find(|&e| !used[e])?;
            used[next] = true;
            let (a, b) = edges[next];
            current = if a == current { b } else { a };
        }
        loops.push(ring);
    }
    profile_from_loops(loops)
}

/// Order loops into pieces and voids: each loop's depth is how many larger
/// loops contain it.
fn profile_from_loops(loops: Vec<Vec<(f64, f64)>>) -> Option<PlanProfile> {
    let mut merged: Vec<Vec<(f64, f64)>> = Vec::with_capacity(loops.len());
    for one in loops {
        let simplified = merge_collinear(&one);
        if simplified.len() < 3 {
            return None;
        }
        merged.push(simplified);
    }
    merged.sort_by(|a, b| {
        signed_area(b)
            .abs()
            .partial_cmp(&signed_area(a).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    // Each loop's depth is how many larger loops contain it. An even depth
    // starts a piece; an odd depth is a void of the loop it sits in. A loop
    // that is partly inside another is not a region at all.
    let mut container: Vec<Option<usize>> = Vec::with_capacity(merged.len());
    let mut depth: Vec<usize> = Vec::with_capacity(merged.len());
    for (index, one) in merged.iter().enumerate() {
        let mut parent = None;
        for (earlier, candidate) in merged[..index].iter().enumerate() {
            let within = one.iter().filter(|p| inside(candidate, **p)).count();
            if within == one.len() {
                parent = Some(earlier);
            } else if within > 0 {
                return None;
            }
        }
        depth.push(parent.map_or(0, |p| depth[p] + 1));
        container.push(parent);
    }
    let mut pieces: Vec<PlanPiece> = Vec::new();
    let mut piece_of: Vec<Option<usize>> = vec![None; merged.len()];
    for (index, one) in merged.iter().enumerate() {
        let mut ring = one.clone();
        if depth[index].is_multiple_of(2) {
            if signed_area(&ring) < 0.0 {
                ring.reverse();
            }
            piece_of[index] = Some(pieces.len());
            pieces.push(PlanPiece {
                outer_xy: ring,
                inner_xy: Vec::new(),
            });
        } else {
            if signed_area(&ring) > 0.0 {
                ring.reverse();
            }
            let piece = container[index].and_then(|c| piece_of[c])?;
            pieces[piece].inner_xy.push(ring);
        }
    }
    let mut pieces = pieces.into_iter();
    let first = pieces.next()?;
    Some(PlanProfile {
        outer_xy: first.outer_xy,
        inner_xy: first.inner_xy,
        segment_ids: Vec::new(),
        pieces: pieces.collect(),
        void_openings: Vec::new(),
        first_drawn_piece: None,
    })
}

/// The comparisons one owner's loop solve may make: its vertex lookups, its
/// edge checks and the vertex pairs each diagonal line is tried against. A
/// slab's sketch has tens of lines (Core Interior's plates own 57, RE-95),
/// a few million comparisons at most; a crafted owner of thousands of
/// diagonal lines took Θ(n⁴) and more (#1833). Past it the owner has no
/// plan profile and keeps its record's box.
const SOLVE_WORK_BUDGET: usize = 100_000_000;

/// Vertex registry with tolerance matching, and the work the solve has done.
#[derive(Default)]
struct Vertices {
    points: Vec<(f64, f64)>,
    degree: Vec<usize>,
    work: std::cell::Cell<usize>,
}

impl Vertices {
    fn intern(&mut self, point: (f64, f64)) -> Option<usize> {
        self.charge(self.points.len())?;
        for (index, held) in self.points.iter().enumerate() {
            if same(*held, point) {
                return Some(index);
            }
        }
        self.points.push(point);
        self.degree.push(0);
        Some(self.points.len() - 1)
    }

    /// Count `units` against [`SOLVE_WORK_BUDGET`] before they are spent.
    fn charge(&self, units: usize) -> Option<()> {
        let before = self.work.get();
        let work = before.saturating_add(units);
        self.work.set(work);
        if work > SOLVE_WORK_BUDGET && before <= SOLVE_WORK_BUDGET {
            crate::budget::stopped("sketch_loop_solve");
        }
        (work <= SOLVE_WORK_BUDGET).then_some(())
    }

    fn spent(&self) -> bool {
        self.work.get() > SOLVE_WORK_BUDGET
    }
}

fn same(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= VERTEX_EPS_FEET && (a.1 - b.1).abs() <= VERTEX_EPS_FEET
}

fn solve_loops(segments: &[[f64; 4]]) -> Option<Vec<Vec<(f64, f64)>>> {
    if segments.len() < 3 {
        return None;
    }
    let mut vertices = Vertices::default();
    let mut edges: Vec<(usize, usize)> = Vec::with_capacity(segments.len());
    let mut pending: Vec<[f64; 4]> = Vec::new();
    for span in segments {
        let [x0, y0, x1, y1] = *span;
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return None;
        }
        let flat_x = (x1 - x0).abs() <= VERTEX_EPS_FEET;
        let flat_y = (y1 - y0).abs() <= VERTEX_EPS_FEET;
        if flat_x && flat_y {
            // A segment with no extent at all is not a boundary line.
            return None;
        } else if flat_x {
            push_edge(&mut vertices, &mut edges, (x0, y0), (x0, y1))?;
        } else if flat_y {
            push_edge(&mut vertices, &mut edges, (x0, y0), (x1, y0))?;
        } else {
            pending.push(*span);
        }
    }
    while !pending.is_empty() {
        let mut placed = None;
        for (index, span) in pending.iter().enumerate() {
            if let Some(pair) = sole_candidate(&vertices, &edges, span) {
                placed = Some((index, pair));
                break;
            }
            if vertices.spent() {
                return None;
            }
        }
        let (index, (a, b)) = placed?;
        pending.remove(index);
        push_edge(&mut vertices, &mut edges, a, b)?;
    }
    if vertices.degree.iter().any(|d| *d != 2) {
        return None;
    }
    trace_loops(&vertices, &edges)
}

fn push_edge(
    vertices: &mut Vertices,
    edges: &mut Vec<(usize, usize)>,
    a: (f64, f64),
    b: (f64, f64),
) -> Option<()> {
    let ia = vertices.intern(a)?;
    let ib = vertices.intern(b)?;
    if ia == ib {
        return None;
    }
    vertices.charge(edges.len())?;
    if edges
        .iter()
        .any(|(p, q)| (*p == ia && *q == ib) || (*p == ib && *q == ia))
    {
        return None;
    }
    vertices.degree[ia] += 1;
    vertices.degree[ib] += 1;
    if vertices.degree[ia] > 2 || vertices.degree[ib] > 2 {
        return None;
    }
    edges.push((ia, ib));
    Some(())
}

/// The one open vertex pair that fits `span`, or `None` when there is
/// no such pair or more than one.
fn sole_candidate(
    vertices: &Vertices,
    edges: &[(usize, usize)],
    span: &[f64; 4],
) -> Option<((f64, f64), (f64, f64))> {
    let [x0, y0, x1, y1] = *span;
    vertices.charge(vertices.points.len())?;
    let open: Vec<usize> = (0..vertices.points.len())
        .filter(|index| {
            let (x, y) = vertices.points[*index];
            vertices.degree[*index] < 2
                && x >= x0 - VERTEX_EPS_FEET
                && x <= x1 + VERTEX_EPS_FEET
                && y >= y0 - VERTEX_EPS_FEET
                && y <= y1 + VERTEX_EPS_FEET
        })
        .collect();
    let mut corner: Vec<((f64, f64), (f64, f64))> = Vec::new();
    let mut spanning: Vec<((f64, f64), (f64, f64))> = Vec::new();
    for (slot, ia) in open.iter().enumerate() {
        for ib in open.iter().skip(slot + 1) {
            vertices.charge(edges.len())?;
            if edges
                .iter()
                .any(|(p, q)| (p == ia && q == ib) || (p == ib && q == ia))
            {
                continue;
            }
            let a = vertices.points[*ia];
            let b = vertices.points[*ib];
            let fills_x = near(a.0.min(b.0), x0) && near(a.0.max(b.0), x1);
            let fills_y = near(a.1.min(b.1), y0) && near(a.1.max(b.1), y1);
            if fills_x && fills_y {
                corner.push((a, b));
            } else if (fills_x && near(a.1, b.1)) || (fills_y && near(a.0, b.0)) {
                // A straight sub-line that spans the box along one
                // axis and is degenerate across it — the shape of a
                // segment whose recorded box is looser than the line.
                spanning.push((a, b));
            }
        }
    }
    let tier = if corner.is_empty() { spanning } else { corner };
    if tier.len() == 1 {
        return tier.into_iter().next();
    }
    None
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= VERTEX_EPS_FEET
}

fn trace_loops(vertices: &Vertices, edges: &[(usize, usize)]) -> Option<Vec<Vec<(f64, f64)>>> {
    let mut adjacency: Vec<Vec<(usize, usize)>> = vec![Vec::new(); vertices.points.len()];
    for (index, (a, b)) in edges.iter().enumerate() {
        adjacency[*a].push((index, *b));
        adjacency[*b].push((index, *a));
    }
    let mut used = vec![false; edges.len()];
    let mut loops = Vec::new();
    for start in 0..vertices.points.len() {
        if adjacency[start].iter().all(|(index, _)| used[*index]) {
            continue;
        }
        let mut order = vec![start];
        let mut current = start;
        let mut last: Option<usize> = None;
        loop {
            let step = adjacency[current]
                .iter()
                .find(|(index, _)| !used[*index] && Some(*index) != last)
                .copied();
            let Some((index, next)) = step else {
                break;
            };
            used[index] = true;
            last = Some(index);
            current = next;
            if current == start {
                break;
            }
            order.push(current);
        }
        if order.len() < 3 || current != start {
            return None;
        }
        loops.push(order.into_iter().map(|i| vertices.points[i]).collect());
    }
    if used.iter().any(|done| !done) {
        return None;
    }
    Some(loops)
}

fn merge_collinear(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let count = points.len();
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let previous = points[(index + count - 1) % count];
        let current = points[index];
        let next = points[(index + 1) % count];
        let first = (current.0 - previous.0, current.1 - previous.1);
        let second = (next.0 - current.0, next.1 - current.1);
        let cross = first.0 * second.1 - first.1 * second.0;
        let scale = first.0.hypot(first.1) * second.0.hypot(second.1);
        if scale > 0.0 && (cross / scale).abs() < COLLINEAR_EPS {
            continue;
        }
        out.push(current);
    }
    out
}

/// Whether `point` lies inside the closed loop `polygon` (even-odd rule).
pub fn inside(polygon: &[(f64, f64)], point: (f64, f64)) -> bool {
    let mut within = false;
    let mut previous = match polygon.last() {
        Some(last) => *last,
        None => return false,
    };
    for &current in polygon {
        let (x0, y0) = previous;
        let (x1, y1) = current;
        if (y1 > point.1) != (y0 > point.1) {
            let crossing = x1 + (point.1 - y1) * (x0 - x1) / (y0 - y1);
            if point.0 < crossing {
                within = !within;
            }
        }
        previous = current;
    }
    within
}

fn signed_area(points: &[(f64, f64)]) -> f64 {
    let count = points.len();
    let mut total = 0.0;
    for index in 0..count {
        let (x0, y0) = points[index];
        let (x1, y1) = points[(index + 1) % count];
        total += x0 * y1 - x1 * y0;
    }
    total / 2.0
}

/// Offset of the sketched element's `u64` ElementId in a Sketch element's
/// data, from the start of its element-data header (RE-97).
pub const SKETCH_OWNER_OFFSET: usize = 77;
/// How far into a Sketch element's data its curve list is looked for.
pub const SKETCH_DATA_WINDOW: usize = 0x4000;
/// Most curves a sketch's list is read with.
pub const SKETCH_MAX_CURVES: usize = 4096;
/// Fewest curves a sketch's list is read with: a lone id after a count of 1
/// or 2 is too easily met by chance.
pub const SKETCH_MIN_CURVES: usize = 3;

/// One copy of a Sketch's curve list ([`scan_sketch_curve_lists`]): the
/// Sketch's own ElementId, the partition that holds the copy, and the
/// curves it lists.
pub type SketchListCopy = (u32, u32, Vec<u32>);

/// Every copy of every Sketch's curve list in the file, by the element it
/// sketches, in partition order: what [`scan_sketch_curve_lists`] chooses
/// from. Empty for a release that layout is not measured on.
pub fn sketch_curve_list_copies(
    rf: &mut crate::RevitFile,
    revit_version: u32,
    sketch_lines: &std::collections::BTreeSet<u32>,
) -> BTreeMap<u32, Vec<SketchListCopy>> {
    sketch_list_copies_at(rf, revit_version, sketch_lines, false).0
}

/// Where each copy in [`sketch_curve_list_copies`] starts, in the same order:
/// the offset of its element-data header in the partition inflated (#1368).
type ListOffsets = BTreeMap<u32, Vec<usize>>;

/// [`sketch_curve_list_copies`], also giving where each copy starts when
/// `with_offsets` asks, which only the value sources use.
fn sketch_list_copies_at(
    rf: &mut crate::RevitFile,
    revit_version: u32,
    sketch_lines: &std::collections::BTreeSet<u32>,
    with_offsets: bool,
) -> (BTreeMap<u32, Vec<SketchListCopy>>, ListOffsets) {
    let mut found: BTreeMap<u32, Vec<SketchListCopy>> = BTreeMap::new();
    let mut offsets = ListOffsets::new();
    if !matches!(revit_version, 2024..=2027) || sketch_lines.is_empty() {
        return (found, offsets);
    }
    let Some(header) = crate::partition_names::element_data_header(revit_version) else {
        return (found, offsets);
    };
    for stream in rf.partition_stream_names() {
        let Some(partition) = stream
            .strip_prefix("Partitions/")
            .and_then(|n| n.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        let Ok(hits) = rf.header_hits(&stream, &header) else {
            continue;
        };
        for (index, &hit) in hits.iter().enumerate() {
            let end = hits
                .get(index + 1)
                .copied()
                .unwrap_or(buf.len())
                .min(hit.saturating_add(SKETCH_DATA_WINDOW));
            let Some(data) = buf.get(hit..end) else {
                continue;
            };
            let Some((sketch, owner, curves)) = sketch_curve_list(data, header.len(), sketch_lines)
            else {
                continue;
            };
            found
                .entry(owner)
                .or_default()
                .push((sketch, partition, curves));
            if with_offsets {
                offsets.entry(owner).or_default().push(hit);
            }
        }
    }
    (found, offsets)
}

/// The sketch lines of each sketched element, from its Sketch element's
/// data (RE-97): the sketched element's ElementId at
/// [`SKETCH_OWNER_OFFSET`], and a counted list `u32 n · n × (u64 ElementId ·
/// u32 index)` of at least [`SKETCH_MIN_CURVES`] whose indices rise (a
/// sketch edited to drop curves leaves gaps) and whose ids are all in
/// `sketch_lines`. A sketch line's own owner reference names another element
/// where the sketch was edited, so the list is the sketch's membership.
/// Where the Sketch's copies in different partitions disagree, the copy
/// taken is its current partition's (RE-216, #824: a sketch edited after
/// its first save keeps its older list in an older partition). An element
/// whose current copy cannot be told, or a line two sketches list, is
/// dropped.
/// Empty for a release this layout is not measured on: Revit 2024, and 2025
/// (RE-199, the edited roof sketches of #356's `R2025_Models.zip`). On 2026
/// and 2027 the same reader is used so that a sketch edited after its first
/// save is told from its lines, as on 2024 and 2025 (RE-341): the list is
/// taken only where it validates (RE-97), and no 2026 or 2027 sketch is
/// measured against a Revit export.
pub fn scan_sketch_curve_lists(
    rf: &mut crate::RevitFile,
    revit_version: u32,
    sketch_lines: &std::collections::BTreeSet<u32>,
) -> BTreeMap<u32, Vec<u32>> {
    use std::collections::BTreeSet;
    let recording = rf.recording_value_sources();
    let (found, offsets) = sketch_list_copies_at(rf, revit_version, sketch_lines, recording);
    let mut holders: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (sketch, partition, _) in found.values().flatten() {
        holders.entry(*sketch).or_default().insert(*partition);
    }
    let sketch_of = |copies: &[SketchListCopy]| {
        let first = copies.first()?.0;
        copies
            .iter()
            .all(|(sketch, _, _)| *sketch == first)
            .then_some(first)
    };
    let disagreeing: BTreeMap<u32, BTreeSet<u32>> = found
        .values()
        .filter(|copies| copies.iter().any(|(_, _, curves)| *curves != copies[0].2))
        .filter_map(|copies| {
            let sketch = sketch_of(copies.as_slice())?;
            Some((sketch, holders.get(&sketch)?.clone()))
        })
        .collect();
    let current = if disagreeing.is_empty() {
        BTreeMap::new()
    } else {
        crate::native_document::current_partitions(rf, &disagreeing)
    };
    // The copy taken for each owner, noted under the owner (#1368).
    let mut noted: Vec<(u32, ValueSource)> = Vec::new();
    let lists: BTreeMap<u32, Vec<u32>> = found
        .into_iter()
        .filter_map(|(owner, copies)| {
            let offset_of =
                |index: usize| offsets.get(&owner).and_then(|at| at.get(index)).copied();
            let holding = |sketch: Option<u32>| {
                sketch
                    .and_then(|sketch| holders.get(&sketch))
                    .map_or(0, BTreeSet::len)
            };
            if copies.iter().all(|(_, _, curves)| *curves == copies[0].2) {
                if recording {
                    let partitions: BTreeSet<u32> =
                        copies.iter().map(|(_, partition, _)| *partition).collect();
                    let source = ValueSource::in_partition(
                        "sketch_list",
                        CopyRule::Agreeing,
                        holding(sketch_of(copies.as_slice())),
                        copies[0].1,
                        offset_of(0),
                    )
                    .with_partitions(partitions.into_iter().collect());
                    noted.push((owner, source));
                }
                return copies
                    .into_iter()
                    .next()
                    .map(|(_, _, curves)| (owner, curves));
            }
            let sketch = sketch_of(copies.as_slice());
            let partition = *current.get(&sketch?)?;
            let mut in_current = copies
                .into_iter()
                .enumerate()
                .filter(|(_, (_, held, _))| *held == partition)
                .map(|(index, (_, _, curves))| (index, curves));
            let (index, pick) = in_current.next()?;
            if !in_current.all(|(_, curves)| curves == pick) {
                return None;
            }
            if recording {
                let source = ValueSource::in_partition(
                    "sketch_list",
                    CopyRule::Current,
                    holding(sketch),
                    partition,
                    offset_of(index),
                );
                noted.push((owner, source));
            }
            Some((owner, pick))
        })
        .collect();
    let mut listed: BTreeMap<u32, usize> = BTreeMap::new();
    for curves in lists.values() {
        for id in curves {
            *listed.entry(*id).or_default() += 1;
        }
    }
    let kept: BTreeMap<u32, Vec<u32>> = lists
        .into_iter()
        .filter(|(_, curves)| curves.iter().all(|id| listed[id] == 1))
        .collect();
    // Only a list that was used is a source (#1368).
    for (owner, source) in noted {
        if kept.contains_key(&owner) {
            rf.note_value_source(owner, source);
        }
    }
    kept
}

/// The Sketch's own ElementId, the sketched element and the curve list in
/// one element's data, `data` starting at its element-data header of
/// `header_len` bytes.
fn sketch_curve_list(
    data: &[u8],
    header_len: usize,
    sketch_lines: &std::collections::BTreeSet<u32>,
) -> Option<(u32, u32, Vec<u32>)> {
    let u64_at = |at: usize| le_bytes::u64_at(data, at);
    let u32_at = |at: usize| le_bytes::u32_at(data, at);
    let own = u32::try_from(u64_at(header_len)?).ok()?;
    let owner = u32::try_from(u64_at(SKETCH_OWNER_OFFSET)?).ok()?;
    if owner == own || sketch_lines.contains(&owner) {
        return None;
    }
    (header_len + 8..data.len()).find_map(|at| {
        let count = usize::try_from(u32_at(at)?).ok()?;
        if !(SKETCH_MIN_CURVES..=SKETCH_MAX_CURVES).contains(&count) {
            return None;
        }
        let mut last: Option<u32> = None;
        let curves: Option<Vec<u32>> = (0..count)
            .map(|index| {
                let entry = at + 4 + 12 * index;
                let id = u32::try_from(u64_at(entry)?).ok()?;
                let key = u32_at(entry + 8)?;
                if last.is_some_and(|last| key <= last) || !sketch_lines.contains(&id) {
                    return None;
                }
                last = Some(key);
                Some(id)
            })
            .collect();
        Some((own, owner, curves?))
    })
}

/// Whether an edge of loop `a` touches or crosses an edge of loop `b`.
fn edges_meet(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    let edges = |points: &[(f64, f64)]| -> Vec<((f64, f64), (f64, f64))> {
        (0..points.len())
            .map(|index| (points[index], points[(index + 1) % points.len()]))
            .collect()
    };
    let cross = |o: (f64, f64), p: (f64, f64), q: (f64, f64)| {
        (p.0 - o.0) * (q.1 - o.1) - (p.1 - o.1) * (q.0 - o.0)
    };
    let (edges_a, edges_b) = (edges(a), edges(b));
    edges_a.iter().any(|&(p, q)| {
        edges_b.iter().any(|&(r, t)| {
            cross(p, q, r) * cross(p, q, t) <= 0.0 && cross(r, t, p) * cross(r, t, q) <= 0.0
        })
    })
}

/// Whether the loop `inner` lies strictly inside the loop `outer`: every
/// vertex of `inner` inside `outer`, no vertex of `outer` inside `inner`,
/// and no edge of one touching an edge of the other (RE-99).
pub fn loop_within(outer: &[(f64, f64)], inner: &[(f64, f64)]) -> bool {
    outer.len() >= 3
        && inner.len() >= 3
        && inner.iter().all(|&point| inside(outer, point))
        && !outer.iter().any(|&point| inside(inner, point))
        && !edges_meet(outer, inner)
}

/// Whether loops `a` and `b` are apart: neither has a vertex inside the
/// other and no edges touch (RE-99).
pub fn loops_disjoint(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
    !a.iter().any(|&point| inside(b, point))
        && !b.iter().any(|&point| inside(a, point))
        && !edges_meet(a, b)
}

/// Add `voids` to the plan profile `fields` record (RE-99), clockwise, with
/// every void kept largest first. `false`, changing nothing, where the fields
/// hold no profile.
pub fn add_voids_to_fields(
    fields: &mut [(String, InstanceField)],
    voids: &[Vec<(f64, f64)>],
) -> bool {
    let Some(profile) = plan_profile_from_fields(fields) else {
        return false;
    };
    let mut inner = profile.inner_xy;
    for void in voids {
        let mut ring = void.clone();
        if signed_area(&ring) > 0.0 {
            ring.reverse();
        }
        inner.push(ring);
    }
    inner.sort_by(|a, b| signed_area(b).abs().total_cmp(&signed_area(a).abs()));
    let Some((_, field)) = fields
        .iter_mut()
        .find(|(name, _)| name == PLAN_PROFILE_INNER_FIELD)
    else {
        return false;
    };
    *field = InstanceField::Vector(inner.iter().map(|ring| loop_field(ring)).collect());
    true
}

#[cfg(test)]
mod void_tag_tests {
    use super::void_tag;

    fn counter_clockwise_square() -> Vec<(f64, f64)> {
        vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]
    }

    fn clockwise_square() -> Vec<(f64, f64)> {
        vec![(0.0, 0.0), (0.0, 4.0), (4.0, 4.0), (4.0, 0.0)]
    }

    /// The midpoint of an edge of `ring`.
    fn middle(ring: &[(f64, f64)], edge: usize) -> (f64, f64) {
        let (a, b) = (ring[edge], ring[(edge + 1) % ring.len()]);
        ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)
    }

    /// Straight lines with the ElementIds 10, 11, ... on the edges named.
    fn lines_on(ring: &[(f64, f64)], edges: &[usize]) -> Vec<(u32, (f64, f64), bool)> {
        edges
            .iter()
            .zip(10u32..)
            .map(|(&edge, id)| (id, middle(ring, edge), true))
            .collect()
    }

    // Two lines say nothing of the direction round the loop.
    #[test]
    fn two_lines_keep_the_lowest() {
        let ring = counter_clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[3, 2])), Some(10));
    }

    // A curve makes the steps between lines unreadable.
    #[test]
    fn a_curved_loop_keeps_the_lowest() {
        let ring = counter_clockwise_square();
        let mut lines = lines_on(&ring, &[3, 2, 1, 0]);
        lines[2].2 = false;
        assert_eq!(void_tag(&ring, &lines), Some(10));
    }

    // Three lines on three edges of four: the steps are one on, one on, and
    // then two on to close.
    #[test]
    fn a_closing_step_that_disagrees_keeps_the_lowest() {
        let ring = counter_clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[0, 1, 2])), Some(10));
    }

    // Two lines on one edge are not each on an edge of their own.
    #[test]
    fn lines_sharing_an_edge_keep_the_lowest() {
        let ring = counter_clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[0, 0, 1])), Some(10));
    }

    // A step of two edges is neither the next nor the previous.
    #[test]
    fn a_step_over_an_edge_keeps_the_lowest() {
        let ring = counter_clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[0, 2, 1, 3])), Some(10));
    }

    #[test]
    fn counter_clockwise_lines_take_the_lowest() {
        let ring = counter_clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[0, 1, 2, 3])), Some(10));
        let ring = clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[3, 2, 1, 0])), Some(10));
    }

    #[test]
    fn clockwise_lines_take_the_highest() {
        let ring = counter_clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[3, 2, 1, 0])), Some(13));
        let ring = clockwise_square();
        assert_eq!(void_tag(&ring, &lines_on(&ring, &[0, 1, 2, 3])), Some(13));
    }
}

#[cfg(test)]
mod first_line_tag_tests {
    use super::{StoredEnds, first_line_tag};

    /// Lines 10 to 13 on the edges 3, 2, 1, 0 of the square below, in the
    /// order they are listed, each at its edge's midpoint.
    fn lines() -> Vec<(u32, (f64, f64), bool)> {
        vec![
            (10, (0.0, 2.0), true),
            (11, (2.0, 4.0), true),
            (12, (4.0, 2.0), true),
            (13, (2.0, 0.0), true),
        ]
    }

    fn counter_clockwise_square() -> Vec<(f64, f64)> {
        vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]
    }

    fn stored(start: (f64, f64), end: (f64, f64)) -> StoredEnds {
        [(10, (start, end))].into_iter().collect()
    }

    // Line 10 is on edge 3, from (0, 4) to (0, 0) round the square.
    #[test]
    fn a_first_line_stored_against_the_walk_is_the_tag() {
        let ring = counter_clockwise_square();
        let ends = stored((0.0, 0.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &lines(), &ends), Some(10));
    }

    #[test]
    fn a_first_line_stored_along_the_walk_gives_the_next_line() {
        let ring = counter_clockwise_square();
        let ends = stored((0.0, 4.0), (0.0, 0.0));
        assert_eq!(first_line_tag(&ring, &lines(), &ends), Some(13));
    }

    // Round a clockwise ring, the counter-clockwise walk is the other way.
    #[test]
    fn a_clockwise_ring_is_walked_counter_clockwise() {
        let ring = vec![(0.0, 0.0), (0.0, 4.0), (4.0, 4.0), (4.0, 0.0)];
        let along = stored((0.0, 4.0), (0.0, 0.0));
        assert_eq!(first_line_tag(&ring, &lines(), &along), Some(13));
        let against = stored((0.0, 0.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &lines(), &against), Some(10));
    }

    #[test]
    fn a_first_line_with_no_stored_ends_is_not_read() {
        let ring = counter_clockwise_square();
        assert_eq!(first_line_tag(&ring, &lines(), &StoredEnds::new()), None);
    }

    #[test]
    fn stored_ends_off_the_loop_are_not_read() {
        let ring = counter_clockwise_square();
        let ends = stored((1.0, 1.0), (2.0, 2.0));
        assert_eq!(first_line_tag(&ring, &lines(), &ends), None);
    }

    #[test]
    fn a_curve_in_the_loop_is_not_read() {
        let ring = counter_clockwise_square();
        let mut curved = lines();
        curved[2].2 = false;
        let ends = stored((0.0, 0.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &curved, &ends), None);
    }

    #[test]
    fn two_lines_on_one_edge_are_not_read() {
        let ring = counter_clockwise_square();
        let mut shared = lines();
        shared[1].1 = (0.0, 3.0);
        let ends = stored((0.0, 0.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &shared, &ends), None);
    }

    // The lines are taken by ElementId, whatever order they are listed in.
    #[test]
    fn lines_listed_highest_first_are_read_by_id() {
        let ring = counter_clockwise_square();
        let mut reversed = lines();
        reversed.reverse();
        let against = stored((0.0, 0.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &reversed, &against), Some(10));
        let along = stored((0.0, 4.0), (0.0, 0.0));
        assert_eq!(first_line_tag(&ring, &reversed, &along), Some(13));
    }

    // Ends held for another line say nothing of the first one.
    #[test]
    fn ends_held_for_another_line_are_not_the_first_lines() {
        let ring = counter_clockwise_square();
        let ends: StoredEnds = [(11, ((0.0, 4.0), (0.0, 0.0)))].into_iter().collect();
        assert_eq!(first_line_tag(&ring, &lines(), &ends), None);
    }

    // An edge shorter than the tolerance fits the ends in either order.
    #[test]
    fn ends_that_fit_either_order_are_not_read() {
        let ring = vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.001, 4.0), (0.0, 4.0)];
        let five = vec![
            (10, (0.0005, 4.0), true),
            (11, (2.0, 0.0), true),
            (12, (4.0, 2.0), true),
            (13, (2.0005, 4.0), true),
            (14, (0.0, 2.0), true),
        ];
        let forward = stored((0.001, 4.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &five, &forward), None);
        let backward = stored((0.0, 4.0), (0.001, 4.0));
        assert_eq!(first_line_tag(&ring, &five, &backward), None);
    }

    #[test]
    fn an_edge_with_no_line_is_not_read() {
        let ring = counter_clockwise_square();
        let few = lines()[..3].to_vec();
        let ends = stored((0.0, 0.0), (0.0, 4.0));
        assert_eq!(first_line_tag(&ring, &few, &ends), None);
    }
}
