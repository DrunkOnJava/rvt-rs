//! #2218 step 2: where the coordinate reference system a Revit IFC export names
//! (`IfcProjectedCRS`, the target of its `IfcMapConversion`) comes from.
//!
//! revit-ifc (source 5) takes the EPSG code from the export setup's
//! `GeoRefEPSGCode` when that is set, and otherwise from the EPSG alias in the
//! document's `SiteLocation.GeoCoordinateSystemDefinition`; with neither it
//! writes no map conversion (`Source/Revit.IFC.Export/Exporter/Exporter.cs`,
//! `ExportIFCMapConversion`; `Source/Revit.IFC.Common/Utility/OptionsUtil.cs`,
//! `GetEPSGCodeFromGeoCoordDef`). It keeps the setups it saves in the document
//! as JSON (`Source/Revit.IFC.Export/Utility/IFCExportConfigurationsMap.cs`),
//! which RE-505 found stored as UTF-16 text in a partition. RE-505 read
//! `GeoSite.m_geoCoordinateSystem` empty on every file, the BIM4LCA files
//! included, whose exports name EPSG:3879.
//!
//! FACT (measured, Measure 46596550041 at `dda92b43`, RE-505 §6): each of the 12
//! BIM4LCA files stores an export setup whose `GeoRefEPSGCode` is the code its
//! export names (`3879`, written `EPSG:3879`), ten of them also one naming
//! `3857`, and neither site-definition marker occurs as text in any partition; Core Interior, the control, stores setup
//! entries with no code, as its export writes no map conversion.
//!
//! Output, one line per item:
//!   setup <stream> @<offset> epsg=<code|empty|none> crs=<name|empty|none> site_placement=<n|none> name=<JSON string|none>
//!                                 each stored setup (a JSON object holding `IFCVersion`)
//!   setups <n>                    how many were found (copies of one setup count apart)
//!   count <text> u16=<n> u8=<n>   occurrences over every partition, in UTF-16LE and UTF-8, of the
//!                                 key `GeoRefEPSGCode` (a setup in any form names it) and of the two
//!                                 markers revit-ifc reads a site's CRS definition by,
//!                                 `ProjectedCoordinateSystem` and `EPSG Code`
//!   unread <stream>: <error>      a partition that could not be inflated
//!
//! A setup can hold local file paths, so only these three keys and its name are
//! printed. The name is what Revit's export takes to pick a stored setup (the
//! ADN exporter app bundle's `exportSettingName`); it is typed by whoever saved
//! the setup, so run this only on files whose contents are public (Measure's
//! reference models; never a held-out or Snowdon file). `site_placement` is revit-ifc's `SiteTransformBasis`
//! (`Source/Revit.IFC.Common/Enums/CommonEnum.cs`).
//!
//! Verify: compare each `setup` line's `epsg` with the `IFCPROJECTEDCRS` name in
//! the model's Revit export.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2218_crs_source -- MODEL.rvt

use rvt::RevitFile;
use serde_json::{Map, Value};

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_2218_crs_source MODEL.rvt"))?;
    let mut rf = RevitFile::open(&path)?;
    let mut found = 0usize;
    let texts = ["GeoRefEPSGCode", "ProjectedCoordinateSystem", "EPSG Code"];
    let mut counts = [(0usize, 0usize); 3];
    for stream in rf.partition_stream_names() {
        let inflated = match rf.inflated_partition(&stream) {
            Ok(inflated) => inflated,
            Err(e) => {
                println!("unread {stream}: {e}");
                continue;
            }
        };
        let buf = inflated.bytes();
        for (text, (u16s, u8s)) in texts.iter().zip(counts.iter_mut()) {
            let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
            *u16s += memchr::memmem::find_iter(buf, &wide).count();
            *u8s += memchr::memmem::find_iter(buf, text.as_bytes()).count();
        }
        let mut from = 0;
        while let Some(at) = memchr::memmem::find(&buf[from..], b"{\0\"\0") {
            let start = from + at;
            let (text, len) = utf16_run(&buf[start..]);
            from = start + len.max(2);
            // A setup runs to some thousands of characters; a shorter run is
            // some other text.
            if text.len() < 40 {
                continue;
            }
            // The text may run on past the object's closing brace, so only
            // the first value is parsed.
            let Some(Ok(value)) = serde_json::Deserializer::from_str(&text)
                .into_iter::<Value>()
                .next()
            else {
                continue;
            };
            let mut setups = Vec::new();
            collect_setups(&value, &mut setups);
            for setup in setups {
                found += 1;
                println!(
                    "setup {stream} @{start} epsg={} crs={} site_placement={} name={}",
                    key(setup, "GeoRefEPSGCode"),
                    key(setup, "GeoRefCRSName"),
                    key(setup, "SitePlacement"),
                    setup
                        .get("Name")
                        .map_or_else(|| "none".to_string(), Value::to_string)
                );
            }
        }
    }
    println!("setups {found}");
    for (text, (u16s, u8s)) in texts.iter().zip(counts) {
        println!("count {text} u16={u16s} u8={u8s}");
    }
    Ok(())
}

/// The UTF-16LE text at the start of `bytes`, up to the first unit that is a
/// control character other than a tab or line break, and the bytes it takes.
fn utf16_run(bytes: &[u8]) -> (String, usize) {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit >= 0x20 || matches!(unit, 0x09 | 0x0a | 0x0d))
        .collect();
    (String::from_utf16_lossy(&units), units.len() * 2)
}

/// Every object in `value` that holds `IFCVersion`, an export setup's key.
fn collect_setups<'a>(value: &'a Value, out: &mut Vec<&'a Map<String, Value>>) {
    match value {
        Value::Object(map) => {
            if map.contains_key("IFCVersion") {
                out.push(map);
            }
            for inner in map.values() {
                collect_setups(inner, out);
            }
        }
        Value::Array(items) => {
            for inner in items {
                collect_setups(inner, out);
            }
        }
        _ => {}
    }
}

fn key(setup: &Map<String, Value>, name: &str) -> String {
    match setup.get(name) {
        None => "none".to_string(),
        Some(Value::String(s)) if s.is_empty() => "empty".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    }
}
