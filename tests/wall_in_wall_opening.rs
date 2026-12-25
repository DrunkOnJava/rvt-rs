//! RE-613 (#1158): a plain wall embedded in a wall cuts an opening across the host and half a
//! foot beyond each face, as long as the cutter's location line and as high as the cutter.
//!
//! Measured against Revit 2020's own IFC2X3 export of Autodesk's rac_basic_sample_project
//! (IFC2x3, millimetres): the wall `Wall - Timber Clad:849032` embedded in `198749` produces
//! one opening, 0.507 m thick, 3.9 m high and 15.202 m along the host. Before this fix an
//! earlier gate asked for a `rectangle` outline, which 849032 does not have (it carries four
//! cutouts of its own), so the opening was left out. The old export had 7 unfilled wall cut
//! openings and 26 filled openings; the fixed one has 8 and 26. Six profile openings that
//! Revit's export also has remain outside this slice.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the 2020 basic sample. Skips when
//! absent. The hosted `sample-projects` corpus holds the 2019 and 2023 samples, not this 2020
//! one, so the test is declared `local=` in `tools/ci/test-targets.txt`: CI does not run it
//! (rather than report a vacuous green skip); run it locally with `--include-local` or by
//! naming it directly.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The 2020 basic sample's export, made once for the tests here. `None` where the file is
/// absent.
fn sample_2020() -> Option<&'static IfcModel> {
    static MODEL: OnceLock<Option<IfcModel>> = OnceLock::new();
    let model = MODEL.get_or_init(|| {
        let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
            eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is not set");
            return None;
        };
        let path = [
            "2020-racbasicsampleproject.rvt",
            "2020-rac_basic_sample_project.rvt",
        ]
        .into_iter()
        .map(|name| dir.join(name))
        .find(|path| path.is_file());
        let Some(path) = path else {
            eprintln!("skipping: the 2020 basic sample is absent");
            return None;
        };
        let mut rf = RevitFile::open(&path).expect("open");
        Some(
            run_export(&mut rf, &ExportOptions::default())
                .expect("export")
                .model,
        )
    });
    model.as_ref()
}

/// The tag a building element entity carries, where it has one.
fn tag_of(model: &IfcModel, index: usize) -> Option<&str> {
    match model.entities.get(index)? {
        IfcEntity::BuildingElement {
            type_guid: Some(tag),
            ..
        } => Some(tag.as_str()),
        _ => None,
    }
}

/// The extent of an outline's axis (0 along, 1 up).
fn extent(outline: &[(f64, f64)], axis: usize) -> f64 {
    let (low, high) =
        outline
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), point| {
                let value = if axis == 0 { point.0 } else { point.1 };
                (low.min(value), high.max(value))
            });
    high - low
}

/// Host tag, outline and thickness of the opening tagged `849032`.
type Embedded<'a> = (&'a str, &'a [(f64, f64)], f64);

#[test]
fn rac_basic_2020_plain_wall_embedded_in_a_wall_cuts_an_opening() {
    let Some(model) = sample_2020() else {
        return;
    };
    let mut unfilled: Vec<(&str, &str)> = Vec::new();
    let mut embedded: Option<Embedded> = None;
    for entity in &model.entities {
        let IfcEntity::WallCutOpening {
            host,
            tag,
            outline_feet,
            thickness_feet,
            recess,
            quantities,
            ..
        } = entity
        else {
            continue;
        };
        let Some(host_tag) = tag_of(model, *host) else {
            panic!("wall cut opening {tag} has host {host} with no tag");
        };
        unfilled.push((host_tag, tag.as_str()));
        if tag == "849032" {
            assert!(embedded.is_none(), "two openings tagged 849032");
            assert!(!*recess, "849032 passes through the host");
            assert!(*quantities, "849032 has Width in its quantities");
            embedded = Some((host_tag, outline_feet, *thickness_feet));
        }
    }
    unfilled.sort_unstable();
    let count = unfilled.len();
    let expected = [
        ("198694", "707722"),
        ("198694", "708088"),
        ("198749", "699571"),
        ("198749", "849032"),
        ("422243", "906937"),
        ("428588", "423099"),
        ("428745", "709245"),
        ("430064", "504396"),
    ];
    assert_eq!(unfilled, expected.to_vec(), "unfilled wall cut openings");
    assert_eq!(count, 8);

    // Openings a door or window fills are written apart from these; their 26 are unchanged.
    // The old export had 33 IfcOpeningElements and 26 IfcRelFillsElements; now 34 and 26.
    let step = write_step(model);
    assert_eq!(step.matches("IFCOPENINGELEMENT(").count(), 34, "openings");
    assert_eq!(
        step.matches("IFCRELFILLSELEMENT(").count(),
        26,
        "filled openings"
    );

    let (host_tag, outline, thickness) =
        embedded.expect("the opening 849032 of wall 198749 was not written");
    assert_eq!(host_tag, "198749");
    let along = extent(outline, 0);
    let up = extent(outline, 1);
    // 15.202 m, 3.9 m and 0.507 m of Revit 2020's export, in feet.
    assert!(
        (along - 49.875).abs() < 0.02 && (up - 12.795).abs() < 0.02,
        "outline {along} by {up} ft, Revit's 49.875 by 12.795"
    );
    assert!(
        (thickness - 1.663).abs() < 0.02,
        "thickness {thickness} ft, Revit's 1.663"
    );

    // No host other than 198749 gained an opening.
    let mut by_host: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (host, tag) in &unfilled {
        by_host.entry(host).or_default().push(tag);
    }
    assert_eq!(by_host.get("198749"), Some(&vec!["699571", "849032"]));
}
