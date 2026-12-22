//! `for_each_element_mesh` visits exactly what `build_gltf` draws: one
//! visited mesh per glTF node with a mesh, with the same entity, matrix,
//! triangles and base colour.
//!
//! `visitor_matches_build_gltf` runs on the tier-1 fixtures
//! (`corpus/tier1/*/*.rvt`), which may hold no drawable element at all: the
//! parity then holds at zero. `visitor_matches_build_gltf_samples` runs on
//! every `.rvt` found recursively under `RVT_SAMPLE_PROJECTS_DIR`, and skips when it
//! is unset.

use rvt::RevitFile;
use rvt::ifc::element_meshes::{ElementBody, ElementMesh, for_each_element_mesh};
use rvt::ifc::gltf::{GltfDocument, build_gltf};
use rvt::ifc::{ExportOptions, IfcModel, run_export_with_limits_and_control};
use std::path::{Path, PathBuf};

/// (entity index, matrix bits, triangle count, base colour bits) of one drawn
/// mesh, comparable whatever order the two sides list them in.
type Drawn = (usize, [u32; 16], usize, [u32; 4]);

fn bits<const N: usize>(values: [f32; N]) -> [u32; N] {
    values.map(f32::to_bits)
}

fn gltf_drawn(doc: &GltfDocument) -> Vec<Drawn> {
    let mut drawn = Vec::new();
    for node in &doc.nodes {
        let Some(mesh) = node.mesh else { continue };
        let extras = node.extras.as_ref().expect("an element node has extras");
        let mesh = &doc.meshes[mesh];
        assert_eq!(mesh.primitives.len(), 1, "one primitive per element node");
        let primitive = &mesh.primitives[0];
        let indices = primitive.indices.expect("indexed primitive");
        let triangles = doc.accessors[indices].count / 3;
        let material = primitive.material.expect("every primitive has a material");
        let colour = doc.materials[material]
            .pbr_metallic_roughness
            .base_color_factor;
        drawn.push((
            extras.entity_index,
            bits(node.matrix.expect("a drawn node has a matrix")),
            triangles,
            bits(colour),
        ));
    }
    drawn.sort();
    drawn
}

fn visitor_drawn(model: &IfcModel) -> Vec<Drawn> {
    let mut drawn = Vec::new();
    for_each_element_mesh(model, |mesh: ElementMesh<'_>| {
        let triangles = match mesh.body {
            ElementBody::UnitCube => 12,
            ElementBody::Mesh { positions, indices } => {
                assert_eq!(positions.len() % 3, 0, "positions are xyz triples");
                assert_eq!(indices.len() % 3, 0, "indices are triangles");
                let vertices = positions.len() / 3;
                assert!(
                    indices.iter().all(|&i| (i as usize) < vertices),
                    "every index names a vertex"
                );
                indices.len() / 3
            }
        };
        drawn.push((
            mesh.entity_index,
            bits(mesh.matrix),
            triangles,
            bits(mesh.color),
        ));
    });
    drawn.sort();
    drawn
}

fn export(path: &Path) -> IfcModel {
    let limits = rvt::cli::open_limits(None, None, true);
    let mut rf = RevitFile::open_with_limits(path, limits)
        .unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    run_export_with_limits_and_control(
        &mut rf,
        &ExportOptions::default(),
        rvt::walker::WalkerLimits {
            max_scan_bytes: rvt::cli::LARGE_MODEL_MAX_INFLATE_BYTES,
            ..rvt::walker::WalkerLimits::default()
        },
        &rvt::control::WalkerControl::new(),
    )
    .unwrap_or_else(|e| panic!("export {}: {e}", path.display()))
    .model
}

fn assert_parity(path: &Path) {
    let model = export(path);
    let (doc, _) = build_gltf(&model);
    let expected = gltf_drawn(&doc);
    let visited = visitor_drawn(&model);
    let triangles = |d: &[Drawn]| d.iter().map(|x| x.2).sum::<usize>();
    eprintln!(
        "{}: {} meshes, {} triangles",
        path.display(),
        expected.len(),
        triangles(&expected)
    );
    assert_eq!(
        visited.len(),
        expected.len(),
        "{}: mesh count",
        path.display()
    );
    assert_eq!(
        triangles(&visited),
        triangles(&expected),
        "{}: triangle count",
        path.display()
    );
    assert!(
        visited == expected,
        "{}: drawn meshes differ",
        path.display()
    );
}

fn rvt_files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rvt_files_under(&path, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rvt"))
        {
            out.push(path);
        }
    }
}

#[test]
fn visitor_matches_build_gltf() {
    let mut files = Vec::new();
    rvt_files_under(Path::new("corpus/tier1"), &mut files);
    files.sort();
    assert!(!files.is_empty(), "tier-1 fixtures present");
    for file in &files {
        assert_parity(file);
    }
}

#[test]
fn visitor_matches_build_gltf_samples() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR") else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let mut files = Vec::new();
    rvt_files_under(Path::new(&dir), &mut files);
    files.sort();
    if files.is_empty() {
        eprintln!("skipping: no .rvt under RVT_SAMPLE_PROJECTS_DIR");
        return;
    }
    for file in &files {
        assert_parity(file);
    }
}
