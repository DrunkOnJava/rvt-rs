//! B66: curtain wall mullions and panels take Revit's materials.
//!
//! Revit's IFC export associates each curtain wall mullion (`IfcMember`) and
//! panel (`IfcPlate`) with the material its type names: on RE1 Architecture
//! "Aluminum 2" on the 10 mullions and "Glass" on the 2 panels. rvt-rs must
//! give every one of them exactly Revit's set of material names.
//!
//! A material set is read the way `tests/element_materials.rs` reads it: the
//! names of every `IfcMaterial` reachable from the `IfcRelAssociatesMaterial`
//! that relates the element.
//!
//! Runs against `RVT_PROJECT_CORPUS_DIR` (`RE1-Architecture.rvt` and Revit's
//! `RE1-Architecture.ifc`). Skips what is absent.

use rvt::RevitFile;
use rvt::ifc::{RvtDocExporter, write_step};
use rvt::research::native_mullion_hosts::mullion_hosts;
use rvt::research::partition_schema_mvp::recover_partition_schema_mvp;
use rvt::walker::{InstanceField, WalkerLimits};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// `#id` -> (entity name, raw argument text) for every entity line.
fn entities(step: &str) -> BTreeMap<u64, (String, String)> {
    let mut out = BTreeMap::new();
    for line in step.lines() {
        let Some(rest) = line.strip_prefix('#') else {
            continue;
        };
        let Some((id, body)) = rest.split_once('=') else {
            continue;
        };
        let Some((entity, args)) = body.split_once('(') else {
            continue;
        };
        let Ok(id) = id.trim().parse() else {
            continue;
        };
        out.insert(id, (entity.trim().to_string(), args.to_string()));
    }
    out
}

/// The `#n` references in a piece of argument text.
fn refs(args: &str) -> Vec<u64> {
    args.split('#')
        .skip(1)
        .filter_map(|s| {
            let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// The first quoted string of an argument list, with `''` unescaped.
fn first_string(args: &str) -> Option<String> {
    let start = args.find('\'')? + 1;
    let mut out = String::new();
    let mut chars = args[start..].chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                out.push('\'');
                chars.next();
            } else {
                return Some(out);
            }
        } else {
            out.push(c);
        }
    }
    None
}

/// Names of every `IfcMaterial` reachable from `id` through material
/// definitions.
fn material_names(ents: &BTreeMap<u64, (String, String)>, id: u64, out: &mut BTreeSet<String>) {
    let Some((entity, args)) = ents.get(&id) else {
        return;
    };
    match entity.as_str() {
        "IFCMATERIAL" => {
            if let Some(name) = first_string(args) {
                out.insert(name);
            }
        }
        "IFCMATERIALLIST"
        | "IFCMATERIALCONSTITUENTSET"
        | "IFCMATERIALCONSTITUENT"
        | "IFCMATERIALLAYERSET"
        | "IFCMATERIALLAYERSETUSAGE"
        | "IFCMATERIALLAYER"
        | "IFCMATERIALPROFILESET"
        | "IFCMATERIALPROFILE"
        | "IFCMATERIALPROFILESETUSAGE" => {
            for r in refs(args) {
                material_names(ents, r, out);
            }
        }
        _ => {}
    }
}

/// Element `Tag` -> material names, for elements whose entity `keep` accepts.
fn materials_by_tag(step: &str, keep: impl Fn(&str) -> bool) -> BTreeMap<String, BTreeSet<String>> {
    let ents = entities(step);
    let tag_of: BTreeMap<u64, String> = ents
        .iter()
        .filter(|(_, (entity, _))| keep(entity))
        .filter_map(|(id, (_, args))| {
            // The Tag is the 8th attribute, the last quoted string.
            let tag = args.rsplit('\'').nth(1)?.to_string();
            Some((*id, tag))
        })
        .collect();
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (entity, args) in ents.values() {
        if entity != "IFCRELASSOCIATESMATERIAL" {
            continue;
        }
        let all = refs(args);
        let Some((&material, related)) = all.split_last() else {
            continue;
        };
        // The first reference is the owner history.
        for element in related.iter().skip(1) {
            if let Some(tag) = tag_of.get(element) {
                material_names(&ents, material, out.entry(tag.clone()).or_default());
            }
        }
    }
    out
}

#[test]
fn re1_curtain_mullions_and_panels_take_revits_materials() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let rvt = dir.join("RE1-Architecture.rvt");
    let reference = dir.join("RE1-Architecture.ifc");
    if !rvt.exists() || !reference.exists() {
        eprintln!("skipping: no RE1 Architecture model and reference export");
        return;
    }
    let theirs = materials_by_tag(
        &std::fs::read_to_string(&reference).expect("reference IFC"),
        |entity| entity == "IFCMEMBER" || entity == "IFCPLATE",
    );
    let mut rf = RevitFile::open(&rvt).expect("open");
    let result = RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .expect("export");
    let ours = materials_by_tag(&write_step(&result.model), |_| true);
    assert_eq!(
        theirs.len(),
        12,
        "Revit's export relates 10 mullions and 2 panels to a material"
    );
    let wrong: Vec<String> = theirs
        .iter()
        .filter(|(tag, names)| ours.get(*tag) != Some(*names))
        .map(|(tag, names)| format!("{tag}: Revit {names:?}, rvt-rs {:?}", ours.get(tag)))
        .collect();
    eprintln!(
        "RE1 Architecture: {} curtain parts with a material in Revit's export, {} not Revit's in rvt-rs's",
        theirs.len(),
        wrong.len()
    );
    assert!(
        wrong.is_empty(),
        "{} of {} curtain parts do not have Revit's material set; first: {:?}",
        wrong.len(),
        theirs.len(),
        wrong.iter().take(5).collect::<Vec<_>>()
    );
}

// ---------------------------------------------------------------------------
// #1158: plain-host mullions measured on Revit 2019, 2020 and 2023 samples.
// The 2021 test asserts that an unmeasured release exports but says so. These
// tests use RVT_SAMPLE_PROJECTS_DIR and skip when the samples are absent.
// ---------------------------------------------------------------------------

const ARCHITECTURAL_MULLIONS: usize = 144;
const LINKED_HOSTS: usize = 9;
const LINKED_TYPES: usize = 1;

fn sample(file: &str) -> Option<PathBuf> {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: no {file} in RVT_SAMPLE_PROJECTS_DIR");
        return None;
    }
    Some(path)
}

fn check_measured_sample(file: &str, release: u32) {
    let Some(path) = sample(file) else {
        return;
    };
    let mut rf = RevitFile::open(&path).expect("open measured sample");
    assert_eq!(rf.layout_release().expect("layout release"), release);

    // The recovery attaches the fields the IFC export reads for NetVolume and
    // NetSurfaceArea. Check them on the decoded products themselves, not only
    // on the reader's own report.
    let mvp = recover_partition_schema_mvp(&mut rf, release, WalkerLimits::default())
        .expect("recover partition schema");
    let mullions: BTreeSet<u64> = mvp
        .products
        .iter()
        .filter(|element| element.class == "CurtainWallMullion")
        .filter_map(|element| Some(u64::from(element.id?)))
        .collect();
    assert_eq!(mullions.len(), ARCHITECTURAL_MULLIONS, "{file}: mullions");
    let with_plain: Vec<u32> = mvp
        .products
        .iter()
        .filter(|element| element.class == "CurtainWallMullion")
        .filter(|element| {
            element.fields.iter().any(|(name, value)| {
                name == "m_mullion_plain_host" && matches!(value, InstanceField::Bool(true))
            })
        })
        .filter_map(|element| element.id)
        .collect();
    assert_eq!(
        with_plain.len(),
        ARCHITECTURAL_MULLIONS,
        "{file}: mullions marked as standing on a plain host"
    );

    let found = mullion_hosts(&mut rf, &mullions).expect("measured release is admitted");
    assert_eq!(
        found.host.len(),
        ARCHITECTURAL_MULLIONS,
        "{file}: host links"
    );
    assert_eq!(
        found.kind.len(),
        ARCHITECTURAL_MULLIONS,
        "{file}: type links"
    );
    assert_eq!(found.plain, mullions, "{file}: plain mullions");
    assert_eq!(
        found.host.values().copied().collect::<BTreeSet<_>>().len(),
        LINKED_HOSTS,
        "{file}: distinct hosts the mullions link to"
    );
    assert_eq!(
        found.kind.values().copied().collect::<BTreeSet<_>>().len(),
        LINKED_TYPES,
        "{file}: distinct types the mullions link to"
    );
}

#[test]
fn revit_2019_mullion_hosts_are_measured() {
    check_measured_sample("2019-rac_basic_sample_project.rvt", 2019);
}

#[test]
fn revit_2020_mullion_hosts_are_measured() {
    check_measured_sample("2020-racbasicsampleproject.rvt", 2020);
}

#[test]
fn revit_2023_mullion_hosts_are_measured() {
    check_measured_sample("2023-racbasicsampleproject.rvt", 2023);
}

#[test]
fn unmeasured_revit_2021_mullion_hosts_refusal_is_reported() {
    let Some(path) = sample("2021-racbasicsampleproject.rvt") else {
        return;
    };
    let mut rf = RevitFile::open(&path).expect("open unmeasured sample");
    assert_eq!(rf.layout_release().expect("layout release"), 2021);
    let result = RvtDocExporter
        .export_with_diagnostics(&mut rf)
        .expect("export still writes the file");
    let expected = format!(
        "{ARCHITECTURAL_MULLIONS} curtain mullion(s) could not be checked against their host and type"
    );
    let warning = result
        .diagnostics
        .warnings
        .iter()
        .find(|warning| warning.contains(&expected))
        .unwrap_or_else(|| {
            panic!(
                "no warning for the refused plain-host reader: {:?}",
                result.diagnostics.warnings
            )
        });
    assert!(
        warning.contains("not measured on Revit 2021"),
        "warning does not name the refused release: {warning}"
    );
    assert!(
        warning.contains("written without the plain-host classification"),
        "warning does not say what the export lacks: {warning}"
    );
}
