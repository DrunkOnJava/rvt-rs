//! RE-543: reinforcing bars, each along its own centre line, as Revit's own IFC4 exports
//! write them.
//!
//! The counts, names and GlobalIds are those of Revit 2024's own export of `rst_basic`'s
//! 2024 save. The 2023 save holds the same bars.
//!
//! And #1829: `ExportOptions::no_reinforcement` leaves them out, and nothing else.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertySet, PropertyValue};
use rvt::ifc::export_content::rebar_property_set_from_fields;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, ExportRun, run_export};
use rvt::research::native_rebar::{
    REBAR_BAR_LENGTH_FIELD, REBAR_LAYOUT_RULE_FIELD, REBAR_NUMBER_OF_BARS_FIELD,
    REBAR_SCHEDULE_MARK_FIELD, REBAR_SPACING_FIELD, is_rebar_shape_parameter_caption,
    rebar_shape_parameter_field,
};
use rvt::walker::InstanceField;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The STEP text of `file`'s export, and how many bar elements it left out for want of a
/// centre line.
fn export(file: &str) -> Option<(String, usize)> {
    let mut rf = open(file)?;
    Some(run(
        &mut rf,
        false,
        "element_record_rebar_without_centre_line",
    ))
}

fn open(file: &str) -> Option<RevitFile> {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    Some(RevitFile::open(&path).expect("open"))
}

/// The STEP text of an export of `rf`, and how many elements it left out for `reason`.
fn run(rf: &mut RevitFile, no_reinforcement: bool, reason: &str) -> (String, usize) {
    let options = ExportOptions::default().with_no_reinforcement(no_reinforcement);
    let run = run_export(rf, &options).expect("export");
    let left_out = run
        .diagnostics
        .skipped
        .iter()
        .filter(|item| item.reason == reason)
        .map(|item| item.count)
        .sum();
    (write_step(&run.model), left_out)
}

/// The entity and GlobalId of everything in `step` that has one, but for the relations and
/// the sets of properties and quantities, which say something of the rest.
fn rooted(step: &str) -> BTreeSet<(&str, &str)> {
    step.lines()
        .filter_map(|line| {
            let (entity, rest) = line.split_once('=')?.1.split_once("('")?;
            let (id, _) = rest.split_once("',#")?;
            let says = ["IFCREL", "IFCPROPERTYSET", "IFCELEMENTQUANTITY"];
            (id.len() == 22 && !says.iter().any(|start| entity.starts_with(start)))
                .then_some((entity, id))
        })
        .collect()
}

fn count(step: &str, entity: &str) -> usize {
    let start = format!("={entity}(");
    step.lines().filter(|line| line.contains(&start)).count()
}

fn integer(value: i64) -> InstanceField {
    InstanceField::Integer {
        value,
        signed: true,
        size: 8,
    }
}

fn real(value: f64) -> InstanceField {
    InstanceField::Float { value, size: 8 }
}

fn rebar_fields(layout: Option<i64>, spacing: f64) -> Vec<(String, InstanceField)> {
    let mut fields = vec![
        (
            REBAR_SCHEDULE_MARK_FIELD.to_string(),
            InstanceField::String("5".to_string()),
        ),
        (REBAR_SPACING_FIELD.to_string(), real(spacing)),
        (REBAR_BAR_LENGTH_FIELD.to_string(), real(4.65)),
        (REBAR_NUMBER_OF_BARS_FIELD.to_string(), integer(17)),
    ];
    if let Some(value) = layout {
        fields.push((REBAR_LAYOUT_RULE_FIELD.to_string(), integer(value)));
    }
    for (caption, feet) in [
        ("A", 0.1143),
        ("C", 0.2),
        ("J", 0.3),
        ("R", 0.4),
        ("I", 1.0),
        ("Z", 1.0),
        ("AB", 1.0),
        ("", 1.0),
    ] {
        fields.push((rebar_shape_parameter_field(caption), real(feet)));
    }
    fields
}

fn property<'a>(set: &'a PropertySet, name: &str) -> Option<&'a PropertyValue> {
    set.properties
        .iter()
        .find(|property| property.name == name)
        .map(|property| &property.value)
}

fn label<'a>(set: &'a PropertySet, name: &str) -> Option<&'a str> {
    match property(set, name) {
        Some(PropertyValue::Label(value)) => Some(value),
        _ => None,
    }
}

fn length(set: &PropertySet, name: &str) -> Option<f64> {
    match property(set, name) {
        Some(PropertyValue::LengthFeet(value)) => Some(*value),
        _ => None,
    }
}

fn count_value(set: &PropertySet, name: &str) -> Option<i64> {
    match property(set, name) {
        Some(PropertyValue::CountValue(value)) => Some(*value),
        _ => None,
    }
}

fn step_arguments(line: &str) -> Option<Vec<&str>> {
    let rest = line.split_once('=')?.1;
    let arguments = rest.split_once('(')?.1.strip_suffix(");")?;
    let mut fields = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let bytes = arguments.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\'' {
            if quoted && bytes.get(index + 1) == Some(&b'\'') {
                index += 2;
                continue;
            }
            quoted = !quoted;
        } else if bytes[index] == b',' && !quoted {
            fields.push(&arguments[start..index]);
            start = index + 1;
        }
        index += 1;
    }
    fields.push(&arguments[start..]);
    Some(fields)
}

fn assert_rebar_property_sets(
    step: &str,
    run: &ExportRun,
    bars: usize,
    expected_sets: usize,
    expected_presence: &BTreeMap<&str, usize>,
    expected_shapes: &BTreeMap<&str, usize>,
) {
    assert_eq!(count(step, "IFCREINFORCINGBAR"), bars);
    let rebar: BTreeSet<usize> = run
        .model
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| match entity {
            IfcEntity::BuildingElement { ifc_type, .. }
                if ifc_type.eq_ignore_ascii_case("IFCREINFORCINGBAR") =>
            {
                Some(index)
            }
            _ => None,
        })
        .collect();
    assert_eq!(rebar.len(), bars);
    let mut owners = BTreeSet::new();
    let mut sets = 0usize;
    let mut presence = BTreeMap::<String, usize>::new();
    let mut shapes = BTreeMap::<String, usize>::new();
    let mut check = |owner: Option<usize>, set: &PropertySet| {
        if set.name != "RvtRebarParameters" {
            return;
        }
        sets += 1;
        if let Some(owner) = owner {
            assert!(rebar.contains(&owner), "set is not owned by a rebar");
            owners.insert(owner);
        }
        let names: BTreeSet<&str> = set.properties.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names.len(), set.properties.len(), "duplicate property name");
        for property in &set.properties {
            let name = property.name.as_str();
            let is_shape = is_rebar_shape_parameter_caption(name);
            assert!(
                is_shape
                    || matches!(
                        name,
                        "Schedule Mark"
                            | "Layout Rule"
                            | "Spacing"
                            | "Bar Length"
                            | "Number of Bars"
                    ),
                "unmeasured property {name}"
            );
            *presence.entry(name.to_string()).or_default() += 1;
            match name {
                "Schedule Mark" | "Layout Rule" => {
                    assert!(matches!(property.value, PropertyValue::Label(_)));
                }
                "Spacing" | "Bar Length" => {
                    assert!(matches!(property.value, PropertyValue::LengthFeet(_)));
                }
                "Number of Bars" => {
                    assert!(matches!(property.value, PropertyValue::CountValue(_)));
                }
                caption if is_shape => {
                    assert!(matches!(property.value, PropertyValue::LengthFeet(_)));
                    *shapes.entry(caption.to_string()).or_default() += 1;
                }
                _ => {}
            }
        }
    };
    for (index, entity) in run.model.entities.iter().enumerate() {
        match entity {
            IfcEntity::BuildingElement {
                property_set: Some(set),
                ..
            } => check(Some(index), set),
            IfcEntity::ElementPropertySet { element, set } => check(Some(*element), set),
            _ => {}
        }
    }
    assert_eq!(sets, expected_sets);
    assert_eq!(owners.len(), bars);
    assert_eq!(run.diagnostics.exported.rebar_sets_without_layout_rule, 0);
    let got_presence: BTreeMap<&str, usize> = presence
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    assert_eq!(&got_presence, expected_presence);
    let got_shapes: BTreeMap<&str, usize> = shapes
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    assert_eq!(&got_shapes, expected_shapes);

    // The serialized property types and values, and the bar's Tag attribute.
    let property_lines: BTreeMap<&str, &str> = step
        .lines()
        .filter_map(|line| {
            let (id, rest) = line.split_once('=')?;
            rest.starts_with("IFCPROPERTYSINGLEVALUE(")
                .then_some((id, rest))
        })
        .collect();
    let mut serialized_sets = 0usize;
    for line in step.lines() {
        let Some((_, rest)) = line.split_once('=') else {
            continue;
        };
        if !rest.starts_with("IFCPROPERTYSET(") || !rest.contains("'RvtRebarParameters'") {
            continue;
        }
        serialized_sets += 1;
        for property_id in rest
            .rsplit_once("(#")
            .map(|(_, list)| list.trim_end_matches("));"))
            .unwrap_or("")
            .split(',')
        {
            if property_id.is_empty() {
                continue;
            }
            let property_id = property_id.trim_start_matches('#');
            let key = format!("#{property_id}");
            let property = property_lines
                .get(key.as_str())
                .unwrap_or_else(|| panic!("missing property #{property_id}"));
            let name = property
                .split_once("'")
                .and_then(|(_, rest)| rest.split_once("'"))
                .map(|(name, _)| name)
                .unwrap_or("");
            let expected_type = match name {
                "Layout Rule" | "Schedule Mark" => "IFCLABEL(",
                "Spacing" | "Bar Length" | "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H" | "J"
                | "K" | "O" | "R" => "IFCLENGTHMEASURE(",
                "Number of Bars" => "IFCCOUNTMEASURE(",
                other => panic!("unmeasured property {other}"),
            };
            assert!(
                property.contains(expected_type),
                "{property} does not hold {expected_type}"
            );
        }
    }
    assert_eq!(serialized_sets, expected_sets);
    let mut rebar_lines = 0usize;
    for line in step
        .lines()
        .filter(|line| line.contains("=IFCREINFORCINGBAR("))
    {
        let fields = step_arguments(line).expect("bar arguments");
        let tag = fields[7];
        assert!(
            tag.starts_with('\'')
                && tag.ends_with('\'')
                && tag[1..tag.len() - 1].chars().all(|c| c.is_ascii_digit()),
            "bar Tag is not an ElementId: {tag}"
        );
        rebar_lines += 1;
    }
    assert_eq!(rebar_lines, bars);
}

#[test]
fn rebar_property_mapping_omits_unknown_layout_and_unmeasured_captions() {
    let measured = ["A", "B", "C", "D", "E", "F", "G", "H", "J", "K", "O", "R"];
    for caption in measured {
        assert!(is_rebar_shape_parameter_caption(caption));
    }
    for caption in [
        "I", "L", "M", "N", "P", "Q", "S", "T", "U", "V", "W", "X", "Y", "Z",
    ] {
        assert!(!is_rebar_shape_parameter_caption(caption));
    }
    let set = rebar_property_set_from_fields(&rebar_fields(Some(2), 0.5)).expect("set");
    assert_eq!(set.name, "RvtRebarParameters");
    assert_eq!(label(&set, "Schedule Mark"), Some("5"));
    assert_eq!(label(&set, "Layout Rule"), Some("Maximum Spacing"));
    assert_eq!(length(&set, "Spacing"), Some(0.5));
    assert_eq!(length(&set, "Bar Length"), Some(4.65));
    assert_eq!(count_value(&set, "Number of Bars"), Some(17));
    let shape_names: Vec<&str> = set
        .properties
        .iter()
        .map(|property| property.name.as_str())
        .filter(|name| is_rebar_shape_parameter_caption(name))
        .collect();
    assert_eq!(shape_names, ["A", "C", "J", "R"]);
    let names: BTreeSet<&str> = set.properties.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names.len(), set.properties.len());

    for (layout, rule, spacing) in [
        (0, "Single", false),
        (1, "Fixed Number", false),
        (2, "Maximum Spacing", true),
        (3, "Number With Spacing", true),
        (4, "Minimum Clear Spacing", true),
    ] {
        let set = rebar_property_set_from_fields(&rebar_fields(Some(layout), 0.5)).expect("set");
        assert_eq!(label(&set, "Layout Rule"), Some(rule));
        assert_eq!(
            length(&set, "Spacing").is_some(),
            spacing,
            "layout {layout}"
        );
    }
    for layout in [None, Some(5), Some(-1), Some(99)] {
        let set = rebar_property_set_from_fields(&rebar_fields(layout, 0.5)).expect("set");
        assert!(property(&set, "Layout Rule").is_none(), "layout {layout:?}");
        assert!(property(&set, "Spacing").is_none(), "layout {layout:?}");
        assert!(property(&set, "Bar Length").is_some());
        assert!(property(&set, "Number of Bars").is_some());
    }
}

#[test]
fn rebar_sets_without_layout_rule_are_counted() {
    let set = |properties: Vec<rvt::ifc::entities::Property>| PropertySet {
        name: "RvtRebarParameters".into(),
        properties,
    };
    let length = rvt::ifc::entities::Property {
        name: "Bar Length".into(),
        value: PropertyValue::LengthFeet(1.0),
    };
    let rule = rvt::ifc::entities::Property {
        name: "Layout Rule".into(),
        value: PropertyValue::Label("Single".into()),
    };
    let entities = vec![
        IfcEntity::ElementPropertySet {
            element: 0,
            set: set(vec![length.clone()]),
        },
        IfcEntity::ElementPropertySet {
            element: 1,
            set: set(vec![length.clone(), rule]),
        },
        IfcEntity::ElementPropertySet {
            element: 2,
            set: PropertySet {
                name: "Other".into(),
                properties: vec![length],
            },
        },
    ];
    assert_eq!(rvt::ifc::count_rebar_sets_without_layout_rule(&entities), 1);
}

#[test]
fn rst_basic_2023_bars_are_revits() {
    let Some((step, left_out)) = export("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    assert_eq!(count(&step, "IFCREINFORCINGBAR"), 3680);
    assert_eq!(count(&step, "IFCREINFORCINGBARTYPE"), 2);
    assert_eq!(count(&step, "IFCSWEPTDISKSOLID"), 3680);
    assert_eq!(left_out, 0);
    // 80 sets of several bars laid by hand and 44 area reinforcements.
    assert_eq!(count(&step, "IFCGROUP"), 124);
    let holds = |text: &str| step.lines().any(|line| line.contains(text));
    let stirrup = "Rebar Bar:Structural Rebar 1 : Shape Stirrup - T1:1372293";
    // The first bar of a set, the group of the set, and the type.
    for text in [
        format!("=IFCREINFORCINGBAR('31MTlAyHT60PqHnpk3Izzm',#5,'{stirrup}: 1',$,"),
        "=IFCGROUP('31MTlAyHT60PqHnpw3Izzm',#5,'Rebar Bar:Structural Rebar 1',$,".to_string(),
        "=IFCREINFORCINGBARTYPE('1pnu8ZRnrDOhmFNA5XVz6B',#5,'Structural Rebar 1',$,".to_string(),
        "=IFCGROUP('1pnu8ZRnrDOhmFNA5XVz6E',#5,'Structural Area Reinforcement:".to_string(),
    ] {
        assert!(holds(&text), "no {text}");
    }
    // Its bent line starts and ends straight, with a radius of 4 mm.
    assert!(holds("IFCARCINDEX((14,15,16)),IFCLINEINDEX((16,17))),.F.)"));
    assert!(holds("=IFCSWEPTDISKSOLID(") && holds(",0.004000,$,$,$);"));
}

/// A file from before Revit 2023 saves no line for its bars, so none is written and all
/// are counted.
#[test]
fn rst_basic_2019_bars_are_left_out() {
    let Some((step, left_out)) = export("2019-rst_basic_sample_project.rvt") else {
        return;
    };
    assert_eq!(count(&step, "IFCREINFORCINGBAR"), 0);
    assert_eq!(left_out, 346);
}

/// Without its bars an export has everything else that it had, and says how many bar
/// elements it left out. The same handle gives them back.
#[test]
fn rst_basic_2023_without_its_bars_is_the_rest() {
    let Some(mut rf) = open("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let reason = "element_record_reinforcement_off";
    let (with, none) = run(&mut rf, false, reason);
    let (without, left_out) = run(&mut rf, true, reason);
    assert_eq!((none, left_out), (0, 346));
    assert_eq!(count(&without, "IFCREINFORCINGBAR"), 0);

    let (with_ids, without_ids) = (rooted(&with), rooted(&without));
    let lost: BTreeSet<&str> = with_ids
        .difference(&without_ids)
        .map(|(entity, _)| *entity)
        .collect();
    let bars = ["IFCGROUP", "IFCREINFORCINGBAR", "IFCREINFORCINGBARTYPE"];
    assert_eq!(lost, BTreeSet::from(bars));
    assert_eq!(without_ids.difference(&with_ids).count(), 0);
    assert_eq!(with_ids.len() - without_ids.len(), 3680 + 2 + 124);

    let (again, none) = run(&mut rf, false, reason);
    assert_eq!((rooted(&again), none), (with_ids, 0));
}

fn export_with_rebar_parameters(file: &str) -> Option<ExportRun> {
    let mut rf = open(file)?;
    let mut options = ExportOptions::default();
    options.revit_property_sets = true;
    Some(run_export(&mut rf, &options).expect("export"))
}

/// The project-defined `RvtRebarParameters` set on every bar, with the names,
/// value types and serialized IFC measure types measured on the official
/// `rst_basic` sample.
#[test]
fn rst_basic_2023_rebar_parameters_are_typed_and_rebar_only() {
    let Some(run) = export_with_rebar_parameters("2023-rstbasicsampleproject.rvt") else {
        return;
    };
    let step = write_step(&run.model);
    let mut presence = BTreeMap::new();
    for name in [
        "Schedule Mark",
        "Layout Rule",
        "Spacing",
        "Bar Length",
        "Number of Bars",
    ] {
        let count = match name {
            "Schedule Mark" => 1368,
            "Spacing" => 3551,
            _ => 3680,
        };
        presence.insert(name, count);
    }
    let mut shapes = BTreeMap::new();
    for caption in ["A", "B", "C"] {
        presence.insert(caption, 3680);
        shapes.insert(caption, 3680);
    }
    for caption in ["D", "E", "F", "G", "H", "J", "K", "O", "R"] {
        presence.insert(caption, 3568);
        shapes.insert(caption, 3568);
    }
    assert_rebar_property_sets(&step, &run, 3680, 3680, &presence, &shapes);
}

/// The local 2023 `rst_advanced` sample (not in the pinned corpus), in the
/// same layout and with every measured shape caption.
#[test]
fn rst_advanced_2023_rebar_parameters_are_typed_and_rebar_only() {
    let Some(run) = export_with_rebar_parameters("2023-rstadvancedsampleproject.rvt") else {
        return;
    };
    let step = write_step(&run.model);
    let mut presence = BTreeMap::new();
    for name in [
        "Schedule Mark",
        "Layout Rule",
        "Spacing",
        "Bar Length",
        "Number of Bars",
    ] {
        presence.insert(name, if name == "Spacing" { 610 } else { 619 });
    }
    let mut shapes = BTreeMap::new();
    for caption in ["A", "B", "C", "D", "E", "F", "G", "H", "J", "K", "O", "R"] {
        presence.insert(caption, 619);
        shapes.insert(caption, 619);
    }
    assert_rebar_property_sets(&step, &run, 619, 619, &presence, &shapes);
}
