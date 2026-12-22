//! RE-550 FACT under test: Revit's exports list for an element the material of each of its
//! solids, and a solid's is the one that covers the most area of its faces
//! (`BodyExporter.GetBestMaterialIdForGeometry` of revit-ifc, CLEANROOM.md source 5). Each face
//! of a saved body holds that in `m_renderStyleId`, a painted face its paint's.
//!
//! Output, one line per element with a saved body, tab-separated:
//!   solids <ElementId> <status> <solids> <solids no face of which has a material> <names>
//!     <names of every face>
//! where the names are joined by `|`. It prints names: for a held-out model keep counts only.
//!
//! Usage:
//!   probe_re550_solid_materials MODEL.rvt [--class NAME ...]   (FamilyInstance by default)

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_saved_mesh::Primitive;
use rvt::research::native_saved_scene::extract_at_detail;
use rvt::research::partition_materials::material_records;

/// The elements read at once.
const CHUNK: usize = 1500;

/// The area of a part's triangles, in square feet.
fn area(part: &Primitive) -> f64 {
    let corner = |i: u32| part.vertices.get(i as usize).copied();
    part.triangles
        .iter()
        .filter_map(|t| Some((corner(t[0])?, corner(t[1])?, corner(t[2])?)))
        .map(|(a, b, c)| {
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() / 2.0
        })
        .sum()
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: MODEL.rvt [--class NAME ...]");
    let mut classes: BTreeSet<String> = BTreeSet::new();
    while let Some(arg) = args.next() {
        if arg == "--class" {
            classes.extend(args.next());
        }
    }
    if classes.is_empty() {
        classes.insert("FamilyInstance".into());
    }
    let mut rf = RevitFile::open(&path)?;
    let materials = material_records(&mut rf);
    let mut ids: Vec<u64> = Vec::new();
    let options = Options {
        selected_classes: classes,
        graph_fields: Some(|_| Some(&["m_id"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        ids.push(record.identity.element_id);
        Ok(())
    })?;
    ids.sort_unstable();
    ids.dedup();
    println!("elements {} materials {}", ids.len(), materials.len());
    let name = |id: i64| {
        let id = u32::try_from(id).ok().filter(|id| *id > 0)?;
        Some(
            materials
                .get(&id)
                .map_or_else(|| format!("?{id}"), |material| material.name.clone()),
        )
    };
    for chunk in ids.chunks(CHUNK) {
        let options = Options {
            selected_ids: chunk.iter().copied().collect(),
            max_graph_values: 4_000_000,
            max_graph_objects: 4_000_000,
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        let scene = match extract_at_detail(&mut rf, &options, 3) {
            Ok(scene) => scene,
            Err(error) => {
                println!("chunk from {} not read: {error}", chunk[0]);
                continue;
            }
        };
        for element in &scene.elements {
            let mut solids: BTreeMap<(Option<u64>, usize), BTreeMap<i64, f64>> = BTreeMap::new();
            for part in &element.meshes.primitives {
                if part.hidden || part.filtered {
                    continue;
                }
                let solid = solids
                    .entry((part.source_owner_id, part.object_index))
                    .or_default();
                *solid.entry(part.render_style_id).or_default() += area(part);
            }
            if solids.is_empty() {
                continue;
            }
            let mut unset = 0;
            let mut drawn: BTreeSet<String> = BTreeSet::new();
            let mut every: BTreeSet<String> = BTreeSet::new();
            for areas in solids.values() {
                every.extend(areas.keys().filter_map(|id| name(*id)));
                let most = areas
                    .iter()
                    .filter(|(id, _)| **id > 0)
                    .max_by(|a, b| a.1.total_cmp(b.1));
                match most.and_then(|(id, _)| name(*id)) {
                    Some(name) => {
                        drawn.insert(name);
                    }
                    None => unset += 1,
                }
            }
            let join =
                |names: &BTreeSet<String>| names.iter().cloned().collect::<Vec<_>>().join("|");
            println!(
                "solids\t{}\t{}\t{}\t{unset}\t{}\t{}",
                element.id,
                element.status,
                solids.len(),
                join(&drawn),
                join(&every)
            );
        }
    }
    Ok(())
}
