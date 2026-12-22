//! The partitions of Revit 2008 to 2010, one gzip member of three sections
//! (RE-511), from hand-made bytes: no file of those releases is in the
//! repository, and nothing Measure reads is one.

use flate2::{Compression, write::GzEncoder};
use rvt::research::native_segments::walk;
use rvt::research::schema_registry::{self, Registry};
use rvt::stream_layout::UNIT_LEN;
use std::io::Write;

const BUDGET: usize = 1 << 20;

/// The first word of a partition of Revit 2008, whose later sections write no
/// ids, and of Revit 2009 and 2010.
const REVIT_2008: u32 = 4;
const REVIT_2009: u32 = 5;

/// One group a walk gives: its channel, its declared objects and its bytes.
type Group = (u64, u64, Vec<u8>);

/// A record: its element's id, the word of channels 102 and 103, and its body.
type Record<'a> = (u32, u32, &'a [u8]);

const FIRST: [Record<'static>; 2] = [(7, 0, b"seven"), (9, 0, b"")];
const SECOND: [Record<'static>; 2] = [(7, 3, b"7's graph"), (9, 4, b"9's")];
const THIRD: [Record<'static>; 2] = [(7, 5, b"x"), (9, 6, b"yz")];

/// A schema that declares no class, so none of the marker classes.
fn no_classes() -> Registry {
    schema_registry::parse(&[0; 8]).expect("a schema of no classes")
}

/// The records of a section, with the ids and the words it writes, and the empty
/// record that closes it.
fn section(records: &[Record<'_>], ids: bool, words: bool) -> Vec<u8> {
    let closing: [Record<'_>; 1] = [(u32::MAX, 1, b"")];
    records
        .iter()
        .chain(&closing)
        .flat_map(|&(id, word, body)| {
            let length = u32::try_from(body.len()).expect("a short body");
            let mut out = Vec::new();
            if ids {
                out.extend(id.to_le_bytes());
            }
            if words {
                out.extend(word.to_le_bytes());
            }
            out.extend(length.to_le_bytes());
            out.extend(body);
            out.extend(length.to_le_bytes());
            out
        })
        .collect()
}

/// The three sections as `release` writes them, and the word of 0 after them.
fn member(release: u32) -> Vec<u8> {
    let ids = release == REVIT_2009;
    let mut out = section(&FIRST, true, false);
    out.extend(section(&SECOND, ids, true));
    out.extend(section(&THIRD, ids, true));
    out.extend([0; 4]);
    out
}

/// A partition of `release` whose member inflates to `member`.
fn partition(release: u32, member: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(member).expect("write to memory");
    let mut out: Vec<u8> = [release, 0]
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    out.extend(encoder.finish().expect("write to memory"));
    out
}

fn groups(bytes: &[u8]) -> Result<Vec<Group>, String> {
    let mut found = Vec::new();
    walk(bytes, &no_classes(), BUDGET, |source, data| {
        found.push((source.channel, source.declared_objects, data.to_vec()));
        Ok(())
    })
    .map(|_| found)
    .map_err(|error| format!("{error:#}"))
}

fn refused(release: u32, member: &[u8], why: &str) {
    let error = groups(&partition(release, member)).expect_err(why);
    assert!(error.contains(why), "refused for {error:?}, not {why:?}");
}

#[test]
fn a_one_member_partition_gives_each_channels_records() {
    // Without the closing record: 12 bytes where the section writes an id and no
    // word, 16 where it writes both.
    let whole = |mut section: Vec<u8>, closing: usize| {
        section.truncate(section.len() - closing);
        section
    };
    let expected: Vec<Group> = vec![
        (101, 2, whole(section(&FIRST, true, false), 12)),
        (102, 2, whole(section(&SECOND, true, true), 16)),
        (103, 2, whole(section(&THIRD, true, true), 16)),
    ];
    // Revit 2008's later sections are given channel 101's ids, as 2009 writes them.
    for release in [REVIT_2009, REVIT_2008] {
        assert_eq!(
            groups(&partition(release, &member(release))),
            Ok(expected.clone()),
            "header word {release}"
        );
    }
}

#[test]
fn malformed_one_member_partitions_are_refused() {
    let ids = [true, false];
    for (release, ids) in [REVIT_2009, REVIT_2008].into_iter().zip(ids) {
        let join = |second: Vec<u8>, third: Vec<u8>, end: &[u8]| {
            [section(&FIRST, true, false), second, third, end.to_vec()].concat()
        };
        let second = || section(&SECOND, ids, true);
        let third = || section(&THIRD, ids, true);

        // The length after a body is not the one before it.
        let mut wrong = member(release);
        wrong[4 + 4 + FIRST[0].2.len()] ^= 1;
        refused(release, &wrong, "partition record dual lengths disagree");

        // A last section closed by a record that is not the empty one.
        let mut open = third();
        let at = open.len() - 12;
        open[at] = 2;
        refused(
            release,
            &join(second(), open, &[0; 4]),
            "partition section does not close",
        );

        // Something after the third section other than the word of 0.
        for end in [&[][..], &[1, 0, 0, 0], &[0; 5], &[0; 8]] {
            refused(
                release,
                &join(second(), third(), end),
                "partition member does not end after its third section",
            );
        }

        // A second section of one record fewer, and one of one more.
        let more = [SECOND[0], SECOND[1], (11, 0, b"")];
        for records in [&SECOND[..1], &more[..]] {
            groups(&partition(
                release,
                &join(section(records, ids, true), third(), &[0; 4]),
            ))
            .expect_err("a section that is not as long as the first");
        }

        // The member cut at every byte, and the partition cut inside it.
        let whole = member(release);
        for end in 0..whole.len() {
            groups(&partition(release, &whole[..end])).expect_err("a member cut short");
        }
        let bytes = partition(release, &whole);
        for end in 0..bytes.len() {
            groups(&bytes[..end]).expect_err("a partition cut short");
        }

        // A terminal may fill one storage page, not more.
        let mut long = bytes;
        long.resize(long.len() + UNIT_LEN, 9);
        assert_eq!(groups(&long).map(|found| found.len()), Ok(3));
        long.push(9);
        let error = groups(&long).expect_err("a terminal past one page");
        assert!(
            error.contains("terminal exceeds one storage page"),
            "{error}"
        );
    }

    // Revit 2009 writes its ids again, so a section that lists another element
    // is seen.
    let other = [(7, 3, SECOND[0].2), (10, 4, SECOND[1].2)];
    let mut listed = section(&FIRST, true, false);
    listed.extend(section(&other, true, true));
    listed.extend(section(&THIRD, true, true));
    listed.extend([0; 4]);
    refused(
        REVIT_2009,
        &listed,
        "partition section lists another element",
    );
}
