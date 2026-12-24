//! RE-589: which material does each saved face of an element name, and over how much area?
//!
//! FACT under test: the materials that the faces of an element's saved mesh name, by
//! `m_renderStyleId`, are the ones Revit's export styles that element's body with, over the
//! same share of it. Held against the `IfcStyledItem`s of Revit's own export, element by
//! element, by the ElementId in `Tag`.
//!
//! Output, one line for each element whose saved graphics are drawn:
//!   faces <ElementId> style=<name>:<square feet>|... material=<name>:<square feet>|...
//! `style` is by `m_renderStyleId` and `material` by the face's own material id. `-` is a face
//! that names none, and `?<id>` an id that no material record has.
//!
//! Usage:
//!   cargo run --release -p rvt-probes --example probe_re589_face_areas -- MODEL.rvt

use std::collections::BTreeMap;

use anyhow::Result;
use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options};
use rvt::research::native_saved_mesh::{self, Primitive};
use rvt::research::native_saved_scene::extract_at_detail;
use rvt::research::partition_materials;

fn area(primitive: &Primitive) -> f64 {
    primitive
        .triangles
        .iter()
        .filter_map(|triangle| {
            let [a, b, c] = triangle.map(|corner| primitive.vertices.get(corner as usize));
            let (a, b, c) = (a?, b?, c?);
            let side = |p: &[f64; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
            let ([ux, uy, uz], [vx, vy, vz]) = (side(b), side(c));
            let cross = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
            Some(cross.iter().map(|x| x * x).sum::<f64>().sqrt() / 2.0)
        })
        .sum()
}

fn main() -> Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let release = rf.basic_file_info()?.version;
    let records = rvt::elem_table::parse_records(&mut rf)?;
    let declared = rvt::elem_table::declared_ids(&records);
    let names: BTreeMap<i64, String> = if release < 2024 {
        let named = partition_materials::scan_materials_32(&mut rf, release, &declared).1;
        named
            .into_iter()
            .map(|(id, name)| (i64::from(id), name))
            .collect()
    } else {
        let named = partition_materials::scan_material_names(&mut rf, release, &declared)?;
        named
            .into_iter()
            .map(|(id, name)| (i64::from(id), name))
            .collect()
    };
    let name = |id: Option<i64>| match id {
        Some(id) if id > 0 => names.get(&id).cloned().unwrap_or(format!("?{id}")),
        _ => "-".to_string(),
    };
    let options = Options {
        selected_ids: declared.iter().map(|&id| u64::from(id)).collect(),
        releases: NATIVE_RELEASES,
        deferred_history_episodes: true,
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = extract_at_detail(&mut rf, &options, 3)?;
    for element in &scene.elements {
        let mut by_style: BTreeMap<String, f64> = BTreeMap::new();
        let mut by_material: BTreeMap<String, f64> = BTreeMap::new();
        for part in native_saved_mesh::parts(&element.meshes.primitives) {
            if part.hidden || part.filtered {
                continue;
            }
            let area = area(part);
            *by_style
                .entry(name(Some(part.render_style_id)))
                .or_default() += area;
            *by_material.entry(name(part.material_id)).or_default() += area;
        }
        if by_style.is_empty() {
            continue;
        }
        let list = |areas: &BTreeMap<String, f64>| {
            let areas = areas.iter().map(|(name, area)| format!("{name}:{area:.4}"));
            areas.collect::<Vec<_>>().join("|")
        };
        println!(
            "faces {} style={} material={}",
            element.identity.element_id,
            list(&by_style),
            list(&by_material)
        );
    }
    Ok(())
}
