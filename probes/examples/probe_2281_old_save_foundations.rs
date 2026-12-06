//! #2281: whether a save of 2015 to 2023, whose element records name no class,
//! tells a wall foundation from a family instance of the Structural
//! Foundations category. For each element rvt-rs decodes in the category, the
//! class its record names (2024 to 2027 only) and the class of its native
//! record, read on every native release.
//!
//! FACT under test: Revit's IFC4 exports of Autodesk's `rst_advanced` 2019
//! save (by Revit 24.3 and 26.5, kept local) write all 294 of its foundations
//! as `IfcSlab` `BASESLAB`, where rvt-rs writes `IfcFooting` on saves before
//! 2024 because their records name no class (RE-512). A wall foundation's
//! native record is a `ContFooting` (RE-513); if each family instance's is a
//! `FamilyInstance` on those saves too, the native class separates them there.
//!
//! Output:
//!   foundation <id> record-class <class|-> native-class <class|->
//!   foundations <n> native <class>=<n> ...
//!   cont-footing-records <n> decoded <n>   (every ContFooting record, and how
//!     many of them rvt-rs decodes in the category)
//!   native-error <message>                 (when the release is refused)
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2281_old_save_foundations -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::partition_schema_mvp as mvp;
use rvt::walker::InstanceField;

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let recovered =
        mvp::recover_partition_schema_mvp(&mut rf, version, rvt::walker::WalkerLimits::default())?;
    let mut record_class: BTreeMap<u64, String> = BTreeMap::new();
    for element in recovered
        .products
        .iter()
        .chain(recovered.slabs.iter())
        .filter(|e| e.class == "StructuralFoundation")
    {
        let Some(id) = element.id else { continue };
        let class = element
            .fields
            .iter()
            .find_map(|(name, value)| match value {
                InstanceField::String(v) if name == mvp::REVIT_CLASS_FIELD => Some(v.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "-".to_string());
        record_class.insert(u64::from(id), class);
    }
    let mut native_class: BTreeMap<u64, String> = BTreeMap::new();
    let mut cont_footings: BTreeSet<u64> = BTreeSet::new();
    let read = extract_graphs(
        &mut rf,
        &Options {
            selected_ids: record_class.keys().copied().collect(),
            selected_classes: std::iter::once("ContFooting".to_string()).collect(),
            releases: NATIVE_RELEASES,
            ..Options::default()
        },
        |record| {
            let id = record.identity.element_id;
            let class = record.class_name.unwrap_or_else(|| "-".to_string());
            if class == "ContFooting" {
                cont_footings.insert(id);
            }
            native_class.insert(id, class);
            Ok(())
        },
    );
    if let Err(error) = read {
        println!("native-error {error}");
    }
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    for (id, class) in &record_class {
        let native = native_class.get(id).map_or("-", String::as_str);
        println!("foundation {id} record-class {class} native-class {native}");
        *tally.entry(native.to_string()).or_default() += 1;
    }
    let by_class: Vec<String> = tally.iter().map(|(c, n)| format!("{c}={n}")).collect();
    println!(
        "foundations {} native {}",
        record_class.len(),
        by_class.join(" ")
    );
    let decoded = cont_footings
        .iter()
        .filter(|id| record_class.contains_key(id))
        .count();
    println!(
        "cont-footing-records {} decoded {decoded}",
        cont_footings.len()
    );
    Ok(())
}
