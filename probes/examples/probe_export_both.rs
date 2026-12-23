//! Scratch: one export of a model as IFC and as GLB, with how long each step took.
use rvt::RevitFile;
use rvt::ifc::gltf::{build_gltf, write_glb};
use rvt::ifc::{ExportOptions, run_export, write_step};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [model, ifc, glb] = args.as_slice() else {
        anyhow::bail!("usage: probe_export_both MODEL.rvt OUT.ifc OUT.glb");
    };
    let start = Instant::now();
    let mut rf = RevitFile::open_with_limits(model, rvt::cli::open_limits(None, None, false))?;
    let run = run_export(&mut rf, &ExportOptions::default())?;
    let read = start.elapsed();
    let start = Instant::now();
    let step = write_step(&run.model);
    std::fs::write(ifc, &step)?;
    let wrote = start.elapsed();
    let start = Instant::now();
    let (document, binary) = build_gltf(&run.model);
    let mut out = Vec::new();
    write_glb(&document, &binary, &mut out);
    std::fs::write(glb, &out)?;
    println!(
        "read {:.1} s; IFC {} bytes in {:.1} s; GLB {} bytes in {:.1} s, {} meshes, {} buffer views",
        read.as_secs_f64(),
        step.len(),
        wrote.as_secs_f64(),
        out.len(),
        start.elapsed().as_secs_f64(),
        document.meshes.len(),
        document.buffer_views.len()
    );
    Ok(())
}
