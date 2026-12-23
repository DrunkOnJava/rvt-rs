mod common;

use common::{sample_for_year, samples_dir};
use serde_json::Value;
use std::{path::Path, process::Command};

fn corpus_available() -> bool {
    sample_for_year(2024).exists()
        && sample_for_year(2023).exists()
        && sample_for_year(2022).exists()
}

pub(crate) fn load_schema(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("schemas")
        .join(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("read schema {}: {err}", path.display()));
    serde_json::from_str(&text)
        .unwrap_or_else(|err| panic!("parse schema {}: {err}", path.display()))
}

fn command_json(command: &str, args: &[&std::ffi::OsStr]) -> Value {
    let output = Command::new(command)
        .args(args)
        .output()
        .unwrap_or_else(|err| panic!("run {command}: {err}"));
    assert!(
        output.status.success(),
        "{command} failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|err| panic!("parse {command} JSON: {err}"))
}

pub(crate) fn validate(schema: &Value, value: &Value) -> Result<(), String> {
    validate_at(schema, schema, value, "$")
}

fn validate_at(root: &Value, schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        // A reference to a sibling schema (`export-diagnostics.schema.json`)
        // is validated against that file, as a consumer resolving it from
        // this schema's `$id` would.
        if !reference.starts_with('#') {
            let other = load_schema(reference);
            return validate_at(&other, &other, value, path);
        }
        let resolved = resolve_ref(root, reference)?;
        return validate_at(root, resolved, value, path);
    }

    if let Some(min) = schema.get("minLength").and_then(Value::as_u64) {
        if let Some(text) = value.as_str() {
            if (text.chars().count() as u64) < min {
                return Err(format!("{path}: {text:?} is shorter than {min}"));
            }
        }
    }

    if let Some(expected) = schema.get("const") {
        if expected != value {
            return Err(format!(
                "{path}: {value:?} is not the constant {expected:?}"
            ));
        }
    }

    if let Some(options) = schema.get("anyOf").and_then(Value::as_array) {
        if options
            .iter()
            .any(|option| validate_at(root, option, value, path).is_ok())
        {
            return Ok(());
        }
        return Err(format!("{path}: did not match any anyOf branch"));
    }

    if let Some(expected) = schema.get("type") {
        validate_type(expected, value, path)?;
    }

    if let Some(enumerants) = schema.get("enum").and_then(Value::as_array) {
        if !enumerants.iter().any(|candidate| candidate == value) {
            return Err(format!("{path}: value {value:?} is not in enum"));
        }
    }

    if let Some(minimum) = schema.get("minimum").and_then(Value::as_f64) {
        if let Some(number) = value.as_f64() {
            if number < minimum {
                return Err(format!("{path}: {number} is below minimum {minimum}"));
            }
        }
    }

    if let Some(maximum) = schema.get("maximum").and_then(Value::as_f64) {
        if let Some(number) = value.as_f64() {
            if number > maximum {
                return Err(format!("{path}: {number} is above maximum {maximum}"));
            }
        }
    }

    if let Some(object) = value.as_object() {
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for key in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(key) {
                    return Err(format!("{path}: missing required property {key}"));
                }
            }
        }

        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (key, property_schema) in properties {
                if let Some(child) = object.get(key) {
                    validate_at(root, property_schema, child, &format!("{path}.{key}"))?;
                }
            }
        }

        if let Some(additional) = schema.get("additionalProperties") {
            if additional.is_object() {
                let properties = schema
                    .get("properties")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                for (key, child) in object {
                    if !properties.contains_key(key) {
                        validate_at(root, additional, child, &format!("{path}.{key}"))?;
                    }
                }
            }
        }
    }

    if let Some(array) = value.as_array() {
        if let Some(min) = schema.get("minItems").and_then(Value::as_u64) {
            if (array.len() as u64) < min {
                return Err(format!("{path}: {} items, fewer than {min}", array.len()));
            }
        }
        if let Some(max) = schema.get("maxItems").and_then(Value::as_u64) {
            if (array.len() as u64) > max {
                return Err(format!("{path}: {} items, more than {max}", array.len()));
            }
        }
        if let Some(item_schema) = schema.get("items") {
            for (idx, child) in array.iter().enumerate() {
                validate_at(root, item_schema, child, &format!("{path}[{idx}]"))?;
            }
        }
    }

    Ok(())
}

fn validate_type(expected: &Value, value: &Value, path: &str) -> Result<(), String> {
    match expected {
        Value::String(kind) => validate_type_name(kind, value, path),
        Value::Array(kinds) => {
            if kinds
                .iter()
                .filter_map(Value::as_str)
                .any(|kind| validate_type_name(kind, value, path).is_ok())
            {
                Ok(())
            } else {
                Err(format!(
                    "{path}: value {value:?} did not match any allowed type"
                ))
            }
        }
        _ => Err(format!(
            "{path}: schema type must be a string or string array"
        )),
    }
}

fn validate_type_name(kind: &str, value: &Value, path: &str) -> Result<(), String> {
    let ok = match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
        "number" => value.as_f64().is_some(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => return Err(format!("{path}: unsupported schema type {other}")),
    };
    if ok {
        Ok(())
    } else {
        Err(format!("{path}: expected {kind}, got {value:?}"))
    }
}

fn resolve_ref<'a>(root: &'a Value, reference: &str) -> Result<&'a Value, String> {
    let Some(pointer) = reference.strip_prefix('#') else {
        return Err(format!("unsupported non-local ref {reference}"));
    };
    root.pointer(pointer)
        .ok_or_else(|| format!("unresolved ref {reference}"))
}

#[test]
fn checked_in_schemas_are_valid_json_schema_documents() {
    for name in [
        "summary.schema.json",
        "schema-diagnostics.schema.json",
        "element-records.schema.json",
        "export-diagnostics.schema.json",
        "corpus-report.schema.json",
        "element-counts.schema.json",
        "support-matrix.schema.json",
        "es-observation.schema.json",
        "es-capability.schema.json",
        "file-metadata.schema.json",
        "inventory-row.schema.json",
        "capability-manifest.schema.json",
        "elem-table.schema.json",
        "history.schema.json",
        "analyze.schema.json",
        "inspect.schema.json",
        "ifc-compare.schema.json",
        "rvt-diff-elements.schema.json",
        "schema-table.schema.json",
        "corpus-doctor.schema.json",
    ] {
        let schema = load_schema(name);
        assert_eq!(
            schema["$schema"], "https://json-schema.org/draft/2020-12/schema",
            "{name} should declare the draft it uses"
        );
        assert!(schema["$id"].is_string(), "{name} should declare an id");
        assert!(schema["title"].is_string(), "{name} should declare a title");
        assert_eq!(schema["type"], "object", "{name} should describe an object");
    }

    for name in ["decoded-elements.schema.json", "all-elements.schema.json"] {
        let list = load_schema(name);
        assert_eq!(
            list["$schema"],
            "https://json-schema.org/draft/2020-12/schema"
        );
        assert!(list["$id"].is_string());
        assert!(list["title"].is_string());
        assert_eq!(list["type"], "array");
    }
}

/// `summary.schema.json` embeds the metadata definition (the in-test
/// validator resolves only local refs); it must not drift from the
/// standalone `file-metadata.schema.json`.
#[test]
fn summary_embeds_the_file_metadata_schema_verbatim() {
    let summary = load_schema("summary.schema.json");
    let metadata = load_schema("file-metadata.schema.json");
    for key in ["type", "required", "properties"] {
        assert_eq!(
            summary["$defs"]["file_metadata"][key], metadata[key],
            "summary.schema.json $defs.file_metadata.{key} drifted from file-metadata.schema.json"
        );
    }
}

/// `rvt-info` on one file and on a folder, against the tier-1 synthetic
/// fixtures — runs with no Autodesk corpus present.
#[test]
fn tier1_info_cli_validates_summary_and_inventory_schemas() {
    let tier1 = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("tier1");
    let fixture = tier1
        .join("architectural-2024")
        .join("architectural-2024.rvt");
    if !fixture.exists() {
        eprintln!(
            "skipping tier1 info schema test: missing {}",
            fixture.display()
        );
        return;
    }
    let summary = command_json(
        env!("CARGO_BIN_EXE_rvt-info"),
        &[fixture.as_os_str(), std::ffi::OsStr::new("--json")],
    );
    validate(&load_schema("summary.schema.json"), &summary).expect("summary schema validation");

    let rows = command_json(
        env!("CARGO_BIN_EXE_rvt-info"),
        &[tier1.as_os_str(), std::ffi::OsStr::new("--json")],
    );
    let rows = rows.as_array().expect("inventory is a JSON array");
    assert!(
        rows.len() >= 3,
        "expected the three tier-1 fixtures, got {rows:?}"
    );
    let schema = load_schema("inventory-row.schema.json");
    for row in rows {
        validate(&schema, row).expect("inventory-row schema validation");
    }
}

#[test]
fn tier1_elements_cli_validates_decoded_and_counts_schemas() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join("tier1")
        .join("architectural-2024")
        .join("architectural-2024.rvt");
    if !fixture.exists() {
        eprintln!(
            "skipping tier1 elements schema test: missing {}",
            fixture.display()
        );
        return;
    }

    let elements = command_json(env!("CARGO_BIN_EXE_rvt-elements"), &[fixture.as_os_str()]);
    validate(&load_schema("decoded-elements.schema.json"), &elements)
        .expect("decoded-elements schema validation");

    let counts = command_json(
        env!("CARGO_BIN_EXE_rvt-elements"),
        &[fixture.as_os_str(), std::ffi::OsStr::new("--counts")],
    );
    validate(&load_schema("element-counts.schema.json"), &counts)
        .expect("element-counts schema validation");
    assert!(counts["total"].as_u64().is_some());
}

/// `rvt-elements --all` on RE1 Architecture: the list has each element that the file's own
/// `Global/ElemTable` declares, once, whether or not it's in an export, and every one that
/// Revit's own export names. Each `UniqueId` ends in its element's id (#2468).
#[test]
fn elements_all_lists_what_revit_exports_and_the_rest() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR") else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR not set");
        return;
    };
    let model = Path::new(&dir).join("RE1-Architecture.rvt");
    let revit = Path::new(&dir).join("RE1-Architecture.ifc");
    if !model.exists() || !revit.exists() {
        eprintln!("skipping: RE1-Architecture absent");
        return;
    }
    let bin = env!("CARGO_BIN_EXE_rvt-elements");
    let all = std::ffi::OsStr::new("--all");
    let list = command_json(bin, &[model.as_os_str(), all]);
    validate(&load_schema("all-elements.schema.json"), &list).expect("all-elements schema");
    let list = list.as_array().expect("a list");
    let mut held = std::collections::BTreeMap::new();
    for element in list {
        let id = element["id"].as_u64().expect("an id");
        let unique = element["unique_id"].as_str().expect("a UniqueId");
        assert!(unique.ends_with(&format!("-{id:08x}")), "{unique} of {id}");
        held.insert(id, element["class_name"].as_str().expect("a class"));
    }
    assert_eq!(held.len(), list.len(), "each element is listed once");
    let table = command_json(
        env!("CARGO_BIN_EXE_rvt-elem-table"),
        &[model.as_os_str(), "--json".as_ref()],
    );
    let declared: std::collections::BTreeSet<u64> = table["records"]
        .as_array()
        .expect("the table's records")
        .iter()
        .map(|record| record["id_secondary"].as_u64().expect("an id"))
        .collect();
    assert!(held.keys().eq(declared.iter()), "the list is the table's");

    // Revit's export has an element's ElementId in its `Tag`, the last text of its line.
    let export = std::fs::read_to_string(&revit).expect("Revit's export");
    let mut tags = 0;
    for line in export.lines().filter(|line| !line.contains("TYPE(")) {
        let texts: Vec<&str> = line.split('\'').skip(1).step_by(2).collect();
        let (Some(global_id), Some(tag)) = (texts.first(), texts.last()) else {
            continue;
        };
        if global_id.len() != 22 || texts.len() < 2 {
            continue;
        }
        if let Ok(tag) = tag.parse::<u64>() {
            assert!(held.contains_key(&tag), "{line} isn't in the list");
            tags += 1;
        }
    }
    assert!(tags > 50, "{tags} elements of Revit's export compared");
    for class in ["Level", "DBViewPlan", "BasicWallType"] {
        assert!(held.values().any(|held| *held == class), "no {class}");
    }

    let counts = command_json(bin, &[model.as_os_str(), all, "--counts".as_ref()]);
    validate(&load_schema("element-counts.schema.json"), &counts).expect("element-counts schema");
    assert_eq!(counts["total"].as_u64(), Some(list.len() as u64));
}

/// `rvt-ifc --diagnostics` on `model` with the `extra` flags, parsed.
fn ifc_diagnostics(model: &Path, tag: &str, extra: &[&str]) -> Value {
    let dir = std::env::temp_dir();
    let diagnostics_path = dir.join(format!(
        "rvt-schema-contract-{}-{tag}-diagnostics.json",
        std::process::id()
    ));
    let ifc_path = dir.join(format!(
        "rvt-schema-contract-{}-{tag}-out.ifc",
        std::process::id()
    ));
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"))
        .arg(model)
        .arg("-o")
        .arg(&ifc_path)
        .arg("--diagnostics")
        .arg(&diagnostics_path)
        .args(extra)
        .output()
        .expect("run rvt-ifc");
    assert!(
        output.status.success(),
        "rvt-ifc failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let value = serde_json::from_str(
        &std::fs::read_to_string(&diagnostics_path).expect("read diagnostics JSON"),
    )
    .expect("parse diagnostics JSON");
    let _ = std::fs::remove_file(&diagnostics_path);
    let _ = std::fs::remove_file(&ifc_path);
    value
}

/// #1325: the diagnostics have no `decoded.element_provenance` unless
/// `rvt-ifc --element-provenance` asks for it, and, asked for, the section
/// validates against the schema on real output: the committed synthetic
/// project, and Einhoven (partition element records and native records) when
/// the project corpus is present.
#[test]
fn element_provenance_section_validates_against_the_diagnostics_schema() {
    let schema = load_schema("export-diagnostics.schema.json");
    let mut models = vec![(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("corpus")
            .join("tier1")
            .join("architectural-2024")
            .join("architectural-2024.rvt"),
        false,
    )];
    if let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR") {
        let einhoven = Path::new(&dir).join("Revit_IFC5_Einhoven.rvt");
        if einhoven.is_file() {
            models.push((einhoven, true));
        }
    }
    for (index, (model, has_elements)) in models.iter().enumerate() {
        let without = ifc_diagnostics(model, &format!("off{index}"), &[]);
        assert!(
            without["decoded"].get("element_provenance").is_none(),
            "{}: the diagnostics list element provenance unasked",
            model.display()
        );
        let with = ifc_diagnostics(model, &format!("on{index}"), &["--element-provenance"]);
        validate(&schema, &with).expect("element provenance schema validation");
        let table = &with["decoded"]["element_provenance"];
        assert!(table.is_object(), "{}: no table", model.display());
        assert!(table["by_carrier"].is_object(), "{table}");
        if *has_elements {
            assert!(
                table["elements"]
                    .as_object()
                    .is_some_and(|elements| !elements.is_empty()),
                "{}: no element listed",
                model.display()
            );
        }
        // #1326: the same for the log of per-element decisions.
        assert!(
            without.get("export_decisions").is_none(),
            "{}: the diagnostics list decisions unasked",
            model.display()
        );
        let with = ifc_diagnostics(model, &format!("log{index}"), &["--export-decisions"]);
        validate(&schema, &with).expect("export decisions schema validation");
        let log = &with["export_decisions"];
        assert!(log.is_object(), "{}: no log", model.display());
        assert!(log["reasons"].is_object() && log["entries"].is_array());
        if *has_elements {
            assert!(
                log["entries"]
                    .as_array()
                    .is_some_and(|entries| !entries.is_empty()),
                "{}: no decision listed",
                model.display()
            );
        }
        assert!(
            with["decoded"].get("element_provenance").is_none(),
            "{}: the table comes with the log",
            model.display()
        );
    }
}

/// The CLIs whose JSON had no contract (#873, S2), on the tier-1 synthetic
/// project and the committed synthetic IFC files, so they run with no
/// Autodesk corpus present. `rvt-history`'s default output needs a real
/// document history, and `rvt-elem-table` a real `Global/ElemTable` (the
/// fixtures' is empty), so those two are checked on the family corpus below.
#[test]
fn tier1_report_clis_validate_against_their_schemas() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = root
        .join("corpus")
        .join("tier1")
        .join("architectural-2024")
        .join("architectural-2024.rvt");
    let file = fixture.as_os_str();
    let json = std::ffi::OsStr::new("--json");

    let analyze = command_json(env!("CARGO_BIN_EXE_rvt-analyze"), &[file, json]);
    validate(&load_schema("analyze.schema.json"), &analyze).expect("analyze schema validation");

    let inspect = command_json(env!("CARGO_BIN_EXE_rvt-inspect"), &[file, json]);
    validate(&load_schema("inspect.schema.json"), &inspect).expect("inspect schema validation");

    // The error report, which rvt-inspect --json prints with a nonzero exit
    // for a file it cannot read.
    let not_revit = root.join("README.md");
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-inspect"))
        .arg(&not_revit)
        .arg("--json")
        .output()
        .expect("run rvt-inspect");
    assert!(!output.status.success(), "rvt-inspect read README.md");
    let report: Value = serde_json::from_slice(&output.stdout)
        .expect("rvt-inspect prints its error report as JSON");
    validate(&load_schema("inspect.schema.json"), &report)
        .expect("inspect error report schema validation");
    assert!(report["error"].is_string(), "{report}");

    let schema_table = command_json(env!("CARGO_BIN_EXE_rvt-schema"), &[file, json]);
    validate(&load_schema("schema-table.schema.json"), &schema_table)
        .expect("schema-table schema validation");

    let strings = command_json(
        env!("CARGO_BIN_EXE_rvt-history"),
        &[file, std::ffi::OsStr::new("--all-strings"), json],
    );
    validate(&load_schema("history.schema.json"), &strings)
        .expect("history --all-strings schema validation");
    assert!(
        strings["global_latest"].is_array() && strings["partitions"].is_array(),
        "--all-strings prints the string records, not the history: {strings}"
    );

    let doctor = command_json(
        env!("CARGO_BIN_EXE_rvt-corpus"),
        &[
            std::ffi::OsStr::new("doctor"),
            root.join("corpus").join("tier1").as_os_str(),
            json,
        ],
    );
    validate(&load_schema("corpus-doctor.schema.json"), &doctor)
        .expect("corpus doctor schema validation");
    assert!(
        doctor["files_scanned"].as_u64() >= Some(3),
        "the three tier-1 projects: {doctor}"
    );

    let matrix = command_json(
        env!("CARGO_BIN_EXE_rvt-capabilities"),
        &[std::ffi::OsStr::new("--matrix"), json],
    );
    validate(&load_schema("support-matrix.schema.json"), &matrix)
        .expect("rvt-capabilities --matrix schema validation");
    let shipped: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("docs").join("support-matrix.json"))
            .expect("read docs/support-matrix.json"),
    )
    .expect("parse docs/support-matrix.json");
    assert_eq!(
        matrix, shipped,
        "--matrix prints the shipped support matrix"
    );

    let capabilities = command_json(env!("CARGO_BIN_EXE_rvt-capabilities"), &[]);
    validate(
        &load_schema("capability-manifest.schema.json"),
        &capabilities,
    )
    .expect("capability manifest schema validation");

    let report = std::env::temp_dir().join(format!(
        "rvt-ifc-compare-contract-{}.json",
        std::process::id()
    ));
    let output = Command::new(env!("CARGO_BIN_EXE_rvt-ifc-compare"))
        .arg(root.join("tests/fixtures/synthetic-project.ifc"))
        .arg(root.join("tests/fixtures/synthetic-structural.ifc"))
        .arg("--quiet")
        .arg("--json")
        .arg(&report)
        .output()
        .expect("run rvt-ifc-compare");
    assert!(
        output.status.success(),
        "rvt-ifc-compare failed\nstderr:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = std::fs::read_to_string(&report).expect("read the comparison report");
    let _ = std::fs::remove_file(&report);
    let compare: Value = serde_json::from_str(&text).expect("parse the comparison report");
    validate(&load_schema("ifc-compare.schema.json"), &compare)
        .expect("ifc-compare schema validation");

    // rvt-diff --elements (#1843): a file against itself changes nothing,
    // and between two projects every element of each is counted once.
    let elements = |left: &Path, right: &Path| -> Value {
        let report = std::env::temp_dir().join(format!(
            "rvt-diff-elements-contract-{}.json",
            std::process::id()
        ));
        let output = Command::new(env!("CARGO_BIN_EXE_rvt-diff"))
            .arg("--elements")
            .arg(left)
            .arg(right)
            .arg("--json")
            .arg(&report)
            .output()
            .expect("run rvt-diff --elements");
        assert!(
            output.status.success(),
            "rvt-diff --elements failed\nstderr:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let text = std::fs::read_to_string(&report).expect("read the element comparison");
        let _ = std::fs::remove_file(&report);
        let value: Value = serde_json::from_str(&text).expect("parse the element comparison");
        validate(&load_schema("rvt-diff-elements.schema.json"), &value)
            .expect("rvt-diff-elements schema validation");
        value
    };
    let count = |value: &Value, key: &str| -> u64 {
        value[key].as_array().map_or_else(
            || value[key].as_u64().unwrap_or(0),
            |items| items.len() as u64,
        )
    };
    let same = elements(fixture.as_path(), fixture.as_path());
    assert_eq!(
        (
            count(&same, "added"),
            count(&same, "removed"),
            count(&same, "changed")
        ),
        (0, 0, 0),
        "a file against itself: {same}"
    );
    assert_eq!(count(&same, "unchanged"), count(&same, "left_elements"));
    assert_eq!(
        (
            same["set_aside"]["left"].as_u64(),
            same["set_aside"]["right"].as_u64()
        ),
        (Some(0), Some(0)),
        "a tier-1 export writes no GlobalId twice: {same}"
    );
    let mep = root.join("corpus/tier1/mep-2024/mep-2024.rvt");
    let other = elements(fixture.as_path(), mep.as_path());
    let in_both = count(&other, "changed") + count(&other, "unchanged");
    let set_aside = |side: &str| other["set_aside"][side].as_u64().unwrap_or(u64::MAX);
    assert_eq!(
        count(&other, "left_elements"),
        count(&other, "removed") + in_both + set_aside("left"),
        "every element of the first file is removed, changed, unchanged or set aside: {other}"
    );
    assert_eq!(
        count(&other, "right_elements"),
        count(&other, "added") + in_both + set_aside("right"),
        "every element of the second file is added, changed, unchanged or set aside: {other}"
    );

    // --redact scrubs an error that names a file under a user's folder too.
    // Built from parts: the PII guard rejects a home path written out in full.
    let (root, separator) = if cfg!(windows) {
        ("C:", "\\")
    } else {
        ("", "/")
    };
    let missing = [root, "Users", "alice-redact-contract", "missing.rvt"].join(separator);
    let failed = Command::new(env!("CARGO_BIN_EXE_rvt-diff"))
        .args(["--elements", "--redact"])
        .arg(&missing)
        .arg(fixture.as_path())
        .output()
        .expect("run rvt-diff --elements --redact on a missing file");
    assert!(!failed.status.success(), "a missing file must fail");
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(
        !stderr.contains("alice-redact-contract") && stderr.contains("<redacted>"),
        "--redact left a user name in the error: {stderr}"
    );
}

#[test]
fn cli_json_outputs_validate_against_stable_schemas() {
    if !corpus_available() {
        eprintln!(
            "skipping JSON schema contract test: family corpus missing at {}",
            samples_dir().display()
        );
        return;
    }

    let sample_2024 = sample_for_year(2024);
    let sample_2023 = sample_for_year(2023);
    let sample_2022 = sample_for_year(2022);

    let summary = command_json(
        env!("CARGO_BIN_EXE_rvt-info"),
        &[
            sample_2024.as_os_str(),
            std::ffi::OsStr::new("-f"),
            std::ffi::OsStr::new("json"),
        ],
    );
    validate(&load_schema("summary.schema.json"), &summary).expect("summary schema validation");

    let history = command_json(
        env!("CARGO_BIN_EXE_rvt-history"),
        &[sample_2024.as_os_str(), std::ffi::OsStr::new("--json")],
    );
    validate(&load_schema("history.schema.json"), &history).expect("history schema validation");
    assert!(
        history["entries"].as_array().is_some_and(|e| !e.is_empty()),
        "a real family has a document history: {history}"
    );

    let partitions = command_json(
        env!("CARGO_BIN_EXE_rvt-history"),
        &[
            sample_2024.as_os_str(),
            std::ffi::OsStr::new("--partitions"),
            std::ffi::OsStr::new("--json"),
        ],
    );
    validate(&load_schema("history.schema.json"), &partitions)
        .expect("history --partitions schema validation");
    assert!(
        partitions["partitions"]
            .as_array()
            .is_some_and(|r| !r.is_empty()),
        "--partitions reads the family's Partitions/NN strings"
    );

    // A real schema carries the FieldType shapes the tier-1 fixture does not.
    let table = command_json(
        env!("CARGO_BIN_EXE_rvt-schema"),
        &[sample_2024.as_os_str(), std::ffi::OsStr::new("--json")],
    );
    validate(&load_schema("schema-table.schema.json"), &table)
        .expect("schema-table schema validation on a family");
    let shapes: std::collections::BTreeSet<String> = table["classes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|class| class["fields"].as_array().into_iter().flatten())
        .filter_map(|field| match &field["field_type"] {
            Value::String(unit) => Some(unit.clone()),
            Value::Object(tagged) => tagged.keys().next().cloned(),
            _ => None,
        })
        .collect();
    for shape in ["Primitive", "String", "ElementId", "Container"] {
        assert!(
            shapes.contains(shape),
            "no {shape} field in the family's schema: {shapes:?}"
        );
    }

    let elem_table = command_json(
        env!("CARGO_BIN_EXE_rvt-elem-table"),
        &[sample_2024.as_os_str(), std::ffi::OsStr::new("--json")],
    );
    validate(&load_schema("elem-table.schema.json"), &elem_table)
        .expect("elem-table schema validation");
    assert!(
        elem_table["records"]
            .as_array()
            .is_some_and(|r| !r.is_empty()),
        "a real family declares elements in Global/ElemTable"
    );

    let schema_diagnostics = command_json(
        env!("CARGO_BIN_EXE_rvt-schema"),
        &[
            sample_2024.as_os_str(),
            std::ffi::OsStr::new("-f"),
            std::ffi::OsStr::new("json"),
            std::ffi::OsStr::new("--diagnostics"),
        ],
    );
    validate(
        &load_schema("schema-diagnostics.schema.json"),
        &schema_diagnostics,
    )
    .expect("schema diagnostics schema validation");

    let element_records = command_json(
        env!("CARGO_BIN_EXE_rvt-doc"),
        &[
            sample_2024.as_os_str(),
            std::ffi::OsStr::new("--json"),
            std::ffi::OsStr::new("--redact"),
        ],
    );
    validate(
        &load_schema("element-records.schema.json"),
        &element_records,
    )
    .expect("element records schema validation");

    let diagnostics_path = std::env::temp_dir().join(format!(
        "rvt-schema-contract-{}-diagnostics.json",
        std::process::id()
    ));
    let ifc_path = std::env::temp_dir().join(format!(
        "rvt-schema-contract-{}-out.ifc",
        std::process::id()
    ));
    let ifc_output = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"))
        .args([
            sample_2024.as_os_str(),
            std::ffi::OsStr::new("-o"),
            ifc_path.as_os_str(),
            std::ffi::OsStr::new("--diagnostics"),
            diagnostics_path.as_os_str(),
        ])
        .output()
        .expect("run rvt-ifc diagnostics");
    assert!(
        ifc_output.status.success(),
        "rvt-ifc failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&ifc_output.stdout),
        String::from_utf8_lossy(&ifc_output.stderr)
    );
    let export_diagnostics: Value = serde_json::from_str(
        &std::fs::read_to_string(&diagnostics_path).expect("read diagnostics JSON"),
    )
    .expect("parse diagnostics JSON");
    let _ = std::fs::remove_file(&diagnostics_path);
    let _ = std::fs::remove_file(&ifc_path);
    validate(
        &load_schema("export-diagnostics.schema.json"),
        &export_diagnostics,
    )
    .expect("export diagnostics schema validation");

    let corpus_report = command_json(
        env!("CARGO_BIN_EXE_rvt-corpus"),
        &[
            sample_2022.as_os_str(),
            sample_2023.as_os_str(),
            sample_2024.as_os_str(),
            std::ffi::OsStr::new("-f"),
            std::ffi::OsStr::new("json"),
        ],
    );
    validate(&load_schema("corpus-report.schema.json"), &corpus_report)
        .expect("corpus report schema validation");
}
