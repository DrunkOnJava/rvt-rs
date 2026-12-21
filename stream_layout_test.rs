mod stream_layout;

use std::borrow::Cow;

use stream_layout::{
    DATA_LEN, GAP_LEN, UNIT_LEN, strip_layout_gaps, strip_layout_gaps_in_place,
    uses_chunked_layout,
};

/// Generates deterministic pseudo-random bytes so accidental alignment errors fail.
fn make_bytes(len: usize) -> Vec<u8> {
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    (0..len)
        .map(|i| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            ((state ^ (i as u64)).wrapping_mul(0x517c_c1b7_2722_0a95) >> 56) as u8
        })
        .collect()
}

fn reference_strip(stored: &[u8]) -> Vec<u8> {
    stored
        .iter()
        .enumerate()
        .filter_map(|(i, &b)| ((i % UNIT_LEN) < DATA_LEN).then_some(b))
        .collect()
}

#[test]
fn constants_match_measured_layout() {
    assert_eq!(DATA_LEN, 64_896);
    assert_eq!(GAP_LEN, 353);
    assert_eq!(UNIT_LEN, 65_249);
    assert_eq!(DATA_LEN + GAP_LEN, UNIT_LEN);
}

#[test]
fn path_classification_handles_prefixes_and_kinds() {
    for path in [
        "Formats/Latest",
        "/Formats/Latest",
        "///Formats/Latest",
        "Root Entry/Formats/Latest",
        "/Root Entry/Formats/Latest",
        "Global/ContentDocuments",
        "Global/DocumentIncrementTable",
        "Global/ElemTable",
        "Global/History",
        "Global/Latest",
        "Global/PartitionTable",
        "/Root Entry/Global/Latest",
        "Root Entry//Global/ElemTable",
        "Partitions/0",
        "Partitions/58",
        "/Partitions/21",
        "Root Entry/Partitions/80",
    ] {
        assert!(uses_chunked_layout(path), "expected true for {path:?}");
    }

    for path in [
        "",
        "/",
        "Root Entry",
        "Root Entry/",
        "Root Entry/Root Entry/Global/Latest",
        "Formats/Other",
        "Formats/latest",
        "Formats/",
        "global/Latest",
        "Global",
        "Global/",
        "Global/Sub/Stream",
        "Partitions",
        "Partitions/",
        "Partitions/abc",
        "Partitions/12a",
        "Partitions/1/2",
        "Contents",
        "Root Entry/Contents",
        "BasicFileInfo",
        "PartAtom",
        "ProjectInformation",
        "RevitPreview4.0",
        "TransmissionData",
        "Other/Stream",
    ] {
        assert!(!uses_chunked_layout(path), "expected false for {path:?}");
    }
}

#[test]
fn empty_input() {
    let empty: [u8; 0] = [];
    let borrowed = strip_layout_gaps(&empty);
    assert!(matches!(borrowed, Cow::Borrowed(_)));
    assert!(borrowed.is_empty());

    let in_place = strip_layout_gaps_in_place(Vec::new());
    assert!(in_place.is_empty());
}

#[test]
fn nothing_to_change_is_borrowed_and_untouched() {
    for len in [1, 17, 1_024, DATA_LEN - 1, DATA_LEN] {
        let input = make_bytes(len);
        let borrowed = strip_layout_gaps(&input);
        assert!(
            matches!(borrowed, Cow::Borrowed(_)),
            "len {len} should be borrowed"
        );
        assert_eq!(borrowed.as_ptr(), input.as_ptr());
        assert_eq!(&*borrowed, input.as_slice());

        let expected = input.clone();
        let ptr = input.as_ptr();
        let cap = input.capacity();
        let out = strip_layout_gaps_in_place(input);
        assert_eq!(out.as_ptr(), ptr);
        assert_eq!(out.capacity(), cap);
        assert_eq!(out.len(), len);
        assert_eq!(out, expected);
    }
}

#[test]
fn exactly_one_unit_drops_trailing_gap() {
    let input = make_bytes(UNIT_LEN);
    let expected = input[..DATA_LEN].to_vec();

    let borrowed = strip_layout_gaps(&input);
    assert!(matches!(borrowed, Cow::Owned(_)));
    assert_eq!(&*borrowed, expected.as_slice());

    let ptr = input.as_ptr();
    let cap = input.capacity();
    let out = strip_layout_gaps_in_place(input);
    assert_eq!(out.as_ptr(), ptr);
    assert_eq!(out.capacity(), cap);
    assert_eq!(out, expected);
}

#[test]
fn several_units_and_short_end() {
    let short_end = 1_234;
    let total = 3 * UNIT_LEN + short_end;
    let input = make_bytes(total);

    let mut expected = Vec::with_capacity(3 * DATA_LEN + short_end);
    expected.extend_from_slice(&input[0..DATA_LEN]);
    expected.extend_from_slice(&input[UNIT_LEN..UNIT_LEN + DATA_LEN]);
    expected.extend_from_slice(&input[2 * UNIT_LEN..2 * UNIT_LEN + DATA_LEN]);
    expected.extend_from_slice(&input[3 * UNIT_LEN..]);

    let borrowed = strip_layout_gaps(&input);
    assert!(matches!(borrowed, Cow::Owned(_)));
    assert_eq!(&*borrowed, expected.as_slice());

    let ptr = input.as_ptr();
    let cap = input.capacity();
    let out = strip_layout_gaps_in_place(input);
    assert_eq!(out.as_ptr(), ptr);
    assert_eq!(out.capacity(), cap);
    assert_eq!(out, expected);
}

#[test]
fn one_byte_either_side_of_every_boundary() {
    let max_len = 3 * UNIT_LEN + DATA_LEN + GAP_LEN + 2;
    let source = make_bytes(max_len);

    let mut boundaries = Vec::new();
    for unit in 0..=3 {
        let data_end = unit * UNIT_LEN + DATA_LEN;
        let full_end = (unit + 1) * UNIT_LEN;
        boundaries.push(data_end - 1);
        boundaries.push(data_end);
        boundaries.push(data_end + 1);
        boundaries.push(full_end - 1);
        boundaries.push(full_end);
        boundaries.push(full_end + 1);
    }

    for len in boundaries {
        let input = &source[..len];
        let expected = reference_strip(input);

        let cow = strip_layout_gaps(input);
        if len <= DATA_LEN {
            assert!(matches!(cow, Cow::Borrowed(_)), "len {len}");
        } else {
            assert!(matches!(cow, Cow::Owned(_)), "len {len}");
        }
        assert_eq!(&*cow, expected.as_slice(), "strip_layout_gaps len {len}");

        let owned = input.to_vec();
        let ptr = owned.as_ptr();
        let cap = owned.capacity();
        let in_place = strip_layout_gaps_in_place(owned);
        assert_eq!(in_place.as_ptr(), ptr, "reallocated at len {len}");
        assert_eq!(in_place.capacity(), cap, "capacity changed at len {len}");
        assert_eq!(in_place, expected, "in_place len {len}");
    }
}

#[test]
fn two_functions_agree_around_three_units() {
    // Cover every length around each boundary up to just past three full units.
    let center_points = [
        DATA_LEN,
        UNIT_LEN,
        UNIT_LEN + DATA_LEN,
        2 * UNIT_LEN,
        2 * UNIT_LEN + DATA_LEN,
        3 * UNIT_LEN,
    ];
    let radius = GAP_LEN + 16;
    let max_len = 3 * UNIT_LEN + radius;
    let source = make_bytes(max_len);
    let full_expected = reference_strip(&source);

    for center in center_points {
        for len in center.saturating_sub(radius)..=(center + radius).min(max_len) {
            let kept = (len / UNIT_LEN) * DATA_LEN + (len % UNIT_LEN).min(DATA_LEN);
            let input = &source[..len];
            let expected = &full_expected[..kept];
            let cow = strip_layout_gaps(input);
            let owned = input.to_vec();
            let ptr = owned.as_ptr();
            let cap = owned.capacity();
            let in_place = strip_layout_gaps_in_place(owned);

            assert_eq!(in_place.as_ptr(), ptr, "reallocated at len {len}");
            assert_eq!(in_place.capacity(), cap, "capacity changed at len {len}");
            assert_eq!(&*cow, in_place.as_slice(), "disagreed at len {len}");
            assert_eq!(in_place.as_slice(), expected, "wrong bytes at len {len}");
        }
    }
}
