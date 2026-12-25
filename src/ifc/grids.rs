//! The grid lines of each storey, as Revit's IFC4 exports write them (RE-539).
//!
//! Revit has one grid line for the whole height of a building and IFC4 a grid for a
//! storey, so Revit's exporter gives each storey an `IfcGrid` with every line that crosses
//! its elevation. Lines of one direction are one set of axes. revit-ifc's `GridExporter`
//! says how the sets are put together (CLEANROOM.md source 5; read and cited, no code
//! copied), and Revit's exports of five projects confirm it, sets, order and all, on 39
//! grids of 736 axes:
//!
//! - arcs of one centre are one grid with the straight lines that run through it, the arcs
//!   its U axes and the lines its V axes, which are in no other grid of the storey. Arcs
//!   without such a line are no grid (a project of ours that Revit 2024 to 2027 exported);
//! - two directions square to each other are one grid, its U and V axes, each set with the
//!   lines that run the other way after its own;
//! - what is left after those, or three directions in all, is a grid of up to three sets,
//!   U, V and W;
//! - lines of a single direction are no grid.
//!
//! A grid's GlobalId is a hash of its name, the directions of its sets (or its arcs' centre)
//! and its storey's GlobalId. Revit 2026 runs every straight line the other way to Revit 2025
//! and earlier, so the directions of one file differ between the two. From Revit 2026 on, a
//! line that runs against its set is written turned round, and from 2027 an arc drawn
//! clockwise is, both with `SameSense` false.

use super::Storey;
use super::entities::{GridAxis, IfcEntity};
use crate::RevitFile;
use crate::native_grids::{NativeGrid, NativeGridArc};
use crate::partition_element_records::LeftOutElement;
use std::cmp::Ordering;
use std::collections::BTreeSet;

/// The name Revit's exporter gives a grid that has no IFC name of its own.
const DEFAULT_NAME: &str = "Default Grid";

/// revit-ifc's `MathUtil.Eps`.
const EPS: f64 = 1e-9;

/// The reason a grid line that is neither a level line nor a level arc is left out, in the
/// diagnostics.
const NOT_STRAIGHT: &str = "grid_line_not_straight";

/// The reason an arc is left out that no straight grid line runs through the centre of on
/// any storey, in the diagnostics. Revit's exporter leaves it out, and an `IfcGrid` needs
/// two sets of axes.
const NO_LINE_THROUGH: &str = "grid_arc_without_line_through_centre";

/// The reason a straight line is left out that is in no grid on any storey it crosses, since no
/// line of another direction is left to go with it, in the diagnostics. Revit's exporter leaves
/// such a line out too.
const ALONE: &str = "grid_line_alone_in_its_direction";

/// The reason a line is left out that crosses the elevation of no storey, in the diagnostics.
const NO_STOREY: &str = "grid_line_crosses_no_storey";

/// The most directions a file's grid lines may run in, and the most axes its storeys may
/// hold together. No building comes near either; a damaged file could otherwise ask for
/// more axes than memory holds.
const MOST_DIRECTIONS: usize = 1 << 10;
const MOST_AXES: usize = 1 << 20;

/// The reason the lines of a file past either limit are left out, in the diagnostics.
const TOO_MANY: &str = "grid_line_beyond_limit";

/// The release from which Revit runs a straight grid line the other way.
const REVERSED_FROM: u32 = 2026;

/// The release from which Revit writes every arc anticlockwise.
const ANTICLOCKWISE_FROM: u32 = 2027;

/// The lines of one direction.
struct Set<'a> {
    direction: [f64; 2],
    lines: Vec<&'a NativeGrid>,
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// revit-ifc's `XYZComparer`: by X, then by Y, equal within [`EPS`].
fn compare(a: [f64; 2], b: [f64; 2]) -> Ordering {
    for (a, b) in a.into_iter().zip(b) {
        if a < b - EPS {
            return Ordering::Less;
        }
        if a > b + EPS {
            return Ordering::Greater;
        }
    }
    Ordering::Equal
}

/// `lines` by direction, sorted, each set in the order of its ElementIds. `None` past
/// [`MOST_DIRECTIONS`].
fn by_direction(lines: Vec<&NativeGrid>, sign: f64) -> Option<Vec<Set<'_>>> {
    let mut sets: Vec<Set> = Vec::new();
    for line in lines {
        let direction = line.direction.map(|v| v * sign);
        match sets.binary_search_by(|set| compare(set.direction, direction)) {
            Ok(at) => sets[at].lines.push(line),
            Err(_) if sets.len() == MOST_DIRECTIONS => return None,
            Err(at) => sets.insert(
                at,
                Set {
                    direction,
                    lines: vec![line],
                },
            ),
        }
    }
    Some(sets)
}

/// Of the other directions in `sets`, the one nearest to `direction`, whichever way round it's
/// drawn.
fn nearest_other(direction: [f64; 2], sets: &[Set]) -> Option<[f64; 2]> {
    let turned = |other: &[f64; 2]| (direction[0] * other[1] - direction[1] * other[0]).abs();
    sets.iter()
        .map(|set| match dot(direction, set.direction) < 0.0 {
            true => set.direction.map(|v| -v),
            false => set.direction,
        })
        .filter(|other| compare(direction, *other).is_ne())
        .min_by(|a, b| turned(a).total_cmp(&turned(b)))
}

/// The arcs of one centre.
struct Round<'a> {
    center: [f64; 2],
    arcs: Vec<&'a NativeGridArc>,
}

/// `arcs` by centre, sorted, each set in the order of its ElementIds. `None` past
/// [`MOST_DIRECTIONS`].
fn by_center(arcs: Vec<&NativeGridArc>) -> Option<Vec<Round<'_>>> {
    let mut rounds: Vec<Round> = Vec::new();
    for arc in arcs {
        match rounds.binary_search_by(|round| compare(round.center, arc.center)) {
            Ok(at) => rounds[at].arcs.push(arc),
            Err(_) if rounds.len() == MOST_DIRECTIONS => return None,
            Err(at) => rounds.insert(
                at,
                Round {
                    center: arc.center,
                    arcs: vec![arc],
                },
            ),
        }
    }
    Some(rounds)
}

/// Whether a line that reaches from `reach`'s first height to its second crosses the one `at`.
fn crosses(reach: [f64; 2], at: f64) -> bool {
    reach[0] <= at + EPS && at - EPS <= reach[1]
}

/// Whether `line`, drawn on at both ends, runs through `center`.
fn runs_through(line: &NativeGrid, center: [f64; 2]) -> bool {
    let [x, y] = [0, 1].map(|i| center[i] - line.ends[0][i]);
    (x * line.direction[1] - y * line.direction[0]).abs() < EPS
}

/// The lines of `sets` that run through `center`, taken out of them.
fn take_through<'a>(sets: &mut Vec<Set<'a>>, center: [f64; 2]) -> Vec<&'a NativeGrid> {
    let mut through = Vec::new();
    for set in sets.iter_mut() {
        set.lines.retain(|line| {
            let runs = runs_through(line, center);
            if runs {
                through.push(*line);
            }
            !runs
        });
    }
    sets.retain(|set| !set.lines.is_empty());
    through
}

/// The grids `sets` make, each its sets of axes.
fn grids_of(mut sets: Vec<Set<'_>>) -> Vec<Vec<Set<'_>>> {
    let mut grids = Vec::new();
    // No set before this one has a set square to it.
    let mut from = 0;
    while sets.len() > 1 && sets.len() != 3 {
        let square = |u: usize| {
            (0..sets.len()).find(|&v| dot(sets[u].direction, sets[v].direction).abs() < EPS)
        };
        let Some((u, v)) = (from..sets.len()).find_map(|u| Some((u, square(u)?))) else {
            break;
        };
        let axes = [u, v].map(|own| {
            let direction = sets[own].direction;
            let mut lines = std::mem::take(&mut sets[own].lines);
            // After its own lines, the first set of the ones that run the other way.
            let other = |set: &Set| (dot(set.direction, direction) + 1.0).abs() <= 2.0 * EPS;
            if let Some(at) = sets.iter().position(other) {
                lines.append(&mut sets[at].lines);
            }
            Set { direction, lines }
        });
        from = sets[..u].iter().filter(|set| !set.lines.is_empty()).count();
        sets.retain(|set| !set.lines.is_empty());
        grids.push(Vec::from(axes));
    }
    let mut rest = sets.into_iter();
    loop {
        let set: Vec<Set> = rest.by_ref().take(3).collect();
        if set.len() < 2 {
            break;
        }
        grids.push(set);
    }
    grids
}

/// A point or direction in plan as Revit prints it.
fn printed(point: [f64; 2]) -> String {
    let number = |v: f64| {
        let text = format!("{v:.9}");
        match text.strip_prefix('-') {
            Some(digits) if digits.bytes().all(|b| matches!(b, b'0' | b'.')) => digits.to_string(),
            _ => text,
        }
    };
    let [x, y] = point.map(number);
    format!("({x}, {y}, {})", number(0.0))
}

/// Give each of `storeys` the grids of the lines that cross it.
pub(super) fn attach(
    rf: &mut RevitFile,
    entities: &mut Vec<IfcEntity>,
    storeys: &[Storey],
    revit_version: Option<u32>,
) {
    if storeys.is_empty() {
        return;
    }
    let Ok(read) = crate::native_grids::grids(rf) else {
        return;
    };
    let left_out = |id: u64| LeftOutElement {
        element_id: u32::try_from(id).ok(),
        class: "Grid".into(),
        stream: None,
        offset: None,
        detail: None,
    };
    rf.note_left_out(NOT_STRAIGHT, read.others.iter().copied().map(left_out));
    let from = |release: u32| revit_version.is_some_and(|version| version >= release);
    let reversed = from(REVERSED_FROM);
    let sign = if reversed { -1.0 } else { 1.0 };
    if (read.lines.len() + read.arcs.len()).saturating_mul(storeys.len()) > MOST_AXES
        || by_direction(read.lines.iter().collect(), sign).is_none()
        || by_center(read.arcs.iter().collect()).is_none()
    {
        let ids = read.lines.iter().map(|line| line.element_id);
        let ids = ids.chain(read.arcs.iter().map(|arc| arc.element_id));
        rf.note_left_out(TOO_MANY, ids.map(left_out));
        return;
    }
    let straight = |line: &NativeGrid, same_sense: bool| {
        let [start, end] = line.ends;
        let turned = reversed && same_sense;
        GridAxis {
            name: line.name.clone(),
            start_feet: if turned { end } else { start },
            end_feet: if turned { start } else { end },
            through_feet: None,
            same_sense,
        }
    };
    let curved = |arc: &NativeGridArc| {
        let [start, through, end] = arc.points;
        let turned = from(ANTICLOCKWISE_FROM) && !arc.anticlockwise;
        GridAxis {
            name: arc.name.clone(),
            start_feet: if turned { end } else { start },
            end_feet: if turned { start } else { end },
            through_feet: Some(through),
            same_sense: !turned,
        }
    };
    let mut written: BTreeSet<u64> = BTreeSet::new();
    for (storey, level) in storeys.iter().enumerate() {
        let at = level.elevation_feet;
        // Of the storeys at one elevation Revit gives the grids to the Level with the highest
        // ElementId, the last of them here: its exporter puts a Level before those that it
        // has at the same elevation already (revit-ifc `LevelInfoCache`, `DuplicateKeyComparer`).
        if storeys[storey + 1..]
            .iter()
            .any(|above| above.elevation_feet == at)
        {
            continue;
        }
        let lines = read.lines.iter().filter(|line| crosses(line.reach, at));
        let arcs = read.arcs.iter().filter(|arc| crosses(arc.reach, at));
        let mut sets = by_direction(lines.collect(), sign).unwrap_or_default();
        let mut grid = |axes: Vec<Vec<GridAxis>>, key: String| {
            entities.push(IfcEntity::Grid {
                storey,
                name: DEFAULT_NAME.into(),
                axes,
                global_id_key: revit_version.map(|_| key),
            });
        };
        for round in by_center(arcs.collect()).unwrap_or_default() {
            let through = take_through(&mut sets, round.center);
            let Some(first) = through.first() else {
                continue;
            };
            written.extend(round.arcs.iter().map(|arc| arc.element_id));
            let arcs = round.arcs.iter().map(|arc| curved(arc));
            written.extend(through.iter().map(|line| line.element_id));
            // These run any way, and only one that runs just as the first does has its sense.
            let same = |line: &NativeGrid| compare(line.direction, first.direction).is_eq();
            let lines = through.iter().map(|line| straight(line, same(line)));
            grid(vec![arcs.collect(), lines.collect()], printed(round.center));
        }
        for sets in grids_of(sets) {
            let directions: Vec<String> = sets.iter().map(|set| printed(set.direction)).collect();
            written.extend(sets.iter().flat_map(|set| &set.lines).map(|l| l.element_id));
            let axes = sets.iter().map(|set| {
                let same = |line: &NativeGrid| dot(line.direction, set.direction) * sign > 0.0;
                set.lines
                    .iter()
                    .map(|line| straight(line, same(line)))
                    .collect()
            });
            grid(axes.collect(), directions.join(":"));
        }
    }
    let crosses_one = |reach: [f64; 2]| {
        let mut elevations = storeys.iter().map(|level| level.elevation_feet);
        elevations.any(|at| crosses(reach, at))
    };
    let unwritten = |id: u64| !written.contains(&id);
    // Each direction with the one nearest to it: a line that looks parallel to others can be left
    // alone by a turn in the ninth decimal.
    let sets = by_direction(read.lines.iter().collect(), 1.0).unwrap_or_default();
    let nearest: Vec<_> = sets
        .iter()
        .map(|set| nearest_other(set.direction, &sets))
        .collect();
    for line in read.lines.iter().filter(|line| unwritten(line.element_id)) {
        let mut out = left_out(line.element_id);
        if crosses_one(line.reach) {
            let [x, y] = line.direction;
            let at = sets.binary_search_by(|set| compare(set.direction, line.direction));
            let other = match at.ok().and_then(|at| nearest[at]) {
                Some([x, y]) => format!(", and nearest to it others along ({x}, {y})"),
                None => String::new(),
            };
            out.detail = Some(format!("runs along ({x}, {y}){other}"));
            rf.note_left_out(ALONE, [out]);
        } else {
            rf.note_left_out(NO_STOREY, [out]);
        }
    }
    for arc in read.arcs.iter().filter(|arc| unwritten(arc.element_id)) {
        let through = crosses_one(arc.reach);
        let reason = if through { NO_LINE_THROUGH } else { NO_STOREY };
        rf.note_left_out(reason, [left_out(arc.element_id)]);
    }
}
