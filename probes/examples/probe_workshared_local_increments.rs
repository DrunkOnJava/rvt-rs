//! Probe: `Global/DocumentIncrementTable` routing and native extraction on
//! workshared local saves where `m_increments` keeps the central model's
//! multi-increment history while `m_localIncrements` compacts local storage
//! into a single `Partitions/0` increment.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_workshared_local_increments -- \
//!     [--large-model] [--max-stream-bytes BYTES] MODEL.rvt ...

use anyhow::Result;
use rvt::cli::open_limits;
use rvt::research::{
    native_document, native_element_parameters, native_index, native_phases, schema_registry,
};
use rvt::{RevitFile, walker};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn parse_args() -> Result<(bool, Option<u64>, Vec<String>)> {
    let mut large_model = false;
    let mut max_stream_bytes = None;
    let mut files = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--large-model" => large_model = true,
            "--max-stream-bytes" => {
                let raw = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing value for --max-stream-bytes"))?;
                max_stream_bytes = Some(raw.parse::<u64>()?);
            }
            _ => files.push(arg),
        }
    }
    if files.is_empty() {
        anyhow::bail!(
            "usage: probe_workshared_local_increments [--large-model] [--max-stream-bytes BYTES] MODEL.rvt ..."
        );
    }
    Ok((large_model, max_stream_bytes, files))
}

fn probe(path: &str, large_model: bool, max_stream_bytes: Option<u64>) -> Result<String> {
    let file = std::path::Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let limits = open_limits(max_stream_bytes, None, large_model);
    let mut rf = RevitFile::open_with_limits(path, limits)?;
    let meta = rf.metadata()?;
    let present: BTreeSet<u32> = rf
        .partition_stream_names()
        .iter()
        .filter_map(|name| name.strip_prefix("Partitions/")?.parse().ok())
        .collect();

    let registry =
        schema_registry::parse(&native_document::read_single(&mut rf, "Formats/Latest")?)?;
    let episodes = native_index::creation_episodes(
        &native_document::read_single(&mut rf, "Global/History")?,
        &registry,
    )?;
    let release = rf.layout_release()?;
    let index = native_index::parse(
        &native_document::read_single(&mut rf, "Global/ElemTable")?,
        &registry,
        &episodes,
        release,
    )?;
    let inc_bytes = native_document::read_single(&mut rf, "Global/DocumentIncrementTable")?;
    let (storage_ok, storage_len, storage_err, routed_ok, routed_err, routed_dist) =
        match native_index::storage_increments(&inc_bytes, &registry) {
            Ok(incs) => {
                let mut ok = 0usize;
                let mut err = 0usize;
                let mut dist: BTreeMap<String, usize> = BTreeMap::new();
                for id in index.identities.values() {
                    match native_index::route_episode(id.stored_revision, &incs, &present) {
                        Ok(part) => {
                            ok += 1;
                            *dist.entry(part.to_string()).or_insert(0) += 1;
                        }
                        Err(_) => err += 1,
                    }
                }
                (true, Some(incs.len()), None, ok, err, dist)
            }
            Err(error) => (
                false,
                None,
                Some(format!("{error:#}")),
                0,
                index.identities.len(),
                BTreeMap::new(),
            ),
        };

    let options = native_document::Options {
        channels: BTreeSet::from([101]),
        ..native_document::Options::default()
    };
    let mut emitted_101 = 0usize;
    let (extract_ok, selected_without_records, extract_err) =
        match native_document::extract(&mut rf, &options, |_| {
            emitted_101 += 1;
            Ok(())
        }) {
            Ok(summary) => (true, summary.selected_ids_without_records.len(), None),
            Err(error) => (false, 0, Some(format!("{error:#}"))),
        };

    let (phases_count, phase_names, phases_err) = match native_phases::compute_phase_filter(&mut rf)
    {
        Ok(filter) => {
            let names: Vec<String> = filter
                .order
                .iter()
                .filter_map(|id| filter.names.get(id).cloned())
                .collect();
            (filter.order.len(), names, filter.read_error)
        }
        Err(error) => (0, Vec::new(), Some(format!("{error:#}"))),
    };

    let element_ids: BTreeSet<u64> = walker::iter_elements_with_limits(
        &mut rf,
        walker::PRODUCTION_ELEMENT_MIN_SCORE,
        walker::WalkerLimits::default(),
    )
    .map(|iter| {
        iter.filter_map(|element| element.id.map(u64::from))
            .collect()
    })
    .unwrap_or_default();
    let (saved_param_elements, saved_param_err) =
        match native_element_parameters::read(&mut rf, &element_ids) {
            Ok(saved) => (saved.elements.len(), None),
            Err(error) => (0, Some(format!("{error:#}"))),
        };

    let unread: Vec<_> = rf
        .unread_streams()
        .iter()
        .map(|s| format!("{}:{}", s.name, s.kind.as_str()))
        .collect();

    Ok(json!({
        "file": file,
        "revit_version": meta.revit_version,
        "worksharing": meta.worksharing,
        "workshared": meta.workshared,
        "present_partitions": present,
        "unread_streams": unread,
        "storage_increments_ok": storage_ok,
        "storage_increments_len": storage_len,
        "storage_increments_error": storage_err,
        "indexed_elements": index.identities.len(),
        "routed_ok": routed_ok,
        "routed_err": routed_err,
        "routed_partitions": routed_dist,
        "native_extract_ok": extract_ok,
        "native_emitted_channel_101": emitted_101,
        "native_selected_without_records": selected_without_records,
        "native_extract_error": extract_err,
        "phases_count": phases_count,
        "phase_names": phase_names,
        "phases_error": phases_err,
        "decoded_element_ids": element_ids.len(),
        "saved_parameter_elements": saved_param_elements,
        "saved_parameters_error": saved_param_err,
    })
    .to_string())
}

fn main() -> Result<()> {
    let (large_model, max_stream_bytes, files) = parse_args()?;
    for path in files {
        println!("{}", probe(&path, large_model, max_stream_bytes)?);
    }
    Ok(())
}
