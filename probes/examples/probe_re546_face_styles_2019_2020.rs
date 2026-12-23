//! RE-546: do Revit 2019 and 2020 saved graphics name each face's material by
//! `m_renderStyleId`?
//!
//! FACT under test: on Revit 2019 and 2020 a saved mesh primitive's
//! `render_style_id` is the ElementId of a `MaterialElem`, as #2112 found it is
//! on 2024 (`native_saved_mesh::Primitive::render_style_id`). `-1` is Revit's
//! "By Category". This counts, for every element whose saved graphics decode,
//! how many parts carry a style, how many distinct style ids there are, which
//! of them are declared material records in the file, which have a shading
//! appearance, and which the 32-bit material scan (RE-180) names. It also
//! counts the materials an element's faces name, the set a part-by-part
//! material writer would give it.
//!
//! Output, one model per run:
//!   file revit=<release> declared=<n> materials=<n> named=<n> shaded=<n>
//!   saved elements=<n> elements_with_parts=<n> parts=<n> triangles=<n>
//!   style parts=<n> by_category=<n> other=<n> distinct=<n>
//!   style_ids declared=<n> scanned=<n> named=<n> shaded=<n>
//!   style_part parts=<n> elements=<n> id=<id> name=<name | ?<id>>
//!   element styles=<n> elements=<n>      (how many style ids an element's parts carry)
//!   material_id none=<n> equal=<n> differ=<n> other=<n>
//!   element material tag=<ElementId> parts=<n> styles=<n> materials=<name>|<name>...
//!     the names of the materials its parts' styles name, `?<id>` when the scan
//!     names no material for a style, only with `--elements`
//!
//! With `--parts` it lists what the saved graphics of the elements named hold instead, what
//! isn't drawn included (#2426):
//!   element <id> status=<s> drawn=<n> filters=<n> hidden=<n> curves=<n> library=<n> unbounded=<n>
//!     its parts that are drawn, and how many branches were left out: by a filter that rejects
//!     the level of detail or the view, by a visibility flag, for holding only curves, as
//!     rendered content, and faces without a boundary
//!   note <id> <what couldn't be read>
//!   part <id> <drawn|hidden|filtered> symbol=<id | -> style=<id> name=<name> triangles=<n>
//!     size=<x>,<y>,<z>    (feet, along the project's axes)
//!
//! Counts and material names only; no file name, project name or path is
//! written.
//!
//! The file is opened with the CLI's large-model limits (`rvt-ifc --large-model`):
//! a partition over the default stream limit is not read, and one Revit 2020
//! project then decodes 14 of its 22,204 elements rather than all of them.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re546_face_styles_2019_2020 -- \
//!     MODEL.rvt [--elements | --parts ID[,ID..]]

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options};
use rvt::research::native_saved_mesh;
use rvt::research::native_saved_scene::{extract_at_detail, extract_including_filtered};

/// Prints every part the saved graphics of `ids` hold, drawn or left out.
fn list_parts(rf: &mut RevitFile, ids: BTreeSet<u64>, name: impl Fn(i64) -> String) -> Result<()> {
    let options = Options {
        selected_ids: ids.clone(),
        releases: NATIVE_RELEASES,
        deferred_history_episodes: true,
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let drawn = extract_at_detail(rf, &options, 3)?;
    let all = extract_including_filtered(rf, &options)?;
    for element in drawn.elements.iter().filter(|e| ids.contains(&e.id)) {
        let (id, meshes) = (element.id, &element.meshes);
        // A face drawn in regions of several styles is as many parts, as in the lines below.
        let drawn = native_saved_mesh::parts(&meshes.primitives)
            .filter(|part| !part.hidden && !part.filtered)
            .count();
        println!(
            "element {id} status={} drawn={drawn} filters={} hidden={} curves={} library={} unbounded={}",
            element.status,
            meshes.rejected_filters,
            meshes.excluded_visibility_branches,
            meshes.excluded_non_surface_branches,
            meshes.excluded_rendered_assets,
            meshes.unbounded_faces,
        );
        let parts = all.elements.iter().filter(|e| e.id == id);
        let notes: BTreeSet<&String> = parts
            .clone()
            .flat_map(|e| &e.meshes.diagnostics)
            .chain(&meshes.diagnostics)
            .collect();
        for note in notes {
            println!("note {id} {note}");
        }
        for part in parts.flat_map(|e| native_saved_mesh::parts(&e.meshes.primitives)) {
            let span = |axis: usize| {
                let values = || part.vertices.iter().map(move |vertex| vertex[axis]);
                values().fold(f64::MIN, f64::max) - values().fold(f64::MAX, f64::min)
            };
            println!(
                "part {id} {} symbol={} style={} name={} triangles={} size={:.3},{:.3},{:.3}",
                match (part.hidden, part.filtered) {
                    (true, _) => "hidden",
                    (_, true) => "filtered",
                    _ => "drawn",
                },
                part.source_owner_id
                    .map_or("-".to_string(), |symbol| symbol.to_string()),
                part.render_style_id,
                name(part.render_style_id),
                part.triangles.len(),
                span(0),
                span(1),
                span(2),
            );
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    const USAGE: &str = "usage: MODEL.rvt [--elements | --parts ID[,ID..]]";
    let mut args = std::env::args().skip(1);
    let path = args.next().expect(USAGE);
    let args: Vec<String> = args.collect();
    let by_element = args.iter().any(|arg| arg == "--elements");
    let parts_of = args
        .iter()
        .position(|arg| arg == "--parts")
        .map(|at| -> Result<BTreeSet<u64>> {
            let ids = args.get(at + 1).expect(USAGE).split(',');
            Ok(ids.map(str::parse).collect::<Result<_, _>>()?)
        })
        .transpose()?;
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let release = rf.basic_file_info()?.version;
    let records = rvt::elem_table::parse_records(&mut rf)?;
    let declared = rvt::elem_table::declared_ids(&records);
    let shaded =
        rvt::research::partition_materials::scan_material_appearances(&mut rf, release, &declared)?;
    let (materials, names) =
        rvt::research::partition_materials::scan_materials_32(&mut rf, release, &declared);
    println!(
        "file revit={release} declared={} materials={} named={} shaded={}",
        declared.len(),
        materials.len(),
        names.len(),
        shaded.len()
    );
    if let Some(ids) = parts_of {
        return list_parts(&mut rf, ids, |style| match u32::try_from(style) {
            Ok(id) => names.get(&id).cloned().unwrap_or(format!("?{id}")),
            Err(_) => "-".to_string(),
        });
    }
    let options = Options {
        selected_ids: declared.iter().map(|&id| u64::from(id)).collect(),
        releases: NATIVE_RELEASES,
        deferred_history_episodes: true,
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = match extract_at_detail(&mut rf, &options, 3) {
        Ok(scene) => scene,
        Err(error) => {
            println!("saved graphics: {error}");
            return Ok(());
        }
    };
    let (mut with_parts, mut parts, mut triangles) = (0usize, 0usize, 0usize);
    let mut style_parts: BTreeMap<i64, usize> = BTreeMap::new();
    let mut style_elements: BTreeMap<i64, usize> = BTreeMap::new();
    let mut style_of_element: BTreeMap<u64, (usize, BTreeMap<i64, usize>)> = BTreeMap::new();
    let (mut no_material_id, mut equal_id, mut differ_id, mut other_id) =
        (0usize, 0usize, 0usize, 0usize);
    let mut style_counts = BTreeMap::<usize, usize>::new();
    for element in &scene.elements {
        let mut styles: BTreeMap<i64, usize> = BTreeMap::new();
        let (mut element_parts, mut element_triangles) = (0usize, 0usize);
        for primitive in native_saved_mesh::parts(&element.meshes.primitives) {
            let count = primitive
                .triangles
                .iter()
                .filter(|t| t.iter().all(|&v| (v as usize) < primitive.vertices.len()))
                .count();
            if count == 0 {
                continue;
            }
            element_parts += 1;
            element_triangles += count;
            *styles.entry(primitive.render_style_id).or_default() += 1;
            *style_parts.entry(primitive.render_style_id).or_default() += 1;
            match primitive.material_id {
                None => no_material_id += 1,
                Some(id) if id == primitive.render_style_id => equal_id += 1,
                Some(_) => differ_id += 1,
            }
            if primitive.material_id.is_some_and(|id| id <= 0) {
                other_id += 1;
            }
        }
        if element_parts == 0 {
            continue;
        }
        with_parts += 1;
        parts += element_parts;
        triangles += element_triangles;
        for style in styles.keys() {
            *style_elements.entry(*style).or_default() += 1;
        }
        *style_counts.entry(styles.len()).or_default() += 1;
        if by_element {
            style_of_element.insert(element.identity.element_id, (element_parts, styles));
        }
    }
    println!(
        "saved elements={} elements_with_parts={with_parts} parts={parts} triangles={triangles}",
        scene.elements.len()
    );
    let by_category = style_parts.get(&-1).copied().unwrap_or(0);
    let positive: Vec<(&i64, &usize)> = style_parts.iter().filter(|(id, _)| **id > 0).collect();
    let positive_parts: usize = positive.iter().map(|(_, n)| **n).sum();
    let other: usize = parts - positive_parts - by_category;
    println!(
        "style parts={positive_parts} by_category={by_category} other={other} distinct={}",
        positive.len()
    );
    let declared = positive
        .iter()
        .filter(|(id, _)| declared.contains(&(**id as u32)))
        .count();
    let scanned = positive
        .iter()
        .filter(|(id, _)| materials.contains(&(**id as u32)))
        .count();
    let named = positive
        .iter()
        .filter(|(id, _)| names.contains_key(&(**id as u32)))
        .count();
    let shaded_ids = positive
        .iter()
        .filter(|(id, _)| shaded.contains_key(&(**id as u32)))
        .count();
    println!("style_ids declared={declared} scanned={scanned} named={named} shaded={shaded_ids}");
    let mut top: Vec<(&i64, &usize)> = positive.clone();
    top.sort_by_key(|(id, n)| (std::cmp::Reverse(**n), **id));
    for (id, n) in top.into_iter().take(20) {
        let name = names
            .get(&(*id as u32))
            .cloned()
            .unwrap_or_else(|| format!("?{id}"));
        println!(
            "style_part parts={n} elements={} id={id} name={name}",
            style_elements.get(id).copied().unwrap_or(0)
        );
    }
    for (styles, elements) in style_counts {
        println!("element styles={styles} elements={elements}");
    }
    println!(
        "material_id none={no_material_id} equal={equal_id} differ={differ_id} other={other_id}"
    );
    if by_element {
        for (id, (element_parts, styles)) in style_of_element {
            let style_names: Vec<String> = styles
                .keys()
                .map(|style| match style {
                    -1 => "-".to_string(),
                    style => names
                        .get(&(*style as u32))
                        .cloned()
                        .unwrap_or_else(|| format!("?{style}")),
                })
                .collect();
            println!(
                "element material tag={id} parts={element_parts} styles={} materials={}",
                styles.len(),
                style_names.join("|")
            );
        }
    }
    Ok(())
}
