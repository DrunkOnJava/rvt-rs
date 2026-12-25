//! Serialised objects keyed by their ElementId, found in one pass.
//!
//! Many objects in a `Partitions/*` stream open with `01 00 00 00` and the
//! object's `u64` ElementId: run, stair, landing, support and railing types
//! (RE-52, RE-65, RE-66), Level name blocks (RE-51), materials (RE-58).
//! Looking for each wanted id with its own search costs one pass over the
//! partition per id. [`find_id_objects`] makes one pass for any number of
//! ids: it visits every `01 00 00 00` and keeps those followed by a wanted
//! id. `01 00 00 00` cannot overlap itself, so it finds exactly the
//! occurrences a search per id finds.

use crate::{cores, le_bytes};
use std::collections::BTreeSet;

/// The bytes an object's ElementId follows.
pub const OBJECT_PREFIX: [u8; 4] = [1, 0, 0, 0];

/// Every `(id, offset)` in `buf` where `01 00 00 00 · u64 id` starts for an
/// id in `ids`; `offset` is where the `u64` id starts. In buffer order.
pub fn find_id_objects(buf: &[u8], ids: &BTreeSet<u32>) -> Vec<(u32, usize)> {
    let (Some(&low), Some(&high)) = (ids.first(), ids.last()) else {
        return Vec::new();
    };
    if low == high {
        let mut needle = [0u8; 12];
        needle[..4].copy_from_slice(&OBJECT_PREFIX);
        needle[4..8].copy_from_slice(&low.to_le_bytes());
        return cores::find_each(buf, &needle, |at| Some((low, at + OBJECT_PREFIX.len())));
    }
    let bitset = crate::elem_table::IdBitSet::from_set(ids);
    cores::find_each(buf, &OBJECT_PREFIX, |at| {
        let id_at = at + OBJECT_PREFIX.len();
        let raw = buf.get(id_at..id_at + 8)?;
        if raw[4..] != [0, 0, 0, 0] {
            return None;
        }
        let id = le_bytes::u32_at(raw, 0)?;
        let wanted = match &bitset {
            Some(bits) => bits.contains(id),
            None => (low..=high).contains(&id) && ids.contains(&id),
        };
        wanted.then_some((id, id_at))
    })
}
