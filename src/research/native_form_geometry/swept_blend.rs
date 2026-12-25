//! A family's swept blends from their own records (#156).
//!
//! A `SweptBlendElem` names its path as a sweep does (a sketch,
//! `m_pathSketchId`, or a `Path3d` element, `m_path3dId`) and holds two
//! entries in `m_profileData`, one profile at each end of the path: a sketch
//! stored where it stands, or a profile family's type placed on its
//! `ProfileRefPlane` (RE-626). Its `VtxConnections` (`m_vtxPairSet`) pairs
//! the two profiles' vertices where the user set them.
//!
//! [`SweptBlend::solid`] reads a path of one line or one arc and two
//! profiles of one loop each whose curves correspond one to one: the section
//! a fraction `s` along the path is the first profile's points moved a
//! fraction `s` of the way to the corresponding points of the second, each
//! curve to its partner at the same fraction of its length, carried along
//! the path as a sweep's profile is. Which curve corresponds to which is
//! [`SweptBlendSolid::rotation`], the turn of the second profile's loop
//! against the first's: [`SweptBlend::solid`] takes the turn whose
//! corresponding curves start nearest each other (RE-627). The vertex
//! pairs a `VtxConnections` holds are not read; none of the swept blends
//! measured holds one.
use super::sweep::{across, add3, dot2, scale3, stored_visible, sub2, unit3};
use super::*;

/// How far a profile's plane may lie from a path end and still be at it,
/// feet.
const END_TOLERANCE: f64 = 1e-4;
/// Points of each curve in a section's outline.
const OUTLINE_STEPS: usize = 64;

/// A `SweptBlendElem`: its path and its two profiles.
#[derive(Clone, Debug)]
pub struct SweptBlend {
    pub id: u64,
    /// Whether it is a void.
    pub cutting: bool,
    /// The path sketch, or the `Path3d` element.
    pub path_id: u64,
    /// Whether the path is a `Path3d` element and not a sketch.
    pub path_3d: bool,
    /// Each profile's sketch or profile family's type, and whether it is a
    /// type.
    pub profile_ids: [(u64, bool); 2],
    /// The path's curves, in the family's coordinates.
    pub path: Vec<Curve3>,
    /// The two profiles' curves, in the family's coordinates, in the order
    /// `m_profileData` lists them.
    pub profiles: [Vec<Curve3>; 2],
    /// How many vertex pairs `VtxConnections` holds.
    pub vertex_pairs: usize,
    /// Its stored `Visible`, where it holds one: 0 hides the form.
    pub visible: Option<i64>,
}

impl FormDocument {
    /// The saved swept blend records, without asserting that they are
    /// supported.
    pub fn swept_blend_ids(&self) -> Vec<u64> {
        self.graphs
            .iter()
            .filter(|(_, g)| {
                g.objects
                    .first()
                    .is_some_and(|o| o.class_name == "SweptBlendElem")
            })
            .map(|(id, _)| *id)
            .collect()
    }

    /// The swept blend `id` with its path's and two profiles' curves. Errs,
    /// naming why, for a profile with a non-zero angle or offset or flipped,
    /// for other than two profiles, and for a record or field it needs that
    /// is absent.
    pub fn swept_blend(&self, id: u64) -> Result<SweptBlend, String> {
        let graph = self.graphs.get(&id).ok_or("no swept blend record")?;
        if self.repeated.contains(&id) {
            return Err("repeated swept blend record".into());
        }
        let root = graph.objects.first().ok_or("empty graph")?;
        if root.class_name != "SweptBlendElem" {
            return Err(format!("{} is not a swept blend", root.class_name));
        }
        let cutting = root
            .fields
            .get("m_cutting")
            .and_then(Fv::as_bool)
            .ok_or("no m_cutting")?;
        let data = root
            .fields
            .get("m_profileData")
            .and_then(Fv::as_array)
            .ok_or("no m_profileData")?;
        let [first, second] = data else {
            return Err(format!("{} profiles", data.len()));
        };
        let vertex_pairs = graph
            .objects
            .iter()
            .find(|object| object.class_name == "VtxConnections")
            .and_then(|object| object.fields.get("m_vtxPairSet"))
            .and_then(Fv::as_array)
            .map_or(0, <[Fv]>::len);
        let (path_id, path_3d, path) = self.path_of(root)?;
        let (id_a, family_a, curves_a) = self.profile_of(first)?;
        let (id_b, family_b, curves_b) = self.profile_of(second)?;
        Ok(SweptBlend {
            id,
            cutting,
            path_id,
            path_3d,
            profile_ids: [(id_a, family_a), (id_b, family_b)],
            path,
            profiles: [curves_a, curves_b],
            vertex_pairs,
            visible: stored_visible(graph),
        })
    }
}

/// The path of a swept blend, in the coordinates its sections are read in.
#[derive(Clone, Debug)]
enum Run {
    /// Along `axis` from `origin`, `length` feet; a point's offset across
    /// is along `across` and its height along `up`.
    Line {
        origin: V3,
        across: V3,
        up: V3,
        axis: V3,
        length: f64,
    },
    /// About `center`, in the plane of `x` and `y` (normal `up`), radius
    /// `radius`, from angle `start` turning `span` radians (signed).
    Arc {
        center: V3,
        x: V3,
        y: V3,
        up: V3,
        radius: f64,
        start: f64,
        span: f64,
    },
}

impl Run {
    /// +1 where the arc turns counter-clockwise about `up`.
    fn direction(&self) -> f64 {
        match self {
            Run::Line { .. } => 1.0,
            Run::Arc { span, .. } => span.signum(),
        }
    }

    /// The section's frame a fraction `s` along: origin on the path, axes
    /// across, up and along.
    fn frame(&self, s: f64) -> Frame {
        match self {
            Run::Line {
                origin,
                across,
                up,
                axis,
                length,
            } => Frame {
                origin: add3(*origin, scale3(*axis, s * length)),
                axes: [*across, *up, *axis],
            },
            Run::Arc {
                center,
                x,
                y,
                up,
                radius,
                start,
                span,
            } => {
                let t = start + s * span;
                let radial = add3(scale3(*x, t.cos()), scale3(*y, t.sin()));
                let d = span.signum();
                let along = scale3(add3(scale3(*x, -t.sin()), scale3(*y, t.cos())), d);
                Frame {
                    origin: add3(*center, scale3(radial, *radius)),
                    axes: [cross3(*up, along), *up, along],
                }
            }
        }
    }

    /// Where `p` stands: its fraction along, its offset across and height,
    /// and the length along the path at its offset per unit fraction.
    fn locate(&self, p: V3) -> (f64, f64, f64, f64) {
        match self {
            Run::Line {
                origin,
                across,
                up,
                axis,
                length,
            } => {
                let rel = sub3(p, *origin);
                (
                    dot3(rel, *axis) / length,
                    dot3(rel, *across),
                    dot3(rel, *up),
                    *length,
                )
            }
            Run::Arc {
                center,
                x,
                y,
                up,
                radius,
                start,
                span,
            } => {
                let rel = sub3(p, *center);
                let (u, v) = (dot3(rel, *x), dot3(rel, *y));
                let rho = u.hypot(v);
                let angle = v.atan2(u);
                // The turn from the start, in the arc's sense, nearest its span.
                let d = span.signum();
                let mut turn = d * (angle - start);
                turn = (turn - 0.5 * span.abs() + PI).rem_euclid(TAU) - PI + 0.5 * span.abs();
                (
                    turn / span.abs(),
                    d * (radius - rho),
                    dot3(rel, *up),
                    rho * span.abs(),
                )
            }
        }
    }

    /// The radius about the arc's axis at offset `b`; none for a line.
    fn radius_at(&self, b: f64) -> Option<f64> {
        match self {
            Run::Line { .. } => None,
            Run::Arc { radius, .. } => Some(radius - self.direction() * b),
        }
    }
}

/// A swept blend's solid: the two end sections' corresponding curves and
/// the path they are carried along.
#[derive(Clone, Debug)]
pub struct SweptBlendSolid {
    run: Run,
    /// The first and second profiles' outline curves, in (offset across,
    /// height) coordinates, counter-clockwise, corresponding by index.
    pub sections: [Vec<Curve>; 2],
    /// How many places the second profile's curves are turned against the
    /// first's to correspond.
    pub rotation: usize,
    /// The outlines of the two ends.
    caps: [Vec<V2>; 2],
}

/// `curves` as one closed counter-clockwise loop, without the closing line
/// a gap within the join tolerance adds.
fn one_loop(curves: &[Curve]) -> Result<Vec<Curve>, String> {
    let loops = assemble_loops(curves)?;
    let [l] = loops.as_slice() else {
        return Err("profile of several loops".into());
    };
    let l = if l.signed_area() < 0.0 {
        l.reversed()
    } else {
        l.clone()
    };
    Ok(l.curves
        .into_iter()
        .filter(|c| {
            dist2(c.start_point(), c.end_point()) > JOIN_TOLERANCE
                || !matches!(c, Curve::Line { .. })
        })
        .collect())
}

impl SweptBlend {
    /// The path, and the profiles at its start and its end as one
    /// counter-clockwise loop each in (offset across, height). Errs where
    /// the path is not one line or one arc, where a profile is not across
    /// the path at an end of it, and where a profile is not one loop.
    fn ends(&self) -> Result<(Run, [Vec<Curve>; 2]), String> {
        let [path] = self.path.as_slice() else {
            return Err("path of several curves".into());
        };
        let run = match path {
            Curve3::Line { from, to } => {
                let length = norm3(sub3(*to, *from));
                let axis = unit3(sub3(*to, *from)).ok_or("path line of no length")?;
                let across = across(axis).ok_or("no axis across the path")?;
                Run::Line {
                    origin: *from,
                    across,
                    up: cross3(axis, across),
                    axis,
                    length,
                }
            }
            Curve3::Arc {
                center,
                x_axis,
                y_axis,
                radius,
                start,
                end,
            } => {
                let up = cross3(*x_axis, *y_axis);
                Run::Arc {
                    center: *center,
                    x: *x_axis,
                    y: *y_axis,
                    up: unit3(up).ok_or("arc axes")?,
                    radius: *radius,
                    start: *start,
                    span: end - start,
                }
            }
            Curve3::Ellipse { .. } => return Err("ellipse path".into()),
        };
        // Each profile at the end of the path its plane stands at.
        let mut at: [Option<Vec<Curve>>; 2] = [None, None];
        for curves in &self.profiles {
            let anchor = match curves.first().ok_or("empty profile")? {
                Curve3::Line { from, .. } => *from,
                Curve3::Arc { center, .. } | Curve3::Ellipse { center, .. } => *center,
            };
            let (s, _, _, along) = run.locate(anchor);
            let end = if (s * along).abs() <= END_TOLERANCE {
                0
            } else if ((s - 1.0) * along).abs() <= END_TOLERANCE {
                1
            } else {
                return Err("profile not at an end of the path".into());
            };
            let frame = run.frame(end as f64);
            let planar = curves
                .iter()
                .map(|c| c.to_plane(&frame))
                .collect::<Result<Vec<Curve>, String>>()
                .map_err(|_| "profile not across the path".to_string())?;
            if at[end].replace(one_loop(&planar)?).is_some() {
                return Err("both profiles at one end".into());
            }
        }
        let [Some(first), Some(second)] = at else {
            return Err("a path end without a profile".into());
        };
        Ok((run, [first, second]))
    }

    /// The solid with the second profile's curves turned `rotation` places
    /// against the first's. Errs as [`Self::solid`] does, and where the
    /// profiles' curves do not correspond one to one, line to line and arc
    /// to arc, at that turn.
    pub fn solid_turned(&self, rotation: usize) -> Result<SweptBlendSolid, String> {
        let (run, sections) = self.paired_ends()?;
        Self::turned(run, &sections, rotation)
    }

    fn turned(
        run: Run,
        [first, second]: &[Vec<Curve>; 2],
        rotation: usize,
    ) -> Result<SweptBlendSolid, String> {
        let n = first.len();
        let first = first.clone();
        let second: Vec<Curve> = (0..n).map(|i| second[(i + rotation) % n].clone()).collect();
        for (a, b) in first.iter().zip(&second) {
            if std::mem::discriminant(a) != std::mem::discriminant(b) {
                return Err("profiles' curves do not correspond".into());
            }
            if matches!(a, Curve::Ellipse { .. }) {
                return Err("ellipse in a profile".into());
            }
        }
        let mut solid = SweptBlendSolid {
            run,
            sections: [first, second],
            rotation,
            caps: [Vec::new(), Vec::new()],
        };
        solid.caps = [solid.outline(0.0), solid.outline(1.0)];
        if let Run::Arc { .. } = solid.run {
            for s in [0.0, 0.5, 1.0] {
                for p in solid.outline(s) {
                    if solid.run.radius_at(p[0]).is_none_or(|r| r <= 0.0) {
                        return Err("profile reaches past the arc's centre".into());
                    }
                }
            }
        }
        Ok(solid)
    }

    /// The solid with the curves corresponding where each curve's start in
    /// the second profile lies nearest, summed over the loop, to its
    /// partner's in the first, among the turns that pair line with line and
    /// arc with arc.
    pub fn solid(&self) -> Result<SweptBlendSolid, String> {
        let (run, sections) = self.paired_ends()?;
        let mut best: Option<(f64, SweptBlendSolid)> = None;
        for k in 0..sections[0].len() {
            let Ok(solid) = Self::turned(run.clone(), &sections, k) else {
                continue;
            };
            let spread: f64 = solid.sections[0]
                .iter()
                .zip(&solid.sections[1])
                .map(|(a, b)| dist2(a.start_point(), b.start_point()).powi(2))
                .sum();
            if best.as_ref().is_none_or(|(d, _)| spread < *d - 1e-12) {
                best = Some((spread, solid));
            }
        }
        best.map(|(_, solid)| solid)
            .ok_or_else(|| "profiles' curves do not correspond".to_string())
    }

    /// How many curves each profile's loop has: the turns
    /// [`Self::solid_turned`] can try.
    pub fn curve_count(&self) -> Result<usize, String> {
        Ok(self.paired_ends()?.1[0].len())
    }

    /// [`Self::ends`], where the two loops have as many curves. Errs, too, where they have
    /// more than [`MAX_COMPARED_CURVES`], since [`Self::solid`] tries every turn.
    fn paired_ends(&self) -> Result<(Run, [Vec<Curve>; 2]), String> {
        let (run, [first, second]) = self.ends()?;
        if first.len() != second.len() {
            return Err("profiles of different curve counts".into());
        }
        if first.len() > MAX_COMPARED_CURVES {
            return Err("too many profile curves".into());
        }
        Ok((run, [first, second]))
    }
}

impl SweptBlendSolid {
    /// The section's outline a fraction `s` along, `OUTLINE_STEPS` points
    /// per curve, in (offset across, height).
    fn outline(&self, s: f64) -> Vec<V2> {
        let mut out = Vec::new();
        for (a, b) in self.sections[0].iter().zip(&self.sections[1]) {
            for k in 0..OUTLINE_STEPS {
                let t = k as f64 / OUTLINE_STEPS as f64;
                let (p, q) = (a.point_at(t), b.point_at(t));
                out.push([p[0] + s * (q[0] - p[0]), p[1] + s * (q[1] - p[1])]);
            }
        }
        out
    }

    /// The section's area and its first moment about the height axis.
    fn area_moment(&self, s: f64) -> (f64, f64) {
        let points = self.outline(s);
        let mut area = 0.0;
        let mut moment = 0.0;
        for (i, p) in points.iter().enumerate() {
            let q = points[(i + 1) % points.len()];
            let c = p[0] * q[1] - q[0] * p[1];
            area += c / 2.0;
            moment += c * (p[0] + q[0]) / 6.0;
        }
        (area, moment)
    }

    /// Cubic feet: the sections' areas along a line, their rings' lengths
    /// about an arc's axis. The section's outline points move straight with
    /// `s`, so its area is quadratic and its moment cubic in `s`, and
    /// Simpson's rule is exact for the outline.
    pub fn volume(&self) -> f64 {
        let along = |s: f64| {
            let (area, moment) = self.area_moment(s);
            match &self.run {
                Run::Line { length, .. } => area * length,
                Run::Arc { radius, span, .. } => {
                    span.abs() * (radius * area - self.run.direction() * moment)
                }
            }
        };
        (along(0.0) + 4.0 * along(0.5) + along(1.0)) / 6.0
    }

    /// The world point at offset `b` and height `a` of the section a
    /// fraction `s` along.
    fn world(&self, s: f64, w: V2) -> V3 {
        let frame = self.run.frame(s);
        let [x, y, _] = frame.axes;
        add3(frame.origin, add3(scale3(x, w[0]), scale3(y, w[1])))
    }

    /// The distance from `p` to the solid's surface, measured in the plane
    /// of the section through `p`: 0 exactly where `p` is on the surface.
    pub fn surface_distance(&self, p: V3) -> f64 {
        let (s, b, a, scale) = self.run.locate(p);
        let excess = if s < 0.0 {
            -s * scale
        } else if s > 1.0 {
            (s - 1.0) * scale
        } else {
            0.0
        };
        let at = s.clamp(0.0, 1.0);
        let outline = self.outline(at);
        let mut edge = f64::INFINITY;
        for (i, u) in outline.iter().enumerate() {
            let v = outline[(i + 1) % outline.len()];
            edge = edge.min(segment_distance2([b, a], *u, v));
        }
        let mut d = edge.hypot(excess);
        // An end cap: a point inside the end section, its distance to it.
        for (outline, along) in self.caps.iter().zip([s * scale, (s - 1.0) * scale]) {
            let mut within = false;
            let mut rim = f64::INFINITY;
            for (i, u) in outline.iter().enumerate() {
                let v = outline[(i + 1) % outline.len()];
                rim = rim.min(segment_distance2([b, a], *u, v));
                if (u[1] > a) != (v[1] > a) && b < (v[0] - u[0]) * (a - u[1]) / (v[1] - u[1]) + u[0]
                {
                    within = !within;
                }
            }
            let off = if within { 0.0 } else { rim };
            d = d.min(along.abs().hypot(off));
        }
        d
    }

    /// Points on the surface: along each section's outline at stations
    /// along the path, and on a grid over each end.
    pub fn surface_samples(&self) -> Vec<V3> {
        let mut out = Vec::new();
        for k in 0..=8 {
            let s = k as f64 / 8.0;
            for (i, w) in self.outline(s).into_iter().enumerate() {
                if i % 4 == 0 {
                    out.push(self.world(s, w));
                }
            }
        }
        for end in [0.0, 1.0] {
            let outline = self.outline(end);
            let (lo, hi) = outline.iter().fold(
                ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]),
                |(lo, hi), p| {
                    (
                        [lo[0].min(p[0]), lo[1].min(p[1])],
                        [hi[0].max(p[0]), hi[1].max(p[1])],
                    )
                },
            );
            let n = 12;
            for i in 0..=n {
                for j in 0..=n {
                    let w = [
                        lo[0] + (hi[0] - lo[0]) * i as f64 / n as f64,
                        lo[1] + (hi[1] - lo[1]) * j as f64 / n as f64,
                    ];
                    if contains(&outline, w) {
                        out.push(self.world(end, w));
                    }
                }
            }
        }
        out
    }

    /// The least and greatest corner, from the outlines at 64 stations.
    pub fn bounding_box(&self) -> (V3, V3) {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        let stations = match self.run {
            Run::Line { .. } => 1,
            Run::Arc { .. } => 64,
        };
        for k in 0..=stations {
            let s = k as f64 / stations as f64;
            for w in self.outline(s) {
                let q = self.world(s, w);
                for axis in 0..3 {
                    low[axis] = low[axis].min(q[axis]);
                    high[axis] = high[axis].max(q[axis]);
                }
            }
        }
        (low, high)
    }

    /// The most volume a mesh whose arcs are chords 0.001 ft deep can lack
    /// of the solid's: the profiles' arcs carried along the path, and the
    /// path's arc turned at the sections' nearest radius.
    fn volume_slack(&self) -> f64 {
        let arcs = |curves: &[Curve]| -> f64 {
            curves
                .iter()
                .filter(|c| matches!(c, Curve::Arc { .. }))
                .map(|c| {
                    let (a, b) = (c.point_at(0.0), c.point_at(1.0));
                    let mid = c.point_at(0.5);
                    dist2(a, mid) + dist2(mid, b)
                })
                .sum()
        };
        let perimeter = arcs(&self.sections[0]).max(arcs(&self.sections[1]));
        let volume = self.volume().abs();
        match &self.run {
            Run::Line { length, .. } => 2.0 / 3.0 * SAGITTA * perimeter * length,
            Run::Arc { radius, span, .. } => {
                let nearest = [0.0, 1.0]
                    .iter()
                    .flat_map(|s| self.outline(*s))
                    .filter_map(|w| self.run.radius_at(w[0]))
                    .fold(f64::INFINITY, f64::min)
                    .max(1e-9);
                2.0 / 3.0 * SAGITTA * perimeter * radius * span.abs()
                    + volume * 4.0 * SAGITTA / (3.0 * nearest)
            }
        }
    }
}

/// The distance from `p` to the segment `a`–`b`.
fn segment_distance2(p: V2, a: V2, b: V2) -> f64 {
    let ab = sub2(b, a);
    let len2 = dot2(ab, ab);
    let t = if len2 > 0.0 {
        (dot2(sub2(p, a), ab) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    dist2(p, [a[0] + t * ab[0], a[1] + t * ab[1]])
}

/// Compares a swept blend's solid, in the mesh's coordinates, with a
/// triangle mesh, as [`mesh_agreement`] compares extrusions. `None` where
/// the mesh is empty, indexes outside its vertices or is larger than the
/// reader bounds.
pub fn swept_blend_mesh_agreement(
    solid: &SweptBlendSolid,
    vertices: &[V3],
    triangles: &[[u32; 3]],
) -> Option<MeshAgreement> {
    if vertices.is_empty() || triangles.is_empty() || triangles.len() > MAX_MESH_TRIANGLES {
        return None;
    }
    let corners: Vec<[V3; 3]> = triangles
        .iter()
        .map(|t| {
            let at = |i: u32| vertices.get(usize::try_from(i).ok()?).copied();
            Some([at(t[0])?, at(t[1])?, at(t[2])?])
        })
        .collect::<Option<Vec<_>>>()?;
    let mesh_volume = corners
        .iter()
        .map(|[a, b, c]| dot3(*a, cross3(*b, *c)) / 6.0)
        .sum::<f64>()
        .abs();
    // Each vertex is held to the outline through it and the two ends'.
    let per_vertex = 3 * solid.sections[0].len();
    if vertices.len().saturating_mul(per_vertex) > MESH_PAIR_BUDGET {
        return None;
    }
    let vertex_max = vertices
        .iter()
        .map(|v| solid.surface_distance(*v))
        .fold(0.0, f64::max);
    let samples = solid.surface_samples();
    let budget = (MESH_PAIR_BUDGET / corners.len()).clamp(50, 4000);
    let stride = (samples.len() / budget).max(1);
    let surface_max = samples
        .iter()
        .step_by(stride)
        .map(|p| {
            corners
                .iter()
                .map(|[a, b, c]| triangle_distance(*p, *a, *b, *c))
                .fold(f64::INFINITY, f64::min)
        })
        .fold(0.0, f64::max);
    let volume = solid.volume().abs();
    Some(MeshAgreement {
        volume_deficit: volume - mesh_volume,
        mesh_volume,
        volume_slack: solid.volume_slack(),
        vertex_max,
        surface_max,
    })
}
