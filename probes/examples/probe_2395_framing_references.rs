//! #2395: what a beam's own record names, and which records name the beam, where rvt-rs
//! has its Level and where it has none.
//!
//! FACT under test: on Autodesk's `rac_advanced` 21 joists name their Level on the 2024
//! save and none on the 2019 one, and `probe_2395_paths_to_a_level` finds no Level within
//! two steps of their records. So either a longer path holds it, or a record that names
//! the joists does (a beam system lists its members).
//!
//! For beams with a Level and without one apart (`with`, `without`), by class and member:
//!
//! - `holds <group> <beams> <member> > <class it names>`: what the beam's record names;
//! - `named <group> <beams> <class>.<member> levels=<members of that record that name a
//!   Level> same=<n>`: which records name the beam, and how many of the beams with a
//!   Level have the one that record names.
//!
//! Counts, class names and member names only: no id, name or value of the file.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_2395_framing_references -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_level_refs::LEVEL_REFERENCE_FIELD;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::partition_schema_mvp::recover_partition_schema_mvp;
use rvt::walker::{InstanceField, WalkerLimits};

/// An ElementId in either release's shape; 0 and −1 name none.
fn id_of(value: &Fv) -> Option<u64> {
    let id = value.get("m_id")?;
    id.get("m_id64")
        .or_else(|| id.get("m_id"))?
        .as_u64()
        .filter(|id| *id != 0 && *id != u64::from(u32::MAX) && *id != u64::MAX)
}

fn collect(value: &Fv, path: &mut String, out: &mut BTreeSet<(String, u64)>) {
    if let Some(id) = id_of(value) {
        out.insert((path.clone(), id));
        return;
    }
    let length = path.len();
    match value {
        Fv::Object(fields) => {
            for (name, value) in fields.iter() {
                path.push('.');
                path.push_str(name);
                collect(value, path, out);
                path.truncate(length);
            }
        }
        Fv::Array(items) => {
            path.push_str("[]");
            for value in items.iter() {
                collect(value, path, out);
            }
            path.truncate(length);
        }
        _ => {}
    }
}

/// Every ElementId a record holds, with the class and member that hold it.
fn references(graph: &ObjectGraph) -> BTreeSet<(String, u64)> {
    let mut out = BTreeSet::new();
    for object in &graph.objects {
        let mut path = object.class_name.clone();
        collect(&object.fields, &mut path, &mut out);
    }
    out
}

/// A record that names a beam or a Level.
struct Naming {
    class: String,
    beams: Vec<(String, u64)>,
    levels: Vec<(String, u64)>,
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let beams: BTreeMap<u64, Option<u64>> = decoded
        .products
        .iter()
        .filter(|element| element.class == "StructuralFraming")
        .filter_map(|element| {
            let level = element.fields.iter().find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == LEVEL_REFERENCE_FIELD => {
                    Some(u64::from(*id))
                }
                _ => None,
            });
            Some((u64::from(element.id?), level))
        })
        .collect();
    let group = |id: &u64| match beams[id] {
        Some(_) => "with",
        None => "without",
    };
    let without = beams.values().filter(|level| level.is_none()).count();
    println!(
        "release {version} beams {} without a Level {without}",
        beams.len()
    );
    if without == 0 && version < 2024 {
        return Ok(());
    }

    let every: BTreeSet<u64> = rvt::elem_table::parse_records(&mut rf)?
        .iter()
        .map(|record| u64::from(record.id_secondary))
        .collect();
    let options = |ids: BTreeSet<u64>, classes: &[&str]| Options {
        selected_ids: ids,
        selected_classes: classes.iter().map(|class| (*class).to_string()).collect(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut levels: BTreeSet<u64> = BTreeSet::new();
    extract_graphs(&mut rf, &options(BTreeSet::new(), &["Level"]), |record| {
        if record.class_name.as_deref() == Some("Level") {
            levels.insert(record.identity.element_id);
        }
        Ok(())
    })?;

    let mut classes: BTreeMap<u64, String> = BTreeMap::new();
    let mut held: BTreeMap<u64, BTreeSet<(String, u64)>> = BTreeMap::new();
    let mut naming: Vec<Naming> = Vec::new();
    extract_graphs(&mut rf, &options(every, &[]), |record| {
        let id = record.identity.element_id;
        let class = record.class_name.clone().unwrap_or_else(|| "?".into());
        classes.insert(id, class.clone());
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let named = references(graph);
        let of = |wanted: &dyn Fn(&u64) -> bool| -> Vec<(String, u64)> {
            named
                .iter()
                .filter(|(_, named)| *named != id && wanted(named))
                .cloned()
                .collect()
        };
        let beams_named = of(&|named| beams.contains_key(named));
        if !beams_named.is_empty() {
            naming.push(Naming {
                class,
                levels: of(&|named| levels.contains(named)),
                beams: beams_named,
            });
        }
        if beams.contains_key(&id) {
            held.insert(id, named);
        }
        Ok(())
    })?;
    println!("levels {} records {}", levels.len(), classes.len());

    let mut holds: BTreeMap<(&str, String), BTreeSet<u64>> = BTreeMap::new();
    for (id, named) in &held {
        for (path, other) in named.iter().filter(|(_, other)| other != id) {
            let class = classes.get(other).map_or("(no record)", String::as_str);
            holds
                .entry((group(id), format!("{path} > {class}")))
                .or_default()
                .insert(*id);
        }
    }
    for ((group, what), ids) in &holds {
        println!("holds {group} {} {what}", ids.len());
    }
    let mut by: BTreeMap<(&str, String), (BTreeSet<u64>, BTreeSet<u64>)> = BTreeMap::new();
    for record in &naming {
        let found: BTreeSet<&str> = record
            .levels
            .iter()
            .map(|(path, _)| path.as_str())
            .collect();
        let found = found.into_iter().collect::<Vec<_>>().join("+");
        for (path, beam) in &record.beams {
            let path = path.split("[]").next().unwrap_or(path);
            let entry = by
                .entry((
                    group(beam),
                    format!("{}: {path} levels={found}", record.class),
                ))
                .or_default();
            entry.0.insert(*beam);
            if beams[beam].is_some_and(|level| record.levels.iter().any(|(_, l)| *l == level)) {
                entry.1.insert(*beam);
            }
        }
    }
    for ((group, what), (ids, same)) in &by {
        println!("named {group} {} {what} same={}", ids.len(), same.len());
    }
    Ok(())
}
