//! Throwaway: the saved mesh of every wall, one JSON line each, model feet.
use std::collections::BTreeSet;

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_saved_scene::extract_at_detail;

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let mut walls: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["SWall".to_string(), "ArcWall".to_string()]),
        graph_fields: Some(|_| Some(&["m_id"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        walls.insert(record.identity.element_id);
        Ok(())
    })?;
    let options = Options {
        selected_ids: walls,
        releases: NATIVE_RELEASES,
        max_graph_values: 8_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = extract_at_detail(&mut rf, &options, 3)?;
    for element in &scene.elements {
        let meshes = &element.meshes;
        let mut triangles: Vec<[[f64; 3]; 3]> = Vec::new();
        let mut styles: Vec<i64> = Vec::new();
        for face in &meshes.primitives {
            for corners in &face.triangles {
                let at = |i: usize| face.vertices[corners[i] as usize];
                triangles.push([at(0), at(1), at(2)]);
                styles.push(face.render_style_id);
            }
        }
        println!(
            "{}",
            serde_json::json!({"id": element.identity.element_id, "gaps": meshes.diagnostics.len(), "unbounded": meshes.unbounded_faces, "t": triangles, "m": styles})
        );
    }
    Ok(())
}
