//! RE-511: the native records of Revit 2008 to 2010, one gzip member a
//! partition, frame and decode, and their saved parameters are read.
//!
//! The four files RE-511 measures (closed source, not redistributable) are
//! found in `RVT_PRE2011_DIR` by their SHA-256: every partition's member splits into
//! its three channels' sections, one current record of each element the
//! element table lists, the graphs of all but the counted refusals decode
//! (`VarSketch`, `RefPlane`, `Viewport`, as on later releases), and the
//! elements `iter_elements` walks have RE-511 §4's saved parameter values.
//! Skips what is absent.

use rvt::RevitFile;
use rvt::research::native_document::{self, FRAMED_RELEASES, Options};
use rvt::research::native_element_parameters::read;
use rvt::walker::iter_elements;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// (the start of the file's SHA-256, release, elements the element table lists,
/// graphs that decode, saved parameter values of the walked elements), as RE-511
/// §1, §3 and §4 give them. The values of the first 2009 file are those since RE-515,
/// which names 21 more. The other 2009 file hasn't been read since.
const FILES: [(&str, u32, usize, usize, usize); 4] = [
    ("8843cc306643", 2008, 17_949, 17_769, 721),
    ("e5210c8d8b21", 2009, 25_053, 24_793, 1_175),
    ("e03dc3b19faa", 2009, 1_133, 1_133, 54),
    ("7b04b3f5feb9", 2010, 4_669, 4_656, 8),
];

#[test]
fn revit_2008_to_2010_native_records_frame_and_decode() {
    let Some(dir) = std::env::var_os("RVT_PRE2011_DIR").map(PathBuf::from) else {
        eprintln!("skip: RVT_PRE2011_DIR unset");
        return;
    };
    let held: BTreeMap<String, PathBuf> = std::fs::read_dir(&dir)
        .expect("RVT_PRE2011_DIR is a folder")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "rvt"))
        .map(|path| {
            let hash = Sha256::digest(std::fs::read(&path).expect("read the file"));
            let start = hash.iter().take(6).map(|byte| format!("{byte:02x}"));
            (start.collect(), path)
        })
        .collect();
    for (name, release, elements, graphs, values) in FILES {
        let Some(path) = held.get(name) else {
            eprintln!("skip: the file {name}... is absent");
            continue;
        };
        let mut file = RevitFile::open(path).expect("open");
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
