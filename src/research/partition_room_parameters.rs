//! Room number / name / host Level from the Revit 2024 partition
//! parameter block a room owns (#90, RE-29).
//!
//! RE-22 found that a per-instance parameter *value* sits at a fixed
//! negative offset from two copies of the owning `ElementId`, and used
//! that to read the `IFC Export As` override. A room's number and name
//! are carried by the same shape, read from the other end: anchor on
//! the owning `ElementId` and walk **forward**.
//!
//! ```text
//! +0x000  u64  owning room ElementId
//! +0x03c  u64  owning room ElementId   (confirmation; must agree)
//! +0x044  u64  host Level ElementId
//! +0x1f9  u32  room number length, in UTF-16 code units
//! +0x1fd  2*n  room Number, UTF-16LE
//! +…+ 8   u32  room name length, in UTF-16 code units   (8 bytes past
//! +…+12   2*m  room Name, UTF-16LE                       the number)
//! ```
//!
//! The name's offset is not fixed because the number's length is not:
//! the name's length prefix sits [`NAME_GAP_AFTER_NUMBER`] bytes past
//! the end of the number string, which is why the block is parsed
//! forward from the owner rather than backward from either string.
//!
//! # Honesty
//!
//! - Every offset here is **measured**, on one file, over the 232
//!   blocks that frame its 116 rooms. The parameter block's own header
//!   is not decoded; these are fixed displacements inside it, exactly
//!   as RE-22's two owner offsets are.
//! - The scan is anchored on an ElementId the caller supplies, and it
//!   requires the confirmation copy at [`OWNER_CONFIRM_OFFSET`] to
//!   carry the same id. Measured over every one of the 26 425 ids
//!   `Global/ElemTable` declares on `2024_Core_Interior.rvt`: the
//!   framing accepts **116** of them and they are exactly the 116
//!   rooms Revit's own export emits as `IfcSpace` — no other declared
//!   id accepts it at all.
//! - Recovery is **all or nothing per room**. A room framed by two
//!   blocks that disagree resolves to nothing rather than to either.
//!   On the recorded edge all 116 rooms are framed twice and no pair
//!   disagrees.
//! - The recovered `(number, name)` pairs were scored against the
//!   reference export: 116 of 116 names equal the `IfcSpace.LongName`
//!   Revit writes and 116 of 116 numbers equal its `IfcSpace.Name`.
//! - The Level slot at [`LEVEL_OFFSET`] is returned verbatim. Nothing
//!   here checks that it is a Level — the caller does, against the
//!   `OST_Levels` id set, the same way
//!   [`crate::element_record_level_refs`] does.
//!
//! See `reports/element-framing/RE-29-room-instance-and-envelope.md`.

use crate::le_bytes;
use crate::{Result, RevitFile};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Releases where this framing is corpus-proven.
pub const ROOM_PARAMETER_SUPPORTED_REVIT_VERSIONS: &[u32] = &[2024];

/// Bytes from the owning ElementId to its confirmation copy.
pub const OWNER_CONFIRM_OFFSET: usize = 0x3c;

/// Bytes from the owning ElementId to the host Level ElementId.
pub const LEVEL_OFFSET: usize = 0x44;

/// Bytes from the owning ElementId to the number's `u32` length prefix.
pub const NUMBER_LENGTH_OFFSET: usize = 505;

/// Bytes from the end of the number string to the name's length prefix.
pub const NAME_GAP_AFTER_NUMBER: usize = 8;

/// Longest number / name the scan will accept, in UTF-16 code units.
pub const MAX_VALUE_CHARS: usize = 64;

/// Value recorded for where a recovered room number / name came from.
pub const ROOM_PARAMETER_SOURCE: &str = "partition_room_parameter_block";

/// One accepted room parameter block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomParameters {
    /// Stream the block was found in, e.g. `"Partitions/46"`.
    pub stream: String,
    /// Byte offset of the owning ElementId in the inflated stream.
    pub offset: usize,
    /// The room this block belongs to.
    pub element_id: u32,
    /// Room number, e.g. `"66"`.
    pub number: String,
    /// Room name, e.g. `"Stair 2"`.
    pub name: String,
    /// Raw Level slot at [`LEVEL_OFFSET`], verbatim.
    pub level_slot: u64,
}

impl RoomParameters {
    /// The Level ElementId this block names, when it is one of
    /// `level_ids`. Fail-closed on a slot outside the `u32` range or
    /// outside the recovered Level set.
    pub fn level_element_id(&self, level_ids: &BTreeSet<u32>) -> Option<u32> {
        let id = u32::try_from(self.level_slot).ok()?;
        level_ids.contains(&id).then_some(id)
    }
}

/// Whether this release's room parameter framing is proven.
pub fn supports_revit_version(revit_version: u32) -> bool {
    ROOM_PARAMETER_SUPPORTED_REVIT_VERSIONS.contains(&revit_version)
}

/// A UTF-16LE string of `chars` code units at `at`, rejected when it
/// holds a control character.
fn utf16_at(buf: &[u8], at: usize, chars: usize) -> Option<String> {
    if !(1..=MAX_VALUE_CHARS).contains(&chars) {
        return None;
    }
    let bytes = buf.get(at..at.checked_add(chars.checked_mul(2)?)?)?;
    let units: Vec<u16> = le_bytes::u16_units(bytes).collect();
    let text = String::from_utf16(&units).ok()?;
    if text.chars().any(char::is_control) {
        return None;
    }
    Some(text)
}

/// Decode the room parameter block whose owning ElementId sits at
/// `owner_at`, fail-closed.
///
/// Returns `None` unless the confirmation copy at
/// [`OWNER_CONFIRM_OFFSET`] carries the same `element_id` and both
/// strings decode as non-empty, control-free UTF-16LE.
pub fn decode_at(
    stream: &str,
    buf: &[u8],
    owner_at: usize,
    element_id: u32,
) -> Option<RoomParameters> {
    if le_bytes::u64_at(buf, owner_at)? != u64::from(element_id) {
        return None;
    }
    let confirm_at = owner_at.checked_add(OWNER_CONFIRM_OFFSET)?;
    if le_bytes::u64_at(buf, confirm_at)? != u64::from(element_id) {
        return None;
    }
    let level_slot = le_bytes::u64_at(buf, owner_at.checked_add(LEVEL_OFFSET)?)?;

    let number_len_at = owner_at.checked_add(NUMBER_LENGTH_OFFSET)?;
    let number_chars = le_bytes::u32_at(buf, number_len_at)? as usize;
    let number_at = number_len_at.checked_add(4)?;
    let number = utf16_at(buf, number_at, number_chars)?;

    let name_len_at = number_at
        .checked_add(number_chars.checked_mul(2)?)?
        .checked_add(NAME_GAP_AFTER_NUMBER)?;
    let name_chars = le_bytes::u32_at(buf, name_len_at)? as usize;
    let name = utf16_at(buf, name_len_at.checked_add(4)?, name_chars)?;

    Some(RoomParameters {
        stream: stream.to_string(),
        offset: owner_at,
        element_id,
        number,
        name,
        level_slot,
    })
}

/// Every accepted room parameter block in `buf` for an id in `rooms`.
pub fn find_room_parameters(
    stream: &str,
    buf: &[u8],
    rooms: &BTreeSet<u32>,
) -> Vec<RoomParameters> {
    let (Some(&low), Some(&high)) = (rooms.first(), rooms.last()) else {
        return Vec::new();
    };
    if buf.len() < 8 {
        return Vec::new();
    }
    // Most offsets hold no room id; the range test settles them before
    // the set lookup.
    let (low, high) = (u64::from(low), u64::from(high));
    crate::cores::in_parts(buf.len() - 7, |from, until| {
        let mut out = Vec::new();
        for owner_at in from..until {
            let Some(raw) = le_bytes::u64_at(buf, owner_at) else {
                continue;
            };
            if raw == 0 || raw < low || raw > high {
                continue;
            }
            let element_id = raw as u32;
            if !rooms.contains(&element_id) {
                continue;
            }
            out.extend(decode_at(stream, buf, owner_at, element_id));
        }
        out
    })
}

/// Scan every `Partitions/*` stream for the parameter block of each
/// room in `rooms`, keeping only rooms whose blocks all agree.
///
/// Returns an empty map for unsupported releases (fail closed).
pub fn scan_room_parameters(
    rf: &mut RevitFile,
    revit_version: u32,
    rooms: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, RoomParameters>> {
    if !supports_revit_version(revit_version) || rooms.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut found: BTreeMap<u32, Vec<RoomParameters>> = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        for block in find_room_parameters(&stream, inflated.bytes(), rooms) {
            found.entry(block.element_id).or_default().push(block);
        }
    }
    Ok(resolve_unique(found))
}

/// Keep one block per room, and only when every block found for it
/// agrees on the number, the name and the Level slot.
pub fn resolve_unique(found: BTreeMap<u32, Vec<RoomParameters>>) -> BTreeMap<u32, RoomParameters> {
    let mut out = BTreeMap::new();
    for (id, blocks) in found {
        let Some(first) = blocks.first() else {
            continue;
        };
        let agree = blocks.iter().all(|block| {
            block.number == first.number
                && block.name == first.name
                && block.level_slot == first.level_slot
        });
        if agree {
            out.insert(id, first.clone());
        }
    }
    out
}

/// The number of partition stream `stream` (`Partitions/398` is 398), 0 for
/// a name without one.
pub(crate) fn partition_number(stream: &str) -> u32 {
    stream
        .rsplit('/')
        .next()
        .and_then(|number| number.parse().ok())
        .unwrap_or(0)
}

/// One value per element from the copies of its data that several
/// partitions hold (#800): the latest partition's, which is the copy RE-145
/// found current wherever an element's copies differ, and none where that
/// partition's own entries disagree. On the BIM4LCA office's building-permit
/// file every room and area has an older copy with Finnish names and a newer
/// one with the English names Revit's export carries.
pub(crate) struct LatestCopy<V> {
    found: BTreeMap<u32, (u32, Option<V>)>,
}

impl<V> Default for LatestCopy<V> {
    fn default() -> Self {
        Self {
            found: BTreeMap::new(),
        }
    }
}

impl<V: PartialEq> LatestCopy<V> {
    /// `element`'s `value` as `partition` holds it.
    pub(crate) fn offer(&mut self, element: u32, partition: u32, value: V) {
        match self.found.get_mut(&element) {
            Some((held_partition, held)) if *held_partition == partition => {
                if held.as_ref() != Some(&value) {
                    *held = None;
                }
            }
            Some((held_partition, _)) if *held_partition > partition => {}
            _ => {
                self.found.insert(element, (partition, Some(value)));
            }
        }
    }

    pub(crate) fn into_values(self) -> BTreeMap<u32, V> {
        self.found
            .into_iter()
            .filter_map(|(element, (_, value))| Some((element, value?)))
            .collect()
    }

    /// Each element's value, `None` where its latest partition's copies
    /// disagree.
    pub(crate) fn into_options(self) -> BTreeMap<u32, Option<V>> {
        self.found
            .into_iter()
            .map(|(element, (_, value))| (element, value))
            .collect()
    }
}

/// BuiltInParameter `ROOM_FINISH_FLOOR`, a room's Floor Finish (RE-153).
pub const ROOM_FINISH_FLOOR_PARAMETER: i64 = -1_006_903;
/// Bytes of a data object's header on Revit 2024 and later: `i32 ElementId ·
/// i32 0 · u32 Adler-32 · i32 size · i32 class`.
pub const DATA_OBJECT_HEADER: usize = 20;
/// How far before a parameter entry its data object's header is looked for.
pub const DATA_OBJECT_SEARCH: usize = 200_000;

/// The ElementId of the data object whose payload holds the byte at `at`
/// (RE-153): the last header before it whose `size` bytes of payload end in
/// the size again and enclose `at`, and whose Adler-32, over the class word
/// and the payload less its last 4 bytes, verifies. Revit 2024 and later.
pub fn enclosing_data_object(buf: &[u8], at: usize) -> Option<u32> {
    let low = at.saturating_sub(DATA_OBJECT_SEARCH);
    let mut p = at.checked_sub(DATA_OBJECT_HEADER)?;
    loop {
        if let Some(object) = verified_data_object(buf, p).filter(|object| object.end > at) {
            return Some(object.element_id);
        }
        if p <= low {
            return None;
        }
        p -= 1;
    }
}

/// Every verified data object in `buf` (RE-153), with its header's offset,
/// in one pass: a header is tried only where its zero word, its size and the
/// size that ends its payload agree, before its Adler-32 is checked. Use it
/// where [`enclosing_data_object`] would be called for many offsets of one
/// buffer, each a backward search of up to [`DATA_OBJECT_SEARCH`] bytes.
pub fn data_objects(buf: &[u8]) -> Vec<(usize, DataObject)> {
    let u32_at = |p: usize| le_bytes::u32_at(buf, p).unwrap_or(0);
    // A header that passes those checks and fails its Adler-32 is common: on
    // Core Interior's largest partition such headers cover the stream 32
    // times over, one of them 94 MB of its 99 MB, and a crafted stream can
    // overlap them without end (#1833). Read from sums kept along the
    // stream, each header's Adler-32 costs at most two blocks of it, whatever
    // its size, so the pass is linear and finds the objects a full Adler-32
    // of each payload finds.
    let sums = RangeAdler::new(buf);
    let object_at = |p: usize| {
        let size = u32_at(p + 12) as usize;
        // On a 32-bit target a size read from arbitrary bytes can carry the
        // end past `usize::MAX` (#836); such an object cannot be in `buf`.
        let end = (p + DATA_OBJECT_HEADER).checked_add(size);
        let object = end.filter(|&end| {
            u32_at(p + 4) == 0
                && size >= 4
                && end <= buf.len()
                && u32_at(end - 4) as usize == size
                // The sum covers the class word and the payload less its last
                // 4 bytes, which lie together.
                && sums.adler32(p + 16, end - 4) == u32_at(p + 8)
        });
        object.map(|end| DataObject {
            element_id: u32_at(p),
            class: u32_at(p + 16),
            end,
        })
    };
    let starts = (buf.len() + 1).saturating_sub(DATA_OBJECT_HEADER);
    // Each part of the stream passes over what lies in the objects that begin in it. One that
    // begins in an object of the part before is left out below, and with it can go the ones it
    // hid, so the search goes on from where that object ends.
    let mut found = crate::cores::in_parts(starts, |from, until| {
        let mut found = Vec::new();
        let mut p = from;
        while p < until {
            match object_at(p) {
                Some(object) => {
                    found.push((p, object));
                    p = object.end;
                }
                None => p += 1,
            }
        }
        found
    })
    .into_iter()
    .peekable();
    let mut out: Vec<(usize, DataObject)> = Vec::new();
    let mut end = 0;
    while let Some((start, object)) = found.next() {
        if start >= end {
            end = object.end;
            out.push((start, object));
            continue;
        }
        // Search again where this one hid others: up to the next that was found.
        let until = found.peek().map_or(starts, |(next, _)| *next);
        let hidden = object.end.min(until);
        while end < hidden {
            match object_at(end) {
                Some(object) => {
                    out.push((end, object));
                    end = object.end;
                }
                None => end += 1,
            }
        }
    }
    out
}

/// Adler-32's modulus.
const ADLER_MOD: u64 = 65_521;
/// Bytes between the sums [`RangeAdler`] keeps.
const ADLER_BLOCK: usize = 256;

/// The Adler-32 of any range of a buffer, from the sum of its bytes and of
/// each byte times its offset, kept modulo [`ADLER_MOD`] at every
/// [`ADLER_BLOCK`] bytes (8 bytes kept for 256 read).
///
/// Adler-32 over `n` bytes `d` from `s` is `A = 1 + Σd` and `B = n + Σ(e -
/// i)·d[i]` with `e = s + n`, both modulo 65521, so both follow from those
/// two sums at `s` and at `e`.
struct RangeAdler<'a> {
    buf: &'a [u8],
    /// At each multiple of [`ADLER_BLOCK`], and at the end: (Σd, Σi·d) of
    /// the bytes before it, each under [`ADLER_MOD`].
    marks: Vec<(u32, u32)>,
}

impl<'a> RangeAdler<'a> {
    fn new(buf: &'a [u8]) -> Self {
        let mut marks = Vec::with_capacity(buf.len() / ADLER_BLOCK + 2);
        let (mut sum, mut weighted) = (0u64, 0u64);
        marks.push((0, 0));
        let blocks: Vec<&[u8]> = buf.chunks(ADLER_BLOCK).collect();
        let sums = crate::cores::sift(&blocks, |bytes| Some(block_sums(bytes)));
        for (block, (block_sum, block_weighted)) in sums.into_iter().enumerate() {
            let base = (block * ADLER_BLOCK) as u64 % ADLER_MOD;
            sum = (sum + block_sum) % ADLER_MOD;
            weighted = (weighted + base * block_sum + block_weighted) % ADLER_MOD;
            marks.push((sum as u32, weighted as u32));
        }
        Self { buf, marks }
    }

    /// (Σd, Σi·d) of the bytes before offset `at`, modulo [`ADLER_MOD`].
    fn before(&self, at: usize) -> (u64, u64) {
        let block = at / ADLER_BLOCK;
        let start = block * ADLER_BLOCK;
        let (sum, weighted) = self.marks[block];
        let (tail_sum, tail_weighted) = block_sums(&self.buf[start..at]);
        let base = start as u64 % ADLER_MOD;
        (
            (u64::from(sum) + tail_sum) % ADLER_MOD,
            (u64::from(weighted) + base * tail_sum + tail_weighted) % ADLER_MOD,
        )
    }

    /// The Adler-32 of `buf[start..end]`.
    fn adler32(&self, start: usize, end: usize) -> u32 {
        let (sum_start, weighted_start) = self.before(start);
        let (sum_end, weighted_end) = self.before(end);
        let sum = (sum_end + ADLER_MOD - sum_start) % ADLER_MOD;
        let weighted = (weighted_end + ADLER_MOD - weighted_start) % ADLER_MOD;
        let a = (1 + sum) % ADLER_MOD;
        let len = (end - start) as u64 % ADLER_MOD;
        let b = (len + (end as u64 % ADLER_MOD) * sum + ADLER_MOD - weighted) % ADLER_MOD;
        ((b << 16) | a) as u32
    }
}

/// Σd and Σk·d over at most [`ADLER_BLOCK`] bytes, `k` from 0: under 2^16
/// and 2^24, so neither needs a modulus.
fn block_sums(bytes: &[u8]) -> (u64, u64) {
    let (mut sum, mut weighted) = (0u32, 0u32);
    for (k, &byte) in bytes.iter().enumerate() {
        sum += u32::from(byte);
        weighted += k as u32 * u32::from(byte);
    }
    (u64::from(sum), u64::from(weighted))
}

/// A data object whose header starts at a known offset (RE-153).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataObject {
    /// The ElementId in its header.
    pub element_id: u32,
    /// Its class word.
    pub class: u32,
    /// The offset just past its payload.
    pub end: usize,
}

/// The data object whose header starts at `p`, when its payload ends in its
/// size again and its Adler-32, over the class word and the payload less its
/// last 4 bytes, verifies. Revit 2024 and later.
pub fn verified_data_object(buf: &[u8], p: usize) -> Option<DataObject> {
    let u32_at = |p: usize| le_bytes::u32_at(buf, p);
    if u32_at(p.checked_add(4)?)? != 0 {
        return None;
    }
    let (id, sum, size, class) = (u32_at(p)?, u32_at(p + 8)?, u32_at(p + 12)?, u32_at(p + 16)?);
    let size = size as usize;
    let end = p.checked_add(DATA_OBJECT_HEADER)?.checked_add(size)?;
    if size < 4 || end > buf.len() || u32_at(end - 4) != Some(size as u32) {
        return None;
    }
    let mut adler = simd_adler32::Adler32::new();
    adler.write(&class.to_le_bytes());
    adler.write(&buf[p + DATA_OBJECT_HEADER..end - 4]);
    (adler.finish() == sum).then_some(DataObject {
        element_id: id,
        class,
        end,
    })
}

/// Each room's value of the text parameter `parameter`, by ElementId
/// (RE-153), on Revit 2024 and later. The value is an entry `parameter (i64) ·
/// u32 n · UTF-16 × n`, joined to its room by the data object holding it
/// ([`enclosing_data_object`]). Where its copies differ, the latest
/// partition's is taken, and a room whose entries there disagree gets nothing
/// (#800). On RE1 Architecture the Floor Finish
/// ([`ROOM_FINISH_FLOOR_PARAMETER`]) of 11 of 11 rooms is Revit's
/// `Pset_SpaceCommon.FloorCovering`.
pub fn scan_room_text_parameter(
    rf: &mut RevitFile,
    revit_version: u32,
    rooms: &BTreeSet<u32>,
    parameter: i64,
) -> BTreeMap<u32, String> {
    scan_text_parameter(rf, revit_version, rooms, parameter)
}

/// Each element of `elements`' value of the text parameter `parameter`, a
/// BuiltInParameter or a project or shared parameter's ElementId, by
/// ElementId, on Revit 2024 and later: an entry `parameter (i64) · u32 n ·
/// UTF-16 × n` in the element's own data object ([`enclosing_data_object`],
/// RE-153, RE-156), from the latest partition that holds one; an element
/// whose entries there disagree gets nothing (#800). An entry of `n` 0 is an
/// empty value: it is the latest copy's too, so an element whose value was
/// emptied gets nothing, though an older copy holds one (RE-196).
pub fn scan_text_parameter(
    rf: &mut RevitFile,
    revit_version: u32,
    elements: &BTreeSet<u32>,
    parameter: i64,
) -> BTreeMap<u32, String> {
    if revit_version < 2024 || elements.is_empty() {
        return BTreeMap::new();
    }
    let tag = parameter.to_le_bytes();
    let mut found = LatestCopy::default();
    for stream in rf.partition_stream_names() {
        // Each hit's owner from the stream's data objects, listed once: a
        // backward search of up to `DATA_OBJECT_SEARCH` bytes for every hit
        // cost hits × 200,000 steps (#1833).
        let (Ok(inflated), Ok(objects)) = (
            rf.inflated_partition(&stream),
            rf.memoised_partition_data_objects(&stream),
        ) else {
            continue;
        };
        let partition = partition_number(&stream);
        let buf = inflated.bytes();
        let entries = crate::cores::sift(&crate::cores::places(buf, &tag), |&hit| {
            let value = match le_bytes::u32_at(buf, hit + tag.len()) {
                Some(0) => String::new(),
                _ => utf16_entry(buf, hit + tag.len(), 256)?,
            };
            let element = data_object_owner(&objects, hit).filter(|id| elements.contains(id))?;
            Some((element, value))
        });
        for (element, value) in entries {
            found.offer(element, partition, value);
        }
    }
    found
        .into_values()
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .collect()
}

/// BuiltInParameter `FUNCTION_PARAM`, a type's Function: 0 interior, 1
/// exterior (RE-158).
pub const FUNCTION_PARAMETER: i64 = -1_001_006;

/// BuiltInParameter `FLOOR_PARAM_IS_STRUCTURAL`, the Structural check box of a
/// floor: 1 checked, 0 not. revit-ifc's `LoadBearingCalculator` (CLEANROOM.md
/// source 5) takes an element's `LoadBearing` from it whenever the element
/// holds it, a floor or a stair alike (RE-429).
pub const FLOOR_STRUCTURAL_PARAMETER: i64 = -1_001_954;

/// Each element of `elements`' value of the integer parameter `parameter`,
/// by ElementId, on Revit 2024 and later (RE-158): an entry `parameter (i64)
/// · u32 value` in the element's own data object ([`enclosing_data_object`]).
/// The latest partition's copy is taken, and an element whose entries there
/// disagree gets nothing (#800). On RE1 Architecture the door and
/// floor types' [`FUNCTION_PARAMETER`] is Revit's `IsExternal` on
/// 5 of 5 doors (interior and exterior) and 2 of 2 floors.
pub fn scan_integer_parameter(
    rf: &mut RevitFile,
    revit_version: u32,
    elements: &BTreeSet<u32>,
    parameter: i64,
) -> BTreeMap<u32, u32> {
    if revit_version < 2024 || elements.is_empty() {
        return BTreeMap::new();
    }
    let tag = parameter.to_le_bytes();
    let mut found = LatestCopy::default();
    for stream in rf.partition_stream_names() {
        // Each hit's owner from the stream's data objects, listed once: a
        // backward search of up to `DATA_OBJECT_SEARCH` bytes for every hit
        // cost hits × 200,000 steps (#1833).
        let (Ok(inflated), Ok(objects)) = (
            rf.inflated_partition(&stream),
            rf.memoised_partition_data_objects(&stream),
        ) else {
            continue;
        };
        let partition = partition_number(&stream);
        let buf = inflated.bytes();
        for hit in crate::cores::places(buf, &tag) {
            let Some(value) = le_bytes::u32_at(buf, hit + tag.len()) else {
                continue;
            };
            let Some(element) = data_object_owner(&objects, hit).filter(|id| elements.contains(id))
            else {
                continue;
            };
            found.offer(element, partition, value);
        }
    }
    found.into_values()
}

/// The ElementId of the data object among `objects` (a stream's
/// [`data_objects`], in offset order) whose payload holds the byte at `at`:
/// the one [`enclosing_data_object`] finds, without its backward search.
fn data_object_owner(objects: &[(usize, DataObject)], at: usize) -> Option<u32> {
    let before = objects.partition_point(|(start, _)| start + DATA_OBJECT_HEADER <= at);
    objects[..before]
        .iter()
        .rev()
        .take_while(|(start, _)| at - start <= DATA_OBJECT_SEARCH)
        .find(|(_, object)| object.end > at)
        .map(|(_, object)| object.element_id)
}

/// [`scan_integer_parameter`] for each of `parameters` at once
/// ([`scan_parameter_entries`] with [`EntryKind::Word`]).
pub fn scan_integer_parameters(
    rf: &mut RevitFile,
    revit_version: u32,
    elements: &BTreeSet<u32>,
    parameters: &[i64],
) -> BTreeMap<i64, BTreeMap<u32, u32>> {
    let wanted: Vec<(i64, EntryKind)> = parameters
        .iter()
        .map(|&parameter| (parameter, EntryKind::Word))
        .collect();
    scan_parameter_entries(rf, revit_version, elements, &wanted)
        .into_iter()
        .map(|(parameter, values)| {
            let words = values
                .into_iter()
                .filter_map(|(element, value)| match value {
                    EntryValue::Word(word) => Some((element, word)),
                    _ => None,
                })
                .collect();
            (parameter, words)
        })
        .collect()
}

/// How a parameter's value is stored after (or before) its key in an
/// element's own data object, on Revit 2024 and later (RE-194).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// `parameter (i64) · u32 value`: a Yes/No or integer parameter (RE-158).
    Word,
    /// `parameter (i64) · u32 n · UTF-16 × n`: a text parameter of up to 256
    /// characters (RE-156). An empty one, `n` 0, is read as an empty text,
    /// so that it hides the value an older copy of the element holds.
    Text,
    /// `f64 value · parameter (i64)`: a number, a length in feet or another
    /// quantity in its SI unit, immediately before its key (RE-194).
    Real,
}

/// A parameter's value as [`EntryKind`] reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryValue {
    /// [`EntryKind::Word`].
    Word(u32),
    /// [`EntryKind::Text`].
    Text(String),
    /// [`EntryKind::Real`], a finite number.
    Real(f64),
}

fn read_entry(buf: &[u8], hit: usize, kind: EntryKind) -> Option<EntryValue> {
    match kind {
        EntryKind::Word => le_bytes::u32_at(buf, hit + 8).map(EntryValue::Word),
        EntryKind::Text => match le_bytes::u32_at(buf, hit + 8)? {
            0 => Some(EntryValue::Text(String::new())),
            _ => utf16_entry(buf, hit + 8, 256).map(EntryValue::Text),
        },
        EntryKind::Real => {
            let bits = le_bytes::u64_at(buf, hit.checked_sub(8)?)?;
            Some(f64::from_bits(bits))
                .filter(|value| value.is_finite())
                .map(EntryValue::Real)
        }
    }
}

/// Each element of `elements`' value of each of `parameters`, a project or
/// shared parameter's ElementId (or a BuiltInParameter) with how its value is
/// stored, by parameter and ElementId, on Revit 2024 and later: the entry with
/// the parameter's key in the element's own data object (RE-153), the
/// innermost one holding it among the stream's data objects, memoised on the
/// handle (`RevitFile::partition_data_objects`). Only the payloads of
/// the elements' own objects are searched. The latest partition's copy is
/// taken, and an element whose entries there disagree gets nothing (#800).
pub fn scan_parameter_entries(
    rf: &mut RevitFile,
    revit_version: u32,
    elements: &BTreeSet<u32>,
    parameters: &[(i64, EntryKind)],
) -> BTreeMap<i64, BTreeMap<u32, EntryValue>> {
    if revit_version < 2024 || elements.is_empty() || parameters.is_empty() {
        return BTreeMap::new();
    }
    let keys: Vec<[u8; 8]> = parameters
        .iter()
        .map(|(parameter, _)| parameter.to_le_bytes())
        .collect();
    let finders: Vec<memchr::memmem::Finder<'_>> =
        keys.iter().map(memchr::memmem::Finder::new).collect();
    let mut found: Vec<LatestCopy<EntryValue>> =
        parameters.iter().map(|_| LatestCopy::default()).collect();
    for stream in rf.partition_stream_names() {
        let (Ok(inflated), Ok(objects)) = (
            rf.inflated_partition(&stream),
            rf.memoised_partition_data_objects(&stream),
        ) else {
            continue;
        };
        let partition = partition_number(&stream);
        let buf = inflated.bytes();
        let wanted: Vec<&(usize, DataObject)> = objects
            .iter()
            .filter(|(_, object)| elements.contains(&object.element_id))
            .collect();
        let entries = crate::cores::sift(&wanted, |(start, object)| {
            let payload_start = start + DATA_OBJECT_HEADER;
            let payload = buf.get(payload_start..object.end)?;
            let mut entries = Vec::new();
            for (which, (finder, (_, kind))) in finders.iter().zip(parameters).enumerate() {
                for hit in finder.find_iter(payload) {
                    let at = payload_start + hit;
                    if data_object_owner(&objects, at) != Some(object.element_id) {
                        continue;
                    }
                    if *kind == EntryKind::Real && hit < 8 {
                        continue;
                    }
                    let value = read_entry(buf, at, *kind);
                    entries.extend(value.map(|value| (which, value)));
                }
            }
            (!entries.is_empty()).then_some((object.element_id, entries))
        });
        for (element, entries) in entries {
            for (which, value) in entries {
                found[which].offer(element, partition, value);
            }
        }
    }
    parameters
        .iter()
        .zip(found)
        .map(|((parameter, _), latest)| (*parameter, latest.into_values()))
        .collect()
}

/// Prefix of the first string of a project or shared parameter's definition:
/// its group's ForgeTypeId (RE-156).
pub const PARAMETER_GROUP_PREFIX: &str = "autodesk.parameter.group:";
/// How far past its group string a definition's name is looked for.
pub const PARAMETER_NAME_WINDOW: usize = 64;

/// Each project or shared parameter's ElementId by its name, on Revit 2024
/// and later (RE-156). A definition is a data object whose strings are its
/// group's ForgeTypeId ([`PARAMETER_GROUP_PREFIX`]), its name and, for a
/// shared parameter, its GUID (`revit.local.shared:…`); the name is the first
/// `u32 n · UTF-16 × n` entry of 2 or more characters within
/// [`PARAMETER_NAME_WINDOW`] bytes past the group string. On RE1 Electrical
/// and Plumbing `Serial Number` is 490488 and 447886. A name two definitions
/// give different ids gets nothing.
pub fn find_parameter_definitions(rf: &mut RevitFile, revit_version: u32) -> BTreeMap<String, u32> {
    if revit_version < 2024 {
        return BTreeMap::new();
    }
    let needle: Vec<u8> = PARAMETER_GROUP_PREFIX
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut found: BTreeMap<String, Option<u32>> = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        // Each hit's owner from the stream's data objects, listed once: a
        // backward search of up to `DATA_OBJECT_SEARCH` bytes for every hit
        // cost hits × 200,000 steps (#1833).
        let (Ok(inflated), Ok(objects)) = (
            rf.inflated_partition(&stream),
            rf.memoised_partition_data_objects(&stream),
        ) else {
            continue;
        };
        let buf = inflated.bytes();
        for hit in crate::cores::places(buf, &needle) {
            let Some(group) = hit.checked_sub(4).and_then(|at| utf16_entry(buf, at, 256)) else {
                continue;
            };
            let after = hit + 2 * group.encode_utf16().count();
            let name = (after..after + PARAMETER_NAME_WINDOW).find_map(|at| {
                utf16_entry(buf, at, 256).filter(|name| name.encode_utf16().count() >= 2)
            });
            let (Some(name), Some(id)) = (name, data_object_owner(&objects, hit)) else {
                continue;
            };
            match found.get_mut(&name) {
                None => {
                    found.insert(name, Some(id));
                }
                Some(held) => {
                    if *held != Some(id) {
                        *held = None;
                    }
                }
            }
        }
    }
    found
        .into_iter()
        .filter_map(|(name, id)| Some((name, id?)))
        .collect()
}

/// `u32 n · UTF-16 × n` at `at`: 1 to `limit` code units, no control character.
fn utf16_entry(buf: &[u8], at: usize, limit: usize) -> Option<String> {
    let n = usize::try_from(le_bytes::u32_at(buf, at)?).ok()?;
    if !(1..=limit).contains(&n) {
        return None;
    }
    let units: Vec<u16> = le_bytes::u16_units(buf.get(at + 4..at + 4 + 2 * n)?).collect();
    let text = String::from_utf16(&units).ok()?;
    (!text.chars().any(char::is_control)).then_some(text)
}

/// BuiltInParameter `ROOM_NUMBER` (RE-117).
pub const ROOM_NUMBER_PARAMETER: i64 = -1_006_901;
/// BuiltInParameter `ROOM_NAME` (RE-117).
pub const ROOM_NAME_PARAMETER: i64 = -1_006_900;
/// How far past a room's object its number and name are looked for.
pub const ROOM_PARAMETER_ENTRY_WINDOW: usize = 0x400;
/// Value of `m_room_parameter_source` for a room named by its parameter
/// entries (RE-117).
pub const ROOM_PARAMETER_ENTRY_SOURCE: &str = "partition_room_parameter_entries";

/// Each room's number and name from its parameter entries, by ElementId
/// (RE-117), on a release with an element-data layout
/// ([`crate::partition_names::element_data_layout`]).
///
/// A room's data is an object `01 00 00 00 · id` (a `u32` id on Revit 2023,
/// a `u64` on 2024 and 2025). Its number and name are the first
/// `ROOM_NUMBER · u32 n · UTF-16 × n` entry within
/// [`ROOM_PARAMETER_ENTRY_WINDOW`] past it, immediately followed by
/// `ROOM_NAME · u32 m · UTF-16 × m`, the parameter ids as wide as the
/// release's ElementIds: 377 or 389 bytes past the id on Exemplo_data
/// (2023), 483 to 503 on RE1 Architecture (2025). An empty number or name is
/// an entry of `n` 0, read as an empty text (RE-196): the latest partition's
/// copy decides even where it is empty, and a room whose entries there
/// disagree gets nothing (#800).
pub fn scan_room_parameter_entries(
    rf: &mut RevitFile,
    revit_version: u32,
    rooms: &BTreeSet<u32>,
) -> BTreeMap<u32, (String, String)> {
    let Some(layout) = crate::partition_names::element_data_layout(revit_version) else {
        return BTreeMap::new();
    };
    let (id_len, number_tag, name_tag) = if layout.wide_id {
        (
            8,
            ROOM_NUMBER_PARAMETER.to_le_bytes().to_vec(),
            ROOM_NAME_PARAMETER.to_le_bytes().to_vec(),
        )
    } else {
        let narrow = |id: i64| i32::try_from(id).expect("a 32-bit BuiltInParameter");
        (
            4,
            narrow(ROOM_NUMBER_PARAMETER).to_le_bytes().to_vec(),
            narrow(ROOM_NAME_PARAMETER).to_le_bytes().to_vec(),
        )
    };
    let string_at = |buf: &[u8], at: usize, limit: usize| -> Option<(String, usize)> {
        let n = usize::try_from(le_bytes::u32_at(buf, at)?).ok()?;
        if n > limit {
            return None;
        }
        let units: Vec<u16> = le_bytes::u16_units(buf.get(at + 4..at + 4 + 2 * n)?).collect();
        let text = String::from_utf16(&units).ok()?;
        (!text.chars().any(char::is_control)).then_some((text, at + 4 + 2 * n))
    };
    let room_bits = crate::elem_table::IdBitSet::from_set(rooms);
    let number_finder = memchr::memmem::Finder::new(&number_tag);
    let mut found = LatestCopy::default();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let partition = partition_number(&stream);
        let buf = inflated.bytes();
        // Four bytes of which no two can overlap, so every place is one.
        let entries = crate::cores::find_each(buf, &[1u8, 0, 0, 0], |hit| {
            let id = layout.id_at(buf, hit + 4).filter(|id| match &room_bits {
                Some(bits) => bits.contains(*id),
                None => rooms.contains(id),
            })?;
            let start = hit + 4 + id_len;
            let end = (start + ROOM_PARAMETER_ENTRY_WINDOW).min(buf.len());
            let window = buf.get(start..end)?;
            let pair = number_finder.find_iter(window).find_map(|at| {
                let at = start + at;
                let (number, after) = string_at(buf, at + number_tag.len(), 64)?;
                (buf.get(after..after + name_tag.len())? == &name_tag[..]).then_some(())?;
                let (name, _) = string_at(buf, after + name_tag.len(), 256)?;
                Some((number, name))
            });
            Some((id, pair?))
        });
        for (id, pair) in entries {
            found.offer(id, partition, pair);
        }
    }
    found.into_values()
}

#[cfg(test)]
mod partition_number_tests {
    use super::partition_number;

    #[test]
    fn orders_by_number_not_by_name() {
        assert!(partition_number("Partitions/9") < partition_number("Partitions/46"));
        assert!(partition_number("Partitions/46") < partition_number("Partitions/189"));
    }

    #[test]
    fn a_name_without_a_number_is_zero() {
        assert_eq!(partition_number("Partitions/"), 0);
        assert_eq!(partition_number("Global/Latest"), 0);
        assert_eq!(partition_number("Partitions/x9"), 0);
        assert_eq!(partition_number("Partitions/-1"), 0);
    }

    #[test]
    fn a_number_past_u32_is_zero() {
        assert_eq!(partition_number("Partitions/4294967296"), 0);
        assert_eq!(partition_number("Partitions/4294967295"), u32::MAX);
    }
}
