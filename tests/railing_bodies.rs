//! A railing is written as its saved mesh, or with no body: never as its
//! record box (#1635, RE-509).
//!
//! The box around a railing's path and height holds a median 0.1% of Revit's
//! body of it, and since #1626 it counted in the volume of the stair that
//! holds it. Of puzzbobb's Revit 2025 models (#356), `17_Rooms_Stairs_Spiral`
//! has two railings whose saved meshes hold `HermiteSurf` faces, which the
//! saved-mesh pass does not draw (RE-460): each must be written with no body,
//! keep its placement and say why its mesh was not drawn. The two railings
//! of `13_Rooms_Stairs`, whose meshes decode whole, stay drawn from them.
//!
//! Runs against `RVT_R2025_DIR` (or `RVT_PROJECT_CORPUS_DIR/r2025/`, as
//! `tools/ci/fetch-r2025-models.sh` lays them out). Skips what is absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::saved_meshes::{RAILING_NO_BODY_SOURCE, SAVED_MESH_BODY_SOURCE};
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

fn r2025_dir() -> Option<PathBuf> {
    std::env::var_os("RVT_R2025_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            let fallback = PathBuf::from(std::env::var_os("RVT_PROJECT_CORPUS_DIR")?).join("r2025");
            fallback.is_dir().then_some(fallback)
        })
}

/// One exported railing: its name, whether it has a body, whether it is
/// placed, and its `BodySource` and `SavedMeshRefusal`.
struct Railing {
    name: String,
    has_body: bool,
    placed: bool,
    source: Option<String>,
    refusal: Option<String>,
}

/// The railings of `model` and how many bodies its diagnostics count as
/// [`RAILING_NO_BODY_SOURCE`]; `None` where the model is absent.
fn railings(model: &str) -> Option<(Vec<Railing>, usize)> {
    let path = r2025_dir()?.join(format!("{model}.rvt"));
    if !path.is_file() {
        eprintln!("skipping: {} is absent", path.display());
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open the model");
    let run = run_export(&mut rf, &ExportOptions::default()).expect("export the model");
    let text = |set: &rvt::ifc::entities::PropertySet, name: &str| {
        set.properties
            .iter()
            .find(|property| property.name == name)
            .and_then(|property| match &property.value {
                PropertyValue::Text(text) => Some(text.clone()),
                _ => None,
            })
    };
    let railings = run
        .model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                name,
                extrusion,
                solid_shape,
                location_feet,
                property_set,
                ..
            } if ifc_type == "IFCRAILING" => Some(Railing {
                name: name.clone(),
                has_body: extrusion.is_some() || solid_shape.is_some(),
                placed: location_feet.is_some(),
                source: property_set
                    .as_ref()
                    .and_then(|set| text(set, "BodySource")),
                refusal: property_set
                    .as_ref()
                    .and_then(|set| text(set, "SavedMeshRefusal")),
            }),
            _ => None,
        })
        .collect();
    let withheld = run
        .diagnostics
        .exported
        .body_sources
        .get(RAILING_NO_BODY_SOURCE)
        .copied()
        .unwrap_or(0);
    Some((railings, withheld))
}

#[test]
fn r2025_spiral_stair_railings_whose_mesh_is_partial_have_no_body() {
    let Some((railings, withheld)) = railings("17_Rooms_Stairs_Spiral") else {
        return;
    };
    let mut names: Vec<&str> = railings.iter().map(|r| r.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["Railing:Railing 1:13680", "Railing:Railing 1:13684"],
        "the spiral stair's two railings"
    );
    for railing in &railings {
        assert!(!railing.has_body, "{} has a body", railing.name);
        assert!(railing.placed, "{} lost its placement", railing.name);
        assert_eq!(
            railing.source.as_deref(),
            Some(RAILING_NO_BODY_SOURCE),
            "{}",
            railing.name
        );
        assert_eq!(
            railing.refusal.as_deref(),
            Some("partial: unsupported surface HermiteSurf"),
            "{} says why its mesh was not drawn",
            railing.name
        );
    }
    assert_eq!(withheld, 2, "exported.body_sources counts both");
}

#[test]
fn r2025_stair_railings_whose_mesh_is_whole_keep_it() {
    let Some((railings, withheld)) = railings("13_Rooms_Stairs") else {
        return;
    };
    assert_eq!(railings.len(), 2, "the stair's two railings");
    for railing in &railings {
        assert!(railing.has_body, "{} has no body", railing.name);
        assert_eq!(
            railing.source.as_deref(),
            Some(SAVED_MESH_BODY_SOURCE),
            "{}",
            railing.name
        );
    }
    assert_eq!(withheld, 0);
}
