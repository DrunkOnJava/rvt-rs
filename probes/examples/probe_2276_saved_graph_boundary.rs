//! #2276: the smallest Saved graph value limit at which the saved-mesh attach
//! is the default one, on a model whose largest graph the attach reads moved.
//!
//! FACT under test: `tests/saved_mesh_limits.rs` holds the 2023 structural
//! sample at a limit one under its largest read graph (some bodies refused) and
//! at that graph's size (the default attach, model and report). Drawing more
//! framing from saved meshes reads more graphs, so that size can grow. This
//! finds it: a binary search for the smallest limit whose attach (report and
//! complete model, on the Scaffold body the tests use) equals the default's,
//! then the report one under it, then the whole default export's `replaced`
//! count at both limits and whether the export at the limit is the default's.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2276_saved_graph_boundary -- MODEL.rvt

use std::num::NonZeroUsize;

use rvt::RevitFile;
use rvt::control::WalkerControl;
use rvt::ifc::saved_meshes::{
    SavedMeshLimits, SavedMeshReport, SavedMeshScope, attach_scoped_with_limits_and_control,
};
use rvt::ifc::{
    ExportNote, ExportOptions, ExportQualityMode, IfcModel, SavedMeshChoice, run_export,
};

fn attach(
    file: &mut RevitFile,
    body: &IfcModel,
    limits: SavedMeshLimits,
) -> (Vec<u8>, SavedMeshReport) {
    let mut model = body.clone();
    let report = attach_scoped_with_limits_and_control(
        file,
        &mut model,
        SavedMeshScope::All,
        limits,
        &WalkerControl::default(),
    )
    .expect("attach");
    (serde_json::to_vec(&model).unwrap(), report)
}

fn limit(values: usize) -> SavedMeshLimits {
    SavedMeshLimits::default().with_max_graph_values(NonZeroUsize::new(values).unwrap())
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("MODEL.rvt");
    let mut file = RevitFile::open(&path)?;
    let body = run_export(
        &mut file,
        &ExportOptions::default()
            .with_mode(ExportQualityMode::Scaffold)
            .with_saved_meshes(SavedMeshChoice::Off),
    )?
    .model;
    let default = attach(&mut file, &body, SavedMeshLimits::default());
    println!("default {:?}", default.1);
    // Admitting is monotone in the limit: a graph is read whole when it holds
    // no more values than the limit.
    let (mut lo, mut hi) = (1usize, 1_000_000usize);
    assert!(
        attach(&mut file, &body, limit(hi)) == default,
        "the default limit is 1,000,000"
    );
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if attach(&mut file, &body, limit(mid)) == default {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    println!("boundary {lo}");
    let under = attach(&mut file, &body, limit(lo - 1));
    println!("under {} {:?}", lo - 1, under.1);
    let old = attach(&mut file, &body, limit(20_292));
    println!("at 20292 {:?}", old.1);

    let replaced = |options: &ExportOptions| -> anyhow::Result<(Option<usize>, Vec<u8>)> {
        let mut file = RevitFile::open(&path)?;
        let run = run_export(&mut file, options)?;
        let replaced = run.notes.iter().find_map(|note| match note {
            ExportNote::SavedMeshes { replaced, .. } => Some(*replaced),
            _ => None,
        });
        Ok((replaced, serde_json::to_vec(&run.model).unwrap()))
    };
    let whole = ExportOptions::default();
    let whole_default = replaced(&whole)?;
    let whole_at = replaced(&whole.clone().with_saved_mesh_limits(limit(lo)))?;
    let whole_under = replaced(&whole.clone().with_saved_mesh_limits(limit(lo - 1)))?;
    println!(
        "export replaced: default {:?}, at {lo} {:?}, under {:?}; at {lo} is the default model: {}",
        whole_default.0,
        whole_at.0,
        whole_under.0,
        whole_at.1 == whole_default.1
    );
    Ok(())
}
