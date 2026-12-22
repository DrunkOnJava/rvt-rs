//! RE-525: how often the byte scan gives a family type a material its own record does not.
//!
//! FACT: `partition_type_materials` takes for a type's geometry-material map any count of 1
//! to 64 in its value block followed by numbers that are materials' ElementIds (RE-82,
//! RE-113). A project made from a template has materials with small ids, which other
//! numbers of the block equal: on `rme_advanced` 540, "Wood - Laminated", is read for the
//! types of 936 duct fittings, 489 pipe fittings and 309 air terminals. The type's own
//! `FamilySymbol.m_geomTag2MaterialId` (RE-203; on Revit 2015 to 2023 too, RE-473) gives
//! each of them −1, no material, and Revit's own IFC4 export writes `<Unnamed>`. For each
//! family type the scan gives a material this prints what the type's record says:
//!
//! - `census types=<n> instances=<n> <verdict>`: `agrees` (the map names every scanned
//!   material), `other` (it names others), `unset` (every value is −1), `unknown` (it names
//!   only ids that are no material read here), `empty` (it holds no entry) or `unread`;
//! - `material <id> <name> types=<n> instances=<n>`: the materials scanned for types of a
//!   verdict but `agrees`, `empty` and `unread`, by the instances of those types.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_re525_scanned_type_materials -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_type_materials::geometry_maps;
use rvt::research::partition_materials::{scan_material_names, scan_materials_32};
use rvt::research::partition_schema_mvp::{TYPE_ID_FIELD, recover_partition_schema_mvp};
use rvt::research::partition_type_materials::{type_material_names, type_material_names_32};
use rvt::walker::{InstanceField, WalkerLimits};

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re525_scanned_type_materials MODEL.rvt");
    };
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let version = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let mut instances: BTreeMap<u32, usize> = BTreeMap::new();
    for element in decoded
        .columns
        .iter()
        .chain(&decoded.doors)
        .chain(&decoded.windows)
        .chain(&decoded.products)
    {
        for (name, value) in &element.fields {
            if let (true, InstanceField::ElementId { id, .. }) = (name == TYPE_ID_FIELD, value) {
                *instances.entry(*id).or_default() += 1;
            }
        }
    }
    let records = rvt::elem_table::parse_records(&mut rf)?;
    let declared = rvt::elem_table::declared_ids(&records);
    let (scanned, names) = if version >= 2024 {
        (
            type_material_names(&mut rf, version),
            scan_material_names(&mut rf, version, &declared)?,
        )
    } else {
        (
            type_material_names_32(&mut rf, version),
            scan_materials_32(&mut rf, version, &declared).1,
        )
    };
    let used: BTreeMap<u32, &Vec<String>> = scanned
        .iter()
        .filter(|(id, list)| !list.is_empty() && instances.contains_key(id))
        .map(|(id, list)| (*id, list))
        .collect();
    let types: BTreeSet<u64> = used.keys().map(|id| u64::from(*id)).collect();
    let materials: BTreeSet<u32> = names.keys().copied().collect();
    let (found, mapped, read) = geometry_maps(&mut rf, &types, &materials)?;
    let mut census: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut wrong: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (id, list) in &used {
        let key = u64::from(*id);
        let own: BTreeSet<&str> = found
            .get(&key)
            .into_iter()
            .flat_map(|own| &own.materials)
            .filter_map(|material| names.get(material).map(String::as_str))
            .collect();
        let verdict = match mapped.get(&key) {
            None if read.contains(&key) => "empty",
            None => "unread",
            Some(map) if map.all_unset => "unset",
            Some(_) if own.is_empty() => "unknown",
            Some(_) if list.iter().all(|name| own.contains(name.as_str())) => "agrees",
            Some(_) => "other",
        };
        let count = instances[id];
        let entry = census.entry(verdict).or_default();
        entry.0 += 1;
        entry.1 += count;
        if matches!(verdict, "unset" | "unknown" | "other") {
            for name in list.iter().filter(|name| !own.contains(name.as_str())) {
                let entry = wrong.entry(name.as_str()).or_default();
                entry.0 += 1;
                entry.1 += count;
            }
        }
    }
    println!(
        "release {version} types with a scanned material {}",
        used.len()
    );
    for (verdict, (types, instances)) in &census {
        println!("census types={types} instances={instances} {verdict}");
    }
    let id_of: BTreeMap<&str, u32> = names
        .iter()
        .map(|(id, name)| (name.as_str(), *id))
        .collect();
    for (name, (types, instances)) in &wrong {
        println!(
            "material {} {name:?} types={types} instances={instances}",
            id_of.get(name).copied().unwrap_or_default()
        );
    }
    Ok(())
}
