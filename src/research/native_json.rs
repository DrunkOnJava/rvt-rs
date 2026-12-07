//! Readers for the JSON shapes the native record modules share: an ElementId
//! field, a finite point, and an id-keyed value that every copy must agree on.

use crate::graph_value::Fv;
use std::collections::BTreeMap;

/// An ElementId field as `n`, in either shape ([`identifier_u64`]): reading
/// only Revit 2024's `{"m_id":{"m_id64":n}}` left every reader built on this
/// with no id on a save of 2015 to 2023 (#2326).
pub(crate) fn element_id(value: &Fv) -> Option<u64> {
    identifier_u64(value)
}

/// `{"m_id":{"m_id64":n}}` as `n`, signed: Revit 2024's shape only, for the
/// readers that leave the older one unread on purpose. The walls reader takes a
/// wall's join ids through this, and reading them on 2015 to 2023 moved
/// `rme_basic`'s walls to a flat cover where its 2024 save steps them (#1584,
/// and again with #2326); [`identifier_i64`] reads both shapes.
pub(crate) fn element_id_i64(value: &Fv) -> Option<i64> {
    value.pointer("/m_id/m_id64").and_then(Fv::as_i64)
}

/// An ElementId field as either shape of the schema saves it: the
/// `Identifier` under `m_id` holds `m_id64` from Revit 2024 and a 4-byte
/// `m_id` on 2015 to 2023 (RE-280), `{"m_id":{"m_id":n}}`.
pub(crate) fn identifier_i64(value: &Fv) -> Option<i64> {
    let identifier = value.get("m_id")?;
    identifier
        .get("m_id64")
        .or_else(|| identifier.get("m_id"))
        .and_then(Fv::as_i64)
}

/// [`identifier_i64`] as an unsigned id, `None` for a missing, non-integer or
/// negative one (an id of 0 comes back as `Some(0)`).
pub(crate) fn identifier_u64(value: &Fv) -> Option<u64> {
    identifier_i64(value).and_then(|n| u64::try_from(n).ok())
}

/// A three-number array as a point, `None` unless every coordinate is finite.
pub(crate) fn finite_triple(value: &Fv) -> Option<[f64; 3]> {
    let [x, y, z] = value.as_array()? else {
        return None;
    };
    let p = [x.as_f64()?, y.as_f64()?, z.as_f64()?];
    p.iter().all(|v| v.is_finite()).then_some(p)
}

/// Record `value` for `id`, or `None` once two copies disagree or one has
/// none.
pub(crate) fn agree<T: PartialEq>(map: &mut BTreeMap<u64, Option<T>>, id: u64, value: Option<T>) {
    match map.get_mut(&id) {
        None => {
            map.insert(id, value);
        }
        Some(held) => {
            if *held != value {
                *held = None;
            }
        }
    }
}
