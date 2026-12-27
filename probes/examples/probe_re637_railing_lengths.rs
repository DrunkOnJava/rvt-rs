//! RE-637 (#1016, W7): the length a railing's symbol stores.
//!
//! FACT under test: a `BaseRailing` record names its symbol
//! (`m_baseRailingSymbolId`), a `BaseRailingSym` whose `m_approxLength` is
//! Revit's `Qto_RailingBaseQuantities.Length`, and that symbol names the
//! railing back (`m_baseRailingId`).
//!
//! Output, lengths in feet:
//!   railing <id> <length or -> stair <id or -> back <true|false|->
//! per railing record, then one line of totals. ElementIds and numbers only.
//!
//! Usage: probe_re637_railing_lengths <file.rvt>

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};

fn id_of(value: &serde_json::Value, name: &str) -> Option<u64> {
    let id = value.get(name)?.get("m_id")?;
    let id = id.get("m_id64").or_else(|| id.get("m_id")).unwrap_or(id);
    id.as_i64().and_then(|id| u64::try_from(id).ok())
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_re637_railing_lengths <file.rvt>"))?;
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let options = Options {
        selected_classes: ["BaseRailing", "BaseRailingSym"]
            .into_iter()
            .map(str::to_string)
            .collect::<BTreeSet<_>>(),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut records = [0usize; 2];
    let mut railings: BTreeMap<u64, (Option<u64>, Option<u64>)> = BTreeMap::new();
    let mut symbols: BTreeMap<u64, (Option<u64>, Option<f64>)> = BTreeMap::new();
    native_document::extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let symbol = record.class_name.as_deref() == Some("BaseRailingSym");
        records[usize::from(symbol)] += 1;
        let Some(root) = record.graph.as_ref().and_then(|g| g.objects.first()) else {
            return Ok(());
        };
        let fields = serde_json::to_value(&root.fields)?;
        if symbol {
            let length = fields.get("m_approxLength").and_then(|v| v.as_f64());
            symbols.insert(id, (id_of(&fields, "m_baseRailingId"), length));
        } else {
            let names = id_of(&fields, "m_baseRailingSymbolId");
            railings.insert(id, (names, id_of(&fields, "m_stairsId")));
        }
        Ok(())
    })?;
    let mut lengths = 0;
    for (id, (symbol, stair)) in &railings {
        let symbol = symbol.and_then(|symbol| symbols.get(&symbol));
        let back = symbol.map(|(of, _)| *of == Some(*id));
        let length = symbol.and_then(|(_, length)| *length);
        lengths += usize::from(back == Some(true) && length.is_some_and(|l| l > 0.0));
        let text = |v: Option<String>| v.unwrap_or_else(|| "-".into());
        println!(
            "railing {id} {} stair {} back {}",
            text(length.map(|l| l.to_string())),
            text(stair.map(|s| s.to_string())),
            text(back.map(|b| b.to_string())),
        );
    }
    println!(
        "release {version} records {} symbols {} railings read {} symbols read {} with a length {lengths}",
        records[0],
        records[1],
        railings.len(),
        symbols.len(),
    );
    Ok(())
}
