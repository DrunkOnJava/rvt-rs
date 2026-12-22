//! #2395, #2394: where an element of an old save has no Level or no type name, does its
//! own native record say why?
//!
//! FACT under test: on a contributor's Revit 2019 project 3,966 beams have no Level and
//! 123 doors and windows no type name, though Revit has both. On Revit 2015 to 2023
//! rvt-rs takes them from the element's own native record where its element record's list
//! names none, and every one so read is right, so either those records are not read or
//! they name neither. For each class of element this counts what became of the read:
//!
//! - `read <n> <class> lacks=<nothing|level|type|level+type> <status>`: `status` is
//!   `graph` for a record read whole, `no record` where none was found, or what stopped
//!   it, with its numbers masked;
//! - `levels <n> <class> <fields>`: of the elements with no Level whose record was read,
//!   the members of it that name an element and have `evel` in their name;
//! - `type <n> <class> <step>`: of the doors and windows with no type name, the first
//!   step at which the type is lost: the record, its symbol, its master symbol, that
//!   symbol's record, its name, its family, that family's record or name.
//!
//! - `add-in data catalogue`: how many add-in schemas (Extensible Storage) the file
//!   declares, or why they are not read, in which case neither is any record holding
//!   such data;
//! - `reader ...`: what the native reader left out as a whole: the partitions over the
//!   stream limit, and the elements asked for that they hold or that no record was found
//!   of.
//!
//! Counts, class names and member names only: no id, name or value of the file. It opens
//! the file as `rvt-ifc` does; `--large-model` raises the limits as that switch does.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_2395_native_reads_by_class -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_level_refs::LEVEL_REFERENCE_FIELD;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::partition_schema_mvp::{TYPE_NAME_FIELD, recover_partition_schema_mvp};
use rvt::walker::WalkerLimits;

/// An ElementId in either release's shape, 0 and −1 left out.
fn id_of(value: Option<&Fv>) -> Option<u64> {
    let id = value?.get("m_id")?;
    id.get("m_id64")
        .or_else(|| id.get("m_id"))?
        .as_u64()
        .filter(|id| *id != 0)
}

fn masked(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !out.ends_with('#') {
                out.push('#');
            }
        } else {
            out.push(c);
        }
    }
    out.chars().take(160).collect()
}

fn object<'g>(graph: &'g ObjectGraph, class: &str) -> Option<&'g Fv> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .map(|object| &object.fields)
}

/// What an instance's record says of its type.
enum Instance {
    NoSymbol,
    NoMaster,
    Master(u64),
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|arg| !arg.starts_with("--")) else {
        anyhow::bail!("usage: probe_2395_native_reads_by_class MODEL.rvt [--large-model]");
    };
    let large = args.iter().any(|arg| arg == "--large-model");
    let mut rf = RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, large))?;
    let version = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let mut elements: BTreeMap<u64, (String, &'static str)> = BTreeMap::new();
    for element in decoded
        .walls
        .iter()
        .chain(&decoded.columns)
        .chain(&decoded.doors)
        .chain(&decoded.windows)
        .chain(&decoded.slabs)
        .chain(&decoded.products)
    {
        let has = |field: &str| element.fields.iter().any(|(name, _)| name == field);
        let lacks = match (has(LEVEL_REFERENCE_FIELD), has(TYPE_NAME_FIELD)) {
            (true, true) => "nothing",
            (false, true) => "level",
            (true, false) => "type",
            (false, false) => "level+type",
        };
        if let Some(id) = element.id {
            elements.insert(u64::from(id), (element.class.clone(), lacks));
        }
    }
    println!("release {version} elements {}", elements.len());
    let options = Options {
        selected_ids: elements.keys().copied().collect(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut status: BTreeMap<u64, String> = BTreeMap::new();
    let mut levels: BTreeMap<u64, String> = BTreeMap::new();
    let mut instances: BTreeMap<u64, Instance> = BTreeMap::new();
    let summary = extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let Some(graph) = record.graph.as_ref() else {
            let why = record.diagnostic.as_deref().unwrap_or(&record.status);
            status.entry(id).or_insert_with(|| masked(why));
            return Ok(());
        };
        status.insert(id, "graph".into());
        let named: BTreeSet<&str> = graph
            .objects
            .iter()
            .filter_map(|object| match &object.fields {
                Fv::Object(fields) => Some(fields),
                _ => None,
            })
            .flat_map(|fields| fields.iter())
            .filter(|(name, value)| name.contains("evel") && id_of(Some(value)).is_some())
            .map(|(name, _)| name)
            .collect();
        levels.insert(id, named.into_iter().collect::<Vec<_>>().join(" "));
        let symbol = object(graph, "InstanceInfo").and_then(|info| id_of(info.get("m_symbolId")));
        let master = graph
            .objects
            .first()
            .and_then(|root| id_of(root.fields.get("m_masterSymbolId")));
        instances.insert(
            id,
            match (symbol, master) {
                (None, _) => Instance::NoSymbol,
                (_, None) => Instance::NoMaster,
                (_, Some(master)) => Instance::Master(master),
            },
        );
        Ok(())
    })?;
    println!(
        "reader large-model={large} partitions unread {} elements routed there {} \
         without a record {} absent from the index {} most values in one record {}",
        summary.unread_partitions.len(),
        summary.routed_to_unread_partitions.len(),
        summary.selected_ids_without_records.len(),
        summary.requested_ids_absent_from_index.len(),
        summary.max_graph_values_observed,
    );
    println!(
        "add-in data catalogue: {}",
        match (
            &summary.extensible_storage_catalog,
            &summary.extensible_storage_catalog_diagnostic,
        ) {
            (Some(catalog), _) => format!("{} schemas", catalog.schemas.len()),
            (None, why) => format!("not read: {}", masked(why.as_deref().unwrap_or("-"))),
        }
    );
    let mut read: BTreeMap<(&str, &str, &str), usize> = BTreeMap::new();
    let mut fields: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (id, (class, lacks)) in &elements {
        let what = status.get(id).map_or("no record", String::as_str);
        *read.entry((class, lacks, what)).or_default() += 1;
        if lacks.starts_with("level") && what == "graph" {
            *fields.entry((class, &levels[id])).or_default() += 1;
        }
    }
    for ((class, lacks, what), n) in &read {
        println!("read {n} {class} lacks={lacks} {what}");
    }
    for ((class, named), n) in &fields {
        println!("levels {n} {class} [{named}]");
    }

    // The master symbols of the doors and windows with no type name, then their families.
    let untyped: Vec<(&u64, &str)> = elements
        .iter()
        .filter(|(_, (class, lacks))| {
            lacks.ends_with("type") && matches!(class.as_str(), "Door" | "Window")
        })
        .map(|(id, (class, _))| (id, class.as_str()))
        .collect();
    let masters: BTreeSet<u64> = untyped
        .iter()
        .filter_map(|(id, _)| match instances.get(id) {
            Some(Instance::Master(master)) => Some(*master),
            _ => None,
        })
        .collect();
    // A symbol's or family's record: its class, whether it holds a name, and its family.
    type Named = (String, bool, Option<u64>);
    let mut named_in = |ids: BTreeSet<u64>| -> anyhow::Result<BTreeMap<u64, Named>> {
        let mut out: BTreeMap<u64, Named> = BTreeMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let options = Options {
            selected_ids: ids,
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        extract_graphs(&mut rf, &options, |record| {
            let id = record.identity.element_id;
            let class = record.class_name.clone().unwrap_or_else(|| "-".into());
            let Some(graph) = record.graph.as_ref() else {
                let why = record.diagnostic.as_deref().unwrap_or(&record.status);
                out.entry(id)
                    .or_insert_with(|| (format!("{class} not read: {}", masked(why)), false, None));
                return Ok(());
            };
            let text = |fields: Option<&Fv>| {
                fields
                    .and_then(|fields| fields.get("m_name"))
                    .and_then(Fv::as_str)
                    .is_some_and(|name| !name.is_empty())
            };
            let family = graph
                .objects
                .first()
                .and_then(|root| id_of(root.fields.get("m_familyId")));
            let name = text(object(graph, "SymbolInfo")) || text(object(graph, "Family"));
            out.insert(id, (class, name, family));
            Ok(())
        })?;
        Ok(out)
    };
    let symbols = named_in(masters)?;
    let families = named_in(symbols.values().filter_map(|symbol| symbol.2).collect())?;
    let mut steps: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for (id, class) in untyped {
        let step = match instances.get(id) {
            None => format!(
                "the instance's record: {}",
                status.get(id).map_or("no record", String::as_str)
            ),
            Some(Instance::NoSymbol) => "no symbol in InstanceInfo".into(),
            Some(Instance::NoMaster) => "no master symbol".into(),
            Some(Instance::Master(master)) => match symbols.get(master) {
                None => "the master symbol has no record".into(),
                Some((class, false, _)) => format!("the master symbol, {class}, has no name"),
                Some((class, true, None)) => format!("the master symbol, {class}, has no family"),
                Some((_, true, Some(family))) => match families.get(family) {
                    None => "the family has no record".into(),
                    Some((class, false, _)) => format!("the family, {class}, has no name"),
                    Some((class, true, _)) => format!("none: the family, {class}, is named"),
                },
            },
        };
        *steps.entry((class, step)).or_default() += 1;
    }
    for ((class, step), n) in &steps {
        println!("type {n} {class} {step}");
    }
    Ok(())
}
