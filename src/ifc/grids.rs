//! The grid lines of each storey, as Revit's IFC4 exports write them (RE-539).
//!
//! Revit has one grid line for the whole height of a building and IFC4 a grid for a
//! storey, so Revit's exporter gives each storey an `IfcGrid` with every line that crosses
//! its elevation. Lines of one direction are one set of axes. revit-ifc's `GridExporter`
//! says how the sets are put together (CLEANROOM.md source 5; read and cited, no code
//! copied), and Revit's exports of five projects confirm it, sets, order and all, on 39
//! grids of 736 axes:
//!
//! - two directions square to each other are one grid, its U and V axes, each set with the
//!   lines that run the other way after its own;
//! - what is left after those, or three directions in all, is a grid of up to three sets,
//!   U, V and W;
//! - lines of a single direction are no grid.
//!
//! A grid's GlobalId is a hash of its name, the directions of its sets and its storey's
//! GlobalId. Revit 2026 runs every line the other way to Revit 2024, so the directions of
//! one file differ between the two. No export by Revit 2025 at hand holds a grid, so a
//! file of that release gets rvt-rs's own GlobalId.

use super::Storey;
use super::entities::{GridAxis, IfcEntity};
use crate::RevitFile;
use crate::native_grids::NativeGrid;
use crate::partition_element_records::LeftOutElement;
use std::cmp::Ordering;

/// The name Revit's exporter gives a grid that has no IFC name of its own.
const DEFAULT_NAME: &str = "Default Grid";

/// revit-ifc's `MathUtil.Eps`.
const EPS: f64 = 1e-9;

/// The reason a curved or sloping grid line is left out, in the diagnostics.
const NOT_STRAIGHT: &str = "grid_line_not_straight";

/// The release from which Revit runs a grid line the other way, and the last whose way is
/// known to be the first one.
const REVERSED_FROM: u32 = 2026;
const FORWARD_TO: u32 = 2024;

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

/// `lines` by direction, sorted, each set in the order of its ElementIds.
fn by_direction(lines: Vec<&NativeGrid>, sign: f64) -> Vec<Set<'_>> {
    let mut sets: Vec<Set> = Vec::new();
    for line in lines {
        let direction = line.direction.map(|v| v * sign);
        match sets
            .iter()
            .position(|set| compare(direction, set.direction) != Ordering::Greater)
        {
            Some(at) if compare(direction, sets[at].direction) == Ordering::Equal => {
                sets[at].lines.push(line);
            }
            at => sets.insert(
                at.unwrap_or(sets.len()),
                Set {
                    direction,
                    lines: vec![line],
                },
            ),
        }
    }
    sets
}

/// The grids `sets` make, each its sets of axes.
fn grids_of(mut sets: Vec<Set<'_>>) -> Vec<Vec<Set<'_>>> {
    let mut grids = Vec::new();
    while sets.len() > 1 && sets.len() != 3 {
        let square = |u: usize| {
            (0..sets.len()).find(|&v| dot(sets[u].direction, sets[v].direction).abs() < EPS)
        };
        let Some((u, v)) = (0..sets.len()).find_map(|u| Some((u, square(u)?))) else {
            break;
        };
        let directions = [sets[u].direction, sets[v].direction];
        let axes = directions.map(|direction| {
            let mut taken = Set {
                direction,
                lines: Vec::new(),
            };
            // Its own lines, then the first set of the ones that run the other way.
            let own = |set: &Set| compare(set.direction, direction) == Ordering::Equal;
            let other = |set: &Set| (dot(set.direction, direction) + 1.0).abs() <= 2.0 * EPS;
            let found = [sets.iter().position(own), sets.iter().position(other)];
            for at in found.into_iter().flatten() {
                taken.lines.extend(&sets[at].lines);
            }
            taken
        });
        let used: Vec<u64> = axes
            .iter()
            .flat_map(|set| set.lines.iter().map(|line| line.element_id))
            .collect();
        for set in &mut sets {
            set.lines.retain(|line| !used.contains(&line.element_id));
        }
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

/// A direction as Revit prints a point.
fn printed(direction: [f64; 2]) -> String {
    let number = |v: f64| {
        let text = format!("{v:.9}");
        match text.strip_prefix('-') {
            Some(digits) if digits.bytes().all(|b| matches!(b, b'0' | b'.')) => digits.to_string(),
            _ => text,
        }
    };
    let [x, y] = direction.map(number);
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
    rf.note_left_out(
        NOT_STRAIGHT,
        read.others.iter().map(|&id| LeftOutElement {
            element_id: u32::try_from(id).ok(),
            class: "Grid".into(),
            stream: None,
            offset: None,
            detail: None,
        }),
    );
    let reversed = revit_version.is_some_and(|version| version >= REVERSED_FROM);
    let known = revit_version.is_some_and(|version| version <= FORWARD_TO) || reversed;
    let sign = if reversed { -1.0 } else { 1.0 };
    for (storey, level) in storeys.iter().enumerate() {
        let at = level.elevation_feet;
        // Of two storeys at one elevation Revit gives the grids to the first.
        if storeys[..storey]
            .iter()
            .any(|below| below.elevation_feet == at)
        {
            continue;
        }
        let crossing = read
            .lines
            .iter()
            .filter(|line| line.reach[0] <= at + EPS && at - EPS <= line.reach[1])
            .collect();
        for sets in grids_of(by_direction(crossing, sign)) {
            let directions: Vec<String> = sets.iter().map(|set| printed(set.direction)).collect();
            let axes = sets
                .iter()
                .map(|set| {
                    set.lines
                        .iter()
                        .map(|line| {
                            let [start, end] = if reversed {
                                [line.ends[1], line.ends[0]]
                            } else {
                                line.ends
                            };
                            GridAxis {
                                name: line.name.clone(),
                                start_feet: start,
                                end_feet: end,
                                same_sense: dot(line.direction, set.direction) * sign > 0.0,
                            }
                        })
                        .collect()
                })
                .collect();
            entities.push(IfcEntity::Grid {
                storey,
                name: DEFAULT_NAME.into(),
                axes,
                global_id_key: known.then(|| directions.join(":")),
            });
        }
    }
}
