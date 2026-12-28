//! A file whose DIFAT chain has no end mark opens, and reads as it would with one.
//!
//! A compound file over about 7 MB, in 512-byte sectors, lists the sectors of its
//! FAT in a chain of DIFAT sectors. The header says how many of both there are.
//! Here the last sector of the chain holds leftover values where its unused
//! entries and its end mark should be, so the chain runs on to a sector past the
//! end of the file. Where a count of the header doesn't agree with the chain, the
//! file is still refused.
//!
//! The file is made here: the streams of a committed synthetic project, and one
//! of padding that makes it long enough.

use rvt::{Error, RevitFile};
use std::io::{Cursor, Write};

const PROJECT: &str = "corpus/tier1/architectural-2024/architectural-2024.rvt";
const SECTOR: usize = 512;
/// How many FAT sectors the header lists, and one DIFAT sector.
const IN_HEADER: usize = 109;
const IN_SECTOR: usize = 127;

/// Where the header keeps its number of FAT sectors, the first DIFAT sector and
/// the number of those.
const FAT_SECTORS: usize = 44;
const FIRST_DIFAT: usize = 68;
const DIFAT_SECTORS: usize = 72;

fn word(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

fn set(bytes: &mut [u8], at: usize, value: usize) {
    bytes[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
}

/// The project in 512-byte sectors, long enough for a chain of two DIFAT sectors.
fn whole_file() -> Vec<u8> {
    let mut project = RevitFile::open(PROJECT).expect("open the project");
    let mut file =
        cfb::CompoundFile::create_with_version(cfb::Version::V3, Cursor::new(Vec::new())).unwrap();
    for name in project.stream_names() {
        let path = std::path::Path::new("/").join(&name);
        file.create_storage_all(path.parent().unwrap()).unwrap();
        let bytes = project.read_stream(&name).expect("read the project");
        file.create_stream(&path)
            .unwrap()
            .write_all(&bytes)
            .unwrap();
    }
    file.create_stream("/Padding")
        .unwrap()
        .write_all(&vec![0x5A; 16 << 20])
        .unwrap();
    file.flush().unwrap();
    let bytes = file.into_inner().into_inner();
    assert_eq!(word(&bytes, DIFAT_SECTORS), 2, "a chain of two sectors");
    bytes
}

/// The file with leftover values, all past its end, in the last DIFAT sector:
/// in the entries after the last FAT sector, and as the next sector.
fn without_end_mark(mut bytes: Vec<u8>) -> Vec<u8> {
    let start = |sector: usize| (sector + 1) * SECTOR;
    let first = start(word(&bytes, FIRST_DIFAT));
    let last = start(word(&bytes, first + IN_SECTOR * 4));
    let used = word(&bytes, FAT_SECTORS) - IN_HEADER - IN_SECTOR;
    assert!(used < IN_SECTOR, "the last sector has unused entries");
    let past_the_end = bytes.len() / SECTOR;
    for entry in used..=IN_SECTOR {
        set(&mut bytes, last + entry * 4, past_the_end + entry);
    }
    bytes
}

#[test]
fn a_chain_without_its_end_mark_opens_and_reads_whole() {
    let whole = whole_file();
    let mut expected = RevitFile::open_bytes(whole.clone()).expect("open the whole file");
    let mut read = RevitFile::open_bytes(without_end_mark(whole)).expect("open without end mark");
    assert_eq!(read.stream_names(), expected.stream_names());
    for name in expected.stream_names() {
        assert!(
            read.read_stream(&name).unwrap() == expected.read_stream(&name).unwrap(),
            "{name} reads otherwise than in the whole file"
        );
    }
    assert!(read.unread_streams().is_empty());
}

#[test]
fn a_chain_the_header_does_not_agree_with_is_refused() {
    let open_chain = without_end_mark(whole_file());
    let fat = word(&open_chain, FAT_SECTORS);
    // One DIFAT sector more than the chain has and one fewer. One FAT sector too
    // few for the length of the file, fewer than the first DIFAT sector lists,
    // and more than both can.
    for (at, count) in [
        (DIFAT_SECTORS, 3),
        (DIFAT_SECTORS, 1),
        (FAT_SECTORS, fat - 1),
        (FAT_SECTORS, IN_HEADER + IN_SECTOR - 1),
        (FAT_SECTORS, IN_HEADER + 2 * IN_SECTOR + 1),
    ] {
        let mut bytes = open_chain.clone();
        set(&mut bytes, at, count);
        assert!(
            matches!(RevitFile::open_bytes(bytes), Err(Error::Cfb { .. })),
            "a header that says {count} at byte {at} is not refused"
        );
    }
}
