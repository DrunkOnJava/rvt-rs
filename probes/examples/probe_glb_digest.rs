//! The GLB `rvt-gltf` writes for a model, as one digest and a few counts.
//!
//! FACT under test: a change that moves the walk the glTF writer draws from
//! leaves the file it writes alone. Measure hashes each IFC and not each GLB, so
//! this prints the digest of the whole GLB, run on both sides of such a change
//! (#2320 moved the walk into `rvt::ifc::element_meshes`, openings and all).
//!
//! Output: `glb <sha256> bytes=<n> nodes=<n> meshes=<n> not_cut=<n>`
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_glb_digest -- MODEL.rvt

use rvt::RevitFile;
use rvt::ifc::gltf::{bodies_not_cut, build_gltf, write_glb};
use rvt::ifc::{ExportOptions, run_export};
use sha2::{Digest, Sha256};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let model = run_export(&mut rf, &ExportOptions::default())?.model;
    let (document, bin) = build_gltf(&model);
    let mut glb = Vec::new();
    write_glb(&document, &bin, &mut glb);
    let digest: String = Sha256::digest(&glb)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    println!(
        "glb {digest} bytes={} nodes={} meshes={} not_cut={}",
        glb.len(),
        document.nodes.len(),
        document.meshes.len(),
        bodies_not_cut(&document)
    );
    Ok(())
}
