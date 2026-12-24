//! The openings each element is voided by, cut out of its drawn body for the
//! viewer's GLB ([`super::gltf`]), and out of a wall's saved mesh to see whether
//! that has them already ([`super::mesh_wall_ends`], RE-584).
//!
//! The STEP file keeps an element's body whole and voids it through
//! `IfcRelVoidsElement`, which an IFC viewer subtracts. The GLB has no such
//! relation, so an opening is subtracted here from the host's triangles: every
//! opening the STEP writer writes, placed as it places it, in the host's own
//! frame.
//!
//! An opening is a prism: a plane outline swept along a vector. The outline
//! is cut into convex pieces (its triangulation, or itself where it is
//! convex). The host's triangles lose what lies inside any piece, boundary
//! included, and the opening's own faces are added where they lie inside the
//! host, wound to face into the void. "Inside the host" is the mesh's
//! generalised winding number, so a body need not be convex; a body that is
//! not closed (a two-sided shape) gets its hole but no reveals.

use super::IfcModel;
use super::body_geometry::{Mesh, Placement, Point2, exact_section};
use super::entities::{Extrusion, IfcEntity, OpeningCut, ProfileDef};
use crate::vector_math::{cross, dot, sub};
use std::cell::Cell as Counter;
use std::collections::{BTreeMap, BTreeSet};

/// Distance within which a point lies on a plane, feet (0.03 mm). Revit
/// saves an opening that ends at its wall's face a few hundred-thousandths of
/// a foot short of it or past it; the sliver of wall that would leave is
/// rounding, and is cut away with the opening.
const ON_PLANE_FEET: f64 = 1e-4;

/// Surface an opening must remove before a body is redrawn, square feet.
const REMOVED_SQUARE_FEET: f64 = 1e-6;

/// How far behind a reveal its body is looked for, feet: well inside
/// [`ON_PLANE_FEET`], so the thinnest sliver of body an opening leaves keeps
/// its reveal.
const BEHIND_FEET: f64 = ON_PLANE_FEET / 100.0;

/// Area below which a clipped piece is dropped, square feet.
const SLIVER_SQUARE_FEET: f64 = 1e-10;

/// Steps [`subtract`] may take on one body: a corner of a piece set against a
/// plane, a piece set against an opening's box, or a triangle of the body read
/// for a point. The pieces grow with the square of the openings' sides and each
/// reveal is tested against every triangle, and a hostile file sets both, so a
/// body past them is drawn whole, as one whose openings do not triangulate is.
/// Over the 101 models Measure exports, no body takes more than 286,388 (a wall
/// of Core Interior; run 50903032067).
const MAX_BODY_STEPS: u64 = 1 << 25;

/// Steps the bodies of one model may take together: [`MODEL_STEPS`], twice what
/// one body may, so that one body drawn whole leaves the others their cuts, and
/// [`MODEL_STEPS_PER_BODY`] for each body with an opening, so that the work
/// stays in proportion to the model however large it is. The most one of those
/// models takes is 7.3 million, 46,822 a body (Core Interior).
const MODEL_STEPS: u64 = 2 * MAX_BODY_STEPS;
const MODEL_STEPS_PER_BODY: u64 = 1 << 18;

/// Openings one body may have and still be cut: each is set against the ones
/// before it, to keep one of those that coincide. The most a body of those
/// models has is 33.
const MAX_BODY_OPENINGS: usize = 4096;

/// The steps left to one body ([`MAX_BODY_STEPS`]) and to its model
/// ([`MODEL_STEPS`]).
#[derive(Debug)]
pub(crate) struct Steps {
    body: Counter<u64>,
    model: Counter<u64>,
}

impl Steps {
    /// The steps of a model that has openings in `bodies` of its bodies.
    pub(crate) fn new(bodies: usize) -> Self {
        let bodies = u64::try_from(bodies).unwrap_or(u64::MAX);
        Self {
            body: Counter::new(MAX_BODY_STEPS),
            model: Counter::new(
                MODEL_STEPS.saturating_add(MODEL_STEPS_PER_BODY.saturating_mul(bodies)),
            ),
        }
    }

    /// Take `steps`; `None` once the body or the model has none left.
    fn take(&self, steps: usize) -> Option<()> {
        let steps = u64::try_from(steps).ok()?;
        self.body.set(self.body.get().checked_sub(steps)?);
        self.model.set(self.model.get().checked_sub(steps)?);
        Some(())
    }
}

/// A plane: points `p` with `dot(normal, p) <= offset` lie inside.
#[derive(Debug, Clone, Copy)]
struct Plane {
    normal: [f64; 3],
    offset: f64,
}

impl Plane {
    fn distance(&self, p: [f64; 3]) -> f64 {
        dot(self.normal, p) - self.offset
    }
}

/// One convex piece of an opening: the planes bounding it.
#[derive(Debug, Clone)]
struct Cell {
    planes: Vec<Plane>,
    min: [f64; 3],
    max: [f64; 3],
}

/// An opening in its host's frame: `outline` swept along `sweep`.
#[derive(Debug, Clone)]
pub(crate) struct OpeningPrism {
    /// The outline's points, in the host's frame.
    outline: Vec<[f64; 3]>,
    /// Triangles over `outline` covering it.
    triangles: Vec<[usize; 3]>,
    sweep: [f64; 3],
    cells: Vec<Cell>,
}

/// Frame a plane outline is drawn in: `origin + x * u + y * v`.
struct OutlineFrame {
    origin: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
}

impl OpeningPrism {
    /// Its extents along the three axes of its host's frame, where it is a box
    /// along them.
    pub(super) fn upright_box(&self) -> Option<[[f64; 2]; 3]> {
        let mut extents = [[f64::INFINITY, f64::NEG_INFINITY]; 3];
        let swept = |p: &[f64; 3]| std::array::from_fn(|axis| p[axis] + self.sweep[axis]);
        let corners: Vec<[f64; 3]> = self.outline.iter().flat_map(|p| [*p, swept(p)]).collect();
        for corner in &corners {
            for (extent, value) in extents.iter_mut().zip(corner) {
                *extent = [extent[0].min(*value), extent[1].max(*value)];
            }
        }
        let on_a_corner = |corner: &[f64; 3]| {
            corner.iter().zip(&extents).all(|(value, extent)| {
                (value - extent[0]).abs() <= ON_PLANE_FEET
                    || (value - extent[1]).abs() <= ON_PLANE_FEET
            })
        };
        (self.outline.len() == 4 && corners.iter().all(on_a_corner)).then_some(extents)
    }

    /// The prism of `outline` (in `frame`) swept along `sweep`, or `None`
    /// where it has no volume.
    fn new(outline: &[Point2], frame: &OutlineFrame, sweep: [f64; 3]) -> Option<OpeningPrism> {
        if !sweep.iter().all(|v| v.is_finite()) || dot(sweep, sweep).sqrt() <= ON_PLANE_FEET {
            return None;
        }
        // Exactly the outline: where it does not triangulate (a ring that
        // crosses itself) the body is left whole, never cut by a box around it.
        let section = exact_section(outline, &[])?;
        let ring = section.rings.first()?;
        let at = |(x, y): Point2| {
            [
                frame.origin[0] + x * frame.u[0] + y * frame.v[0],
                frame.origin[1] + x * frame.u[1] + y * frame.v[1],
                frame.origin[2] + x * frame.u[2] + y * frame.v[2],
            ]
        };
        let outline3: Vec<[f64; 3]> = ring.iter().map(|&p| at(p)).collect();
        if outline3.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        // The section's cap points are the ring's, in order, where it has no
        // hole: the triangles index the ring.
        if section.cap_points.len() != ring.len() {
            return None;
        }
        let triangles: Vec<[usize; 3]> = section
            .cap_triangles
            .iter()
            .map(|&[a, b, c]| [a as usize, b as usize, c as usize])
            .collect();
        let pieces: Vec<Vec<[f64; 3]>> = if is_convex(ring) {
            vec![outline3.clone()]
        } else {
            triangles
                .iter()
                .map(|t| t.iter().map(|&i| outline3[i]).collect())
                .collect()
        };
        let cells: Vec<Cell> = pieces
            .iter()
            .filter_map(|base| prism_cell(base, sweep))
            .collect();
        if cells.is_empty() {
            return None;
        }
        Some(OpeningPrism {
            outline: outline3,
            triangles,
            sweep,
            cells,
        })
    }

    /// The same prism in another frame: `map` moves a point.
    fn mapped(&self, map: impl Fn([f64; 3]) -> [f64; 3]) -> Option<OpeningPrism> {
        let origin = map([0.0; 3]);
        let outline: Vec<[f64; 3]> = self.outline.iter().map(|&p| map(p)).collect();
        let sweep = sub(map(self.sweep), origin);
        let pieces: Vec<Vec<[f64; 3]>> = if self.cells.len() == 1 {
            vec![outline.clone()]
        } else {
            self.triangles
                .iter()
                .map(|t| t.iter().map(|&i| outline[i]).collect())
                .collect()
        };
        let cells: Vec<Cell> = pieces
            .iter()
            .filter_map(|base| prism_cell(base, sweep))
            .collect();
        (!cells.is_empty()).then(|| OpeningPrism {
            outline,
            triangles: self.triangles.clone(),
            sweep,
            cells,
        })
    }

    /// Whether `other` is the same prism, to within [`ON_PLANE_FEET`].
    fn same_as(&self, other: &OpeningPrism) -> bool {
        let near = |a: [f64; 3], b: [f64; 3]| {
            let d = sub(a, b);
            dot(d, d).sqrt() <= ON_PLANE_FEET * 10.0
        };
        self.outline.len() == other.outline.len()
            && near(self.sweep, other.sweep)
            && self
                .outline
                .iter()
                .zip(&other.outline)
                .all(|(&a, &b)| near(a, b))
    }

    /// The opening's faces, each wound to face out of the prism.
    fn faces(&self) -> Vec<Vec<[f64; 3]>> {
        let mut faces = Vec::new();
        let top = |p: [f64; 3]| add(p, self.sweep);
        // Facing `outward`: reversed where its own winding faces the other way.
        let mut push = |mut face: Vec<[f64; 3]>, outward: [f64; 3]| {
            if dot(newell(&face), outward) < 0.0 {
                face.reverse();
            }
            faces.push(face);
        };
        for t in &self.triangles {
            let base: Vec<[f64; 3]> = t.iter().map(|&i| self.outline[i]).collect();
            let lid: Vec<[f64; 3]> = base.iter().map(|&p| top(p)).collect();
            push(base, scale(self.sweep, -1.0));
            push(lid, self.sweep);
        }
        // The outline runs counter-clockwise about its own normal, so an
        // edge's outside lies along the edge crossed with that normal.
        let normal = newell(&self.outline);
        for i in 0..self.outline.len() {
            let a = self.outline[i];
            let b = self.outline[(i + 1) % self.outline.len()];
            push(vec![a, b, top(b), top(a)], cross(sub(b, a), normal));
        }
        faces
    }
}

/// The convex cell of a convex `base` polygon swept along `sweep`.
fn prism_cell(base: &[[f64; 3]], sweep: [f64; 3]) -> Option<Cell> {
    if base.len() < 3 {
        return None;
    }
    let n = unit(newell(base))?;
    let centre = add(polygon_centre(base), scale(sweep, 0.5));
    let mut planes = Vec::with_capacity(base.len() + 2);
    let mut push = |normal: [f64; 3], through: [f64; 3]| {
        let mut plane = Plane {
            normal,
            offset: dot(normal, through),
        };
        if plane.distance(centre) > 0.0 {
            plane = Plane {
                normal: scale(normal, -1.0),
                offset: -plane.offset,
            };
        }
        planes.push(plane);
    };
    // A sweep in the outline's plane has no volume.
    if dot(n, sweep).abs() <= ON_PLANE_FEET {
        return None;
    }
    push(n, base[0]);
    push(n, add(base[0], sweep));
    for i in 0..base.len() {
        let a = base[i];
        let b = base[(i + 1) % base.len()];
        if let Some(normal) = unit(cross(sub(b, a), sweep)) {
            push(normal, a);
        }
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for &p in base {
        for q in [p, add(p, sweep)] {
            for k in 0..3 {
                min[k] = min[k].min(q[k]);
                max[k] = max[k].max(q[k]);
            }
        }
    }
    Some(Cell { planes, min, max })
}

fn is_convex(ring: &[Point2]) -> bool {
    let n = ring.len();
    (0..n).all(|i| {
        let (a, b, c) = (ring[i], ring[(i + 1) % n], ring[(i + 2) % n]);
        (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) >= -1e-12
    })
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(v, v).sqrt();
    (length.is_finite() && length > 1e-12).then(|| scale(v, 1.0 / length))
}

/// A polygon's normal (Newell's method), its length twice the area.
fn newell(polygon: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for i in 0..polygon.len() {
        let a = polygon[i];
        let b = polygon[(i + 1) % polygon.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

fn polygon_centre(polygon: &[[f64; 3]]) -> [f64; 3] {
    let mut sum = [0.0; 3];
    for &p in polygon {
        sum = add(sum, p);
    }
    scale(sum, 1.0 / polygon.len().max(1) as f64)
}

fn area(polygon: &[[f64; 3]]) -> f64 {
    dot(newell(polygon), newell(polygon)).sqrt() / 2.0
}

/// `polygon` split by `plane` into the part outside it and the part inside,
/// a point on the plane counting as inside. Both keep the polygon's winding.
fn split(polygon: &[[f64; 3]], plane: &Plane) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let mut outside = Vec::new();
    let mut inside = Vec::new();
    let n = polygon.len();
    for i in 0..n {
        let p = polygon[i];
        let q = polygon[(i + 1) % n];
        let (dp, dq) = (plane.distance(p), plane.distance(q));
        // A point on the plane belongs to both parts.
        if dp >= -ON_PLANE_FEET {
            outside.push(p);
        }
        if dp <= ON_PLANE_FEET {
            inside.push(p);
        }
        // An edge from strictly one side to strictly the other crosses.
        if (dp > ON_PLANE_FEET && dq < -ON_PLANE_FEET)
            || (dp < -ON_PLANE_FEET && dq > ON_PLANE_FEET)
        {
            let t = dp / (dp - dq);
            let x = add(p, scale(sub(q, p), t));
            outside.push(x);
            inside.push(x);
        }
    }
    // A part needs a point strictly on its side; a polygon lying on the
    // plane is inside it.
    let any_out = polygon.iter().any(|&p| plane.distance(p) > ON_PLANE_FEET);
    let any_in = polygon.iter().any(|&p| plane.distance(p) < -ON_PLANE_FEET);
    if !any_out {
        return (Vec::new(), polygon.to_vec());
    }
    if !any_in {
        return (polygon.to_vec(), Vec::new());
    }
    let keep = |polygon: Vec<[f64; 3]>| {
        if polygon.len() >= 3 && area(&polygon) > SLIVER_SQUARE_FEET {
            polygon
        } else {
            Vec::new()
        }
    };
    (keep(outside), keep(inside))
}

fn bounds(polygon: &[[f64; 3]]) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in polygon {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    (min, max)
}

fn overlaps(cell: &Cell, (min, max): ([f64; 3], [f64; 3])) -> bool {
    (0..3).all(|k| min[k] <= cell.max[k] + ON_PLANE_FEET && max[k] >= cell.min[k] - ON_PLANE_FEET)
}

/// The parts of `polygon` outside every cell, or `None` where the steps run
/// out.
fn outside_cells<'a>(
    polygon: Vec<[f64; 3]>,
    cells: impl Iterator<Item = &'a Cell>,
    steps: &Steps,
) -> Option<Vec<Vec<[f64; 3]>>> {
    let mut pieces = vec![polygon];
    for cell in cells {
        steps.take(pieces.len())?;
        let mut next = Vec::with_capacity(pieces.len());
        for piece in pieces {
            if !overlaps(cell, bounds(&piece)) {
                next.push(piece);
                continue;
            }
            let mut rest = piece;
            for plane in &cell.planes {
                steps.take(rest.len())?;
                let (outside, inside) = split(&rest, plane);
                if !outside.is_empty() {
                    next.push(outside);
                }
                rest = inside;
                if rest.is_empty() {
                    break;
                }
            }
        }
        pieces = next;
    }
    Some(pieces)
}

/// The generalised winding number of a closed mesh about `p`: 1 inside, 0
/// outside, a half on its surface.
fn winding_number(mesh: &Mesh, p: [f64; 3]) -> f64 {
    let mut total = 0.0;
    for &[a, b, c] in &mesh.triangles {
        let (Some(&a), Some(&b), Some(&c)) = (
            mesh.vertices.get(a as usize),
            mesh.vertices.get(b as usize),
            mesh.vertices.get(c as usize),
        ) else {
            continue;
        };
        let (a, b, c) = (sub(a, p), sub(b, p), sub(c, p));
        let (la, lb, lc) = (dot(a, a).sqrt(), dot(b, b).sqrt(), dot(c, c).sqrt());
        let numerator = dot(a, cross(b, c));
        let denominator = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
        total += 2.0 * numerator.atan2(denominator);
    }
    total / (4.0 * std::f64::consts::PI)
}

/// The distinct planes of a mesh's triangles, or `None` where the steps run
/// out.
fn mesh_planes(mesh: &Mesh, steps: &Steps) -> Option<Vec<Plane>> {
    let mut planes: Vec<Plane> = Vec::new();
    for &[a, b, c] in &mesh.triangles {
        let (Some(&a), Some(&b), Some(&c)) = (
            mesh.vertices.get(a as usize),
            mesh.vertices.get(b as usize),
            mesh.vertices.get(c as usize),
        ) else {
            continue;
        };
        let Some(normal) = unit(cross(sub(b, a), sub(c, a))) else {
            continue;
        };
        let plane = Plane {
            normal,
            offset: dot(normal, a),
        };
        steps.take(planes.len())?;
        let known = planes.iter().any(|q| {
            let same = dot(q.normal, plane.normal);
            (same > 1.0 - 1e-9 && (q.offset - plane.offset).abs() <= ON_PLANE_FEET)
                || (same < -1.0 + 1e-9 && (q.offset + plane.offset).abs() <= ON_PLANE_FEET)
        });
        if !known {
            planes.push(plane);
        }
    }
    Some(planes)
}

/// The parts of `polygon` with `mesh` behind them: the polygon is cut by
/// every plane of the mesh's triangles that crosses it, so each part lies
/// wholly inside or wholly outside, and a part is kept where the mesh winds
/// about a point just behind its centre. `None` where the steps run out.
fn inside_mesh(
    polygon: Vec<[f64; 3]>,
    mesh: &Mesh,
    planes: &[Plane],
    steps: &Steps,
) -> Option<Vec<Vec<[f64; 3]>>> {
    let mut pieces = vec![polygon];
    for plane in planes {
        let mut next = Vec::with_capacity(pieces.len());
        for piece in pieces {
            steps.take(piece.len())?;
            let crossed = piece.iter().any(|&p| plane.distance(p) > ON_PLANE_FEET)
                && piece.iter().any(|&p| plane.distance(p) < -ON_PLANE_FEET);
            if !crossed {
                next.push(piece);
                continue;
            }
            let (outside, inside) = split(&piece, plane);
            next.extend([outside, inside].into_iter().filter(|p| !p.is_empty()));
        }
        pieces = next;
    }
    // A piece lying on a face of the body that faces it, to within
    // [`ON_PLANE_FEET`], is where that face was cut away with the opening: it
    // is dropped. One lying on a side of a hole the body already has takes the
    // place of that side, which was cut away as well, wherever within that
    // distance it stood. Any other piece faces into the void with the body's
    // material behind it, tested just behind its centre.
    let mut kept = Vec::new();
    for piece in pieces {
        // Each of the three tests reads every triangle.
        steps.take(mesh.triangles.len().saturating_mul(3))?;
        let Some(normal) = unit(newell(&piece)) else {
            continue;
        };
        let centre = polygon_centre(&piece);
        let has = |facing: Facing| on_surface(mesh, centre, normal, facing);
        let behind = || winding_number(mesh, sub(centre, scale(normal, BEHIND_FEET))) > 0.5;
        if !has(Facing::Against) && (has(Facing::Along) || behind()) {
            kept.push(piece);
        }
    }
    Some(kept)
}

/// Which way a face of the body looks, beside a face of an opening.
#[derive(Clone, Copy)]
enum Facing {
    /// The other way: it's the face of the body the opening ends at.
    Against,
    /// The same way: it's a side of a hole the body already has.
    Along,
}

/// How far from 1 the cosine between a side of a hole and the opening's own face may be. The
/// side of a layer 15 mm thick, with corners 0.03 mm off, leans by 0.004.
const SIDE_COSINE: f64 = 1e-4;

/// Whether `p`, on a plane facing `normal`, lies on a triangle of `mesh` in
/// that plane that looks the way `facing` says, to within [`ON_PLANE_FEET`].
fn on_surface(mesh: &Mesh, p: [f64; 3], normal: [f64; 3], facing: Facing) -> bool {
    triangles_of(mesh).any(|[a, b, c]| {
        let Some(n) = unit(cross(sub(b, a), sub(c, a))) else {
            return false;
        };
        let looks = match facing {
            Facing::Against => dot(n, normal) <= -1.0 + 1e-9,
            Facing::Along => dot(n, normal) >= 1.0 - SIDE_COSINE,
        };
        if !looks || dot(n, sub(p, a)).abs() > ON_PLANE_FEET {
            return false;
        }
        // Inside the triangle, edges included, to within the tolerance.
        [(a, b), (b, c), (c, a)].iter().all(|&(from, to)| {
            unit(cross(n, sub(to, from)))
                .is_none_or(|inward| dot(inward, sub(p, from)) >= -ON_PLANE_FEET)
        })
    })
}

fn push_polygon(mesh: &mut Mesh, polygon: &[[f64; 3]]) {
    let Ok(base) = u32::try_from(mesh.vertices.len()) else {
        return;
    };
    mesh.vertices.extend_from_slice(polygon);
    for i in 1..polygon.len().saturating_sub(1) as u32 {
        mesh.triangles.push([base, base + i, base + i + 1]);
    }
}

/// What cutting its openings out of a body gave.
#[derive(Debug)]
pub(crate) enum Cut {
    /// The body, cut.
    Body(Mesh),
    /// No opening takes anything from the body.
    Untouched,
    /// The body has more openings than are compared ([`MAX_BODY_OPENINGS`]), or
    /// cutting them takes more than its steps ([`MAX_BODY_STEPS`]).
    Stopped,
}

/// Cut `openings` out of `mesh`. Every piece a triangle is clipped into is
/// convex, so it is drawn as a fan; the mesh's vertices are no longer shared
/// between triangles.
pub(crate) fn subtract(mesh: &Mesh, openings: &Openings, steps: &Steps) -> Cut {
    let Openings::Kept(openings) = openings else {
        return Cut::Stopped;
    };
    steps.body.set(MAX_BODY_STEPS);
    match cut(mesh, openings, steps) {
        Some(Some(mesh)) => Cut::Body(mesh),
        Some(None) => Cut::Untouched,
        None => Cut::Stopped,
    }
}

/// [`subtract`]: `None` where the steps run out, `Some(None)` where nothing is
/// taken.
fn cut(mesh: &Mesh, openings: &[OpeningPrism], steps: &Steps) -> Option<Option<Mesh>> {
    let (mesh_min, mesh_max) = bounds(&mesh.vertices);
    let reaching: Vec<&OpeningPrism> = openings
        .iter()
        .filter(|o| {
            o.cells
                .iter()
                .any(|cell| overlaps(cell, (mesh_min, mesh_max)))
        })
        .collect();
    if reaching.is_empty() {
        return Some(None);
    }
    let cells: usize = reaching.iter().map(|o| o.cells.len()).sum();
    let mut out = Mesh::default();
    let mut removed = 0.0;
    for &[a, b, c] in &mesh.triangles {
        let (Some(&a), Some(&b), Some(&c)) = (
            mesh.vertices.get(a as usize),
            mesh.vertices.get(b as usize),
            mesh.vertices.get(c as usize),
        ) else {
            continue;
        };
        let triangle = vec![a, b, c];
        steps.take(cells)?;
        let reached = reaching
            .iter()
            .flat_map(|o| &o.cells)
            .any(|cell| overlaps(cell, bounds(&triangle)));
        if !reached {
            push_polygon(&mut out, &triangle);
            continue;
        }
        let before = area(&triangle);
        let pieces = outside_cells(triangle, reaching.iter().flat_map(|o| &o.cells), steps)?;
        let after: f64 = pieces.iter().map(|p| area(p)).sum();
        removed += before - after;
        for piece in &pieces {
            push_polygon(&mut out, piece);
        }
    }
    // An opening that removes nothing (a hole the body's own profile
    // already has) leaves the body as it was drawn.
    if removed <= REMOVED_SQUARE_FEET {
        return Some(None);
    }
    // The openings' faces inside the body, facing into the void, less what
    // lies inside another opening.
    let planes = mesh_planes(mesh, steps)?;
    for (i, opening) in reaching.iter().enumerate() {
        for mut face in opening.faces() {
            face.reverse();
            let others = reaching
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != i)
                .flat_map(|(_, o)| &o.cells);
            for part in outside_cells(face, others, steps)? {
                for piece in inside_mesh(part, mesh, &planes, steps)? {
                    push_polygon(&mut out, &piece);
                }
            }
        }
    }
    // An opening the body's own profile already holds takes the sides of
    // that hole away and puts its own back in their place: the same body.
    let unchanged = (signed_volume(&out) - signed_volume(mesh)).abs()
        <= REMOVED_SQUARE_FEET * surface(mesh).max(1.0)
        && (surface(&out) - surface(mesh)).abs() <= REMOVED_SQUARE_FEET * surface(mesh).max(1.0);
    Some((!unchanged).then_some(out))
}

fn triangles_of(mesh: &Mesh) -> impl Iterator<Item = [[f64; 3]; 3]> + '_ {
    mesh.triangles.iter().filter_map(|&[a, b, c]| {
        Some([
            *mesh.vertices.get(a as usize)?,
            *mesh.vertices.get(b as usize)?,
            *mesh.vertices.get(c as usize)?,
        ])
    })
}

fn signed_volume(mesh: &Mesh) -> f64 {
    triangles_of(mesh)
        .map(|[a, b, c]| dot(a, cross(b, c)) / 6.0)
        .sum()
}

fn surface(mesh: &Mesh) -> f64 {
    triangles_of(mesh).map(|t| area(&t)).sum()
}

/// The openings of one body.
#[derive(Debug)]
pub(crate) enum Openings {
    Kept(Vec<OpeningPrism>),
    /// More than [`MAX_BODY_OPENINGS`].
    TooMany,
}

/// The openings that void each building element, by the element's index in
/// `model.entities`, in that element's own frame: every opening the STEP
/// writer writes, where it writes it. A host whose openings coincide keeps
/// one of each.
pub(crate) fn openings_by_host(model: &IfcModel) -> BTreeMap<usize, Openings> {
    gather(model).0
}

/// [`openings_by_host`], and the hosts of an opening whose outline makes no prism.
fn gather(model: &IfcModel) -> (BTreeMap<usize, Openings>, BTreeSet<usize>) {
    let mut by_host: BTreeMap<usize, Openings> = BTreeMap::new();
    let mut unread = BTreeSet::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let Some((host, prism)) = opening_of(model, index, entity) else {
            continue;
        };
        let Some(prism) = prism else {
            unread.insert(host);
            continue;
        };
        let openings = by_host
            .entry(host)
            .or_insert_with(|| Openings::Kept(Vec::new()));
        let Openings::Kept(list) = openings else {
            continue;
        };
        if list.iter().any(|known| known.same_as(&prism)) {
            continue;
        }
        if list.len() == MAX_BODY_OPENINGS {
            *openings = Openings::TooMany;
            continue;
        }
        list.push(prism);
    }
    (by_host, unread)
}

/// The element that `entity`, the one at `index`, is an opening in or fills one of, and that
/// opening in the element's frame, or none where its outline makes no prism. `None` for an
/// entity with no opening.
fn opening_of(
    model: &IfcModel,
    index: usize,
    entity: &IfcEntity,
) -> Option<(usize, Option<OpeningPrism>)> {
    let placement_of = |index: usize| match model.entities.get(index) {
        Some(IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            ..
        }) => Some(Placement::new(*location_feet, *rotation_radians)),
        _ => None,
    };
    match entity {
        IfcEntity::BuildingElement {
            ifc_type,
            host_element_index: Some(host),
            extrusion,
            ..
        } => {
            let prism = extrusion.as_ref().and_then(|extrusion| {
                let cut = model.opening_cuts.get(&index);
                let prism = if ifc_type == "IFCOPENINGELEMENT" {
                    standing_opening(extrusion, cut)
                } else {
                    filled_opening(extrusion, cut)
                };
                // From the element's frame to the host's.
                let (own, host_placement) = (placement_of(index)?, placement_of(*host)?);
                prism?.mapped(|p| to_local(&host_placement, own.apply(p)))
            });
            Some((*host, prism))
        }
        IfcEntity::VoidOpening {
            host,
            outline_feet,
            depth_feet,
            ..
        }
        | IfcEntity::HostedCutOpening {
            host,
            outline_feet,
            depth_feet,
            ..
        } => {
            let prism = OpeningPrism::new(
                outline_feet,
                &OutlineFrame {
                    origin: [0.0; 3],
                    u: [1.0, 0.0, 0.0],
                    v: [0.0, 1.0, 0.0],
                },
                [0.0, 0.0, *depth_feet],
            );
            Some((*host, prism))
        }
        IfcEntity::WallProfileOpening {
            host,
            outline_feet,
            axis_turn_radians,
            plane_offset_feet,
            thickness_feet,
            ..
        }
        | IfcEntity::WallCutOpening {
            host,
            outline_feet,
            axis_turn_radians,
            plane_offset_feet,
            thickness_feet,
            ..
        } => {
            // One with no outline is left out of the file.
            if outline_feet.is_empty() {
                return None;
            }
            let prism = wall_plane_opening(
                outline_feet,
                *axis_turn_radians,
                *plane_offset_feet,
                *thickness_feet,
            );
            Some((*host, prism))
        }
        _ => None,
    }
}

/// Every opening of a model, to see what a body has left of it.
#[derive(Debug)]
pub(crate) struct OpeningCutter {
    by_host: BTreeMap<usize, Openings>,
    /// The hosts of an opening that can't be read.
    unread: BTreeSet<usize>,
    steps: Steps,
}

impl OpeningCutter {
    pub(crate) fn new(model: &IfcModel) -> Self {
        let (by_host, unread) = gather(model);
        let steps = Steps::new(by_host.len());
        Self {
            by_host,
            unread,
            steps,
        }
    }

    /// Whether an opening is written in the element at `index`.
    pub(crate) fn opens(&self, index: usize) -> bool {
        self.by_host.contains_key(&index) || self.unread.contains(&index)
    }

    /// `mesh`, a body of the element at `index` in that element's own frame, less every
    /// opening written in it: none where one of them can't be read, or cutting them takes
    /// more than its steps.
    pub(crate) fn cut(&self, index: usize, mesh: Mesh) -> Option<Mesh> {
        if self.unread.contains(&index) {
            return None;
        }
        let Some(openings) = self.by_host.get(&index) else {
            return Some(mesh);
        };
        match subtract(&mesh, openings, &self.steps) {
            Cut::Body(cut) => Some(cut),
            Cut::Untouched => Some(mesh),
            Cut::Stopped => None,
        }
    }
}

/// A point in model feet in `placement`'s frame.
fn to_local(placement: &Placement, p: [f64; 3]) -> [f64; 3] {
    let d = sub(p, placement.origin);
    [
        placement.cos * d[0] + placement.sin * d[1],
        -placement.sin * d[0] + placement.cos * d[1],
        d[2],
    ]
}

/// The heights an opening of `cut` takes, else `0..height`.
fn z_span(cut: Option<&OpeningCut>, height: f64) -> (f64, f64) {
    match cut.and_then(|cut| cut.z_range_feet) {
        Some([z, h]) => (z, h),
        None => (0.0, height),
    }
}

fn rectangle_at(cx: f64, cy: f64, x: f64, y: f64) -> Vec<Point2> {
    let (hx, hy) = (x / 2.0, y / 2.0);
    vec![
        (cx - hx, cy - hy),
        (cx + hx, cy - hy),
        (cx + hx, cy + hy),
        (cx - hx, cy + hy),
    ]
}

fn plan_frame(z: f64) -> OutlineFrame {
    OutlineFrame {
        origin: [0.0, 0.0, z],
        u: [1.0, 0.0, 0.0],
        v: [0.0, 1.0, 0.0],
    }
}

/// The opening a door or window fills, in its own frame: its cut where one
/// is known, else its body's rectangle, up its body's height.
fn filled_opening(extrusion: &Extrusion, cut: Option<&OpeningCut>) -> Option<OpeningPrism> {
    let x = cut.map_or(extrusion.width_feet, |c| c.x_dim_feet);
    let y = cut.map_or(extrusion.depth_feet, |c| c.y_dim_feet);
    let [cx, cy] = cut.map_or([0.0, 0.0], |c| c.centre_feet);
    let (z, height) = z_span(cut, extrusion.height_feet);
    OpeningPrism::new(
        &rectangle_at(cx, cy, x, y),
        &plan_frame(z),
        [0.0, 0.0, height],
    )
}

/// An opening element of its own (RE-84), in its own frame: its cut's
/// rectangle where one is known, else its body's profile.
fn standing_opening(extrusion: &Extrusion, cut: Option<&OpeningCut>) -> Option<OpeningPrism> {
    let (z, height) = z_span(cut, extrusion.height_feet);
    let outline = match cut {
        Some(cut) => rectangle_at(
            cut.centre_feet[0],
            cut.centre_feet[1],
            cut.x_dim_feet,
            cut.y_dim_feet,
        ),
        None => match &extrusion.profile_override {
            None => rectangle_at(0.0, 0.0, extrusion.width_feet, extrusion.depth_feet),
            Some(ProfileDef::ArbitraryClosed { points }) => points.clone(),
            Some(profile) => super::body_geometry::profile_rings(profile)?.0,
        },
    };
    OpeningPrism::new(&outline, &plan_frame(z), [0.0, 0.0, height])
}

/// An opening drawn in a wall's vertical plane (a profile's or a cut's): the
/// outline runs along the axis turned `turn` from the wall's X and up, and is
/// swept `thickness` through the wall from the plane's far face, the plane
/// lying `offset` to the axis's left.
fn wall_plane_opening(
    outline: &[Point2],
    turn: f64,
    offset: f64,
    thickness: f64,
) -> Option<OpeningPrism> {
    if outline.len() < 3 {
        return None;
    }
    let (sin, cos) = turn.sin_cos();
    let start = offset + thickness / 2.0;
    let frame = OutlineFrame {
        origin: [-sin * start, cos * start, 0.0],
        u: [cos, sin, 0.0],
        v: [0.0, 0.0, 1.0],
    };
    OpeningPrism::new(outline, &frame, [sin * thickness, -cos * thickness, 0.0])
}
