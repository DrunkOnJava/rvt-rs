//! RE-511: the native records of Revit 2008 to 2010, one gzip member a
//! partition, frame and decode, and their saved parameters are read.
//!
//! The four files RE-511 measures (closed source, not redistributable) are
//! read from `RVT_PRE2011_DIR` by name: every partition's member splits into
//! its three channels' sections, one current record of each element the
//! element table lists, the graphs of all but the counted refusals decode
//! (`VarSketch`, `RefPlane`, `Viewport`, as on later releases), and the
//! elements `iter_elements` walks have RE-511 §4's saved parameter values.
//! Skips what is absent.

use rvt::RevitFile;
use rvt::research::native_document::{self, FRAMED_RELEASES, Options};
use rvt::research::native_element_parameters::read;
use rvt::walker::iter_elements;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// (file, release, elements the element table lists, graphs that decode,
/// saved parameter values of the walked elements), as RE-511 §3 and §4
/// measured them.
const FILES: [(&str, u32, usize, usize, usize); 4] = [
    (
        "4_Cell_Road_Minor_Bridge_6337.rvt",
        2008,
        17_949,
        17_769,
        721,
    ),
    ("6_doors__u_can_edit_7850.rvt", 2009, 25_053, 24_793, 1_154),
    ("BatchPrintInitial.rvt", 2009, 1_133, 1_133, 54),
    ("METALAIRE_VAV_Box_Schedule.rvt", 2010, 4_669, 4_656, 8),
];

#[test]
fn revit_2008_to_2010_native_records_frame_and_decode() {
    let Some(dir) = std::env::var_os("RVT_PRE2011_DIR").map(PathBuf::from) else {
        eprintln!("skip: RVT_PRE2011_DIR unset");
        return;
    };
    for (name, release, elements, graphs, values) in FILES {
        let path = dir.join(name);
        if !path.exists() {
            eprintln!("skip: {} absent", path.display());
            continue;
        }
        let mut file = RevitFile::open(&path).expect("open");
        assert_eq!(file.layout_release().expect("release"), release, "{name}");
        let options = Options {
            releases: FRAMED_RELEASES,
            ..Default::default()
        };
        let (mut records, mut decoded) = (0usize, 0usize);
        let summary = native_document::extract(&mut file, &options, |record| {
            records += 1;
            decoded += usize::from(record.graph.is_some());
            Ok(())
        })
        .expect("the native records are read");
        assert_eq!(summary.indexed_elements, elements, "{name}: elements");
        assert_eq!(records, elements, "{name}: one current record per element");
        assert_eq!(decoded, graphs, "{name}: graphs");
        let ids: BTreeSet<u64> = iter_elements(&mut file)
            .expect("walk the elements")
            .filter_map(|element| element.id.map(u64::from))
            .collect();
        let read = read(&mut file, &ids).expect("read the saved parameters");
        let found: usize = read.elements.values().map(Vec::len).sum();
        assert_eq!(found, values, "{name}: saved parameter values");
    }
}
