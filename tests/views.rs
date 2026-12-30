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
use rvt::research::views::{Sun, SunStudy, SunTime, ViewCatalog, ViewKind};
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

/// The sun a view carries, on Autodesk's basic samples, which CI fetches.
///
/// The counts are the same from one release to the next, and the setting
/// each view carries is named: the plan views of `rac_basic` hold a one-day
/// study of the 1st of June 2010, its 3D views a still sun or a direction.
/// The project's own studies, the ones no view owns, are read apart: their
/// start and end are the sunrise and the sunset of a day.
#[test]
fn rac_basic_views_carry_their_sun() {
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

        // The views that carry a sun, and what kind of setting it is.
        let mut kinds: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for view in catalog.views.iter().filter(|view| view.sun.is_some()) {
            *kinds
                .entry(kind_of(view.sun.as_ref().expect("a sun")))
                .or_default() += 1;
        }
        assert_eq!(kinds.len(), 4, "{}: four kinds of setting", path.display());
        assert_eq!(
            kinds["lighting"],
            11,
            "{}: the lighting views",
            path.display()
        );
        assert_eq!(kinds["one_day"], 4, "{}: the one-day views", path.display());
        assert_eq!(
            kinds["multi_day"],
            1,
            "{}: the multi-day view",
            path.display()
        );
        assert_eq!(kinds["still"], 14, "{}: the still views", path.display());
        assert_eq!(
            kinds.values().sum::<usize>(),
            30,
            "{}: the views that carry a sun",
            path.display()
        );

        // The plan view "Level 1" holds a one-day study of the 1st of June
        // 2010, from 9 in the morning to 4 in the afternoon, and it is the
        // eighth frame of that day.
        let level_1 = catalog
            .view(312)
            .and_then(|view| view.sun.as_ref())
            .expect("the sun of Level 1");
        assert_eq!(level_1.study, SunStudy::OneDay);
        assert_eq!(time_of(level_1.start), (2010, 6, 1, 9, 0));
        assert_eq!(
            level_1.end.map(time_of),
            Some((2010, 6, 1, 16, 0)),
            "{}: the end of Level 1's study",
            path.display()
        );
        assert_eq!(level_1.frame, 8.0, "{}: Level 1's frame", path.display());
        assert_eq!(
            level_1.interval,
            3,
            "{}: Level 1's interval",
            path.display()
        );
        assert!(level_1.relative_to_view);
        assert!(!level_1.sunrise_to_sunset);

        // The 3D view "Solar Analysis" holds a multi-day study of a year,
        // and the 464th frame of it is the active one.
        let analysis = catalog
            .view(959071)
            .and_then(|view| view.sun.as_ref())
            .expect("the sun of Solar Analysis");
        assert_eq!(analysis.study, SunStudy::MultiDay);
        assert_eq!(time_of(analysis.start), (2013, 3, 1, 6, 31));
        assert_eq!(analysis.end.map(time_of), Some((2014, 3, 1, 17, 49)));
        assert_eq!(analysis.frame, 464.0);

        // A 3D view holds a still sun: a date and a time, and no end.
        let kitchen = catalog
            .view(699851)
            .and_then(|view| view.sun.as_ref())
            .expect("the sun of Kitchen");
        assert_eq!(kitchen.study, SunStudy::Still);
        assert_eq!(time_of(kitchen.start), (2010, 12, 21, 11, 0));
        assert_eq!(kitchen.frame, 1.0);

        // The project's own studies: the ones no view owns. They are the
        // sample's own solar studies, whose start and end are the sunrise
        // and the sunset of a day.
        assert_eq!(
            catalog.sun_studies.len(),
            29,
            "{}: the project's own studies",
            path.display()
        );
        let mut own: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
        for study in &catalog.sun_studies {
            *own.entry(kind_of(study)).or_default() += 1;
        }
        assert_eq!(own["lighting"], 2);
        assert_eq!(own["one_day"], 10);
        assert_eq!(own["multi_day"], 12);
        assert_eq!(own["still"], 5);

        // The one-day study of Boston runs from the sunrise to the sunset of
        // the 9th of November 2006.
        let boston = catalog
            .sun_studies
            .iter()
            .find(|study| study.name.starts_with("One Day Solar Study - Boston"))
            .expect("the one-day study of Boston");
        assert_eq!(boston.study, SunStudy::OneDay);
        assert_eq!(time_of(boston.start), (2006, 11, 9, 6, 27));
        assert_eq!(boston.end.map(time_of), Some((2006, 11, 9, 16, 28)));
        assert!(boston.sunrise_to_sunset);
        assert!(!boston.relative_to_view);
    }
}

/// A setting's kind, as the name of its variant.
fn kind_of(sun: &Sun) -> &'static str {
    match sun.study {
        SunStudy::Still => "still",
        SunStudy::OneDay => "one_day",
        SunStudy::MultiDay => "multi_day",
        SunStudy::Lighting => "lighting",
    }
}

/// A date and a time, as the numbers they are stored as.
fn time_of(time: SunTime) -> (u32, u32, u32, u32, u32) {
    (time.year, time.month, time.day, time.hour, time.minute)
}
