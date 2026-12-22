//! A file that was not copied whole is never read as if it were.
//!
//! From cfb 0.17 a compound file whose end is missing still opens: a stream whose
//! chain runs out of the file ends there, shorter than the length its directory
//! entry gives it. Each family sample is cut at several lengths here. A cut file is
//! then refused outright, or it names every stream of the whole file, gives each
//! one that is all there byte for byte, and lists each other as cut short; and
//! `rvt-ifc` writes the whole file's IFC or none.
//!
//! Runs against `RVT_SAMPLES_DIR`. Skips when unset.

use rvt::reader::UnreadKind;
use rvt::{Error, RevitFile};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

fn families() -> Vec<PathBuf> {
    let Some(dir) = std::env::var_os("RVT_SAMPLES_DIR") else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    files.retain(|path| path.extension().is_some_and(|ext| ext == "rfa"));
    files.sort();
    files
}

/// Lengths to cut a file of `len` bytes to: on its sectors and off them, and one
/// sector short.
fn cuts(len: usize) -> Vec<usize> {
    let mut out: Vec<usize> = (1..8).map(|part| len * part / 8 / 512 * 512).collect();
    out.extend([len / 3, len * 9 / 10, len - 512, len - 1]);
    out
}

#[test]
fn a_cut_file_lists_every_stream_it_cuts_short() {
    let files = families();
    if files.is_empty() {
        eprintln!("skipping: family corpus missing");
        return;
    }
    let (mut refused, mut opened, mut listed) = (0, 0, 0);
    for path in &files {
        let whole = std::fs::read(path).expect("read sample");
        let mut rf = RevitFile::open_bytes(whole.clone()).expect("open sample");
        let streams: BTreeMap<String, Vec<u8>> = rf
            .stream_names()
            .into_iter()
            .map(|name| {
                let bytes = rf.read_stream(&name).expect("the sample is whole");
                (name, bytes)
            })
            .collect();
        assert!(rf.unread_streams().is_empty(), "{path:?} is whole");
        for cut in cuts(whole.len()) {
            let Ok(mut rf) = RevitFile::open_bytes(whole[..cut].to_vec()) else {
                refused += 1;
                continue;
            };
            opened += 1;
            let names = rf.stream_names();
            assert!(
                names.iter().eq(streams.keys()),
                "{path:?} cut to {cut} bytes: a stream is gone without a word"
            );
            let mut short = BTreeSet::new();
            for (name, bytes) in &streams {
                match rf.read_stream(name) {
                    Ok(read) => assert!(
                        read == *bytes,
                        "{path:?} cut to {cut} bytes: {name} reads otherwise than in the whole file"
                    ),
                    Err(Error::StreamCutShort { stored, read, .. }) => {
                        assert_eq!(stored, bytes.len() as u64, "{name}");
                        assert!(read < stored, "{name}");
                        short.insert(name.clone());
                    }
                    Err(other) => panic!("{path:?} cut to {cut} bytes: {name}: {other}"),
                }
            }
            let unread: BTreeSet<String> = rf
                .unread_streams()
                .iter()
                .filter(|stream| stream.kind == UnreadKind::CutShort)
                .map(|stream| stream.name.clone())
                .collect();
            assert_eq!(unread, short, "{path:?} cut to {cut} bytes");
            listed += short.len();
        }
    }
    println!("{refused} cut files refused, {opened} opened, {listed} streams listed as cut short");
    assert!(
        opened > 0 && listed > 0,
        "no cut file opens any more, so nothing here tests the reader"
    );
}

/// `rvt-ifc` on `input`: its exit status and what it wrote.
fn export(input: &Path, dir: &Path) -> (Option<i32>, Option<Vec<u8>>) {
    let out = dir.join("out.ifc");
    let _ = std::fs::remove_file(&out);
    let status = Command::new(env!("CARGO_BIN_EXE_rvt-ifc"))
        .arg(input)
        .arg("-o")
        .arg(&out)
        .env("SOURCE_DATE_EPOCH", "0")
        .output()
        .expect("run rvt-ifc")
        .status;
    (status.code(), std::fs::read(&out).ok())
}

#[test]
fn a_cut_file_exports_whole_or_not_at_all() {
    let files = families();
    let Some(path) = files.last() else {
        eprintln!("skipping: family corpus missing");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rvt-rs-cut-short-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    // One name for every input: the IFC's header repeats it.
    let input = dir.join("model.rfa");
    let whole = std::fs::read(path).expect("read sample");
    std::fs::write(&input, &whole).expect("write sample");
    let (status, expected) = export(&input, &dir);
    assert_eq!(status, Some(0), "the sample exports");
    let mut partial = 0;
    for cut in cuts(whole.len()) {
        std::fs::write(&input, &whole[..cut]).expect("write cut sample");
        match export(&input, &dir) {
            (Some(0), written) => assert!(
                written == expected,
                "cut to {cut} bytes, rvt-ifc wrote another IFC and said nothing"
            ),
            (status, written) => {
                assert!(
                    written.is_none(),
                    "cut to {cut} bytes: exit {status:?} left an IFC"
                );
                partial += usize::from(status == Some(3));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("{partial} cut files read in part and refused");
}
