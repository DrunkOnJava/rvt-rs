//! RE-554 FACT: the opening that Revit's export cuts in a wall for a curtain wall embedded in it
//! reaches, at each end, as far as the curtain wall's location line or as its own panels and
//! mullions. Where a mullion stands upright at the end it's the nearer of the two, else the line.
//!
//! For each curtain wall that a wall's record names as embedded in it (`WallEmbedWallGStep`), it
//! says which of these its two ends are:
//!
//! - `agree`: its parts end where its line does, within 0.01 ft;
//! - `mullion before the line`: the curtain wall is cut back, at a wall it meets;
//! - `mullion past the line`: a mullion is set outside the line;
//! - `no mullion`: glass or a rail ends there, wherever that is.
//!
//! Then the openings the export writes for curtain walls, and why it leaves a cut of a wall out
//! (`exported.wall_cut_openings_left_out`, the other kinds of cut with them).
//!
//! Counts only: no names or ElementIds. `tools/re/unfilled_openings_vs_ifc.py` holds the openings
//! of an export to those of Revit's own.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re554_curtain_wall_ends -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use rvt::research::native_wall_cuts::{WallCutKind, wall_cut_steps, wall_location_lines};

const SAME_FEET: f64 = 0.01;

/// The element's ElementId, IFC class and corners in the model's frame.
fn element(entity: &IfcEntity) -> Option<(u64, &str, Vec<[f64; 3]>)> {
    let IfcEntity::BuildingElement {
        ifc_type,
        type_guid: Some(tag),
        location_feet,
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    let placement = Placement::new(*location_feet, *rotation_radians);
    let corners = element_body(entity, &[])
        .and_then(body_mesh)
        .map(|mesh| mesh.vertices.iter().map(|p| placement.apply(*p)).collect())
        .unwrap_or_default();
    Some((tag.parse().ok()?, ifc_type, corners))
}

/// The first and the last of `corners` along `direction`.
fn span(corners: &[[f64; 3]], direction: [f64; 3]) -> [f64; 2] {
    corners
        .iter()
        .map(|p| (0..3).map(|axis| p[axis] * direction[axis]).sum::<f64>())
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| {
            [low.min(v), high.max(v)]
        })
}

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re554_curtain_wall_ends MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let export = run_export(&mut rf, &ExportOptions::default())?;
    let model = export.model;
    let mut walls = BTreeSet::new();
    let mut curtains: BTreeMap<u64, usize> = BTreeMap::new();
    let mut parts: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        match (entity, element(entity)) {
            (_, Some((id, "IFCWALL", _))) => {
                walls.insert(id);
            }
            (_, Some((id, "IFCCURTAINWALL", _))) => {
                curtains.insert(id, index);
            }
            (IfcEntity::Aggregate { whole, parts: of }, _) => {
                parts.entry(*whole).or_default().extend(of);
            }
            _ => {}
        }
    }
    let embedded: BTreeSet<u64> = wall_cut_steps(&mut rf, &walls)?
        .into_values()
        .flatten()
        .filter(|step| step.kind == WallCutKind::Embed && curtains.contains_key(&step.cutter))
        .map(|step| step.cutter)
        .collect();
    let lines = wall_location_lines(&mut rf, &embedded)?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for id in &embedded {
        let Some(line) = lines.get(id) else {
            *counts.entry("line not read").or_default() += 2;
            continue;
        };
        let Some(ends) = line.ends else {
            *counts.entry("line not read").or_default() += 2;
            continue;
        };
        let bodies: Vec<(bool, Vec<[f64; 3]>)> = parts
            .get(&curtains[id])
            .into_iter()
            .flatten()
            .filter_map(|part| element(&model.entities[*part]))
            .filter(|(_, _, corners)| !corners.is_empty())
            .map(|(_, class, corners)| (class == "IFCMEMBER", corners))
            .collect();
        for outward in [-1.0, 1.0] {
            let direction = line.direction.map(|v| v * outward);
            let at = |corners: &[[f64; 3]]| span(corners, direction)[1];
            let line_end = at(&ends);
            let part_end = bodies
                .iter()
                .map(|(_, corners)| at(corners))
                .fold(f64::NEG_INFINITY, f64::max);
            let upright = bodies.iter().any(|(mullion, corners)| {
                let (along, up) = (span(corners, direction), span(corners, [0.0, 0.0, 1.0]));
                *mullion && along[1] > part_end - SAME_FEET && up[1] - up[0] > along[1] - along[0]
            });
            let which = match part_end - line_end {
                _ if bodies.is_empty() => "no parts",
                _ if !upright => "no mullion",
                past if past.abs() <= SAME_FEET => "agree",
                past if past < 0.0 => "mullion before the line",
                _ => "mullion past the line",
            };
            *counts.entry(which).or_default() += 1;
        }
    }
    println!("embedded curtain walls {}", embedded.len());
    for (which, ends) in counts {
        println!("ends, {which}: {ends}");
    }
    let written = model.entities.iter().filter(|entity| {
        matches!(entity, IfcEntity::WallCutOpening { reference_from, .. }
            if curtains.values().any(|curtain| curtain == reference_from))
    });
    println!("openings written {}", written.count());
    for (why, cuts) in &export.diagnostics.exported.wall_cut_openings_left_out {
        println!("left out, {why}: {cuts}");
    }
    Ok(())
}
