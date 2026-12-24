//! Where a view is on its sheet, held to what the Revit API gave (#1117).
//!
//! `research/1117-viewports` holds a project that WallanceLee made with Revit 2020 and, read
//! through the API while it was open, each of its 14 viewports: the box centre, the rotation, and
//! its view's scale, crop box, outline and annotation crop. Crop regions off the origin, a section
//! and two elevations, crop regions that are off, viewports turned both ways, and annotation crops
//! with one wide side are all among them.

use rvt::RevitFile;
use rvt::research::views::ViewCatalog;
use serde_json::Value;
use std::path::Path;

const TOLERANCE_FT: f64 = 1e-9;

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (0..2).all(|k| (a[k] - b[k]).abs() <= TOLERANCE_FT)
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a number")
}

fn xy(value: &Value) -> [f64; 2] {
    [number(&value[0]), number(&value[1])]
}

#[test]
fn fourteen_viewports_are_where_the_revit_api_says() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("research/1117-viewports");
    let truth = std::fs::read_to_string(folder.join("api-truth.json")).unwrap();
    let truth: Value = serde_json::from_str(&truth).unwrap();
    let truth = truth["viewports"].as_array().unwrap();
    let mut file = RevitFile::open(folder.join("model.rvt")).unwrap();
    let catalog = ViewCatalog::read(&mut file).unwrap();

    let mut ids: Vec<u64> = truth.iter().filter_map(|row| row["id"].as_u64()).collect();
    ids.sort_unstable();
    assert_eq!(ids.len(), 14);
    assert_eq!(catalog.sheets.len(), 1);
    assert_eq!(catalog.sheets[0].viewport_ids, ids, "what's on the sheet");

    let (mut at_the_crop, mut away, mut without) = (0, 0, 0);
    for row in truth {
        let label = row["label"].as_str().unwrap();
        let viewport = catalog
            .viewports
            .iter()
            .find(|viewport| Some(viewport.id) == row["id"].as_u64())
            .unwrap_or_else(|| panic!("{label}: not read"));
        assert_eq!(viewport.view_id, row["view_id"].as_u64(), "{label}: view");
        assert_eq!(
            viewport.sheet_id,
            row["sheet_id"].as_u64(),
            "{label}: sheet"
        );
        assert_eq!(
            viewport.orientation,
            row["RotationCode"].as_i64(),
            "{label}: turn"
        );
        let scale = viewport.scale.expect(label);
        assert!(
            (scale * number(&row["Scale"]) - 1.0).abs() < 1e-12,
            "{label}: scale"
        );

        // The box centre is where the middle of the view's outline lands.
        let centre = xy(&row["GetBoxCenter"]);
        let (low, high) = (xy(&row["Outline"]["Min"]), xy(&row["Outline"]["Max"]));
        let middle = [0, 1].map(|k| (low[k] + high[k]) / 2.0 / scale);
        let lands = viewport.on_sheet(middle).expect(label);
        assert!(near(lands, centre), "{label}: {lands:?} for {centre:?}");

        let view = catalog.view(viewport.view_id.expect(label)).expect(label);
        let viewer = view.viewer.as_ref().expect(label);
        let crop_on = row["CropBoxActive"].as_bool().unwrap();
        assert_eq!(viewport.crop.is_some(), crop_on, "{label}: crop region");
        if let Some(crop) = viewport.crop {
            let (low, high) = (xy(&row["CropBox"]["Min"]), xy(&row["CropBox"]["Max"]));
            assert!(near([crop.x_min, crop.y_min], low), "{label}: {crop:?}");
            assert!(near([crop.x_max, crop.y_max], high), "{label}: {crop:?}");
        }
        assert_eq!(
            viewer.annotation_crop.is_some(),
            row["AnnotationCropActive"].as_i64() == Some(1),
            "{label}: annotation crop"
        );
        if let Some(margins) = viewer.annotation_crop {
            let api = &row["AnnotationCropOffsets"];
            assert!(
                near(
                    [margins.left, margins.right],
                    [number(&api["Left"]), number(&api["Right"])]
                ) && near(
                    [margins.top, margins.bottom],
                    [number(&api["Top"]), number(&api["Bottom"])]
                ),
                "{label}: {margins:?}"
            );
        }
        match viewport.center {
            None => without += 1,
            Some(center) if near(center, centre) => at_the_crop += 1,
            Some(_) => away += 1,
        }
    }
    // Annotation past the crop region moves the box centre away from the crop region's middle.
    assert_eq!((at_the_crop, away, without), (6, 5, 3));
}
