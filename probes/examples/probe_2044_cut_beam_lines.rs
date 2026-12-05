//! #2044: why a beam a column cuts (RE-122) gets no location line, and which
//! length Revit's export gives it.
//!
//! FACT TO VERIFY: `attach_beam_axes` skips every structural-framing element
//! a column cuts (`beam_column_cut`: the element carries
//! `BEAM_BODY_SOURCE_FIELD`) before it looks for a line, so such a beam gets
//! no `Length`, `Span`, `Slope` or `Roll` from one. Only the 32-bit record path
//! (`recover_2023_records`, Revit 2023 and earlier) cuts a beam at a column,
//! so this touches no 2024 to 2027 file. A cut beam's record box fields are the
//! cut box's by then (`apply_beam_column_trim`), so the line, which runs to the
//! column centres, would also fail the reader's inside-the-box test. `probe_1697_beam_lines` reads lines only on 2024 to
//! 2027 (`scan_bounded_lines`), so on Revit 2023 it printed none for the held-out
//! `modelo_bim`'s 8 beams; this probe reads them as the exporter does
//! (`scan_beam_lines`, on the releases `beam_axis_read_on` names).
//!
//! It prints, per structural-framing element, the line `probe_1697_beam_lines`
//! prints (so `tools/re/beam_lines_vs_ifc.py` holds the line against Revit's
//! `Length`, `Span`, `Slope` and `Roll`), and for a cut beam with a line a
//! `beam <id> cut run <feet>` line: the cut box's extent along the line in
//! plan, the other length Revit's export could give. Its counts go on
//! `native readers: beam lines:` lines, which `tools/ci/scrub-holdout-results.sh`
//! keeps for a held-out model; the per-beam lines carry ElementIds and are
//! dropped there.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2044_cut_beam_lines -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::element_record_beam_cuts::BEAM_BODY_SOURCE_FIELD;
use rvt::research::partition_beam_axes::{
    END_TOLERANCE_FEET, beam_axis_read_on, beam_body, scan_beam_lines,
};
use rvt::research::partition_schema_mvp::{
    BEAM_ROTATION_FIELD, beam_axis_from_fields, element_record_bbox, recover_partition_schema_mvp,
};
use rvt::walker::{DecodedElement, InstanceField, WalkerLimits};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn rotation(element: &DecodedElement) -> Option<f64> {
    element.fields.iter().find_map(|(name, value)| match value {
        InstanceField::Float { value, .. } if name == BEAM_ROTATION_FIELD => Some(*value),
        _ => None,
    })
}

fn main() -> rvt::Result<()> {
    let path = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: probe_2044_cut_beam_lines MODEL.rvt"),
    );
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let mvp = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let beams: Vec<&DecodedElement> = mvp
        .products
        .iter()
        .filter(|element| element.class == "StructuralFraming" && element.id.is_some())
        .collect();
    let ids: BTreeSet<u32> = beams.iter().filter_map(|beam| beam.id).collect();
    let (lines, from_current) = if beam_axis_read_on(version) {
        scan_beam_lines(&mut rf, version, &ids)?
    } else {
        (BTreeMap::new(), BTreeSet::new())
    };
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for beam in &beams {
        let id = beam.id.expect("filtered");
        let attached = beam_axis_from_fields(&beam.fields).is_some();
        let cut = beam
            .fields
            .iter()
            .any(|(name, _)| name == BEAM_BODY_SOURCE_FIELD);
        *counts.entry("framing").or_default() += 1;
        if cut {
            *counts.entry("column_cut").or_default() += 1;
        }
        let rotation = rotation(beam).map_or("none".to_string(), |value| format!("{value:.9}"));
        let Some(line) = lines.get(&id) else {
            if cut {
                *counts.entry("column_cut no_line").or_default() += 1;
            }
            println!(
                "beam {id} line 0 attached {} cut {}",
                u8::from(attached),
                u8::from(cut)
            );
            continue;
        };
        let (start, end) = (line.start(), line.end());
        let delta: Vec<f64> = (0..3).map(|axis| end[axis] - start[axis]).collect();
        let length = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
        let bbox = element_record_bbox(beam);
        let (inside, closes) = match bbox {
            Some(bbox) => {
                let inside = [start, end].iter().all(|p| {
                    (0..3).all(|axis| {
                        p[axis] >= bbox[axis] - END_TOLERANCE_FEET
                            && p[axis] <= bbox[axis + 3] + END_TOLERANCE_FEET
                    })
                });
                (
                    u8::from(inside).to_string(),
                    u8::from(beam_body(bbox, start, end).is_some()).to_string(),
                )
            }
            None => ("-".to_string(), "-".to_string()),
        };
        println!(
            "beam {id} line 1 attached {} cut {} rotation {rotation} inside {inside} closes {closes} \
             start {:.9} {:.9} {:.9} end {:.9} {:.9} {:.9} length {length:.9}",
            u8::from(attached),
            u8::from(cut),
            start[0],
            start[1],
            start[2],
            end[0],
            end[1],
            end[2],
        );
        if !cut {
            continue;
        }
        *counts.entry("column_cut line").or_default() += 1;
        if inside == "1" {
            *counts.entry("column_cut line inside_cut_box").or_default() += 1;
        }
        if from_current.contains(&id) {
            *counts
                .entry("column_cut line from_current_copy")
                .or_default() += 1;
        }
        let plan = delta[0].hypot(delta[1]);
        if let Some(bbox) = bbox.filter(|_| plan > 0.0) {
            let run = (delta[0] / plan).abs() * (bbox[3] - bbox[0])
                + (delta[1] / plan).abs() * (bbox[4] - bbox[1]);
            println!("beam {id} cut run {run:.9}");
            if run < plan {
                *counts
                    .entry("column_cut line longer_than_cut_run")
                    .or_default() += 1;
            }
        }
    }
    let listed: Vec<String> = counts
        .iter()
        .map(|(key, count)| format!("{key} {count}"))
        .collect();
    println!(
        "native readers: beam lines: release {version} lines_read_on_release {}; {}",
        u8::from(beam_axis_read_on(version)),
        listed.join(", ")
    );
    Ok(())
}
