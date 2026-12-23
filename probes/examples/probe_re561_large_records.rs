//! RE-561: the native records that hold more values than a reader allows are lost whole.
//!
//! FACT: an element's native record holds the history of what cut it, so a member with many
//! bolt holes can have several hundred thousand values. A reader that stops at 100,000 loses
//! the whole record: its structural usage, its location line and its rotation with it.
//!
//! For each limit, the first of them the one readers take when they set none, it reads every
//! element record of the file, and prints how many records that limit refuses, by class, with
//! the length of the shortest, how long the read took and how many values the largest record
//! read has:
//!
//! ```text
//! limit <values|default> records <n> refused <n> largest <values> seconds <s>
//!   refused <n> <class>, from <bytes> bytes
//! ```
//!
//! Counts and class names only, so it can run on a file that can't be shared.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re561_large_records -- model.rvt [--large-model]
//! ```

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use std::collections::BTreeMap;
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(path) = args.iter().find(|arg| !arg.starts_with("--")) else {
        anyhow::bail!("usage: probe_re561_large_records MODEL.rvt [--large-model]");
    };
    let large = args.iter().any(|arg| arg == "--large-model");
    // One more than the default, which a reader that sets no limit doesn't take as it stands.
    for limit in [None, Some(100_001), Some(1_000_000), Some(8_000_000)] {
        let mut rf = RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, large))?;
        let start = Instant::now();
        let mut refused: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let mut records = 0usize;
        let limit_of = |default| limit.unwrap_or(default);
        let options = Options {
            max_graph_values: limit_of(Options::default().max_graph_values),
            max_graph_objects: limit_of(Options::default().max_graph_objects),
            releases: NATIVE_RELEASES,
            index_records: false,
            ..Options::default()
        };
        let summary = extract_graphs(&mut rf, &options, |record| {
            records += 1;
            let over = record
                .diagnostic
                .as_deref()
                .is_some_and(|text| text.contains("budget exceeded"));
            if over {
                let class = record.class_name.clone().unwrap_or_default();
                let bytes = record.source.body_bytes;
                let (count, least) = refused.entry(class).or_insert((0, bytes));
                *count += 1;
                *least = bytes.min(*least);
            }
            Ok(())
        })?;
        println!(
            "limit {} records {records} refused {} largest {} seconds {:.1}",
            limit.map_or("default".to_string(), |limit| limit.to_string()),
            refused.values().map(|(count, _)| count).sum::<usize>(),
            summary.max_graph_values_observed,
            start.elapsed().as_secs_f64()
        );
        for (class, (count, bytes)) in &refused {
            println!("  refused {count} {class}, from {bytes} bytes");
        }
    }
    Ok(())
}
