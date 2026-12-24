//! RE-593: a wall of a project that Revit 2019 saved has the box and volume that Revit gives it.
//!
//! The two projects in `corpus/original-walls-2019` have the same plan: four outer walls, one of
//! them at 60 degrees to the others, an inner wall that ends at that one and one that ends at a
//! straight one, of one layer and of three, with an opening in two of them. The figures are
//! those of Revit 2024's export of the files, which writes each layer of a wall by itself. That
//! of Revit 2019 beside them writes each wall in one piece, so it doesn't have the corners.

use rvt::RevitFile;
use rvt::ifc::element_meshes::{ElementBody, ElementMesh, for_each_element_mesh};
use rvt::ifc::{ExportOptions, run_export};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// A wall's lowest and highest corner, feet, and its volume, cubic feet.
type Measures = ([f64; 3], [f64; 3], f64);

/// Each wall of a project, by its ElementId.
const FUNCTION: [(u32, Measures); 6] = [
    (
        2461,
        ([-0.6630, -0.3281, 0.0], [39.8622, 0.3281, 9.8425], 244.7340),
    ),
    (
        2462,
        ([38.8780, 0.3281, 0.0], [39.8622, 26.7388, 9.8425], 255.8548),
    ),
    (
        2464,
        (
            [14.3959, 25.7546, 0.0],
            [38.8780, 26.7388, 9.8425],
            234.4181,
        ),
    ),
    (
        2465,
        (
            [-0.6061, -0.2297, 0.0],
            [15.3430, 26.7388, 9.8425],
            225.4200,
        ),
    ),
    (
        2466,
        ([7.8609, 12.7953, 0.0], [22.9659, 13.4514, 9.8425], 96.3298),
    ),
    (
        2467,
        ([25.8366, 14.7638, 0.0], [26.6568, 25.7546, 9.8425], 88.7281),
    ),
];
const PARAMETERS: [(u32, Measures); 6] = [
    (
        2467,
        ([-0.5683, -0.3281, 0.0], [39.8622, 0.3281, 9.8425], 241.1252),
    ),
    (
        2468,
        ([38.8780, 0.3281, 0.0], [39.8622, 25.7546, 9.8425], 246.3198),
    ),
    (
        2469,
        (
            [14.3959, 25.7546, 0.0],
            [39.8622, 26.7388, 9.8425],
            243.9531,
        ),
    ),
    (
        2470,
        (
            [-0.6630, -0.3281, 0.0],
            [15.3430, 26.7388, 9.8425],
            229.0289,
        ),
    ),
    (
        2471,
        ([7.8609, 12.7953, 0.0], [22.9659, 13.4514, 9.8425], 96.3298),
    ),
    (
        2472,
        ([25.8366, 14.7638, 0.0], [26.6568, 25.7546, 9.8425], 88.7281),
    ),
];

/// The wall at 60 degrees in each project. In Revit's its finish layer of 25 mm goes on past the
/// end of the wall it meets, to that one's outer face, 300 mm further north. Here it ends at the
/// inner face as the other two layers do.
const FINISH_ENDS_EARLY: [u32; 2] = [2465, 2470];
const FEET_PER_MM: f64 = 1.0 / 304.8;

/// The volume and the corners of what's drawn, in the model's axes.
fn measures(mesh: &ElementMesh<'_>) -> Measures {
    let m = mesh.matrix.map(f64::from);
    let placed = |p: [f64; 3]| {
        [0, 1, 2].map(|row| m[row] * p[0] + m[4 + row] * p[1] + m[8 + row] * p[2] + m[12 + row])
    };
    let (corners, volume): (Vec<[f64; 3]>, f64) = match mesh.body {
        ElementBody::Mesh { positions, indices } => {
            let corners: Vec<[f64; 3]> = indices
                .iter()
                .map(|&index| {
                    let at = index as usize * 3;
                    placed([0, 1, 2].map(|axis| f64::from(positions[at + axis])))
                })
                .collect();
            let from = corners[0];
            let six = |triangle: &[[f64; 3]]| {
                let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                    .map(|p| [p[0] - from[0], p[1] - from[1], p[2] - from[2]]);
                a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0])
            };
            // A body of faces has each of them from both sides, first as it was made.
            let mut seen = BTreeSet::new();
            let volume = corners
                .chunks_exact(3)
                .filter(|triangle| {
                    let mut face =
                        [triangle[0], triangle[1], triangle[2]].map(|p| p.map(f64::to_bits));
                    face.sort_unstable();
                    seen.insert(face)
                })
                .map(six)
                .sum::<f64>()
                .abs()
                / 6.0;
            (corners, volume)
        }
        // The unit cube.
        _ => {
            let half = |bit: u32, i: u32| if i >> bit & 1 == 0 { -0.5 } else { 0.5 };
            let corners = (0..8).map(|i| placed([half(0, i), half(1, i), half(2, i)]));
            let edges = m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9])
                + m[8] * (m[1] * m[6] - m[2] * m[5]);
            (corners.collect(), edges.abs())
        }
    };
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in corners {
        for axis in 0..3 {
            low[axis] = low[axis].min(p[axis]);
            high[axis] = high[axis].max(p[axis]);
        }
    }
    (low, high, volume)
}

fn holds(file: &str, walls: &[(u32, Measures)]) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-walls-2019");
    let mut rf = RevitFile::open(folder.join(file)).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    let mut drawn: BTreeMap<u32, Measures> = BTreeMap::new();
    for_each_element_mesh(&model, |mesh| {
        let Some(id) = mesh
            .element_id
            .filter(|id| walls.iter().any(|(wall, _)| wall == id))
        else {
            return;
        };
        let (low, high, volume) = measures(&mesh);
        let whole = drawn
            .entry(id)
            .or_insert(([f64::INFINITY; 3], [f64::NEG_INFINITY; 3], 0.0));
        for axis in 0..3 {
            whole.0[axis] = whole.0[axis].min(low[axis]);
            whole.1[axis] = whole.1[axis].max(high[axis]);
        }
        whole.2 += volume;
    });
    for (id, (revit_low, mut revit_high, mut revit_volume)) in walls.iter().copied() {
        if FINISH_ENDS_EARLY.contains(&id) {
            let north = 300.0 * FEET_PER_MM;
            let along = north / 60.0_f64.to_radians().sin();
            revit_high[1] -= north;
            revit_volume -= along * 25.0 * FEET_PER_MM * revit_high[2];
        }
        let (low, high, volume) = drawn[&id];
        for axis in 0..3 {
            assert!(
                (low[axis] - revit_low[axis]).abs() < 1e-3
                    && (high[axis] - revit_high[axis]).abs() < 1e-3,
                "{file}, wall {id}: {low:?} to {high:?}, Revit's {revit_low:?} to {revit_high:?}"
            );
        }
        assert!(
            (volume - revit_volume).abs() < 1e-3 * revit_volume,
            "{file}, wall {id}: {volume:.4} cubic feet, Revit's {revit_volume:.4}"
        );
    }
}

#[test]
fn walls_of_every_function_have_revits_box_and_volume() {
    holds("walls-2019-function.rvt", &FUNCTION);
}

#[test]
fn walls_with_parameters_have_revits_box_and_volume() {
    holds("walls-2019-parameters.rvt", &PARAMETERS);
}
