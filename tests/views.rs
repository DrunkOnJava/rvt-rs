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
use std::path::PathBuf;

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

/// The 3D views of Autodesk's samples whose section box is on, and their
/// visual styles. `RVT_AUTODESK_VERSIONS_DIR` holds `racadvanced-2018.rvt`
/// and `racbasic-2021.rvt`.
#[test]
fn section_boxes_and_styles_of_autodesk_samples_are_read() {
    let Some(dir) = std::env::var_os("RVT_AUTODESK_VERSIONS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_AUTODESK_VERSIONS_DIR is not set");
        return;
    };
    let expected: [(&str, &[u64], &[(u64, i64)]); 2] = [
        (
            "racadvanced-2018.rvt",
            &[168550, 233081, 249634],
            &[(140084, 4), (177017, 2)],
        ),
        (
            "racbasic-2021.rvt",
            &[950806, 959071, 960621],
            &[(699851, 8), (960621, 7)],
        ),
    ];
    for (name, boxed, styles) in expected {
        let mut file = RevitFile::open(dir.join(name)).expect("open the sample");
        let catalog = ViewCatalog::read(&mut file).expect("read views");
        let read: Vec<_> = catalog
            .views
            .iter()
            .filter(|view| {
                view.viewer
                    .as_ref()
                    .is_some_and(|viewer| viewer.section_box.is_some())
            })
            .map(|view| view.id)
            .collect();
        assert_eq!(read, boxed, "{name}: views with a section box");
        for (id, style) in styles {
            let view = catalog.view(*id).expect("the view is read");
            assert_eq!(view.display_style, Some(*style), "{name}: style of {id}");
        }
    }
}
