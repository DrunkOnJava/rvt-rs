//! Rendered content (planting and entourage: trees, shrubs, people) in an
//! export, with and without `SavedMeshFidelity::viewer()`.
//!
//! For every element whose `Other.Category` is Planting or Entourage, prints
//! what the export draws for it: its record's box or a saved mesh, and the
//! triangle count. Each family is then summed. Run it once as is (the default
//! export) and once with `--viewer`; `RVT_RESEARCH_RENDERED_ASSETS=1` without
//! `--viewer` must give the `--viewer` figures.
//!
//! Usage: cargo run --profile ci -p rvt-probes --example probe_rendered_content_viewer -- MODEL.rvt [--viewer]

use anyhow::{Context, Result};
use rvt::RevitFile;
use rvt::ifc::element_meshes::{ElementBody, for_each_element_mesh};
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::saved_meshes::SavedMeshFidelity;
use rvt::ifc::{ExportOptions, run_export_with_limits_and_control};
use std::collections::BTreeMap;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args.first().context("usage: MODEL.rvt [--viewer]")?;
    let viewer = args.iter().any(|a| a == "--viewer");
    let fidelity = if viewer {
        SavedMeshFidelity::viewer()
    } else {
        SavedMeshFidelity::default()
    };
    let mut rf = RevitFile::open(path)?;
    let options = ExportOptions::default().with_saved_mesh_fidelity(fidelity);
    let run = run_export_with_limits_and_control(
        &mut rf,
        &options,
        rvt::walker::WalkerLimits::default(),
        &rvt::control::WalkerControl::default(),
    )?;
    let model = &run.model;

    // Each element's `Category`, from its property sets.
    let mut category: BTreeMap<usize, String> = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        for p in &set.properties {
            if p.name == "Category" {
                category.insert(*element, format!("{:?}", p.value));
            }
        }
    }

    // family -> (elements, boxes, triangles)
    let mut families: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for_each_element_mesh(model, |m| {
        let Some(cat) = category.get(&m.entity_index) else {
            return;
        };
        if !(cat.contains("Planting") || cat.contains("Entourage")) {
            return;
        }
        let IfcEntity::BuildingElement { name, .. } = &model.entities[m.entity_index] else {
            return;
        };
        let (boxed, triangles) = match m.body {
            ElementBody::UnitCube => (true, 12),
            ElementBody::Mesh { indices, .. } => (false, indices.len() / 3),
        };
        println!(
            "{:?} {name:?} {} triangles {triangles}",
            m.element_id,
            if boxed { "box" } else { "mesh" },
        );
        let family = name.split(':').next().unwrap_or("").trim().to_string();
        let e = families.entry(family).or_default();
        e.0 += 1;
        e.1 += usize::from(boxed);
        e.2 += triangles;
    });
    let (mut n, mut boxes, mut triangles) = (0, 0, 0);
    for (family, (elements, b, t)) in &families {
        println!("FAMILY {family:?} elements {elements} boxes {b} triangles {t}");
        n += elements;
        boxes += b;
        triangles += t;
    }
    println!(
        "TOTAL ({}) elements {n} boxes {boxes} triangles {triangles}",
        if viewer { "viewer" } else { "default" }
    );
    Ok(())
}
