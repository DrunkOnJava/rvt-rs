//! A project's active site and where it sits in the project's shared coordinates (RE-505, #2218).
//!
//! `ActiveGeoLocationTrackingElement.m_activeGeoLocationId` names the active `GeoLocation`; its `InstanceInfo` object
//! holds `m_Trf`, a 3×3 matrix `M` (stored by rows) and an origin `m_or` that map shared coordinates to internal ones
//! in feet, and `m_symbolId` names the `GeoSite` whose `m_dLatitude` and `m_dLongitude` are the site's location in
//! radians. `M`'s first row is the internal x axis in shared coordinates, and `−Mᵀ·m_or` is the internal origin's
//! position there: both equal the `IfcSite` placement of Revit's own export on 23 models (RE-505).
//!
//! Fails closed (returns `None`) when the file holds no tracker or more than one; when the active id names no
//! `GeoLocation`, or one with no `InstanceInfo` or no `GeoSite`; when an angle is not finite or out of range; and
//! when the matrix is not a rotation. A release the native record path does not read is an error from
//! `extract_graphs`, which the caller treats as no site.

use std::collections::{BTreeMap, BTreeSet};

use crate::RevitFile;
use crate::research::graph_value::Fv;
use crate::research::native_document::{self, Options};
use crate::research::native_parameters::ObjectGraph;

/// The active site as the records hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveSite {
    /// The active `GeoLocation`'s `m_name`.
    pub name: Option<String>,
    /// `GeoSite.m_dLatitude`, radians.
    pub latitude: f64,
    /// `GeoSite.m_dLongitude`, radians.
    pub longitude: f64,
    /// `m_Trf`'s matrix, by rows: shared to internal.
    pub matrix: [[f64; 3]; 3],
    /// `m_Trf`'s origin, feet.
    pub origin: [f64; 3],
}

impl ActiveSite {
    /// The internal origin's position in shared coordinates, feet: `−Mᵀ·m_or`.
    pub fn internal_origin_in_shared(&self) -> [f64; 3] {
        let (m, o) = (&self.matrix, &self.origin);
        // `0.0 -` rather than a negation: a zero origin (most files) would otherwise print and serialise as -0.0.
        [0, 1, 2].map(|i| 0.0 - (m[0][i] * o[0] + m[1][i] * o[1] + m[2][i] * o[2]))
    }

    /// The angle of the internal x axis in shared coordinates, radians, counter-clockwise from the shared x axis.
    pub fn internal_x_axis_turn(&self) -> f64 {
        self.matrix[0][1].atan2(self.matrix[0][0])
    }
}

const CLASSES: [&str; 3] = ["ActiveGeoLocationTrackingElement", "GeoLocation", "GeoSite"];
const ROTATION_TOLERANCE: f64 = 1e-9;

/// An ElementId field as the reader gives it: `m_id64` from Revit 2024 on, a 32-bit `m_id` before.
fn element_id(value: Option<&Fv>) -> Option<u64> {
    let value = value?;
    value
        .pointer("/m_id/m_id64")
        .or_else(|| value.pointer("/m_id/m_id"))
        .and_then(Fv::as_i64)
        .and_then(|id| u64::try_from(id).ok())
}

fn numbers<const N: usize>(value: Option<&Fv>) -> Option<[f64; N]> {
    let items = value?.as_array()?;
    if items.len() != N {
        return None;
    }
    let mut out = [0.0; N];
    for (slot, item) in out.iter_mut().zip(items) {
        let v = item.as_f64()?;
        if !v.is_finite() {
            return None;
        }
        *slot = v;
    }
    Some(out)
}

fn matrix(value: Option<&Fv>) -> Option<[[f64; 3]; 3]> {
    let rows = value?.as_array()?;
    if rows.len() != 3 {
        return None;
    }
    let mut out = [[0.0; 3]; 3];
    for (slot, row) in out.iter_mut().zip(rows) {
        *slot = numbers::<3>(Some(row))?;
    }
    Some(out)
}

/// True when the rows are orthonormal and the determinant is +1, within `ROTATION_TOLERANCE`.
fn is_rotation(m: &[[f64; 3]; 3]) -> bool {
    let dot = |a: &[f64; 3], b: &[f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    for (i, a) in m.iter().enumerate() {
        for (j, b) in m.iter().enumerate() {
            let want = if i == j { 1.0 } else { 0.0 };
            if (dot(a, b) - want).abs() > ROTATION_TOLERANCE {
                return false;
            }
        }
    }
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    (det - 1.0).abs() <= ROTATION_TOLERANCE
}

fn object<'a>(graph: &'a ObjectGraph, class: &str) -> Option<&'a Fv> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .map(|object| &object.fields)
}

/// The project's active site, in one pass over the three classes' records.
pub fn read(rf: &mut RevitFile) -> anyhow::Result<Option<ActiveSite>> {
    let classes: BTreeSet<String> = CLASSES.iter().map(|class| class.to_string()).collect();
    let options = Options {
        selected_classes: classes.clone(),
        graph_classes: Some(classes),
        ..Options::default()
    };
    type Location = (Option<String>, Option<([[f64; 3]; 3], [f64; 3], u64)>);
    let mut active: Vec<Option<u64>> = Vec::new();
    let mut locations: BTreeMap<u64, Location> = BTreeMap::new();
    let mut sites: BTreeMap<u64, (Option<f64>, Option<f64>)> = BTreeMap::new();
    native_document::extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match class {
            "ActiveGeoLocationTrackingElement" => {
                let fields = object(graph, class);
                active.push(fields.and_then(|f| element_id(f.get("m_activeGeoLocationId"))));
            }
            "GeoLocation" => {
                let name = object(graph, class)
                    .and_then(|f| f.get("m_name"))
                    .and_then(Fv::as_str)
                    .map(str::to_string);
                let transform = object(graph, "InstanceInfo").and_then(|info| {
                    let trf = info.get("m_Trf")?;
                    Some((
                        matrix(trf.get("m_3x3"))?,
                        numbers::<3>(trf.get("m_or"))?,
                        element_id(info.get("m_symbolId"))?,
                    ))
                });
                locations.insert(id, (name, transform));
            }
            "GeoSite" => {
                let fields = object(graph, class);
                let angle = |name: &str| fields.and_then(|f| f.get(name)).and_then(Fv::as_f64);
                sites.insert(id, (angle("m_dLatitude"), angle("m_dLongitude")));
            }
            _ => {}
        }
        Ok(())
    })?;
    let [Some(active_id)] = active.as_slice() else {
        return Ok(None);
    };
    let Some((name, Some((m, origin, symbol)))) = locations.get(active_id) else {
        return Ok(None);
    };
    let Some((Some(latitude), Some(longitude))) = sites.get(symbol) else {
        return Ok(None);
    };
    let (latitude, longitude) = (*latitude, *longitude);
    let half_pi = std::f64::consts::FRAC_PI_2;
    let pi = std::f64::consts::PI;
    if !latitude.is_finite()
        || !longitude.is_finite()
        || latitude.abs() > half_pi
        || longitude.abs() > pi
    {
        return Ok(None);
    }
    if !is_rotation(m) {
        return Ok(None);
    }
    Ok(Some(ActiveSite {
        name: name.clone(),
        latitude,
        longitude,
        matrix: *m,
        origin: *origin,
    }))
}
