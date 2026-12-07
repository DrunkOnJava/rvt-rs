//! The GLB cuts each opening out of the element it voids, as an IFC viewer
//! subtracts `IfcRelVoidsElement`: a door's or window's hole is open in the
//! wall drawn in the browser viewer.
//!
//! On `2024_Core_Interior.rvt` (magnetar, MIT) Revit's export voids 93 walls,
//! 42 floors and 20 shading devices, and rvt-rs writes the same. Each
//! element's volume is read back from the GLB's own buffers and compared
//! with the same model drawn with no opening linked to its host. Exactly
//! the 93 walls change, each smaller by its openings' own volume; the floors
//! and shading devices already draw their sketch's holes, and keep their
//! bodies. Corpus-gated through `RVT_PROJECT_CORPUS_DIR`.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::gltf::build_gltf;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Each element's volume as the GLB draws it, cubic feet, by entity index.
fn drawn_volumes(model: &IfcModel) -> BTreeMap<usize, f64> {
    let (doc, bin) = build_gltf(model);
    let f32_at = |o: usize| f64::from(f32::from_le_bytes(bin[o..o + 4].try_into().unwrap()));
    let mut volumes = BTreeMap::new();
    for node in &doc.nodes {
        let (Some(mesh), Some(extras), Some(m)) = (node.mesh, &node.extras, node.matrix) else {
            continue;
        };
        let m = m.map(f64::from);
        let mut volume = 0.0;
        for primitive in &doc.meshes[mesh].primitives {
            let positions = &doc.accessors[primitive.attributes["POSITION"]];
            let p_base =
                doc.buffer_views[positions.buffer_view].byte_offset + positions.byte_offset;
            let vertex = |i: usize| {
                let o = p_base + i * 12;
                let p = [f32_at(o), f32_at(o + 4), f32_at(o + 8)];
                [0, 1, 2].map(|k| m[k] * p[0] + m[4 + k] * p[1] + m[8 + k] * p[2] + m[12 + k])
            };
            let indices = &doc.accessors[primitive.indices.expect("indexed")];
            let i_base = doc.buffer_views[indices.buffer_view].byte_offset + indices.byte_offset;
            let index = |i: usize| match indices.component_type {
                5123 => u16::from_le_bytes(bin[i_base + 2 * i..][..2].try_into().unwrap()) as usize,
                _ => u32::from_le_bytes(bin[i_base + 4 * i..][..4].try_into().unwrap()) as usize,
            };
            for t in 0..indices.count / 3 {
                let [a, b, c] = [0, 1, 2].map(|k| vertex(index(3 * t + k)));
                volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0;
            }
        }
        *volumes.entry(extras.entity_index).or_insert(0.0) += volume;
    }
    volumes
}

#[test]
fn core_interior_walls_lose_their_openings_in_the_glb() {
    let Some(dir) = std::env::var_os("RVT_PROJECT_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_PROJECT_CORPUS_DIR is not set");
        return;
    };
    let path = dir.join("2024_Core_Interior.rvt");
    if !path.exists() {
        eprintln!("skipping: no 2024_Core_Interior.rvt");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    // The export the viewer and `rvt-gltf` draw: saved meshes by default.
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;

    // The same model with no opening linked to a host: every body drawn whole.
    let mut whole = model.clone();
    for entity in &mut whole.entities {
        match entity {
            IfcEntity::BuildingElement {
                host_element_index, ..
            } => *host_element_index = None,
            IfcEntity::VoidOpening { outline_feet, .. }
            | IfcEntity::HostedCutOpening { outline_feet, .. }
            | IfcEntity::WallProfileOpening { outline_feet, .. }
            | IfcEntity::WallCutOpening { outline_feet, .. } => outline_feet.clear(),
            _ => {}
        }
    }

    let cut = drawn_volumes(&model);
    let drawn_whole = drawn_volumes(&whole);
    assert_eq!(
        cut.keys().collect::<Vec<_>>(),
        drawn_whole.keys().collect::<Vec<_>>(),
        "the same elements are drawn"
    );

    // Every element an opening voids, and its openings' volume: a door's or
    // window's cut, and an outline swept through its host.
    let area = |outline: &[(f64, f64)]| {
        let n = outline.len();
        (0..n)
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                a.0 * b.1 - b.0 * a.1
            })
            .sum::<f64>()
            .abs()
            / 2.0
    };
    let mut hosts: BTreeMap<usize, f64> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let (host, volume) = match entity {
            IfcEntity::BuildingElement {
                host_element_index: Some(host),
                extrusion: Some(extrusion),
                ..
            } => {
                let opening = model.opening_cuts.get(&index);
                let x = opening.map_or(extrusion.width_feet, |c| c.x_dim_feet);
                let y = opening.map_or(extrusion.depth_feet, |c| c.y_dim_feet);
                let z = opening
                    .and_then(|c| c.z_range_feet)
                    .map_or(extrusion.height_feet, |[_, h]| h);
                (*host, x * y * z)
            }
            IfcEntity::VoidOpening {
                host,
                outline_feet,
                depth_feet,
                ..
            }
            | IfcEntity::HostedCutOpening {
                host,
                outline_feet,
                depth_feet,
                ..
            } => (*host, area(outline_feet) * depth_feet),
            IfcEntity::WallProfileOpening {
                host,
                outline_feet,
                thickness_feet,
                ..
            }
            | IfcEntity::WallCutOpening {
                host,
                outline_feet,
                thickness_feet,
                ..
            } => (*host, area(outline_feet) * thickness_feet),
            _ => continue,
        };
        *hosts.entry(host).or_insert(0.0) += volume;
    }
    // The floors and shading devices draw their sketch's holes already: only
    // the walls lose anything.
    let is_wall = |index: &usize| matches!(&model.entities[*index], IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCWALL");
    let walls: BTreeMap<usize, f64> = hosts
        .iter()
        .filter(|(index, _)| is_wall(index))
        .map(|(&index, &volume)| (index, volume))
        .collect();
    assert_eq!(
        walls.len(),
        93,
        "walls an opening voids, as in Revit's export"
    );
    assert_eq!(
        hosts.len(),
        93 + 42 + 20,
        "with the floors and shading devices"
    );

    let mut changed = Vec::new();
    for (index, &volume) in &cut {
        let before = drawn_whole[index];
        if (volume - before).abs() > 1e-6 * before.abs().max(1.0) {
            assert!(
                volume < before,
                "entity {index} grew from {before} to {volume} cubic feet"
            );
            changed.push(*index);
        }
    }
    assert_eq!(
        changed,
        walls.keys().copied().collect::<Vec<_>>(),
        "exactly the voided walls change"
    );
    for (host, opened) in &walls {
        let lost = drawn_whole[host] - cut[host];
        assert!(
            (lost - opened).abs() <= 1e-3 * opened.max(1.0),
            "wall {host} lost {lost} cubic feet where its openings hold {opened}"
        );
    }
}
