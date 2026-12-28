//! A mesh with each place its corners are at once.
//!
//! A saved mesh is made of faces, and each face has corners of its own. So a point where three
//! faces meet is in it three times, and one on the rim of a finely cut pipe once for each strip.
//! In the IFC of Autodesk's `rme_basic` sample 2,034,366 corners were at 410,662 places, and took
//! more than half of the file.

use std::collections::HashMap;
use std::hash::Hash;

/// The places that a mesh's corners are at.
pub(super) struct Places {
    /// The first corner at each place.
    pub first: Vec<usize>,
    /// The place that each corner is at, an index into `first`.
    pub of_corner: Vec<u32>,
}

/// The places of `corners`, each a key that two corners share where they are at one place.
pub(super) fn places<K: Eq + Hash>(corners: impl ExactSizeIterator<Item = K>) -> Places {
    let mut first: Vec<usize> = Vec::new();
    let mut found: HashMap<K, u32> = HashMap::with_capacity(corners.len() / 2);
    let of_corner = corners
        .enumerate()
        .map(|(corner, key)| {
            *found.entry(key).or_insert_with(|| {
                first.push(corner);
                (first.len() - 1) as u32
            })
        })
        .collect();
    Places { first, of_corner }
}
