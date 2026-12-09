//! Inspect selected owners' Saved geometry in Fine detail. Set
//! RVT_RESEARCH_RENDERED_ASSETS=1 only for the candidate arm.
//! The optional --mesh flag emits the original indexed facets and placement.

use anyhow::{Context, Result, ensure};
use rvt::control::WalkerControl;
use rvt::research::{native_document::Options, native_saved_scene};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let input = args.next().context("expected MODEL.rvt or --check")?;
    if input == "--check" {
        return check_contract();
    }
    let input = PathBuf::from(input);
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
    let mut visit = |element: native_saved_scene::SavedElement| -> Result<()> {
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
    };
    let control = WalkerControl::default();
    if rendered_assets_requested() {
        native_saved_scene::extract_rendered_assets_with_control(
            &mut file, &options, 3, &control, &mut visit,
        )?;
    } else {
        native_saved_scene::extract_in_batches_with_control(
            &mut file, &options, 3, &control, &mut visit,
        )?;
    }
    ensure!(found == expected_ids, "missing or unexpected owners");
    Ok(())
}

/// The switch the export reads, read here the same way for the probe's arm.
fn rendered_assets_requested() -> bool {
    std::env::var_os("RVT_RESEARCH_RENDERED_ASSETS").is_some_and(|value| value == "1")
}

fn check_contract() -> Result<()> {
    use rvt::research::native_graphics_traversal::{
        select_graphics_with_resolver_at_detail, select_rendered_assets_with_resolver_at_detail,
    };
    use rvt::research::native_parameters::ObjectGraph;
    use serde_json::json;

    let pointer = |id: u32| json!({"pointer_token": id, "offset": id, "class_tag": id});
    let node = |id, class, fields| {
        json!({
            "class_tag": id, "class_name": class, "token": id,
            "start": 0, "fields_end": 0, "fields": fields,
        })
    };
    let edge = |source, target| {
        json!({
            "source_object_index": source, "pointer_offset": target,
            "pointer_token": target, "target_object_index": target, "target_class_tag": target,
        })
    };
    let graph = |asset_type: u32, nonempty, topology: &'static str, flags| -> Result<ObjectGraph> {
        let faces = if nonempty { vec![pointer(4)] } else { vec![] };
        Ok(serde_json::from_value(json!({
            "consumed_bytes": 0,
            "objects": [
                node(0, "GFilter", json!({
                    "m_subNodes": [pointer(1), pointer(2), pointer(3)], "m_oConditions": [pointer(4)],
                    "m_bIsNestedDetailFamily": false, "m_GInfo": {"m_flags": flags},
                })),
                node(1, "GImposter", json!({"m_oAsset": pointer(5)})),
                node(2, "GPolyMesh", json!({"m_pFacetedTopology": pointer(6)})),
                node(3, "Geometry", json!({"m_pFaces": faces, "m_pEdges": []})),
                node(4, "GConditionInt", json!({"m_param": 3, "m_comp": 0, "m_value": 1})),
                node(5, "Asset", json!({"m_eAssetType": asset_type, "m_sName": "generated asset"})),
                node(6, topology, json!({})),
            ],
            "edges": [edge(0, 1), edge(0, 2), edge(0, 3), edge(0, 4), edge(1, 5), edge(2, 6)],
        }))?)
    };
    let enabled = rendered_assets_requested();
    let select = |graph: &ObjectGraph, detail| {
        if enabled {
            select_rendered_assets_with_resolver_at_detail(graph, &|_| None, detail)
        } else {
            select_graphics_with_resolver_at_detail(graph, &|_| None, detail)
        }
    };
    let asset = graph(5, false, "FacetedTopology8", 0)?;
    let fine = select(&asset, 3);
    ensure!(
        fine.diagnostics.is_empty() && fine.selected.len() == usize::from(enabled),
        "Fine asset selection"
    );
    if enabled {
        ensure!(
            fine.selected[0].object_index == 2,
            "unexpected selected carrier"
        );
    }
    let coarse = select(&asset, 1);
    ensure!(
        coarse.diagnostics.is_empty() && coarse.selected.is_empty(),
        "Coarse exclusion"
    );
    for excluded in [
        graph(3, false, "FacetedTopology8", 0)?,
        graph(5, true, "FacetedTopology8", 0)?,
        graph(5, false, "FacetedTopology0", 0)?,
        graph(5, false, "FacetedTopology8", 0xe0)?,
    ] {
        let selection = select(&excluded, 3);
        ensure!(
            selection.diagnostics.is_empty() && selection.selected.is_empty(),
            "noneligible branch admitted"
        );
    }
    println!(
        "{}",
        json!({"renderedAssets":enabled, "selectionContract":"passed"})
    );
    Ok(())
}
