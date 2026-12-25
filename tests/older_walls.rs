//! RE-593: a wall of a project that Revit 2019 saved has the box and volume that Revit gives it.
//!
//! The two projects in `corpus/original-walls-2019` have the same plan: four outer walls, one of
//! them at 60 degrees to the others, an inner wall that ends at that one and one that ends at a
//! straight one, of one layer and of three, with an opening in two of them. The figures are
//! those of Revit 2024's export of the files, which writes each layer of a wall by itself. That
//! of Revit 2019 beside them writes each wall in one piece, so it doesn't have the corners.
//!
//! RE-596: such a wall has the areas and volumes that Revit 2024 gives it, too. Revit 2019's
//! export has the net ones, and calls them gross.
//!
//! RE-601, RE-621: each has the `Length` and the `GrossFootprintArea` of Revit 2019's export, which
//! are the wall's own. Revit 2024's has them only on a wall of one layer, and on the others the
//! length of the whole location line. So have the six walls of `corpus/original-rooms-2020`, as
//! Revit 2020 exports them (#1584).

use rvt::RevitFile;
use rvt::ifc::element_meshes::{ElementBody, ElementMesh, for_each_element_mesh};
use rvt::ifc::entities::{IfcEntity, PropertyValue};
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

/// Each wall's `NetSideArea` and `NetVolume`, its `GrossSideArea` and `GrossVolume` where
/// rvt-rs writes them, and its `Length` and `GrossFootprintArea`, in metres. The south wall's side
/// has more to it than its one opening, since two walls stop against it, so it's left without the
/// gross ones.
type Quantities = ([f64; 2], Option<[f64; 2]>, [f64; 2]);
const FUNCTION_QUANTITIES: [(u32, Quantities); 6] = [
    (2461, ([35.1362, 6.9926], None, [12.3521, 2.4589])),
    (
        2462,
        ([24.1500, 7.2450], Some([24.1500, 7.2450]), [8.0500, 2.4150]),
    ),
    (
        2464,
        ([22.3864, 6.6380], Some([22.3864, 6.7159]), [7.4621, 2.2127]),
    ),
    (
        2465,
        ([25.2868, 6.3217], Some([26.8468, 6.7117]), [9.0933, 2.2372]),
    ),
    (
        2466,
        ([13.8120, 2.7278], Some([13.8120, 2.7624]), [4.6040, 0.9093]),
    ),
    (
        2467,
        ([10.0500, 2.5125], Some([10.0500, 2.5125]), [3.3500, 0.8375]),
    ),
];
const PARAMETERS_QUANTITIES: [(u32, Quantities); 6] = [
    (2467, ([34.2702, 6.8194], None, [12.0634, 2.4011])),
    (
        2468,
        ([23.2500, 6.9750], Some([23.2500, 6.9750]), [7.7500, 2.3250]),
    ),
    (
        2469,
        ([23.2864, 6.9080], Some([23.2864, 6.9859]), [7.7621, 2.3027]),
    ),
    (
        2470,
        ([25.9796, 6.4949], Some([27.5396, 6.8849]), [9.3242, 2.2950]),
    ),
    (
        2471,
        ([13.8120, 2.7278], Some([13.8120, 2.7624]), [4.6040, 0.9093]),
    ),
    (
        2472,
        ([10.0500, 2.5125], Some([10.0500, 2.5125]), [3.3500, 0.8375]),
    ),
];
/// The walls of the project with two rooms. Nothing is cut in them, so the gross areas and volumes,
/// which Revit 2020's export doesn't have, are the net ones.
const ROOMS_QUANTITIES: [(u32, Quantities); 6] = [
    (2472, ([42.6, 8.52], Some([42.6, 8.52]), [14.2000, 2.8400])),
    (2473, ([30.0, 6.0], Some([30.0, 6.0]), [10.0000, 2.0000])),
    (2474, ([42.0, 8.4], Some([42.0, 8.4]), [14.0000, 2.8000])),
    (2475, ([29.4, 5.88], Some([29.4, 5.88]), [9.8000, 1.9600])),
    (2476, ([18.0, 3.6], Some([18.0, 3.6]), [6.0000, 1.2000])),
    (2477, ([26.4, 5.28], Some([26.4, 5.28]), [8.8000, 1.7600])),
];
const METRES_PER_FOOT: f64 = 0.3048;

fn measured(file: &str, walls: &[(u32, Quantities)]) {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus");
    let mut rf = RevitFile::open(corpus.join(file)).expect("open");
    let entities = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model
        .entities;
    for (id, (net, gross, plan)) in walls {
        let is_wall = |entity: &IfcEntity| {
            matches!(entity, IfcEntity::BuildingElement { type_guid: Some(tag), .. }
                if *tag == id.to_string())
        };
        let wall = entities.iter().position(is_wall).expect("the wall");
        let quantity = |name: &str| {
            let set = entities.iter().find_map(|entity| match entity {
                IfcEntity::ElementPropertySet { element, set }
                    if *element == wall && set.name == "Qto_WallBaseQuantities" =>
                {
                    Some(set)
                }
                _ => None,
            })?;
            set.properties
                .iter()
                .find_map(|property| match property.value {
                    PropertyValue::AreaSquareFeet(area) if property.name == name => {
                        Some(area * METRES_PER_FOOT.powi(2))
                    }
                    PropertyValue::VolumeCubicFeet(volume) if property.name == name => {
                        Some(volume * METRES_PER_FOOT.powi(3))
                    }
                    PropertyValue::PositiveLengthFeet(length) if property.name == name => {
                        Some(length * METRES_PER_FOOT)
                    }
                    _ => None,
                })
        };
        let names = [
            ("NetSideArea", Some(net[0])),
            ("NetVolume", Some(net[1])),
            ("GrossSideArea", gross.map(|gross| gross[0])),
            ("GrossVolume", gross.map(|gross| gross[1])),
            ("Length", Some(plan[0])),
            ("GrossFootprintArea", Some(plan[1])),
        ];
        for (name, revit) in names {
            let ours = quantity(name);
            let same = match (ours, revit) {
                (Some(ours), Some(revit)) => (ours - revit).abs() < 1e-3 * revit,
                (None, None) => true,
                _ => false,
            };
            assert!(
                same,
                "{file}, wall {id}: {name} {ours:?}, Revit's {revit:?}"
            );
        }
    }
}

#[test]
fn walls_of_every_function_have_revits_areas_and_volumes() {
    measured(
        "original-walls-2019/walls-2019-function.rvt",
        &FUNCTION_QUANTITIES,
    );
}

#[test]
fn walls_with_parameters_have_revits_areas_and_volumes() {
    measured(
        "original-walls-2019/walls-2019-parameters.rvt",
        &PARAMETERS_QUANTITIES,
    );
}

#[test]
fn walls_have_the_length_revit_2020_gives_them() {
    measured(
        "original-rooms-2020/rooms-lshape-2020.rvt",
        &ROOMS_QUANTITIES,
    );
}
