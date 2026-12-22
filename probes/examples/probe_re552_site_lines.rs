//! RE-552 FACT: the saved graphics of a family instance of Revit's Site category can hold
//! model lines, such as the markings of a parking space or a running track, and
//! `ExportOptions::with_site_lines` writes them as the element's `FootPrint`.
//!
//! It exports the file with that option on and counts what it wrote:
//!
//! - `site elements <n>`, the elements of the category with an element record;
//! - `with lines <n> curves <n> lines <n> arcs <n> circles <n> colours <n>`, over the elements
//!   that got a `FootPrint`. A circle is a curve of two arcs that ends where it starts.
//!
//! Counts only: no names or ElementIds, so what it prints of a private model can be shared.
//! Revit writes these curves only with "Export 2D plan view elements" on, so an export without
//! them says nothing about a file.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re552_site_lines -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::ifc::entities::CurveSegment;
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export};
use rvt::research::partition_schema_mvp::recover_partition_schema_mvp;
use rvt::walker::WalkerLimits;

/// Whether a curve ends where it starts, within a millionth of a foot.
fn closed(points: &[(f64, f64)]) -> bool {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1) < 1e-6,
        _ => false,
    }
}

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re552_site_lines MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let release = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, release, WalkerLimits::default())?;
    let site = decoded.products.iter().filter(|e| e.class == "Site");
    println!("release {release}");
    println!("site elements {}", site.count());
    let options = ExportOptions::default()
        .with_saved_meshes(SavedMeshChoice::All)
        .with_site_lines(true);
    let model = run_export(&mut rf, &options)?.model;
    let (mut curves, mut lines, mut arcs, mut circles, mut colours) = (0, 0, 0, 0, 0);
    for footprint in model.site_footprints.values().flatten() {
        colours += 1;
        for curve in &footprint.curves {
            curves += 1;
            match curve.segments.as_slice() {
                [CurveSegment::Line(_)] => lines += 1,
                [CurveSegment::Arc(_)] => arcs += 1,
                [CurveSegment::Arc(_), CurveSegment::Arc(_)] if closed(&curve.points) => {
                    circles += 1
                }
                _ => {}
            }
        }
    }
    println!(
        "with lines {} curves {curves} lines {lines} arcs {arcs} circles {circles} colours {colours}",
        model.site_footprints.len()
    );
    Ok(())
}
