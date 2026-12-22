//! RE-556: the shape a door's or window's family cuts out of its wall.
//!
//! FACT: a family symbol that cuts no loop holds the solid it cuts
//! (`FamilySymbol.m_complexCutGeoms`, RE-225), and Revit's IFC4 export writes that solid,
//! placed by the instance's own transform, as the body of the `IfcOpeningElement`. Its
//! box is what rvt-rs cut, and a sloped sill or a step makes the solid smaller.
//!
//! One JSON object per line for each door and window of the model whose symbol cuts a
//! solid: `id`, `symbol`, the `transform` (its axes, then its origin), `flips`, `host`,
//! and `solids`, each a list of faces with `vertices` in the symbol's coordinates (feet)
//! and `triangles`. `tools/re/opening_solids_vs_ifc.py` places them and compares them
//! with the openings Revit's export fills with the same doors and windows.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re556_opening_solids -- \
//!     MODEL.rvt > openings.jsonl

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::native_saved_mesh::{face, pointer};
use rvt::research::native_symbol_cuts::instance_cuts_and_symbols;
use rvt::research::partition_schema_mvp as mvp;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let recovered =
        mvp::recover_partition_schema_mvp(&mut rf, version, rvt::walker::WalkerLimits::default())?;
    let instances: BTreeSet<u64> = recovered
        .doors
        .iter()
        .chain(&recovered.windows)
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let cuts = instance_cuts_and_symbols(&mut rf, &instances)?;
    let mut solids: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
    let mut unread: BTreeMap<String, usize> = BTreeMap::new();
    let options = Options {
        selected_ids: cuts.drawn_by.values().copied().collect(),
        ..Options::default()
    };
    native_document::extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let Some(listed) = graph
            .objects
            .first()
            .and_then(|root| root.fields.get("m_complexCutGeoms"))
            .and_then(|value| value.as_array())
        else {
            return Ok(());
        };
        let mut found = Vec::new();
        for solid in listed {
            let Some(index) = pointer(graph, 0, solid)? else {
                continue;
            };
            let geometry = &graph.objects[index];
            let mut faces = Vec::new();
            for item in geometry
                .fields
                .get("m_pFaces")
                .and_then(|value| value.as_array())
                .into_iter()
                .flatten()
            {
                let Some(at) = pointer(graph, index, item)? else {
                    continue;
                };
                match face(graph, at) {
                    Ok(Some(mesh)) => faces.push(json!({
                        "vertices": mesh.vertices,
                        "triangles": mesh.triangles,
                    })),
                    Ok(None) => *unread.entry("a face with no boundary".into()).or_default() += 1,
                    Err(error) => *unread.entry(error.to_string()).or_default() += 1,
                }
            }
            found.push(Value::Array(faces));
        }
        if !found.is_empty() {
            solids.insert(record.identity.element_id, found);
        }
        Ok(())
    })?;
    let mut rows = 0;
    for id in &instances {
        let Some(symbol) = cuts.drawn_by.get(id) else {
            continue;
        };
        let (Some(found), Some(transform)) = (solids.get(symbol), cuts.transforms.get(id)) else {
            continue;
        };
        println!(
            "{}",
            json!({
                "id": id,
                "symbol": symbol,
                "loop": cuts.loops.contains_key(id),
                "host": cuts.hosts.get(id),
                "flips": cuts.flips.get(id),
                "transform": [transform.axes[0], transform.axes[1], transform.axes[2], transform.origin],
                "solids": found,
            })
        );
        rows += 1;
    }
    eprintln!(
        "Revit {version}: {} doors and windows, {} with a cut loop, {rows} with a cut solid; faces not read: {unread:?}",
        instances.len(),
        cuts.loops.len()
    );
    Ok(())
}
