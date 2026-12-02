//! `rvt-info --json --site`'s `site` against Revit's own IFC export of the same project (RE-505, #2218); without
//! `--site`, `rvt-info` gives none (Griffin's decision, 2026-11-30: a site pins a building's address).
//!
//! For each project model with Revit's export beside it in `RVT_PROJECT_CORPUS_DIR`: the latitude and longitude fall
//! in the export's `RefLatitude` and `RefLongitude` (degrees, minutes, seconds and millionths, which the export cuts),
//! the internal origin is the export's `IfcSite` placement location in feet within 1e-6 ft, and the turn is its x
//! axis's within 1e-6°. With `--redact` the site is the redaction marker. Corpus-gated through
//! `RVT_PROJECT_CORPUS_DIR` (RE1 Architecture must be there when it is set); for a site whose turn is not zero,
//! `RVT_NORDIC_LCA_DIR`'s as-built office against the values RE-505 read from its Revit export (+40.33007859°); and
//! `RVT_SAMPLES_DIR`'s families, which have none.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

const MODELS: [&str; 5] = [
    "RE1-Architecture",
    "RE1-Electrical",
    "RE1-Mechanical",
    "RE1-Plumbing",
    "2024_Core_Interior",
];

/// The STEP rows of an IFC file, by id, as `NAME(args)` with the trailing `;` removed.
fn rows(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (id, rest) = line.trim().strip_prefix('#')?.split_once('=')?;
            Some((
                id.trim().to_string(),
                rest.trim().trim_end_matches(';').to_string(),
            ))
        })
        .collect()
}

/// A row's top-level arguments, split on the commas outside parentheses and quotes.
fn arguments(row: &str) -> Vec<String> {
    let Some(open) = row.find('(') else {
        return Vec::new();
    };
    let body = &row[open + 1..row.rfind(')').unwrap_or(row.len())];
    let (mut out, mut current, mut depth, mut quoted) = (Vec::new(), String::new(), 0, false);
    for c in body.chars() {
        match c {
            '\'' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(std::mem::take(&mut current).trim().to_string());
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    out.push(current.trim().to_string());
    out
}

/// The row an argument such as `#12` refers to.
fn referred<'a>(rows: &'a BTreeMap<String, String>, argument: &str) -> Option<&'a String> {
    rows.get(argument.strip_prefix('#')?)
}

/// The numbers of a list argument such as `(1.,2.,3.)`.
fn numbers(argument: &str) -> Vec<f64> {
    argument
        .trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .filter_map(|v| v.trim().parse::<f64>().ok())
        .collect()
}

/// A compound plane angle `(d,m,s,u)` in seconds, signed.
fn compound_seconds(argument: &str) -> Option<f64> {
    let parts: Vec<i64> = argument
        .trim_matches(|c| c == '(' || c == ')')
        .split(',')
        .map(|p| p.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [d, m, s, u] = <[i64; 4]>::try_from(parts).ok()?;
    let sign = if [d, m, s, u].iter().any(|v| *v < 0) {
        -1.0
    } else {
        1.0
    };
    let [d, m, s, u] = [d, m, s, u].map(|v| v.unsigned_abs() as f64);
    Some(sign * (d * 3600.0 + m * 60.0 + s + u / 1e6))
}

/// Feet per unit of the export's length unit.
fn feet_per_unit(rows: &BTreeMap<String, String>) -> f64 {
    for row in rows.values() {
        let compact: String = row.chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(rest) = compact.strip_prefix("IFCSIUNIT(*,.LENGTHUNIT.,") {
            let factor = match rest.split(',').next() {
                Some("$") => 1.0,
                Some(".MILLI.") => 1e-3,
                Some(".CENTI.") => 1e-2,
                other => panic!("an SI length prefix this test does not read: {other:?}"),
            };
            return factor / 0.3048;
        }
    }
    panic!("no IfcSIUnit length unit in the export");
}

fn rvt_info(model: &Path, redact: bool) -> serde_json::Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rvt-info"));
    command.arg(model).arg("--json").arg("--site");
    if redact {
        command.arg("--redact");
    }
    let output = command.output().expect("run rvt-info");
    assert!(
        output.status.success(),
        "rvt-info failed on {}: {}",
        model.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let info: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("rvt-info --json is JSON");
    // The contract tests run rvt-info without --site, so the schema's `site` is checked only here.
    crate::json_schema_contracts::validate(
        &crate::json_schema_contracts::load_schema("summary.schema.json"),
        &info,
    )
    .unwrap_or_else(|e| panic!("{}: summary schema: {e}", model.display()));
    info
}

/// Checks one model's `rvt-info` site against its Revit export; returns the turn it read, in degrees.
fn check(name: &str, rvt: &Path, ifc: &Path) -> f64 {
    let info = rvt_info(rvt, false);
    let site = info
        .get("site")
        .unwrap_or_else(|| panic!("{name}: rvt-info gives no site"));
    let number = |key: &str| {
        site[key]
            .as_f64()
            .unwrap_or_else(|| panic!("{name}: no {key}"))
    };
    let text = std::fs::read_to_string(ifc).expect("read the export");
    let rows = rows(&text);
    let site_row = rows
        .values()
        .find(|r| r.starts_with("IFCSITE("))
        .expect("the export has an IfcSite");
    let site_args = arguments(site_row);
    // IfcSite: GlobalId, OwnerHistory, Name, Description, ObjectType, ObjectPlacement, Representation,
    // LongName, CompositionType, RefLatitude, RefLongitude, RefElevation, ...
    for (key, argument) in [
        ("latitude_degrees", &site_args[9]),
        ("longitude_degrees", &site_args[10]),
    ] {
        let theirs =
            compound_seconds(argument).unwrap_or_else(|| panic!("{name}: {key} in the export"));
        let ours = number(key) * 3600.0;
        // The export cuts the millionths, so |ours| lies in [|theirs|, |theirs| + 1e-6 s), with the same sign.
        assert!(
            ours.signum() == theirs.signum() || theirs == 0.0,
            "{name}: {key} sign"
        );
        let gap = ours.abs() - theirs.abs();
        assert!(
            (-1e-9..1e-6 + 1e-9).contains(&gap),
            "{name}: {key} {ours} s against the export's {theirs} s"
        );
    }
    let placement = referred(&rows, &site_args[5]).expect("the site placement");
    let placement_args = arguments(placement);
    assert_eq!(
        placement_args[0], "$",
        "{name}: the site is placed relative to nothing"
    );
    let axis = referred(&rows, &placement_args[1]).expect("the axis placement");
    let axis_args = arguments(axis);
    let unit = feet_per_unit(&rows);
    let location: Vec<f64> =
        numbers(&arguments(referred(&rows, &axis_args[0]).expect("the location"))[0])
            .iter()
            .map(|v| v * unit)
            .collect();
    let ours = site["internal_origin_in_shared_feet"]
        .as_array()
        .expect("an origin");
    assert_eq!(location.len(), 3, "{name}: a 3D site location");
    for (axis_name, (mine, theirs)) in ["east", "north", "elevation"]
        .iter()
        .zip(ours.iter().zip(&location))
    {
        let mine = mine.as_f64().expect("a number");
        assert!(
            (mine - theirs).abs() < 1e-6,
            "{name}: {axis_name} {mine} ft against the export's {theirs} ft"
        );
    }
    // An omitted RefDirection is the x axis.
    let export_turn = match axis_args.get(2).map(String::as_str) {
        None | Some("$") => 0.0,
        Some(reference) => {
            let x = numbers(&arguments(referred(&rows, reference).expect("the x axis"))[0]);
            x[1].atan2(x[0]).to_degrees()
        }
    };
    let turn = number("internal_x_axis_turn_degrees");
    assert!(
        (turn - export_turn).abs() < 1e-6,
        "{name}: turn {turn}° against the export's {export_turn}°"
    );
    assert_eq!(
        rvt_info(rvt, true)["site"],
        serde_json::Value::String("<redacted: site location>".into()),
        "{name}: --redact replaces the site with its marker"
    );
    turn
}

#[test]
fn site_location_equals_revits_export() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let mut read = 0;
    for name in MODELS {
        let (rvt, ifc) = (
            dir.join(format!("{name}.rvt")),
            dir.join(format!("{name}.ifc")),
        );
        if !rvt.exists() || !ifc.exists() {
            assert_ne!(
                name,
                "RE1-Architecture",
                "RE1-Architecture.rvt and .ifc must be in {}",
                dir.display()
            );
            continue;
        }
        check(name, &rvt, &ifc);
        read += 1;
    }
    eprintln!("site_location: {read} project models read");
    assert!(read >= 1, "no model was read");
}

#[test]
fn site_location_turned_bim4lca_office() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let rvt = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    assert!(
        rvt.exists(),
        "{} must be in the BIM4LCA corpus",
        rvt.display()
    );
    // CI's BIM4LCA corpus holds the .rvt only, so this pins what RE-505 read from Revit's own export of the
    // office on Measure's runner (runs 46531032904 and 46534572099): RefLatitude (60,28,29,46936), RefLongitude
    // (25,5,41,750335), an IfcSite placement at the origin and its x axis turned +40.33007859165684°. A turned site, so a
    // transposed matrix or a flipped sign cannot pass.
    let info = rvt_info(&rvt, false);
    let site = info.get("site").expect("the office has a site");
    let number = |key: &str| site[key].as_f64().unwrap_or_else(|| panic!("no {key}"));
    for (key, export) in [
        ("latitude_degrees", "(60,28,29,46936)"),
        ("longitude_degrees", "(25,5,41,750335)"),
    ] {
        let theirs = compound_seconds(export).expect("a compound angle");
        let gap = number(key) * 3600.0 - theirs;
        assert!(
            (-1e-9..1e-6 + 1e-9).contains(&gap),
            "{key}: {gap} s from the export's"
        );
    }
    let turn = number("internal_x_axis_turn_degrees");
    assert!(
        (turn - 40.330_078_591_656_84).abs() < 1e-6,
        "the office's turn is {turn}°"
    );
    // The text report's block, printed so CI's log shows it.
    let text = Command::new(env!("CARGO_BIN_EXE_rvt-info"))
        .arg(&rvt)
        .arg("--site")
        .output()
        .expect("run rvt-info");
    assert!(text.status.success(), "rvt-info --site failed");
    let report = String::from_utf8_lossy(&text.stdout);
    let block = report
        .split("=== site ===")
        .nth(1)
        .expect("the text report has a site block");
    eprintln!("=== site ==={block}");
    assert!(block.contains("latitude:  60.474735°"), "{block}");
    assert!(
        block.contains("turned 40.330079° from the shared x axis"),
        "{block}"
    );
    assert!(
        !block.contains("-0.0000"),
        "a zero origin prints with a sign: {block}"
    );
    for value in site["internal_origin_in_shared_feet"]
        .as_array()
        .expect("an origin")
    {
        assert!(
            value.as_f64().expect("a number").abs() < 1e-6,
            "the office's internal origin is at the shared origin"
        );
    }
}

#[test]
fn site_location_absent_on_families() {
    let Some(dir) = std::env::var_os("RVT_SAMPLES_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLES_DIR is not set");
        return;
    };
    // A family has no project site; 2022 is outside the native reader's releases and must not fail rvt-info.
    for year in [2022, 2023, 2024] {
        let family = dir.join(format!("racbasicsamplefamily-{year}.rfa"));
        assert!(
            family.exists(),
            "{} must be in the samples",
            family.display()
        );
        let info = rvt_info(&family, false);
        assert!(
            info.get("site").is_none(),
            "{year} family: rvt-info gives a site: {}",
            info["site"]
        );
    }
}

#[test]
fn site_location_needs_the_site_flag() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let model = dir.join("RE1-Architecture.rvt");
    assert!(model.exists(), "{} must be in the corpus", model.display());
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-info"))
        .arg(&model)
        .arg("--json")
        .output()
        .expect("run rvt-info");
    assert!(output.status.success(), "rvt-info failed");
    let info: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert!(
        info.get("site").is_none(),
        "rvt-info gives a site without --site"
    );
}

#[test]
fn site_location_needs_one_file() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    // A folder inventory never reads a site, so --site there is refused, not ignored.
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-info"))
        .arg(&dir)
        .arg("--site")
        .output()
        .expect("run rvt-info");
    assert!(
        !output.status.success(),
        "rvt-info --site on a folder succeeded"
    );
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("--site reads one file's site"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// `IfcSite`'s RefLatitude and RefLongitude in a STEP file, as their integers: `None` for `$`.
fn ifc_site_angles(path: &Path) -> (Option<Vec<i64>>, Option<Vec<i64>>) {
    let text = std::fs::read_to_string(path).expect("read the IFC");
    let rows = rows(&text);
    let site = rows
        .values()
        .find(|row| row.starts_with("IFCSITE("))
        .expect("an IFCSITE");
    let attributes = arguments(site);
    let angle = |i: usize| {
        let raw = attributes.get(i)?.strip_prefix('(')?.strip_suffix(')')?;
        raw.split(',').map(|p| p.trim().parse().ok()).collect()
    };
    (angle(9), angle(10))
}

/// The model context's TrueNorth in a STEP file: `None` for `$`.
fn ifc_true_north(path: &Path) -> Option<Vec<f64>> {
    let text = std::fs::read_to_string(path).expect("read the IFC");
    let rows = rows(&text);
    let context = rows
        .values()
        .find(|row| {
            row.starts_with("IFCGEOMETRICREPRESENTATIONCONTEXT(") && row.contains("'Model'")
        })
        .expect("a model context");
    let north = arguments(context).get(5)?.clone();
    let direction = referred(&rows, &north)?;
    Some(numbers(arguments(direction).first()?))
}

/// The `IfcSite` placement's x axis in a STEP file, `(x, y, z)`.
fn ifc_site_x_axis(path: &Path) -> Vec<f64> {
    let text = std::fs::read_to_string(path).expect("read the IFC");
    let rows = rows(&text);
    let site = rows
        .values()
        .find(|row| row.starts_with("IFCSITE("))
        .expect("an IFCSITE");
    let placement = referred(&rows, &arguments(site)[5]).expect("the site's placement");
    let axis = referred(&rows, &arguments(placement)[1]).expect("its axis placement");
    let x = referred(&rows, &arguments(axis)[2]).expect("its x axis");
    numbers(&arguments(x)[0])
}

/// #2218 step 4: `rvt-ifc --site` writes `IfcSite`'s RefLatitude and RefLongitude exactly as Revit's export of
/// RE1 Architecture writes them, and nothing without `--site`.
#[test]
fn site_location_equals_in_the_ifc_export() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let (rvt, ifc) = (
        dir.join("RE1-Architecture.rvt"),
        dir.join("RE1-Architecture.ifc"),
    );
    assert!(
        rvt.exists() && ifc.exists(),
        "RE1-Architecture.rvt and .ifc must be in {}",
        dir.display()
    );
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-location");
    std::fs::create_dir_all(&out).expect("create the output folder");
    for site in [true, false] {
        let path = out.join(format!("re1-architecture-site-{site}.ifc"));
        let mut command = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"));
        command.arg(&rvt).arg("-o").arg(&path);
        if site {
            command.arg("--site");
        }
        let output = command.output().expect("run rvt-ifc");
        assert!(
            output.status.success(),
            "rvt-ifc failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let ours = ifc_site_angles(&path);
        if site {
            assert!(
                String::from_utf8_lossy(&output.stderr)
                    .contains("the site's latitude and longitude are written on IfcSite"),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let theirs = ifc_site_angles(&ifc);
            assert!(
                theirs.0.is_some() && theirs.1.is_some(),
                "the export writes the site"
            );
            assert_eq!(ours, theirs, "IfcSite RefLatitude and RefLongitude");
            // True north is +y, as Revit's export writes it; RE1's site is not turned.
            let north = ifc_true_north(&path).expect("a TrueNorth");
            assert_eq!(north, vec![0.0, 1.0], "RE1's true north");
            let x = ifc_site_x_axis(&path);
            assert!(
                (x[0] - 1.0).abs() < 1e-12 && x[1].abs() < 1e-12,
                "RE1's site turned: {x:?}"
            );
        } else {
            assert_eq!(ours, (None, None), "a site written without --site");
            assert_eq!(
                ifc_true_north(&path),
                None,
                "a TrueNorth written without --site"
            );
        }
    }
}

/// A family has no project site: `rvt-ifc --site` on one still writes its IFC, with no latitude or longitude,
/// and says no site was read.
#[test]
fn site_location_absent_from_family_exports() {
    let Some(dir) = std::env::var_os("RVT_SAMPLES_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLES_DIR is not set");
        return;
    };
    let family = dir.join("racbasicsamplefamily-2024.rfa");
    assert!(
        family.exists(),
        "{} must be in the samples",
        family.display()
    );
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-location");
    std::fs::create_dir_all(&out).expect("create the output folder");
    let path = out.join("family-2024-site.ifc");
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"))
        .arg(&family)
        .arg("-o")
        .arg(&path)
        .arg("--site")
        .output()
        .expect("run rvt-ifc");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "rvt-ifc failed: {stderr}");
    assert!(stderr.contains("no site was read"), "{stderr}");
    assert_eq!(
        ifc_site_angles(&path),
        (None, None),
        "a family's IFC carries a site"
    );
}

/// The BIM4LCA office's site is turned +40.330079° (RE-505): `rvt-ifc --site` turns the `IfcSite` placement by it
/// and writes north as +y, as Revit's export does, with the latitude and longitude RE-505 read from that export, so
/// a map that places the file by its site gets both where it is and which way it faces.
#[test]
fn site_location_turned_in_the_ifc_export() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let rvt = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    assert!(rvt.exists(), "{} must be in the corpus", rvt.display());
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-location");
    std::fs::create_dir_all(&out).expect("create the output folder");
    let path = out.join("office-as-built-site.ifc");
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"))
        .arg(&rvt)
        .arg("-o")
        .arg(&path)
        .arg("--site")
        .output()
        .expect("run rvt-ifc");
    assert!(
        output.status.success(),
        "rvt-ifc failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        ifc_site_angles(&path),
        (Some(vec![60, 28, 29, 46936]), Some(vec![25, 5, 41, 750335])),
        "the office's latitude and longitude"
    );
    let turn = 40.330_078_591_656_84_f64.to_radians();
    let x = ifc_site_x_axis(&path);
    assert!(
        (x[0] - turn.cos()).abs() < 1e-12 && (x[1] - turn.sin()).abs() < 1e-12,
        "the office's site x axis is {x:?}"
    );
    let north = ifc_true_north(&path).expect("a TrueNorth");
    assert_eq!(north, vec![0.0, 1.0], "the office's true north");
}

/// #2218: `rvt-ifc --site` says when the project's internal origin sits away from its shared one, an offset the export
/// does not write yet. Autodesk's 2023 rac_basic sample has one (about 27 m, read in Measure run 46568214326), and its
/// rst_basic sample none.
#[test]
fn site_location_offset_noted_in_the_ifc_export() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is not set");
        return;
    };
    let out = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("site-location");
    std::fs::create_dir_all(&out).expect("create the output folder");
    for (name, offset) in [
        ("2023-racbasicsampleproject.rvt", true),
        ("2023-rstbasicsampleproject.rvt", false),
    ] {
        let rvt = dir.join(name);
        assert!(rvt.exists(), "{} must be in the samples", rvt.display());
        let output = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"))
            .arg(&rvt)
            .arg("-o")
            .arg(out.join(format!("{name}-site.ifc")))
            .arg("--site")
            .output()
            .expect("run rvt-ifc");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{name}: rvt-ifc failed: {stderr}");
        assert!(
            stderr.contains("the site's latitude and longitude are written on IfcSite"),
            "{name}: {stderr}"
        );
        assert_eq!(
            stderr.contains("sits away from its shared origin"),
            offset,
            "{name}: the offset note: {stderr}"
        );
    }
}
