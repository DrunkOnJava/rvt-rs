//! The native records of a Revit 2013 file read as those of 2015 on do
//! (RE-510).
//!
//! Before Revit 2014 a schema ends a class at its last field, with no GUID
//! list, and 2008 to 2013 Elements hold fields 2014 dropped; Revit 2014 and
//! earlier write the element table's identifier source as a shared object;
//! Revit 2008 to 2011 save no extensible storage. With those read, the
//! records of the committed 2013 family `tests/fixtures/families/empty.rfa`
//! (MIT, DynamoDS/RevitTestFramework) frame and decode, and its saved
//! parameters are read, where every native reader refused the file.
//!
//! The counts are this fixture's own, as RE-510 §3 measured them; the
//! values were held to a later save of the same model only on Autodesk's
//! 2013 `rac_advanced`, which is not redistributable and not in CI.

use rvt::RevitFile;
use rvt::research::native_document::{self, FRAMED_RELEASES, Options};
use rvt::research::native_element_parameters::{PARAMETER_RELEASES, read};
use rvt::walker::iter_elements;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn fixture() -> RevitFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/families/empty.rfa");
    RevitFile::open(&path).expect("open the 2013 family fixture")
}

#[test]
fn revit_2013_native_records_frame_and_decode() {
    let mut file = fixture();
    let release = file.layout_release().expect("release");
    assert_eq!(release, 2013);
    assert!(FRAMED_RELEASES.contains(&release));
    let options = Options {
        releases: FRAMED_RELEASES,
        ..Default::default()
    };
    let (mut records, mut graphs) = (0usize, 0usize);
    let summary = native_document::extract(&mut file, &options, |record| {
        records += 1;
        graphs += usize::from(record.graph.is_some());
        Ok(())
    })
    .expect("the native records of a 2013 file are read");
    assert_eq!(summary.revit_version, 2013);
    assert_eq!(
        summary.indexed_elements, 2858,
        "Global/ElemTable's elements"
    );
    assert_eq!(records, 2858, "one current record per element");
    // 2,842 in RE-510 §3; the other 16 are `VarSketch` records whose
    // `VarParam::m_pSubst` is a null token, read since #2618.
    assert_eq!(graphs, 2858, "the records whose object graph decodes");
    assert!(
        summary.extensible_storage_catalog.is_some(),
        "the extensible-storage catalogue reads"
    );
}

#[test]
fn revit_2013_saved_parameters_are_read() {
    assert!(PARAMETER_RELEASES.contains(&2013));
    let mut file = fixture();
    let ids: BTreeSet<u64> = iter_elements(&mut file)
        .expect("walk the elements")
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let read = read(&mut file, &ids).expect("read the saved parameters");
    let values: usize = read.elements.values().map(Vec::len).sum();
    assert_eq!(
        values, 87,
        "the saved parameter values of the walked elements"
    );
}
