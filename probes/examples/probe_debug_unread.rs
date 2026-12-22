//! Throwaway: why a family instance's graphics aren't read whole. Counts by message.
use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_saved_scene::extract_at_detail;

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let mut ids: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["FamilyInstance".to_string()]),
        graph_fields: Some(|_| Some(&[])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        ids.insert(record.identity.element_id);
        Ok(())
    })?;
    let ids: Vec<u64> = ids.into_iter().collect();
    let mut messages: BTreeMap<String, (usize, u64)> = BTreeMap::new();
    let mut whole = 0;
    for chunk in ids.chunks(1500) {
        let options = Options {
            selected_ids: chunk.iter().copied().collect(),
            max_graph_values: 1_000_000,
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        for element in extract_at_detail(&mut rf, &options, 3)?.elements {
            let mut seen: BTreeSet<String> = BTreeSet::new();
            for message in &element.meshes.diagnostics {
                let text: String = message
                    .chars()
                    .map(|c| if c.is_ascii_digit() { '#' } else { c })
                    .collect();
                let mut short = String::new();
                for c in text.chars() {
                    if !(c == '#' && short.ends_with('#')) {
                        short.push(c);
                    }
                }
                seen.insert(short.chars().take(160).collect());
            }
            if seen.is_empty() {
                whole += 1;
            } else {
                let all: Vec<&str> = seen.iter().map(String::as_str).collect();
                println!("unread\t{}\t{}", element.id, all.join(" ;; "));
            }
            for message in seen {
                let entry = messages.entry(message).or_insert((0, element.id));
                entry.0 += 1;
            }
        }
    }
    println!("instances {} without a message {whole}", ids.len());
    for (message, (count, first)) in messages {
        println!("{count}\t{first}\t{message}");
    }
    Ok(())
}
