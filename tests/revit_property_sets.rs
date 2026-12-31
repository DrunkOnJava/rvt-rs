//! RE-210 (#35): `rvt-ifc --revit-property-sets` writes an element's named
//! parameters in one set per parameter group, as Revit's exporter does with
//! "Export Revit property sets", with the values Revit writes.
//!
//! The BIM4LCA as-built office's doors and windows hold a Yes/No parameter
//! `FireExit` in the group Identity Data. Revit's export (common sets only)
//! writes the same parameter as `Pset_DoorCommon.FireExit` and
//! `Pset_WindowCommon.FireExit`; rvt-rs's export with the option writes it
//! in the element's set `Identity Data`, as a Boolean, and on every door and
//! window Revit writes it for (266 and 232) the two are equal.
//!
//! The RE1 MEP models hold air flow, pressure, power, voltage and current
//! parameters, which Revit writes as those measures in SI units. rvt-rs's export with
//! the option writes them so, and declares each one's unit; every voltage
//! is a nominal one.
//!
//! Runs against `RVT_NORDIC_LCA_DIR` and `RVT_PROJECT_CORPUS_DIR`; skips what
//! is absent.

use crate::element_parameters::{Written, nordic_dir, revit_values};
use crate::is_external::{entities, list, split_args};
use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{RvtDocExporter, write_step};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[test]
fn nordic_office_fire_exit_is_revits_in_identity_data() {
    let Some(dir) = nordic_dir() else {
        return;
    };
    let rvt = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    let ifc = dir.join("ARK_NordicLCA_Office_Concrete_As-Built_Revit.ifc");
    if !rvt.exists() || !ifc.exists() {
        eprintln!("skipping: the as-built office or its export is absent");
        return;
    }
    let mut file = RevitFile::open(&rvt).expect("model");
    let mut model = RvtDocExporter
        .export_with_diagnostics(&mut file)
        .expect("export")
        .model;
    let report =
        rvt::ifc::revit_property_sets::attach(&mut file, &mut model).expect("property sets");
    assert!(report.properties > 0, "no property written: {report:?}");
    let ours = revit_values(&write_step(&model));
    let revit = revit_values(&std::fs::read_to_string(&ifc).expect("Revit export"));

    let (mut paired, mut differ) = (0, Vec::new());
    for (tag, theirs) in &revit {
        let Some(written) = ["Pset_DoorCommon", "Pset_WindowCommon"]
            .iter()
            .find_map(|set| theirs.get(&format!("{set}.FireExit")))
        else {
            continue;
        };
        paired += 1;
        let mine = ours.get(tag).and_then(|v| v.get("Identity Data.FireExit"));
        if !matches!(mine, Some(Written::Boolean(_))) || mine != Some(written) {
            differ.push(format!("{tag}: ours {mine:?}, Revit's {written:?}"));
        }
    }
    assert!(
        differ.is_empty(),
        "{} of {paired} doors and windows differ: {:?}",
        differ.len(),
        &differ[..differ.len().min(10)]
    );
    assert!(paired >= 490, "only {paired} doors and windows paired");
}

#[test]
fn re1_mep_flows_pressures_powers_and_voltages_are_in_si_units() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    // Each measure and the unit its values are in.
    let measures = [
        ("IFCVOLUMETRICFLOWRATEMEASURE", "VOLUMETRICFLOWRATEUNIT"),
        ("IFCPRESSUREMEASURE", "PRESSUREUNIT"),
        ("IFCPOWERMEASURE", "POWERUNIT"),
        ("IFCELECTRICVOLTAGEMEASURE", "ELECTRICVOLTAGEUNIT"),
        ("IFCELECTRICCURRENTMEASURE", "ELECTRICCURRENTUNIT"),
    ];
    let mut written = 0;
    for model in ["RE1-Electrical", "RE1-Mechanical", "RE1-Plumbing"] {
        let rvt = dir.join(format!("{model}.rvt"));
        if !rvt.exists() {
            eprintln!("skipping {model}: absent");
            continue;
        }
        let mut file = RevitFile::open(&rvt).expect("model");
        let mut model_ifc = RvtDocExporter
            .export_with_diagnostics(&mut file)
            .expect("export")
            .model;
        rvt::ifc::revit_property_sets::attach(&mut file, &mut model_ifc).expect("property sets");
        let step = write_step(&model_ifc);
        let ents = entities(&step);
        // The unit type of each unit the IfcUnitAssignment lists: the second
        // field of an IfcSIUnit and of an IfcDerivedUnit.
        let declared: Vec<String> = ents
            .values()
            .filter(|(entity, _)| entity == "IFCUNITASSIGNMENT")
            .flat_map(|(_, args)| list(&split_args(args)[0]))
            .filter_map(|unit| ents.get(&unit))
            .filter_map(|(_, args)| Some(split_args(args).get(1)?.trim_matches('.').to_string()))
            .collect();
        // Count how many property sets reference each property entity, since shared
        // properties are written once and referenced by every set that holds them.
        let mut refs: std::collections::HashMap<u64, usize> = std::collections::HashMap::new();
        for (entity, args) in ents.values() {
            if entity == "IFCPROPERTYSET" {
                if let Some(held) = split_args(args).get(4) {
                    for id in list(held) {
                        *refs.entry(id).or_insert(0) += 1;
                    }
                }
            }
        }
        for (measure, unit) in measures {
            let needle = format!("{measure}(");
            let mut values: Vec<f64> = Vec::new();
            let mut count = 0usize;
            for (id, (entity, args)) in &ents {
                if entity != "IFCPROPERTYSINGLEVALUE" {
                    continue;
                }
                let Some((_, rest)) = args.split_once(&needle) else {
                    continue;
                };
                let Some(value) = rest.split(')').next().and_then(|s| s.parse::<f64>().ok()) else {
                    continue;
                };
                values.push(value);
                count += refs.get(id).copied().unwrap_or(0);
            }
            if values.is_empty() {
                continue;
            }
            written += count;
            assert!(
                declared.iter().any(|declared| declared == unit),
                "{model}: {count} values of {measure}, no {unit} declared",
            );
            if measure == "IFCELECTRICVOLTAGEMEASURE" {
                let odd: Vec<&f64> = values
                    .iter()
                    .filter(|v| ![120.0, 208.0, 240.0, 277.0, 480.0].contains(*v))
                    .collect();
                assert!(odd.is_empty(), "{model}: voltages not nominal: {odd:?}");
            }
        }
    }
    if dir.join("RE1-Electrical.rvt").exists() {
        assert!(written >= 56, "only {written} values of the five measures");
    }
}

/// Find the official Revit 2023 RME sample when a corpus directory contains
/// it (the file is not redistributed in this repository).
fn rme_basic_sample() -> Option<PathBuf> {
    fn search(dir: &std::path::Path, depth: usize, wanted: &str) -> Option<PathBuf> {
        let direct = dir.join(wanted);
        if direct.exists() {
            return Some(direct);
        }
        if depth == 0 {
            return None;
        }
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = search(&path, depth - 1, wanted) {
                    return Some(found);
                }
            }
        }
        None
    }
    let wanted = "rme_basic_sample_project.rvt";
    for var in ["RVT_SAMPLES_DIR", "RVT_PROJECT_CORPUS_DIR"] {
        if let Some(dir) = std::env::var_os(var).map(PathBuf::from) {
            if let Some(path) = search(&dir, 4, wanted) {
                return Some(path);
            }
        }
    }
    None
}

/// A product that is both mechanical/plumbing/fire equipment and on an
/// electrical circuit receives derived system properties in one domain set
/// only: on the official RME basic sample the 44 dual-domain equipment
/// products keep Mechanical or Plumbing and do not also get an
/// `Electrical - Circuiting` copy (rme_basic/full Pset ownership anomaly).
#[test]
fn rme_basic_derived_system_properties_have_one_domain_pset_each() {
    let Some(path) = rme_basic_sample() else {
        eprintln!(
            "skipping: the official RME basic sample is not in RVT_SAMPLES_DIR/RVT_PROJECT_CORPUS_DIR"
        );
        return;
    };
    let mut file = RevitFile::open(&path).expect("RME basic model");
    let mut model = RvtDocExporter
        .export_with_diagnostics(&mut file)
        .expect("export")
        .model;
    rvt::ifc::revit_property_sets::attach(&mut file, &mut model).expect("property sets");
    let domains = [
        "Mechanical",
        "Plumbing",
        "Fire Protection",
        "Electrical - Circuiting",
    ];
    let system_names = [
        "System Classification",
        "System Name",
        "System Type",
        "System Abbreviation",
    ];
    let tags_by_index: BTreeMap<usize, &str> = model
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| match entity {
            IfcEntity::BuildingElement {
                type_guid: Some(tag),
                ..
            } => Some((index, tag.as_str())),
            _ => None,
        })
        .collect();
    let mut psets: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if !domains.contains(&set.name.as_str())
            || !set
                .properties
                .iter()
                .any(|property| system_names.contains(&property.name.as_str()))
        {
            continue;
        }
        if let Some(tag) = tags_by_index.get(element) {
            psets.entry(tag).or_default().insert(set.name.as_str());
        }
    }
    let mut multiple = Vec::new();
    let mut mechanical = 0usize;
    let mut plumbing = 0usize;
    let mut electrical = 0usize;
    for (&tag, sets) in &psets {
        if sets.len() > 1 {
            multiple.push(format!("{tag}: {sets:?}"));
        }
        if sets.contains("Mechanical") {
            mechanical += 1;
        }
        if sets.contains("Plumbing") {
            plumbing += 1;
        }
        if sets.contains("Electrical - Circuiting") {
            electrical += 1;
        }
    }
    assert!(
        multiple.is_empty(),
        "{} products carry system attributes in more than one domain set: {:?}",
        multiple.len(),
        &multiple[..multiple.len().min(10)]
    );
    assert_eq!(
        psets
            .get("422922")
            .map(|sets| sets.iter().copied().collect::<Vec<_>>()),
        Some(vec!["Mechanical"]),
        "the official RME basic dual-domain product 422922 must keep only Mechanical"
    );
    assert!(
        mechanical > 2000 && plumbing > 100 && electrical > 500,
        "unexpected RME basic domain counts: mechanical {mechanical}, plumbing {plumbing}, electrical {electrical}"
    );
}
