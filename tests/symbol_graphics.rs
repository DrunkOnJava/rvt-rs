//! #2288: a family symbol's saved graphics, read per symbol, with a nested
//! instance kept as its symbol and transform.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`'s as-built office. The counts are this
//! reader's own on that file. The walk itself was compared with the sheet
//! printer `rvt-prt`'s, primitive by primitive, on Snowdon Towers' seven
//! models (#2288); that comparison needs `rvt-prt` and is not re-run here.
//! Skips when the model is absent.

use rvt::RevitFile;
use rvt::research::symbol_graphics::{self, PrimitiveKind};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The office's family instances whose saved graphics name a symbol.
const PLACED: usize = 16_400;
/// The symbols they place.
const SYMBOLS: usize = 1_389;
/// Those and the symbols they nest.
const READ: usize = 1_406;
/// Lines, arcs, ellipses, solids and nested instances over every symbol read.
const PRIMITIVES: [usize; 5] = [33_284, 1_545, 20, 3_141, 166];

fn office() -> Option<PathBuf> {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return None;
    };
    let path = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    if !path.exists() {
        eprintln!("skipping: {} is absent", path.display());
        return None;
    }
    Some(path)
}

#[test]
fn office_symbols_are_read_with_their_nested_symbols() {
    let Some(path) = office() else {
        return;
    };
    let mut file = RevitFile::open(&path).expect("open the office");
    let placed = symbol_graphics::placements(&mut file).expect("placements");
    let symbols: BTreeSet<u64> = placed.values().map(|(symbol, _)| *symbol).collect();
    let graphics = symbol_graphics::read(&mut file, &symbols).expect("symbol graphics");
    let count = |kind: PrimitiveKind| {
        graphics
            .values()
            .flat_map(|symbol| &symbol.primitives)
            .filter(|primitive| primitive.kind == kind)
            .count()
    };
    let (lines, arcs, ellipses, solids, nested) = (
        count(PrimitiveKind::Line),
        count(PrimitiveKind::Arc),
        count(PrimitiveKind::Ellipse),
        count(PrimitiveKind::Solid),
        count(PrimitiveKind::Instance),
    );
    eprintln!(
        "instances {} symbols {} read {} lines {lines} arcs {arcs} ellipses {ellipses} solids {solids} nested {nested}",
        placed.len(),
        symbols.len(),
        graphics.len()
    );
    assert_eq!(placed.len(), PLACED, "family instances with a symbol");
    assert_eq!(symbols.len(), SYMBOLS, "symbols they place");
    assert!(
        symbols.iter().all(|symbol| graphics.contains_key(symbol)),
        "every placed symbol is read"
    );
    assert_eq!(graphics.len(), READ, "with the symbols they nest");
    assert_eq!(
        [lines, arcs, ellipses, solids, nested],
        PRIMITIVES,
        "lines, arcs, ellipses, solids and nested instances"
    );
    for (id, symbol) in &graphics {
        for primitive in &symbol.primitives {
            assert!((primitive.chain as usize) < symbol.chains.len(), "{id}");
            if let Some(instance) = primitive.instance {
                assert!(
                    graphics.contains_key(&instance.symbol),
                    "symbol {id} nests {}, which is read",
                    instance.symbol
                );
            }
            let [start, end] = primitive.points;
            assert!(start <= end && end as usize <= symbol.points.len());
            let [start, end] = primitive.faces;
            assert!(start <= end && end as usize <= symbol.faces.len());
        }
        for triangle in &symbol.triangles {
            assert!(
                triangle
                    .iter()
                    .all(|&v| (v as usize) < symbol.vertices.len())
            );
        }
        for chain in &symbol.chains {
            assert!(
                chain
                    .iter()
                    .all(|&c| (c as usize) < symbol.conditions.len())
            );
        }
    }
}
