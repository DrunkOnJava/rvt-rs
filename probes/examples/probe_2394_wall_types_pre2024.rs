//! #2394: what gave 48 walls of a Revit 2019 project a type name of unrelated
//! characters, and what a wall's own record says its type is.
//!
//! FACT under test: before Revit 2024 the reader picked a wall's type among the
//! ids its element record names, by the name each id's element data frames
//! (`system_type_names_2023`, RE-111). A list of 32-bit ElementIds is framed as a
//! name is, `u32 n · n × u32`, and its first half reads as `n` UTF-16 units, so a
//! sketch that lists its curves has such a "name". Named by its own wall alone it
//! is the most specific candidate, and wins over the wall's real type; a curtain
//! wall's type frames no name, so nothing else stands against it.
//!
//! A wall's own native record names its type (`m_WallAttributesId`), and that
//! type's record holds its name (`SymbolInfo.m_name`), for a curtain wall's type
//! too.
//!
//! The probe picks each wall's type as the reader did, once with every framed
//! string a name (`before`) and once with the lists of declared ids passed over
//! (`after`), and reads the type its own record names (`own`).
//!
//! Output, a line per file and one per wall whose three readings are not alike:
//!
//!   file <path> release <release>
//!   lists_read_as_names <ids whose first framed string was a list>
//!   walls <n> own <n with a type and its name> curtain <n>
//!   before same <n> other <n> none <n>
//!   after same <n> other <n> none <n>
//!   wall <id> own <type:name> before <type:name|none> after <type:name|none>
//!
//! `same`, `other` and `none` count the walls with an own type: the picked type
//! has its id and its name, another id or name, or there is no pick.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2394_wall_types_pre2024 -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::native_walls::WallReads;
use rvt::research::partition_element_records::{OST_WALLS, PartitionElementRecord};
use rvt::research::partition_element_records_2023::scan_records;
use rvt::research::partition_names::{find_element_data_names_32, name_entries_2023};
use std::collections::{BTreeMap, BTreeSet};

/// A name per ElementId; `None` where the partitions give two.
type Names = BTreeMap<u32, Option<String>>;
type Pick = Option<(u32, String)>;

/// The names the element data of `wanted` frames, merged across partitions as
/// `system_type_names_2023` merges them. No list is told from a name where
/// `declared` is empty.
fn names(
    rf: &mut RevitFile,
    release: u32,
    wanted: &BTreeSet<u32>,
    declared: &BTreeSet<u32>,
) -> Names {
    let mut out = Names::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        for (id, name) in find_element_data_names_32(inflated.bytes(), release, wanted, declared) {
            out.entry(id)
                .and_modify(|held| {
                    if held.as_deref() != Some(name.as_str()) {
                        *held = None;
                    }
                })
                .or_insert(Some(name));
        }
    }
    out
}

/// `system_type_names_2023`'s choice for one record: of the named ids it names,
/// the one whose naming records' categories are a strict subset of each other's.
fn pick(
    names: &Names,
    named_by: &BTreeMap<u32, BTreeSet<i64>>,
    record: &PartitionElementRecord,
) -> Pick {
    let candidates: BTreeSet<u32> = record
        .references
        .iter()
        .filter_map(|&id| u32::try_from(id).ok())
        .filter(|id| matches!(names.get(id), Some(Some(_))))
        .collect();
    let mut picked = candidates.iter().copied().filter(|id| {
        candidates.iter().all(|other| {
            other == id
                || (named_by[id].is_subset(&named_by[other]) && named_by[id] != named_by[other])
        })
    });
    let (Some(id), None) = (picked.next(), picked.next()) else {
        return None;
    };
    Some((id, names.get(&id)?.clone()?))
}

fn show(pick: &Pick) -> String {
    pick.as_ref()
        .map_or_else(|| "none".into(), |(id, name)| format!("{id}:{name:?}"))
}

/// How many of `rows` have a pick like their own type, another one, or none.
fn count(rows: &[(u32, (u32, String), Pick, Pick)], after: bool) -> String {
    let (mut same, mut other, mut none) = (0, 0, 0);
    for (_, own, before, picked) in rows {
        match if after { picked } else { before } {
            Some(pick) if pick == own => same += 1,
            Some(_) => other += 1,
            None => none += 1,
        }
    }
    format!("same {same} other {other} none {none}")
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let release = rf.basic_file_info()?.version;
    println!("file {path} release {release}");
    let records = scan_records(&mut rf, release);
    if records.is_empty() {
        println!("not read: no 32-bit element records on release {release}");
        return Ok(());
    }
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let entries = name_entries_2023(&mut rf, &declared);
    let recorded: BTreeSet<u32> = records.iter().map(|record| record.element_id).collect();
    let mut named_by: BTreeMap<u32, BTreeSet<i64>> = BTreeMap::new();
    for record in &records {
        for id in record
            .references
            .iter()
            .filter_map(|&id| u32::try_from(id).ok())
            .filter(|id| !recorded.contains(id) && !entries.contains_key(id))
        {
            named_by
                .entry(id)
                .or_default()
                .insert(record.builtin_category);
        }
    }
    let wanted: BTreeSet<u32> = named_by.keys().copied().collect();
    let before = names(&mut rf, release, &wanted, &BTreeSet::new());
    let after = names(&mut rf, release, &wanted, &declared);
    let lists = before
        .iter()
        .filter(|(id, name)| after.get(id) != Some(name))
        .count();
    println!("lists_read_as_names {lists}");
    let walls: BTreeMap<u32, &PartitionElementRecord> = records
        .iter()
        .filter(|record| record.builtin_category == OST_WALLS && record.is_exported_instance())
        .map(|record| (record.element_id, record))
        .collect();
    let ids: BTreeSet<u64> = walls.keys().map(|id| u64::from(*id)).collect();
    let own = WallReads::default().types(&mut rf, &ids)?;
    let mut curtain = 0;
    let mut rows: Vec<(u32, (u32, String), Pick, Pick)> = Vec::new();
    for (id, record) in &walls {
        let Some((type_id, read)) = own.get(&u64::from(*id)) else {
            continue;
        };
        curtain += usize::from(read.curtain);
        let (Ok(type_id), Some(name)) = (u32::try_from(*type_id), read.name.clone()) else {
            continue;
        };
        rows.push((
            *id,
            (type_id, name),
            pick(&before, &named_by, record),
            pick(&after, &named_by, record),
        ));
    }
    println!("walls {} own {} curtain {curtain}", walls.len(), rows.len());
    println!("before {}", count(&rows, false));
    println!("after {}", count(&rows, true));
    for (id, (type_id, name), before, after) in &rows {
        let own = Some((*type_id, name.clone()));
        if *before != own || *after != own {
            println!(
                "wall {id} own {} before {} after {}",
                show(&own),
                show(before),
                show(after)
            );
        }
    }
    Ok(())
}
