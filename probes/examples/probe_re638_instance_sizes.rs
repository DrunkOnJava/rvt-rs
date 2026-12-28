//! RE-638 (#1016, W7): whose Width and Height a door or window has.
//!
//! FACT under test: an entry of a symbol's `FamilyParams.m_params` says
//! whether its parameter is an instance's (`m_instance`). The symbol that
//! draws an instance (`InstanceInfo.m_symbolId`) holds the type's value of a
//! type parameter and the instance's own value of an instance parameter.
//!
//! Output, over the family instances whose drawing symbol has the built-in
//! Width or Height of doors and windows (-1001301, -1001300):
//!   <Width|Height> <type|instance> <equal|differs|absent> <equal|differs|absent> <count>
//! the drawing symbol's value against the type's, then against the instance's
//! own record; then `instance_sizes`' count of symbols with both. Counts only.
//!
//! Usage: probe_re638_instance_sizes <file.rvt>

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::native_symbol_sizes::instance_sizes;
use serde_json::Value;

const SIZES: [(i64, &str); 2] = [(-1001301, "Width"), (-1001300, "Height")];

fn id_of(value: Option<&Value>) -> Option<i64> {
    let id = value?.get("m_id")?;
    id.get("m_id64")
        .or_else(|| id.get("m_id"))
        .unwrap_or(id)
        .as_i64()
}

/// The two parameters of a record, each its value and whether it is an
/// instance's.
type Sizes = [Option<(f64, bool)>; 2];

fn against(value: f64, other: Option<(f64, bool)>) -> &'static str {
    match other {
        None => "absent",
        Some((other, _)) if (other - value).abs() < 1e-9 => "equal",
        Some(_) => "differs",
    }
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_re638_instance_sizes <file.rvt>"))?;
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let options = Options {
        selected_classes: ["FamilyInstance", "FamilySymbol"]
            .into_iter()
            .map(str::to_string)
            .collect::<BTreeSet<_>>(),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut records: BTreeMap<i64, Sizes> = BTreeMap::new();
    let mut drawn: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    native_document::extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = i64::try_from(record.identity.element_id)?;
        let mut sizes: Sizes = [None, None];
        let mut symbol = None;
        for object in &graph.objects {
            let fields = serde_json::to_value(&object.fields)?;
            match object.class_name.as_str() {
                "InstanceInfo" => symbol = id_of(fields.get("m_symbolId")),
                "FamilyParams" => {
                    for entry in fields["m_params"].as_array().into_iter().flatten() {
                        let parameter = id_of(entry.get("m_paramId"));
                        for (size, (wanted, _)) in sizes.iter_mut().zip(SIZES) {
                            if parameter == Some(wanted) {
                                *size =
                                    entry["m_value"].as_f64().zip(entry["m_instance"].as_bool());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        let master = match graph.objects.first() {
            Some(root) => id_of(serde_json::to_value(&root.fields)?.get("m_masterSymbolId")),
            None => None,
        };
        if let Some(pair) = master.zip(symbol) {
            drawn.insert(id, pair);
        }
        records.insert(id, sizes);
        Ok(())
    })?;
    let none: Sizes = [None, None];
    let of = |id: &i64| records.get(id).unwrap_or(&none);
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for (instance, (master, symbol)) in &drawn {
        for (axis, (_, name)) in SIZES.iter().enumerate() {
            let Some((value, own)) = of(symbol)[axis] else {
                continue;
            };
            let kind = if own { "instance" } else { "type" };
            let (by_type, by_instance) = (of(master)[axis], of(instance)[axis]);
            let (by_type, by_instance) = (against(value, by_type), against(value, by_instance));
            *counts
                .entry(format!("{name} {kind} {by_type} {by_instance}"))
                .or_default() += 1;
        }
    }
    println!("release {version}");
    for (line, count) in counts {
        println!("{line} {count}");
    }
    let symbols: BTreeSet<u64> = drawn
        .values()
        .filter_map(|(_, symbol)| u64::try_from(*symbol).ok())
        .collect();
    let sized = instance_sizes(&mut rf, &symbols)?;
    let instances = drawn
        .values()
        .filter(|(_, symbol)| u64::try_from(*symbol).is_ok_and(|id| sized.contains_key(&id)));
    println!(
        "instances with an instance Width and Height {}",
        instances.count()
    );
    Ok(())
}
