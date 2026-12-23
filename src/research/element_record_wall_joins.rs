//! Wall bodies: the record box is the *untrimmed* wall, the joins cut it.
//!
//! A Revit 2024 `OST_Walls` partition element record carries the
//! wall's model bounding box (`partition_element_records`). Measured
//! against Revit's own IFC export of `2024_Core_Interior.rvt`, that
//! box is **not** the wall's exported body: it is the wall's location
//! line taken to its raw endpoints, inflated by half the wall's
//! thickness across the run. Revit's exported body is the same prism
//! after the joins have cut it back.
//!
//! Two facts make the difference recoverable from the records alone
//! (#215/#227 background; RE-26 has the tables):
//!
//! 1. **The box's thin plan extent is the wall's thickness.** On the
//!    recorded edge the thin extent equals the nominal thickness of
//!    the `IfcWallType` Revit's export assigns on **360 of 360**
//!    walls, once the newest frame of each element is the one read
//!    (`partition_schema_mvp::select_instance_records`).
//! 2. **The trim at an end is half the thickness of the wall whose
//!    centreline lands on that end.** Every non-zero end delta
//!    between the record box and Revit's `Axis` polyline on the
//!    recorded edge is exactly one of `0.25`, `0.3333`, `0.75` ft —
//!    half of the 6", 8" and 18" wall thicknesses on the file — and
//!    zero everywhere else.
//!
//! 3. **The record names the walls it joins.** The counted reference
//!    list at `+0x88` holds, besides the type and the two Levels, the
//!    ElementIds of the other walls this wall is joined to. Requiring
//!    a candidate to be named there removes 14 over-trims on the
//!    recorded edge and costs nothing: 16 of the 360 walls name no
//!    other wall at all, and every one of them is a wall Revit leaves
//!    untrimmed (#238, RE-29 §2).
//!
//! 4. **A candidate only cuts where its own cut-back run reaches.**
//!    A wall whose end has itself been cut back no longer covers the
//!    centreline of a wall beyond that cut, and Revit does not trim
//!    there. The candidate's run is therefore reduced by its own
//!    trims before the span test — ignoring the trims imposed by
//!    walls on the line being resolved, which are the joins this very
//!    end makes and cannot pre-empt itself (RE-29 §3).
//!
//! [`join_trims`] applies (2)–(4) to the wall set recovered from the
//! records. It is a solver over recorded boxes, not a fit: a
//! candidate must be perpendicular, must be named in this record's
//! reference list, must have its centreline exactly on the end being
//! resolved, must span this wall's centreline along its own reduced
//! run, and must overlap it in elevation. When the candidates at one
//! end disagree about their thickness the **whole element** is
//! declined and keeps its record box.
//!
//! # Honesty
//!
//! - The *which walls join* half is read from the file; the *where
//!   the join cuts* half is still modelled. Revit's per-pair
//!   butt/mitre choice is not in the record — the trimmed endpoints
//!   were searched as `f64` over 4 KiB past every wall record on the
//!   recorded edge and no fixed carrier holds them.
//! - Measured end to end on `2024_Core_Interior.rvt`, world
//!   axis-aligned bounding box against Revit's own export: the
//!   trimmed box is exact on **351 of 360** walls, up from 336 for
//!   the geometry-only solver and 39 for the untrimmed box; worst
//!   corner residual 0.3333 ft, mean 0.0220 → 0.0081 ft. Per end,
//!   689 → **711 of 720** correct, with no end that the geometry-only
//!   solver had right made wrong.
//! - The 9 residual ends were one side of a **true L corner** — two
//!   walls whose runs both stop at the other's centreline, with
//!   nothing continuing past the corner. Revit cuts exactly one of
//!   the pair, and neither the box nor the join lists say which:
//!   across the two distinct corners on the recorded edge the
//!   survivor is the thicker wall once and the thinner wall once, the
//!   lower ElementId once and the higher once (#238, RE-29 §4). RE-127
//!   found the signal in the walls' joined-wall entries (one run of
//!   consecutive values on the wall that stops), and `butt_joins` now
//!   decides those corners from it: 360 of 360 walls with both ends
//!   within 0.001 ft and 720 of 720 ends, against 351 and 711 before.
//! - Only axis-parallel walls are resolved. Every wall on the
//!   recorded edge is axis-parallel; a wall whose box is square in
//!   plan has no identifiable thin axis and is declined.

use crate::partition_element_records::PartitionElementRecord;
use std::collections::{BTreeMap, BTreeSet};

/// Field carrying which body a recovered wall is emitting.
pub const WALL_BODY_SOURCE_FIELD: &str = "m_wall_body_source";
/// Value of [`WALL_BODY_SOURCE_FIELD`] when the joins were resolved.
pub const WALL_BODY_JOIN_TRIMMED: &str = "partition_element_record_join_trimmed";
/// Field carrying the wall thickness read off the box's thin axis.
pub const WALL_THICKNESS_FIELD: &str = "m_wall_thickness";
/// Field carrying the trim applied at the low end of the wall run.
pub const WALL_TRIM_START_FIELD: &str = "m_wall_trim_start";
/// Field carrying the trim applied at the high end of the wall run.
pub const WALL_TRIM_END_FIELD: &str = "m_wall_trim_end";
/// Value of the thickness-source property for the thin-axis read.
pub const WALL_THICKNESS_SOURCE: &str = "partition_element_record_bbox_thin_axis";

/// Plan tolerance for "this centreline lands on that end", in feet.
///
/// Revit writes these coordinates as exact doubles and the record
/// carries the same bits, so the tolerance only absorbs the last
/// bits of a subtraction.
pub const JOIN_EPS_FEET: f64 = 1e-6;

/// One wall reduced to the run / thickness / elevation the solver needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallRun {
    /// The wall's own ElementId.
    pub element_id: u32,
    /// Plan axis the wall runs along: `0` = x, `1` = y.
    pub axis: usize,
    /// Thickness in feet — the box's extent across the run.
    pub thickness_feet: f64,
    /// Centreline coordinate across the run, in feet.
    pub centre_feet: f64,
    /// Low end of the untrimmed run, in feet.
    pub start_feet: f64,
    /// High end of the untrimmed run, in feet.
    pub end_feet: f64,
    /// Base of the box, in feet.
    pub base_feet: f64,
    /// Top of the box, in feet.
    pub top_feet: f64,
}

/// The trims a wall's two ends take, in feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallJoinTrim {
    /// Plan axis the wall runs along: `0` = x, `1` = y.
    pub axis: usize,
    /// Thickness in feet.
    pub thickness_feet: f64,
    /// Trim at the low end.
    pub start_feet: f64,
    /// Trim at the high end.
    pub end_feet: f64,
}

impl WallJoinTrim {
    /// True when either end was actually cut back.
    pub fn is_trimmed(&self) -> bool {
        self.start_feet > 0.0 || self.end_feet > 0.0
    }
}

/// Reduce a record to a [`WallRun`], or `None` when its plan box has
/// no identifiable long axis.
pub fn wall_run(record: &PartitionElementRecord) -> Option<WallRun> {
    let (dx, dy, _) = record.extents_feet();
    if !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    if (dx - dy).abs() <= JOIN_EPS_FEET {
        return None;
    }
    let axis = usize::from(dy > dx);
    let across = 1 - axis;
    let thickness_feet = if axis == 0 { dy } else { dx };
    if thickness_feet <= 0.0 {
        return None;
    }
    Some(WallRun {
        element_id: record.element_id,
        axis,
        thickness_feet,
        centre_feet: (record.bbox_feet[across] + record.bbox_feet[across + 3]) * 0.5,
        start_feet: record.bbox_feet[axis],
        end_feet: record.bbox_feet[axis + 3],
        base_feet: record.bbox_feet[2],
        top_feet: record.bbox_feet[5],
    })
}

/// The other recovered walls a record names in its counted reference
/// list at `+0x88` (#238, RE-29 §2).
///
/// `wall_ids` is the ElementId set of the recovered wall instances,
/// so a slot that names a type, a Level, a column or an id this
/// decoder has not recovered is dropped rather than guessed at. The
/// record's own id is never a join partner and is excluded.
pub fn joined_walls(record: &PartitionElementRecord, wall_ids: &BTreeSet<u32>) -> BTreeSet<u32> {
    record
        .references
        .iter()
        .filter(|slot| **slot <= u64::from(u32::MAX))
        .map(|slot| *slot as u32)
        .filter(|id| *id != record.element_id && wall_ids.contains(id))
        .collect()
}

/// The wall set plus the join partners each record names, which is
/// everything the solver reads.
struct Solver<'a> {
    runs: &'a [WallRun],
    joined: &'a BTreeMap<u32, BTreeSet<u32>>,
    /// Where the runs of each ElementId sit in `runs`, in order.
    slots: BTreeMap<u32, Vec<usize>>,
}

impl<'a> Solver<'a> {
    /// Every wall that is perpendicular to `wall`, named by it, whose
    /// centreline lands on `coord`, whose own run spans `wall`'s
    /// centreline and whose elevation range overlaps it.
    ///
    /// `skip_centre` drops candidates sitting on that plan line; it is
    /// how a candidate's own reduction ignores the joins it makes with
    /// the line currently being resolved.
    ///
    /// The walls `wall` names are looked up by ElementId, then taken in
    /// the runs' own order, as a walk of every run found them: that walk,
    /// for each end of each wall and of each candidate, was quadratic in
    /// the walls (#1833).
    fn candidates(&self, wall: &WallRun, coord: f64, skip_centre: Option<f64>) -> Vec<&'a WallRun> {
        let mut named: Vec<usize> = self
            .joined
            .get(&wall.element_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.slots.get(id))
            .flatten()
            .copied()
            .collect();
        named.sort_unstable();
        let runs = self.runs;
        named
            .into_iter()
            .map(|slot| &runs[slot])
            .filter(|other| other.element_id != wall.element_id && other.axis != wall.axis)
            .filter(|other| (other.centre_feet - coord).abs() <= JOIN_EPS_FEET)
            .filter(|other| {
                skip_centre.is_none_or(|line| (other.centre_feet - line).abs() > JOIN_EPS_FEET)
            })
            .filter(|other| {
                wall.centre_feet >= other.start_feet - JOIN_EPS_FEET
                    && wall.centre_feet <= other.end_feet + JOIN_EPS_FEET
            })
            .filter(|other| {
                wall.top_feet.min(other.top_feet) - wall.base_feet.max(other.base_feet)
                    > JOIN_EPS_FEET
            })
            .collect()
    }

    /// Half the one thickness the candidates agree on, `Some(0.0)`
    /// when there are none, `None` when they disagree.
    fn half_thickness(candidates: &[&WallRun]) -> Option<f64> {
        let mut thickness: Option<f64> = None;
        for other in candidates {
            match thickness {
                None => thickness = Some(other.thickness_feet),
                Some(held) if (held - other.thickness_feet).abs() <= JOIN_EPS_FEET => {}
                Some(_) => return None,
            }
        }
        Some(thickness.map_or(0.0, |value| value * 0.5))
    }

    /// `candidate`'s own run, cut back by the joins it makes with
    /// walls that are **not** on `line` — the plan line whose trim is
    /// being resolved. Disagreeing candidates reduce nothing, which
    /// keeps the run at its recorded length rather than inventing one.
    fn reduced_run(&self, candidate: &WallRun, line: f64) -> (f64, f64) {
        let start =
            Self::half_thickness(&self.candidates(candidate, candidate.start_feet, Some(line)))
                .unwrap_or(0.0);
        let end = Self::half_thickness(&self.candidates(candidate, candidate.end_feet, Some(line)))
            .unwrap_or(0.0);
        (candidate.start_feet + start, candidate.end_feet - end)
    }

    /// The trim `wall` takes at `coord`, or `None` when the candidates
    /// there disagree about their thickness.
    fn trim_at(&self, wall: &WallRun, coord: f64) -> Option<f64> {
        let reaching: Vec<&WallRun> = self
            .candidates(wall, coord, None)
            .into_iter()
            .filter(|candidate| {
                let (start, end) = self.reduced_run(candidate, wall.centre_feet);
                wall.centre_feet >= start - JOIN_EPS_FEET && wall.centre_feet <= end + JOIN_EPS_FEET
            })
            .collect();
        Self::half_thickness(&reaching)
    }
}

/// The join trim of every wall in `records`, keyed by ElementId.
///
/// Walls that decline — no long axis, disagreeing candidates, or a
/// trim that would collapse the run — are simply absent from the map
/// and keep their record box.
pub fn join_trims(records: &[PartitionElementRecord]) -> BTreeMap<u32, WallJoinTrim> {
    let wall_ids: BTreeSet<u32> = records.iter().map(|record| record.element_id).collect();
    let joined: BTreeMap<u32, BTreeSet<u32>> = records
        .iter()
        .map(|record| (record.element_id, joined_walls(record, &wall_ids)))
        .collect();
    let runs: Vec<WallRun> = records.iter().filter_map(wall_run).collect();
    let mut slots: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (slot, run) in runs.iter().enumerate() {
        slots.entry(run.element_id).or_default().push(slot);
    }
    let solver = Solver {
        runs: &runs,
        joined: &joined,
        slots,
    };
    let mut out = BTreeMap::new();
    for wall in &runs {
        let (Some(start), Some(end)) = (
            solver.trim_at(wall, wall.start_feet),
            solver.trim_at(wall, wall.end_feet),
        ) else {
            continue;
        };
        if wall.end_feet - end - (wall.start_feet + start) <= JOIN_EPS_FEET {
            continue;
        }
        out.insert(
            wall.element_id,
            WallJoinTrim {
                axis: wall.axis,
                thickness_feet: wall.thickness_feet,
                start_feet: start,
                end_feet: end,
            },
        );
    }
    out
}

/// How far off perpendicular two centrelines may be for their butt join to
/// be read, as the cosine of the angle between them. Revit writes the
/// joined ends as the same doubles; every such pair on Snowdon Towers is
/// within `1e-12`.
pub const PERPENDICULAR_EPS: f64 = 1e-6;

/// The largest `|cos|` of the angle between two walls at which an angled
/// join is read: 45 to 135 degrees. On Snowdon Towers Revit butt-joins walls
/// whose corner is 82.5 to 114.5 degrees, and none of the 14 ends at sharper
/// corners (7.5 and 24.5 degrees) or shallower bends (148 to 172.5 degrees).
pub const ANGLED_JOIN_MAX_COSINE: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// A wall's centreline, its type's thickness and layers, its exterior side
/// and its elevation range, which is what [`butt_joins`] reads.
#[derive(Debug, Clone, PartialEq)]
pub struct WallLine {
    /// The wall's own ElementId.
    pub element_id: u32,
    /// Plan start of the centreline, feet.
    pub start: [f64; 2],
    /// Plan end of the centreline, feet.
    pub end: [f64; 2],
    /// The type's layers summed, feet.
    pub thickness_feet: f64,
    /// The type's layers of non-zero width, exterior first, each its width
    /// in feet and its function (1 structure, 2 substrate, 3 thermal or
    /// air, 4 finish 1, 5 finish 2).
    pub layers: Vec<(f64, u32)>,
    /// Plan unit vector towards the wall's exterior face.
    pub exterior: [f64; 2],
    /// Base of the wall's record box, feet.
    pub base_feet: f64,
    /// Top of the wall's record box, feet.
    pub top_feet: f64,
    /// Whether the wall is drawn by its tapered cross-section (RE-86) and not
    /// by its line and its type's layers.
    pub tapered: bool,
    /// How thick its type's layers outside its core are on its exterior
    /// and its interior side, feet, where its type's native record gives
    /// them (RE-223).
    pub shells: Option<[f64; 2]>,
    /// Whether the `JoinEndGStep` of the line's start and of its end names
    /// an omitted target (`m_omittedTarget`, RE-488), where its native
    /// record's curve is this line either way round and the record joins no
    /// roof or floor to the wall (`NativeWall::roof_joined`); false
    /// otherwise. Revit can clean a roof-joined wall's end layer by layer
    /// over the height the join shapes, so it is not read as flat.
    pub omitted: [bool; 2],
}

/// How one end of a wall meets another wall: a butt join its join lists
/// decide (RE-70), or a T joint (RE-73).
#[derive(Debug, Clone, PartialEq)]
pub struct ButtJoin {
    /// The one other wall whose centreline ends there too, or, at a T
    /// joint, whose centreline the end lies on.
    pub partner: u32,
    /// True where this wall runs on to the partner's far face, false where
    /// it stops at its near face or, at a joint only the joined-wall lists
    /// decide, ends at the joint (RE-127).
    pub runs_through: bool,
    /// How far past the line's end the body reaches, negative where it
    /// stops short: half the partner's thickness. `None` unless both walls
    /// have a single layer, or, at a T joint, this one has; at a joint only
    /// the joined-wall lists decide, always set, and 0 where it ends at the
    /// joint (RE-127).
    pub reach_feet: Option<f64>,
    /// How far past the line's end each layer reaches, exterior first,
    /// where both walls are layered (RE-71, RE-521) or where this wall is
    /// layered and stops at a T joint (RE-73). `None` otherwise.
    pub layer_reach_feet: Option<Vec<f64>>,
    /// The stretches of this wall's height, where it stands above or below its
    /// partner: `layer_reach_feet` holds over the height the two share, and elsewhere
    /// the end is flat, at the partner's far face where this wall runs through and at its
    /// near face where it stops (RE-521, RE-556). `None` where `layer_reach_feet` holds
    /// over the wall's whole height.
    pub stretches: Option<Vec<EndStretch>>,
    /// Where the two walls meet at an angle, how far past the line's end
    /// each layer reaches along its exterior-side and its interior-side
    /// edge, exterior first: its end is a slanted line (RE-74). A
    /// single-layer wall has one pair, its two faces. `None` otherwise.
    pub layer_edge_reach_feet: Option<Vec<[f64; 2]>>,
}

/// The butt join at each end of each wall, keyed by ElementId,
/// `[start, end]` (RE-70).
///
/// An end is read when exactly one other wall overlapping it in elevation
/// ends its centreline there too, perpendicular to it, or exactly one of several is in
/// its own join (RE-568). Revit runs one of
/// the two on to the other's far face and stops the other at its near
/// face, and the wall that runs through is the one that names the other
/// in its join lists (`partners`,
/// [`crate::partition_compound_structure::scan_wall_join_partners`]) and
/// is not named back. A perpendicular pair that name each other or neither
/// is decided by their joined-wall lists where they can (RE-127), and, where
/// both have several layers, by their native records' own join: the wall it
/// lists first runs through (RE-521; on Snowdon Towers it does on all 657 ends
/// the join lists decide). Otherwise it, a joint of three walls and an angled
/// joint stay `None`.
///
/// Where either wall has several layers the end is still read, but it has
/// no `reach_feet`. Revit cleans such a join layer by layer and its
/// finishes wrap the corner, so the body's end is no longer one face: on
/// Snowdon Towers 631 of 667 such ends, against none of the 158 where both
/// walls have one layer.
///
/// The layers then nest like concentric Ls ([`layer_reaches`], RE-71): a
/// layer of the wall that runs through reaches the outer edge of the partner's
/// layer it pairs up with, and one of the wall that stops, its inner edge.
/// The layers pair up by function, shell with shell and core with core
/// (RE-521), which on two walls of one type is rank for rank. Those ends get
/// `layer_reach_feet`, and `stretches` where this wall stands above or below its
/// partner.
///
/// Where the wall that stops names an omitted target in its end's
/// `JoinEndGStep` (`m_omittedTarget`, [`WallLine::omitted`]), Revit does not
/// clean the join layer by layer: the whole end stops flat at the partner's
/// near face, the reach of its layer that stops shallowest (RE-488). Those
/// ends' layers all reach the near face, where one of them already does.
///
/// An end no other wall's centreline ends at is read as a T joint where it
/// lies part way along another wall's centreline ([`tee_join`], RE-73).
///
/// Two walls that meet at 45 to 135 degrees, rather than at a right angle,
/// are read the same way, and their ends slant along the other
/// wall's lines ([`angled_layer_edges`], [`angled_tee_edges`], RE-74).
pub fn butt_joins(
    walls: &[WallLine],
    partners: &BTreeMap<u32, BTreeSet<u32>>,
    joined: &BTreeMap<u32, BTreeMap<u32, Vec<u32>>>,
    natives: &BTreeMap<u32, NativeEnds>,
) -> BTreeMap<u32, [Option<ButtJoin>; 2]> {
    let length = |wall: &WallLine| (wall.end[0] - wall.start[0]).hypot(wall.end[1] - wall.start[1]);
    let lines: Vec<&WallLine> = walls
        .iter()
        .filter(|wall| length(wall).is_finite() && length(wall) > 1e-9)
        .collect();
    let mut ends: Vec<([f64; 2], usize)> = lines
        .iter()
        .enumerate()
        .flat_map(|(index, wall)| [(wall.start, index), (wall.end, index)])
        .collect();
    ends.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let names = |from: &WallLine, to: &WallLine| {
        partners
            .get(&from.element_id)
            .is_some_and(|named| named.contains(&to.element_id))
    };
    let mut out = BTreeMap::new();
    for (index, wall) in lines.iter().enumerate() {
        let run = length(wall);
        let along = [
            (wall.end[0] - wall.start[0]) / run,
            (wall.end[1] - wall.start[1]) / run,
        ];
        let mut joins = [None, None];
        for (slot, point) in [wall.start, wall.end].into_iter().enumerate() {
            let from = ends.partition_point(|(p, _)| p[0] < point[0] - JOIN_EPS_FEET);
            let mates: BTreeSet<usize> = ends[from..]
                .iter()
                .take_while(|(p, _)| p[0] <= point[0] + JOIN_EPS_FEET)
                .filter(|(p, other)| *other != index && (p[1] - point[1]).abs() <= JOIN_EPS_FEET)
                .map(|(_, other)| *other)
                .filter(|other| {
                    let other = lines[*other];
                    wall.top_feet.min(other.top_feet) - wall.base_feet.max(other.base_feet)
                        > JOIN_EPS_FEET
                })
                .collect();
            // A wall that ends here too without being in this end's own join has no part in it
            // (RE-568): it stops at the side of one of the two, at the corner they make.
            let joined_to = mates.iter().copied().find(|mate| {
                natives
                    .get(&wall.element_id)
                    .and_then(|ends| listed_first(ends, slot, wall, lines[*mate], &lines))
                    .is_some()
            });
            let mates = joined_to.map_or(mates, |mate| BTreeSet::from([mate]));
            let into = if slot == 0 {
                along
            } else {
                [-along[0], -along[1]]
            };
            // Where the record's join says this end meets one wall's middle, it's a T joint,
            // whatever other wall ends there: one can meet the same wall from its far side.
            let named = natives
                .get(&wall.element_id)
                .and_then(|ends| tee_host(ends, slot));
            let tee = tee_join(wall, &lines, point, into, named);
            if mates.is_empty() || tee.as_ref().is_some_and(|tee| Some(tee.partner) == named) {
                joins[slot] = tee;
                continue;
            }
            let [mate] = mates.into_iter().collect::<Vec<_>>()[..] else {
                continue;
            };
            let other = lines[mate];
            let other_run = length(other);
            let cosine = (along[0] * (other.end[0] - other.start[0])
                + along[1] * (other.end[1] - other.start[1]))
                / other_run;
            if cosine.abs() > PERPENDICULAR_EPS && cosine.abs() > ANGLED_JOIN_MAX_COSINE {
                continue;
            }
            let square = cosine.abs() <= PERPENDICULAR_EPS;
            let layered = wall.layers.len() > 1;
            let elsewhere = natives
                .get(&wall.element_id)
                .is_some_and(|ends| met_elsewhere(ends, slot, wall, other, &lines));
            // The record's own order comes first: the join lists can be those of an
            // older copy of the wall's data (RE-216). On Snowdon Towers the two agree on
            // all 657 ends that both decide.
            let first = natives
                .get(&wall.element_id)
                .filter(|ends| square && layered && !elsewhere && !ends.edited_profile)
                .and_then(|ends| listed_first(ends, slot, wall, other, &lines));
            let named = match (names(wall, other), names(other, wall)) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                _ => None,
            };
            if square && named.is_none() {
                joins[slot] = joined_stop(joined, wall, other);
            }
            let Some(runs_through) = first.or(named).filter(|_| joins[slot].is_none()) else {
                continue;
            };
            if cosine.abs() > PERPENDICULAR_EPS {
                joins[slot] = Some(ButtJoin {
                    partner: other.element_id,
                    runs_through,
                    reach_feet: None,
                    layer_reach_feet: None,
                    stretches: None,
                    layer_edge_reach_feet: angled_layer_edges(
                        wall,
                        other,
                        point,
                        into,
                        runs_through,
                    ),
                });
                continue;
            }
            let half = other.thickness_feet * 0.5;
            let single = wall.layers.len() == 1 && other.layers.len() == 1;
            // Only a join the native record lists, and whose step leaves no wall
            // out, is cleaned as RE-521 reads it: of the 10 other ends it would
            // move on the reference models it is right on none. Nor is an end that
            // mostly meets another wall (`met_elsewhere`), whatever the join lists say.
            let read = natives.get(&wall.element_id).is_some_and(|ends| {
                !(elsewhere || ends.edited_profile)
                    && ends.members[slot].is_some()
                    && ends.omitted[slot].is_none()
            });
            let mut layer_reach_feet = layer_reaches(wall, other, point, into, runs_through, !read);
            if let Some(reaches) = layer_reach_feet
                .as_mut()
                .filter(|_| !runs_through && wall.omitted[slot])
                .filter(|reaches| {
                    reaches
                        .iter()
                        .any(|reach| (reach + half).abs() <= JOIN_EPS_FEET)
                })
            {
                reaches.fill(-half);
            }
            joins[slot] = Some(ButtJoin {
                partner: other.element_id,
                runs_through,
                reach_feet: single.then_some(if runs_through { half } else { -half }),
                stretches: layer_reach_feet.as_ref().and_then(|reaches| {
                    let flat = if runs_through { half } else { -half };
                    stretches_beside(wall, other, reaches, flat)
                }),
                layer_reach_feet,
                layer_edge_reach_feet: None,
            });
        }
        if joins.iter().any(Option::is_some) {
            out.insert(wall.element_id, joins);
        }
    }
    out
}

/// Whether the butt join at `wall`'s end `slot` lists `wall` before `other`, the
/// one other wall of the [`corner_pair`] it makes at `wall`'s height.
fn listed_first(
    ends: &NativeEnds,
    slot: usize,
    wall: &WallLine,
    other: &WallLine,
    lines: &[&WallLine],
) -> Option<bool> {
    let shares = |line: &WallLine| {
        wall.top_feet.min(line.top_feet) - wall.base_feet.max(line.base_feet) > JOIN_EPS_FEET
    };
    let find = |id| lines.iter().find(|line| line.element_id == id).copied();
    let members = ends.members[slot].as_ref()?;
    let [first, second] = corner_pair(members, [wall.start, wall.end][slot], find, shares)?;
    let both = [(wall, other), (other, wall)]
        .iter()
        .any(|(a, b)| (a.element_id, b.element_id) == (first, second));
    (both && ends.join_types[slot] == Some(0)).then_some(first == wall.element_id)
}

/// Whether the join at `wall`'s end `slot` lists another wall square to it that stands beside
/// more of its height than `other` does, and only where `other` doesn't. That one decides most
/// of the end then, and the end isn't read from `other` (RE-562): 1344124 of the BIM4LCA timber
/// office stops at the wall of the storey above over its top 1.5 ft, and over the 11.3 ft below
/// runs through the one of its own.
fn met_elsewhere(
    ends: &NativeEnds,
    slot: usize,
    wall: &WallLine,
    other: &WallLine,
    lines: &[&WallLine],
) -> bool {
    let shared =
        |a: &WallLine, b: &WallLine| a.top_feet.min(b.top_feet) - a.base_feet.max(b.base_feet);
    let run = |line: &WallLine| [line.end[0] - line.start[0], line.end[1] - line.start[1]];
    let square = |line: &WallLine| {
        let ([ax, ay], [bx, by]) = (run(wall), run(line));
        (ax * bx + ay * by).abs() <= PERPENDICULAR_EPS * ax.hypot(ay) * bx.hypot(by)
    };
    ends.members[slot].iter().flatten().any(|(id, end)| {
        *end <= 1
            && *id != wall.element_id
            && *id != other.element_id
            && lines
                .iter()
                .find(|line| line.element_id == *id)
                .is_some_and(|line| {
                    square(line)
                        && shared(line, wall) > shared(other, wall)
                        && shared(line, other) <= JOIN_EPS_FEET
                })
    })
}

/// The two walls that make the corner at `point`, in the order the join's `listed` walls
/// come, of those that `stand` there: the ones whose lines end at the joint. A wall that
/// ends beside the joint doesn't count where it has one layer or is listed after the two,
/// as a partition is that stops at a corner of two outside walls. `None` for any other
/// join, and where the line of a wall it lists isn't known.
fn corner_pair<'a>(
    listed: &[(u32, u32)],
    point: [f64; 2],
    find: impl Fn(u32) -> Option<&'a WallLine>,
    stands: impl Fn(&WallLine) -> bool,
) -> Option<[u32; 2]> {
    let mut members = Vec::new();
    for &(id, end) in listed {
        let line = find(id)?;
        if !stands(line) {
            continue;
        }
        let beside = end <= 1 && {
            let joint = if end == 0 { line.start } else { line.end };
            (joint[0] - point[0]).hypot(joint[1] - point[1]) > JOIN_EPS_FEET
        };
        // A layered wall that the record joins before these two takes part, though its
        // line ends beside them.
        if beside && line.layers.len() > 1 && members.len() < 2 {
            return None;
        }
        if !beside {
            members.push((id, end));
        }
    }
    let [(first, first_end), (second, second_end)] = members[..] else {
        return None;
    };
    (first_end <= 1 && second_end <= 1).then_some([first, second])
}

/// The one wall whose middle the join at a wall's end `slot` lists.
fn tee_host(ends: &NativeEnds, slot: usize) -> Option<u32> {
    let mut hosts = ends.members[slot]
        .iter()
        .flatten()
        .filter(|(_, end)| *end >= 2)
        .map(|(id, _)| *id);
    hosts.next().filter(|_| hosts.next().is_none())
}

/// Whether a joined-wall entry's words are one run of consecutive values.
fn consecutive(words: Option<&Vec<u32>>) -> bool {
    words.is_some_and(|words| {
        words.len() >= 2
            && words
                .windows(2)
                .all(|pair| pair[1] == pair[0].wrapping_add(1))
    })
}

/// The end `wall` makes at a perpendicular L joint its join lists leave
/// undecided, from the two walls' joined-wall entries for each other
/// (RE-127): where exactly one of the two entries is a run of consecutive
/// values, that wall stops at the other's near face with every layer and
/// the other ends at the joint, its line's end. On Core Interior no wall
/// that runs through at a joint the join lists decide has such an entry
/// (0 of 122), 111 of the 122 that stop do, and the rule places all 18
/// undecided ends it reads as Revit's body does.
fn joined_stop(
    joined: &BTreeMap<u32, BTreeMap<u32, Vec<u32>>>,
    wall: &WallLine,
    other: &WallLine,
) -> Option<ButtJoin> {
    let own = joined
        .get(&wall.element_id)
        .and_then(|entries| entries.get(&other.element_id));
    let theirs = joined
        .get(&other.element_id)
        .and_then(|entries| entries.get(&wall.element_id));
    let reach = match (consecutive(own), consecutive(theirs)) {
        (true, false) => -other.thickness_feet * 0.5,
        (false, true) => 0.0,
        _ => return None,
    };
    Some(ButtJoin {
        partner: other.element_id,
        runs_through: false,
        reach_feet: Some(reach),
        layer_reach_feet: (wall.layers.len() > 1).then(|| vec![reach; wall.layers.len()]),
        stretches: None,
        layer_edge_reach_feet: None,
    })
}

/// The T joint `wall` makes where its centreline ends at `point`, part way
/// along one other wall's centreline (RE-73). `into` points from `point`
/// along `wall`.
///
/// The other wall runs through, and `wall` stops against it layer by layer,
/// by Revit's layer priorities (1 structure, 2 substrate, 3 thermal or air,
/// 4 finish 1, 5 finish 2): each of `wall`'s layers runs on into the other
/// wall through its layers of lower priority, counted from the face `wall`
/// meets, and stops at the first of equal or higher priority. So a core
/// passes the other wall's finishes and stops at its core, and a finish
/// stops at its face. A single-layer wall stops at the other wall's face.
/// Layers of one function outside the core pair up in order from the outside
/// (`shell_layers_passed`, RE-559), and no layer outside `wall`'s core enters the other
/// wall's, whatever their functions (RE-567).
/// A layer inside `wall`'s core also runs on through the other wall's
/// layers outside its core on the side `wall` meets, whatever their
/// priority, so it reaches at least the other wall's core (RE-223): on the
/// BIM4LCA office, where every layer of the partition types is marked
/// structure, that is where Revit ends the wall.
/// On Snowdon Towers that is every layer's end on 280 of the 313 T joints
/// measured against Revit's IFC4 bodies; 16 of the rest Revit draws as a
/// clean stop at the face, as it does at all three on RE1 (Revit 2025).
/// The layers run on only beside the other wall. Above and below it `wall`'s end follows
/// the wall whose centreline it meets there, where one stands on or under the other, and
/// is flat at the other's face where none does (RE-556).
///
/// `None` unless exactly one other wall overlapping it in elevation, or the one
/// among several that the record's own join names (`named`), has
/// `point` on its centreline, at 45 to 135 degrees to `wall` (a slanted
/// end below a right angle, [`angled_tee_edges`]), far enough from its ends
/// that all of `wall`'s width meets its side. Where the other wall ends
/// within that width, Revit stops `wall` at the other wall's face or does
/// not join the two at all (Core Interior's 8), so it is left alone.
pub fn tee_join(
    wall: &WallLine,
    lines: &[&WallLine],
    point: [f64; 2],
    into: [f64; 2],
    named: Option<u32>,
) -> Option<ButtJoin> {
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let hosts: Vec<&WallLine> = lines
        .iter()
        .copied()
        .filter(|other| other.element_id != wall.element_id)
        .filter(|other| {
            wall.top_feet.min(other.top_feet) - wall.base_feet.max(other.base_feet) > JOIN_EPS_FEET
        })
        .filter(|other| {
            let run = (other.end[0] - other.start[0]).hypot(other.end[1] - other.start[1]);
            let axis = [
                (other.end[0] - other.start[0]) / run,
                (other.end[1] - other.start[1]) / run,
            ];
            let offset = [point[0] - other.start[0], point[1] - other.start[1]];
            let at = dot(offset, axis);
            let across = dot(offset, [-axis[1], axis[0]]);
            // At an angle the wall's width meets more of the other's side.
            let sine = (1.0 - dot(into, axis).powi(2)).max(0.0).sqrt();
            if sine <= 0.0 {
                return false;
            }
            let clear = wall.thickness_feet * 0.5 / sine - JOIN_EPS_FEET;
            at > clear && at < run - clear && across.abs() <= JOIN_EPS_FEET
        })
        .collect();
    let host = match hosts[..] {
        [host] => host,
        _ => *hosts.iter().find(|host| Some(host.element_id) == named)?,
    };
    let run = (host.end[0] - host.start[0]).hypot(host.end[1] - host.start[1]);
    let cosine = dot(
        into,
        [
            (host.end[0] - host.start[0]) / run,
            (host.end[1] - host.start[1]) / run,
        ],
    );
    if cosine.abs() > ANGLED_JOIN_MAX_COSINE || wall.layers.is_empty() || host.layers.is_empty() {
        return None;
    }
    if cosine.abs() > PERPENDICULAR_EPS {
        return Some(ButtJoin {
            partner: host.element_id,
            runs_through: false,
            reach_feet: None,
            layer_reach_feet: None,
            stretches: None,
            layer_edge_reach_feet: Some(angled_tee_edges(wall, host, point, into)?),
        });
    }
    let half = host.thickness_feet * 0.5;
    if wall.layers.len() == 1 {
        return Some(ButtJoin {
            partner: host.element_id,
            runs_through: false,
            reach_feet: Some(-half),
            layer_reach_feet: None,
            stretches: None,
            layer_edge_reach_feet: None,
        });
    }
    let reaches = tee_reaches(wall, host, into);
    Some(ButtJoin {
        partner: host.element_id,
        runs_through: false,
        reach_feet: None,
        stretches: tee_stretches(wall, host, &hosts, into, &reaches),
        layer_reach_feet: Some(reaches),
        layer_edge_reach_feet: None,
    })
}

/// The stretches of `wall`'s height where it stops at `host` and stands above or below it:
/// beside `host` its layers end as `reaches`, beside another of `hosts` as that one has
/// them, and elsewhere flat at `host`'s near face (RE-556). `None` where `wall` is within
/// `host`'s height.
fn tee_stretches(
    wall: &WallLine,
    host: &WallLine,
    hosts: &[&WallLine],
    into: [f64; 2],
    reaches: &[f64],
) -> Option<Vec<EndStretch>> {
    let mut out: Vec<EndStretch> = Vec::with_capacity(3);
    for stretch in stretches_beside(wall, host, reaches, -host.thickness_feet * 0.5)? {
        let [low, high] = stretch.heights_feet;
        let beside_host = low < host.top_feet && high > host.base_feet;
        let mut others: Vec<&&WallLine> = hosts
            .iter()
            .filter(|other| other.element_id != host.element_id && !beside_host)
            .filter(|other| other.base_feet < high && other.top_feet > low)
            .take(END_STRETCHES_MAX)
            .collect();
        others.sort_by(|a, b| a.base_feet.total_cmp(&b.base_feet));
        let mut from = low;
        for other in others {
            let [base, top] = [other.base_feet.max(from), other.top_feet.min(high)];
            if top - base <= LAYER_JOIN_HEIGHT_EPS_FEET || other.layers.is_empty() {
                continue;
            }
            if base - from > LAYER_JOIN_HEIGHT_EPS_FEET {
                out.push(EndStretch {
                    heights_feet: [from, base],
                    reach_feet: stretch.reach_feet.clone(),
                });
            }
            out.push(EndStretch {
                heights_feet: [base, top],
                reach_feet: tee_reaches(wall, other, into),
            });
            from = top;
        }
        if high - from > LAYER_JOIN_HEIGHT_EPS_FEET {
            out.push(EndStretch {
                heights_feet: [from, high],
                ..stretch
            });
        }
    }
    (out.len() <= END_STRETCHES_MAX).then_some(out)
}

/// How far past the joint each of `wall`'s layers reaches where it stops at the side of
/// `host`, exterior first ([`tee_join`]).
fn tee_reaches(wall: &WallLine, host: &WallLine, into: [f64; 2]) -> Vec<f64> {
    let half = host.thickness_feet * 0.5;
    let faces_wall = host.exterior[0] * into[0] + host.exterior[1] * into[1] > 0.0;
    // The host's layers from the face `wall` meets: its exterior faces
    // `wall` where it points along `into`.
    let near_first: Vec<(f64, u32)> = if faces_wall {
        host.layers.clone()
    } else {
        host.layers.iter().rev().copied().collect()
    };
    // RE-223: the other wall's layers outside its core on the near side.
    let near_shell = host.shells.map(
        |[exterior, interior]| {
            if faces_wall { exterior } else { interior }
        },
    );
    let mut from_exterior = 0.0;
    wall.layers
        .iter()
        .enumerate()
        .map(|(index, (width, function))| {
            let core = wall.shells.is_some_and(|[exterior, interior]| {
                from_exterior >= exterior - JOIN_EPS_FEET
                    && from_exterior + width <= wall.thickness_feet - interior + JOIN_EPS_FEET
            });
            from_exterior += width;
            let passed = match (wall.shells, near_shell) {
                (Some([exterior, _]), Some(shell)) if !core => {
                    let further_out = if from_exterior <= exterior + JOIN_EPS_FEET {
                        &wall.layers[..index]
                    } else {
                        &wall.layers[index + 1..]
                    };
                    let before = further_out.iter().filter(|(_, other)| other == function);
                    shell_layers_passed(&near_first, shell, *function, before.count())
                }
                _ => near_first
                    .iter()
                    .take_while(|(_, other)| other > function)
                    .count(),
            };
            let by_priority = near_first[..passed]
                .iter()
                .fold(-half, |past, (width, _)| past + width);
            match near_shell {
                Some(shell) if core => by_priority.max(shell - half),
                _ => by_priority,
            }
        })
        .collect()
}

/// How many of another wall's layers, `near_first` from the face it stops at, a layer of a
/// wall's shell passes, with `before` layers of its own function further out in that shell.
///
/// It passes those of a larger function number (RE-73) that lie outside the other wall's core,
/// within `near_shell` feet of its face, and never enters that core (RE-567). Those of its own
/// function pair up with its shell's in order from the outside, and it stops at the one that is
/// its own (RE-559): of two boards the outer one stops at the other wall's face, and the inner
/// one passes that wall's outer board and stops at its inner. Where the other wall has fewer of
/// them the rest all stop at its innermost.
fn shell_layers_passed(
    near_first: &[(f64, u32)],
    near_shell: f64,
    function: u32,
    before: usize,
) -> usize {
    let mut depth = 0.0;
    let weaker = near_first
        .iter()
        .take_while(|(width, other)| {
            depth += width;
            *other > function && depth <= near_shell + JOIN_EPS_FEET
        })
        .count();
    depth = near_first[..weaker].iter().map(|(width, _)| width).sum();
    let (mut own, mut alike) = (weaker, 0);
    for (index, (width, other)) in near_first.iter().enumerate().skip(weaker) {
        depth += width;
        if depth > near_shell + JOIN_EPS_FEET || *other < function {
            break;
        }
        if *other == function {
            own = index;
            if alike == before {
                break;
            }
            alike += 1;
        }
    }
    own
}

/// Where the line through `from` along `direction` meets the line through
/// `on` along `along`, as a multiple of `direction`. `None` for parallel
/// lines.
fn meet(from: [f64; 2], direction: [f64; 2], on: [f64; 2], along: [f64; 2]) -> Option<f64> {
    let cross = direction[0] * along[1] - direction[1] * along[0];
    if cross.abs() < 1e-12 {
        return None;
    }
    let gap = [on[0] - from[0], on[1] - from[1]];
    Some((gap[0] * along[1] - gap[1] * along[0]) / cross)
}

/// How far past `point` each of `wall`'s layers reaches along its two edges,
/// exterior first, where every edge of layer `i` stops on the line
/// `targets[i]` (a point on it and its direction). `into` points from
/// `point` along `wall`.
fn edge_reaches(
    wall: &WallLine,
    point: [f64; 2],
    into: [f64; 2],
    targets: &[([f64; 2], [f64; 2])],
) -> Option<Vec<[f64; 2]>> {
    if targets.len() != wall.layers.len() {
        return None;
    }
    let mut edge = wall.thickness_feet * 0.5;
    let mut out = Vec::with_capacity(targets.len());
    for ((width, _), (on, along)) in wall.layers.iter().zip(targets) {
        let mut pair = [0.0; 2];
        for (side, offset) in [edge, edge - width].into_iter().enumerate() {
            let from = [
                point[0] + wall.exterior[0] * offset,
                point[1] + wall.exterior[1] * offset,
            ];
            let reach = -meet(from, into, *on, *along)?;
            if !reach.is_finite() {
                return None;
            }
            pair[side] = reach;
        }
        out.push(pair);
        edge -= width;
    }
    Some(out)
}

/// The lines `other`'s layer boundaries lie on, from the face
/// `side_normal` points out of: its offsets from `other`'s centreline along
/// `side_normal`, with its layers in that order.
fn boundaries_from(other: &WallLine, side_normal: [f64; 2]) -> (Vec<f64>, Vec<(f64, u32)>) {
    let layers: Vec<(f64, u32)> =
        if other.exterior[0] * side_normal[0] + other.exterior[1] * side_normal[1] > 0.0 {
            other.layers.clone()
        } else {
            other.layers.iter().rev().copied().collect()
        };
    let mut at = other.thickness_feet * 0.5;
    let mut offsets = vec![at];
    for (width, _) in &layers {
        at -= width;
        offsets.push(at);
    }
    (offsets, layers)
}

/// The slanted end `wall` takes at an angled butt join with `other`, whose
/// centreline ends at `point` too (RE-74). Each of its layers ends on one of
/// `other`'s boundary lines, along both of its edges:
/// - between single-layer walls, the wall that runs through reaches the
///   other's far face and the other stops at its near face (RE-70);
/// - between layered walls whose layers match from the outside of the
///   corner and which share their base and top, layer `i` of the wall that
///   runs through reaches the outer edge of the other's layer `i`, and
///   layer `i` of the wall that stops, its inner edge (RE-71).
///
/// `into` points from `point` along `wall`. `None` for any other pair.
pub fn angled_layer_edges(
    wall: &WallLine,
    other: &WallLine,
    point: [f64; 2],
    into: [f64; 2],
    runs_through: bool,
) -> Option<Vec<[f64; 2]>> {
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let far = if (other.start[0] - point[0]).hypot(other.start[1] - point[1]) <= JOIN_EPS_FEET {
        other.end
    } else {
        other.start
    };
    let run = (far[0] - point[0]).hypot(far[1] - point[1]);
    if !(run.is_finite() && run > 1e-9) {
        return None;
    }
    let away = [(far[0] - point[0]) / run, (far[1] - point[1]) / run];
    // Each wall's outer side faces away from the other wall.
    let normal = [-away[1], away[0]];
    let outer = if dot(normal, into) < 0.0 {
        normal
    } else {
        [-normal[0], -normal[1]]
    };
    let (offsets, theirs) = boundaries_from(other, outer);
    let line = |offset: f64| {
        (
            [point[0] + outer[0] * offset, point[1] + outer[1] * offset],
            away,
        )
    };
    let exterior_outside = dot(wall.exterior, away) < 0.0;
    let targets: Vec<([f64; 2], [f64; 2])> = if wall.layers.len() == 1 && other.layers.len() == 1 {
        vec![line(if runs_through { offsets[0] } else { offsets[1] })]
    } else {
        if wall.layers.len() < 2
            || other.layers.len() != wall.layers.len()
            || (wall.base_feet - other.base_feet).abs() > LAYER_JOIN_HEIGHT_EPS_FEET
            || (wall.top_feet - other.top_feet).abs() > LAYER_JOIN_HEIGHT_EPS_FEET
        {
            return None;
        }
        let ours: Vec<u32> = if exterior_outside {
            wall.layers.iter().map(|(_, f)| *f).collect()
        } else {
            wall.layers.iter().rev().map(|(_, f)| *f).collect()
        };
        let theirs: Vec<u32> = theirs.iter().map(|(_, f)| *f).collect();
        if ours != theirs {
            return None;
        }
        let from_corner: Vec<([f64; 2], [f64; 2])> = (0..wall.layers.len())
            .map(|rank| line(offsets[if runs_through { rank } else { rank + 1 }]))
            .collect();
        if exterior_outside {
            from_corner
        } else {
            from_corner.into_iter().rev().collect()
        }
    };
    edge_reaches(wall, point, into, &targets)
}

/// The slanted end `wall` takes where it stops against `host` at an angled
/// T joint (RE-74): each of its layers ends, along both of its edges, on
/// the host boundary line RE-73's layer priorities give, counted from the
/// face it meets. A single-layer wall stops at that face.
pub fn angled_tee_edges(
    wall: &WallLine,
    host: &WallLine,
    point: [f64; 2],
    into: [f64; 2],
) -> Option<Vec<[f64; 2]>> {
    let run = (host.end[0] - host.start[0]).hypot(host.end[1] - host.start[1]);
    let axis = [
        (host.end[0] - host.start[0]) / run,
        (host.end[1] - host.start[1]) / run,
    ];
    let normal = [-axis[1], axis[0]];
    let near = if normal[0] * into[0] + normal[1] * into[1] > 0.0 {
        normal
    } else {
        [-normal[0], -normal[1]]
    };
    let (offsets, near_first) = boundaries_from(host, near);
    let targets: Vec<([f64; 2], [f64; 2])> = wall
        .layers
        .iter()
        .map(|(_, function)| {
            let passed = if wall.layers.len() == 1 {
                0
            } else {
                near_first
                    .iter()
                    .take_while(|(_, other)| other > function)
                    .count()
            };
            (
                [
                    point[0] + near[0] * offsets[passed],
                    point[1] + near[1] * offsets[passed],
                ],
                axis,
            )
        })
        .collect();
    edge_reaches(wall, point, into, &targets)
}

/// How far past the joint `point` each of `wall`'s layers reaches, exterior
/// first, where `wall` meets `other` at a layered butt join (RE-71, RE-521).
/// `into` points from the joint along `wall`.
///
/// Counted from the outside of the corner, the two walls' layers come in one
/// order (`corner_order`), and each of `wall`'s reaches the partner's layer
/// boundary that lies after the partner's layers before it.
///
/// A partner of one layer is all core, so `wall`'s finish on the outside of the corner runs on
/// across its end to its far face, and the rest stop as they do at a core (RE-562).
///
/// `None` unless `wall` has several layers and neither is tapered. Without
/// both types' cores only walls whose layers have the same functions in the same
/// order are read, rank for rank (RE-71). The layers interlock only over the
/// height the two walls share ([`ButtJoin::stretches`]). With `alike` only walls that
/// also share their base and top are read, rank for rank.
pub fn layer_reaches(
    wall: &WallLine,
    other: &WallLine,
    point: [f64; 2],
    into: [f64; 2],
    runs_through: bool,
    alike: bool,
) -> Option<Vec<f64>> {
    // The partner runs from the joint to its other end.
    let far = if (other.start[0] - point[0]).hypot(other.start[1] - point[1]) <= JOIN_EPS_FEET {
        other.end
    } else {
        other.start
    };
    let away = [far[0] - point[0], far[1] - point[1]];
    nested_reaches(wall, other, (away, 0.0), into, (runs_through, alike))
}

/// [`layer_reaches`] of `wall` where `other` runs along `away` from the joint and its line
/// passes `past_feet` past `wall`'s end.
fn nested_reaches(
    wall: &WallLine,
    other: &WallLine,
    (away, past_feet): ([f64; 2], f64),
    into: [f64; 2],
    (runs_through, alike): (bool, bool),
) -> Option<Vec<f64>> {
    if !(2..=CORNER_LAYERS_MAX).contains(&wall.layers.len())
        || !(1..=CORNER_LAYERS_MAX).contains(&other.layers.len())
        || wall.tapered
        || other.tapered
        || (alike
            && ((wall.base_feet - other.base_feet).abs() > LAYER_JOIN_HEIGHT_EPS_FEET
                || (wall.top_feet - other.top_feet).abs() > LAYER_JOIN_HEIGHT_EPS_FEET))
    {
        return None;
    }
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    // On the side of `wall` the partner runs to, `wall`'s face is inside the corner.
    let partner_on_exterior = dot(away, wall.exterior) > 0.0;
    // The partner is perpendicular, so its exterior points along `into` or
    // against it, away from `wall`.
    let partner_outside_first = dot(other.exterior, [-into[0], -into[1]]) >= 0.0;
    // Both walls' layers counted from the outside of the corner.
    let ours = outside_first(wall, !partner_on_exterior);
    let theirs = outside_first(other, partner_outside_first);
    let functions = |layers: &[(f64, u32)]| layers.iter().map(|(_, f)| *f).collect::<Vec<u32>>();
    let (our_functions, their_functions) = (functions(&ours), functions(&theirs));
    let shells = shell_layers(wall, !partner_on_exterior)
        .zip(shell_layers(other, partner_outside_first))
        .filter(|_| !alike);
    let passed: Vec<usize> = if let Some((our_shells, their_shells)) = shells {
        let mut order = Vec::with_capacity(ours.len() + theirs.len());
        for (at, (a, b)) in our_shells.into_iter().zip(their_shells).enumerate() {
            let place = CornerPlace {
                ours_first: runs_through,
                outside: at == 0,
            };
            corner_order(&our_functions, &their_functions, a, b, place, &mut order);
        }
        let mut before = 0;
        let mut passed = vec![0; ours.len()];
        for layer in order {
            match layer {
                CornerLayer::Ours(rank) => passed[rank] = before,
                CornerLayer::Theirs => before += 1,
            }
        }
        passed
    } else if our_functions == their_functions {
        // Alike, they nest like concentric Ls, rank for rank.
        (0..ours.len())
            .map(|rank| rank + usize::from(!runs_through))
            .collect()
    } else {
        return None;
    };
    // How far past the joint each of the partner's layer boundaries lies, from
    // the outside of the corner in.
    let mut bound = past_feet + other.thickness_feet * 0.5;
    let mut bounds = vec![bound];
    for (width, _) in &theirs {
        bound -= width;
        bounds.push(bound);
    }
    let reaches: Vec<f64> = passed
        .into_iter()
        .map(|before| bounds.get(before).copied())
        .collect::<Option<_>>()?;
    Some(if partner_on_exterior {
        reaches.into_iter().rev().collect()
    } else {
        reaches
    })
}

/// The stretches of `wall`'s height at an end where it meets `other`: `reaches` over the
/// height the two share, and flat at `flat_feet` below and above it. `None` where `wall` is
/// within the other's height.
fn stretches_beside(
    wall: &WallLine,
    other: &WallLine,
    reaches: &[f64],
    flat_feet: f64,
) -> Option<Vec<EndStretch>> {
    let below = wall.base_feet < other.base_feet - LAYER_JOIN_HEIGHT_EPS_FEET;
    let above = wall.top_feet > other.top_feet + LAYER_JOIN_HEIGHT_EPS_FEET;
    if !(below || above) {
        return None;
    }
    let low = if below {
        other.base_feet
    } else {
        wall.base_feet
    };
    let high = if above { other.top_feet } else { wall.top_feet };
    let flat = |heights_feet: [f64; 2]| EndStretch {
        heights_feet,
        reach_feet: vec![flat_feet; reaches.len()],
    };
    let mut out = Vec::with_capacity(3);
    out.extend(below.then(|| flat([wall.base_feet, low])));
    out.push(EndStretch {
        heights_feet: [low, high],
        reach_feet: reaches.to_vec(),
    });
    out.extend(above.then(|| flat([high, wall.top_feet])));
    Some(out)
}

/// The most layers a wall is read with at a corner. Revit's own types have a
/// dozen at most; a hostile file may say thousands.
pub const CORNER_LAYERS_MAX: usize = 64;

/// A wall's layers, its exterior first where `exterior_first`, else its interior.
fn outside_first(wall: &WallLine, exterior_first: bool) -> Vec<(f64, u32)> {
    let mut layers = wall.layers.clone();
    if !exterior_first {
        layers.reverse();
    }
    layers
}

/// Which of a wall's layers, ordered as [`outside_first`] gives them, lie in
/// its shell outside the core, in the core and in the shell inside it. `None`
/// without the type's core, or where no layer boundary lies on its edge.
fn shell_layers(wall: &WallLine, exterior_first: bool) -> Option<[std::ops::Range<usize>; 3]> {
    let layers = outside_first(wall, exterior_first);
    let [exterior, interior] = wall.shells?;
    let [outer, inner] = if exterior_first {
        [exterior, interior]
    } else {
        [interior, exterior]
    };
    // How many layers, from one side, make up a shell of that width.
    let count = |shell: f64, widths: &mut dyn Iterator<Item = f64>| {
        let mut sum = 0.0;
        let mut count = 0;
        while sum < shell - SHELL_EPS_FEET {
            sum += widths.next()?;
            count += 1;
        }
        ((sum - shell).abs() <= SHELL_EPS_FEET).then_some(count)
    };
    let outer = count(outer, &mut layers.iter().map(|(width, _)| *width))?;
    let inner = count(inner, &mut layers.iter().rev().map(|(width, _)| *width))?;
    let core_end = layers.len().checked_sub(inner)?;
    (outer <= core_end).then_some([0..outer, outer..core_end, core_end..layers.len()])
}

/// How closely a wall type's shell must end on a boundary between two of its
/// layers, in feet.
pub const SHELL_EPS_FEET: f64 = 1e-6;

/// One layer in the order a corner takes two walls' layers in ([`corner_order`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CornerLayer {
    /// The wall's own layer of this rank from the outside.
    Ours(usize),
    /// The partner's next layer.
    Theirs,
}

/// Which layers of a corner [`corner_order`] puts in order.
#[derive(Debug, Clone, Copy)]
struct CornerPlace {
    /// Whether the wall whose end is read runs through.
    ours_first: bool,
    /// Whether they're the ones outside the walls' cores, on the outside of the corner.
    outside: bool,
}

/// The order in which the layers of one shell or core of two walls, `a` and `b`,
/// come from the outside of their corner in, added to `order` (RE-521).
///
/// The strongest function both have (the lowest number) pairs up first, its
/// innermost run in each wall, one layer to one layer from the inside, and what
/// one wall has more of joins the outermost pair. In a pair, the layer of the
/// wall that runs through comes first. What lies outside the pair and what lies
/// inside it are ordered the same way, each on its own. Where nothing pairs up,
/// the wall with the stronger function there comes first, and outside the cores the one
/// with the weaker: the softer finish is the outermost (RE-562).
fn corner_order(
    ours: &[u32],
    theirs: &[u32],
    a: std::ops::Range<usize>,
    b: std::ops::Range<usize>,
    place: CornerPlace,
    order: &mut Vec<CornerLayer>,
) {
    let shared = ours[a.clone()]
        .iter()
        .filter(|function| theirs[b.clone()].contains(function))
        .min()
        .copied();
    let Some(function) = shared else {
        let strongest = |functions: &[u32]| functions.iter().min().copied();
        let own_first = match (strongest(&ours[a.clone()]), strongest(&theirs[b.clone()])) {
            (Some(own), Some(other)) => (own < other) != place.outside,
            (_, other) => other.is_none(),
        };
        let own = a.map(CornerLayer::Ours);
        let other = b.map(|_| CornerLayer::Theirs);
        if own_first {
            order.extend(own);
            order.extend(other);
        } else {
            order.extend(other);
            order.extend(own);
        }
        return;
    };
    // The innermost run of the shared function in each wall.
    let last_run = |functions: &[u32], range: &std::ops::Range<usize>| {
        let within = &functions[range.clone()];
        let end = within
            .iter()
            .rposition(|f| *f == function)
            .map_or(0, |last| last + 1);
        let run = within[..end]
            .iter()
            .rev()
            .take_while(|f| **f == function)
            .count();
        range.start + end - run..range.start + end
    };
    let (run_a, run_b) = (last_run(ours, &a), last_run(theirs, &b));
    corner_order(
        ours,
        theirs,
        a.start..run_a.start,
        b.start..run_b.start,
        place,
        order,
    );
    let pairs = run_a.len().min(run_b.len());
    let share = |run: &std::ops::Range<usize>, pair: usize| {
        let over = run.len() - pairs;
        let start = if pair == 0 { 0 } else { over + pair };
        run.start + start..run.start + over + pair + 1
    };
    for pair in 0..pairs {
        let own = share(&run_a, pair).map(CornerLayer::Ours);
        let other = share(&run_b, pair).map(|_| CornerLayer::Theirs);
        if place.ours_first {
            order.extend(own);
            order.extend(other);
        } else {
            order.extend(other);
            order.extend(own);
        }
    }
    corner_order(
        ours,
        theirs,
        run_a.end..a.end,
        run_b.end..b.end,
        place,
        order,
    );
}

/// How far a wall may stand out of its partner's height and be within it
/// ([`ButtJoin::stretches`]), in feet.
pub const LAYER_JOIN_HEIGHT_EPS_FEET: f64 = 1e-3;

/// What a wall's native record says about the joins at its two ends, for
/// [`corner_joins`] (RE-322).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NativeEnds {
    /// The walls in the join at the wall's start and at its end, in the order
    /// the record lists them, the wall included, each with the end it joins
    /// by (0 its start, 1 its end, 2 or 3 its middle), without the curtain walls, which have
    /// no part in how the others end (RE-556, RE-562). Empty where no join lists that end,
    /// and `None` where several do.
    pub members: [Option<Vec<(u32, u32)>>; 2],
    /// Whether the wall's elevation profile was edited. Its own ends at a corner aren't read
    /// from its joins then: Revit leaves some of them plain that it would cut layer by layer
    /// on another wall (RE-563).
    pub edited_profile: bool,
    /// The join's `m_wallJoinType` at each end: 0 a butt join, 1 a mitre.
    pub join_types: [Option<i64>; 2],
    /// The wall the step of each end's join leaves out (`m_omittedTarget`, RE-488),
    /// whether or not a roof or floor is joined to the wall too.
    pub omitted: [Option<u32>; 2],
    /// The walls whose bodies that step joins at each end and counts as strong
    /// (`NativeWall::strong`, RE-556).
    pub strong: [Vec<u32>; 2],
    /// Whether an element other than a wall (a column, a curtain wall) cuts
    /// the wall or is joined to it.
    pub other_cutters: bool,
    /// The wall's base and top without the layers that go on past them, where it has some
    /// (RE-564). [`WallLine`] has those of its record box, which holds them too.
    pub own_feet: Option<[f64; 2]>,
}

/// How far two faces may differ for them to be one, feet.
pub const CORNER_AGREE_FEET: f64 = 1e-3;

/// How far from -1 the cosine of the angle between a wall and one that
/// continues it across a joint may be, as a fraction (about 0.08 degrees).
pub const COLLINEAR_EPS: f64 = 1e-6;

/// How a wall in a corner meets the wall whose end is read.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Meets {
    Itself,
    /// Perpendicular, running away from the joint to one side.
    Across,
    /// A continuation of the wall on the other side of the joint.
    Along,
}

/// One wall of a corner, in the frame of the wall whose end is read: `x` runs
/// out past the joint along that wall, `y` across it, and the member's own
/// end point is at `(x, y)`.
#[derive(Debug, Clone, Copy)]
struct CornerMember {
    id: u32,
    meets: Meets,
    /// Plan unit vector along the member, away from the joint.
    away: [f64; 2],
    x: f64,
    y: f64,
    /// Whether the member's own line ends at the joint.
    on_line: bool,
    thickness_feet: f64,
    layered: bool,
}

/// How a wall is cut at one end of a corner (RE-322).
#[derive(Debug, Clone, PartialEq)]
pub enum CornerEnd {
    /// The body ends square, this far past its line's end (negative where it
    /// stops short), every layer alike. Where one perpendicular wall alone
    /// decides the end, `partner` names it and whether this wall runs
    /// through it (true) or stops at it (false).
    Reach {
        reach_feet: f64,
        partner: Option<(u32, bool)>,
    },
    /// The wall meets one other wall at a mitre: its end is the slanted line
    /// through the two walls' outer corner and inner corner. How far past its
    /// line's end each layer reaches along its exterior-side edge and along its
    /// interior-side edge, exterior first, feet.
    Mitre(Vec<[f64; 2]>),
    /// The join leaves a wall out, and the end is read by height (RE-556).
    LeftOut(LeftOutEnd),
}

/// The end of the wall `wall` at `slot` (0 its start, 1 its end), where three
/// or more walls meet end to end at a butt join, from the order the record
/// lists them, or where two walls of the same layers meet at right angles at a
/// mitre (RE-322).
///
/// Counting only the walls that overlap `wall` in elevation, the record lists
/// the walls of a corner in the order Revit joined them, and an earlier wall
/// wins over a later one:
/// - a perpendicular wall listed before `wall` is the one `wall` stops
///   against, as at a T joint: it ends at that wall's near face;
/// - otherwise, if a wall that continues `wall` across the joint is listed
///   before the first perpendicular wall after it, the two meet flush and
///   `wall` ends at the joint;
/// - otherwise `wall` runs through the perpendicular walls listed after it,
///   to their far face.
///
/// Faces are taken from where each wall's own line ends, not from the joint,
/// since walls of different thickness are often aligned on a face rather
/// than a centreline (a bar of 0.656 ft and 0.492 ft walls has its faces
/// 0.082 ft apart). Two walls that continue `wall` across the joint are flush
/// with it only if their lines end at the joint. The rule is read only where:
/// - the join is a butt join, no wall of the join is missing from `walls`
///   or meets `wall` at another angle than a right angle or straight on,
///   no layered wall that continues `wall` ends off the joint, and no
///   element but a wall cuts `wall`;
/// - the deciding walls' faces agree;
/// - `wall` has one layer, or has several and stops against walls of one
///   layer each, or meets the wall that continues it flush (RE-521): against a
///   layered wall, Revit's layers nest and a rule for the outermost does not
///   give the others (RE-322 section 5).
///
/// A mitre (`m_wallJoinType` 1) is read by `mitred_end` (RE-575): the first two walls of the list
/// that stand at a height make it, and a later one stops flat against them.
pub fn corner_joins(
    walls: &[WallLine],
    native: &BTreeMap<u32, NativeEnds>,
) -> BTreeMap<u32, [Option<CornerEnd>; 2]> {
    let by_id: BTreeMap<u32, &WallLine> =
        walls.iter().map(|wall| (wall.element_id, wall)).collect();
    let mut out = BTreeMap::new();
    for wall in walls {
        let Some(ends) = native
            .get(&wall.element_id)
            .filter(|ends| !ends.edited_profile)
        else {
            continue;
        };
        // A floor that cuts a layered wall leaves its mitres as they are (RE-575).
        let layered = wall.layers.len() > 1;
        let cuts = [0, 1].map(|slot| {
            let read = !ends.other_cutters || (layered && ends.join_types[slot] == Some(1));
            read.then(|| corner_end(wall, slot, ends, &by_id)).flatten()
        });
        if cuts.iter().any(Option::is_some) {
            out.insert(wall.element_id, cuts);
        }
    }
    out
}

fn corner_end(
    wall: &WallLine,
    slot: usize,
    ends: &NativeEnds,
    by_id: &BTreeMap<u32, &WallLine>,
) -> Option<CornerEnd> {
    match ends.join_types[slot] {
        Some(0) => {}
        Some(1) => return mitred_end(wall, slot, ends, by_id),
        _ => return None,
    }
    if wall.layers.is_empty() {
        return None;
    }
    let end_index = u32::try_from(slot).ok()?;
    let members = ends.members[slot].as_ref()?;
    let length = (wall.end[0] - wall.start[0]).hypot(wall.end[1] - wall.start[1]);
    if !(length.is_finite() && length > 1e-9) {
        return None;
    }
    let (point, far) = if slot == 0 {
        (wall.start, wall.end)
    } else {
        (wall.end, wall.start)
    };
    let into = [(far[0] - point[0]) / length, (far[1] - point[1]) / length];
    let out = [-into[0], -into[1]];
    let across = [-into[1], into[0]];
    let mut corner: Vec<CornerMember> = Vec::new();
    let mut itself = None;
    for &(id, joined_end) in members {
        if corner.iter().any(|member| member.id == id) {
            return None;
        }
        if id == wall.element_id {
            if joined_end != end_index {
                return None;
            }
            itself = Some(corner.len());
            corner.push(CornerMember {
                id,
                meets: Meets::Itself,
                away: [0.0, 0.0],
                x: 0.0,
                y: 0.0,
                on_line: true,
                thickness_feet: wall.thickness_feet,
                layered: wall.layers.len() > 1,
            });
            continue;
        }
        let other = by_id.get(&id)?;
        if wall.top_feet.min(other.top_feet) - wall.base_feet.max(other.base_feet) <= JOIN_EPS_FEET
        {
            continue;
        }
        if joined_end > 1 || other.layers.is_empty() {
            return None;
        }
        let (joint, beyond) = if joined_end == 0 {
            (other.start, other.end)
        } else {
            (other.end, other.start)
        };
        let run = (beyond[0] - joint[0]).hypot(beyond[1] - joint[1]);
        if !(run.is_finite() && run > 1e-9) {
            return None;
        }
        let cosine = (into[0] * (beyond[0] - joint[0]) + into[1] * (beyond[1] - joint[1])) / run;
        let meets = if cosine.abs() <= PERPENDICULAR_EPS {
            Meets::Across
        } else if cosine < -(1.0 - COLLINEAR_EPS) {
            Meets::Along
        } else {
            return None;
        };
        let offset = [joint[0] - point[0], joint[1] - point[1]];
        let (x, y) = (
            offset[0] * out[0] + offset[1] * out[1],
            offset[0] * across[0] + offset[1] * across[1],
        );
        // A wall of the join meets this wall's end within the two walls'
        // thicknesses; one whose line ends further off is not at this end.
        if x.hypot(y) > wall.thickness_feet + other.thickness_feet {
            return None;
        }
        corner.push(CornerMember {
            id,
            meets,
            away: [(beyond[0] - joint[0]) / run, (beyond[1] - joint[1]) / run],
            x,
            y,
            on_line: x.abs() <= CORNER_AGREE_FEET && y.abs() <= CORNER_AGREE_FEET,
            thickness_feet: other.thickness_feet,
            layered: other.layers.len() > 1,
        });
    }
    let itself = itself?;
    if corner.len() < 3 || !corner.iter().any(|member| member.meets == Meets::Across) {
        return None;
    }
    // A wall that continues the wall across the joint but whose line ends
    // off the joint is aligned on a face rather than a centreline. It
    // changes nothing about the walls Revit's end stops against, but it is
    // not flush with the wall.
    let off_line = |member: &&CornerMember| member.meets == Meets::Along && !member.on_line;
    if corner.iter().filter(off_line).any(|member| member.layered) {
        return None;
    }
    let layered_wall = corner[itself].layered;
    let layered_others = corner
        .iter()
        .enumerate()
        .any(|(index, member)| index != itself && member.layered);
    let agreed = |faces: Vec<f64>| -> Option<(f64, f64)> {
        let low = faces.iter().copied().reduce(f64::min)?;
        let high = faces.iter().copied().reduce(f64::max)?;
        (high - low <= CORNER_AGREE_FEET).then_some((low, high))
    };
    let earlier_walls: Vec<&CornerMember> = corner[..itself]
        .iter()
        .filter(|member| member.meets == Meets::Across)
        .collect();
    if !earlier_walls.is_empty() {
        if layered_wall && layered_others {
            return None;
        }
        let faces: Vec<f64> = earlier_walls
            .iter()
            .map(|member| member.x - member.thickness_feet / 2.0)
            .collect();
        let partner = match earlier_walls[..] {
            [only] => Some((only.id, false)),
            _ => None,
        };
        return agreed(faces).map(|(low, _)| CornerEnd::Reach {
            reach_feet: low,
            partner,
        });
    }
    let later = &corner[itself + 1..];
    let first_perpendicular = itself
        + 1
        + later
            .iter()
            .position(|member| member.meets == Meets::Across)?;
    if corner[..first_perpendicular]
        .iter()
        .any(|member| member.meets == Meets::Along)
    {
        if corner.iter().any(|member| off_line(&member)) {
            return None;
        }
        return Some(CornerEnd::Reach {
            reach_feet: 0.0,
            partner: None,
        });
    }
    // Run through a layered corner, each layer ends on its own line.
    if layered_wall {
        return None;
    }
    let later_walls: Vec<&CornerMember> = later
        .iter()
        .filter(|member| member.meets == Meets::Across)
        .collect();
    let faces: Vec<f64> = later_walls
        .iter()
        .map(|member| member.x + member.thickness_feet / 2.0)
        .collect();
    let partner = match later_walls[..] {
        [only] => Some((only.id, true)),
        _ => None,
    };
    agreed(faces).map(|(_, high)| CornerEnd::Reach {
        reach_feet: high,
        partner,
    })
}

/// How much of a wall's height may stand above or below the wall it makes a mitre with, feet. The
/// one such wall measured goes 0.54 ft further up and keeps the mitre there (RE-575).
const MITRE_BEYOND_FEET: f64 = 0.6;

/// The end `slot` of `wall` where its join is a mitre (RE-322, RE-575).
///
/// Of the walls that stand at a height the first two in the join's list make the mitre, and one
/// listed after them ends flat at the near face of the one it runs into. The end is read between
/// each two heights at which a wall starts or ends, and only where it's the same at all of them. A
/// wall of the list that has no line could stand at any height, so where one comes before the two
/// are found the end is left alone.
///
/// A wall of one layer has the ends of its saved mesh where it's drawn as a box (RE-520), slanted
/// ones too, and a mitre here takes that away from its other end. So it's read only between two
/// walls as high as each other whose lines end at one point (RE-322).
fn mitred_end(
    wall: &WallLine,
    slot: usize,
    ends: &NativeEnds,
    by_id: &BTreeMap<u32, &WallLine>,
) -> Option<CornerEnd> {
    let members = ends.members[slot].as_ref()?;
    let itself = (wall.element_id, u32::try_from(slot).ok()?);
    if !members.contains(&itself) {
        return None;
    }
    let (point, far) = if slot == 0 {
        (wall.start, wall.end)
    } else {
        (wall.end, wall.start)
    };
    let into = unit_vector(point, far)?;
    let mut heights = vec![wall.base_feet, wall.top_feet];
    for line in members.iter().filter_map(|(id, _)| by_id.get(id)) {
        let within = |height: &f64| *height > wall.base_feet && *height < wall.top_feet;
        heights.extend([line.base_feet, line.top_feet].into_iter().filter(within));
    }
    heights.sort_by(f64::total_cmp);
    let mut found: Option<CornerEnd> = None;
    let mut alone = 0.0;
    for stretch in heights.windows(2) {
        let height = stretch[1] - stretch[0];
        if height <= LAYER_JOIN_HEIGHT_EPS_FEET {
            continue;
        }
        let middle = (stretch[0] + stretch[1]) / 2.0;
        let mut pair: Vec<(u32, u32)> = Vec::new();
        for &(id, end) in members {
            let line = by_id.get(&id);
            if line.is_some_and(|line| line.base_feet > middle || line.top_feet < middle) {
                continue;
            }
            pair.push((id, end));
            if pair.len() == 2 {
                break;
            }
        }
        let others: Vec<(u32, u32)> = pair
            .iter()
            .copied()
            .filter(|(id, _)| *id != wall.element_id)
            .collect();
        if others.is_empty() {
            alone += height;
            continue;
        }
        let end = match others[..] {
            [(id, joined)] if pair.len() == 2 => {
                let line = by_id.get(&id)?;
                mitre_end(
                    wall,
                    into,
                    &mitre_partner(wall, line, joined, point, into)?,
                    line,
                )?
            }
            [first, second] => stops_at_mitre(wall, [first, second], point, into, by_id)?,
            _ => return None,
        };
        match &found {
            Some(held) if !same_end(held, &end) => return None,
            Some(_) => {}
            None => found = Some(end),
        }
    }
    found.filter(|_| alone <= MITRE_BEYOND_FEET)
}

/// The plan unit vector from `from` to `to`.
fn unit_vector(from: [f64; 2], to: [f64; 2]) -> Option<[f64; 2]> {
    let run = (to[0] - from[0]).hypot(to[1] - from[1]);
    (run.is_finite() && run > 1e-9).then(|| [(to[0] - from[0]) / run, (to[1] - from[1]) / run])
}

/// `line` as `wall`, which ends at `point` and runs along `into`, meets it at a mitre with its end
/// `joined`. `None` where it isn't square to `wall` or straight on, or its end is too far off.
fn mitre_partner(
    wall: &WallLine,
    line: &WallLine,
    joined: u32,
    point: [f64; 2],
    into: [f64; 2],
) -> Option<CornerMember> {
    let (joint, beyond) = match joined {
        0 => (line.start, line.end),
        1 => (line.end, line.start),
        _ => return None,
    };
    let away = unit_vector(joint, beyond)?;
    let cosine = into[0] * away[0] + into[1] * away[1];
    let meets = if cosine.abs() <= PERPENDICULAR_EPS {
        Meets::Across
    } else if cosine < -(1.0 - COLLINEAR_EPS) {
        Meets::Along
    } else {
        return None;
    };
    let offset = [joint[0] - point[0], joint[1] - point[1]];
    let x = -(offset[0] * into[0] + offset[1] * into[1]);
    let y = -offset[0] * into[1] + offset[1] * into[0];
    (x.hypot(y) <= wall.thickness_feet + line.thickness_feet).then_some(CornerMember {
        id: line.element_id,
        meets,
        away,
        x,
        y,
        on_line: x.abs() <= CORNER_AGREE_FEET && y.abs() <= CORNER_AGREE_FEET,
        thickness_feet: line.thickness_feet,
        layered: line.layers.len() > 1,
    })
}

/// Where `wall` ends at a mitre that two other walls make: flat at the near face of the one square
/// to it.
fn stops_at_mitre(
    wall: &WallLine,
    pair: [(u32, u32); 2],
    point: [f64; 2],
    into: [f64; 2],
    by_id: &BTreeMap<u32, &WallLine>,
) -> Option<CornerEnd> {
    if wall.layers.len() < 2 {
        return None;
    }
    let [first, second] = pair.map(|(id, joined)| {
        let line = by_id.get(&id)?;
        mitre_partner(wall, line, joined, point, into)
    });
    let across = match (first?, second?) {
        (across, other) | (other, across)
            if across.meets == Meets::Across && other.meets == Meets::Along =>
        {
            across
        }
        _ => return None,
    };
    Some(CornerEnd::Reach {
        reach_feet: across.x - across.thickness_feet / 2.0,
        partner: Some((across.id, false)),
    })
}

/// Whether two ends of a wall are the same.
fn same_end(first: &CornerEnd, second: &CornerEnd) -> bool {
    match (first, second) {
        (CornerEnd::Reach { reach_feet: a, .. }, CornerEnd::Reach { reach_feet: b, .. }) => {
            (a - b).abs() <= CORNER_AGREE_FEET
        }
        (CornerEnd::Mitre(a), CornerEnd::Mitre(b)) => {
            a.len() == b.len()
                && a.iter().zip(b).all(|(a, b)| {
                    a.iter()
                        .zip(b)
                        .all(|(a, b)| (a - b).abs() <= CORNER_AGREE_FEET)
                })
        }
        _ => false,
    }
}

/// The mitre `wall` makes with `other`, square to it: every layer ends on the line through the outer
/// corner, where the two walls' outer faces meet, and the inner one, where the inner faces do. It
/// goes through the point where the two centrelines cross, also where neither ends there (RE-575).
/// Read where both walls have one layer, or the same layers from the outer corner to the inner.
fn mitre_end(
    wall: &WallLine,
    into: [f64; 2],
    other: &CornerMember,
    line: &WallLine,
) -> Option<CornerEnd> {
    if other.meets != Meets::Across || wall.layers.is_empty() {
        return None;
    }
    let half = other.thickness_feet / 2.0;
    let towards = wall.exterior[0] * other.away[0] + wall.exterior[1] * other.away[1];
    if towards.abs() < 0.5 {
        return None;
    }
    // The outer corner is on the side the other wall runs away from.
    let outward = if towards > 0.0 { -1.0 } else { 1.0 };
    if wall.layers.len() == 1 && line.layers.len() == 1 {
        let level = |a: f64, b: f64| (a - b).abs() <= LAYER_JOIN_HEIGHT_EPS_FEET;
        let alike = level(wall.base_feet, line.base_feet) && level(wall.top_feet, line.top_feet);
        return (alike && other.on_line)
            .then(|| CornerEnd::Mitre(vec![[outward * half, -outward * half]]));
    }
    let own_faces_out = towards < 0.0;
    let theirs_faces_out = line.exterior[0] * into[0] + line.exterior[1] * into[1] < 0.0;
    let from_outside = |layers: &[(f64, u32)], exterior_out: bool| -> Vec<(f64, u32)> {
        if exterior_out {
            layers.to_vec()
        } else {
            layers.iter().rev().copied().collect()
        }
    };
    let own = from_outside(&wall.layers, own_faces_out);
    let theirs = from_outside(&line.layers, theirs_faces_out);
    let alike = own.len() == theirs.len()
        && own
            .iter()
            .zip(&theirs)
            .all(|(a, b)| a.1 == b.1 && (a.0 - b.0).abs() <= CORNER_AGREE_FEET);
    if !alike {
        return None;
    }
    let mut at = wall.thickness_feet / 2.0;
    let edges = wall
        .layers
        .iter()
        .map(|(width, _)| {
            let outer = at;
            at -= width;
            [other.x + outward * outer, other.x + outward * at]
        })
        .collect();
    Some(CornerEnd::Mitre(edges))
}

/// How a wall ends over a stretch of its height (RE-556).
#[derive(Debug, Clone, PartialEq)]
pub struct EndStretch {
    /// The stretch's lowest and highest height, model feet.
    pub heights_feet: [f64; 2],
    /// How far past its line's end each layer reaches there, exterior first, feet.
    pub reach_feet: Vec<f64>,
}

/// An end of a wall whose join leaves a wall out ([`left_out_ends`]).
#[derive(Debug, Clone, PartialEq)]
pub struct LeftOutEnd {
    /// The stretches that make up the wall's height, lowest first.
    pub stretches: Vec<EndStretch>,
    /// The perpendicular wall it stops at (false) or runs through (true), where that's one
    /// wall, and the same one wherever any stands.
    pub partner: Option<(u32, bool)>,
}

/// The most stretches a wall's end is read with. One for each wall of a join would do,
/// and a hostile file may list thousands.
pub const END_STRETCHES_MAX: usize = 64;

/// The ends of layered walls whose join's step names a wall it leaves out
/// (`m_omittedTarget`) or, at a corner, joins the body of a strong one
/// ([`NativeEnds::strong`]), by height (RE-556), and those of a joint of three walls or
/// more whose step does neither (RE-565, `in_order`).
///
/// Three walls or more meet at such an end, and Revit's body depends on which of them
/// stand at a height. Where the step leaves a wall out or joins a strong one:
/// - where one layered wall alone makes a corner with this one (`corner_pair`) and none
///   of the strong ones stands, the two end layer by layer ([`layer_reaches`]);
/// - else it stops flat at the near face of the first perpendicular wall that the join
///   lists before it or, where none of those stands and a wall is left out, of the strong
///   ones;
/// - with neither, it ends at the joint where a wall that continues it stands;
/// - where none stands, it's flat as next to it, at the end of its shortest layer where it
///   stops and of its longest where it runs through.
///
/// Curtain walls in the list don't count. An end is left out where a wall in the list or a
/// strong one has no line, meets this one at another angle than a right one or straight on,
/// or where this one would run through a perpendicular wall that several layers of it meet.
pub fn left_out_ends(
    walls: &[WallLine],
    native: &BTreeMap<u32, NativeEnds>,
) -> BTreeMap<u32, [Option<LeftOutEnd>; 2]> {
    let by_id: BTreeMap<u32, &WallLine> =
        walls.iter().map(|wall| (wall.element_id, wall)).collect();
    let mut out = BTreeMap::new();
    for wall in walls {
        let ends = native.get(&wall.element_id);
        if ends.is_none_or(|ends| ends.edited_profile) {
            continue;
        }
        if wall.layers.len() < 2 || wall.layers.len() > CORNER_LAYERS_MAX || wall.tapered {
            continue;
        }
        let read = [0, 1].map(|slot| left_out_end(wall, slot, native, &by_id));
        if read.iter().any(Option::is_some) {
            out.insert(wall.element_id, read);
        }
    }
    out
}

/// A wall of a join, as the wall whose end is read meets it.
struct Met<'a> {
    line: &'a WallLine,
    /// Whether the join lists it before the wall whose end is read.
    before: bool,
    /// How far past the line's end its near face is where it's perpendicular, feet;
    /// `None` where it continues the wall.
    near_feet: Option<f64>,
    /// Plan unit vector along it, away from the joint.
    away: [f64; 2],
    /// Its base and top, model feet.
    heights_feet: [f64; 2],
}

impl<'a> Met<'a> {
    /// `line` as `wall` meets it at `point`, running along `into` from there. `None` at
    /// another angle than a right one or straight on, or too far off.
    fn new(
        wall: &WallLine,
        line: &'a WallLine,
        before: bool,
        point: [f64; 2],
        into: [f64; 2],
    ) -> Option<Self> {
        let along = [line.end[0] - line.start[0], line.end[1] - line.start[1]];
        let run = along[0].hypot(along[1]);
        if !(run.is_finite() && run > 1e-9) || line.layers.is_empty() {
            return None;
        }
        let cosine = ((into[0] * along[0] + into[1] * along[1]) / run).abs();
        let near_feet = if cosine <= PERPENDICULAR_EPS {
            let past = (point[0] - line.start[0]) * into[0] + (point[1] - line.start[1]) * into[1];
            if past.abs() > wall.thickness_feet + line.thickness_feet {
                return None;
            }
            Some(past - line.thickness_feet / 2.0)
        } else if cosine >= 1.0 - COLLINEAR_EPS {
            None
        } else {
            return None;
        };
        let off = |end: [f64; 2]| (end[0] - point[0]).hypot(end[1] - point[1]);
        let sign = if off(line.start) <= off(line.end) {
            1.0
        } else {
            -1.0
        };
        Some(Self {
            line,
            before,
            near_feet,
            away: along.map(|part| sign * part / run),
            heights_feet: [line.base_feet, line.top_feet],
        })
    }
}

/// How a wall ends over a stretch of its height.
struct EndRead {
    /// How far past its line's end each layer reaches, exterior first, feet.
    reach_feet: Vec<f64>,
    /// Whether it runs through the wall it meets.
    through: bool,
    /// The wall square to it that it runs through or stops at, where that's one wall.
    partner: Option<u32>,
    /// Whether nothing known says if the layers end one by one there or all alike.
    unsure: bool,
}

/// Whether each of two walls goes on where the other doesn't, one below and one above, and their
/// layers' functions differ. Of the different ends of such pairs that can be told Revit has
/// eight plain and seven layer by layer, and six and two at joints of three walls or more
/// (RE-565). Where the functions are alike 12 of 17 are layer by layer, and where one wall
/// stands within the other's height 1,614 of 1,668.
fn pass_unlike(wall: &WallLine, own_feet: [f64; 2], met: &Met) -> bool {
    let other = met.line;
    let [below, above] = [0, 1].map(|end| own_feet[end] - met.heights_feet[end]);
    let eps = LAYER_JOIN_HEIGHT_EPS_FEET;
    let passes = (below > eps && above > eps) || (below < -eps && above < -eps);
    let functions = |line: &WallLine| line.layers.iter().map(|(_, f)| *f).collect::<Vec<u32>>();
    let (ours, mut theirs) = (functions(wall), functions(other));
    let alike = ours == theirs || {
        theirs.reverse();
        ours == theirs
    };
    passes && !alike
}

/// How a layered wall ends at a height where `here` stand too, in the order the join lists
/// them, at a butt joint of three walls or more whose step leaves none out (RE-565).
///
/// The first two in that order end as if they were alone, layer by layer where they're square
/// to each other ([`layer_reaches`]) and flush at the joint where one continues the other. A
/// later one stops, flat, at the face of the earlier ones that are square to it. Where those on
/// its two sides have different faces, as two walls in line of different thickness do, each of
/// its layers stops at the one on its side. A pair that nothing says is cleaned layer by layer
/// (`pass_unlike`) is flat too, and `unsure`.
///
/// `None` where nothing before a later one is square to it, where those on one side of it have
/// different faces, or where the first two walls' layers can't be paired up.
fn in_order(wall: &WallLine, own_feet: [f64; 2], here: &[&Met], into: [f64; 2]) -> Option<EndRead> {
    let count = wall.layers.len();
    let before = here.iter().filter(|other| other.before).count();
    if before < 2 {
        let first = here.first()?;
        let through = before == 0;
        let Some(near) = first.near_feet else {
            return Some(EndRead {
                reach_feet: vec![0.0; count],
                through: false,
                partner: None,
                unsure: false,
            });
        };
        let thick = first.line.thickness_feet;
        let place = (first.away, near + thick / 2.0);
        let mut reach_feet = nested_reaches(wall, first.line, place, into, (through, false))?;
        let unsure = pass_unlike(wall, own_feet, first);
        if unsure {
            reach_feet.fill(if through { near + thick } else { near });
        }
        return Some(EndRead {
            reach_feet,
            through,
            partner: Some(first.line.element_id),
            unsure,
        });
    }
    // Over 0 for a plan direction to the left of this wall as it runs away from the joint.
    let side = |[x, y]: [f64; 2]| into[0] * y - into[1] * x;
    // The face of the earlier walls that run to its left, and of those that run to its right.
    let mut faces = [None; 2];
    let mut square = Vec::new();
    for other in here.iter().filter(|other| other.before) {
        let Some(face) = other.near_feet else {
            continue;
        };
        let there: &mut Option<f64> = &mut faces[usize::from(side(other.away) < 0.0)];
        if there.is_some_and(|set| (set - face).abs() > CORNER_AGREE_FEET) {
            return None;
        }
        there.get_or_insert(face);
        square.push(other.line.element_id);
    }
    let [mut left, mut right] = [faces[0].or(faces[1])?, faces[1].or(faces[0])?];
    if (left - right).abs() <= CORNER_AGREE_FEET {
        left = left.min(right);
        right = left;
    }
    let mut edge = wall.thickness_feet / 2.0;
    let reach_feet = wall
        .layers
        .iter()
        .map(|(width, _)| {
            let middle = edge - width / 2.0;
            edge -= width;
            if middle * side(wall.exterior) > 0.0 {
                left
            } else {
                right
            }
        })
        .collect();
    Some(EndRead {
        reach_feet,
        through: false,
        partner: match square[..] {
            [only] => Some(only),
            _ => None,
        },
        unsure: false,
    })
}

/// A stretch of a wall's height as [`left_out_end`] first reads it: its heights, and how
/// far each layer reaches and whether the wall runs through, where a wall stands there.
struct ReadStretch {
    heights_feet: [f64; 2],
    reach: Option<(Vec<f64>, bool)>,
}

impl ReadStretch {
    /// Where the wall's end is flat next to this stretch.
    fn flat(&self) -> Option<f64> {
        let (reaches, through) = self.reach.as_ref()?;
        let pick: fn(f64, f64) -> f64 = if *through { f64::max } else { f64::min };
        reaches.iter().copied().reduce(pick)
    }
}

fn left_out_end(
    wall: &WallLine,
    slot: usize,
    native: &BTreeMap<u32, NativeEnds>,
    by_id: &BTreeMap<u32, &WallLine>,
) -> Option<LeftOutEnd> {
    let ends = native.get(&wall.element_id)?;
    let omitted = ends.omitted[slot];
    if ends.join_types[slot] != Some(0) {
        return None;
    }
    let every_wall = omitted.is_none() && ends.strong[slot].is_empty();
    // At a joint of three walls or more a layer that goes on past its wall is no wall that
    // stands there (RE-565).
    let heights = |line: &WallLine| {
        let own = native.get(&line.element_id).and_then(|ends| ends.own_feet);
        own.filter(|_| every_wall)
            .unwrap_or([line.base_feet, line.top_feet])
    };
    let [base, top] = heights(wall);
    let listed = ends.members[slot].as_ref()?;
    let own = listed.iter().position(|(id, _)| *id == wall.element_id)?;
    let length = (wall.end[0] - wall.start[0]).hypot(wall.end[1] - wall.start[1]);
    if !(length.is_finite() && length > 1e-9) {
        return None;
    }
    let [point, far] = if slot == 0 {
        [wall.start, wall.end]
    } else {
        [wall.end, wall.start]
    };
    let into = [(far[0] - point[0]) / length, (far[1] - point[1]) / length];
    let mut met: Vec<Met<'_>> = Vec::new();
    for (index, (id, end)) in listed.iter().enumerate().filter(|(index, _)| *index != own) {
        let line = *by_id.get(id)?;
        if wall.top_feet.min(line.top_feet) - wall.base_feet.max(line.base_feet) <= JOIN_EPS_FEET {
            continue;
        }
        // A strong wall alone doesn't change a T joint: 3080056 of the concrete office is
        // layered beside one too.
        if *end > 1 && omitted.is_none() {
            return None;
        }
        met.push(Met {
            heights_feet: heights(line),
            ..Met::new(wall, line, index < own, point, into)?
        });
    }
    // Two walls alone are read as a pair ([`butt_joins`]).
    if every_wall && met.len() < 2 {
        return None;
    }
    let mut strong: Vec<Met<'_>> = Vec::new();
    for id in &ends.strong[slot] {
        let line = *by_id.get(id)?;
        if wall.top_feet.min(line.top_feet) - wall.base_feet.max(line.base_feet) > JOIN_EPS_FEET {
            strong.push(Met::new(wall, line, false, point, into)?);
        }
    }
    let mut tops: Vec<f64> = met
        .iter()
        .chain(&strong)
        .flat_map(|other| other.heights_feet)
        .filter(|at| {
            *at > base + LAYER_JOIN_HEIGHT_EPS_FEET && *at < top - LAYER_JOIN_HEIGHT_EPS_FEET
        })
        .collect();
    tops.push(top);
    tops.sort_by(f64::total_cmp);
    tops.dedup_by(|a, b| *a - *b <= LAYER_JOIN_HEIGHT_EPS_FEET);
    if tops.len() > END_STRETCHES_MAX {
        return None;
    }
    let mut read: Vec<ReadStretch> = Vec::with_capacity(tops.len());
    let mut partners: Vec<(u32, bool)> = Vec::new();
    let (mut unsure_feet, mut met_by_one) = (0.0, every_wall);
    let mut from = base;
    for to in tops {
        let middle = (from + to) / 2.0;
        let stands = |line: &WallLine| {
            let [low, high] = heights(line);
            low < middle && middle < high
        };
        let pair = corner_pair(listed, point, |id| by_id.get(&id).copied(), stands)
            .filter(|_| !strong.iter().any(|other| stands(other.line)))
            .and_then(|[first, second]| {
                let through = first == wall.element_id;
                let other = if through { second } else { first };
                let other = met.iter().find(|m| m.line.element_id == other)?;
                (other.near_feet.is_some() && other.line.layers.len() > 1)
                    .then_some((other.line, through))
            });
        let here: Vec<&Met<'_>> = met.iter().filter(|other| stands(other.line)).collect();
        // The strong walls are the ones it stops at only where the list has none.
        let strong_here = || {
            let left_out = omitted.is_some();
            strong
                .iter()
                .filter(move |other| left_out && stands(other.line))
        };
        let strong_face = strong_here()
            .filter_map(|other| Some((other.line.element_id, other.near_feet?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let reach = if every_wall && here.is_empty() {
            None
        } else if every_wall {
            let end = in_order(wall, [base, top], &here, into)?;
            partners.extend(end.partner.map(|other| (other, end.through)));
            met_by_one &= end.partner.is_some();
            unsure_feet += if end.unsure { to - from } else { 0.0 };
            Some((end.reach_feet, end.through))
        } else if let Some((other, through)) = pair {
            partners.push((other.element_id, through));
            let reaches = layer_reaches(wall, other, point, into, through, false)?;
            Some((reaches, through))
        } else if let Some((other, near)) = here
            .iter()
            .filter(|other| other.before)
            .find_map(|other| Some((other, other.near_feet?)))
        {
            partners.push((other.line.element_id, false));
            Some((vec![near; wall.layers.len()], false))
        } else if let Some((other, near)) = strong_face {
            partners.push((other, false));
            Some((vec![near; wall.layers.len()], false))
        } else {
            match here.first().copied().or_else(|| strong_here().next()) {
                None => None,
                Some(first) if first.near_feet.is_none() => {
                    Some((vec![0.0; wall.layers.len()], false))
                }
                Some(_) => return None,
            }
        };
        read.push(ReadStretch {
            heights_feet: [from, to],
            reach,
        });
        from = to;
    }
    // An end is left alone where nothing says how to read most of its height.
    if unsure_feet > (top - base) / 2.0 {
        return None;
    }
    // What goes on past the wall ends as it does just inside it.
    if let Some(lowest) = read.first_mut() {
        lowest.heights_feet[0] = wall.base_feet;
    }
    if let Some(highest) = read.last_mut() {
        highest.heights_feet[1] = wall.top_feet;
    }
    let mut stretches: Vec<EndStretch> = Vec::with_capacity(read.len());
    for (index, stretch) in read.iter().enumerate() {
        let reach_feet = match &stretch.reach {
            Some((reaches, _)) => reaches.clone(),
            None => {
                let below = read[..index].iter().rev().find_map(ReadStretch::flat);
                let above = read[index..].iter().find_map(ReadStretch::flat);
                let flat = match (below, above) {
                    (Some(a), Some(b)) if (a - b).abs() > CORNER_AGREE_FEET => return None,
                    (a, b) => a.or(b)?,
                };
                vec![flat; wall.layers.len()]
            }
        };
        match stretches.last_mut() {
            Some(last) if last.reach_feet == reach_feet => {
                last.heights_feet[1] = stretch.heights_feet[1];
            }
            _ => stretches.push(EndStretch {
                heights_feet: stretch.heights_feet,
                reach_feet,
            }),
        }
    }
    partners.sort_unstable();
    partners.dedup();
    let partner = match partners[..] {
        [only] if stretches.len() == 1 || met_by_one => Some(only),
        _ => None,
    };
    Some(LeftOutEnd { stretches, partner })
}
