//! RE-612: on a 2020 file Revit's own IFC export writes
//! `Qto_DoorBaseQuantities` and `Qto_WindowBaseQuantities` for the
//! type-sized stock instances in `original-door-window.rvt`: eleven doors at
//! 800 x 2100 mm and six windows at 1010 x 1010 mm, with Area their product.
//! The fixture is local (not committed: Autodesk stock content); its exact
//! SHA-256 is checked and the test skips when unset:
//!
//! ```text
//! RVT_DOOR_WINDOW_2020_FIXTURE=/path/to/original-door-window.rvt cargo test \
//!     --test integration door_window_base_quantities
//! ```
//!
//! The oracle covers only these drawn-size-equals-type-size instances. It
//! does not establish a quantity for a drawn-size-different-from-type
//! instance or for another release.

use rvt::RevitFile;
use rvt::ifc::{RvtDocExporter, write_step};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;

const FIXTURE_SHA256: &str = "60db0271da081210a710bd13afb4bad1d01abd967964afdcb6909ba88e258251";

#[test]
fn file_2020_writes_revits_door_window_base_quantities() {
    let Some(path) = std::env::var_os("RVT_DOOR_WINDOW_2020_FIXTURE") else {
        eprintln!("skipping: RVT_DOOR_WINDOW_2020_FIXTURE is not set");
        return;
    };
    let bytes = std::fs::read(&path).expect("read local 2020 fixture");
    let digest = hex::encode(Sha256::digest(&bytes));
    assert_eq!(
        digest, FIXTURE_SHA256,
        "RVT_DOOR_WINDOW_2020_FIXTURE must be the measured 2020 fixture"
    );
    let mut rf = RevitFile::open(Path::new(&path)).expect("open 2020 fixture");
    let result = RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .expect("export");
    let step = write_step(&result.model);

    // IfcQuantityLength / IfcQuantityArea are keyed by their STEP id.
    let mut quantities: HashMap<String, (String, f64)> = HashMap::new();
    for line in step.lines() {
        let Some((id, body)) = line.strip_prefix('#').and_then(|l| l.split_once('=')) else {
            continue;
        };
        let Some(open) = body.find('(') else {
            continue;
        };
        if !matches!(&body[..open], "IFCQUANTITYLENGTH" | "IFCQUANTITYAREA") {
            continue;
        }
        let Some(args) = body[open + 1..].strip_suffix(");") else {
            continue;
        };
        let mut fields = args.split(',');
        let Some(name) = fields.next() else {
            continue;
        };
        let name = name.trim_matches('\'').to_string();
        let (Some(_), Some(_), Some(value)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        if let Ok(value) = value.parse::<f64>() {
            quantities.insert(id.to_string(), (name, value));
        }
    }

    let (mut doors, mut windows) = (0usize, 0usize);
    for line in step.lines() {
        let Some((_, body)) = line.strip_prefix('#').and_then(|l| l.split_once('=')) else {
            continue;
        };
        let Some(open) = body.find('(') else {
            continue;
        };
        if &body[..open] != "IFCELEMENTQUANTITY" {
            continue;
        }
        let Some(args) = body[open + 1..].strip_suffix(");") else {
            continue;
        };
        let (door, window) = (
            args.contains("'Qto_DoorBaseQuantities'"),
            args.contains("'Qto_WindowBaseQuantities'"),
        );
        if !door && !window {
            continue;
        }
        let Some((_, references)) = args.rsplit_once(",(") else {
            continue;
        };
        let Some(references) = references.strip_suffix(')') else {
            continue;
        };
        let mut size = HashMap::<String, f64>::new();
        for reference in references.split(',') {
            if let Some((name, value)) = quantities.get(reference.trim_start_matches('#')) {
                size.insert(name.clone(), *value);
            }
        }
        let width = size.get("Width").expect("Width quantity");
        let height = size.get("Height").expect("Height quantity");
        let area = size.get("Area").expect("Area quantity");
        assert!(
            (area - width * height).abs() <= 1e-4,
            "Area {area} is not Width {width} * Height {height}"
        );
        if door {
            doors += 1;
            assert!((width - 0.8).abs() <= 1e-6 && (height - 2.1).abs() <= 1e-6);
        } else {
            windows += 1;
            assert!((width - 1.01).abs() <= 1e-6 && (height - 1.01).abs() <= 1e-6);
        }
    }
    assert_eq!(doors, 11, "doors with Revit's 2020 base quantities");
    assert_eq!(windows, 6, "windows with Revit's 2020 base quantities");
}
