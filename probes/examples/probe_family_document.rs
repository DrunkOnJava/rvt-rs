//! The records of loaded families' own documents (RE-204, RE-318), each with its class and
//! its objects as JSON, in the form `probe_native_records` prints a project's records in.
//! Only counts of a held-out model may be published: this prints names.
//!
//! Output:
//!   family <id> records=<n> <class:count, ...>
//!   record <id> <class> complete_bounded_graph
//!     <object class> <fields as JSON>
//!
//! Usage:
//!   probe_family_document MODEL.rvt FAMILY_ID [--class NAME ...]

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::NATIVE_RELEASES;
use rvt::research::native_family_forms::family_records_in;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: MODEL.rvt FAMILY_ID [--class NAME ...]";
    let path = args.next().expect(usage);
    let mut families: BTreeSet<u64> = BTreeSet::new();
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    while let Some(arg) = args.next() {
        if arg == "--class" {
            wanted.extend(args.next());
        } else {
            families.insert(arg.parse().expect(usage));
        }
    }
    let mut rf = RevitFile::open(&path)?;
    let found = family_records_in(&mut rf, &families, &wanted, &NATIVE_RELEASES, None)?;
    for family in &families {
        let records = found.get(family).map_or(&[][..], Vec::as_slice);
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, graph) in records {
            let class = graph.objects.first().map_or("-", |o| o.class_name.as_str());
            *classes.entry(class).or_default() += 1;
        }
        let census: Vec<String> = classes.iter().map(|(c, n)| format!("{c}:{n}")).collect();
        println!(
            "family {family} records={} {}",
            records.len(),
            census.join(",")
        );
        for (id, graph) in records {
            let class = graph.objects.first().map_or("-", |o| o.class_name.as_str());
            println!("record {id} {class} complete_bounded_graph");
            for object in &graph.objects {
                let fields = serde_json::to_string(&object.fields)?;
                println!("  {} {fields}", object.class_name);
            }
        }
    }
    Ok(())
}
