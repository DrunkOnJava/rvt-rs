//! A family file's own types and their parameter values, read from its
//! records (#1189, RE-508), equal the type table Revit wrote in its PartAtom
//! stream at save, on Autodesk's sample family of every release (2016 to
//! 2027, the phi-ag corpus, `RVT_SAMPLES_DIR`).
//!
//! The family's `FamilyTypeTable` names its three types as PartAtom does, in
//! its order, and each value PartAtom prints of a parameter the family
//! defines (Height, Length, Width in mm; Base and Top Material by name)
//! equals the record's value at PartAtom's precision. Default Elevation, a
//! built-in, has no definition in the file and is not read. The family's
//! saved parameters are read too, where until #1189 the native preamble
//! refused every family whose increment table opens with its template's
//! rows (`invalid increment episode range`, RE-281 §6).
//!
//! `RVT_REQUIRE_CORPUS=1` turns a missing release into a failure.

mod common;

use rvt::RevitFile;
use rvt::elements::parameters::{family_types_lossy, saved_parameters_lossy};
use rvt::walker;

fn require_family_corpus() -> bool {
    std::env::var("RVT_REQUIRE_CORPUS")
        .ok()
        .is_some_and(|v| v == "1" || v == "true")
}

/// The digits PartAtom prints after the point.
fn decimals(text: &str) -> i32 {
    text.split_once('.').map_or(0, |(_, d)| d.len() as i32)
}

#[test]
fn family_types_from_records_equal_partatom_on_every_release() {
    let mut missing = Vec::new();
    let mut checked = 0;
    for year in common::ALL_YEARS {
        let path = common::sample_for_year(year);
        if !path.exists() {
            missing.push(year);
            continue;
        }
        let mut rf = RevitFile::open(&path).expect("open family");
        let atom = rf
            .part_atom()
            .expect("PartAtom")
            .family_types()
            .expect("PartAtom types");
        let read = family_types_lossy(&mut rf);
        assert!(
            read.diagnostics.warnings.is_empty(),
            "{year}: {:?}",
            read.diagnostics.warnings
        );
        let records = read.value.expect("the family's own types");
        let names: Vec<&str> = records
            .iter()
            .map(|t| t["name"].as_str().expect("a named type"))
            .collect();
        let atom_names: Vec<&str> = atom.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, atom_names, "{year}: type names");
        assert_eq!(
            records
                .iter()
                .filter(|t| t["current"].as_bool() == Some(true))
                .count(),
            1,
            "{year}: one current type"
        );
        let mut compared = 0;
        for (record, atom) in records.iter().zip(&atom) {
            for parameter in &atom.parameters {
                let name = parameter.display_name.as_deref().unwrap_or(&parameter.name);
                let Some(value) = record["parameters"]
                    .as_array()
                    .expect("parameters")
                    .iter()
                    .find(|p| p["name"].as_str() == Some(name))
                else {
                    assert_eq!(
                        parameter.kind.as_deref(),
                        Some("system"),
                        "{year} {}: {name} not read",
                        atom.name
                    );
                    continue;
                };
                match parameter.type_of_parameter.as_deref() {
                    Some("Length") => {
                        assert_eq!(parameter.units.as_deref(), Some("mm"));
                        let mm = value["si_value"].as_f64().expect("SI length") * 1000.0;
                        let printed: f64 = parameter.value.parse().expect("mm");
                        let half = 0.5 * 10f64.powi(-decimals(&parameter.value));
                        assert!(
                            (mm - printed).abs() <= half + 1e-9,
                            "{year} {}: {name} {mm} mm, PartAtom {}",
                            atom.name,
                            parameter.value
                        );
                    }
                    Some("Material") => assert_eq!(
                        value["target_name"].as_str(),
                        Some(parameter.value.as_str()),
                        "{year} {}: {name}",
                        atom.name
                    ),
                    other => panic!("{year}: {name} of an unexpected type {other:?}"),
                }
                compared += 1;
            }
        }
        // Height, Length, Width and the two materials, on each of three types.
        assert_eq!(compared, 15, "{year}: values compared");

        let elements: Vec<_> = walker::iter_elements(&mut rf)
            .expect("iter_elements")
            .collect();
        let saved = saved_parameters_lossy(&mut rf, &elements);
        assert!(
            saved.diagnostics.warnings.is_empty(),
            "{year}: {:?}",
            saved.diagnostics.warnings
        );
        checked += 1;
    }
    assert!(
        missing.is_empty() || !require_family_corpus(),
        "family corpus incomplete — missing release(s): {missing:?}. RVT_REQUIRE_CORPUS \
         is set, so this is a regression, not a setup gap."
    );
    if checked == 0 {
        eprintln!("skipping: no family file under RVT_SAMPLES_DIR");
    }
}

/// `rvt-info --json` on each sample family lists the types read from its
/// records under `family_type_records`, named as PartAtom's `family_types`,
/// and meets `docs/schemas/summary.schema.json`.
#[test]
fn rvt_info_lists_the_family_types_read_from_records() {
    let mut checked = 0;
    for year in common::ALL_YEARS {
        let path = common::sample_for_year(year);
        if !path.exists() {
            continue;
        }
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_rvt-info"))
            .arg(&path)
            .arg("--json")
            .output()
            .expect("run rvt-info");
        assert!(
            output.status.success(),
            "{year}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let info: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        crate::json_schema_contracts::validate(
            &crate::json_schema_contracts::load_schema("summary.schema.json"),
            &info,
        )
        .unwrap_or_else(|e| panic!("{year}: summary schema: {e}"));
        let names = |key: &str| -> Vec<String> {
            info[key]
                .as_array()
                .unwrap_or_else(|| panic!("{year}: no {key}"))
                .iter()
                .map(|t| t["name"].as_str().unwrap_or_default().to_string())
                .collect()
        };
        assert_eq!(
            names("family_type_records"),
            names("family_types"),
            "{year}"
        );
        checked += 1;
    }
    if checked == 0 {
        eprintln!("skipping: no family file under RVT_SAMPLES_DIR");
    }
}
