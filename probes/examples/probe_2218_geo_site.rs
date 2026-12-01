//! #2218 step 1 (RE-505): which records hold a project's site location, read through
//! the file's own schema rather than by value.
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
//!   class <name> <records> ids=<first ids>    record classes that start with `Geo` or are
//!                                             `BasePoint` or `ActiveGeoLocationTrackingElement`
//!   rec <id> <class> owner=<id> objects=<n>   each such record (and, when no record class
//!                                             matches, every record whose graph holds such an object)
//!   obj <id> <class> obj<n> <class> <fields as JSON>
//!                                             every object of that record's graph, whole
//!   site <id> lat=<d,m,s,u> lon=<d,m,s,u> tz=<h> elev=<x> winter=<x> clear=<x>
//!                                             each GeoSite object's values
//!   stable lat_deg=.. lon_deg=.. origin_ft=e,n,z turn_deg=.. name=..
//!                                             what RevitFile::site_location returns (or `stable none`)
//!
//! Its output gives a project's latitude, longitude, place name and position in full, which pin a building:
//! a reporter running it on a file that cannot leave their machine should not post the output as it is
//! (`rvt-info --site --redact` gives the marker instead).
//!
//! Verify: compare each `site` line's lat and lon with the model's Revit
//! export `IFCSITE(...,(d,m,s,u),(d,m,s,u),...)`.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2218_geo_site -- MODEL.rvt
//!   PROBE_ALL=1 ...   decode every record's graph (slow on large models); done anyway when no
//!                     record class matches

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;

fn matches(class: &str) -> bool {
    (class.starts_with("Geo") && !class.starts_with("Geom"))
        || class == "BasePoint"
        || class == "ActiveGeoLocationTrackingElement"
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
        println!(
            "obj {id} {} obj{index} {}",
            object.class_name, object.fields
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
    let mut all = std::env::var("PROBE_ALL").is_ok_and(|v| v == "1");
    let mut rf = RevitFile::open(&path)?;

    // The stable entry point's answer (RevitFile::site_location), which tools/re/geo_site_vs_ifc.py also checks;
    // first, so a release the census below refuses still says what site_location gives.
    match rf.site_location() {
        Some(site) => println!(
            "stable lat_deg={:.12} lon_deg={:.12} origin_ft={:.9},{:.9},{:.9} turn_deg={:.12} name={}",
            site.latitude_degrees,
            site.longitude_degrees,
            site.internal_origin_in_shared_feet[0],
            site.internal_origin_in_shared_feet[1],
            site.internal_origin_in_shared_feet[2],
            site.internal_x_axis_turn_degrees,
            site.name.as_deref().unwrap_or("-"),
        ),
        None => println!("stable none"),
    }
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

    if census.is_empty() {
        println!("no record class matches: every record's graph is read");
        all = true;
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
