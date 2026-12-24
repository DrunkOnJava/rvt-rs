//! RE-283 on a second project: a wall's `IsExternal` and `LoadBearing` are Revit's, from its
//! type's Function and from the parameters named for them (#1982).
//!
//! In the first of the two files that Revit 2019 saved in `corpus/original-walls-2019` no
//! parameter is bound to the walls, and there's a wall for each of the six Functions. In the
//! second three Yes/No parameters are, and each wall has only one of them set.

use crate::is_external::{entities, list, split_args};
use rvt::RevitFile;
use rvt::ifc::{ExportOptions, run_export, write_step};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The wall whose `Pset_WallCommon.IsExternal` is set to Yes, the one name of the three that
/// Revit 2019's exporter passes over. Revit 2024's export of the same file has it external.
const SET_BY_ITS_LONG_NAME: &str = "2471";

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-walls-2019")
}

/// What `Pset_WallCommon` has for `IsExternal` and `LoadBearing` on each wall, by its Tag.
fn common(step: &str) -> BTreeMap<String, [Option<bool>; 2]> {
    let ents = entities(step);
    let text = |raw: Option<&String>| raw.map(|raw| raw.trim().trim_matches('\'').to_string());
    let get = |id: &u64| {
        ents.get(id)
            .map(|(name, args)| (name.as_str(), split_args(args)))
    };
    let mut out = BTreeMap::new();
    for (name, args) in ents.values() {
        if name != "IFCRELDEFINESBYPROPERTIES" {
            continue;
        }
        let rel = split_args(args);
        let set = rel.get(5).and_then(|set| get(list(set).first()?));
        let Some(("IFCPROPERTYSET", set)) = set else {
            continue;
        };
        if text(set.get(2)).as_deref() != Some("Pset_WallCommon") {
            continue;
        }
        let mut values = [None; 2];
        for property in set.get(4).map(|ids| list(ids)).unwrap_or_default() {
            let Some((_, property)) = get(&property) else {
                continue;
            };
            let at = match text(property.first()).as_deref() {
                Some("IsExternal") => 0,
                Some("LoadBearing") => 1,
                _ => continue,
            };
            values[at] = property.get(2).map(|value| value.contains(".T."));
        }
        for wall in rel.get(4).map(|ids| list(ids)).unwrap_or_default() {
            if let Some(("IFCWALL" | "IFCWALLSTANDARDCASE", wall)) = get(&wall) {
                out.insert(text(wall.get(7)).unwrap_or_default(), values);
            }
        }
    }
    out
}

/// The walls of rvt-rs's export of a project here, and of Revit 2019's.
fn both(project: &str) -> [BTreeMap<String, [Option<bool>; 2]>; 2] {
    let mut rf = RevitFile::open(folder().join(format!("{project}.rvt"))).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    let revit = std::fs::read_to_string(folder().join(format!("{project}.ifc"))).expect("read");
    [common(&write_step(&model)), common(&revit)]
}

#[test]
fn a_walls_function_decides_where_no_parameter_is_named_for_the_property() {
    let [ours, revit] = both("walls-2019-function");
    assert_eq!(revit.len(), 6);
    assert_eq!(ours, revit);
}

#[test]
fn a_parameter_named_for_the_property_goes_before_the_function() {
    let [ours, mut revit] = both("walls-2019-parameters");
    assert_eq!(revit.len(), 6);
    let long_name = revit.get_mut(SET_BY_ITS_LONG_NAME).expect("the wall");
    assert_eq!(*long_name, [Some(false); 2]);
    *long_name = [Some(true), Some(false)];
    assert_eq!(ours, revit);
}

/// RE-597: the kind of a basic wall's type is `STANDARD` where nothing sets another, and the
/// wall's own stays `NOTDEFINED`. Revit 2024's exports of both projects have it so on every wall.
/// Revit 2019's beside them, from the first exporter of that release, still have `NOTDEFINED` on
/// the types.
#[test]
fn a_basic_walls_type_is_standard() {
    for project in ["walls-2019-function", "walls-2019-parameters"] {
        let mut rf = RevitFile::open(folder().join(format!("{project}.rvt"))).expect("open");
        let model = run_export(&mut rf, &ExportOptions::default())
            .expect("export")
            .model;
        let step = write_step(&model);
        let kinds = |entity: &str| -> Vec<&str> {
            step.lines()
                .filter_map(|line| line.split_once('=')?.1.strip_prefix(entity))
                .filter_map(|args| args.rsplit(',').next())
                .collect()
        };
        assert_eq!(kinds("IFCWALLTYPE("), [".STANDARD.);"; 6], "{project}");
        assert_eq!(kinds("IFCWALL("), [".NOTDEFINED.);"; 6], "{project}");
    }
}
