//! Recover the sloped joins of a monolithic landing from the native straight
//! flights in its stair aggregate. The landing cap supplies the footprint and
//! the type thickness supplies the unjoined underside. Each flight supplies
//! the plane and full-width segment where its underside reaches the landing.

use std::collections::{BTreeMap, BTreeSet};

type Point = [f64; 2];
type Key = [i64; 2];
type Edge = (Key, Key);
type EdgeHeights = ([i64; 2], [i64; 2]);
const GRID: f64 = 1e-9;
const CONTACT: f64 = 2e-7;
const MAX_CELLS: usize = 4096;
/// How far, feet, a plane may put a point from the landing's underside: a plane
/// close to vertical, which only a file built for it holds, puts it past what a
/// grid coordinate can hold.
const REACH: f64 = 1e6;

#[derive(Clone)]
struct Mesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[usize; 3]>,
}

fn xy([x, y, _]: [f64; 3]) -> Point {
    [x, y]
}
fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn key(p: Point) -> Key {
    p.map(quantize)
}
fn quantize(x: f64) -> i64 {
    (x / GRID).round() as i64
}
fn point(k: Key) -> Point {
    k.map(|x| x as f64 * GRID)
}
fn area(a: Point, b: Point, c: Point) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn edges<T: Copy>(ring: &[T]) -> impl Iterator<Item = (T, T)> + '_ {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
        .take(ring.len())
}
fn finite(mesh: &Mesh) -> bool {
    !mesh.vertices.is_empty()
        && mesh.vertices.len() <= 16_384
        && !mesh.triangles.is_empty()
        && mesh.triangles.len() <= 32_768
        && mesh
            .vertices
            .iter()
            .flatten()
            .all(|x| x.is_finite() && x.abs() < 1e8)
        && mesh
            .triangles
            .iter()
            .flatten()
            .all(|&i| i < mesh.vertices.len())
}

#[derive(Clone, Copy)]
struct Join {
    axis: Point,
    lateral: Point,
    span: [f64; 2],
    width: [f64; 2],
    normal: [f64; 3],
    offset: f64,
}
impl Join {
    fn covers(self, p: Point) -> bool {
        let along = dot(p, self.axis);
        let across = dot(p, self.lateral);
        along > self.span[0]
            && along < self.span[1]
            && across > self.width[0]
            && across < self.width[1]
    }
    fn height(self, p: Point) -> f64 {
        (self.offset - dot(xy(self.normal), p)) / self.normal[2]
    }
}

fn range(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[lo, hi], x| {
        [lo.min(x), hi.max(x)]
    })
}

fn covers_station(
    segments: impl Iterator<Item = (Point, Point)>,
    axis: Point,
    lateral: Point,
    end: f64,
    [lo, hi]: [f64; 2],
) -> bool {
    let mut spans = Vec::new();
    for (a, b) in segments {
        if (dot(a, axis) - end).abs() > CONTACT || (dot(b, axis) - end).abs() > CONTACT {
            continue;
        }
        let [a, b] = range([a, b].into_iter().map(|p| dot(p, lateral)));
        if a <= hi && b >= lo {
            spans.push([a, b]);
        }
    }
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut covered = lo;
    for [a, b] in spans {
        if a > covered + CONTACT {
            return false;
        }
        covered = covered.max(b);
        if covered >= hi - CONTACT {
            return true;
        }
    }
    false
}

fn joins(flights: &[Mesh], boundary: &[Edge], bottom: f64, extent: f64) -> Option<Vec<Join>> {
    struct Soffit {
        normal: [f64; 3],
        offset: f64,
        segments: Vec<(Point, Point)>,
    }

    let mut joins = Vec::new();
    for flight in flights {
        let mut matched = false;
        let mut planes: Vec<Soffit> = Vec::new();
        for &[a, b, c] in &flight.triangles {
            let [a, b, c] = [a, b, c].map(|i| flight.vertices[i]);
            let u = std::array::from_fn::<_, 3, _>(|i| b[i] - a[i]);
            let v = std::array::from_fn::<_, 3, _>(|i| c[i] - a[i]);
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
            if length < 1e-14 {
                continue;
            }
            let normal = n.map(|x| x / length);
            if !(-1.0 + 1e-6..-1e-6).contains(&normal[2]) {
                continue;
            }
            let offset = a.into_iter().zip(normal).map(|(a, n)| a * n).sum::<f64>();
            let segments = [(xy(a), xy(b)), (xy(b), xy(c)), (xy(c), xy(a))];
            if let Some(plane) = planes.iter_mut().find(|plane| {
                plane
                    .normal
                    .iter()
                    .zip(normal)
                    .all(|(a, b)| (a - b).abs() < 1e-8)
                    && (plane.offset - offset).abs() < 1e-6
            }) {
                plane.segments.extend(segments);
            } else {
                // A straight flight has few underside planes. Bound work on a
                // model whose source class admits something more complicated.
                if planes.len() >= 64 {
                    return None;
                }
                planes.push(Soffit {
                    normal,
                    offset,
                    segments: segments.into(),
                });
            }
        }
        for Soffit {
            normal,
            offset,
            segments,
        } in planes
        {
            let slope = normal[0].hypot(normal[1]);
            let axis = [normal[0] / slope, normal[1] / slope];
            let lateral = [-axis[1], axis[0]];
            let width = range(flight.vertices.iter().map(|&p| dot(xy(p), lateral)));
            if width[1] - width[0] < CONTACT {
                continue;
            }
            let [start, end] = range(flight.vertices.iter().map(|&p| dot(xy(p), axis)));
            let crossing = (offset - normal[2] * bottom) / slope;
            for (station, sign) in [(start, -1.0), (end, 1.0)] {
                if !(CONTACT..=1.5 * extent).contains(&((crossing - station) * sign))
                    || !covers_station(
                        boundary.iter().map(|&(a, b)| (point(a), point(b))),
                        axis,
                        lateral,
                        station,
                        width,
                    )
                    || !covers_station(segments.iter().copied(), axis, lateral, station, width)
                {
                    continue;
                }
                if matched {
                    return None;
                }
                matched = true;
                let span = range([station, crossing].into_iter());
                joins.push(Join {
                    axis,
                    lateral,
                    span,
                    width,
                    normal,
                    offset,
                });
                if joins.len() > 2 {
                    return None;
                }
            }
        }
    }
    (joins.len() == 2).then_some(joins)
}

// Clip only convex cells. Starting from the native cap triangles makes the
// result valid for concave outlines without filling space outside the cap.
fn split_cells(cells: Vec<Vec<Key>>, axis: Point, offset: f64) -> Option<Vec<Vec<Key>>> {
    let mut result = Vec::new();
    let distance = |p| {
        let d = dot(point(p), axis) - offset;
        if d.abs() <= 2.0 * GRID { 0.0 } else { d }
    };
    for ring in cells {
        let [lo, hi] = range(ring.iter().copied().map(distance));
        if lo >= 0.0 || hi <= 0.0 {
            result.push(ring);
            continue;
        }
        let mut positive = Vec::new();
        let mut negative = Vec::new();
        for (a, b) in edges(&ring) {
            let (da, db) = (distance(a), distance(b));
            if da >= 0.0 {
                positive.push(a);
            }
            if da <= 0.0 {
                negative.push(a);
            }
            if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
                let (a, b) = (point(a), point(b));
                let u = da / (da - db);
                let middle = key(std::array::from_fn(|i| a[i] + u * (b[i] - a[i])));
                positive.push(middle);
                negative.push(middle);
            }
        }
        for mut part in [positive, negative] {
            part.dedup();
            if part.first() == part.last() {
                part.pop();
            }
            if part.len() < 3 {
                return None;
            }
            result.push(part);
        }
        if result.len() > MAX_CELLS {
            return None;
        }
    }
    Some(result)
}

#[derive(Default)]
struct Shell {
    indices: BTreeMap<[i64; 3], usize>,
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[usize; 3]>,
}
impl Shell {
    fn triangle(&mut self, tri: [[i64; 3]; 3]) -> Option<()> {
        let idx = tri.map(|p| {
            *self.indices.entry(p).or_insert_with(|| {
                let i = self.vertices.len();
                self.vertices.push(p.map(|q| q as f64 * GRID));
                i
            })
        });
        let [a, b, c] = idx.map(|i| self.vertices[i]);
        let u = std::array::from_fn::<_, 3, _>(|i| b[i] - a[i]);
        let v = std::array::from_fn::<_, 3, _>(|i| c[i] - a[i]);
        if [(0, 1), (1, 2), (2, 0)]
            .into_iter()
            .all(|(i, j)| (u[i] * v[j] - u[j] * v[i]).abs() < 1e-17)
        {
            return None;
        }
        self.triangles.push(idx);
        Some(())
    }
    fn finish(self, anchor: [f64; 3]) -> Option<Mesh> {
        let mut directed = BTreeSet::new();
        for tri in &self.triangles {
            for edge in edges(tri) {
                if !directed.insert(edge) {
                    return None;
                }
            }
        }
        if !directed.iter().all(|&(a, b)| directed.contains(&(b, a))) {
            return None;
        }
        let vertices = self
            .vertices
            .into_iter()
            .map(|p| std::array::from_fn(|i| p[i] + anchor[i]))
            .collect();
        Some(Mesh {
            vertices,
            triangles: self.triangles,
        })
    }
}

fn centroid(ring: &[Key]) -> Point {
    let n = ring.len() as f64;
    ring.iter()
        .map(|&p| point(p))
        .fold([0.0, 0.0], |sum, p| [sum[0] + p[0] / n, sum[1] + p[1] / n])
}
fn point3([x, y]: Key, z: i64) -> [i64; 3] {
    [x, y, z]
}

fn rebuild(landing: &Mesh, flights: &[Mesh]) -> Option<Mesh> {
    if !finite(landing)
        || flights.is_empty()
        || flights.len() > 16
        || flights.iter().any(|f| !finite(f))
    {
        return None;
    }
    let anchor = landing.vertices[0];
    let local = |p: [f64; 3]| std::array::from_fn(|i| p[i] - anchor[i]);
    let p: Vec<_> = landing.vertices.iter().copied().map(local).collect();
    let [bottom, top] = range(p.iter().map(|p| p[2]));
    if top - bottom < CONTACT
        || p.iter()
            .any(|p| (p[2] - top).abs().min((p[2] - bottom).abs()) > 2.0 * GRID)
    {
        return None;
    }
    let mut directed = BTreeSet::new();
    let mut cells = Vec::new();
    for tri in &landing.triangles {
        let t = tri.map(|i| p[i]);
        if t.iter().any(|p| (p[2] - top).abs() > 2.0 * GRID) {
            continue;
        }
        let ring = t.map(|p| key(xy(p)));
        if area(point(ring[0]), point(ring[1]), point(ring[2])) <= 0.0 {
            return None;
        }
        for edge in edges(&ring) {
            if !directed.insert(edge) {
                return None;
            }
        }
        cells.push(ring.to_vec());
    }
    if cells.is_empty() || cells.len() > MAX_CELLS {
        return None;
    }
    let boundary: Vec<_> = directed
        .iter()
        .copied()
        .filter(|&(a, b)| !directed.contains(&(b, a)))
        .collect();
    // Require exactly one closed boundary ring and no holes.
    let next: BTreeMap<_, _> = boundary.iter().copied().collect();
    if next.len() != boundary.len() {
        return None;
    }
    let first = *next.keys().next()?;
    let mut current = first;
    let mut count = 0;
    loop {
        current = *next.get(&current)?;
        count += 1;
        if current == first {
            break;
        }
        if count >= next.len() {
            return None;
        }
    }
    if count != next.len() {
        return None;
    }
    let extent = (0..2)
        .map(|n| {
            let [lo, hi] = range(p.iter().map(|p| p[n]));
            hi - lo
        })
        .fold(0.0, f64::max);
    let local_flights: Vec<_> = flights
        .iter()
        .map(|f| Mesh {
            vertices: f.vertices.iter().copied().map(local).collect(),
            triangles: f.triangles.clone(),
        })
        .collect();
    let joins = joins(&local_flights, &boundary, bottom, extent)?;
    for join in &joins {
        for (axis, limits) in [(join.axis, join.span), (join.lateral, join.width)] {
            for offset in limits {
                cells = split_cells(cells, axis, offset)?;
            }
        }
    }
    build_shell(cells, &joins, bottom, top, anchor)
}

fn build_shell(
    cells: Vec<Vec<Key>>,
    joins: &[Join],
    bottom: f64,
    top: f64,
    anchor: [f64; 3],
) -> Option<Mesh> {
    let mut faces = Vec::new();
    let mut heights: BTreeMap<Key, BTreeSet<i64>> = BTreeMap::new();
    let mut used = [false; 2];
    let z_bottom = quantize(bottom);
    let z_top = quantize(top);
    for ring in cells {
        let center = centroid(&ring);
        let covered = [joins[0].covers(center), joins[1].covers(center)];
        let selected = match covered {
            [false, false] => None,
            [true, false] => Some(0),
            [false, true] => Some(1),
            [true, true] => {
                let lo = usize::from(joins[0].height(center) > joins[1].height(center));
                if ring.iter().copied().map(point).any(|p| {
                    joins[lo].height(p) > bottom + 8.0 * GRID
                        || joins[1 - lo].height(p) < bottom - 8.0 * GRID
                }) {
                    return None;
                }
                Some(lo)
            }
        };
        if let Some(i) = selected {
            used[i] = true;
        }
        let z_at = |p: Point| {
            let height = selected.map_or(bottom, |i| joins[i].height(p));
            ((height - bottom).abs() <= REACH).then(|| quantize(height))
        };
        let mut values = Vec::new();
        for &p in &ring {
            let z = z_at(point(p))?;
            let z = if (z - z_bottom).abs() <= 8 {
                z_bottom
            } else {
                z
            };
            if z >= z_top - 8 {
                return None;
            }
            heights.entry(p).or_default().insert(z);
            values.push(z);
        }
        let z_center = z_at(center)?;
        faces.push((ring, values, z_center));
    }
    if !used.into_iter().all(|x| x) {
        return None;
    }
    for values in heights.values_mut() {
        let mut merged = BTreeSet::from([z_top]);
        for &z in values.iter() {
            if merged.range(z - 8..=z + 8).next().is_none() {
                merged.insert(z);
            }
        }
        *values = merged;
    }
    let mut shell = Shell::default();
    let mut boundary: BTreeMap<Edge, EdgeHeights> = BTreeMap::new();
    for (ring, values, z_center) in faces {
        let center = key(centroid(&ring));
        let values: Vec<_> = ring
            .iter()
            .zip(values)
            .map(|(p, z)| {
                *heights[p]
                    .iter()
                    .min_by_key(|&&value| (value - z).abs())
                    .expect("nonempty levels")
            })
            .collect();
        for ((a, b), (za, zb)) in edges(&ring).zip(edges(&values)) {
            if area(point(a), point(b), point(center)) <= 0.0 {
                return None;
            }
            shell.triangle([point3(a, z_top), point3(b, z_top), point3(center, z_top)])?;
            shell.triangle([point3(b, zb), point3(a, za), point3(center, z_center)])?;
            if boundary
                .insert((a, b), ([za, zb], [z_top, z_top]))
                .is_some()
            {
                return None;
            }
        }
    }
    while let Some(((mut a, mut b), (mut low, mut high))) = boundary.pop_first() {
        if let Some((mut other, _)) = boundary.remove(&(b, a)) {
            other.reverse();
            let delta = [other[0] - low[0], other[1] - low[1]];
            if delta == [0, 0] {
                continue;
            }
            if delta[0].min(delta[1]) < 0 && delta[0].max(delta[1]) > 0 {
                return None;
            }
            if delta[0].min(delta[1]) < 0 {
                std::mem::swap(&mut a, &mut b);
                low.reverse();
                other.reverse();
                std::mem::swap(&mut low, &mut other);
            }
            high = other;
        }
        let [za, zb] = low;
        let [ha, hb] = high;
        let mut panel = vec![point3(a, za)];
        panel.extend(heights[&b].range(zb..=hb).map(|&z| point3(b, z)));
        panel.extend(heights[&a].range(za..=ha).rev().map(|&z| point3(a, z)));
        if panel.first() == panel.last() {
            panel.pop();
        }
        panel.dedup();
        if panel.len() < 3 {
            continue;
        }
        let center = std::array::from_fn(|i| {
            (panel.iter().map(|p| p[i] as f64).sum::<f64>() / panel.len() as f64).round() as i64
        });
        for (a, b) in edges(&panel) {
            shell.triangle([a, b, center])?;
        }
    }
    shell.finish(anchor)
}

use super::{
    JOINED_LANDING_BODY_SOURCE, LANDING_SLAB_BODY_SOURCE, LANDING_TREAD_BODY_SOURCE,
    STAIR_RUN_BODY_SOURCE, curve_area_length,
};
use crate::ifc::body_geometry::{Placement, body_mesh, element_body};
use crate::ifc::entities::{
    BrepTriangle, IfcEntity, IndexedCurve, ProfileDef, Property, PropertySet, PropertyValue,
    SolidShape,
};
use crate::ifc::mesh_volume::closed_mesh_volume;

fn source(entity: &IfcEntity) -> Option<&str> {
    let IfcEntity::BuildingElement {
        property_set: Some(set),
        ..
    } = entity
    else {
        return None;
    };
    set.properties
        .iter()
        .find_map(|property| match (&*property.name, &property.value) {
            ("BodySource", PropertyValue::Text(value)) => Some(value.as_str()),
            _ => None,
        })
}

fn placed_mesh(entity: &IfcEntity) -> Option<(Mesh, Placement)> {
    let IfcEntity::BuildingElement {
        location_feet,
        rotation_radians,
        representation_map_index: None,
        ..
    } = entity
    else {
        return None;
    };
    let placement = Placement::new(*location_feet, *rotation_radians);
    let mesh = body_mesh(element_body(entity, &[])?)?;
    Some((
        Mesh {
            vertices: mesh
                .vertices
                .into_iter()
                .map(|p| placement.apply(p))
                .collect(),
            triangles: mesh
                .triangles
                .into_iter()
                .map(|tri| tri.map(|i| i as usize))
                .collect(),
        },
        placement,
    ))
}

pub(super) fn rebuild_stair_landings(
    entities: &mut [IfcEntity],
    aggregates: &BTreeMap<usize, Vec<usize>>,
) {
    for (&whole, parts) in aggregates {
        if !matches!(&entities[whole], IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCSTAIR")
            || parts.len() > 64
        {
            continue;
        }
        let flights: Vec<_> = parts.iter().filter_map(|&part| {
            let entity = &entities[part];
            if !matches!(entity, IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCSTAIRFLIGHT")
                || source(entity) != Some(STAIR_RUN_BODY_SOURCE)
            {
                return None;
            }
            Some(placed_mesh(entity)?.0)
        }).collect();
        if flights.len() < 2 || flights.len() > 16 {
            continue;
        }

        for &part in parts {
            let entity = &mut entities[part];
            if !matches!(entity, IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCSLAB")
                || source(entity) != Some(LANDING_SLAB_BODY_SOURCE)
            {
                continue;
            }
            let Some((landing, placement)) = placed_mesh(entity) else {
                continue;
            };
            let Some(new_body) = rebuild(&landing, &flights) else {
                continue;
            };
            let vertices_feet = new_body
                .vertices
                .into_iter()
                .map(|p| {
                    let [x, y, z] = std::array::from_fn(|i| p[i] - placement.origin[i]);
                    [
                        placement.cos * x + placement.sin * y,
                        -placement.sin * x + placement.cos * y,
                        z,
                    ]
                })
                .collect();
            let triangles = new_body
                .triangles
                .into_iter()
                .map(|[a, b, c]| BrepTriangle(a as u32, b as u32, c as u32))
                .collect();
            let IfcEntity::BuildingElement {
                solid_shape,
                extrusion,
                property_set: Some(set),
                ..
            } = entity
            else {
                continue;
            };
            let Some(tag) = set
                .properties
                .iter_mut()
                .find(|property| property.name == "BodySource")
            else {
                continue;
            };
            *extrusion = None;
            *solid_shape = Some(SolidShape::FacetedBrep {
                vertices_feet,
                triangles,
            });
            tag.value = PropertyValue::Text(JOINED_LANDING_BODY_SOURCE.into());
        }
    }
}

/// Give each landing that's drawn as Revit draws it the `NetVolume` of its solid (RE-603): one
/// whose underside follows its flights, and one that's a single tread.
pub(super) fn add_landing_volumes(entities: &mut Vec<IfcEntity>) {
    let mut volumes: Vec<(usize, f64)> = Vec::new();
    for (index, entity) in entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            solid_shape: Some(solid),
            ..
        } = entity
        else {
            continue;
        };
        if ifc_type != "IFCSLAB" {
            continue;
        }
        let volume = match (source(entity), solid) {
            (
                Some(JOINED_LANDING_BODY_SOURCE),
                SolidShape::FacetedBrep {
                    vertices_feet,
                    triangles,
                },
            ) => closed_mesh_volume(vertices_feet, triangles),
            (
                Some(LANDING_TREAD_BODY_SOURCE),
                SolidShape::PlacedExtrusion {
                    profile: ProfileDef::IndexedPolyCurve { points, segments },
                    depth_feet,
                    ..
                },
            ) => curve_area_length(&IndexedCurve {
                points: points.clone(),
                segments: segments.clone(),
            })
            .map(|(area, _)| area.abs() * depth_feet),
            _ => None,
        };
        let volume = volume.filter(|volume| volume.is_finite() && *volume > 0.0);
        volumes.extend(volume.map(|volume| (index, volume)));
    }
    for (element, volume) in volumes {
        entities.push(IfcEntity::ElementPropertySet {
            element,
            set: PropertySet {
                name: "Qto_SlabBaseQuantities".into(),
                properties: vec![Property {
                    name: "NetVolume".into(),
                    value: PropertyValue::VolumeCubicFeet(volume),
                }],
            },
        });
    }
}
