//! #1158: Revit 2019 to 2023 saves give a door or window the plan X axis of
//! its placement, as the 2024 save does (RE-347, RE-474).
//!
//! The 31 expected axes below are the `IfcAxis2Placement3D` X directions of
//! Revit 2019's own IFC2X3 exports of `rac_basic_sample_project`, after the
//! inverse site rotation. Six such exports (different parameter-value edits
//! made through Revit's public API before export) and eight Revit 2020
//! exports (IFC2X3 and IFC4) give the same 31 axes. Revit 2023's own IFC2X3
//! and IFC4 exports agree on 27 of those 31 and reverse the four curtain-wall
//! doors marked [`REVIT_2023_AXES`], as the 2024 save does. The 2022 save was
//! not same-year oracle measured. The two roof-hosted windows get no axis, as
//! on the 2024 save.
//!
//! Run against `RVT_SAMPLE_PROJECTS_DIR` (tools/fetch-autodesk-samples.sh).
//! Absent fixtures skip locally and fail under `RVT_REQUIRE_CORPUS=1`.

use rvt::RevitFile;
use rvt::research::partition_schema_mvp::{
    opening_flips_from_fields, opening_placement_from_stored_host,
    opening_placement_x_axis_from_fields, recover_partition_schema_mvp,
};
use rvt::walker::WalkerLimits;
use std::path::{Path, PathBuf};

/// Saves of Autodesk's `rac_basic_sample_project`, and their releases.
const OLD_FIXTURES: [(&str, u32); 4] = [
    ("2019-rac_basic_sample_project.rvt", 2019),
    ("2020-racbasicsampleproject.rvt", 2020),
    ("2022-racbasicsampleproject.rvt", 2022),
    ("2023-racbasicsampleproject.rvt", 2023),
];
const BASELINE: &str = "2024-racbasicsampleproject.rvt";

/// (ElementId, class, plan X axis) from Revit's own 2019 IFC exports.
const REVIT_AXES: [(u32, &str, f64, f64); 31] = [
    (422466, "Door", -1.0, 3.3508640216608995e-15),
    (423107, "Door", 1.0, -3.2971915795944477e-15),
    (425292, "Door", -1.0, 3.212_294_928_030_21e-15),
    (430997, "Door", -1.0, 3.2401225624979874e-15),
    (431064, "Door", -1.0, 3.2401225624979874e-15),
    (431144, "Door", 1.5924516607329815e-15, 1.0),
    (431198, "Door", -1.583_226_769_541_103e-15, -1.0),
    (485452, "Door", -1.793_358_714_799_054e-15, -1.0),
    (485679, "Door", 1.6243006939475886e-15, 1.0),
    (505974, "Door", 1.6243006939476123e-15, 1.0),
    (704276, "Door", 1.0, -3.2486013878951827e-15),
    (704286, "Door", 1.0, -3.2486013878951827e-15),
    (709246, "Door", 1.0, -3.1981113971897414e-15),
    (906937, "Door", 1.671_091_248_917_274e-15, 1.0),
    (939962, "Door", -1.0, 3.2401225624979874e-15),
    (940221, "Door", -1.0, 3.2401225624979874e-15),
    (457479, "Window", -1.0, 3.2612907738151112e-15),
    (457534, "Window", -1.0, 3.2612907738151112e-15),
    (457542, "Window", -1.0, 3.2612907738151112e-15),
    (485432, "Window", 1.0, -3.1783910859295883e-15),
    (498006, "Window", 1.0, -3.1783910859295883e-15),
    (554383, "Window", 1.0, -3.1783910859295883e-15),
    (706288, "Window", -1.0, 3.2612907738151112e-15),
    (735853, "Window", 1.671_091_248_917_274e-15, 1.0),
    (736152, "Window", 1.671_091_248_917_274e-15, 1.0),
    (736223, "Window", 1.671_091_248_917_274e-15, 1.0),
    (736330, "Window", 1.671_091_248_917_274e-15, 1.0),
    (744522, "Window", 1.671_091_248_917_274e-15, -1.0),
    (744523, "Window", 1.671_091_248_917_274e-15, -1.0),
    (744524, "Window", 1.671_091_248_917_274e-15, -1.0),
    (744525, "Window", 1.671_091_248_917_274e-15, -1.0),
];
/// The four axes Revit 2023's own IFC exports reverse from the 2019/2020 set.
const REVIT_2023_AXES: [(u32, &str, f64, f64); 4] = [
    (485452, "Door", -1.793_358_714_799_054e-15, 1.0),
    (704276, "Door", -1.0, 3.2486013878951827e-15),
    (704286, "Door", -1.0, 3.2486013878951827e-15),
    (709246, "Door", -1.0, 3.1981113971897414e-15),
];
/// Curtain-wall-hosted doors Revit 2023's IFC places by the stored host rule.
const STORED_HOST_DOORS_2023: [u32; 5] = [423107, 485452, 704276, 704286, 709246];
/// Windows hosted in the roof give neither the 2024 nor an older save an axis.
const REFUSED_WINDOWS: [u32; 2] = [488881, 489062];

struct Opening {
    class: String,
    has_both_flips: bool,
    axis: Option<[f64; 2]>,
    from_stored_host: bool,
}

fn openings(path: &Path, release: u32) -> Vec<(u32, Opening)> {
    let mut rf = RevitFile::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    assert_eq!(rf.layout_release().expect("layout release"), release);
    let mvp = recover_partition_schema_mvp(&mut rf, release, WalkerLimits::default())
        .unwrap_or_else(|e| panic!("recover {}: {e}", path.display()));
    mvp.doors
        .iter()
        .chain(mvp.windows.iter())
        .filter_map(|element| {
            Some((
                element.id?,
                Opening {
                    class: element.class.clone(),
                    has_both_flips: opening_flips_from_fields(&element.fields).is_some(),
                    axis: opening_placement_x_axis_from_fields(&element.fields),
                    from_stored_host: opening_placement_from_stored_host(&element.fields),
                },
            ))
        })
        .collect()
}

#[test]
fn basic_sample_opening_axes_match_revits_before_2024() {
    let strict =
        std::env::var("RVT_REQUIRE_CORPUS").is_ok_and(|value| value == "1" || value == "true");
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        let message = "RVT_SAMPLE_PROJECTS_DIR is unset";
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    };
    let missing: Vec<&str> = OLD_FIXTURES
        .iter()
        .map(|(file, _)| *file)
        .filter(|file| !dir.join(file).is_file())
        .collect();
    if !missing.is_empty() {
        let message = format!("{}: absent {missing:?}", dir.display());
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    }

    let unavailable: Vec<u32> = REFUSED_WINDOWS.to_vec();
    for (file, release) in OLD_FIXTURES {
        let found = openings(&dir.join(file), release);
        assert_eq!(found.len(), 33, "{file}: doors and windows");
        assert_eq!(
            found.iter().filter(|(_, o)| o.class == "Door").count(),
            16,
            "{file}: doors"
        );
        assert_eq!(
            found.iter().filter(|(_, o)| o.class == "Window").count(),
            17,
            "{file}: windows"
        );
        let with_axis: Vec<u32> = found
            .iter()
            .filter_map(|(id, o)| o.axis.map(|_| *id))
            .collect();
        assert_eq!(with_axis.len(), REVIT_AXES.len(), "{file}: axes written");
        for (id, class, expected_x, expected_y) in REVIT_AXES {
            let (expected_x, expected_y) = if release == 2023 {
                REVIT_2023_AXES
                    .iter()
                    .find(|(other, _, _, _)| *other == id)
                    .map_or((expected_x, expected_y), |&(_, _, x, y)| (x, y))
            } else {
                (expected_x, expected_y)
            };
            let Some((_, opening)) = found.iter().find(|(found_id, _)| *found_id == id) else {
                panic!("{file}: opening {id} not decoded");
            };
            assert_eq!(opening.class, class, "{file}: opening {id} class");
            assert!(opening.has_both_flips, "{file}: opening {id} flips");
            let Some([x, y]) = opening.axis else {
                panic!("{file}: opening {id} has no placement X axis");
            };
            assert!(
                (x - expected_x).abs() < 1e-12 && (y - expected_y).abs() < 1e-12,
                "{file}: opening {id} axis [{x}, {y}], Revit IFC [{expected_x}, {expected_y}]"
            );
            assert!(
                opening.from_stored_host
                    == (release == 2023 && STORED_HOST_DOORS_2023.contains(&id)),
                "{file}: opening {id} stored-host marker"
            );
        }
        for (id, opening) in &found {
            if unavailable.contains(id) {
                assert_eq!(opening.class, "Window", "{file}: refused {id} class");
                assert!(opening.has_both_flips, "{file}: refused {id} flips");
                assert!(
                    opening.axis.is_none(),
                    "{file}: refused window {id} got an axis"
                );
            }
        }
    }

    // The 2023 save and the 2024 save both keep RE-474's marker and, for the
    // four doors on flipped curtain walls, its reversed axis. The 2019/2020
    // Revit IFC exports give the unreversed old stored axis above. CI's
    // sample-projects cache holds 2019 to 2023 only, so check 2024 when present.
    let baseline_path = dir.join(BASELINE);
    if baseline_path.is_file() {
        let baseline = openings(&baseline_path, 2024);
        let mut marked: Vec<u32> = baseline
            .iter()
            .filter(|(_, o)| o.from_stored_host)
            .map(|(id, _)| *id)
            .collect();
        marked.sort_unstable();
        assert_eq!(marked, [423107, 485452, 704276, 704286, 709246]);
        let axis_2024 = |id: u32| {
            baseline
                .iter()
                .find(|(found_id, _)| *found_id == id)
                .and_then(|(_, opening)| opening.axis)
                .unwrap_or_else(|| panic!("2024: {id} has no placement X axis"))
        };
        assert!(axis_2024(485452)[1] > 0.0);
        for id in [704276, 704286, 709246] {
            assert!(axis_2024(id)[0] < 0.0, "2024: {id} keeps RE-474's axis");
        }
        assert_eq!(
            baseline.iter().filter(|(_, o)| o.axis.is_some()).count(),
            REVIT_AXES.len(),
            "2024: axes written"
        );
    }
}
