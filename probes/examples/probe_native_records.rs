//! Print native records by ElementId or class: every object of a record's graph, its
//! class and its fields as JSON, and what each names by ElementId.
//!
//! It states no FACT of its own: it is for reading one element of a file while looking
//! for one. Built for this machine by `probe-binaries.yml` it takes a second or two on a
//! sample.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_native_records -- model.rvt 172987 354339
//! cargo run --release -p rvt-probes --example probe_native_records -- model.rvt --class JoistSystem --limit 2
//! ```
//!
//! With `--drawing` it prints the elements' saved drawings, which have records of their own.
//!
//! - `record <id> <class> <status>`, then for each object `  <class> <fields as JSON>`;
//! - `  names <member> <id> <class of that record>`, one for each ElementId the record
//!   holds.
//!
//! It prints what the file says, names included, so its output stays with the file.

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};

fn id_of(value: &Fv) -> Option<i64> {
    let id = value.get("m_id")?;
    id.get("m_id64").or_else(|| id.get("m_id"))?.as_i64()
}

fn names(value: &Fv, path: &mut String, out: &mut Vec<(String, i64)>) {
    if let Some(id) = id_of(value) {
        if id != 0 && id != -1 {
            out.push((path.clone(), id));
        }
        return;
    }
    let length = path.len();
    match value {
        Fv::Object(fields) => {
            for (name, value) in fields.iter() {
                path.push('.');
                path.push_str(name);
                names(value, path, out);
                path.truncate(length);
            }
        }
        Fv::Array(items) => {
            path.push_str("[]");
            for value in items.iter() {
                names(value, path, out);
            }
            path.truncate(length);
        }
        _ => {}
    }
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!(
            "usage: probe_native_records MODEL.rvt [ID ...] [--class NAME] [--limit N] [--drawing]"
        );
    };
    let mut ids: BTreeSet<u64> = BTreeSet::new();
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    let mut limit = usize::MAX;
    let mut channel = 102;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--class" => wanted.extend(args.next()),
            "--drawing" => channel = 103,
            "--limit" => limit = args.next().and_then(|n| n.parse().ok()).unwrap_or(limit),
            id => {
                ids.insert(id.parse()?);
            }
        }
    }
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let options = |ids: BTreeSet<u64>, classes: BTreeSet<String>| Options {
        selected_ids: ids,
        selected_classes: classes,
        releases: NATIVE_RELEASES,
        channels: [channel].into(),
        ..Options::default()
    };
    type Held = (String, Vec<String>, Vec<(String, i64)>);
    let mut records: Vec<(u64, Held)> = Vec::new();
    extract_graphs(&mut rf, &options(ids.clone(), wanted.clone()), |record| {
        let id = record.identity.element_id;
        let class = record.class_name.clone().unwrap_or_else(|| "?".into());
        if records.len() >= limit || !(ids.contains(&id) || wanted.contains(&class)) {
            return Ok(());
        }
        let mut objects = Vec::new();
        let mut named = Vec::new();
        for object in record.graph.iter().flat_map(|graph| &graph.objects) {
            objects.push(format!("{} {}", object.class_name, object.fields.to_json()));
            names(&object.fields, &mut object.class_name.clone(), &mut named);
        }
        let status = record.diagnostic.as_deref().unwrap_or(&record.status);
        records.push((id, (format!("{class} {status}"), objects, named)));
        Ok(())
    })?;
    let others: BTreeSet<u64> = records
        .iter()
        .flat_map(|(_, (_, _, named))| named.iter())
        .filter_map(|(_, id)| u64::try_from(*id).ok())
        .collect();
    let mut classes: BTreeMap<u64, String> = BTreeMap::new();
    if !others.is_empty() {
        let options = Options {
            graph_classes: Some(BTreeSet::new()),
            channels: [102].into(),
            ..options(others, BTreeSet::new())
        };
        extract_graphs(&mut rf, &options, |record| {
            classes.insert(
                record.identity.element_id,
                record.class_name.clone().unwrap_or_else(|| "?".into()),
            );
            Ok(())
        })?;
    }
    for (id, (head, objects, named)) in &records {
        println!("record {id} {head}");
        for object in objects {
            println!("  {object}");
        }
        for (path, other) in named {
            let class = u64::try_from(*other)
                .ok()
                .and_then(|other| classes.get(&other))
                .map_or("-", String::as_str);
            println!("  names {path} {other} {class}");
        }
    }
    for stream in rf.unread_streams() {
        eprintln!("not read: {stream}");
    }
    Ok(())
}
