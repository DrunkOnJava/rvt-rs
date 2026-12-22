//! Replay Saved graphics for an explicit public owner cohort at Fine detail.
//! For the Housing Concrete As-Built witness in research/bim4lca-measure.tsv,
//! pass 2000732 and compare with the paired Revit IFC using
//! tools/re/replay_planar_saved_corner.py.

use anyhow::{Context, Result, ensure};
use rvt::control::WalkerControl;
use rvt::research::{native_document::Options, native_saved_scene};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let input = PathBuf::from(args.next().context("expected MODEL.rvt")?);
    let mut emit_mesh = false;
    let mut selected_ids = BTreeSet::new();
    for arg in args {
        if arg == "--mesh" {
            emit_mesh = true;
        } else {
            let id = arg
                .to_str()
                .context("expected a numeric element ID")?
                .parse()?;
            selected_ids.insert(id);
        }
    }
    ensure!(!selected_ids.is_empty(), "expected at least one element ID");
    let expected_ids = selected_ids.clone();
    let options = Options {
        selected_ids,
        max_graph_values: 2_000_000,
        ..Options::default()
    };
    let mut file =
        rvt::RevitFile::open_with_limits(input, rvt::cli::open_limits(None, None, true))?;
    let mut found = BTreeSet::new();
    native_saved_scene::extract_in_batches_with_control(
        &mut file,
        &options,
        3,
        &WalkerControl::default(),
        |element| {
            ensure!(found.insert(element.id), "duplicate owner");
            let primitives = element
                .meshes
                .primitives
                .iter()
                .filter(|primitive| !primitive.hidden && !primitive.filtered);
            let mut digest = Sha256::new();
            let mut triangles = 0;
            let mut vertices = Vec::new();
            let mut indices = Vec::new();
            for primitive in primitives {
                digest.update(serde_json::to_vec(primitive)?);
                triangles += primitive.triangles.len();
                if emit_mesh {
                    let offset = u32::try_from(vertices.len())?;
                    vertices.extend_from_slice(&primitive.vertices);
                    indices.extend(
                        primitive
                            .triangles
                            .iter()
                            .map(|triangle| triangle.map(|i| i + offset)),
                    );
                }
            }
            let mut row = serde_json::json!({
                "id": element.id,
                "status": element.status,
                "diagnostics": element.meshes.diagnostics,
                "unbounded": element.meshes.unbounded_faces,
                "triangles": triangles,
                "geometryHash": digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            });
            if emit_mesh {
                row["mesh"] = serde_json::json!({"vertices": vertices, "triangles": indices});
            }
            println!("{row}");
            Ok(())
        },
    )?;
    ensure!(found == expected_ids, "missing or unexpected owners");
    Ok(())
}
