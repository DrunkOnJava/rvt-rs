//! #223, RE-636: bits 12 and 13 of the element record's flag word against
//! the record's own `ElementParents`, and where that object ends.
//!
//! A record's header is followed by an optional `Outline` (the bounding box)
//! and an `ElementParents`. The file's schema gives the latter's fields:
//! counted lists, then one byte, `m_hasNonDetermRegenChildren`. The third
//! list, `m_regenWildcards`, holds `u16` class tags; the others hold
//! ElementIds, 8 bytes from Revit 2024 and 4 before. The probe reads as many
//! lists as the schema declares, and counts a record as read only when the
//! byte after them is the last one before the record's repeated size.
//!
//! The word is read as RE-630 reads it, behind the modification-history
//! blocks: 22 bytes each and the word 52 bytes into the core from 2024, 14
//! and 28 before. Revit 2009 to 2027; 2008 lays the header out differently
//! (RE-260) and is not read.
//!
//! Prints the release, the lists, `records N read M`, then `bit12 <set and
//! byte 1> <set and 0> <clear and 1> <clear and 0>`, `bit13 <set, a list
//! after the first filled> <set, all empty> <clear, filled> <clear, all
//! empty>`, and the classes that break bit 12. Counts and class names only.
//!
//!   cargo run --profile ci -p rvt-probes --example probe_re636_flag_word_element_parents -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::partition_element_records as per;
use rvt::research::partition_element_records_2023 as old;

/// How a release lays out a record.
struct Layout {
    /// Bytes from the record's start to its core with no history block.
    core: usize,
    /// Offset of the `u16` count of history blocks.
    count: usize,
    /// Bytes per history block.
    block: usize,
    /// The flag word past the core's start.
    word: usize,
    /// Bytes of an ElementId.
    id: usize,
    /// Bytes from where the repo ends the record to its repeated size.
    tail: usize,
}

const WIDE: Layout = Layout {
    core: 0x12,
    count: 14,
    block: 22,
    word: 52,
    id: 8,
    tail: 12,
};
const NARROW: Layout = Layout {
    core: 14,
    count: 10,
    block: 14,
    word: 28,
    id: 4,
    tail: 8,
};
/// Bytes of the `Outline`: six doubles.
const OUTLINE: usize = 48;
/// The list of class tags, counted from 0.
const WILDCARDS: usize = 2;

fn u16_at(buf: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(buf.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(at..at + 4)?.try_into().ok()?))
}

/// The length of each list and the byte after them, when they fill
/// `buf[at..end]` exactly.
fn parents(
    buf: &[u8],
    mut at: usize,
    end: usize,
    lists: usize,
    id: usize,
) -> Option<(Vec<usize>, u8)> {
    let mut lengths = Vec::with_capacity(lists);
    for list in 0..lists {
        let length = u32_at(buf, at)? as usize;
        let width = if list == WILDCARDS { 2 } else { id };
        at = at.checked_add(4 + length.checked_mul(width)?)?;
        if at >= end {
            return None;
        }
        lengths.push(length);
    }
    (at + 1 == end).then(|| Some((lengths, *buf.get(at)?)))?
}

#[derive(Default)]
struct Tally {
    records: usize,
    read: usize,
    bit12: [usize; 4],
    bit13: [usize; 4],
    filled: Vec<usize>,
    breaks: BTreeMap<String, usize>,
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let schema = rf.schema_classes()?;
    let class = |name: &str| schema.classes.iter().find(|c| c.name == name);
    let (Some(parents_class), Some((marker, header_tag))) =
        (class("ElementParents"), old::record_marker(&mut rf))
    else {
        println!("not read: no ElementParents in the schema of Revit {version}");
        return Ok(());
    };
    // Every field but the last, the byte, is a list.
    let lists = parents_class.field_count.saturating_sub(1) as usize;
    let narrow = old::is_32bit_release(version);
    if version == 2008 || !narrow && !(2024..=2027).contains(&version) {
        println!("not read: Revit {version}");
        return Ok(());
    }
    let layout = if narrow { NARROW } else { WIDE };
    let declared: BTreeSet<u32> = if narrow {
        let rows = rvt::elem_table::parse_records(&mut rf)?;
        rows.iter().map(|r| r.id_primary).collect()
    } else {
        BTreeSet::new()
    };

    let mut tally = Tally {
        filled: vec![0; lists],
        ..Tally::default()
    };
    for stream in rf.partition_stream_names() {
        let inflated = rf.inflated_partition(&stream)?;
        let buf = inflated.bytes();
        let spans: Vec<(usize, usize)> = if narrow {
            let spans = old::record_spans(buf, header_tag, &declared);
            spans.iter().map(|s| (s.start, s.end)).collect()
        } else {
            let chain = per::partition_record_chain(buf, &marker);
            chain.iter().map(|s| (s.start, s.end)).collect()
        };
        for (start, end) in spans {
            tally.records += 1;
            let blocks = u16_at(buf, start + layout.count).unwrap_or(0) as usize;
            let at = start + layout.core + layout.block * blocks + layout.word;
            let (Some(word), Some(tag)) = (u32_at(buf, at), u16_at(buf, at + 4)) else {
                continue;
            };
            // `ff ff ff ff` and a tag for each object, or four zero bytes
            // where the element has no outline.
            let outline = buf.get(at + 6..at + 10) == Some(&[0xff; 4])
                && buf.get(at + 10..at + 12) == Some(&marker[..2]);
            let object = at + if outline { 12 } else { 10 };
            if buf.get(object..object + 6) != Some(&marker[2..]) {
                continue;
            }
            let from = object + 6 + if outline { OUTLINE } else { 0 };
            let Some((lengths, byte)) = parents(buf, from, end + layout.tail, lists, layout.id)
            else {
                continue;
            };
            tally.read += 1;
            for (count, length) in tally.filled.iter_mut().zip(&lengths) {
                *count += usize::from(*length > 0);
            }
            let (bit12, bit13) = (word >> 12 & 1 == 1, word >> 13 & 1 == 1);
            tally.bit12[2 * usize::from(!bit12) + usize::from(byte == 0)] += 1;
            let empty = lengths.iter().skip(1).all(|&n| n == 0);
            tally.bit13[2 * usize::from(!bit13) + usize::from(empty)] += 1;
            if byte != u8::from(bit12) {
                let name = schema.by_tag(tag).map_or("?", |c| c.name.as_str());
                let key = format!("{name} bit {} byte {byte}", u8::from(bit12));
                *tally.breaks.entry(key).or_default() += 1;
            }
        }
    }

    println!("release {version} lists {lists}");
    println!("records {} read {}", tally.records, tally.read);
    let row = |counts: &[usize]| {
        let counts: Vec<String> = counts.iter().map(ToString::to_string).collect();
        counts.join(" ")
    };
    println!("bit12 {}", row(&tally.bit12));
    println!("bit13 {}", row(&tally.bit13));
    println!("filled {}", row(&tally.filled));
    let mut breaks: Vec<_> = tally.breaks.into_iter().collect();
    breaks.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("breaks {}", breaks.iter().map(|b| b.1).sum::<usize>());
    for (key, count) in breaks.iter().take(10) {
        println!("break {key}: {count}");
    }
    Ok(())
}
