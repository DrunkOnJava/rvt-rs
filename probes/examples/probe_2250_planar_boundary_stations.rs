// Observe Saved carrier topology for public issue #2250.
use anyhow::{Context, Result, ensure};
use rvt::research::{native_document::Options, native_saved_scene};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = std::path::PathBuf::from(args.next().context("expected a local RVT")?);
    // Scratch (never lands): Measure passes only the model, so default to no mesh
    // output and the public RE1 Mechanical carrier #2250 names.
    let output = args.next().unwrap_or_else(|| "-".into());
    let mesh_out = (output != "-").then(|| std::path::PathBuf::from(output));
    let mut selected_ids = args
        .map(|s| {
            Ok(s.to_str()
                .context("expected a decimal ElementId")?
                .parse()?)
        })
        .collect::<Result<BTreeSet<u64>>>()?;
    if selected_ids.is_empty() {
        selected_ids.insert(439148);
    }
    ensure!(
        !selected_ids.is_empty(),
        "requires an explicit owner cohort"
    );
    let options = Options {
        selected_ids,
        max_graph_values: 2_000_000,
        ..Options::default()
    };
    let mut reader =
        rvt::RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, true))?;
    native_saved_scene::extract_in_batches_with_control(
        &mut reader,
        &options,
        3,
        &rvt::control::WalkerControl::default(),
        |element| {
            ensure!(
                options.selected_ids.contains(&element.id),
                "unexpected owner"
            );
            let primitives = element
                .meshes
                .primitives
                .iter()
                .filter(|primitive| !primitive.hidden && !primitive.filtered);
            let triangles: usize = primitives
                .clone()
                .map(|primitive| primitive.triangles.len())
                .sum();
            let mut mesh_digest = Sha256::new();
            if let Some(output) = &mesh_out {
                let mut points = Vec::new();
                let mut indices = Vec::new();
                let mut point_count = 0;
                for primitive in primitives.clone() {
                    let start = u32::try_from(point_count)?;
                    points.extend(
                        primitive
                            .vertices
                            .iter()
                            .flatten()
                            .flat_map(|v| v.to_le_bytes()),
                    );
                    indices.extend(
                        primitive
                            .triangles
                            .iter()
                            .flatten()
                            .flat_map(|index| (index + start).to_le_bytes()),
                    );
                    point_count += primitive.vertices.len();
                }
                std::fs::create_dir_all(output)?;
                std::fs::write(output.join(format!("{}.f64", element.id)), points)?;
                std::fs::write(output.join(format!("{}.u32", element.id)), indices)?;
                let ledger = primitives
                    .clone()
                    .map(|p| {
                        serde_json::json!({
                            "carrier": p.object_index,
                            "source_owner": p.source_owner_id,
                            "surface_tag": p.face_tag,
                            "vertices": p.vertices.len(),
                            "triangles": p.triangles.len(),
                        })
                    })
                    .collect::<Vec<_>>();
                std::fs::write(
                    output.join(format!("{}.ledger.json", element.id)),
                    serde_json::to_vec(&ledger)?,
                )?;
            }
            // Scratch: edges used by one triangle of their primitive, by vertex index.
            let mut one_sided = 0usize;
            for primitive in primitives.clone() {
                let mut uses = std::collections::BTreeMap::<(u32, u32), usize>::new();
                for t in &primitive.triangles {
                    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                        *uses.entry((a.min(b), a.max(b))).or_default() += 1;
                    }
                }
                one_sided += uses.values().filter(|&&n| n == 1).count();
            }
            println!("scratch one-sided edges {}: {one_sided}", element.id);
            for primitive in primitives {
                mesh_digest.update(serde_json::to_vec(primitive)?);
            }
            println!(
                "{}",
                serde_json::json!({
                    "id": element.id, "status": element.status,
                    "diagnostics": element.meshes.diagnostics, "unbounded": element.meshes.unbounded_faces,
                    "triangles": triangles, "geometryHash": mesh_digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
                })
            );
            Ok(())
        },
    )
}
