//! A compound file whose writer left its DIFAT chain without an end mark.

const END_OF_CHAIN: u32 = 0xFFFF_FFFE;
const FREE: u32 = 0xFFFF_FFFF;
/// How many FAT sectors the header itself lists ([MS-CFB] 2.2).
const HEADER_ENTRIES: usize = 109;

fn read(bytes: &[u8], at: usize) -> Option<u32> {
    let word = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(word.try_into().ok()?))
}

/// Ends the DIFAT chain of a file whose last DIFAT sector names a next one past
/// the end of the file. The header says how many DIFAT and FAT sectors there
/// are: only a chain that has all of them, with a FAT as long as the file, is
/// ended there, and what its last sector lists after the last FAT sector is
/// marked free. Every other file is left as it is, for `cfb` to open or refuse.
pub(crate) fn end_chain(bytes: &mut [u8]) {
    let _ = end_open_chain(bytes);
}

/// `None` where nothing is changed.
fn end_open_chain(bytes: &mut [u8]) -> Option<()> {
    let size = match bytes.get(30..32)? {
        [9, 0] => 512,
        [12, 0] => 4096,
        _ => return None,
    };
    let fat = read(bytes, 44)? as usize;
    let mut sector = read(bytes, 68)?;
    let count = read(bytes, 72)? as usize;
    if count == 0 || count > bytes.len() / size {
        return None;
    }
    let len = bytes.len();
    // Where a sector starts, for one the file holds whole.
    let start = |sector: u32| {
        let at = (sector as usize).checked_add(1)?.checked_mul(size)?;
        (at.checked_add(size)? <= len).then_some(at)
    };
    for _ in 1..count {
        sector = read(bytes, start(sector)? + size - 4)?;
    }
    let last = start(sector)?;
    // A DIFAT sector's last word is the next one, the others are FAT sectors.
    let entries = size / 4 - 1;
    let used = fat.checked_sub(HEADER_ENTRIES + (count - 1) * entries)?;
    let next = read(bytes, last + size - 4)?;
    // A sector that would list no FAT sector isn't one the header counts. It
    // may be any sector of the file, and marking its entries free would clear it.
    if used == 0 || used > entries || next >= END_OF_CHAIN || start(next).is_some() {
        return None;
    }
    // Too small a count of FAT sectors would free some that are in use. The FAT
    // has an entry for every sector after the header, so it's as long as they are.
    if fat.checked_mul(size / 4)? < (len - size).div_ceil(size) {
        return None;
    }
    for entry in used..entries {
        bytes[last + entry * 4..][..4].copy_from_slice(&FREE.to_le_bytes());
    }
    bytes[last + size - 4..][..4].copy_from_slice(&END_OF_CHAIN.to_le_bytes());
    Some(())
}
