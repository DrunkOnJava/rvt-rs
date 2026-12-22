//! A list of ElementIds is not a type's name (#2394, RE-523), from hand-made
//! bytes: no public file holds one where the reader looks for a name.
//!
//! In a Revit 2015 to 2023 file a list of 32-bit ids is framed as a name is,
//! `u32 n · n × u32`, so its first half reads as `n` letters. On a contributor's
//! Revit 2019 project, 48 walls had such a "name" as their type's.

use rvt::research::partition_names::{element_data_header_32, find_element_data_names_32};
use std::collections::BTreeSet;

const RELEASE: u32 = 2019;

/// An element, the ids it lists, and the element whose data comes after it. The
/// first three ids and half of the fourth are what the reported name reads as.
const LISTING: u32 = 4_540_595;
const LISTED: [u32; 7] = [
    4_540_605, 4_540_606, 4_540_607, 4_543_507, 4_543_508, 4_543_509, 4_543_510,
];
const NEXT: u32 = 4_543_600;

/// The start of an element's data: the header, its id and the word after it.
fn element(id: u32) -> Vec<u8> {
    let mut out = element_data_header_32(RELEASE)
        .expect("a release with 32-bit ids")
        .to_vec();
    out.extend(id.to_le_bytes());
    out.extend([0xff; 4]);
    out
}

/// A field `ff ff ff ff · u16 tag · u32 count · items`.
fn field(count: usize, items: impl IntoIterator<Item = u8>) -> Vec<u8> {
    let mut out = vec![0xff, 0xff, 0xff, 0xff, 0xd0, 0x0f];
    out.extend(u32::try_from(count).expect("a short field").to_le_bytes());
    out.extend(items);
    out
}

fn id_list(ids: &[u32]) -> Vec<u8> {
    field(ids.len(), ids.iter().flat_map(|id| id.to_le_bytes()))
}

fn name(text: &str) -> Vec<u8> {
    let units: Vec<u16> = text.encode_utf16().collect();
    field(
        units.len(),
        units.iter().flat_map(|unit| unit.to_le_bytes()),
    )
}

/// The name read for [`LISTING`] in a file that declares `ids`.
fn read(buf: &[u8], ids: &BTreeSet<u32>) -> Option<String> {
    find_element_data_names_32(buf, RELEASE, &BTreeSet::from([LISTING]), ids).remove(&LISTING)
}

fn declared() -> BTreeSet<u32> {
    LISTED.into_iter().chain([LISTING, NEXT]).collect()
}

#[test]
fn a_list_of_ids_is_not_a_name() {
    let buf = [element(LISTING), id_list(&LISTED), vec![0; 16]].concat();
    assert_eq!(read(&buf, &declared()), None);
    // What it read as: that each is an element's id is what tells the two apart.
    assert_eq!(read(&buf, &BTreeSet::new()).as_deref(), Some("䢽E䢾E䢿E吓"));
}

#[test]
fn after_a_list_the_name_is_the_elements_own() {
    let list = id_list(&LISTED);
    let own = [
        element(LISTING),
        list.clone(),
        name("Generic - 200mm"),
        element(NEXT),
    ]
    .concat();
    assert_eq!(read(&own, &declared()).as_deref(), Some("Generic - 200mm"));
    // The next element's name is not taken for one this one doesn't have.
    let another = [
        element(LISTING),
        list,
        element(NEXT),
        name("Generic - 200mm"),
    ]
    .concat();
    assert_eq!(read(&another, &declared()), None);
}

#[test]
fn a_name_stays_a_name_whatever_ids_are_declared() {
    // "Ab" and "cd" are also the numbers 0x00620041 and 0x00640063.
    let ids = BTreeSet::from([LISTING, 0x0062_0041, 0x0064_0063]);
    let buf = [element(LISTING), name("Abcd"), vec![0; 16]].concat();
    assert_eq!(read(&buf, &ids).as_deref(), Some("Abcd"));
}
