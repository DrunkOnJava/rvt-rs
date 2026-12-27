//! #223, RE-634: bit 1 (`0x2`) of the flag word from three other bits of the
//! same word.
//!
//! The word is read as RE-630 reads it: behind the record's
//! modification-history blocks, from each partition's leading record chain
//! ([`per::partition_record_chain`], RE-35), with the record's class from
//! its tag. The rule: bit 1 is clear exactly when bits 5 (`0x20`) and 8
//! (`0x100`) are set and bit 6 (`0x40`) is clear.
//!
//! For each file, prints the records under each state of bits 5, 6, 8 and 1,
//! the rule's misses, and the misses without its bit 5 term by class. Then,
//! over all the files given, every rule "bit 1 is clear exactly when these
//! bits have these values" over one to three of the word's other bits: how
//! many were tried, how many are exact, and the five with the fewest misses.
//! Counts and class names only.
//!
//! Revit 2024 to 2027 only, as RE-630.
//!
//!   cargo run --profile ci -p rvt-probes --example probe_re634_flag_word_bit1_rule -- MODEL.rvt...

use std::collections::BTreeMap;

use rvt::RevitFile;
use rvt::research::partition_element_records as per;

fn u16_at(buf: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(buf.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(at..at + 4)?.try_into().ok()?))
}

/// Bytes from a record's start to its core with no history block.
const CORE: usize = 0x12;
/// Bytes per modification-history block.
const HISTORY_BLOCK: usize = 22;
/// The word and the class tag past the core's start.
const WORD: usize = 52;
const TAG: usize = 56;

fn bit(word: u32, index: u32) -> bool {
    word >> index & 1 == 1
}

/// The rule: whether bit 1 is set.
fn rule(word: u32) -> bool {
    !(bit(word, 5) && bit(word, 8) && !bit(word, 6))
}

/// Records per word and class of one file.
type Words = BTreeMap<(u32, String), usize>;

fn words(path: &str) -> anyhow::Result<Option<Words>> {
    let mut rf = RevitFile::open(path)?;
    let version = rf.basic_file_info()?.version;
    if !(2024..=2027).contains(&version) {
        println!("not read: Revit {version} (2024 to 2027 only)");
        return Ok(None);
    }
    let Some(marker) = per::file_bbox_marker(&mut rf, version) else {
        println!("not read: no bbox marker for Revit {version}");
        return Ok(None);
    };
    let schema = rf.schema_classes()?;
    let mut out = Words::new();
    for stream in rf.partition_stream_names() {
        let inflated = rf.inflated_partition(&stream)?;
        let buf = inflated.bytes();
        for span in per::partition_record_chain(buf, &marker) {
            let Some(count) = u16_at(buf, span.start + 0x0e) else {
                continue;
            };
            let core = span.start + CORE + HISTORY_BLOCK * usize::from(count);
            if core + TAG + 2 > span.end {
                continue;
            }
            let (Some(word), Some(tag)) = (u32_at(buf, core + WORD), u16_at(buf, core + TAG))
            else {
                continue;
            };
            let class = schema
                .by_tag(tag)
                .map_or_else(|| format!("tag{tag}"), |c| c.name.clone());
            *out.entry((word, class)).or_default() += 1;
        }
    }
    Ok(Some(out))
}

/// Every choice of one to three of `bits`, each with a wanted value.
fn rules(bits: &[u32]) -> Vec<Vec<(u32, bool)>> {
    let mut all: Vec<Vec<(u32, bool)>> = Vec::new();
    let mut last: Vec<Vec<(u32, bool)>> = vec![Vec::new()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for start in &last {
            let after = start.last().map_or(0, |&(b, _)| b + 1);
            for &index in bits.iter().filter(|&&b| b >= after) {
                for value in [false, true] {
                    let mut longer = start.clone();
                    longer.push((index, value));
                    next.push(longer);
                }
            }
        }
        all.extend(next.iter().cloned());
        last = next;
    }
    all
}

fn main() -> anyhow::Result<()> {
    let mut total: BTreeMap<u32, usize> = BTreeMap::new();
    let mut files = 0;
    for path in std::env::args().skip(1) {
        let Some(found) = words(&path)? else {
            continue;
        };
        files += 1;
        let mut states: BTreeMap<[bool; 4], usize> = BTreeMap::new();
        let mut without_bit5: BTreeMap<&str, usize> = BTreeMap::new();
        let mut misses = 0;
        for ((word, class), count) in &found {
            let state = [5, 6, 8, 1].map(|b| bit(*word, b));
            *states.entry(state).or_default() += count;
            if rule(*word) != bit(*word, 1) {
                misses += count;
            }
            if (bit(*word, 6) || !bit(*word, 8)) != bit(*word, 1) {
                *without_bit5.entry(class.as_str()).or_default() += count;
            }
            *total.entry(*word).or_default() += count;
        }
        println!(
            "file {files}: records {} misses {misses}",
            found.values().sum::<usize>()
        );
        for ([b5, b6, b8, b1], count) in states {
            let [b5, b6, b8, b1] = [b5, b6, b8, b1].map(u8::from);
            println!("state bit5 {b5} bit6 {b6} bit8 {b8} -> bit1 {b1}: {count}");
        }
        println!("misses without the bit 5 term, by class: {without_bit5:?}");
    }

    // Every rule of the same shape, over the bits that vary.
    let varying: Vec<u32> = (0..32)
        .filter(|&b| b != 1)
        .filter(|&b| total.keys().any(|&w| bit(w, b)) && total.keys().any(|&w| !bit(w, b)))
        .collect();
    let mut scored: Vec<(usize, Vec<(u32, bool)>)> = rules(&varying)
        .into_iter()
        .map(|terms| {
            let misses = total
                .iter()
                .filter(|&(&w, _)| terms.iter().all(|&(b, v)| bit(w, b) == v) == bit(w, 1))
                .map(|(_, count)| count)
                .sum();
            (misses, terms)
        })
        .collect();
    scored.sort();
    println!(
        "all files {files}: records {} distinct words {} misses {}",
        total.values().sum::<usize>(),
        total.len(),
        total
            .iter()
            .filter(|&(&w, _)| rule(w) != bit(w, 1))
            .map(|(_, count)| count)
            .sum::<usize>()
    );
    println!(
        "rules over 1 to 3 of {} varying bits: {} exact {}",
        varying.len(),
        scored.len(),
        scored.iter().filter(|(misses, _)| *misses == 0).count()
    );
    for (misses, terms) in scored.iter().take(5) {
        let terms: Vec<String> = terms
            .iter()
            .map(|&(b, v)| format!("bit{b}={}", u8::from(v)))
            .collect();
        println!("clear when {}: misses {misses}", terms.join(" "));
    }
    Ok(())
}
