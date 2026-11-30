//! #2218 step 1: which records hold a project's site location, read through the
//! file's own schema rather than by value.
//!
//! FACT under test: every Revit 2023 to 2026 save scanned by bytes
//! (`research-tools/2218/` on `refs/archive/2026-11-30/2218-site-scout`, 11
//! local models) holds Revit's exported `IfcSite.RefLatitude` and
//! `RefLongitude` once, as two adjacent f64 radians, and `Formats/Latest`
//! declares a class `GeoSite` whose first fields are `m_dLatitude`,
//! `m_dLongitude`, `m_dTimeZone`, `m_dElevation`,
//! `m_dWinterDryBulbTemperature` and `m_ClearnessNumber`, in the order the
//! bytes run. Hypothesis: a `GeoSite` object sits in the graph of a record
//! whose class names a location, and its two angles, turned into degrees,
//! minutes, seconds and millionths (cut), equal the export's.
//!
//! Output, one line per item:
//!   class <name> <records> ids=<first ids>    record classes whose name holds Geo, Site,
//!                                             Location, Position, Survey or BasePoint
//!   rec <id> <class> owner=<id> objects=<n>   each such record (and, with PROBE_ALL=1,
//!                                             every record whose graph holds a matching object)
//!   obj <id> <class> obj<n> <class> <fields as JSON>
//!                                             each object of such a class in that graph
//!   site <id> lat=<d,m,s,u> lon=<d,m,s,u> tz=<h> elev=<x> winter=<x> clear=<x>
//!                                             each GeoSite object's values
//!
//! Verify: compare each `site` line's lat and lon with the model's Revit
//! export `IFCSITE(...,(d,m,s,u),(d,m,s,u),...)`.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2218_geo_site -- MODEL.rvt
//!   PROBE_ALL=1 ...   decode every record's graph (slow on large models)

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;

const FIELD_CHARS: usize = 1200;
const WORDS: [&str; 6] = ["geo", "site", "location", "position", "survey", "basepoint"];

fn matches(class: &str) -> bool {
    let lower = class.to_ascii_lowercase();
    WORDS.iter().any(|word| lower.contains(word))
}

fn clip(text: String) -> String {
    if text.chars().count() <= FIELD_CHARS {
        text
    } else {
        let head: String = text.chars().take(FIELD_CHARS).collect();
        format!("{head}...")
    }
}

/// Degrees, minutes, seconds and millionths of a second, each cut, with the sign on every part as IFC writes it.
fn dms(radians: f64) -> String {
    let degrees = radians.to_degrees();
    let sign = if degrees < 0.0 { -1 } else { 1 };
    let degrees = degrees.abs();
    let d = degrees.trunc();
    let minutes = (degrees - d) * 60.0;
    let m = minutes.trunc();
    let seconds = (minutes - m) * 60.0;
    let s = seconds.trunc();
    let u = ((seconds - s) * 1e6).trunc();
    format!(
        "({},{},{},{})",
        sign * d as i64,
        sign * m as i64,
        sign * s as i64,
        sign * u as i64
    )
}

fn number(fields: &Fv, name: &str) -> String {
    fields
        .get(name)
        .and_then(Fv::as_f64)
        .map_or_else(|| "-".to_string(), |v| format!("{v}"))
}

fn report(id: u64, graph: &ObjectGraph) {
    for (index, object) in graph.objects.iter().enumerate() {
        if !matches(&object.class_name) {
            continue;
        }
        println!(
            "obj {id} {} obj{index} {}",
            object.class_name,
            clip(object.fields.to_string())
        );
        if object.class_name == "GeoSite" {
            let lat = object.fields.get("m_dLatitude").and_then(Fv::as_f64);
            let lon = object.fields.get("m_dLongitude").and_then(Fv::as_f64);
            println!(
                "site {id} lat={} lon={} tz={} elev={} winter={} clear={}",
                lat.map_or_else(|| "-".to_string(), dms),
                lon.map_or_else(|| "-".to_string(), dms),
                number(&object.fields, "m_dTimeZone"),
                number(&object.fields, "m_dElevation"),
                number(&object.fields, "m_dWinterDryBulbTemperature"),
                number(&object.fields, "m_ClearnessNumber"),
            );
        }
    }
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let all = std::env::var("PROBE_ALL").is_ok_and(|v| v == "1");
    let mut rf = RevitFile::open(&path)?;

    let mut census: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    extract_graphs(
        &mut rf,
        &Options {
            graph_classes: Some(BTreeSet::new()),
            ..Options::default()
        },
        |record| {
            if let Some(class) = record.class_name {
                if matches(&class) {
                    census
                        .entry(class)
                        .or_default()
                        .push(record.identity.element_id);
                }
            }
            Ok(())
        },
    )?;
    for (class, ids) in &census {
        let first: Vec<String> = ids.iter().take(8).map(u64::to_string).collect();
        println!("class {class} {} ids={}", ids.len(), first.join(","));
    }

    let classes: BTreeSet<String> = census.keys().cloned().collect();
    let options = if all {
        Options {
            graph_classes: None,
            ..Options::default()
        }
    } else {
        Options {
            selected_classes: classes,
            ..Options::default()
        }
    };
    if !all && census.is_empty() {
        println!("no record class names a location; rerun with PROBE_ALL=1");
        return Ok(());
    }
    extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let class = record.class_name.as_deref().unwrap_or("-");
        if all && !matches(class) && !graph.objects.iter().any(|o| matches(&o.class_name)) {
            return Ok(());
        }
        let id = record.identity.element_id;
        println!(
            "rec {id} {class} owner={} objects={}",
            record.identity.owning_element_id,
            graph.objects.len()
        );
        report(id, graph);
        Ok(())
    })?;
    Ok(())
}
