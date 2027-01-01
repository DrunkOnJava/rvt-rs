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
use rvt::ifc::export_content::structural_material_property_set;
use rvt::ifc::{ExportOptions, RvtDocExporter, run_export, write_step};
use rvt::walker::InstanceField;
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
    // CI's tier-two runner fetches Autodesk's 2019-2023 projects into
    // RVT_SAMPLE_PROJECTS_DIR under their year-prefixed names. Local corpora
    // are kept as a fallback for developers.
    let candidates = [
        ("RVT_SAMPLE_PROJECTS_DIR", "2023-rmebasicsampleproject.rvt"),
        ("RVT_SAMPLES_DIR", "rme_basic_sample_project.rvt"),
        ("RVT_PROJECT_CORPUS_DIR", "rme_basic_sample_project.rvt"),
    ];
    for (var, wanted) in candidates {
        if let Some(dir) = std::env::var_os(var).map(PathBuf::from) {
            if let Some(path) = search(&dir, 4, wanted) {
                return Some(path);
            }
        }
    }
    None
}

/// A product that belongs to several mapped system domains keeps a written
/// set for every non-electrical domain and gets `Electrical - Circuiting` only
/// when it has no non-electrical domain. On the official RME basic sample the
/// 44 dual-domain products all pair one non-electrical domain with an
/// electrical circuit: they keep their Mechanical or Plumbing set and do not
/// get an `Electrical - Circuiting` copy (rme_basic/full Pset ownership
/// anomaly); the diagnostics report the same counts. The multi-non-electrical
/// branch is exercised by the synthetic systems in
/// [`derived_system_properties_write_each_non_electrical_domain_and_suppress_electrical`].
#[test]
fn rme_basic_derived_system_properties_keep_non_electrical_psets_and_suppress_electrical() {
    let Some(path) = rme_basic_sample() else {
        eprintln!(
            "skipping: the official RME basic sample is not in RVT_SAMPLE_PROJECTS_DIR/RVT_SAMPLES_DIR/RVT_PROJECT_CORPUS_DIR"
        );
        return;
    };
    let mut file = RevitFile::open(&path).expect("RME basic model");
    let run = run_export(
        &mut file,
        &ExportOptions::default().with_revit_property_sets(true),
    )
    .expect("RME basic export");
    let model = &run.model;
    let system_stats = run
        .diagnostics
        .revit_property_sets_systems
        .as_ref()
        .expect("system property-set diagnostics");
    assert_eq!(system_stats.error, None, "system property read failed");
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
    type SystemProperties = Vec<(String, String)>;
    type SystemSets<'a> = BTreeMap<&'a str, BTreeMap<&'a str, SystemProperties>>;
    let mut psets: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut system_sets: SystemSets<'_> = BTreeMap::new();
    let mut electrical_names = 0usize;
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
        if set.name == "Electrical - Circuiting" {
            let name = set
                .properties
                .iter()
                .find(|property| property.name == "System Name")
                .expect("electrical set has System Name");
            assert!(
                matches!(
                    &name.value,
                    rvt::ifc::entities::PropertyValue::Text(value) if !value.is_empty()
                ),
                "electrical-only set has no circuit number: {name:?}"
            );
            electrical_names += 1;
        }
        if let Some(tag) = tags_by_index.get(element) {
            psets.entry(tag).or_default().insert(set.name.as_str());
            let properties: SystemProperties = set
                .properties
                .iter()
                .filter(|property| system_names.contains(&property.name.as_str()))
                .map(|property| {
                    (
                        property.name.clone(),
                        match &property.value {
                            rvt::ifc::entities::PropertyValue::Text(value) => value.clone(),
                            other => panic!("system property must be text: {other:?}"),
                        },
                    )
                })
                .collect();
            system_sets
                .entry(tag)
                .or_default()
                .insert(set.name.as_str(), properties);
        }
    }
    let electrical = "Electrical - Circuiting";
    let mut multi_non_electrical = 0usize;
    let mut multi_domain = 0usize;
    let mut mechanical = 0usize;
    let mut plumbing = 0usize;
    let mut fire = 0usize;
    let mut electrical_only = 0usize;
    for (&tag, sets) in &psets {
        if sets.len() > 1 {
            multi_domain += 1;
            assert!(
                !sets.contains(electrical),
                "product {tag} has Electrical - Circuiting alongside a non-electrical set: {sets:?}"
            );
            multi_non_electrical += 1;
        }
        if sets.len() == 1 && sets.contains(electrical) {
            electrical_only += 1;
        }
        if sets.contains("Mechanical") {
            mechanical += 1;
        }
        if sets.contains("Plumbing") {
            plumbing += 1;
        }
        if sets.contains("Fire Protection") {
            fire += 1;
        }
    }
    assert_eq!(
        multi_non_electrical, 0,
        "the RME basic sample must not have products in two non-electrical domains"
    );
    assert_eq!(
        multi_domain, 0,
        "all RME basic multi-domain products are electrical plus one non-electrical domain, so they must have one written set"
    );
    assert_eq!(mechanical, 2246, "Mechanical products");
    assert_eq!(plumbing, 175, "Plumbing products");
    assert_eq!(fire, 29, "Fire Protection products");
    assert_eq!(electrical_only, 896, "Electrical-only products");
    assert_eq!(
        electrical_names, electrical_only,
        "each Electrical - Circuiting set must carry its circuit number"
    );
    assert_eq!(
        psets
            .get("422922")
            .map(|sets| sets.iter().copied().collect::<Vec<_>>()),
        Some(vec!["Mechanical"]),
        "the official RME basic dual-domain product 422922 must keep Mechanical and suppress Electrical - Circuiting"
    );
    assert_eq!(
        system_stats.systems, 238,
        "expected native MEP system count"
    );
    assert_eq!(
        system_stats.products_with_multiple_domain_systems, 44,
        "diagnostic multi-domain product count"
    );
    assert_eq!(
        system_stats.suppressed_products_by_set,
        BTreeMap::from([(electrical.to_string(), 44)]),
        "only the suppressed electrical set is counted"
    );
    assert_eq!(
        system_stats.products_by_set,
        BTreeMap::from([
            (electrical.to_string(), 896),
            ("Fire Protection".to_string(), 29),
            ("Mechanical".to_string(), 2246),
            ("Plumbing".to_string(), 175),
        ]),
        "products_by_set counts the products with derived candidate properties in each written set"
    );
    assert_eq!(
        system_stats.systems_by_set,
        BTreeMap::from([
            (electrical.to_string(), 187),
            ("Fire Protection".to_string(), 1),
            ("Mechanical".to_string(), 47),
            ("Plumbing".to_string(), 3),
        ]),
        "systems_by_set counts mapped systems by written domain"
    );
    assert_eq!(
        system_stats.properties_by_set,
        BTreeMap::from([
            (electrical.to_string(), 896),
            ("Fire Protection".to_string(), 87),
            ("Mechanical".to_string(), 6738),
            ("Plumbing".to_string(), 525),
        ]),
        "properties_by_set counts derived properties actually added"
    );
    assert!(
        psets.len() < tags_by_index.len(),
        "products without a mapped system must not receive a derived system set"
    );
    assert_eq!(
        system_stats.products_by_set.values().sum::<usize>(),
        psets.len(),
        "every written derived set must belong to a member product"
    );

    // A product that is a member of several systems in one domain keeps that
    // domain's set, ordered by ascending native system id; the first system
    // supplies its available fields and a later one only fills a missing
    // name. Product 386031 is in Mechanical systems 387403 (Supply Air),
    // 713001 (Return Air), 726643 (Hydronic Return) and 730260 (Hydronic
    // Supply), plus an electrical circuit that must stay suppressed.
    assert_eq!(
        system_sets.get("386031"),
        Some(&BTreeMap::from([(
            "Mechanical",
            vec![
                (
                    "System Classification".to_string(),
                    "Supply Air".to_string()
                ),
                (
                    "System Name".to_string(),
                    "Mechanical Supply Air 1".to_string()
                ),
                ("System Type".to_string(), "Supply Air".to_string()),
            ],
        )])),
        "product 386031 must keep Mechanical and use ascending system-id precedence"
    );

    // Product 591320 is in two Plumbing systems (590306 Domestic Hot Water,
    // 591892 Domestic Cold Water) and an electrical circuit 693139; its
    // Plumbing set follows the lower system id and its circuit set is
    // suppressed.
    assert_eq!(
        system_sets.get("591320"),
        Some(&BTreeMap::from([(
            "Plumbing",
            vec![
                (
                    "System Classification".to_string(),
                    "Domestic Hot Water".to_string()
                ),
                (
                    "System Name".to_string(),
                    "Domestic Hot Water 1".to_string()
                ),
                (
                    "System Type".to_string(),
                    "Domestic Hot Water 1".to_string()
                ),
            ],
        )])),
        "product 591320 must keep Plumbing and suppress its circuit set"
    );

    // Product 471596 has only electrical circuits; among its circuits the
    // lowest native system id 471829 supplies the circuit number "1".
    assert_eq!(
        system_sets.get("471596"),
        Some(&BTreeMap::from([(
            "Electrical - Circuiting",
            vec![("System Name".to_string(), "1".to_string())],
        )])),
        "electrical-only product 471596 must keep its circuit set in system-id order"
    );
}

/// Synthetic MEP systems exercise the branch the official samples do not:
/// a product in at least two non-electrical mapped domains keeps an
/// independent property set per domain, with ascending system-id precedence
/// within a domain, no `Electrical - Circuiting` set, and diagnostics that
/// count a classification only when that system contributed a property.
#[test]
fn derived_system_properties_write_each_non_electrical_domain_and_suppress_electrical() {
    use rvt::ifc::revit_property_sets::derive_system_property_sets_for_systems;
    use rvt::research::native_connectors::{MepSystem, MepSystemDomain};

    fn system(
        domain: MepSystemDomain,
        name: Option<&str>,
        type_name: Option<&str>,
        abbreviation: Option<&str>,
        classification: Option<i64>,
        members: &[u64],
    ) -> MepSystem {
        MepSystem {
            domain,
            name: name.map(str::to_string),
            type_name: type_name.map(str::to_string),
            abbreviation: abbreviation.map(str::to_string),
            classification,
            predefined_type: None,
            members: members.iter().copied().collect(),
            ports: BTreeSet::new(),
        }
    }

    let mut systems = BTreeMap::new();
    // Product 100: one full Mechanical system, a second Mechanical system that
    // supplies nothing new, a Plumbing system, a Fire Protection system and
    // an electrical circuit whose set must be suppressed.
    systems.insert(
        10,
        system(
            MepSystemDomain::Mechanical,
            Some("Mechanical Supply Air 1"),
            Some("Supply Air"),
            Some("SA"),
            Some(1),
            &[100],
        ),
    );
    systems.insert(
        11,
        system(
            MepSystemDomain::Mechanical,
            Some("Mechanical Return Air 1"),
            Some("Return Air"),
            Some("RA"),
            Some(2),
            &[100],
        ),
    );
    systems.insert(
        20,
        system(
            MepSystemDomain::Plumbing,
            Some("Domestic Cold Water 1"),
            Some("Domestic Cold Water 1"),
            Some("DCW"),
            Some(20),
            &[100],
        ),
    );
    systems.insert(
        30,
        system(
            MepSystemDomain::FireProtection,
            Some("Wet Fire 1"),
            Some("Wet Fire Protection 1"),
            Some("WF"),
            Some(23),
            &[100],
        ),
    );
    systems.insert(
        40,
        system(
            MepSystemDomain::ElectricalCircuit,
            Some("7"),
            None,
            None,
            None,
            &[100],
        ),
    );
    // Product 200: two Mechanical systems of different classifications; the
    // lower id supplies Classification/Type/Abbreviation, the higher id fills
    // only the missing Name. It also belongs to Plumbing and an electrical
    // circuit.
    systems.insert(
        50,
        system(
            MepSystemDomain::Mechanical,
            None,
            Some("Exhaust Air"),
            Some("EA"),
            Some(3),
            &[200],
        ),
    );
    systems.insert(
        60,
        system(
            MepSystemDomain::Mechanical,
            Some("Hydronic Supply 1"),
            Some("Hydronic Supply"),
            None,
            Some(7),
            &[200],
        ),
    );
    systems.insert(
        70,
        system(
            MepSystemDomain::Plumbing,
            Some("Sanitary 1"),
            Some("Sanitary 1"),
            None,
            Some(16),
            &[200],
        ),
    );
    systems.insert(
        90,
        system(
            MepSystemDomain::ElectricalCircuit,
            Some("8"),
            None,
            None,
            None,
            &[200],
        ),
    );
    // Product 300: electrical only, so its circuit number is written.
    systems.insert(
        95,
        system(
            MepSystemDomain::ElectricalCircuit,
            Some("3"),
            None,
            None,
            None,
            &[300],
        ),
    );

    let (sets, stats) = derive_system_property_sets_for_systems(&systems);
    let text = |member: u64, set: &str| -> Vec<(&str, &str)> {
        sets[&member][set]
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect()
    };

    assert_eq!(
        sets[&100].keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["Fire Protection", "Mechanical", "Plumbing"],
        "product 100 gets one independent set per non-electrical domain"
    );
    assert_eq!(
        text(100, "Mechanical"),
        vec![
            ("System Classification", "Supply Air"),
            ("System Name", "Mechanical Supply Air 1"),
            ("System Type", "Supply Air"),
            ("System Abbreviation", "SA"),
        ],
        "Mechanical uses the lowest system id and keeps its property order"
    );
    assert_eq!(
        text(100, "Plumbing"),
        vec![
            ("System Classification", "Domestic Cold Water"),
            ("System Name", "Domestic Cold Water 1"),
            ("System Type", "Domestic Cold Water 1"),
            ("System Abbreviation", "DCW"),
        ]
    );
    assert_eq!(
        text(100, "Fire Protection"),
        vec![
            ("System Classification", "Wet Fire Protection"),
            ("System Name", "Wet Fire 1"),
            ("System Type", "Wet Fire Protection 1"),
            ("System Abbreviation", "WF"),
        ]
    );
    assert!(
        !sets[&100].contains_key("Electrical - Circuiting"),
        "circuit 40 is suppressed for product 100"
    );

    assert_eq!(
        sets[&200].keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["Mechanical", "Plumbing"]
    );
    assert_eq!(
        text(200, "Mechanical"),
        vec![
            ("System Classification", "Exhaust Air"),
            ("System Type", "Exhaust Air"),
            ("System Abbreviation", "EA"),
            ("System Name", "Hydronic Supply 1"),
        ],
        "a later system fills only the property name still missing, after the first system's order"
    );
    assert_eq!(
        text(200, "Plumbing"),
        vec![
            ("System Classification", "Sanitary"),
            ("System Name", "Sanitary 1"),
            ("System Type", "Sanitary 1"),
        ]
    );
    assert!(
        !sets[&200].contains_key("Electrical - Circuiting"),
        "circuit 90 is suppressed for product 200"
    );

    assert_eq!(
        sets[&300].keys().map(String::as_str).collect::<Vec<_>>(),
        vec!["Electrical - Circuiting"]
    );
    assert_eq!(
        text(300, "Electrical - Circuiting"),
        vec![("System Name", "3")],
        "Electrical - Circuiting carries only the circuit number"
    );
    assert_eq!(sets.len(), 3, "products 100, 200 and 300");

    assert_eq!(stats.systems, 10);
    assert_eq!(
        stats.systems_by_set,
        BTreeMap::from([
            ("Electrical - Circuiting".to_string(), 3),
            ("Fire Protection".to_string(), 1),
            ("Mechanical".to_string(), 4),
            ("Plumbing".to_string(), 2),
        ])
    );
    assert_eq!(
        stats.systems_by_classification,
        BTreeMap::from([
            ("1".to_string(), 1),
            ("2".to_string(), 1),
            ("3".to_string(), 1),
            ("7".to_string(), 1),
            ("16".to_string(), 1),
            ("20".to_string(), 1),
            ("23".to_string(), 1),
        ])
    );
    assert_eq!(
        stats.products_by_set,
        BTreeMap::from([
            ("Electrical - Circuiting".to_string(), 1),
            ("Fire Protection".to_string(), 1),
            ("Mechanical".to_string(), 2),
            ("Plumbing".to_string(), 2),
        ])
    );
    assert_eq!(
        stats.products_by_set_classification,
        BTreeMap::from([
            (
                "Electrical - Circuiting".to_string(),
                BTreeMap::from([("none".to_string(), 1)])
            ),
            (
                "Fire Protection".to_string(),
                BTreeMap::from([("23".to_string(), 1)])
            ),
            (
                "Mechanical".to_string(),
                BTreeMap::from([
                    ("1".to_string(), 1),
                    ("3".to_string(), 1),
                    ("7".to_string(), 1),
                ])
            ),
            (
                "Plumbing".to_string(),
                BTreeMap::from([("16".to_string(), 1), ("20".to_string(), 1)])
            ),
        ]),
        "Mechanical does not count product 100 under Return Air (2) because system 11 contributed no property"
    );
    assert_eq!(stats.products_with_multiple_domain_systems, 2);
    assert_eq!(
        stats.suppressed_products_by_set,
        BTreeMap::from([("Electrical - Circuiting".to_string(), 2)])
    );
    assert_eq!(stats.abbreviations_present, 5);
    assert_eq!(stats.abbreviations_absent, 2);
    assert_eq!(stats.type_records_missing, 0);
    assert_eq!(stats.systems_unmapped, 0);
    assert_eq!(stats.classification_unknown_systems, 0);
    assert_eq!(
        stats.properties_by_set,
        BTreeMap::new(),
        "merge-dependent diagnostics stay zero in the pure derivation helper"
    );
    assert_eq!(stats.derived_only_elements, 0);
}

fn type_material_fields(values: &[&str]) -> Vec<(String, InstanceField)> {
    values
        .iter()
        .map(|value| {
            (
                "m_type_material".to_string(),
                InstanceField::String((*value).to_string()),
            )
        })
        .collect()
}

#[test]
fn structural_material_is_written_only_for_one_named_material() {
    let set = structural_material_property_set(&type_material_fields(&[
        "Concrete - Cast-in-Place Concrete",
    ]))
    .expect("single material");
    assert_eq!(set.name, "RvtElementParameters");
    assert_eq!(set.properties.len(), 1);
    assert_eq!(set.properties[0].name, "Structural Material");
    assert!(matches!(
        set.properties[0].value,
        rvt::ifc::entities::PropertyValue::Label(ref value)
            if value == "Concrete - Cast-in-Place Concrete"
    ));

    for omitted in [
        Vec::new(),
        type_material_fields(&[""]),
        type_material_fields(&["<Unnamed>"]),
        type_material_fields(&["Concrete", "Metal - Steel - 345 MPa"]),
        type_material_fields(&["Concrete", "Concrete"]),
    ] {
        assert!(
            structural_material_property_set(&omitted).is_none(),
            "unexpected set for {omitted:?}"
        );
    }
}
