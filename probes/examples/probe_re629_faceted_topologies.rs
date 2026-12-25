//! RE-629: the classes of a saved mesh's faceted topology, and what each holds (#2547).
//!
//! FACT under test: a `GPolyMesh` in saved graphics is read only where its topology is
//! a `FacetedTopology0` with one normal a facet (and a `FacetedTopology9` before Revit
//! 2023, and a `FacetedTopology8` in rendered content). The rest stop at `unsupported
//! faceted topology` and keep their element's box. This counts every topology class in a
//! file's graphics, by its normal binding, with how many normals it has for its facets
//! and corners, and whether the stored normals follow the facets' winding, so that a
//! class that says the same as `FacetedTopology0` can be told from one that doesn't.
//!
//! Output, counts only: `fields <class>: <names>`, and a line for each class, binding
//! and relation: `topology <class> binding <n> normals <relation>: meshes, facets,
//! owners, facets that aren't triangles, and facets whose normal is within 0.1, within
//! 1 and beyond 90 degrees of the winding, in between, and of no area`. `in a light's
//! filter` counts the meshes beside a `GImposter`. With `--ids` the owners follow.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_re629_faceted_topologies -- model.rvt [--ids]
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};

#[derive(Default)]
struct Count {
    meshes: usize,
    facets: usize,
    owners: BTreeSet<u64>,
    other_facets: usize,
    /// Within 0.1 degree of the winding, within 1, beyond 90, in between, no area.
    turned: [usize; 5],
    beside_imposter: usize,
}

fn triple(value: &Fv) -> Option<[f64; 3]> {
    let a = value.as_array()?;
    let [x, y, z] = a else { return None };
    Some([x.as_f64()?, y.as_f64()?, z.as_f64()?])
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!("usage: probe_re629_faceted_topologies FILE.rvt [--ids]");
    };
    let print_ids = args.any(|arg| arg == "--ids");
    let mut rf = rvt::RevitFile::open(&path)?;
    let records = rvt::elem_table::parse_records(&mut rf)?;
    let options = Options {
        selected_ids: rvt::elem_table::declared_ids(&records)
            .into_iter()
            .map(u64::from)
            .collect(),
        channels: BTreeSet::from([103]),
        max_graph_values: 8_000_000,
        max_graph_objects: 8_000_000,
        ..Options::default()
    };
    let mut fields: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut counts: BTreeMap<(String, String, &'static str), Count> = BTreeMap::new();
    let mut without = 0usize;
    extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let mut targets: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut sources: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for edge in &graph.edges {
            let (from, to) = (edge.source_object_index, edge.target_object_index);
            targets.entry(from).or_default().push(to);
            sources.entry(to).or_default().push(from);
        }
        for (index, object) in graph.objects.iter().enumerate() {
            if object.class_name != "GPolyMesh" {
                continue;
            }
            let Some(topology) = targets.get(&index).and_then(|of| {
                of.iter()
                    .map(|at| &graph.objects[*at])
                    .find(|object| object.class_name.contains("FacetedTopology"))
            }) else {
                without += 1;
                continue;
            };
            let f = &topology.fields;
            if let Some(names) = f.as_object() {
                fields
                    .entry(topology.class_name.clone())
                    .or_default()
                    .extend(names.iter().map(|(name, _)| name.to_string()));
            }
            let array = |name: &str| f[name].as_array().unwrap_or_default();
            let points: Vec<_> = array("m_pointsArr").iter().filter_map(triple).collect();
            let normals: Vec<_> = array("m_normalsArr").iter().filter_map(triple).collect();
            let facets: Vec<Vec<usize>> = array("m_facetsArr")
                .iter()
                .map(|facet| {
                    let corners = facet.as_array().unwrap_or_default();
                    corners
                        .iter()
                        .filter_map(|corner| usize::try_from(corner.as_u64()?).ok())
                        .collect()
                })
                .collect();
            let relation = match normals.len() {
                0 => "none",
                n if n == facets.len() => "one a facet",
                n if n == 3 * facets.len() => "one a corner",
                n if n == points.len() => "one a point",
                1 => "one in all",
                _ => "another count",
            };
            let binding = f["m_normalsFlag"].to_string();
            let key = (topology.class_name.clone(), binding, relation);
            let count = counts.entry(key).or_default();
            count.meshes += 1;
            count.facets += facets.len();
            count.owners.insert(record.identity.element_id);
            let beside = sources.get(&index).is_some_and(|parents| {
                parents.iter().any(|parent| {
                    targets.get(parent).is_some_and(|of| {
                        of.iter()
                            .any(|at| graph.objects[*at].class_name == "GImposter")
                    })
                })
            });
            count.beside_imposter += usize::from(beside);
            for (at, facet) in facets.iter().enumerate() {
                let corner = |k: usize| points.get(*facet.get(k)?).copied();
                let (3, Some(a), Some(b), Some(c)) = (facet.len(), corner(0), corner(1), corner(2))
                else {
                    count.other_facets += 1;
                    continue;
                };
                let normal = match relation {
                    "one a facet" => normals[at],
                    "one a corner" => normals[3 * at],
                    "one a point" => normals[facet[0]],
                    "one in all" => normals[0],
                    _ => continue,
                };
                let across = cross(minus(b, a), minus(c, a));
                let size = (dot(across, across) * dot(normal, normal)).sqrt();
                let slot = if size < 1e-15 {
                    4
                } else {
                    let along = (dot(across, normal) / size).clamp(-1.0, 1.0);
                    match along.acos().to_degrees() {
                        angle if angle <= 0.1 => 0,
                        angle if angle <= 1.0 => 1,
                        angle if angle > 90.0 => 2,
                        _ => 3,
                    }
                };
                count.turned[slot] += 1;
            }
        }
        Ok(())
    })?;
    for (class, names) in &fields {
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        println!("fields {class}: {}", names.join(" "));
    }
    for ((class, binding, relation), count) in &counts {
        let [near, close, against, between, flat] = count.turned;
        println!(
            "topology {class} binding {binding} normals {relation}: meshes {} facets {} owners {}; \
             not triangles {}; within 0.1 {near}, within 1 {close}, beyond 90 {against}, between \
             {between}, no area {flat}; in a light's filter {}",
            count.meshes,
            count.facets,
            count.owners.len(),
            count.other_facets,
            count.beside_imposter,
        );
        if print_ids {
            let ids: Vec<_> = count.owners.iter().map(u64::to_string).collect();
            println!("  owners {}", ids.join(","));
        }
    }
    println!("meshes without a topology {without}");
    Ok(())
}
