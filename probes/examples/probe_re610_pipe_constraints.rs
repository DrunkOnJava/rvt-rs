//! RE-610: what a pipe's own record holds for Revit's `Constraints` set.
//!
//! One line per pipe, from the root of its `RbsPipeCurve` record and its one
//! `GLine`, model feet:
//!
//! `pipe <id> start x,y,z end x,y,z outer <ft> inner <ft> level <id> offsets
//! <start>,<end> reference <0|1> justify <h>,<v>`
//!
//! the ends of its line, the `m_dOuterDiameter` and `m_dInnerDiameter` of its
//! `PipeDomainDesignPropertyManager`, its reference level (`m_assocLevelId`,
//! or before 2024 `m_idLevelStart`, as a duct's, RE-371), the elevations of
//! its two ends above that level (`m_dOffsetStart`, `m_dOffsetEnd`), which of
//! them is its Middle Elevation (`m_iEndReference`) and its justification
//! across and up (`m_eHorOffset`, `m_eVertOffset`), with `-` for what is not
//! given; then `level <id> <name>` for every level. Lengths are printed to
//! 1e-9 ft, so a pipe's slope keeps its digits on a run of 0.001 ft. For
//! `tools/re/pipe_constraints_vs_ifc.py` to hold against Revit's own export
//! with its property sets:
//!
//! ```bash
//! cargo run --profile ci -p rvt-probes --example probe_re610_pipe_constraints -- \
//!     MODEL.rvt > native.txt
//! python3 tools/re/pipe_constraints_vs_ifc.py native.txt revit-with-revit-sets.ifc
//! ```
//!
//! With `--dump ID`, every object of that pipe's record is printed first, each
//! as its class and its fields.

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document as nd;
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::partition_level_records::recover_partition_levels;
use std::collections::BTreeMap;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (path, dump) = match args.as_slice() {
        [path] => (path, None),
        [flag, id, path] if flag == "--dump" => {
            (path, Some(id.parse::<i64>().expect("an element id")))
        }
        _ => panic!("usage: probe_re610_pipe_constraints [--dump ID] MODEL.rvt"),
    };
    let mut rf = RevitFile::open(path).expect("open the project");
    let options = nd::Options {
        selected_classes: ["RbsPipeCurve".to_string()].into(),
        releases: nd::NATIVE_RELEASES,
        ..nd::Options::default()
    };
    let mut pipes = BTreeMap::new();
    nd::extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        if dump == Some(record.identity.element_id as i64) {
            for object in &graph.objects {
                println!("{} {}", object.class_name, object.fields);
            }
        }
        let Some(root) = only(graph, "RbsPipeCurve") else {
            return Ok(());
        };
        let design = only(graph, "PipeDomainDesignPropertyManager");
        let line = only(graph, "GLine").and_then(|line| {
            let origin = numbers(line.get("m_origin"))?;
            let direction = numbers(line.get("m_dirVec"))?;
            let params = numbers(line.get("m_endParams"))?;
            let ([o0, o1, o2], [d0, d1, d2], [t0, t1]) =
                (origin.as_slice(), direction.as_slice(), params.as_slice())
            else {
                return None;
            };
            let point =
                |t: f64| format!("{:.9},{:.9},{:.9}", o0 + d0 * t, o1 + d1 * t, o2 + d2 * t);
            Some(format!("start {} end {}", point(*t0), point(*t1)))
        });
        let float = |object: Option<&Fv>, name: &str| {
            object
                .and_then(|object| object.get(name))
                .and_then(Fv::as_f64)
                .map_or_else(|| "-".to_string(), |v| format!("{v:.9}"))
        };
        let int = |name: &str| {
            root.get(name)
                .and_then(Fv::as_i64)
                .map_or_else(|| "-".to_string(), |v| v.to_string())
        };
        pipes.insert(
            record.identity.element_id,
            format!(
                "{} outer {} inner {} level {} offsets {},{} reference {} justify {},{}",
                line.unwrap_or_else(|| "start - end -".to_string()),
                float(design, "m_dOuterDiameter"),
                float(design, "m_dInnerDiameter"),
                id_of(root.get("m_assocLevelId"))
                    .filter(|level| *level >= 0)
                    .or_else(|| id_of(root.get("m_idLevelStart")))
                    .unwrap_or(-1),
                float(Some(root), "m_dOffsetStart"),
                float(Some(root), "m_dOffsetEnd"),
                int("m_iEndReference"),
                int("m_eHorOffset"),
                int("m_eVertOffset"),
            ),
        );
        Ok(())
    })
    .expect("native records");
    for (id, line) in pipes {
        println!("pipe {id} {line}");
    }
    let version = rf.layout_release().unwrap_or(0);
    for level in recover_partition_levels(&mut rf, version).unwrap_or_default() {
        println!("level {} {}", level.element_id, level.name);
    }
}

/// The fields of the one object of `class` in a graph.
fn only<'a>(graph: &'a ObjectGraph, class: &str) -> Option<&'a Fv> {
    let mut found = graph
        .objects
        .iter()
        .filter(|object| object.class_name == class);
    match (found.next(), found.next()) {
        (Some(object), None) => Some(&object.fields),
        _ => None,
    }
}

fn numbers(value: Option<&Fv>) -> Option<Vec<f64>> {
    value?.as_array()?.iter().map(Fv::as_f64).collect()
}

fn id_of(value: Option<&Fv>) -> Option<i64> {
    let identifier = value?.get("m_id")?;
    identifier
        .get("m_id64")
        .or_else(|| identifier.get("m_id"))
        .and_then(Fv::as_i64)
}
