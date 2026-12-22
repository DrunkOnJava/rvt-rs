//! RE-550 FACT: Revit's exports list for an element the material of each of its solids, and a
//! solid's is the one that covers the most area of its faces
//! (`BodyExporter.GetBestMaterialIdForGeometry` of revit-ifc, CLEANROOM.md source 5). Each face
//! of a saved body names its own in `m_renderStyleId`.
//!
//! It reads the body of every family instance, where the reader
//! (`native_solid_materials::solid_materials`) reads one for all that a symbol draws, and
//! counts where the two agree:
//!
//! - `elements <n> whole=<n>`: the family instances with a saved body, and those whose body is
//!   read whole;
//! - `reader same=<n> different=<n> missing=<n>`: the reader's materials against each whole
//!   body's own;
//! - `mixed <n> by_count=<n>`: the elements with a solid of several materials, and those whose
//!   materials would be others by the number of faces, revit-ifc's rule before.
//!
//! With `--list`, one line per element, tab-separated, with names, never for a held-out model:
//!   solids <ElementId> <status> <solids> <solids with no material> <materials> <by count>
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re550_solid_materials -- model.rvt [--list]
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_saved_scene::extract_at_detail;
use rvt::research::native_solid_materials::{SolidMaterials, face_area, solid_materials};
use rvt::research::partition_materials::material_records;

/// The elements read at once.
const CHUNK: usize = 1500;

/// Each material's area and number of faces on one solid.
type Faces = BTreeMap<Option<u32>, (f64, usize)>;

/// The materials of `solids`, each the first by `key`.
fn first_by(solids: &[Faces], key: impl Fn(&(f64, usize)) -> f64) -> SolidMaterials {
    let mut found = SolidMaterials::default();
    for faces in solids {
        let first = faces
            .iter()
            .filter_map(|(material, faces)| Some(((*material)?, key(faces))))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match first {
            Some((material, _)) => {
                found.materials.insert(material);
            }
            None => found.unset = true,
        }
    }
    found
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!("usage: probe_re550_solid_materials MODEL.rvt [--list]");
    };
    let list = args.next().as_deref() == Some("--list");
    let mut rf = RevitFile::open(&path)?;
    let materials = material_records(&mut rf);
    let mut ids: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["FamilyInstance".to_string()]),
        graph_fields: Some(|_| Some(&[])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        ids.insert(record.identity.element_id);
        Ok(())
    })?;
    let read = solid_materials(&mut rf, &ids)?;
    let names = |found: &SolidMaterials| {
        let mut names: Vec<String> = found
            .materials
            .iter()
            .map(|id| {
                materials
                    .get(id)
                    .map_or_else(|| format!("?{id}"), |material| material.name.clone())
            })
            .collect();
        names.sort();
        names.dedup();
        names.join("|")
    };
    let (mut elements, mut whole, mut mixed, mut by_count) = (0, 0, 0, 0);
    let (mut same, mut different, mut missing) = (0, 0, 0);
    let ids: Vec<u64> = ids.into_iter().collect();
    for chunk in ids.chunks(CHUNK) {
        let options = Options {
            selected_ids: chunk.iter().copied().collect(),
            max_graph_values: 1_000_000,
            releases: NATIVE_RELEASES,
            ..Options::default()
        };
        for element in extract_at_detail(&mut rf, &options, 3)?.elements {
            let mut solids: BTreeMap<(Option<u64>, usize), Faces> = BTreeMap::new();
            for face in &element.meshes.primitives {
                if face.hidden || face.filtered {
                    continue;
                }
                let material = u32::try_from(face.render_style_id)
                    .ok()
                    .filter(|id| *id > 0);
                let solid = solids
                    .entry((face.source_owner_id, face.object_index))
                    .or_default();
                let faces = solid.entry(material).or_default();
                faces.0 += face_area(face);
                faces.1 += 1;
            }
            if solids.is_empty() {
                continue;
            }
            elements += 1;
            let solids: Vec<Faces> = solids.into_values().collect();
            let own = first_by(&solids, |faces| faces.0);
            let counted = first_by(&solids, |faces| faces.1 as f64);
            if element.status == "decoded_saved_graphics" {
                whole += 1;
                match read.get(&element.id) {
                    Some(read) if *read == own => same += 1,
                    Some(_) => different += 1,
                    None => missing += 1,
                }
                let several = |faces: &Faces| faces.keys().flatten().count() > 1;
                mixed += usize::from(solids.iter().any(several));
                by_count += usize::from(counted != own);
            }
            if list {
                println!(
                    "solids\t{}\t{}\t{}\t{}\t{}\t{}",
                    element.id,
                    element.status,
                    solids.len(),
                    solids
                        .iter()
                        .filter(|faces| faces.keys().all(Option::is_none))
                        .count(),
                    names(&own),
                    names(&counted),
                );
            }
        }
    }
    println!("elements {elements} whole={whole}");
    println!("reader same={same} different={different} missing={missing}");
    println!("mixed {mixed} by_count={by_count}");
    Ok(())
}
