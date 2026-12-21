//! #2288: the saved graphics of family symbols, as
//! `rvt::research::symbol_graphics` reads them, as JSON on stdout:
//! `{symbol id: SymbolGraphics}` for the symbols named in IDS_FILE (one id a
//! line) and every symbol they nest. With `-` for IDS_FILE, the symbols
//! the file's family instances place (`symbol_graphics::placements`).
//!
//! ```bash
//! cargo run --profile ci -p rvt-probes --example probe_2288_symbol_graphics -- project.rvt ids.txt
//! ```

use rvt::RevitFile;
use rvt::research::symbol_graphics;
use std::collections::BTreeSet;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(path), Some(ids)) = (args.next(), args.next()) else {
        anyhow::bail!("usage: probe_2288_symbol_graphics <file.rvt> <ids file>");
    };
    let mut file = RevitFile::open(&path)?;
    let symbols = if ids == "-" {
        let placed = symbol_graphics::placements(&mut file)?;
        eprintln!("instances placed {}", placed.len());
        placed.values().map(|(symbol, _)| *symbol).collect()
    } else {
        std::fs::read_to_string(ids)?
            .split_whitespace()
            .map(str::parse::<u64>)
            .collect::<Result<BTreeSet<_>, _>>()?
    };
    let graphics = symbol_graphics::read(&mut file, &symbols)?;
    let unread_symbols = symbols
        .iter()
        .filter(|id| !graphics.contains_key(id))
        .count();
    eprintln!(
        "symbols asked {} read {} (with nested) not read {}",
        symbols.len(),
        graphics.len(),
        unread_symbols
    );
    serde_json::to_writer(std::io::stdout().lock(), &graphics)?;
    Ok(())
}
