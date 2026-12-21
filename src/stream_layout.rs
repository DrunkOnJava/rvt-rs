//! Strips the periodic trailer blocks embedded in long compressed Revit streams.
//!
//! Across the 15 sample files (Revit 2016 to 2026), every stream longer than
//! [`DATA_LEN`] bytes in `Formats/Latest`, `Global/*`, and `Partitions/<n>`
//! repeats a fixed frame measured from stream offset 0: [`DATA_LEN`] bytes of
//! payload followed by [`GAP_LEN`] bytes of metadata that are not part of the
//! gzip stream. Inflating without removing those gaps corrupts members that
//! cross a boundary, either failing decompression or ending silently with a
//! mismatched CRC-32 and uncompressed length.

use std::borrow::Cow;

/// Payload bytes kept in each stored frame (`0xFD80`).
///
/// Measured across 39 streams over 64,896 bytes (335 frames total) in all 15
/// sample files. Matches `128 * 509 - 256` from the underlying block layout.
pub const DATA_LEN: usize = 64_896;

/// Metadata bytes inserted after each full [`DATA_LEN`]-byte payload (`0x161`).
///
/// Observed 334 times between frames and once at the end of a stream whose
/// payload filled an exact multiple of [`DATA_LEN`] bytes
/// (`rac_basic_sample_family-2017/Formats/Latest`, 130,498 = 2 * 65,249 bytes).
/// Matches `(128 * 11) / 4 + 1`.
pub const GAP_LEN: usize = 353;

/// Total stored bytes per full frame ([`DATA_LEN`] + [`GAP_LEN`]).
pub const UNIT_LEN: usize = DATA_LEN + GAP_LEN;

/// Reports whether a stream path uses this periodic frame layout.
///
/// Accepts paths shaped like `"Storage/Stream"`, with optional leading `'/'`
/// characters and an optional leading `"Root Entry/"` prefix. Matching is
/// case-sensitive.
///
/// Directly observed past [`DATA_LEN`] bytes in the 15 sample files:
/// - `Formats/Latest` (15/15 streams, 125,892..=178,347 bytes)
/// - `Global/ContentDocuments` (3/15 streams over [`DATA_LEN`], up to 453,672 bytes)
/// - `Global/ElemTable` (1/15 stream over [`DATA_LEN`], 71,985 bytes)
/// - `Global/Latest` (4/15 streams over [`DATA_LEN`], up to 108,492 bytes)
/// - `Partitions/<digits>` (16/23 streams over [`DATA_LEN`], up to 5,962,991 bytes)
///
/// Also returns `true` for the remaining `Global/<name>` streams
/// (`DocumentIncrementTable`, `History`, `PartitionTable`): none exceed
/// [`DATA_LEN`] in the 15 files, so they cannot be tested across a gap, but
/// all share the same 8-byte prefix, gzip header, and trailing block format
/// (`Global/History` reaches 17,144 bytes and matches the exact trailing-block
/// sizing rule).
///
/// Returns `false` for `Contents` (212..=307 bytes; contains a gzip member and
/// a short tail of the same size range, so it cannot be ruled in or out from
/// these files) and for the non-gzip streams (`BasicFileInfo`, `PartAtom`,
/// `ProjectInformation`, `RevitPreview4.0`, `TransmissionData`), which never
/// exceed 6,182 bytes here.
pub fn uses_chunked_layout(path: &str) -> bool {
    let trimmed = path.trim_start_matches('/');
    let rel = trimmed
        .strip_prefix("Root Entry/")
        .unwrap_or(trimmed)
        .trim_start_matches('/');
    let Some((storage, name)) = rel.split_once('/') else {
        return false;
    };
    if name.is_empty() || name.contains('/') {
        return false;
    }
    match storage {
        "Formats" => name == "Latest",
        "Global" => true,
        "Partitions" => name.bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}

/// Returns the stream bytes with every [`GAP_LEN`]-byte metadata block removed.
///
/// Borrows `stored` directly when `stored.len() <= DATA_LEN`, because no gap
/// begins inside the first payload unit. For longer inputs, allocates one
/// buffer of the exact output length and copies each [`DATA_LEN`]-byte slice,
/// discarding up to [`GAP_LEN`] bytes after each full unit (including a full or
/// partial gap at the very end of the slice).
///
/// The final short unit's own trailing metadata block (if present after the
/// last gzip member) is left untouched; gzip decompression stops at its own
/// CRC-32 and uncompressed-length trailer.
pub fn strip_layout_gaps(stored: &[u8]) -> Cow<'_, [u8]> {
    if stored.len() <= DATA_LEN {
        return Cow::Borrowed(stored);
    }
    let full_units = stored.len() / UNIT_LEN;
    let rem = stored.len() % UNIT_LEN;
    let out_len = full_units * DATA_LEN + rem.min(DATA_LEN);
    let mut out = Vec::with_capacity(out_len);
    for unit in stored.chunks(UNIT_LEN) {
        let keep = unit.len().min(DATA_LEN);
        out.extend_from_slice(&unit[..keep]);
    }
    Cow::Owned(out)
}

/// Removes every [`GAP_LEN`]-byte metadata block from `stored` in place.
///
/// Produces the exact same byte sequence as [`strip_layout_gaps`] without
/// allocating a second buffer. Inputs of length `<= DATA_LEN` are returned
/// unchanged.
pub fn strip_layout_gaps_in_place(mut stored: Vec<u8>) -> Vec<u8> {
    let len = stored.len();
    if len <= DATA_LEN {
        return stored;
    }
    // The first payload unit is already at offset 0, so only later units move left.
    let mut read = UNIT_LEN;
    let mut write = DATA_LEN;
    while read < len {
        let keep = (len - read).min(DATA_LEN);
        stored.copy_within(read..read + keep, write);
        write += keep;
        if len - read <= UNIT_LEN {
            break;
        }
        read += UNIT_LEN;
    }
    stored.truncate(write);
    stored
}
