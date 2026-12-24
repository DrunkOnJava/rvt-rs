//! A wall's `Axis`: the location line Revit's IFC4 export writes beside its
//! `Body`, an `IfcIndexedPolyCurve` in the `Axis` subcontext, `Curve3D`
//! (RE-606).
//!
//! Revit's export of `2024_Core_Interior.rvt` gives every one of its 360
//! walls an `Axis`. rvt-rs must give each of them one too, with the length
//! Revit's has and the same line in the world: the two ends, with the
//! placement chains of both files resolved, as a set (a wall's line may run
//! either way). Walls are matched by `Tag`, the element id. All 360 match,
//! the longest axis 145.5 ft. Runs against `RVT_PROJECT_CORPUS_DIR`:
//! `2024_Core_Interior.rvt` with `../IFC Exports/2024_Core_Interior_slim.ifc`.
//!
//! Those walls end where their box does. Four of the BIM4LCA housing don't:
//! `ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt` (Revit 2024; CC BY-SA
//! 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>), with
//! the ends that Revit's IFC4 export gives them. Three linings of that file are
//! walls that Revit writes as `IfcCovering`, with an `Axis` and an opening all the
//! same, and quantities on the opening (RE-608). Runs against `RVT_NORDIC_LCA_DIR`, a folder holding
//! that `.rvt`.
//!
//! Skips what is absent.

use rvt::RevitFile;
use rvt::ifc::{ExportOptions, run_export, write_step};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Feet. The widest difference measured is 3.3e-6 ft, rvt-rs writing six
/// decimals of a metre.
const LENGTH_TOLERANCE_FEET: f64 = 1e-4;
/// Feet, for each coordinate of an end in the world.
const END_TOLERANCE_FEET: f64 = 1e-4;

/// `#id -> (entity, args)` for every line of a STEP file.
fn entities(step: &str) -> BTreeMap<u64, (String, String)> {
    step.lines()
        .filter_map(|line| {
            let (id, body) = line.strip_prefix('#')?.split_once('=')?;
            let (entity, args) = body.split_once('(')?;
            Some((
                id.trim().parse().ok()?,
                (entity.trim().to_string(), args.to_string()),
            ))
        })
        .collect()
}

/// The references in a piece of argument text.
fn refs(args: &str) -> Vec<u64> {
    args.split('#')
        .skip(1)
        .filter_map(|s| {
            s.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .ok()
        })
        .collect()
}

/// The numbers in a piece of argument text.
fn numbers(text: &str) -> Vec<f64> {
    text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | 'E' | 'e')))
        .filter_map(|s| s.parse().ok())
        .collect()
}

/// The last quoted string of an element's arguments: its `Tag`.
fn tag(args: &str) -> Option<&str> {
    args.rsplit('\'').nth(1)
}

/// The top-level arguments of an entity, `$` and `*` included.
fn arguments(args: &str) -> Vec<&str> {
    let body = args.trim_end().trim_end_matches(';').trim_end_matches(')');
    let mut out = Vec::new();
    let (mut depth, mut start, mut quoted) = (0i32, 0, false);
    for (i, c) in body.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&body[start..]);
    out
}

/// Feet per unit of the file's length unit.
fn feet_per_unit(step: &str) -> f64 {
    let declares = |needle: &str| {
        step.lines()
            .any(|line| line.contains(".LENGTHUNIT.") && line.contains(needle))
    };
    if declares("FOOT") {
        1.0
    } else if declares(".MILLI.") {
        1.0 / 304.8
    } else {
        1.0 / 0.3048
    }
}

type Vec3 = [f64; 3];

/// A frame: its origin and its X, Y and Z axes, in its parent's terms.
#[derive(Clone, Copy)]
struct Frame {
    origin: Vec3,
    axes: [Vec3; 3],
}

const WORLD: Frame = Frame {
    origin: [0.0; 3],
    axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
};

fn unit(v: Vec3) -> Vec3 {
    let n = v.iter().map(|c| c * c).sum::<f64>().sqrt();
    v.map(|c| c / n)
}

fn dot(a: Vec3, b: Vec3) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A point of `frame`'s own terms in its parent's.
fn apply(frame: &Frame, p: Vec3) -> Vec3 {
    std::array::from_fn(|i| {
        frame.origin[i]
            + frame.axes[0][i] * p[0]
            + frame.axes[1][i] * p[1]
            + frame.axes[2][i] * p[2]
    })
}

/// An `IfcAxis2Placement3D` as a frame (lengths in file units).
fn axis_placement(ents: &BTreeMap<u64, (String, String)>, id: u64) -> Option<Frame> {
    let (entity, args) = ents.get(&id)?;
    (entity == "IFCAXIS2PLACEMENT3D").then_some(())?;
    let parts = arguments(args);
    let direction = |part: &str| {
        let (_, dir) = ents.get(refs(part).first()?)?;
        let v = numbers(dir);
        Some([*v.first()?, *v.get(1)?, *v.get(2).unwrap_or(&0.0)])
    };
    let origin = {
        let (_, point) = ents.get(refs(parts.first()?).first()?)?;
        let v = numbers(point);
        [*v.first()?, *v.get(1)?, *v.get(2).unwrap_or(&0.0)]
    };
    let z = unit(
        parts
            .get(1)
            .and_then(|p| direction(p))
            .unwrap_or([0.0, 0.0, 1.0]),
    );
    let x_ref = parts
        .get(2)
        .and_then(|p| direction(p))
        .unwrap_or([1.0, 0.0, 0.0]);
    let along = dot(x_ref, z);
    let x = unit(std::array::from_fn(|i| x_ref[i] - along * z[i]));
    Some(Frame {
        origin,
        axes: [x, cross(z, x), z],
    })
}

/// An `IfcLocalPlacement` chain resolved to the world.
fn placement(ents: &BTreeMap<u64, (String, String)>, id: u64) -> Option<Frame> {
    let (entity, args) = ents.get(&id)?;
    (entity == "IFCLOCALPLACEMENT").then_some(())?;
    let parts = arguments(args);
    let parent = match parts.first()?.trim() {
        "$" => WORLD,
        parent => placement(ents, *refs(parent).first()?)?,
    };
    let local = axis_placement(ents, *refs(parts.get(1)?).first()?)?;
    Some(Frame {
        origin: apply(&parent, local.origin),
        axes: local.axes.map(|axis| {
            std::array::from_fn(|i| {
                parent.axes[0][i] * axis[0]
                    + parent.axes[1][i] * axis[1]
                    + parent.axes[2][i] * axis[2]
            })
        }),
    })
}

/// A wall's `Axis` in the world, in feet: its two ends.
type Line = [Vec3; 2];

/// Every wall's `Axis` by `Tag`; a wall without one is `None`.
fn wall_axes(step: &str) -> BTreeMap<String, Option<Line>> {
    axes_of(step, "IFCWALL")
}

/// The `Axis` of every element of `class` by `Tag`; one without is `None`.
fn axes_of(step: &str, class: &str) -> BTreeMap<String, Option<Line>> {
    let ents = entities(step);
    let scale = feet_per_unit(step);
    ents.values()
        .filter(|(entity, _)| entity == class)
        .filter_map(|(_, args)| {
            let key = tag(args)?.to_string();
            let line = axis_of(&ents, args, scale);
            Some((key, line))
        })
        .collect()
}

fn axis_of(ents: &BTreeMap<u64, (String, String)>, wall: &str, scale: f64) -> Option<Line> {
    let parts = arguments(wall);
    let frame = placement(ents, *refs(parts.get(5)?).first()?)?;
    let (_, shape) = ents.get(refs(parts.get(6)?).first()?)?;
    let axis_curve = refs(shape)
        .into_iter()
        .filter_map(|rep| ents.get(&rep))
        .filter(|(entity, args)| entity == "IFCSHAPEREPRESENTATION" && args.contains("'Axis'"))
        .find_map(|(_, args)| refs(args).last().copied())?;
    let (entity, args) = ents.get(&axis_curve)?;
    (entity == "IFCINDEXEDPOLYCURVE").then_some(())?;
    let (_, list) = ents.get(refs(args).first()?)?;
    let v = numbers(list);
    let end = |at: usize| {
        let p = [*v.get(at)?, *v.get(at + 1)?, *v.get(at + 2)?];
        Some(apply(&frame, p).map(|c| c * scale))
    };
    Some([end(0)?, end(3)?])
}

fn length(line: &Line) -> f64 {
    (0..3)
        .map(|i| (line[0][i] - line[1][i]).powi(2))
        .sum::<f64>()
        .sqrt()
}

fn near(a: Vec3, b: Vec3) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (x - y).abs() <= END_TOLERANCE_FEET)
}

fn same_ends(ours: &Line, theirs: &Line) -> bool {
    (near(ours[0], theirs[0]) && near(ours[1], theirs[1]))
        || (near(ours[0], theirs[1]) && near(ours[1], theirs[0]))
}

/// (ElementId, the ends of Revit's `Axis`), model feet.
const HOUSING_AXES: [(&str, Line); 4] = [
    // Several layers, some of which go up to 1.33 ft past the line at both ends.
    (
        "1346772",
        [
            [-114.9780, 84.8788, 170.6037],
            [-114.9780, 68.8683, 170.6037],
        ],
    ),
    (
        "1347014",
        [[-79.7417, 42.2278, 160.2034], [-88.2719, 42.2278, 160.2034]],
    ),
    // Several layers, all but one of which stop up to 1.33 ft short of it.
    (
        "1346580",
        [[-78.8559, 46.7882, 170.6037], [-78.8559, 41.3420, 170.6037]],
    ),
    // One layer, and a base that Revit cuts 6.89 ft above the level it's drawn from.
    (
        "1695217",
        [[-81.3004, 61.1583, 187.1063], [-86.7138, 61.1583, 187.1063]],
    ),
];

/// Linings of the housing: (ElementId, the ends of Revit's `Axis`, whether an opening cuts it).
const HOUSING_LININGS: [(&str, Line, bool); 3] = [
    (
        "1496178",
        [[-56.3329, 66.7685, 180.2165], [-56.3329, 60.4365, 180.2165]],
        true,
    ),
    // Revit cuts an opening from it, too, and rvt-rs cuts the hole into its body.
    (
        "1566654",
        [[-51.6413, 60.4365, 200.5577], [-51.6413, 66.7685, 200.5577]],
        false,
    ),
    (
        "1703807",
        [[-63.7640, 56.9752, 160.9908], [-51.5264, 56.9752, 160.9908]],
        true,
    ),
];

/// The Tags of the elements of `class` that an opening is cut from.
fn opened(step: &str, class: &str) -> Vec<String> {
    let ents = entities(step);
    ents.values()
        .filter(|(entity, _)| entity == "IFCRELVOIDSELEMENT")
        .filter_map(|(_, args)| ents.get(refs(arguments(args).get(4)?).first()?))
        .filter(|(entity, _)| entity == class)
        .filter_map(|(_, args)| Some(tag(args)?.to_string()))
        .collect()
}

/// The quantities of the opening tagged `opening`, metres.
fn opening_quantities(step: &str, opening: &str) -> BTreeMap<String, f64> {
    let ents = entities(step);
    let scale = feet_per_unit(step) * 0.3048;
    let of_class = |id: &u64, class: &str| ents.get(id).filter(|(entity, _)| entity == class);
    let mut out = BTreeMap::new();
    for (entity, args) in ents.values() {
        let parts = arguments(args);
        let (true, [.., related, set]) = (entity == "IFCRELDEFINESBYPROPERTIES", &parts[..]) else {
            continue;
        };
        let related = refs(related);
        let mut openings = related
            .iter()
            .filter_map(|id| of_class(id, "IFCOPENINGELEMENT"));
        let Some((_, set)) = refs(set)
            .first()
            .and_then(|id| of_class(id, "IFCELEMENTQUANTITY"))
            .filter(|_| openings.any(|(_, args)| tag(args) == Some(opening)))
        else {
            continue;
        };
        for (_, quantity) in refs(set).iter().filter_map(|id| ents.get(id)) {
            let parts = arguments(quantity);
            if let (Some(name), Some(value)) = (parts.first(), parts.get(3)) {
                let value = numbers(value).first().map(|value| value * scale);
                out.extend(value.map(|value| (name.trim_matches('\'').to_string(), value)));
            }
        }
    }
    out
}

type Quantities = &'static [(&'static str, f64)];

/// What Revit gives two of those linings' openings, metres. The first is a rectangle of the
/// wall's own edited profile, the second a rectangular wall opening.
const LINING_OPENINGS: [(&str, Quantities); 2] = [
    ("1496195", &[("Height", 1.695), ("Width", 0.9)]),
    (
        "1704042",
        &[("Depth", 0.07), ("Height", 2.1), ("Width", 1.0)],
    ),
];

#[test]
fn nordic_housing_concrete_wall_axes_are_revits() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let path = dir.join("ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt");
    if !path.exists() {
        eprintln!("skipping: model absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let run = run_export(&mut rf, &ExportOptions::default()).expect("export");
    let step = write_step(&run.model);
    let ours = wall_axes(&step);
    for (id, revit) in HOUSING_AXES {
        let line = ours.get(id).and_then(Option::as_ref);
        assert!(
            line.is_some_and(|line| same_ends(line, &revit)),
            "wall {id}: {line:?}, Revit's {revit:?}"
        );
    }
    let (linings, opened) = (axes_of(&step, "IFCCOVERING"), opened(&step, "IFCCOVERING"));
    for (id, revit, cut) in HOUSING_LININGS {
        let line = linings.get(id).and_then(Option::as_ref);
        assert!(
            line.is_some_and(|line| same_ends(line, &revit)),
            "lining {id}: {line:?}, Revit's {revit:?}"
        );
        assert_eq!(opened.iter().any(|tag| tag == id), cut, "opening of {id}");
    }
    for (id, revit) in LINING_OPENINGS {
        let ours = opening_quantities(&step, id);
        let same = ours.len() == revit.len()
            && revit.iter().all(|(name, metres)| {
                ours.get(*name)
                    .is_some_and(|held| (held - metres).abs() <= 1e-5)
            });
        assert!(same, "opening {id}: {ours:?}, Revit's {revit:?}");
    }
}

#[test]
fn core_interior_wall_axes_are_revits() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let rvt = dir.join("2024_Core_Interior.rvt");
    let reference = dir.join("../IFC Exports/2024_Core_Interior_slim.ifc");
    if !rvt.exists() || !reference.exists() {
        eprintln!("skipping: no Core Interior model and reference export");
        return;
    }
    let theirs = wall_axes(&std::fs::read_to_string(&reference).expect("reference IFC"));
    let mut rf = RevitFile::open(&rvt).expect("open");
    let run = run_export(&mut rf, &ExportOptions::default()).expect("export");
    let ours = wall_axes(&write_step(&run.model));

    let with_axis: Vec<(&String, &Line)> = theirs
        .iter()
        .filter_map(|(key, line)| Some((key, line.as_ref()?)))
        .collect();
    assert_eq!(with_axis.len(), 360, "walls Revit gives an Axis");
    let ours_for = |key: &String| ours.get(key).and_then(Option::as_ref);
    let without: Vec<_> = with_axis
        .iter()
        .filter(|(key, _)| ours_for(key).is_none())
        .map(|(key, _)| key)
        .collect();
    assert!(
        without.is_empty(),
        "walls rvt-rs gives no Axis: {without:?}"
    );
    let length_off: Vec<_> = with_axis
        .iter()
        .filter(|(key, revit)| {
            ours_for(key)
                .is_some_and(|line| (length(line) - length(revit)).abs() > LENGTH_TOLERANCE_FEET)
        })
        .map(|(key, _)| key)
        .collect();
    assert!(length_off.is_empty(), "Axis length differs: {length_off:?}");
    let ends_off: Vec<_> = with_axis
        .iter()
        .filter(|(key, revit)| ours_for(key).is_some_and(|line| !same_ends(line, revit)))
        .map(|(key, _)| key)
        .collect();
    assert!(ends_off.is_empty(), "Axis ends differ: {ends_off:?}");
}
