//! #2230 (probe): the tag-drift table, every class of `Formats/Latest` with its
//! serialization tag in each release, read by the crate's schema grammar
//! (`RevitFile::schema_classes`, #154) over the whole stream.
//!
//! The table this replaces (`examples/tag_drift.rs`) kept a name only when the
//! 16-bit word after it had bit 15 set, and only in the first 64 KB of each
//! stream: of the 52 classes it showed in 2016 and not in 2026, 50 are in the
//! 2026 family's schema (#2230). A class's tag is its definition ordinal, which
//! the grammar counts; it is not a word after the name.
//!
//! FACT under test: every release's schema parses to its end
//! (`SchemaClasses::stopped` is `None`), so every class of every release is in
//! the table. A release whose parse stops early is refused: the run fails and
//! says which, rather than writing a partial column.
//!
//! Usage (one file per release, any kind: a family's schema is its release's,
//! byte for byte, #2230):
//!   probe_2230_tag_drift FILE... > docs/data/tag-drift-2016-2026.csv
//! It prints the CSV (`class_name` then one column per Revit release, ascending,
//! each cell the tag as `0x%04x` or blank) on stdout, and one summary line per
//! file on stderr. A name defined more than once in a release keeps its first
//! tag, and the summary counts the others. A name with a comma or a quote (a
//! C++ template such as `std::pair< unsigned int, ...>`) is quoted, RFC 4180.

use rvt::RevitFile;
use std::collections::BTreeMap;

fn main() -> rvt::Result<()> {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: probe_2230_tag_drift FILE...");
        std::process::exit(2);
    }
    let mut columns: BTreeMap<u32, BTreeMap<String, u16>> = BTreeMap::new();
    let mut refused = false;
    for path in &paths {
        let mut rf = RevitFile::open(path)?;
        let version = rf.basic_file_info()?.version;
        let schema = rf.schema_classes()?;
        let mut tags = BTreeMap::new();
        let mut repeated = 0usize;
        for class in &schema.classes {
            if tags.contains_key(&class.name) {
                repeated += 1;
            } else {
                tags.insert(class.name.clone(), class.tag);
            }
        }
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        eprintln!(
            "{name}: Revit {version}, {} classes ({} names, {repeated} repeated), parsed {} bytes, stopped {:?}",
            schema.classes.len(),
            tags.len(),
            schema.parsed_bytes,
            schema.stopped
        );
        if schema.stopped.is_some() {
            refused = true;
            continue;
        }
        if columns.insert(version, tags).is_some() {
            eprintln!("Revit {version} given twice; the later file is kept");
        }
    }
    if refused {
        eprintln!(
            "refused: a release's schema did not parse to its end, so its column would be partial"
        );
        std::process::exit(1);
    }
    let names: std::collections::BTreeSet<&String> =
        columns.values().flat_map(|tags| tags.keys()).collect();
    let header: Vec<String> = columns.keys().map(u32::to_string).collect();
    println!("class_name,{}", header.join(","));
    for name in names {
        let cells: Vec<String> = columns
            .values()
            .map(|tags| {
                tags.get(name)
                    .map_or_else(String::new, |tag| format!("0x{tag:04x}"))
            })
            .collect();
        let name = if name.contains([',', '"']) {
            format!("\"{}\"", name.replace('"', "\"\""))
        } else {
            name.clone()
        };
        println!("{name},{}", cells.join(","));
    }
    Ok(())
}
