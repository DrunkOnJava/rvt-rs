//! RE-660: a view's own sun settings, and the fields of the record that
//! holds them.
//!
//! QUESTION under test: does a view's record carry the sun Revit draws it
//! with -- a still time, a study with its active frame, or a direction -- and
//! which fields of `SunAndShadowSettings` hold that sun?
//!
//! Output:
//!   views <n>
//!   sun <view id> <kind> <class> <study> <start> <end> frame <f> interval <i>
//!        azimuth <rad> altitude <rad> relative <b> | <name>
//!   sun <view id> - | <name>
//!   study <study> <start> <end> frame <f> interval <i> azimuth <rad>
//!          altitude <rad> relative <b> sunrise <b> | <name>
//!   record <owner view id> <field> <value> [<field> <value> ...]
//!   summary views <n> suns <n> kinds <study> <count> ... own <n>
//!          kinds <study> <count> ...
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re660_view_sun -- MODEL.rvt [--large-model]

use std::collections::BTreeMap;

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::views::{Sun, SunTime, ViewCatalog};
use serde_json::Value;

/// The scalar fields of a record, by name and by value.
type Scalars = Vec<(String, String)>;

/// The records of a file, by the view id that owns them.
type Records = Vec<(u64, Scalars)>;

/// The scalar fields of every `SunAndShadowSettings` record, by the view id
/// that owns it: what the record holds, before the catalog picks it apart.
fn raw_records(file: &mut RevitFile) -> anyhow::Result<Records> {
    let options = Options {
        selected_classes: ["SunAndShadowSettings".to_string()].into_iter().collect(),
        releases: native_document::NATIVE_RELEASES,
        max_graph_values: 1_000_000,
        ..Options::default()
    };
    let mut records: Records = Vec::new();
    native_document::extract_graphs(file, &options, |record| {
        if record.class_name.as_deref() != Some("SunAndShadowSettings") {
            return Ok(());
        }
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        let fields = root.fields.to_json();
        let owner = fields
            .pointer("/m_ownerDBViewId/m_id/m_id64")
            .or_else(|| fields.pointer("/m_ownerDBViewId/m_id/m_id"))
            .and_then(Value::as_i64)
            .and_then(|id| u64::try_from(id).ok())
            .unwrap_or_default();
        let mut scalars: Vec<(String, String)> = fields
            .as_object()
            .map(|fields| {
                fields
                    .iter()
                    .filter_map(|(name, value)| {
                        let text = match value {
                            Value::Number(number) => number.to_string(),
                            Value::Bool(value) => value.to_string(),
                            Value::String(value) => value.clone(),
                            _ => return None,
                        };
                        Some((name.clone(), text))
                    })
                    .collect()
            })
            .unwrap_or_default();
        scalars.sort();
        records.push((owner, scalars));
        Ok(())
    })?;
    Ok(records)
}

/// A packed date and time, as the catalog reads it.
fn text_of(time: &SunTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        time.year, time.month, time.day, time.hour, time.minute
    )
}

/// The end of a study, when the record holds a readable one.
fn end_of(sun: &Sun) -> String {
    sun.end
        .map(|time| text_of(&time))
        .unwrap_or_else(|| "-".to_string())
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .expect("usage: MODEL.rvt [--large-model]");
    let large_model = std::env::args().any(|arg| arg == "--large-model");
    let mut file =
        RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, large_model))?;
    let catalog = ViewCatalog::read(&mut file)?;
    let records = raw_records(&mut file)?;
    println!("views {}", catalog.views.len());

    let mut studies: BTreeMap<String, usize> = BTreeMap::new();
    let mut suns = 0usize;
    for view in &catalog.views {
        match view.sun.as_ref() {
            Some(sun) => {
                suns += 1;
                *studies.entry(format!("{:?}", sun.study)).or_default() += 1;
                println!(
                    "sun {} {:?} {} {:?} {} {} frame {} interval {} azimuth {:.6} altitude {:.6} relative {} | {}",
                    view.id,
                    view.kind,
                    view.class,
                    sun.study,
                    text_of(&sun.start),
                    end_of(sun),
                    sun.frame,
                    sun.interval,
                    sun.azimuth,
                    sun.altitude,
                    sun.relative_to_view,
                    view.name
                );
            }
            None => println!("sun {} - | {}", view.id, view.name),
        }
    }
    for study in &catalog.sun_studies {
        println!(
            "study {:?} {} {} frame {} interval {} azimuth {:.6} altitude {:.6} relative {} sunrise {} | {}",
            study.study,
            text_of(&study.start),
            study
                .end
                .map(|time| text_of(&time))
                .unwrap_or_else(|| "-".to_string()),
            study.frame,
            study.interval,
            study.azimuth,
            study.altitude,
            study.relative_to_view,
            study.sunrise_to_sunset,
            study.name
        );
    }
    for (owner, fields) in &records {
        let line = fields
            .iter()
            .map(|(name, value)| format!("{name} {value}"))
            .collect::<Vec<_>>()
            .join(" ");
        println!("record {owner} {line}");
    }
    let own: BTreeMap<String, usize> =
        catalog
            .sun_studies
            .iter()
            .fold(BTreeMap::new(), |mut counts, study| {
                *counts.entry(format!("{:?}", study.study)).or_default() += 1;
                counts
            });
    let kinds = |counts: &BTreeMap<String, usize>| {
        counts
            .iter()
            .map(|(study, count)| format!("{study} {count}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    println!(
        "summary views {} suns {suns} kinds {} own {} kinds {}",
        catalog.views.len(),
        kinds(&studies),
        catalog.sun_studies.len(),
        kinds(&own)
    );
    Ok(())
}
