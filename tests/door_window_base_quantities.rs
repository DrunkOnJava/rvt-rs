//! RE-612: the `Width`, `Height` and `Area` of the doors and windows of a Revit 2020 file, held to
//! Revit 2020's own export of it. `corpus/original-door-window-2020`, by WallanceLee, has two doors
//! and two windows, each of another size.

use std::collections::BTreeMap;
use std::path::Path;

use rvt::RevitFile;
use rvt::ifc::{RvtDocExporter, write_step};

/// The class and the attributes of an entity.
type Entity<'a> = (&'a str, Vec<&'a str>);

/// The entity on a line of a STEP file, by its number.
fn entity(line: &str) -> Option<(&str, Entity<'_>)> {
    let (id, body) = line.strip_prefix('#')?.split_once('=')?;
    let (class, rest) = body.trim_start().split_once('(')?;
    let inner = rest.trim_end().strip_suffix(");")?;
    let mut attributes = Vec::new();
    let (mut depth, mut quoted, mut from) = (0_i32, false, 0);
    for (at, c) in inner.char_indices() {
        match c {
            '\'' => quoted = !quoted,
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                attributes.push(inner[from..at].trim());
                from = at + 1;
            }
            _ => {}
        }
    }
    attributes.push(inner[from..].trim());
    Some((id.trim(), (class.trim(), attributes)))
}

/// The numbers in a list of references, `(#1,#2)`.
fn references(list: &str) -> impl Iterator<Item = &str> {
    list.trim_matches(['(', ')'])
        .split(',')
        .map(|one| one.trim().trim_start_matches('#'))
}

/// The base quantities of the doors and windows by their `Tag`, for a file whose unit of length is
/// `metre` metres.
fn sizes(step: &str, metre: f64) -> BTreeMap<String, BTreeMap<String, f64>> {
    let entities: BTreeMap<&str, Entity<'_>> = step.lines().filter_map(entity).collect();
    let mut found: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    for (class, relation) in entities.values() {
        if *class != "IFCRELDEFINESBYPROPERTIES" {
            continue;
        }
        let Some((_, set)) = references(relation[5]).find_map(|id| entities.get(id)) else {
            continue;
        };
        if !matches!(
            set[2],
            "'Qto_DoorBaseQuantities'" | "'Qto_WindowBaseQuantities'"
        ) {
            continue;
        }
        for (_, element) in references(relation[4]).filter_map(|id| entities.get(id)) {
            let tag = element[7].trim_matches('\'');
            let of_one = found.entry(tag.into()).or_default();
            for (kind, quantity) in references(set[5]).filter_map(|id| entities.get(id)) {
                let value: f64 = quantity[3].parse().expect("a number");
                let unit = if *kind == "IFCQUANTITYLENGTH" {
                    metre
                } else {
                    1.0
                };
                of_one.insert(quantity[0].trim_matches('\'').into(), value * unit);
            }
        }
    }
    found
}

#[test]
fn doors_and_windows_of_a_2020_file_have_revits_sizes_and_areas() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-door-window-2020");
    let revit = std::fs::read_to_string(folder.join("re612-door-window.ifc"))
        .expect("Revit 2020's own export");
    let mut rf = RevitFile::open(folder.join("re612-door-window.rvt")).expect("the project");
    let result = RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .expect("export");
    let (ours, revit) = (sizes(&write_step(&result.model), 1.0), sizes(&revit, 0.001));
    assert_eq!(
        revit.keys().collect::<Vec<_>>(),
        ["3540", "4503", "5417", "6322"]
    );
    assert_eq!(
        ours.keys().collect::<Vec<_>>(),
        revit.keys().collect::<Vec<_>>()
    );
    for (tag, revit) in &revit {
        for what in ["Width", "Height", "Area"] {
            let (ours, revit) = (ours[tag][what], revit[what]);
            assert!(
                (ours - revit).abs() <= 1e-6,
                "{what} of {tag}: {ours}, Revit's {revit}"
            );
        }
    }
}
