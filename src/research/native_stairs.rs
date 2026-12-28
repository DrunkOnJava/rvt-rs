//! A stair run's sketch and type on Revit 2016 to 2023, 2025, 2026 and 2027,
//! read by member name from its native records (#357). The older saves keep
//! the same stair, run, tread and run-type records as the 2024 save, whose
//! byte anchors they lack (#1158).
//!
//! RE-47 and RE-92 read a run's riser height, tread depth, riser count and
//! ends from byte anchors measured on Revit 2024, and none of them is found
//! on Revit 2025. The run's native record names them instead:
//!
//! - `StairsRun`: `m_actualRunWidth`, `m_bottomElevation`,
//!   `m_beginWithRiser` and `m_endWithRiser`;
//! - one `StairsTreadInfo` per tread: `m_origin`, where the tread's own
//!   riser meets the run's centre line, at the riser's top; `m_actDepth`;
//!   `m_runDirProj`, the plan direction the run climbs in; `m_riserDir`,
//!   along the riser; and `m_runType`, 0 for a straight run;
//! - the `StairsRunType` of the run's own type, which its native record does
//!   not name: the caller reads it from the run's element record, the one
//!   `OST_StairsRuns` type definition its reference list names (RE-28), as
//!   on Revit 2024. That is the type Revit's export gives the flight on all
//!   five R2025 stair models and all 35 runs of each BIM4LCA office file
//!   (RE-217): `m_treadThickness`, `m_riserThickness`,
//!   `m_nosingLength`, `m_structuralDepth`, `m_hasMonolithicSupport`,
//!   `m_hasTread`, `m_hasRiser`, `m_riserIsSlanted` and
//!   `m_riserTreadConnection` (1: the tread runs under the riser, Revit's
//!   `RiserToTreadConnectionOption.TreadUnderRiser`).
//!
//! These give [`crate::partition_stairs::RunSketch`] and
//! [`crate::partition_stairs::RunType`], which RE-92 draws the run from. A
//! run that is not straight, does not begin with a riser, or whose treads
//! do not share one depth, one riser height and one direction is left out.
//!
//! A landing's top is its `StairsLanding.m_baseElevation`, and a monolithic
//! landing type's thickness its `StairsLandingType.m_thickness`
//! ([`native_landings`], #824). A landing that is not monolithic and whose
//! type takes its tread from its runs is its outline's `CurveLoop`, arcs and
//! all, one tread of its runs' type thick ([`native_tread_landings`]).
//!
//! A run's treads all give one `m_runType`, which names the flight's
//! predefined type in Revit's export ([`native_run_shapes`], #323), 2 only
//! where the treads also lie about one centre (#2046). A spiral
//! run's treads give the spiral's centre and each tread's radii and angles
//! ([`native_spiral_runs`], #357).
//!
//! A stair's, a run's and a stringer's type, its name and the family Revit's
//! export names it after come from the same records on Revit 2025
//! ([`native_stair_parts`], #323), where RE-65's byte anchors are absent.

use std::collections::{BTreeMap, BTreeSet};

use crate::graph_value::Fv;

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::{agree, finite_triple, identifier_u64};
use crate::native_multistory_stairs as multistory;
use crate::partition_stairs::{RunSketch, RunType};

/// Releases these records are measured on: the R2025 stair models (#357);
/// Revit 2026 and 2027 against the same Autodesk samples saved by an earlier
/// release (RE-341): `rac_basic`'s and `rac_advanced`'s runs are their
/// 2025 saves', element for element. Revit 2016 to 2023's `rac_basic` saves
/// hold the same `StairsElement` and `StairsRun` counts and riser, tread and
/// run-type records as its 2024 save (#1158).
pub const NATIVE_RUN_REVIT_VERSIONS: &[u32] = &[
    2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023, 2025, 2026, 2027,
];

/// How closely a run's treads must agree with each other, feet.
pub const NATIVE_RUN_TOLERANCE_FEET: f64 = 1e-6;

/// A run's sketch, its type and how it ends, from its native records.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeRun {
    pub sketch: RunSketch,
    pub run_type: RunType,
    pub riser_height_feet: f64,
    pub end_with_riser: Option<bool>,
    pub type_id: u64,
}

fn number(v: &Fv, name: &str) -> Option<f64> {
    v.get(name)?.as_f64().filter(|x| x.is_finite())
}

fn flag(v: &Fv, name: &str) -> Option<bool> {
    v.get(name)?.as_bool()
}

fn point(v: &Fv, name: &str) -> Option<[f64; 3]> {
    finite_triple(v.get(name)?)
}

fn unit_plan(p: [f64; 3]) -> Option<[f64; 2]> {
    let length = p[0].hypot(p[1]);
    (length > 0.5 && p[2].abs() <= NATIVE_RUN_TOLERANCE_FEET)
        .then_some([p[0] / length, p[1] / length])
}

fn run_type(fields: &Fv, name: Option<String>) -> Option<RunType> {
    Some(RunType {
        structural_depth_feet: number(fields, "m_structuralDepth")?,
        tread_thickness_feet: number(fields, "m_treadThickness")?,
        riser_thickness_feet: number(fields, "m_riserThickness")?,
        nosing_length_feet: number(fields, "m_nosingLength")?,
        monolithic: flag(fields, "m_hasMonolithicSupport")?,
        treads: flag(fields, "m_hasTread")?,
        risers: flag(fields, "m_hasRiser")?,
        slanted_risers: flag(fields, "m_riserIsSlanted")?,
        tread_under_riser: fields.get("m_riserTreadConnection")?.as_i64()? == 1,
        name,
    })
}

/// Where the run's underside is cut ([`RunSketch::base_cut_feet`]): at its
/// `m_extendBelowBase` below its base where it starts at its stair's base
/// (`m_baseRiserIndex` 0), not at all where it starts on a landing. On the
/// BIM4LCA office the five flights at their stair's base with no extension
/// are cut at the base, as RE-92 draws them; those 300 mm extended
/// (`m_extendBelowBase` -0.98425 ft) and those that start on a landing run
/// their underside on to their first riser line (#357).
fn base_cut(run: &Fv) -> Option<Option<f64>> {
    Some(match run.get("m_baseRiserIndex")?.as_i64()? {
        0 => Some(number(run, "m_extendBelowBase")?),
        _ => None,
    })
}

/// Each run in `runs` whose native `StairsRun` record gives where its
/// underside is cut ([`RunSketch::base_cut_feet`]: at its
/// `m_extendBelowBase` where `m_baseRiserIndex` is 0, not at all otherwise),
/// for runs drawn from their byte anchors (RE-52), whose sketch does not
/// carry it.
pub fn native_run_base_cuts(
    rf: &mut RevitFile,
    runs: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, Option<f64>>> {
    if runs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = Options {
        selected_ids: runs.clone(),
        value_source: Some("stair_run_base_cuts"),
        ..Options::default()
    };
    let mut out = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() != Some("StairsRun") {
            return Ok(());
        }
        let Some(root) = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first())
        else {
            return Ok(());
        };
        if let Some(cut) = base_cut(&root.fields) {
            out.insert(record.identity.element_id, cut);
        }
        Ok(())
    })?;
    // A selected record that gave no cut is not a source of one (#1368).
    for run in runs.iter().filter(|run| !out.contains_key(*run)) {
        if let Ok(run) = u32::try_from(*run) {
            rf.forget_value_source(run, "stair_run_base_cuts");
        }
    }
    Ok(out)
}

/// The run's sketch and riser height from its root and its treads, in
/// climbing order.
fn sketch(run: &Fv, treads: &[Fv]) -> Option<(RunSketch, f64)> {
    if !flag(run, "m_beginWithRiser")? {
        return None;
    }
    let width = number(run, "m_actualRunWidth").filter(|w| *w > 0.0)?;
    let base = number(run, "m_bottomElevation")?;
    let first = treads.first()?;
    let climb = unit_plan(point(first, "m_runDirProj")?)?;
    let across = unit_plan(point(first, "m_riserDir")?)?;
    if (climb[0] * across[0] + climb[1] * across[1]).abs() > NATIVE_RUN_TOLERANCE_FEET {
        return None;
    }
    let depth = number(first, "m_actDepth").filter(|d| *d > 0.0)?;
    let o0 = point(first, "m_origin")?;
    let height = o0[2] - base;
    if !(height.is_finite() && height > 0.0) {
        return None;
    }
    let origin = [
        o0[0] - across[0] * width / 2.0,
        o0[1] - across[1] * width / 2.0,
        base,
    ];
    let mut risers = Vec::with_capacity(treads.len() + 1);
    for (k, tread) in treads.iter().enumerate() {
        let o = point(tread, "m_origin")?;
        let direction = unit_plan(point(tread, "m_runDirProj")?)?;
        let same_direction = direction
            .iter()
            .zip(climb)
            .all(|(a, b)| (a - b).abs() <= NATIVE_RUN_TOLERANCE_FEET);
        let along = (o[0] - origin[0]) * climb[0] + (o[1] - origin[1]) * climb[1];
        let side = (o[0] - origin[0]) * across[0] + (o[1] - origin[1]) * across[1];
        let consistent = tread.get("m_runType")?.as_i64()? == 0
            && same_direction
            && (number(tread, "m_actDepth")? - depth).abs() <= NATIVE_RUN_TOLERANCE_FEET
            && (along - depth * k as f64).abs() <= NATIVE_RUN_TOLERANCE_FEET * (k as f64 + 1.0)
            && (side - width / 2.0).abs() <= NATIVE_RUN_TOLERANCE_FEET
            && (o[2] - base - height * (k as f64 + 1.0)).abs()
                <= NATIVE_RUN_TOLERANCE_FEET * (k as f64 + 1.0);
        if !consistent {
            return None;
        }
        risers.push(along);
    }
    risers.push(depth * treads.len() as f64);
    Some((
        RunSketch {
            origin,
            climb,
            across,
            width_feet: width,
            risers,
            base_cut_feet: base_cut(run)?,
        },
        height,
    ))
}

/// Releases a run's shape is measured on: the BIM4LCA office (2024) and
/// the R2025 stair models (#323); Revit 2026 and 2027 against the same
/// Autodesk samples saved by an earlier release (RE-341).
pub const NATIVE_RUN_SHAPE_REVIT_VERSIONS: &[u32] = &[2024, 2025, 2026, 2027];

/// The `IfcStairFlightTypeEnum` value Revit's export writes for a run whose
/// treads' `m_runType` is `run_type`: `STRAIGHT` for 0 and `SPIRAL` for 2,
/// the two values measured (#323). [`native_run_shapes`] gives 2 only for a
/// run whose treads lie about one centre (#2046).
pub fn flight_predefined_type(run_type: i64) -> Option<&'static str> {
    match run_type {
        0 => Some("STRAIGHT"),
        2 => Some("SPIRAL"),
        _ => None,
    }
}

/// A run's shape and path, from its native records (#323).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunShape {
    /// The `m_runType` every one of its treads gives: 0 on a straight run,
    /// 2 on a spiral one, whose treads lie about one centre (#2046).
    pub run_type: i64,
    /// The plan direction it climbs in, its first tread's `m_runDirProj`.
    pub direction: Option<[f64; 2]>,
}

/// Each run in `runs` whose native `StairsTreadInfo` records all give one
/// `m_runType`, with that value and its climb direction (#323). A run whose
/// treads all give 2 is left out unless they lie about one centre as a spiral
/// run's do (#2046).
pub fn native_run_shapes(
    rf: &mut RevitFile,
    runs: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, RunShape>> {
    Ok(native_run_reads(rf, runs)?.shapes)
}

/// The run cell class of a sketched run (#2110): a `StairsRun` record's
/// graph holds one run cell, whose class is the run's style
/// (`StairsStraightRunCell`, `StairsSpiralRunCell`, `StairsSketchedRunCell`
/// or `StairsWinderRunCell`). On the 15 models with a Revit export that hold
/// stairs, every run with a straight cell is a `STRAIGHT` flight, every one
/// with a spiral cell `SPIRAL` (5), and every one with a sketched cell
/// `NOTDEFINED` (the BIM4LCA timber office's 2, as built and at permit;
/// Measure 47638192794, RE-217 §14). revit-ifc's
/// `StairsExporter.GetValidatedStairFlightType` names a flight by its run's
/// style, parsed into its IFC4 `IfcStairFlightTypeEnum`, which has no member
/// for `Sketched`, so a sketched run is `NOTDEFINED` (CLEANROOM.md source 5).
pub const SKETCHED_RUN_CELL: &str = "StairsSketchedRunCell";

/// What [`native_run_reads`] reads in its one pass over a file's stair runs.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct RunReads {
    /// The shapes [`native_run_shapes`] gives, by run.
    pub shapes: BTreeMap<u64, RunShape>,
    /// The runs in the selection whose graph holds one run cell, a
    /// [`SKETCHED_RUN_CELL`].
    pub sketched: BTreeSet<u64>,
    /// Every run record of the file, by the stair its `m_stairsId` names,
    /// with the number of segments of its path (`m_oPathSegments`) where its
    /// one run cell is a [`SKETCHED_RUN_CELL`], else `None` (#2110). On all
    /// 91 stairs with flights of the 15 models with a Revit export that hold
    /// stairs, the runs naming a stair are the flights Revit's export
    /// aggregates under it, by Tag (`tools/re/stair_runs_vs_ifc.py`, Measure
    /// 47678154339); a stair's own record does not list its runs
    /// (`m_runsAndLandings` is empty on all 103 read).
    pub runs_of_stair: BTreeMap<u64, BTreeMap<u64, Option<usize>>>,
}

/// [`native_run_shapes`], the runs in `runs` whose graph holds one run cell,
/// a [`SKETCHED_RUN_CELL`], and every run record's stair and path segments
/// ([`RunReads::runs_of_stair`]), read in the same pass.
pub fn native_run_reads(rf: &mut RevitFile, runs: &BTreeSet<u64>) -> anyhow::Result<RunReads> {
    let mut reads = RunReads::default();
    if runs.is_empty() {
        return Ok(reads);
    }
    let options = Options {
        selected_ids: runs.clone(),
        // Every run record, not only the decoded ones: revit-ifc types a stair
        // from all of its runs (#2110).
        selected_classes: ["StairsRun".to_string()].into(),
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() != Some("StairsRun") {
            return Ok(());
        }
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let cells: Vec<&str> = graph
            .objects
            .iter()
            .filter(|o| o.class_name.ends_with("RunCell"))
            .map(|o| o.class_name.as_str())
            .collect();
        let sketched_cell = cells == [SKETCHED_RUN_CELL];
        if let Some(stair) = graph
            .objects
            .first()
            .and_then(|root| element_id(&root.fields, "m_stairsId"))
        {
            let segments = graph
                .objects
                .iter()
                .find(|o| sketched_cell && o.class_name == SKETCHED_RUN_CELL)
                .and_then(|cell| cell.fields.get("m_oPathSegments"))
                .and_then(Fv::as_array)
                .map(<[Fv]>::len);
            reads
                .runs_of_stair
                .entry(stair)
                .or_default()
                .insert(record.identity.element_id, segments);
        }
        if !runs.contains(&record.identity.element_id) {
            return Ok(());
        }
        if sketched_cell {
            reads.sketched.insert(record.identity.element_id);
        }
        let treads: Vec<&Fv> = graph
            .objects
            .iter()
            .filter(|o| o.class_name == "StairsTreadInfo")
            .map(|o| &o.fields)
            .collect();
        let shapes: BTreeSet<Option<i64>> = treads
            .iter()
            .map(|t| t.get("m_runType").and_then(Fv::as_i64))
            .collect();
        if let [Some(run_type)] = shapes.into_iter().collect::<Vec<_>>().as_slice() {
            // Treads that all give 2 do not make a spiral run (#2046): on a
            // Revit 2027 model with no spiral run, Revit's export does not call
            // three such runs spiral (their flights' types are `USERDEFINED`
            // with an `ElementType` of `NOTDEFINED`), as revit-ifc's
            // `StairsExporter.GetValidatedStairFlightType` gives `NOTDEFINED`
            // for a run whose style is not Straight, Spiral or Winder
            // (CLEANROOM.md source 5).
            // Such a run is a spiral only where its treads lie about one centre
            // as a spiral run's do ([`spiral`]), and its shape is left out
            // otherwise.
            if *run_type == 2 {
                let mut ordered: Vec<(i64, Fv)> = graph
                    .objects
                    .iter()
                    .filter(|o| o.class_name == "StairsTreadInfo")
                    .map(|o| {
                        let index = o.fields["m_startRiser"]["m_specifiedIdx"]
                            .as_i64()
                            .unwrap_or(i64::MAX);
                        (index, o.fields.clone())
                    })
                    .collect();
                ordered.sort_by_key(|(index, _)| *index);
                let ordered: Vec<Fv> = ordered.into_iter().map(|(_, tread)| tread).collect();
                let spiral_run = graph
                    .objects
                    .first()
                    .and_then(|root| spiral(&root.fields, &ordered));
                if spiral_run.is_none() {
                    return Ok(());
                }
            }
            reads.shapes.insert(
                record.identity.element_id,
                RunShape {
                    run_type: *run_type,
                    direction: treads
                        .first()
                        .and_then(|t| point(t, "m_runDirProj"))
                        .and_then(unit_plan),
                },
            );
        }
        Ok(())
    })?;
    Ok(reads)
}

/// The `IfcStairTypeEnum` values [`stair_predefined_type`] gives.
pub const STAIR_TYPES: &[&str] = &[
    "SPIRAL_STAIR",
    "STRAIGHT_RUN_STAIR",
    "TWO_STRAIGHT_RUN_STAIR",
    "QUARTER_TURN_STAIR",
    "HALF_TURN_STAIR",
    "DOUBLE_RETURN_STAIR",
    "THREE_QUARTER_TURN_STAIR",
];

/// The `IfcStairTypeEnum` value Revit's export gives a stair from its runs,
/// in ElementId order, and its number of landings, as revit-ifc's
/// `StairsExporter.GetValidatedStairType` decides it (CLEANROOM.md source
/// 5): a stair with a spiral run is `SPIRAL_STAIR`; one straight run is
/// `STRAIGHT_RUN_STAIR`; two straight runs and one landing are
/// `TWO_STRAIGHT_RUN_STAIR`, `QUARTER_TURN_STAIR` or `HALF_TURN_STAIR` as
/// the second climbs the same way as the first, square to it or back;
/// three straight runs each square to the one before, with two landings,
/// are `DOUBLE_RETURN_STAIR`; four such runs and three landings are
/// `THREE_QUARTER_TURN_STAIR`. revit-ifc calls three runs
/// `DOUBLE_RETURN_STAIR` only where two of their flight paths start at one
/// height, else `TWO_QUARTER_TURN_STAIR`; Revit's export writes
/// `DOUBLE_RETURN_STAIR` for all ten of the BIM4LCA office's such stairs,
/// whose runs start at three heights each, so a run's path does not start
/// at its own bottom, and the test always holds there. `None` for any
/// other stair, and for one with a run that is neither straight nor spiral
/// (winders and sketched runs are not measured), which Revit writes
/// `.NOTDEFINED.`.
pub fn stair_predefined_type(runs: &[RunShape], landings: usize) -> Option<&'static str> {
    const EPS: f64 = 1e-6;
    if runs.is_empty()
        || runs
            .iter()
            .any(|run| run.run_type != 0 && run.run_type != 2)
    {
        return None;
    }
    if runs.iter().any(|run| run.run_type == 2) {
        return Some("SPIRAL_STAIR");
    }
    let directions: Vec<[f64; 2]> = runs
        .iter()
        .map(|run| run.direction)
        .collect::<Option<_>>()?;
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let square = |pairs: &[[f64; 2]]| pairs.windows(2).all(|w| dot(w[0], w[1]).abs() <= EPS);
    match (directions.as_slice(), landings) {
        ([_], _) => Some("STRAIGHT_RUN_STAIR"),
        ([a, b], 1) => {
            let d = dot(*a, *b);
            if (d - 1.0).abs() <= EPS {
                Some("TWO_STRAIGHT_RUN_STAIR")
            } else if d.abs() <= EPS {
                Some("QUARTER_TURN_STAIR")
            } else if (d + 1.0).abs() <= EPS {
                Some("HALF_TURN_STAIR")
            } else {
                None
            }
        }
        ([_, _, _], 2) if square(&directions) => Some("DOUBLE_RETURN_STAIR"),
        ([_, _, _, _], 3) if square(&directions) => Some("THREE_QUARTER_TURN_STAIR"),
        _ => None,
    }
}

/// The run types, and each run's `StairsRun` fields with its treads'
/// `StairsTreadInfo` and path segments' `StairsRunInfo` fields in riser
/// order, of the runs in `runs` and their types.
type RunGraphs = (
    BTreeMap<u64, RunType>,
    BTreeMap<u64, (Fv, Vec<Fv>, Vec<Fv>)>,
);

fn run_graphs(rf: &mut RevitFile, runs: &BTreeMap<u64, u64>) -> anyhow::Result<RunGraphs> {
    let options = Options {
        selected_ids: runs.keys().chain(runs.values()).copied().collect(),
        value_source: Some("native_run"),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut types: BTreeMap<u64, RunType> = BTreeMap::new();
    let mut found: BTreeMap<u64, (Fv, Vec<Fv>, Vec<Fv>)> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "StairsRunType" => {
                let name = graph
                    .objects
                    .iter()
                    .find(|o| o.class_name == "SymbolInfo")
                    .and_then(|o| o.fields.get("m_name")?.as_str().map(String::from));
                if let Some(run_type) = run_type(&root.fields, name) {
                    types.insert(id, run_type);
                }
            }
            "StairsRun" if runs.contains_key(&id) => {
                let mut treads: Vec<(i64, Fv)> = graph
                    .objects
                    .iter()
                    .filter(|o| o.class_name == "StairsTreadInfo")
                    .map(|o| {
                        let index = o.fields["m_startRiser"]["m_specifiedIdx"]
                            .as_i64()
                            .unwrap_or(i64::MAX);
                        (index, o.fields.clone())
                    })
                    .collect();
                treads.sort_by_key(|(index, _)| *index);
                let mut infos: Vec<(i64, Fv)> = graph
                    .objects
                    .iter()
                    .filter(|o| o.class_name == "StairsRunInfo")
                    .map(|o| {
                        let index = o.fields["m_firstRiser"].as_i64().unwrap_or(i64::MAX);
                        (index, o.fields.clone())
                    })
                    .collect();
                infos.sort_by_key(|(index, _)| *index);
                found.insert(
                    id,
                    (
                        root.fields.clone(),
                        treads.into_iter().map(|(_, t)| t).collect(),
                        infos.into_iter().map(|(_, info)| info).collect(),
                    ),
                );
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok((types, found))
}

/// Each run in `runs`, keyed by its id with its own run type's id, whose
/// native records give its sketch and whose type's record gives its
/// construction.
pub fn native_runs(
    rf: &mut RevitFile,
    runs: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, NativeRun>> {
    if runs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (types, found) = run_graphs(rf, runs)?;
    let drawn: BTreeMap<u64, NativeRun> = found
        .into_iter()
        .filter_map(|(id, (run, treads, _infos))| {
            let type_id = runs[&id];
            let run_type = types.get(&type_id)?.clone();
            let (sketch, riser_height_feet) = sketch(&run, &treads)?;
            Some((
                id,
                NativeRun {
                    sketch,
                    run_type,
                    riser_height_feet,
                    end_with_riser: flag(&run, "m_endWithRiser"),
                    type_id,
                },
            ))
        })
        .collect();
    note_run_types(rf, drawn.iter().map(|(id, run)| (*id, run.type_id)));
    Ok(drawn)
}

/// The plan length of a run's stairs path, feet, from its `StairsRunInfo`
/// path segments: the run's left boundary offset half `m_actualRunWidth`
/// into the run and mitred where the offset boundary turns. Revit's
/// `StairsRun.GetStairsPath().GetExactLength()` is the length revit-ifc's
/// `LengthCalculator` exports for a flight (`RE-648`).
fn stairs_path_length(run: &Fv, infos: &[Fv]) -> Option<f64> {
    let width = number(run, "m_actualRunWidth").filter(|w| *w > 0.0)?;
    let base = run.get("m_baseRiserIndex")?.as_i64()?;
    let ordered = run.get("m_orderedRisers")?.as_array()?;
    let expected_last = base.checked_add(i64::try_from(ordered.len()).ok()?)?;
    let mut left: Vec<[f64; 2]> = Vec::with_capacity(infos.len() + 1);
    let mut next = base;
    for (index, info) in infos.iter().enumerate() {
        let first = info.get("m_firstRiser")?.as_i64()?;
        let last = info.get("m_lastRiser")?.as_i64()?;
        if first != next || last <= first {
            return None;
        }
        next = last;
        let start = info.get("m_startLineEnds")?.as_array()?;
        if start.len() != 2 {
            return None;
        }
        let p = finite_triple(&start[0])?;
        let q = finite_triple(&start[1])?;
        let p = [p[0], p[1]];
        let across = [q[0] - p[0], q[1] - p[1]];
        let across_len = across[0].hypot(across[1]);
        if across_len <= NATIVE_RUN_TOLERANCE_FEET {
            return None;
        }
        // The first endpoint of a riser line is the left one: walking up the
        // run, the line runs from the left side to the right.
        if let Some(climb) = point(info, "m_runDirProj").and_then(unit_plan) {
            let left_normal = [-climb[1], climb[0]];
            if across[0] * left_normal[0] + across[1] * left_normal[1] >= 0.0 {
                return None;
            }
        }
        left.push(p);
        if index + 1 == infos.len() {
            let end = info.get("m_endLineEnds")?.as_array()?;
            if end.len() != 2 {
                return None;
            }
            let e = finite_triple(&end[0])?;
            let risers = (last - first) as f64;
            // `m_endLineEnds` is the end line of the segment's first tread.
            // A straight segment of several treads repeats that tread; a
            // winding segment with more than one tread has no straight
            // offset we can measure here.
            if risers > 1.0 && info.get("m_runType")?.as_i64()? != 0 {
                return None;
            }
            let delta = [e[0] - p[0], e[1] - p[1]];
            if delta[0].hypot(delta[1]) <= NATIVE_RUN_TOLERANCE_FEET {
                return None;
            }
            left.push([p[0] + delta[0] * risers, p[1] + delta[1] * risers]);
        }
    }
    if next != expected_last {
        return None;
    }
    let cross = |u: [f64; 2], v: [f64; 2]| u[0] * v[1] - u[1] * v[0];
    let close =
        |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) <= NATIVE_RUN_TOLERANCE_FEET;
    // Drop repeated and same-direction collinear boundary points: only the
    // turns define the offset path's mitred corners.
    let mut corners: Vec<[f64; 2]> = Vec::with_capacity(left.len());
    for p in left {
        if corners.last().is_some_and(|q| close(*q, p)) {
            continue;
        }
        while corners.len() >= 2 {
            let a = corners[corners.len() - 2];
            let b = corners[corners.len() - 1];
            let u = [b[0] - a[0], b[1] - a[1]];
            let v = [p[0] - b[0], p[1] - b[1]];
            let lu = u[0].hypot(u[1]);
            let lv = v[0].hypot(v[1]);
            if lu <= NATIVE_RUN_TOLERANCE_FEET || lv <= NATIVE_RUN_TOLERANCE_FEET {
                return None;
            }
            let turn = cross(u, v) / (lu * lv);
            let dot = (u[0] * v[0] + u[1] * v[1]) / (lu * lv);
            if turn.abs() <= 1e-7 {
                if dot > 0.0 {
                    corners.pop();
                } else {
                    return None;
                }
            } else {
                break;
            }
        }
        corners.push(p);
    }
    if corners.len() < 2 {
        return None;
    }
    let mut edges: Vec<([f64; 2], [f64; 2])> = Vec::with_capacity(corners.len() - 1);
    for step in corners.windows(2) {
        let d = [step[1][0] - step[0][0], step[1][1] - step[0][1]];
        let length = d[0].hypot(d[1]);
        if length <= NATIVE_RUN_TOLERANCE_FEET {
            return None;
        }
        edges.push(([d[0] / length, d[1] / length], step[0]));
    }
    let normals: Vec<[f64; 2]> = edges.iter().map(|(d, _)| [d[1], -d[0]]).collect();
    let half = width / 2.0;
    let offset = |p: [f64; 2], n: [f64; 2]| [p[0] + n[0] * half, p[1] + n[1] * half];
    let first_normal = *normals.first()?;
    let mut path: Vec<[f64; 2]> = Vec::with_capacity(edges.len() + 1);
    path.push(offset(corners[0], first_normal));
    for index in 1..corners.len() - 1 {
        let u = edges[index - 1].0;
        let v = edges[index].0;
        let denominator = cross(u, v);
        if denominator.abs() <= 1e-9 {
            return None;
        }
        let a = offset(corners[index - 1], normals[index - 1]);
        let b = offset(corners[index], normals[index]);
        let diff = [b[0] - a[0], b[1] - a[1]];
        let t = cross(diff, v) / denominator;
        let p = [a[0] + t * u[0], a[1] + t * u[1]];
        if !(p[0].is_finite() && p[1].is_finite()) {
            return None;
        }
        path.push(p);
    }
    let last = *corners.last()?;
    let last_normal = *normals.last()?;
    path.push(offset(last, last_normal));
    let mut length = 0.0;
    for step in path.windows(2) {
        length += (step[1][0] - step[0][0]).hypot(step[1][1] - step[0][1]);
    }
    (length.is_finite() && length > NATIVE_RUN_TOLERANCE_FEET).then_some(length)
}

/// A saved run's stairs-path length and its type's nosing length, feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NativeRunLength {
    pub length_feet: f64,
    pub nosing_length_feet: f64,
}

/// The length of each run's stairs path and its type's nosing, for the runs
/// in `runs` (run id to run-type id) whose native records give them
/// (`stairs_path_length`). Straight runs and winders are both measured;
/// a run whose path is not a straight-line offset or whose run type is not
/// found is left out. RE-648 reads the winder `665560` of `rac_basic` at
/// 6518.8 mm, the same length Revit 2017 and 2024 export.
pub fn native_run_lengths(
    rf: &mut RevitFile,
    runs: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, NativeRunLength>> {
    if runs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (types, found) = run_graphs(rf, runs)?;
    let mut out = BTreeMap::new();
    for (id, (run, _treads, infos)) in found {
        let Some(type_id) = runs.get(&id) else {
            continue;
        };
        let Some(run_type) = types.get(type_id) else {
            continue;
        };
        let Some(length_feet) = stairs_path_length(&run, &infos) else {
            continue;
        };
        out.insert(
            id,
            NativeRunLength {
                length_feet,
                nosing_length_feet: run_type.nosing_length_feet,
            },
        );
    }
    note_run_types(rf, out.keys().map(|id| (*id, runs[id])));
    Ok(out)
}

/// The run type's construction is the type's record's: a source of the run
/// as well as the run's own record (#1368). `runs` are each drawn run's id
/// and its run type's.
fn note_run_types(rf: &mut RevitFile, runs: impl Iterator<Item = (u64, u64)>) {
    for (id, type_id) in runs {
        if let (Ok(run_id), Ok(type_id)) = (u32::try_from(id), u32::try_from(type_id)) {
            rf.attribute_value_source(type_id, "native_run", run_id, "native_run_type");
        }
    }
}

/// A stair's actual number of risers, riser height and tread depth, feet:
/// its `StairsElement`'s `m_actualNumberOfRisers`, `m_actualRiserHeight`
/// and `m_actualTreadDepth`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NativeStairCounts {
    pub risers: i64,
    pub riser_height_feet: f64,
    pub tread_depth_feet: f64,
}

/// A run's stair (`m_stairsId`), its risers (the number of
/// `m_orderedRisers`; `m_topRiserIndex` less `m_baseRiserIndex` when that
/// list is empty), its riser height (its height, `m_topElevation` less
/// `m_bottomElevation` feet, over `m_topRiserIndex` less
/// `m_baseRiserIndex`) and whether it begins and ends with a riser. The top
/// riser index can overcount the ordered risers: on the 665560 winder of
/// rac_basic it is 17 while the ordered risers and both Revit exports'
/// counts are 16 (RE-648); the riser height stays the height over the 17
/// index steps, 187.5 mm, as Revit exports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NativeRunCounts {
    pub stair: u64,
    pub risers: i64,
    pub riser_height_feet: f64,
    pub begin_with_riser: bool,
    pub end_with_riser: bool,
}

/// The counts of each stair in `stairs` and each run in `runs` from their
/// native records, in one pass. They give the `Pset_StairCommon` and
/// `Pset_StairFlightCommon` values Revit's export writes, as revit-ifc's
/// calculators take them (CLEANROOM.md source 5): a stair's actual risers,
/// riser height and tread depth; a run's ordered risers, its height over
/// those risers and its stair's tread depth. On Revit 2016 to 2023 saves
/// they are read for the native counts and lengths (`RE-648`).
pub fn native_stair_counts(
    rf: &mut RevitFile,
    stairs: &BTreeSet<u64>,
    runs: &BTreeSet<u64>,
) -> anyhow::Result<(
    BTreeMap<u64, NativeStairCounts>,
    BTreeMap<u64, NativeRunCounts>,
)> {
    let mut stair_counts = BTreeMap::new();
    let mut run_counts = BTreeMap::new();
    if stairs.is_empty() && runs.is_empty() {
        return Ok((stair_counts, run_counts));
    }
    let options = Options {
        selected_ids: stairs.union(runs).copied().collect(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(root)) = (
            record.class_name.as_deref(),
            record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first()),
        ) else {
            return Ok(());
        };
        let fields = &root.fields;
        let id = record.identity.element_id;
        match class {
            "StairsElement" if stairs.contains(&id) => {
                if let (Some(risers), Some(riser_height_feet), Some(tread_depth_feet)) = (
                    fields.get("m_actualNumberOfRisers").and_then(Fv::as_i64),
                    number(fields, "m_actualRiserHeight").filter(|h| *h > 0.0),
                    number(fields, "m_actualTreadDepth").filter(|d| *d > 0.0),
                ) {
                    stair_counts.insert(
                        id,
                        NativeStairCounts {
                            risers,
                            riser_height_feet,
                            tread_depth_feet,
                        },
                    );
                }
            }
            "StairsRun" if runs.contains(&id) => {
                let index = |name: &str| fields.get(name).and_then(Fv::as_i64);
                if let (
                    Some(stair),
                    Some(top),
                    Some(base),
                    Some(top_elevation),
                    Some(bottom_elevation),
                    Some(begin_with_riser),
                    Some(end_with_riser),
                ) = (
                    element_id(fields, "m_stairsId"),
                    index("m_topRiserIndex"),
                    index("m_baseRiserIndex"),
                    number(fields, "m_topElevation"),
                    number(fields, "m_bottomElevation"),
                    flag(fields, "m_beginWithRiser"),
                    flag(fields, "m_endWithRiser"),
                ) {
                    let height_feet = top_elevation - bottom_elevation;
                    let ordered = fields
                        .get("m_orderedRisers")
                        .and_then(Fv::as_array)
                        .filter(|risers| !risers.is_empty())
                        .and_then(|risers| i64::try_from(risers.len()).ok());
                    let risers = ordered.or_else(|| top.checked_sub(base));
                    let height_risers = top.checked_sub(base);
                    if let (Some(risers), Some(height_risers)) = (
                        risers.filter(|&count| count > 0 && height_feet > 0.0),
                        height_risers.filter(|&count| count > 0),
                    ) {
                        run_counts.insert(
                            id,
                            NativeRunCounts {
                                stair,
                                risers,
                                riser_height_feet: height_feet / height_risers as f64,
                                begin_with_riser,
                                end_with_riser,
                            },
                        );
                    }
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok((stair_counts, run_counts))
}

/// Releases a spiral run's treads are measured on: the BIM4LCA office
/// (2024, #357).
pub const NATIVE_SPIRAL_RUN_REVIT_VERSIONS: &[u32] = &[2024];

/// One tread of a spiral run: its top, feet, and the angles about the
/// spiral's centre, radians, of the two riser lines it lies between.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpiralTread {
    pub top_feet: f64,
    pub angles: [f64; 2],
}

/// A spiral run's treads and type, from its native records (#357).
#[derive(Debug, Clone, PartialEq)]
pub struct NativeSpiralRun {
    /// The spiral's centre, model feet.
    pub centre: [f64; 2],
    /// The treads' inner and outer radius, feet.
    pub radii_feet: [f64; 2],
    /// In riser order, each one riser higher than the one before.
    pub treads: Vec<SpiralTread>,
    /// `StairsRun.m_isMirrored`.
    pub mirrored: bool,
    pub run_type: RunType,
    pub type_id: u64,
}

/// A spiral run's centre, radii and treads (#357). Each `StairsTreadInfo` of
/// a spiral run (`m_runType` 2) holds the spiral's centre in its `m_origin`,
/// at its own top, and its plan extent in `m_bndBox`, as `[radius, angle]`
/// corners: from its inner to its outer radius, the run's width, and between
/// the angles of its two riser lines, which wrap by a turn where the run
/// passes -pi. `None` unless every tread is a spiral
/// tread about one centre, between the same two radii, and each tread lies
/// next to the one before it and above it.
fn spiral(run: &Fv, treads: &[Fv]) -> Option<([f64; 2], [f64; 2], Vec<SpiralTread>)> {
    let close = |a: f64, b: f64| (a - b).abs() <= NATIVE_RUN_TOLERANCE_FEET;
    // The stored angles wrap by a turn where a run passes -pi (the BIM4LCA
    // office's run 3057703: -3.44719 then 2.836).
    let turn = std::f64::consts::TAU;
    let wrapped = |a: f64| a - turn * (a / turn).round();
    let mut centre: Option<[f64; 2]> = None;
    let mut radii: Option<[f64; 2]> = None;
    let mut out: Vec<SpiralTread> = Vec::with_capacity(treads.len());
    for tread in treads {
        if tread.get("m_runType")?.as_i64()? != 2 {
            return None;
        }
        let origin = point(tread, "m_origin")?;
        let corners = tread.get("m_bndBox")?.get("m_corners")?.as_array()?;
        let corner = |index: usize| -> Option<[f64; 2]> {
            let pair = corners.get(index)?.as_array()?;
            match pair {
                [a, b] => {
                    Some([a.as_f64()?, b.as_f64()?]).filter(|p| p.iter().all(|c| c.is_finite()))
                }
                _ => None,
            }
        };
        let ([r0, a0], [r1, a1]) = (corner(0)?, corner(1)?);
        if !(0.0 <= r0 && r0 < r1 && a0 < a1) {
            return None;
        }
        let here = [origin[0], origin[1]];
        match (centre, radii) {
            (Some(c), Some(r)) => {
                if !(close(c[0], here[0])
                    && close(c[1], here[1])
                    && close(r[0], r0)
                    && close(r[1], r1))
                {
                    return None;
                }
            }
            _ => {
                centre = Some(here);
                radii = Some([r0, r1]);
            }
        }
        if let Some(before) = out.last() {
            let next_to = close(wrapped(before.angles[0] - a1), 0.0)
                || close(wrapped(before.angles[1] - a0), 0.0);
            if !(next_to && origin[2] > before.top_feet) {
                return None;
            }
        }
        out.push(SpiralTread {
            top_feet: origin[2],
            angles: [a0, a1],
        });
    }
    // Every tread climbs the same way round, and the radii span the run.
    let (centre, radii) = (centre?, radii?);
    let turns: BTreeSet<bool> = out
        .windows(2)
        .map(|pair| wrapped(pair[1].angles[0] - pair[0].angles[0]) < 0.0)
        .collect();
    let width = number(run, "m_actualRunWidth")?;
    (out.len() >= 2 && turns.len() == 1 && close(width, radii[1] - radii[0]))
        .then_some((centre, radii, out))
}

/// Each spiral run in `runs`, keyed by its id with its own run type's id,
/// whose native records give its treads (see [`NativeSpiralRun`]) and whose type's record
/// gives its construction (#357).
pub fn native_spiral_runs(
    rf: &mut RevitFile,
    runs: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, NativeSpiralRun>> {
    if runs.is_empty() {
        return Ok(BTreeMap::new());
    }
    let (types, found) = run_graphs(rf, runs)?;
    let drawn: BTreeMap<u64, NativeSpiralRun> = found
        .into_iter()
        .filter_map(|(id, (run, treads, _infos))| {
            let type_id = runs[&id];
            let run_type = types.get(&type_id)?.clone();
            let (centre, radii_feet, treads) = spiral(&run, &treads)?;
            Some((
                id,
                NativeSpiralRun {
                    centre,
                    radii_feet,
                    treads,
                    mirrored: flag(&run, "m_isMirrored")?,
                    run_type,
                    type_id,
                },
            ))
        })
        .collect();
    note_run_types(rf, drawn.iter().map(|(id, run)| (*id, run.type_id)));
    Ok(drawn)
}

/// Releases a landing's top and thickness are measured on: the BIM4LCA
/// office (2024, #824); Revit 2025, 2026 and 2027 against the same Autodesk
/// samples saved by an earlier release (RE-341, RE-345): `rac_advanced`'s 5
/// tread landings are its 2024 save's. On 2025 to 2027 only a tread landing
/// (not monolithic) is drawn: a monolithic landing's outline lines go through
/// [`crate::partition_stairs::scan_landing_lines`], which reads 2024 only, so
/// it stays its box.
pub const NATIVE_LANDING_REVIT_VERSIONS: &[u32] = &[2024, 2025, 2026, 2027];

/// A monolithic landing's top elevation and its type's thickness, feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NativeLanding {
    pub top_feet: f64,
    pub thickness_feet: f64,
}

/// Each landing in `landings`, keyed by its id with its own landing type's
/// id, whose `StairsLanding` record gives its top (`m_baseElevation`) and
/// whose `StairsLandingType` is monolithic (`m_hasMonolithicSupport`) with a
/// thickness (`m_thickness`). On the BIM4LCA office the top is Revit's on
/// all 22 landings, and a monolithic landing's underside is that thickness
/// below it but where a flight's soffit meets it. A landing whose type is
/// not monolithic is left out: the office's one is 0.0984 ft thick in
/// Revit's export against its type's 0.995 ft.
pub fn native_landings(
    rf: &mut RevitFile,
    landings: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, NativeLanding>> {
    Ok(native_landings_and_type_names(rf, landings)?.0)
}

/// [`native_landings`], with each landing type's name (its
/// `SymbolInfo.m_name`), monolithic or not, from the same pass.
pub fn native_landings_and_type_names(
    rf: &mut RevitFile,
    landings: &BTreeMap<u64, u64>,
) -> anyhow::Result<(BTreeMap<u64, NativeLanding>, BTreeMap<u64, String>)> {
    if landings.is_empty() {
        return Ok(Default::default());
    }
    let options = Options {
        selected_ids: landings.keys().chain(landings.values()).copied().collect(),
        value_source: Some("native_landing"),
        ..Options::default()
    };
    let mut tops: BTreeMap<u64, f64> = BTreeMap::new();
    let mut thicknesses: BTreeMap<u64, f64> = BTreeMap::new();
    let mut names: BTreeMap<u64, String> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "StairsLanding" if landings.contains_key(&id) => {
                if let Some(top) = number(&root.fields, "m_baseElevation") {
                    tops.insert(id, top);
                }
            }
            "StairsLandingType" => {
                if let Some(name) = graph
                    .objects
                    .iter()
                    .find(|o| o.class_name == "SymbolInfo")
                    .and_then(|o| o.fields.get("m_name")?.as_str())
                {
                    names.insert(id, name.to_string());
                }
                let monolithic = flag(&root.fields, "m_hasMonolithicSupport") == Some(true);
                if let Some(thickness) =
                    number(&root.fields, "m_thickness").filter(|t| monolithic && *t > 0.0)
                {
                    thicknesses.insert(id, thickness);
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    let found: BTreeMap<u64, NativeLanding> = tops
        .into_iter()
        .filter_map(|(id, top_feet)| {
            let thickness_feet = *thicknesses.get(&landings[&id])?;
            Some((
                id,
                NativeLanding {
                    top_feet,
                    thickness_feet,
                },
            ))
        })
        .collect();
    // The thickness is the landing type's: its record is a source of it (#1368).
    for id in found.keys() {
        if let (Ok(landing), Ok(landing_type)) = (u32::try_from(*id), u32::try_from(landings[id])) {
            rf.attribute_value_source(
                landing_type,
                "native_landing",
                landing,
                "native_landing_type",
            );
        }
    }
    Ok((found, names))
}

/// Releases a railing type's top rail height is read on (RE-231). 2026 and
/// 2027 (RE-346) as Autodesk's samples saved by 2025 read them. 2015 to 2023
/// read the same `StairsRailingAttr.m_topRailHeight` from the older record
/// layout's `Railing` types (RE-614).
pub const RAILING_HEIGHT_REVIT_VERSIONS: &[u32] = &[
    2015, 2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025, 2026, 2027,
];

/// Each railing type in `types` whose native record's `StairsRailingAttr`
/// gives its top rail height (`m_topRailHeight`), feet: Revit's
/// `Pset_RailingCommon.Height` on all 41 railings of the BIM4LCA office
/// (Revit 2024) and RE1 Architecture's one (Revit 2025) (RE-231).
pub fn railing_type_heights(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, f64>> {
    if types.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = Options {
        selected_ids: types.clone(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut out = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        if let Some(height) = graph
            .objects
            .iter()
            .find(|o| o.class_name == "StairsRailingAttr")
            .and_then(|o| number(&o.fields, "m_topRailHeight"))
            .filter(|h| *h > 0.0)
        {
            out.insert(record.identity.element_id, height);
        }
        Ok(())
    })?;
    Ok(out)
}

/// A sketch `GLine`'s plan direction (`m_dirVec`) and length, the span of
/// its `m_endParams`, feet.
fn sketch_line(fields: &Fv) -> Option<([f64; 2], f64)> {
    let ends = fields.get("m_endParams")?.as_array()?;
    let dir = fields.get("m_dirVec")?.as_array()?;
    let span = (ends.get(1)?.as_f64()? - ends.first()?.as_f64()?).abs();
    let dir = [dir.first()?.as_f64()?, dir.get(1)?.as_f64()?];
    (span.is_finite() && dir.iter().all(|c| c.is_finite())).then_some((dir, span))
}

/// Releases a stair railing's `Length` is read on (RE-254). 2026 and 2027
/// (RE-346) as Autodesk's samples saved by 2025 read them.
pub const RAILING_LENGTH_REVIT_VERSIONS: &[u32] = &[2024, 2025, 2026, 2027];

/// Releases a ramp's railings are aggregated under it on (#1988): 2024, the
/// release of the BIM4LCA files that measure it.
pub const RAMP_RAILING_REVIT_VERSIONS: &[u32] = &[2024];

/// What the native records of stair railings say (RE-254, #1624).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RailingRecords {
    /// The stair each railing in the selection belongs to
    /// (`BaseRailing.m_stairsId`), ElementId to ElementId. Revit's export
    /// aggregates such a railing under its stair, as it does the stair's runs
    /// and stringers (#1624).
    pub stairs: BTreeMap<u64, u64>,
    /// The railings among them whose record names a component of their
    /// stair (`BaseRailing.m_stairsComponentId`, a run). Revit's export
    /// leaves such a railing out of the stair's aggregate, a plain element of
    /// its own storey (RE-390).
    pub on_components: BTreeSet<u64>,
    /// The railings among them whose record names a level of their own
    /// (`BaseRailing.m_assocLevelId`): a railing drawn on a level, not one the
    /// stair or ramp generated. Revit's export leaves the eight railings of
    /// the BIM4LCA office that name a ramp and have one plain elements of
    /// their storey, and aggregates the two of the housing's ramp that have
    /// none (#1988). A ramp's railings are decided by whether the ramp is a
    /// container ([`RailingRecords::container_ramps`], #2007), which gives the
    /// same railings on every one measured.
    pub on_levels: BTreeSet<u64>,
    /// The `Length` Revit's export writes on each railing whose path is one
    /// straight line along its stair's runs, feet; see [`railing_records`].
    pub lengths: BTreeMap<u64, f64>,
    /// The ramps among those asked for that Revit's export writes as a
    /// container, an `IfcRamp` whose one `IfcRampFlight` carries its body
    /// (#2007): a `Ramp` record whose run list (`m_runBdryMap`) holds at least
    /// one run and every run with both its boundaries set (`m_leftBdryId`,
    /// `m_rightBdryId`). On the 14 ramps of the BIM4LCA office, its terrain
    /// model, the housing and Snowdon Towers Architectural, the 9 such ramps
    /// are Revit's containers and the other 5 (a run with one boundary unset,
    /// or no run) are written plain. The runs say which ramps are containers,
    /// not how many flights: Snowdon's 832422 has two runs and is one flight in
    /// Revit's export, holding three solids, the one multi-run ramp read.
    pub container_ramps: BTreeSet<u64>,
    /// The width each ramp among those asked for holds in its own parameter
    /// values ([`RAMP_WIDTH_PARAMETER`]), feet, where it holds one above zero.
    pub ramp_widths: BTreeMap<u64, f64>,
    /// The material each ramp among those asked for takes from its type, the
    /// `RampAttributes` record its `m_rampAttrId` names
    /// ([`RAMP_MATERIAL_PARAMETER`]): the material's ElementId, or `None` where
    /// the type sets none (−1). A ramp whose type was not read is absent.
    pub ramp_materials: BTreeMap<u64, Option<u64>>,
}

/// The built-in parameter a `Ramp` record's `ParamValueSetDouble` holds its
/// width under (#2186). On the BIM4LCA concrete housing on terrain its ramp
/// 1354425 holds 3.280839895 ft there, the 1,000 mm Revit's export writes as
/// its flight's `Qto_RampFlightBaseQuantities.Width`, and the six ramps of the
/// concrete office terrain model hold the same (Measure run 46295795623,
/// `probe_1988_ramp_records`). revit-ifc (CLEANROOM.md source 5,
/// `RampExporter.CreateQuantitySetRampFlight`) takes that quantity from the
/// parameter its base-quantity parameter mapping names
/// (`ExporterCacheManager.ParameterMappingTemplate`), else from an
/// `IfcRampFlight.IfcQtyWidth` parameter. Which parameter the default mapping
/// names is not in revit-ifc's source, so the evidence for this one is that its
/// value is the one Revit's export writes.
pub const RAMP_WIDTH_PARAMETER: i64 = -1007204;

/// The built-in parameter a ramp type's (`RampAttributes`) record holds its
/// material under, in its `ParamValueSetElementId` (#2186): a `MaterialElem`'s
/// ElementId, or −1 where the type sets none. On Snowdon Towers Architectural
/// the wood ramp's type names `Oak Flooring` and the other's holds −1; on the
/// twelve BIM4LCA models the types name `M21.30 Paikallavalubetonit`,
/// `M15.10 Asfalttipäällysteet, määrittelemätön` and `Luonnosmateriaali -
/// yleinen`, or hold −1 on the office terrain models. Revit's export gives
/// each of the 22 ramp flights there exactly its type's material, and
/// `<Unnamed>` where the type holds −1 (Measure runs 46312614651 and
/// 46328472904, `probe_2186_ramp_type_material`).
pub const RAMP_MATERIAL_PARAMETER: i64 = -1008308;

/// The stair of each railing in `railings` that belongs to one
/// (`BaseRailing.m_stairsId`), the railings among them that sit on a component
/// of it (`m_stairsComponentId`), and the `Length` Revit's export writes on each
/// whose path, the sketch its record names (`m_sketchId`), is one straight
/// line along one or more of that stair's runs, feet (RE-254). The line
/// climbs at the stair's riser height over its tread depth (its
/// `StairsElement`'s actual counts) for as long as the longest of those runs
/// climbs, its risers less one times the tread depth (`m_topRiserIndex` less
/// `m_baseRiserIndex`, less one), and runs level for the rest: Revit's
/// `Length` on every such railing of the BIM4LCA office and the R2025 stair
/// models. A railing whose path has more lines, or an arc, is left out of the
/// lengths: over a stair well with landings the climb is not read yet.
pub fn railing_records(
    rf: &mut RevitFile,
    railings: &BTreeSet<u64>,
    ramps: &BTreeSet<u64>,
) -> anyhow::Result<RailingRecords> {
    let mut records = RailingRecords::default();
    if railings.is_empty() && ramps.is_empty() {
        return Ok(records);
    }
    let mut held: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    let mut ramp_types: BTreeMap<u64, u64> = BTreeMap::new();
    let mut type_materials: BTreeMap<u64, i64> = BTreeMap::new();
    let options = Options {
        selected_ids: railings.union(ramps).copied().collect(),
        // The ramps' types, read in the same pass (their ids are not known yet).
        selected_classes: if ramps.is_empty() {
            BTreeSet::new()
        } else {
            ["RampAttributes".to_string()].into()
        },
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        if record.class_name.as_deref() == Some("RampAttributes") {
            let material = record
                .graph
                .as_ref()
                .and_then(|graph| {
                    graph
                        .objects
                        .iter()
                        .find(|o| o.class_name == "ParamValueSetElementId")
                })
                .and_then(|values| values.fields.get("m_paramSet")?.as_array())
                .and_then(|set| {
                    set.iter().find_map(|value| {
                        let param = value.get("m_paramId")?.get("m_id")?.get("m_id64")?;
                        (param.as_i64()? == RAMP_MATERIAL_PARAMETER)
                            .then(|| value.get("m_value")?.get("m_id")?.get("m_id64")?.as_i64())?
                    })
                });
            if let Some(material) = material {
                type_materials.insert(id, material);
            }
            return Ok(());
        }
        if ramps.contains(&id) {
            let ramp = record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.iter().find(|o| o.class_name == "Ramp"));
            let runs = ramp.and_then(|ramp| ramp.fields.get("m_runBdryMap")?.as_array());
            let two_sided = |run: &Fv| {
                element_id(run, "m_leftBdryId").is_some()
                    && element_id(run, "m_rightBdryId").is_some()
            };
            if runs.is_some_and(|runs| !runs.is_empty() && runs.iter().all(two_sided)) {
                records.container_ramps.insert(id);
            }
            if let Some(ramp_type) = ramp.and_then(|ramp| element_id(&ramp.fields, "m_rampAttrId"))
            {
                ramp_types.insert(id, ramp_type);
            }
            let width = record
                .graph
                .as_ref()
                .and_then(|graph| {
                    graph
                        .objects
                        .iter()
                        .find(|o| o.class_name == "ParamValueSetDouble")
                })
                .and_then(|values| values.fields.get("m_paramSet")?.as_array())
                .and_then(|set| {
                    set.iter().find_map(|value| {
                        let id = value
                            .get("m_paramId")?
                            .get("m_id")?
                            .get("m_id64")?
                            .as_i64()?;
                        (id == RAMP_WIDTH_PARAMETER).then(|| number(value, "m_value"))?
                    })
                })
                .filter(|width| *width > 0.0);
            if let Some(width) = width {
                records.ramp_widths.insert(id, width);
            }
            return Ok(());
        }
        let root = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.iter().find(|o| o.class_name == "BaseRailing"));
        let stair = root.and_then(|root| element_id(&root.fields, "m_stairsId"));
        if let Some(stair) = stair {
            records.stairs.insert(id, stair);
        }
        if root.is_some_and(|root| element_id(&root.fields, "m_stairsComponentId").is_some()) {
            records.on_components.insert(id);
        }
        if root.is_some_and(|root| element_id(&root.fields, "m_assocLevelId").is_some()) {
            records.on_levels.insert(id);
        }
        let sketch = root.and_then(|root| element_id(&root.fields, "m_sketchId"));
        if let (Some(sketch), Some(stair)) = (sketch, stair) {
            held.insert(id, (sketch, stair));
        }
        Ok(())
    })?;
    for (ramp, ramp_type) in &ramp_types {
        if let Some(material) = type_materials.get(ramp_type) {
            records
                .ramp_materials
                .insert(*ramp, u64::try_from(*material).ok().filter(|id| *id > 0));
        }
    }
    if held.is_empty() {
        return Ok(records);
    }
    let sketches: BTreeSet<u64> = held.values().map(|(sketch, _)| *sketch).collect();
    let stairs: BTreeSet<u64> = held.values().map(|(_, stair)| *stair).collect();
    type Line = ([f64; 2], f64);
    let mut paths: BTreeMap<u64, Option<Vec<Line>>> = BTreeMap::new();
    let mut slopes: BTreeMap<u64, (f64, f64)> = BTreeMap::new();
    let mut runs: Vec<(u64, i64, [f64; 2])> = Vec::new();
    let options = Options {
        selected_ids: sketches.union(&stairs).copied().collect(),
        selected_classes: ["StairsRun".to_string()].into(),
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match record.class_name.as_deref() {
            Some("StairsElement") if stairs.contains(&id) => {
                if let Some(fields) = graph.objects.first().map(|o| &o.fields) {
                    if let (Some(riser), Some(tread)) = (
                        number(fields, "m_actualRiserHeight").filter(|h| *h > 0.0),
                        number(fields, "m_actualTreadDepth").filter(|d| *d > 0.0),
                    ) {
                        slopes.insert(id, (riser, tread));
                    }
                }
            }
            Some("StairsRun") => {
                let Some(fields) = graph.objects.first().map(|o| &o.fields) else {
                    return Ok(());
                };
                let index = |name: &str| fields.get(name).and_then(Fv::as_i64);
                let counted = (
                    element_id(fields, "m_stairsId"),
                    index("m_topRiserIndex"),
                    index("m_baseRiserIndex"),
                    number(fields, "m_topElevation"),
                    number(fields, "m_bottomElevation"),
                    flag(fields, "m_beginWithRiser"),
                    flag(fields, "m_endWithRiser"),
                );
                let (
                    Some(stair),
                    Some(top),
                    Some(base),
                    Some(top_z),
                    Some(bottom_z),
                    Some(_),
                    Some(_),
                ) = counted
                else {
                    return Ok(());
                };
                let Some(risers) = top.checked_sub(base).filter(|&risers| risers > 0) else {
                    return Ok(());
                };
                if !stairs.contains(&stair) || top_z - bottom_z <= 0.0 {
                    return Ok(());
                }
                let treads: Vec<&Fv> = graph
                    .objects
                    .iter()
                    .filter(|o| o.class_name == "StairsTreadInfo")
                    .map(|o| &o.fields)
                    .collect();
                let kinds: BTreeSet<Option<i64>> = treads
                    .iter()
                    .map(|t| t.get("m_runType").and_then(Fv::as_i64))
                    .collect();
                if kinds.len() != 1 || kinds.contains(&None) {
                    return Ok(());
                }
                if let Some(direction) = treads
                    .first()
                    .and_then(|t| point(t, "m_runDirProj"))
                    .and_then(unit_plan)
                {
                    runs.push((stair, risers, direction));
                }
            }
            _ if sketches.contains(&id) => {
                let mut lines = Some(Vec::new());
                for object in &graph.objects {
                    let name = object.class_name.as_str();
                    if !name.starts_with('G')
                        || !(name.contains("Line")
                            || name.contains("Arc")
                            || name.contains("Curve"))
                    {
                        continue;
                    }
                    let line = if name == "GLine" {
                        sketch_line(&object.fields)
                    } else {
                        None
                    };
                    match (line, lines.as_mut()) {
                        (Some(line), Some(found)) => found.push(line),
                        _ => lines = None,
                    }
                }
                paths.insert(id, lines);
            }
            _ => {}
        }
        Ok(())
    })?;
    for (railing, (sketch, stair)) in held {
        let (Some(Some(path)), Some(&(riser, tread))) = (paths.get(&sketch), slopes.get(&stair))
        else {
            continue;
        };
        let [(dir, span)] = path.as_slice() else {
            continue;
        };
        let longest = runs
            .iter()
            .filter(|(of, _, d)| *of == stair && (dir[0] * d[1] - dir[1] * d[0]).abs() < 1e-6)
            .map(|(_, risers, _)| (risers - 1).max(0) as f64 * tread)
            .fold(0.0_f64, f64::max);
        if longest > 0.0 && *span > 0.0 {
            let climb = span.min(longest);
            records
                .lengths
                .insert(railing, span + climb * ((riser / tread).hypot(1.0) - 1.0));
        }
    }
    Ok(records)
}

/// Releases a stair's and its parts' names are read from their native
/// records on: the R2025 stair models (#323), and 2026 and 2027 (RE-346),
/// as Autodesk's samples saved by 2025 read them.
pub const NATIVE_STAIR_NAME_REVIT_VERSIONS: &[u32] = &[2025, 2026, 2027];

/// The families [`native_stair_parts`] gives a stair, a run and a stringer.
pub const NATIVE_STAIR_FAMILIES: [&str; 5] = [
    "Assembled Stair",
    "Cast-In-Place Stair",
    "Monolithic Run",
    "Non-Monolithic Run",
    "Stringer",
];

/// The first release whose saves are written without an `ObjectType`. The family
/// and type are read on 2025 to 2027 (a stair's, a flight's and a stringer's from
/// their native records, [`native_stair_parts`]) and give the elements their Name,
/// their reference property sets and their type objects, but Revit's own export of
/// a 2026 or 2027 save writes no `ObjectType` on any class (#1472): the five
/// held-out pairs of those releases hold 418 typed elements of nine classes whose
/// `Family:Type` differed from Revit's, and Revit writes none on every one, where
/// its 2025 export of the same projects writes `Family:Type` on them all. On a
/// stair, its flight and its stringer, writing it had turned an `ObjectType` equal
/// at `$` into a different one (RE-346).
pub const OBJECT_TYPE_LEFT_OUT_FROM: u32 = 2026;

/// A stair's or a stair part's type, and the stair and family Revit's export
/// names it after (#323).
#[derive(Debug, Clone, PartialEq)]
pub struct NativeStairPart {
    /// The stair it is part of; a stair's own id for a stair.
    pub stair: u64,
    /// Its type's ElementId.
    pub type_id: u64,
    /// Its type's `SymbolInfo.m_name`.
    pub type_name: String,
    /// The family Revit's export names it after.
    pub family: &'static str,
}

/// The stair family a `StairsType`'s `m_constructionMethod` names, as an
/// English Revit's export writes it: 0 `Assembled Stair` and 1
/// `Cast-In-Place Stair` on the R2025 stair models (RE-65), 2 `Precast Stair`
/// on the BIM4LCA housing, whose type 462868 holds 2 in its native record and
/// in its partition record and which Revit's export names `Precast Stair:POR-1`
/// (#2297, #2309). Any other value is not measured.
pub fn stair_family(construction: i64) -> Option<&'static str> {
    match construction {
        0 => Some("Assembled Stair"),
        1 => Some("Cast-In-Place Stair"),
        2 => Some("Precast Stair"),
        _ => None,
    }
}

/// The family and name of each stair type in `type_ids` that is a `StairsType`
/// with a measured construction ([`stair_family`]) and a `SymbolInfo.m_name`,
/// from its native record (#2309). On the four stair types both reads were
/// printed for (141734 on `rac_basic` 2024; 461551, 461554 and 462868 on the
/// BIM4LCA housing), these equal what the partition read takes from the
/// type's own record.
pub fn native_stair_types(
    rf: &mut RevitFile,
    type_ids: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, (&'static str, String)>> {
    let mut out = BTreeMap::new();
    if type_ids.is_empty() {
        return Ok(out);
    }
    let options = Options {
        selected_ids: type_ids.clone(),
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let (Some("StairsType"), Some(graph)) =
            (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let family = root
            .fields
            .get("m_constructionMethod")
            .and_then(Fv::as_i64)
            .and_then(stair_family);
        let name = graph
            .objects
            .iter()
            .find(|o| o.class_name == "SymbolInfo")
            .and_then(|o| o.fields.get("m_name")?.as_str());
        if let (Some(family), Some(name)) = (family, name) {
            out.insert(record.identity.element_id, (family, name.to_string()));
        }
        Ok(())
    })?;
    Ok(out)
}

/// Those of `stairs` whose type ends a run with a notch, a strip that rests on what the run leads
/// to (RE-604): `StairsType.m_geomUnjoinedEndCutStyle` 1, with a length, `m_notchExtension`.
pub fn stairs_with_a_notch(
    rf: &mut RevitFile,
    stairs: &BTreeSet<u64>,
) -> anyhow::Result<BTreeSet<u64>> {
    if stairs.is_empty() {
        return Ok(BTreeSet::new());
    }
    let options = Options {
        selected_ids: stairs.clone(),
        selected_classes: BTreeSet::from(["StairsType".to_string()]),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut types: BTreeMap<u64, u64> = BTreeMap::new();
    let mut notched: BTreeSet<u64> = BTreeSet::new();
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "StairsElement" => {
                if let Some(type_id) = element_id(&root.fields, "m_typeId") {
                    types.insert(id, type_id);
                }
            }
            "StairsType" => {
                let style = root.fields.get("m_geomUnjoinedEndCutStyle");
                let length = number(&root.fields, "m_notchExtension");
                if style.and_then(Fv::as_i64) == Some(1)
                    && length.is_some_and(|length| length > NATIVE_RUN_TOLERANCE_FEET)
                {
                    notched.insert(id);
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(types
        .into_iter()
        .filter(|(stair, type_id)| stairs.contains(stair) && notched.contains(type_id))
        .map(|(stair, _)| stair)
        .collect())
}

fn element_id(v: &Fv, name: &str) -> Option<u64> {
    identifier_u64(v.get(name)?)
}

/// The fields of a record's graph [`stair_members`] reads, by the class of the
/// record.
fn stair_member_fields(class: &str) -> Option<&'static [&'static str]> {
    Some(match class {
        "StairsRun" | "StairsLanding" | "StairsSupport" => &["m_id", "m_stairsId", "m_groupId"],
        "BaseRailing" => &["m_id", "m_stairsId", "m_stairsComponentId"],
        _ => return None,
    })
}

/// The stair each run, landing, support and railing belongs to, and the railings
/// that sit on one component of theirs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StairMembers {
    pub stairs: BTreeMap<u64, u64>,
    pub on_components: BTreeSet<u64>,
}

/// The stair each of `parts` names in its own native record (RE-534), on every
/// release the native record path reads: the `m_stairsId` of a run, a landing or a
/// railing, and the `m_groupId` of a support's `StairsElementMembership`. A railing
/// whose record also names a component of the stair (`m_stairsComponentId`) sits on
/// that component (RE-390).
pub fn stair_members(rf: &mut RevitFile, parts: &BTreeSet<u64>) -> anyhow::Result<StairMembers> {
    let mut members = StairMembers::default();
    if parts.is_empty() {
        return Ok(members);
    }
    let options = Options {
        selected_ids: parts.clone(),
        graph_fields: Some(stair_member_fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        let named = |class: &str, field: &str| {
            graph
                .objects
                .iter()
                .find(|object| object.class_name == class)
                .and_then(|object| identifier_u64(object.fields.get(field)?))
                .filter(|named| *named != 0)
        };
        let class = record.class_name.as_deref().unwrap_or_default();
        if let Some(stair) =
            named(class, "m_stairsId").or_else(|| named("StairsElementMembership", "m_groupId"))
        {
            members.stairs.insert(id, stair);
        }
        if named(class, "m_stairsComponentId").is_some() {
            members.on_components.insert(id);
        }
        Ok(())
    })?;
    Ok(members)
}

/// The ElementIds of the file's run types and landing types (`StairsRunType`,
/// `StairsLandingType`), on every release the native record path reads (RE-534).
pub fn component_type_ids(rf: &mut RevitFile) -> anyhow::Result<[BTreeSet<u32>; 2]> {
    let mut ids = [BTreeSet::new(), BTreeSet::new()];
    let options = Options {
        selected_classes: ["StairsRunType", "StairsLandingType"]
            .map(String::from)
            .into(),
        graph_classes: Some(BTreeSet::new()),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        if let Ok(id) = u32::try_from(record.identity.element_id) {
            match record.class_name.as_deref() {
                Some("StairsRunType") => ids[0].insert(id),
                Some("StairsLandingType") => ids[1].insert(id),
                _ => false,
            };
        }
        Ok(())
    })?;
    Ok(ids)
}

/// The stair, type and family of each stair, run, landing and support in
/// `parts`, from their native records, as Revit's export names them (RE-65) on
/// all five R2025 stair models:
///
/// - a `StairsElement`'s type is its `m_typeId`, a `StairsType`, whose
///   `m_constructionMethod` names the family ([`stair_family`]): 0
///   `Assembled Stair`, 1 `Cast-In-Place Stair`, 2 `Precast Stair` (#2309);
/// - a `StairsRun`'s stair is its `m_stairsId` and its type the one `runs`
///   gives (its element record's, as for [`native_runs`]), a
///   `StairsRunType` whose `m_hasMonolithicSupport` names the family
///   `Monolithic Run` or `Non-Monolithic Run`;
/// - a `StairsLanding`'s stair and type are the ones `landings` gives (its
///   element record's, as Revit 2024 reads them, #2046), a `StairsLandingType`
///   whose `m_hasMonolithicSupport` names the family `Monolithic Landing` or
///   `Non-Monolithic Landing`, as the type byte of Revit 2024's landings gives
///   (RE-65, RE-491);
/// - a `StairsSupport`'s stair is its host's (`m_hostCompId`, a run or a landing,
///   RE-534) and its type its `m_typeId`; its family is `Stringer` where every side of its
///   stair's type that uses that type (`m_leftSideSupportTypeId`,
///   `m_rightSideSupportTypeId`) has support style 1.
///
/// Each type's name is its `SymbolInfo.m_name`. Any other construction or
/// support style, and a part whose stair or type is not read, is left out:
/// none is measured. The family words are the ones an English Revit's export
/// writes: the file does not hold them, and a Revit in another language
/// writes its own (RE-491).
pub fn native_stair_parts(
    rf: &mut RevitFile,
    parts: &BTreeSet<u64>,
    runs: &BTreeMap<u64, u64>,
    landings: &BTreeMap<u64, (u64, u64)>,
) -> anyhow::Result<BTreeMap<u64, NativeStairPart>> {
    if parts.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut stairs: BTreeMap<u64, u64> = BTreeMap::new();
    let mut repeated = BTreeMap::new();
    let mut run_stairs: BTreeMap<u64, u64> = BTreeMap::new();
    let mut supports: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    let options = Options {
        selected_ids: parts.clone(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(root)) = (
            record.class_name.as_deref(),
            record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first()),
        ) else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "StairsElement" => {
                if let Some(type_id) = element_id(&root.fields, "m_typeId") {
                    stairs.insert(id, type_id);
                }
                let read = record.graph.as_ref();
                let stair = read.and_then(|graph| multistory::repeated(id, graph));
                agree(&mut repeated, id, stair);
            }
            "StairsRun" => {
                if let Some(stair) = element_id(&root.fields, "m_stairsId") {
                    run_stairs.insert(id, stair);
                }
            }
            "StairsSupport" => {
                if let (Some(host), Some(type_id)) = (
                    element_id(&root.fields, "m_hostCompId"),
                    element_id(&root.fields, "m_typeId"),
                ) {
                    supports.insert(id, (host, type_id));
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    rf.remember_repeated_stairs(multistory::repeating(repeated));
    let type_ids: BTreeSet<u64> = stairs
        .values()
        .copied()
        .chain(runs.values().copied())
        .chain(landings.values().map(|(_, type_id)| *type_id))
        .chain(supports.values().map(|(_, type_id)| *type_id))
        .collect();
    let mut names: BTreeMap<u64, String> = BTreeMap::new();
    let mut constructions: BTreeMap<u64, i64> = BTreeMap::new();
    // Each stair type's left and right support: its type and its style.
    type Side = (Option<u64>, Option<i64>);
    let mut sides: BTreeMap<u64, [Side; 2]> = BTreeMap::new();
    let mut monolithic: BTreeMap<u64, bool> = BTreeMap::new();
    let options = Options {
        selected_ids: type_ids,
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if let Some(name) = graph
            .objects
            .iter()
            .find(|o| o.class_name == "SymbolInfo")
            .and_then(|o| o.fields.get("m_name")?.as_str())
        {
            names.insert(id, name.to_string());
        }
        let style = |name: &str| root.fields.get(name).and_then(Fv::as_i64);
        match class {
            "StairsType" => {
                if let Some(method) = style("m_constructionMethod") {
                    constructions.insert(id, method);
                }
                sides.insert(
                    id,
                    [
                        (
                            element_id(&root.fields, "m_leftSideSupportTypeId"),
                            style("m_leftSupportStyle"),
                        ),
                        (
                            element_id(&root.fields, "m_rightSideSupportTypeId"),
                            style("m_rightSupportStyle"),
                        ),
                    ],
                );
            }
            // A run type and a landing type are different elements, so one
            // map holds both.
            "StairsRunType" | "StairsLandingType" => {
                if let Some(flag) = flag(&root.fields, "m_hasMonolithicSupport") {
                    monolithic.insert(id, flag);
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    let mut out = BTreeMap::new();
    let mut part = |id: u64, stair: u64, type_id: u64, family: Option<&'static str>| {
        if let (Some(family), Some(type_name)) = (family, names.get(&type_id)) {
            out.insert(
                id,
                NativeStairPart {
                    stair,
                    type_id,
                    type_name: type_name.clone(),
                    family,
                },
            );
        }
    };
    for (&id, &type_id) in &stairs {
        let family = constructions.get(&type_id).copied().and_then(stair_family);
        part(id, id, type_id, family);
    }
    for (&id, &stair) in &run_stairs {
        let Some(&type_id) = runs.get(&id) else {
            continue;
        };
        let family = match monolithic.get(&type_id) {
            Some(true) => Some("Monolithic Run"),
            Some(false) => Some("Non-Monolithic Run"),
            None => None,
        };
        part(id, stair, type_id, family);
    }
    for (&id, &(stair, type_id)) in landings {
        let family = match monolithic.get(&type_id) {
            Some(true) => Some("Monolithic Landing"),
            Some(false) => Some("Non-Monolithic Landing"),
            None => None,
        };
        part(id, stair, type_id, family);
    }
    for (&id, &(host, type_id)) in &supports {
        let of_landing = landings.get(&host).map(|(stair, _)| stair);
        let Some(&stair) = run_stairs.get(&host).or(of_landing) else {
            continue;
        };
        let styles: Vec<Option<i64>> = stairs
            .get(&stair)
            .and_then(|stair_type| sides.get(stair_type))
            .into_iter()
            .flatten()
            .filter(|(side_type, _)| *side_type == Some(type_id))
            .map(|(_, style)| *style)
            .collect();
        let family = (!styles.is_empty() && styles.iter().all(|style| *style == Some(1)))
            .then_some("Stringer");
        part(id, stair, type_id, family);
    }
    Ok(out)
}

/// One curve of a landing's plan outline, model feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LandingCurve {
    /// A straight edge from the first point to the second.
    Line([f64; 2], [f64; 2]),
    /// A circular arc from the first point through the second to the third.
    Arc([f64; 2], [f64; 2], [f64; 2]),
}

impl LandingCurve {
    /// Where the curve starts.
    pub fn start(&self) -> [f64; 2] {
        match self {
            LandingCurve::Line(a, _) | LandingCurve::Arc(a, _, _) => *a,
        }
    }

    /// Where the curve ends.
    pub fn end(&self) -> [f64; 2] {
        match self {
            LandingCurve::Line(_, b) | LandingCurve::Arc(_, _, b) => *b,
        }
    }
}

/// A landing drawn as one tread: its outline, its top and its thickness,
/// feet (#824).
#[derive(Debug, Clone, PartialEq)]
pub struct NativeTreadLanding {
    pub outline: Vec<LandingCurve>,
    pub top_feet: f64,
    pub thickness_feet: f64,
}

/// How far a landing outline's curves may miss each other's ends, or its
/// top, and still close, feet.
pub const LANDING_LOOP_TOLERANCE_FEET: f64 = 1e-5;

/// The landing's outline: the first closed `CurveLoop` of its record whose
/// curves (`GLine`, `GArc`) all lie at `top` and each start where the one
/// before ends.
fn landing_loop(
    graph: &crate::native_parameters::ObjectGraph,
    top: f64,
) -> Option<Vec<LandingCurve>> {
    let eps = LANDING_LOOP_TOLERANCE_FEET;
    graph
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.class_name == "CurveLoop")
        .find_map(|(index, object)| {
            if flag(&object.fields, "m_open") != Some(false) {
                return None;
            }
            let curves = object.fields.get("m_curves")?.as_array()?;
            let mut out = Vec::new();
            for curve in curves {
                let target = crate::native_saved_mesh::pointer(graph, index, curve).ok()??;
                let curve = graph.objects.get(target)?;
                let params = curve.fields.get("m_endParams")?.as_array()?;
                let [t0, t1] = params else {
                    return None;
                };
                let (t0, t1) = (t0.as_f64()?, t1.as_f64()?);
                let points: Vec<[f64; 3]> = match curve.class_name.as_str() {
                    "GLine" => {
                        let origin = point(&curve.fields, "m_origin")?;
                        let direction = point(&curve.fields, "m_dirVec")?;
                        [t0, t1]
                            .iter()
                            .map(|t| [0, 1, 2].map(|i| origin[i] + direction[i] * t))
                            .collect()
                    }
                    "GArc" => {
                        let centre = point(&curve.fields, "m_center")?;
                        let x = point(&curve.fields, "m_xVec")?;
                        let y = point(&curve.fields, "m_yVec")?;
                        let radius = number(&curve.fields, "m_radius")?;
                        [t0, (t0 + t1) / 2.0, t1]
                            .iter()
                            .map(|t| {
                                [0, 1, 2]
                                    .map(|i| centre[i] + radius * (t.cos() * x[i] + t.sin() * y[i]))
                            })
                            .collect()
                    }
                    _ => return None,
                };
                if points.iter().any(|p| (p[2] - top).abs() > eps) {
                    return None;
                }
                let plan: Vec<[f64; 2]> = points.iter().map(|p| [p[0], p[1]]).collect();
                out.push(match plan.as_slice() {
                    [a, b] => LandingCurve::Line(*a, *b),
                    [a, m, b] => LandingCurve::Arc(*a, *m, *b),
                    _ => return None,
                });
            }
            let joined = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) <= eps;
            (out.len() >= 3
                && (0..out.len()).all(|i| joined(out[i].end(), out[(i + 1) % out.len()].start())))
            .then_some(out)
        })
}

/// Each landing in `landings`, keyed by its id with its own landing type's
/// id, whose type is not monolithic (`m_hasMonolithicSupport`), has a tread
/// (`m_hasTread`) and takes it from its runs (`m_useSameTriserAsRun`), drawn
/// as that tread: its outline is its record's `CurveLoop` at its top
/// (`m_baseElevation`), arcs and all, and its thickness the
/// `m_treadThickness` of its stair's runs' type, the runs in `runs` (keyed
/// by id with their own run type's id) whose `m_stairsId` is the landing's.
/// On the BIM4LCA office's landing 3058084, beside a spiral run, that is
/// Revit's outline, its arc on the spiral's inner circle, and Revit's
/// 0.0984 ft. A landing whose stair's runs name more than one tread
/// thickness, or whose type takes its own tread, is left out: neither is
/// measured.
pub fn native_tread_landings(
    rf: &mut RevitFile,
    landings: &BTreeMap<u64, u64>,
    runs: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, NativeTreadLanding>> {
    if landings.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = Options {
        selected_ids: landings
            .keys()
            .chain(landings.values())
            .chain(runs.keys())
            .chain(runs.values())
            .copied()
            .collect(),
        value_source: Some("native_landing"),
        ..Options::default()
    };
    // Each landing's stair, top and outline.
    type Found = (u64, f64, Vec<LandingCurve>);
    let mut found: BTreeMap<u64, Found> = BTreeMap::new();
    let mut tread_types: BTreeSet<u64> = BTreeSet::new();
    let mut run_stairs: BTreeMap<u64, u64> = BTreeMap::new();
    let mut treads: BTreeMap<u64, f64> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "StairsLanding" if landings.contains_key(&id) => {
                if let (Some(stair), Some(top)) = (
                    element_id(&root.fields, "m_stairsId"),
                    number(&root.fields, "m_baseElevation"),
                ) {
                    if let Some(outline) = landing_loop(graph, top) {
                        found.insert(id, (stair, top, outline));
                    }
                }
            }
            "StairsLandingType"
                if flag(&root.fields, "m_hasMonolithicSupport") == Some(false)
                    && flag(&root.fields, "m_hasTread") == Some(true)
                    && flag(&root.fields, "m_useSameTriserAsRun") == Some(true) =>
            {
                tread_types.insert(id);
            }
            "StairsRun" if runs.contains_key(&id) => {
                if let Some(stair) = element_id(&root.fields, "m_stairsId") {
                    run_stairs.insert(id, stair);
                }
            }
            "StairsRunType" => {
                if let Some(thickness) =
                    number(&root.fields, "m_treadThickness").filter(|t| *t > 0.0)
                {
                    treads.insert(id, thickness);
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    let stairs: BTreeMap<u64, u64> = if rf.recording_value_sources() {
        found
            .iter()
            .map(|(id, (stair, _, _))| (*id, *stair))
            .collect()
    } else {
        BTreeMap::new()
    };
    let drawn: BTreeMap<u64, NativeTreadLanding> = found
        .into_iter()
        .filter(|(id, _)| landings.get(id).is_some_and(|t| tread_types.contains(t)))
        .filter_map(|(id, (stair, top_feet, outline))| {
            let thicknesses: Vec<f64> = run_stairs
                .iter()
                .filter(|(_, run_stair)| **run_stair == stair)
                .map(|(run, _)| runs.get(run).and_then(|t| treads.get(t)).copied())
                .collect::<Option<_>>()?;
            let thickness_feet = *thicknesses.first()?;
            thicknesses
                .iter()
                .all(|t| (t - thickness_feet).abs() <= NATIVE_RUN_TOLERANCE_FEET)
                .then_some((
                    id,
                    NativeTreadLanding {
                        outline,
                        top_feet,
                        thickness_feet,
                    },
                ))
        })
        .collect();
    // The landing type's record says the landing is drawn as a tread, and the
    // run types of its stair's runs give the thickness: sources of the body
    // beside the landing's own record (#1368).
    for id in drawn.keys() {
        let (Some(stair), Ok(landing)) = (stairs.get(id), u32::try_from(*id)) else {
            continue;
        };
        if let Some(landing_type) = landings.get(id).and_then(|t| u32::try_from(*t).ok()) {
            rf.attribute_value_source(
                landing_type,
                "native_landing",
                landing,
                "native_landing_type",
            );
        }
        let run_types: BTreeSet<u32> = run_stairs
            .iter()
            .filter(|(_, run_stair)| *run_stair == stair)
            .filter_map(|(run, _)| runs.get(run).and_then(|t| u32::try_from(*t).ok()))
            .collect();
        rf.attribute_value_sources(
            run_types,
            "native_landing",
            landing,
            "native_run_type",
            crate::ifc::element_provenance::CopyRule::Native,
        );
    }
    Ok(drawn)
}
