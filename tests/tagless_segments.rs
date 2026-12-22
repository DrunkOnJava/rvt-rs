//! The partition segments of Revit 2011, which carry no class tag (RE-510),
//! from hand-made bytes: no file of that release is in the repository, and
//! nothing Measure reads is one.

use flate2::{Compression, write::GzEncoder};
use rvt::research::native_segments::walk;
use rvt::research::schema_registry::{self, Registry};
use rvt::stream_layout::UNIT_LEN;
use std::io::Write;

const BUDGET: usize = 1 << 20;

/// `m_continuationBits` of a segment on its own; bit 0 says it goes on from the
/// one before it, bit 1 that the next goes on from it.
const WHOLE: u32 = 1 << 2;
const FROM_PREVIOUS: u32 = 1;
const TO_NEXT: u32 = 2;

/// One group a walk gives: its channel, its declared objects and its bytes.
type Group = (u64, u64, Vec<u8>);

/// A schema that declares no class, so none of the marker classes.
fn no_classes() -> Registry {
    schema_registry::parse(&[0; 8]).expect("a schema of no classes")
}

/// The first eight bytes of a partition of Revit 2011.
fn header() -> Vec<u8> {
    [6u32, 0]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect()
}

/// A segment as Revit 2011 writes it: the flags, the size, the uncompressed size
/// and the object count, the channel and the gzip member that the size covers,
/// and the size again.
fn segment(flags: u32, channel: u64, objects: u32, body: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(body).expect("write to memory");
    let member = encoder.finish().expect("write to memory");
    let size = u32::try_from(member.len() + 8).expect("a short member");
    let raw = u32::try_from(body.len()).expect("a short body");
    let mut out: Vec<u8> = [flags, size, raw, objects]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    out.extend(channel.to_le_bytes());
    out.extend(member);
    out.extend(size.to_le_bytes());
    out
}

/// A partition of `segments` and the zero word that starts its terminal.
fn partition(segments: &[Vec<u8>]) -> Vec<u8> {
    let mut out = header();
    out.extend(segments.concat());
    out.extend([0; 4]);
    out
}

fn groups(bytes: &[u8], budget: usize) -> Result<Vec<Group>, String> {
    let mut found = Vec::new();
    walk(bytes, &no_classes(), budget, |source, data| {
        found.push((source.channel, source.declared_objects, data.to_vec()));
        Ok(())
    })
    .map(|_| found)
    .map_err(|error| format!("{error:#}"))
}

fn refused(bytes: &[u8], why: &str) {
    let error = groups(bytes, BUDGET).expect_err(why);
    assert!(error.contains(why), "refused for {error:?}, not {why:?}");
}

#[test]
fn tagless_segments_are_joined_into_their_groups() {
    let bytes = partition(&[
        segment(WHOLE, 101, 3, b"one segment"),
        segment(WHOLE | TO_NEXT, 102, 1, b"two "),
        segment(WHOLE | FROM_PREVIOUS, 102, 1, b"segments"),
    ]);
    assert_eq!(
        groups(&bytes, BUDGET),
        Ok(vec![
            (101, 3, b"one segment".to_vec()),
            (102, 2, b"two segments".to_vec()),
        ])
    );
}

#[test]
fn malformed_tagless_segments_are_refused() {
    // The size after the member is not the one before it.
    let mut wrong = segment(WHOLE, 101, 1, b"body");
    let at = wrong.len() - 4;
    wrong[at] ^= 1;
    refused(&partition(&[wrong]), "segment checkback mismatch");

    // A size that covers more than the member, and one that covers less.
    for change in [1i64, -1] {
        let mut sized = segment(WHOLE, 101, 1, b"body");
        let size = u32::from_le_bytes(sized[4..8].try_into().expect("four bytes"));
        let size = u32::try_from(i64::from(size) + change).expect("a size");
        sized[4..8].copy_from_slice(&size.to_le_bytes());
        groups(&partition(&[sized]), BUDGET).expect_err("a size that is not the member's");
    }

    // A group that goes on into a segment that isn't there, and one that goes on
    // from none.
    refused(
        &partition(&[segment(WHOLE | TO_NEXT, 101, 1, b"body")]),
        "partition ends in a continued segment",
    );
    refused(
        &partition(&[segment(WHOLE | FROM_PREVIOUS, 101, 1, b"body")]),
        "segment continuation state mismatch",
    );

    // A group that inflates past the caller's budget.
    let bytes = partition(&[segment(WHOLE, 101, 1, &[7; 4096])]);
    groups(&bytes, 4095).expect_err("a group past its budget");
    assert_eq!(groups(&bytes, 4096).map(|found| found.len()), Ok(1));

    // A terminal may fill one storage page, its own zero word included, not more.
    let mut long = partition(&[segment(WHOLE, 101, 1, b"body")]);
    long.resize(long.len() + UNIT_LEN - 4, 9);
    assert_eq!(groups(&long, BUDGET).map(|found| found.len()), Ok(1));
    long.push(9);
    refused(&long, "partition opaque terminal exceeds one storage page");
}

#[test]
fn a_tagless_partition_cut_anywhere_is_an_error() {
    let bytes = partition(&[
        segment(WHOLE | TO_NEXT, 101, 1, b"one "),
        segment(WHOLE | FROM_PREVIOUS, 101, 1, b"group"),
    ]);
    for end in 0..bytes.len() {
        groups(&bytes[..end], BUDGET).expect_err("a partition cut short");
    }
    assert_eq!(groups(&bytes, BUDGET).map(|found| found.len()), Ok(1));
}
