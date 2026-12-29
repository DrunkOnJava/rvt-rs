//! #1117: views, sheets and the viewports placed on them are read from the
//! native records, and every placed viewport names a sheet and a view the
//! catalog holds.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`'s as-built office, where #1117's probe
//! (`probe_1117_viewports` at 97532493, refs/archive/2026-11-11/research/1117-viewports)
//! reads 21 placed viewports on 18 sheets: three on one sheet, two on
//! another. Measure runs 45997381985 (that probe) and 45997375058 (this
//! reader's `probe_1117_views`) agree on every viewport's sheet and view on
//! the six BIM4LCA office files. #1117's comment of 30 October said 19
//! sheets; that was a miscount. Skips when the model is absent. What is
//! checked is the catalog's own consistency and those counts, so a count is
//! not a comparison with Revit. That's in `tests/viewports_against_api.rs`.

use rvt::RevitFile;
use rvt::research::views::{ViewCatalog, ViewKind};
use std::path::{Path, PathBuf};

fn office() -> Option<PathBuf> {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return None;
    };
    let path = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    if !path.exists() {
        eprintln!("skipping: {} is absent", path.display());
        return None;
    }
    Some(path)
}

#[test]
fn office_views_sheets_and_viewports_are_read() {
    let Some(path) = office() else {
        return;
    };
    let mut file = RevitFile::open(&path).expect("open the office");
    let catalog = ViewCatalog::read(&mut file).expect("read views");
    eprintln!(
        "views {} sheets {} viewports {}",
        catalog.views.len(),
        catalog.sheets.len(),
        catalog.viewports.len()
    );

    let placed: Vec<_> = catalog
        .viewports
        .iter()
        .filter(|viewport| viewport.sheet_id.is_some())
        .collect();
    assert_eq!(placed.len(), 21, "the probe's 21 placed viewports (#1117)");
    // The probe counted the sheets those viewports are on, not every sheet
    // record: a sheet with no viewport is still a sheet.
    let sheets_with_viewports = catalog
        .sheets
        .iter()
        .filter(|sheet| catalog.viewports_on(sheet.id).next().is_some())
        .count();
    assert_eq!(
        sheets_with_viewports, 18,
        "the probe's 18 sheets with placed viewports (#1117)"
    );
    assert!(catalog.sheets.len() >= sheets_with_viewports);
    assert!(
        catalog
            .views
            .iter()
            .any(|view| view.kind == ViewKind::ThreeD),
        "the office has 3D views"
    );
    for viewport in placed {
        let sheet = viewport.sheet_id.expect("placed");
        let view = viewport.view_id.expect("a placed viewport names its view");
        assert!(catalog.sheet(sheet).is_some(), "sheet {sheet} is read");
        assert!(catalog.view(view).is_some(), "view {view} is read");
        assert!(
            catalog
                .viewports_on(sheet)
                .any(|candidate| candidate.id == viewport.id),
            "the sheet lists its viewport"
        );
        if let Some(center) = viewport.center {
            assert!(
                center.iter().all(|coordinate| coordinate.is_finite()),
                "viewport {} centre is finite",
                viewport.id
            );
        }
    }
    // Every sheet has a number. Not every one has a name: the office's sheet
    // O-00 (1336117) reads with no name on all six of its files, and whether
    // Revit shows a name there is not checked.
    for sheet in &catalog.sheets {
        assert!(!sheet.number.is_empty(), "sheet {} has a number", sheet.id);
    }
    let cameras = catalog
        .views
        .iter()
        .filter(|view| {
            view.viewer
                .as_ref()
                .and_then(|viewer| viewer.camera)
                .is_some()
        })
        .count();
    let targets = catalog
        .views
        .iter()
        .filter(|view| {
            view.viewer
                .as_ref()
                .and_then(|viewer| viewer.camera)
                .is_some_and(|camera| camera.target.is_some())
        })
        .count();
    eprintln!("3D cameras {cameras}, targets on the looking axis {targets}");
    assert!(cameras > 0, "the office has a 3D camera");

    // #2289: what a sheet printer reads, counted where `rvt-prt`'s reader of
    // the same records agrees field by field. Every placed view has its
    // viewer's frame (17 of the 21 viewers have a higher id than their view,
    // and were missed before), every placed viewport's type names its title
    // family, and each of the 51 sheets carries the office's project
    // parameters (138 values). The office sets no revision on a sheet.
    let placed: Vec<_> = catalog
        .viewports
        .iter()
        .filter(|viewport| viewport.sheet_id.is_some())
        .collect();
    let framed = placed
        .iter()
        .filter(|viewport| {
            viewport
                .view_id
                .and_then(|id| catalog.view(id))
                .and_then(|view| view.viewer.as_ref())
                .is_some_and(|viewer| viewer.frame.is_some())
        })
        .count();
    assert_eq!(framed, 21, "every placed view's frame");
    assert_eq!(
        placed
            .iter()
            .filter(|viewport| viewport.title_family.is_some())
            .count(),
        21,
        "every placed viewport's title family"
    );
    assert_eq!(
        catalog
            .sheets
            .iter()
            .map(|sheet| sheet.parameters.len())
            .sum::<usize>(),
        138,
        "the sheets' project parameters"
    );
    assert!(
        catalog
            .sheets
            .iter()
            .all(|sheet| !sheet.parameters.is_empty())
    );
    assert!(
        catalog
            .sheets
            .iter()
            .all(|sheet| sheet.revision_ids.is_empty())
    );
    // A crop box keeps each side's own flag: on the office 23 crop boxes have
    // a side that does not bound the view. Twelve are sections with no near
    // bound (three of them bounded only at the far clip), and eleven plans
    // and 3D views are bounded in neither depth.
    let partial = catalog
        .views
        .iter()
        .filter_map(|view| view.viewer.as_ref()?.crop)
        .filter(|crop| {
            let a = crop.active;
            !(a.x_min && a.x_max && a.y_min && a.y_max && a.z_min && a.z_max)
        })
        .count();
    assert_eq!(partial, 23, "crop boxes with an inactive side");
}

#[test]
fn the_same_file_gives_the_same_catalog_twice() {
    let Some(path) = office() else {
        return;
    };
    let read = || {
        let mut file = RevitFile::open(&path).expect("open the office");
        ViewCatalog::read(&mut file).expect("read views")
    };
    let first = read();
    let second = read();
    assert_eq!(first.views.len(), second.views.len());
    assert_eq!(first.sheets.len(), second.sheets.len());
    assert_eq!(first.viewports.len(), second.viewports.len());
    for (a, b) in first.viewports.iter().zip(&second.viewports) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.center, b.center);
    }
}

/// The visual styles of a model's views, counted by style number.
fn style_counts(catalog: &ViewCatalog) -> std::collections::BTreeMap<i64, usize> {
    let mut counts = std::collections::BTreeMap::new();
    for view in &catalog.views {
        if let Some(style) = view.display_style {
            *counts.entry(style).or_insert(0) += 1;
        }
    }
    counts
}

/// The views whose section box is on.
fn section_boxed(catalog: &ViewCatalog) -> Vec<u64> {
    catalog
        .views
        .iter()
        .filter(|view| {
            view.viewer
                .as_ref()
                .is_some_and(|viewer| viewer.section_box.is_some())
        })
        .map(|view| view.id)
        .collect()
}

/// #2289's finding on the office: every `DBView3d` carries the visual style
/// Revit draws it with, and the only views that carry none are the
/// `DBViewTypeAreaPlan` records, a class this reader does not name. The
/// office has no section box at all.
#[test]
fn nordic_office_views_carry_their_visual_style() {
    let Some(path) = office() else {
        return;
    };
    let mut file = RevitFile::open(&path).expect("open the office");
    let catalog = ViewCatalog::read(&mut file).expect("read views");

    let counts = style_counts(&catalog);
    eprintln!("styles {counts:?}");
    // 94 wireframe, 89 hidden line, 4 shading with edges, 3 flat colors and
    // one realistic with edges. The office holds no rendering or realistic
    // view without edges.
    assert_eq!(
        counts,
        std::collections::BTreeMap::from([(1, 94), (2, 89), (4, 4), (7, 3), (8, 1)])
    );
    let without: Vec<_> = catalog
        .views
        .iter()
        .filter(|view| view.display_style.is_none())
        .map(|view| (view.id, view.class.as_str()))
        .collect();
    assert_eq!(
        without,
        vec![
            (418328, "DBViewTypeAreaPlan"),
            (418359, "DBViewTypeAreaPlan"),
            (1037732, "DBViewTypeAreaPlan"),
            (2797722, "DBViewTypeAreaPlan"),
        ],
        "the office's views with no visual style"
    );
    for view in catalog.views.iter().filter(|view| view.class == "DBView3d") {
        assert!(
            view.display_style.is_some(),
            "3D view {} carries a visual style",
            view.id
        );
    }
    assert!(
        section_boxed(&catalog).is_empty(),
        "the office has no section box"
    );
}

/// The sample projects CI fetches into `RVT_SAMPLE_PROJECTS_DIR`: Autodesk's
/// basic samples of 2019 to 2023. Their file names differ from one release
/// to the next (`2019-rac_basic_sample_project.rvt`,
/// `2021-racbasicsampleproject.rvt`).
fn sample_projects() -> Option<Vec<PathBuf>> {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is not set");
        return None;
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("samples dir")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rvt"))
        .collect();
    files.sort();
    if files.is_empty() {
        eprintln!("skipping: {} holds no .rvt", dir.display());
        return None;
    }
    Some(files)
}

/// A file name reduced to its letters and digits, so that the two spellings
/// of a sample's name (`rac_basic_sample_project` and
/// `racbasicsampleproject`) read the same.
fn family_key(path: &Path) -> String {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

/// The files of one family in the corpus.
fn family<'a>(files: &'a [PathBuf], key: &str) -> Vec<&'a PathBuf> {
    files
        .iter()
        .filter(|path| family_key(path).contains(key))
        .collect()
}

/// The same finding on Autodesk's basic samples, which CI fetches: three of
/// `rac_basic`'s nine 3D views carry a section box, and the visual styles of
/// the views are the API's own numbers. The counts are the same from one
/// release to the next.
#[test]
fn rac_basic_views_carry_their_visual_style() {
    let Some(files) = sample_projects() else {
        return;
    };
    let samples = family(&files, "racbasicsampleproject");
    assert!(!samples.is_empty(), "the corpus holds Autodesk's rac_basic");
    for path in samples {
        let mut file = RevitFile::open(path).expect("open the sample");
        let catalog = ViewCatalog::read(&mut file).expect("read views");
        assert_eq!(
            catalog.views.len(),
            51,
            "{}: the sample's views",
            path.display()
        );

        let counts = style_counts(&catalog);
        eprintln!("{}: styles {counts:?}", path.display());
        assert_eq!(
            counts,
            std::collections::BTreeMap::from([(1, 14), (2, 29), (4, 5), (7, 1), (8, 1)]),
            "{}: the sample's styles",
            path.display()
        );

        let boxed = section_boxed(&catalog);
        assert_eq!(
            boxed,
            vec![950806, 959071, 960621],
            "{}: the section boxes",
            path.display()
        );
        for id in boxed {
            let view = catalog.view(id).expect("the view is read");
            let section = view
                .viewer
                .as_ref()
                .and_then(|viewer| viewer.section_box)
                .expect("the view has a section box");
            let extent = section.extent;
            assert!(
                extent.x_min < extent.x_max
                    && extent.y_min < extent.y_max
                    && extent.z_min < extent.z_max,
                "section box {id} bounds its model"
            );
            assert!(
                section.frame.origin.iter().all(|value| value.is_finite()),
                "section box {id} has a finite origin"
            );
        }
        // The three boxed views' styles: two shading with edges and one flat
        // colors.
        for (id, style) in [(950806, 4), (959071, 4), (960621, 7)] {
            let view = catalog.view(id).expect("the view is read");
            assert_eq!(view.display_style, Some(style), "the style of {id}");
        }
        // Only the `DBViewTypeAreaPlan` record carries no style.
        let without: Vec<_> = catalog
            .views
            .iter()
            .filter(|view| view.display_style.is_none())
            .map(|view| view.class.as_str())
            .collect();
        assert_eq!(without, vec!["DBViewTypeAreaPlan"]);
    }
}

/// The same finding on Autodesk's structural and MEP basic samples: one
/// section box on `rst_basic`, nine on `rme_basic`, and the styles of the
/// views are the API's own numbers.
///
/// A family of samples: the name to look for, the views it holds, the styles
/// of those views and the views that carry a section box.
type Family<'a> = (&'a str, usize, &'a [(i64, usize)], &'a [u64]);

#[test]
fn rst_and_rme_basic_views_carry_their_visual_style() {
    let Some(files) = sample_projects() else {
        return;
    };
    let expected: [Family; 2] = [
        (
            "rstbasicsampleproject",
            84,
            &[(1, 25), (2, 43), (4, 2), (7, 10), (8, 3)],
            &[1250376],
        ),
        (
            "rmebasicsampleproject",
            162,
            &[(1, 24), (2, 110), (4, 28)],
            &[
                142561, 215078, 535853, 539662, 606666, 606804, 636800, 709698, 710784,
            ],
        ),
    ];
    for (key, views, counts, boxes) in expected {
        let samples = family(&files, key);
        assert!(!samples.is_empty(), "the corpus holds Autodesk's {key}");
        for path in samples {
            let mut file = RevitFile::open(path).expect("open the sample");
            let catalog = ViewCatalog::read(&mut file).expect("read views");
            assert_eq!(
                catalog.views.len(),
                views,
                "{}: the sample's views",
                path.display()
            );
            let styles = style_counts(&catalog);
            eprintln!("{}: styles {styles:?}", path.display());
            assert_eq!(
                styles,
                std::collections::BTreeMap::from_iter(counts.iter().copied()),
                "{}: the sample's styles",
                path.display()
            );
            let mut boxed = section_boxed(&catalog);
            boxed.sort_unstable();
            assert_eq!(boxed, boxes, "{}: the section boxes", path.display());
            for view in catalog.views.iter().filter(|view| view.class == "DBView3d") {
                assert!(
                    view.display_style.is_some(),
                    "3D view {} carries a visual style",
                    view.id
                );
            }
        }
    }
}
