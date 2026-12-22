//! #2395: an element whose own record names no Level: does something it refers to name
//! one, and is it the right one?
//!
//! FACT under test: on a contributor's Revit 2019 project 4,054 beams have a Level in
//! Revit and none in any member of their own record. On Autodesk's `rac_advanced` 21
//! joists name their Level on the 2024 save and not on the 2019 one. So the Level is
//! reached through another element: this follows every ElementId an element's record
//! holds, and the element table's owner, to the record it names. From one that names no
//! Level it goes on, up to four steps, through the records that place other elements
//! (`THROUGH`: a beam system, a sketch, a sketch plane, a stair).
//!
//! Every path is scored on the elements whose Level rvt-rs already has: `same` where the
//! path ends at that Level, `other` where it ends at another, `several` where it ends at
//! more than one. `unknown` counts the elements without a Level that the path gives one.
//!
//! `path <class> unknown=<n> unknown-several=<n> same=<n> other=<n> several=<n> <path>`,
//! where a path reads `<member> > <class it names>.<member> > ...`.
//!
//! Counts, class names and member names only: no id, name or value of the file. It opens
//! the file as `rvt-ifc` does; `--large-model` raises the limits as that switch does.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_2395_paths_to_a_level -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_level_refs::LEVEL_REFERENCE_FIELD;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::partition_schema_mvp::recover_partition_schema_mvp;
use rvt::walker::{InstanceField, WalkerLimits};

/// How many elements of a class whose Level is known are read to score a path.
const KNOWN_PER_CLASS: usize = 3_000;
/// How many paths are printed for a class.
const PATHS_PER_CLASS: usize = 40;
/// The classes a path goes on through after its first step.
const THROUGH: [&str; 9] = [
    "JoistSystem",
    "VarSketch",
    "Sketch",
    "SketchPlane",
    "RefPlane",
    "StairsElement",
    "Stairs",
    "StairsRun",
    "AssemblyInstance",
];
/// How many records a path goes through at most.
const STEPS: usize = 4;

/// The paths and Levels an element or a record it names leads to, by the path's number.
type Ends = BTreeMap<u32, BTreeSet<u64>>;

#[derive(Default)]
struct Paths {
    numbers: BTreeMap<String, u32>,
    names: Vec<String>,
}

impl Paths {
    fn number(&mut self, path: &str) -> u32 {
        if let Some(&number) = self.numbers.get(path) {
            return number;
        }
        let number = self.names.len() as u32;
        self.names.push(path.to_string());
        self.numbers.insert(path.to_string(), number);
        number
    }
}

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

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|arg| !arg.starts_with("--")) else {
        anyhow::bail!("usage: probe_2395_paths_to_a_level MODEL.rvt [--large-model]");
    };
    let large = args.iter().any(|arg| arg == "--large-model");
    let mut rf = RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, large))?;
    let version = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let mut elements: BTreeMap<u64, (String, Option<u64>)> = BTreeMap::new();
    let mut known: BTreeMap<String, usize> = BTreeMap::new();
    let mut without: BTreeMap<String, usize> = BTreeMap::new();
    for element in decoded
        .walls
        .iter()
        .chain(&decoded.columns)
        .chain(&decoded.doors)
        .chain(&decoded.windows)
        .chain(&decoded.slabs)
        .chain(&decoded.products)
    {
        let level = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == LEVEL_REFERENCE_FIELD => {
                Some(u64::from(*id))
            }
            _ => None,
        });
        let Some(id) = element.id else {
            continue;
        };
        if level.is_some() {
            let read = known.entry(element.class.clone()).or_default();
            *read += 1;
            if *read > KNOWN_PER_CLASS {
                continue;
            }
        } else {
            *without.entry(element.class.clone()).or_default() += 1;
        }
        elements.insert(u64::from(id), (element.class.clone(), level));
    }
    elements.retain(|_, (class, _)| without.contains_key(class));
    println!("release {version} elements read {}", elements.len());

    // The elements' own references, and every Level.
    let mut paths = Paths::default();
    let mut levels: BTreeSet<u64> = BTreeSet::new();
    let mut held: BTreeMap<u64, Vec<(u32, u64)>> = BTreeMap::new();
    let options = Options {
        selected_ids: elements.keys().copied().collect(),
        selected_classes: BTreeSet::from(["Level".to_string()]),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        if record.class_name.as_deref() == Some("Level") {
            levels.insert(id);
        }
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        if elements.contains_key(&id) {
            held.insert(
                id,
                references(graph)
                    .into_iter()
                    .filter(|(_, named)| *named != id)
                    .map(|(path, named)| (paths.number(&path), named))
                    .collect(),
            );
        }
        Ok(())
    })?;
    let owned = paths.number("(owner in the element table)");
    for record in rvt::elem_table::parse_records(&mut rf)? {
        let id = u64::from(record.id_secondary);
        if let (true, Some(owner)) = (elements.contains_key(&id), record.owner_id) {
            held.entry(id).or_default().push((owned, u64::from(owner)));
        }
    }
    println!("levels {} records read {}", levels.len(), held.len());

    // What those name, and on through the records that place other elements.
    let mut classes: BTreeMap<u64, String> = BTreeMap::new();
    let mut ends: BTreeMap<u64, Ends> = BTreeMap::new();
    let mut asked: BTreeSet<u64> = levels.clone();
    let mut wanted: BTreeSet<u64> = held
        .values()
        .flatten()
        .map(|(_, named)| *named)
        .filter(|named| !asked.contains(named))
        .collect();
    let mut further: BTreeMap<u64, Vec<(u32, u64)>> = BTreeMap::new();
    for step in 1..=STEPS {
        asked.extend(&wanted);
        let options = Options {
            selected_ids: std::mem::take(&mut wanted),
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        if options.selected_ids.is_empty() {
            break;
        }
        extract_graphs(&mut rf, &options, |record| {
            let id = record.identity.element_id;
            let class = record.class_name.clone().unwrap_or_else(|| "?".into());
            let through = THROUGH.contains(&class.as_str());
            classes.insert(id, class);
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            let named = references(graph);
            let mut found = Ends::new();
            for (path, level) in named.iter().filter(|(_, named)| levels.contains(named)) {
                found.entry(paths.number(path)).or_default().insert(*level);
            }
            if found.is_empty() && through && step < STEPS {
                let on: Vec<(u32, u64)> = named
                    .iter()
                    .filter(|(_, named)| *named != id && !elements.contains_key(named))
                    .map(|(path, named)| (paths.number(path), *named))
                    .collect();
                wanted.extend(
                    on.iter()
                        .map(|(_, named)| *named)
                        .filter(|named| !asked.contains(named)),
                );
                further.insert(id, on);
            }
            ends.insert(id, found);
            Ok(())
        })?;
        println!("step {step} records read {}", classes.len());
    }

    // Score each path.
    let class_of = |id: &u64| classes.get(id).map_or("?", String::as_str);
    #[derive(Default)]
    struct Score {
        unknown: usize,
        unknown_several: usize,
        same: usize,
        other: usize,
        several: usize,
    }
    let mut scores: BTreeMap<(&str, String), Score> = BTreeMap::new();
    let mut reached: BTreeMap<&str, usize> = BTreeMap::new();
    for (id, (class, level)) in &elements {
        let mut by_path: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();
        for (path, named) in held.get(id).into_iter().flatten() {
            let first = &paths.names[*path as usize];
            if levels.contains(named) {
                by_path.entry(first.clone()).or_default().insert(*named);
                continue;
            }
            // Every record reached, with the path to it.
            let mut open = vec![(first.clone(), *named, 1)];
            let mut seen: BTreeSet<u64> = BTreeSet::from([*id, *named]);
            while let Some((path, record, steps)) = open.pop() {
                let path = format!("{path} > {}", class_of(&record));
                for (end, found) in ends.get(&record).into_iter().flatten() {
                    by_path
                        .entry(format!("{path}: {}", paths.names[*end as usize]))
                        .or_default()
                        .extend(found);
                }
                for (member, next) in further.get(&record).into_iter().flatten() {
                    if steps < STEPS && seen.insert(*next) {
                        let member = &paths.names[*member as usize];
                        open.push((format!("{path}: {member}"), *next, steps + 1));
                    }
                }
            }
        }
        if level.is_none() && !by_path.is_empty() {
            *reached.entry(class.as_str()).or_default() += 1;
        }
        for (path, found) in by_path {
            let score = scores.entry((class.as_str(), path)).or_default();
            match (level, found.len()) {
                (None, 1) => score.unknown += 1,
                (None, _) => score.unknown_several += 1,
                (Some(level), 1) if found.contains(level) => score.same += 1,
                (Some(_), 1) => score.other += 1,
                (Some(_), _) => score.several += 1,
            }
        }
    }
    for (class, count) in &without {
        println!(
            "class {class} without a Level {count} of them a path reaches one {} with a Level {}",
            reached.get(class.as_str()).copied().unwrap_or(0),
            known.get(class).copied().unwrap_or(0),
        );
        let mut found: Vec<(&String, &Score)> = scores
            .iter()
            .filter(|((of, _), score)| of == class && score.unknown + score.unknown_several > 0)
            .map(|((_, path), score)| (path, score))
            .collect();
        found.sort_by_key(|(path, score)| {
            (std::cmp::Reverse(score.unknown), score.other, path.len())
        });
        for (path, score) in found.into_iter().take(PATHS_PER_CLASS) {
            println!(
                "path {class} unknown={} unknown-several={} same={} other={} several={} {path}",
                score.unknown, score.unknown_several, score.same, score.other, score.several,
            );
        }
    }
    Ok(())
}
