//! #2290: read the native records of a project's linked models and print the
//! fields that name each link and place it.
//!
//! A link is an `RvtLinkSymbol` (its type) and an `RvtLinkInstance` (one
//! placement of it). The probe prints, for every record of either class, its
//! decode status and the fields `research::native_linked_models` reads:
//! `SymbolInfo.m_name`, the symbol's saved path, `InstanceInfo.m_symbolId`
//! and `InstanceInfo.m_Trf`. Where the class saves it, the symbol's
//! `m_externalTrans` is printed beside those fields; the reader does not use
//! it. `InstanceInfo.m_Trf` is the stored transform, not the API's
//! `GetTotalTransform()`.
//!
//! On `corpus/original-linked-2020/linked-host-2020.rvt` it prints one type,
//! 2487, and two instances: 2488, turned by 30 degrees about z and at
//! (30, 5, 0) feet, and 2490, by -45 degrees and at (55, 15, 2) (RE-605). Each
//! line of a record says `status=complete_bounded_graph`, and the last one
//! `records=3 without_graph=0 unread_partitions=[]`.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2290_native_links -- FILE.rvt

use rvt::RevitFile;
use rvt::research::native_document::{self, NATIVE_RELEASES, Options};
use rvt::research::native_parameters::ObjectGraph;
use std::collections::BTreeSet;

fn print_link(graph: &ObjectGraph, class: &str) -> anyhow::Result<()> {
    for object in &graph.objects {
        match (class, object.class_name.as_str()) {
            ("RvtLinkSymbol", "SymbolInfo") => {
                if let Some(value) = object.fields.get("m_name") {
                    println!("  SymbolInfo.m_name {}", serde_json::to_string(value)?);
                }
            }
            ("RvtLinkSymbol", "RvtLinkSymbol") => {
                if let Some(value) = object.fields.get("m_externalTrans") {
                    println!(
                        "  RvtLinkSymbol.m_externalTrans {}",
                        serde_json::to_string(value)?
                    );
                }
                let path = object
                    .fields
                    .get("m_otherDocModelLocation")
                    .and_then(|location| location.get("m_lastKnownModelPath"))
                    .and_then(|path| path.get("m_path"));
                if let Some(value) = path {
                    println!(
                        "  RvtLinkSymbol.m_otherDocModelLocation.m_lastKnownModelPath.m_path {}",
                        serde_json::to_string(value)?
                    );
                }
            }
            ("RvtLinkInstance", "InstanceInfo") => {
                if let Some(value) = object.fields.get("m_symbolId") {
                    println!(
                        "  InstanceInfo.m_symbolId {}",
                        serde_json::to_string(value)?
                    );
                }
                if let Some(value) = object.fields.get("m_Trf") {
                    println!("  InstanceInfo.m_Trf {}", serde_json::to_string(value)?);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .expect("usage: probe_2290_native_links -- FILE.rvt");
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let options = Options {
        selected_classes: BTreeSet::from([
            "RvtLinkSymbol".to_string(),
            "RvtLinkInstance".to_string(),
        ]),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut records = 0;
    let mut without_graph = 0;
    let summary = native_document::extract_graphs(&mut rf, &options, |record| {
        records += 1;
        let id = record.identity.element_id;
        let class = record.class_name.as_deref().unwrap_or("unknown");
        println!(
            "{class} {id} status={} diagnostic={:?}",
            record.status, record.diagnostic
        );
        if let Some(graph) = record.graph.as_ref() {
            print_link(graph, class)?;
        } else {
            without_graph += 1;
        }
        Ok(())
    })?;
    println!(
        "records={records} without_graph={without_graph} unread_partitions={:?}",
        summary.unread_partitions
    );
    Ok(())
}
