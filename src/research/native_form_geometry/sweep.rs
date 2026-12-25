//! A family's sweeps from their own records (#156).
//!
//! A `SweepElem` names its path sketch (`m_pathSketchId`) or a `Path3d`
//! element (`m_path3dId`, whose `m_curveLoops` hold the path's curves), and
//! in `m_profileData` its profile sketch (`m_profileSketchId`) or a profile
//! family's type (`m_profileFamSymId`), with an angle, two offsets and a
//! flip. The sketches' curves are `CurveElem` records in the family's
//! coordinates, as an extrusion's are. A sketched profile is stored where it
//! stands: in a plane across the path, not necessarily on it. A profile
//! family's type holds its curves in the profile's own coordinates
//! (`m_arrProfileLoops`), and the sweep's `ProfileRefPlane`
//! (`m_profileRefPlaneId`) places them: the profile's origin at its
//! `m_attachmentPoint` on the path, its x and y along the plane's.
//!
//! [`Sweep::solid`] sweeps the profile along a path that lies in one plane
//! and is one chain of lines and arcs, open or closed. The profile keeps its
//! offset from the path and its height above the path's plane. Where two
//! curves meet at an angle the solid is mitred on the plane that halves it,
//! an arc's solid running on about its centre to that plane. An ellipse in
//! the path, a non-zero angle, offset (but a profile family's y offset,
//! RE-627) or flip, a segmented path and a path that is not planar are
//! refused.
use super::*;

/// The largest angle at which two path curves count as tangent, radians.
const TANGENT: f64 = 1e-6;
/// How far outside a piece's end planes or span a point may lie and still
/// be taken as on that piece, feet.
const PIECE_SLACK: f64 = 1e-6;
const MAX_PATH_CURVES: usize = 256;

/// A `SweepElem` with a sketched or family profile and a sketched or 3D
/// path.
#[derive(Clone, Debug)]
pub struct Sweep {
    pub id: u64,
    /// Whether it is a void.
    pub cutting: bool,
    /// The path sketch, or the `Path3d` element.
    pub path_id: u64,
    /// Whether the path is a `Path3d` element and not a sketch.
    pub path_3d: bool,
    /// The profile sketch, or the profile family's type.
    pub profile_id: u64,
    /// Whether the profile is a profile family's type and not a sketch.
    pub profile_family: bool,
    /// The path's curves, in the family's coordinates.
    pub path: Vec<Curve3>,
    /// The profile's curves, in the family's coordinates: a sketch's as
    /// stored, a profile family's placed on its profile plane.
    pub profile: Vec<Curve3>,
    /// Its stored `Visible` (`IS_VISIBLE_PARAM`), where it holds one: 0
    /// hides the form.
    pub visible: Option<i64>,
    /// Where the profile's plane is attached to the path: the
    /// `m_attachmentPoint` of its `ProfileRefPlane`, where it names one.
    pub attachment: Option<V3>,
}

pub(super) fn positive_id(value: Option<&Fv>) -> Option<u64> {
    value
        .and_then(identifier)
        .and_then(|n| u64::try_from(n).ok())
        .filter(|n| *n > 0)
}

pub(super) fn unit3(a: V3) -> Option<V3> {
    let n = norm3(a);
    (n > 1e-12).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

pub(super) fn scale3(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub(super) fn add3(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(super) fn dot2(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(super) fn sub2(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn unit2(a: V2) -> Option<V2> {
    let n = a[0].hypot(a[1]);
    (n > 1e-12).then(|| [a[0] / n, a[1] / n])
}

/// `a` turned a quarter turn counter-clockwise.
fn perp(a: V2) -> V2 {
    [-a[1], a[0]]
}

fn cross2(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// Any unit vector across `z`, from the world axis least along it.
pub(super) fn across(z: V3) -> Option<V3> {
    let seed = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        .into_iter()
        .min_by(|a, b| dot3(*a, z).abs().total_cmp(&dot3(*b, z).abs()))?;
    unit3(cross3(seed, z))
}

/// The normal of the plane a set of curves lies in: an arc's, or the cross
/// product of the first two lines that are not parallel. `None` where every
/// curve is a line along one direction.
fn plane_normal(curves: &[Curve3]) -> Option<V3> {
    for curve in curves {
        if let Curve3::Arc { x_axis, y_axis, .. } | Curve3::Ellipse { x_axis, y_axis, .. } = curve {
            return unit3(cross3(*x_axis, *y_axis));
        }
    }
    let directions: Vec<V3> = curves
        .iter()
        .filter_map(|c| match c {
            Curve3::Line { from, to } => unit3(sub3(*to, *from)),
            Curve3::Arc { .. } | Curve3::Ellipse { .. } => None,
        })
        .collect();
    for (i, a) in directions.iter().enumerate() {
        for b in &directions[i + 1..] {
            if let Some(n) = unit3(cross3(*a, *b)).filter(|_| norm3(cross3(*a, *b)) > 1e-6) {
                return Some(n);
            }
        }
    }
    None
}

/// The curves of the `CurveLoop`s that the root's `field` points to, each a
/// `GLine`, `GArc` or `GEllipse`.
fn loop_curves(graph: &ObjectGraph, field: &str, what: &str) -> Result<Vec<Curve3>, String> {
    let loops = graph.objects[0]
        .fields
        .get(field)
        .and_then(Fv::as_array)
        .ok_or_else(|| format!("{what} without {field}"))?;
    let mut curves = Vec::new();
    for pointer in loops {
        let target = native_saved_mesh::pointer(graph, 0, pointer)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("null {what} loop"))?;
        let members = graph
            .objects
            .get(target)
            .and_then(|object| object.fields.get("m_curves"))
            .and_then(Fv::as_array)
            .ok_or_else(|| format!("{what} loop has no curves"))?;
        for member in members {
            let at = native_saved_mesh::pointer(graph, target, member)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("null {what} curve"))?;
            curves.push(read_curve(
                graph
                    .objects
                    .get(at)
                    .ok_or_else(|| format!("{what} curve out of range"))?,
            )?);
        }
    }
    Ok(curves)
}

/// `curve`, which lies in the plane z = 0, with its point `(u, v, 0)` placed
/// at `frame.origin + u x + v y`. Errs where it leaves that plane.
fn place_flat(curve: &Curve3, frame: &Frame) -> Result<Curve3, String> {
    let point = |p: V3| -> Result<V3, String> {
        if p[2].abs() > 1e-9 {
            return Err("profile curve out of its plane".into());
        }
        Ok(add3(
            frame.origin,
            add3(scale3(frame.axes[0], p[0]), scale3(frame.axes[1], p[1])),
        ))
    };
    let vector = |v: V3| -> Result<V3, String> {
        if v[2].abs() > 1e-9 {
            return Err("profile curve out of its plane".into());
        }
        Ok(add3(
            scale3(frame.axes[0], v[0]),
            scale3(frame.axes[1], v[1]),
        ))
    };
    Ok(match curve {
        Curve3::Line { from, to } => Curve3::Line {
            from: point(*from)?,
            to: point(*to)?,
        },
        Curve3::Arc {
            center,
            x_axis,
            y_axis,
            radius,
            start,
            end,
        } => Curve3::Arc {
            center: point(*center)?,
            x_axis: vector(*x_axis)?,
            y_axis: vector(*y_axis)?,
            radius: *radius,
            start: *start,
            end: *end,
        },
        Curve3::Ellipse {
            center,
            x_axis,
            y_axis,
            x_len,
            y_len,
            start,
            end,
        } => Curve3::Ellipse {
            center: point(*center)?,
            x_axis: vector(*x_axis)?,
            y_axis: vector(*y_axis)?,
            x_len: *x_len,
            y_len: *y_len,
            start: *start,
            end: *end,
        },
    })
}

impl FormDocument {
    /// The saved sweep records, without asserting that they are supported.
    pub fn sweep_ids(&self) -> Vec<u64> {
        self.graphs
            .iter()
            .filter(|(_, g)| {
                g.objects
                    .first()
                    .is_some_and(|o| o.class_name == "SweepElem")
            })
            .map(|(id, _)| *id)
            .collect()
    }

    /// The record `id` where its root is a `class`: its graph.
    fn record_of(&self, id: u64, class: &str, what: &str) -> Result<&ObjectGraph, String> {
        if self.repeated.contains(&id) {
            return Err(format!("repeated {what} record"));
        }
        let graph = self
            .graphs
            .get(&id)
            .ok_or_else(|| format!("no {what} record"))?;
        let root = graph
            .objects
            .first()
            .ok_or_else(|| format!("empty {what} record"))?;
        if root.class_name != class {
            return Err(format!("{what} is a {}", root.class_name));
        }
        Ok(graph)
    }

    /// The curves a `Path3d` element's `m_curveLoops` hold.
    fn path_3d_curves(&self, id: u64) -> Result<Vec<Curve3>, String> {
        let graph = self.record_of(id, "Path3d", "3D path")?;
        loop_curves(graph, "m_curveLoops", "3D path")
    }

    /// A profile family's type's curves placed on the sweep's profile plane
    /// (`ProfileRefPlane` `plane`): the type's `m_arrProfileLoops` hold them
    /// in the profile's own coordinates, for the type's values, and its
    /// point `(u, v)` stands at the plane's `m_attachmentPoint` plus
    /// `u + shift[0]` along the plane's `m_xVec` and `v + shift[1]` along
    /// its `m_yVec`.
    fn profile_family_curves(
        &self,
        symbol: u64,
        plane: u64,
        shift: [f64; 2],
    ) -> Result<Vec<Curve3>, String> {
        let graph = self.record_of(symbol, "FamilySymbol", "profile type")?;
        let local = loop_curves(graph, "m_arrProfileLoops", "profile type")?;
        if local.is_empty() {
            return Err("profile type has no curves".into());
        }
        let graph = self.record_of(plane, "ProfileRefPlane", "profile plane")?;
        let origin = triple(graph.objects[0].fields.get("m_attachmentPoint"))
            .ok_or("profile plane without m_attachmentPoint")?;
        let surface = graph
            .objects
            .iter()
            .find(|object| object.class_name == "Plane")
            .ok_or("profile plane without a Plane")?;
        let x = triple(surface.fields.get("m_xVec")).ok_or("profile plane x axis")?;
        let y = triple(surface.fields.get("m_yVec")).ok_or("profile plane y axis")?;
        let origin = add3(origin, add3(scale3(x, shift[0]), scale3(y, shift[1])));
        let frame = Frame {
            origin,
            axes: [x, y, cross3(x, y)],
        };
        let unit = frame.axes.iter().all(|a| (dot3(*a, *a) - 1.0).abs() < 1e-6);
        if !unit || dot3(x, y).abs() > 1e-6 {
            return Err("profile plane axes not orthonormal".into());
        }
        local
            .iter()
            .map(|curve| place_flat(curve, &frame))
            .collect()
    }

    /// One entry of a form's `m_profileData`: the profile sketch's curves,
    /// or a profile family's type's placed on its profile plane, with the
    /// sketch's or type's id and whether it is a type. Errs, naming why, for
    /// a non-zero angle, a non-zero offset other than a profile family's
    /// `m_yOffset`, and a flipped profile.
    pub(super) fn profile_of(&self, data: &Fv) -> Result<(u64, bool, Vec<Curve3>), String> {
        let value = |name: &str| {
            data.get(name)
                .and_then(Fv::as_f64)
                .ok_or_else(|| format!("no {name}"))
        };
        let family = positive_id(data.get("m_profileFamSymId")).is_some();
        // A profile family's `m_yOffset` moves it along its plane's y axis
        // (RE-627); an angle, an x offset and a sketch's offsets are not
        // measured.
        for name in ["m_angle", "m_xOffset", "m_yOffset"] {
            if value(name)? != 0.0 && !(family && name == "m_yOffset") {
                return Err(format!("{name} not 0"));
            }
        }
        let shift = [0.0, value("m_yOffset")?];
        if data
            .get("m_flippedX")
            .and_then(Fv::as_bool)
            .ok_or("no m_flippedX")?
        {
            return Err("profile flipped".into());
        }
        match positive_id(data.get("m_profileFamSymId")) {
            Some(symbol) => {
                let plane = positive_id(data.get("m_profileRefPlaneId"))
                    .ok_or("profile family without a profile plane")?;
                Ok((
                    symbol,
                    true,
                    self.profile_family_curves(symbol, plane, shift)?,
                ))
            }
            None => {
                let profile =
                    positive_id(data.get("m_profileSketchId")).ok_or("no profile sketch")?;
                Ok((profile, false, self.plain_sketch(profile)?))
            }
        }
    }

    /// A sketch's curves.
    fn plain_sketch(&self, sketch: u64) -> Result<Vec<Curve3>, String> {
        Ok(self
            .sketch_curves(sketch)?
            .into_iter()
            .map(|c| c.curve)
            .collect())
    }

    /// A sweep's or swept blend's path: its `Path3d` (`m_path3dId`) or its
    /// sketch (`m_pathSketchId`), with the id and whether it is a `Path3d`.
    pub(super) fn path_of(&self, root: &GraphObject) -> Result<(u64, bool, Vec<Curve3>), String> {
        match positive_id(root.fields.get("m_path3dId")) {
            Some(path) => Ok((path, true, self.path_3d_curves(path)?)),
            None => {
                let path =
                    positive_id(root.fields.get("m_pathSketchId")).ok_or("no path sketch")?;
                Ok((path, false, self.plain_sketch(path)?))
            }
        }
    }

    /// The sweep `id` with its path's and profile's curves. Errs, naming
    /// why, for a non-zero angle, offset or flip, a segmented path, and a
    /// record or field the chain needs that is absent.
    pub fn sweep(&self, id: u64) -> Result<Sweep, String> {
        let graph = self.graphs.get(&id).ok_or("no sweep record")?;
        if self.repeated.contains(&id) {
            return Err("repeated sweep record".into());
        }
        let root = graph.objects.first().ok_or("empty graph")?;
        if root.class_name != "SweepElem" {
            return Err(format!("{} is not a sweep", root.class_name));
        }
        let cutting = root
            .fields
            .get("m_cutting")
            .and_then(Fv::as_bool)
            .ok_or("no m_cutting")?;
        let data = root.fields.get("m_profileData").ok_or("no m_profileData")?;
        // The refusals in the order they were measured: the profile's
        // angle, offsets (a profile family's y offset is read, RE-627) and
        // flip, then a segmented path.
        let value = |name: &str| {
            data.get(name)
                .and_then(Fv::as_f64)
                .ok_or_else(|| format!("no {name}"))
        };
        let family = positive_id(data.get("m_profileFamSymId")).is_some();
        for name in ["m_angle", "m_xOffset", "m_yOffset"] {
            if value(name)? != 0.0 && !(family && name == "m_yOffset") {
                return Err(format!("{name} not 0"));
            }
        }
        if data
            .get("m_flippedX")
            .and_then(Fv::as_bool)
            .ok_or("no m_flippedX")?
        {
            return Err("profile flipped".into());
        }
        if root
            .fields
            .get("m_isTrajSegmented")
            .and_then(Fv::as_bool)
            .ok_or("no m_isTrajSegmented")?
        {
            return Err("segmented path".into());
        }
        let visible = stored_visible(graph);
        let (path_id, path_3d, path) = self.path_of(root)?;
        let (profile_id, profile_family, profile) = self.profile_of(data)?;
        let attachment = positive_id(data.get("m_profileRefPlaneId"))
            .and_then(|plane| {
                self.record_of(plane, "ProfileRefPlane", "profile plane")
                    .ok()
            })
            .and_then(|graph| triple(graph.objects[0].fields.get("m_attachmentPoint")));
        Ok(Sweep {
            id,
            cutting,
            path_id,
            path_3d,
            profile_id,
            profile_family,
            path,
            profile,
            visible,
            attachment,
        })
    }
}

/// A form's stored `Visible` (`IS_VISIBLE_PARAM`), where it holds one.
pub(super) fn stored_visible(graph: &ObjectGraph) -> Option<i64> {
    let mut visible = None;
    for object in graph
        .objects
        .iter()
        .filter(|object| object.class_name == "ParamValueSetInt")
    {
        let entries = object.fields.get("m_paramSet").and_then(Fv::as_array);
        for entry in entries.into_iter().flatten() {
            if entry.get("m_paramId").and_then(identifier) == Some(VISIBLE_PARAMETER) {
                visible = entry.get("m_value").and_then(Fv::as_i64);
            }
        }
    }
    visible
}

/// Chains `curves` end to end into one run, each used once and turned the
/// way its neighbours need. Returns the run and whether it closes.
fn chain(curves: &[Curve]) -> Result<(Vec<Curve>, bool), String> {
    let near = |a: V2, b: V2| dist2(a, b) <= JOIN_TOLERANCE;
    let ends: Vec<V2> = curves
        .iter()
        .flat_map(|c| [c.start_point(), c.end_point()])
        .collect();
    let lonely = |p: V2| ends.iter().filter(|q| near(p, **q)).count() == 1;
    // Start at a free end where there is one, run away from it.
    let (start_index, first) = curves
        .iter()
        .enumerate()
        .find_map(|(i, c)| {
            if lonely(c.start_point()) {
                Some((i, c.clone()))
            } else if lonely(c.end_point()) {
                Some((i, c.reversed()))
            } else {
                None
            }
        })
        .unwrap_or_else(|| (0, curves[0].clone()));
    let mut used = vec![false; curves.len()];
    used[start_index] = true;
    let mut run = vec![first];
    loop {
        let tail = run.last().ok_or("empty path")?.end_point();
        let next = curves.iter().enumerate().find_map(|(i, c)| {
            if used[i] {
                None
            } else if near(c.start_point(), tail) {
                Some((i, c.clone()))
            } else if near(c.end_point(), tail) {
                Some((i, c.reversed()))
            } else {
                None
            }
        });
        match next {
            Some((i, c)) => {
                used[i] = true;
                run.push(c);
            }
            None => break,
        }
    }
    if used.iter().any(|u| !u) {
        return Err("path is not one chain".into());
    }
    let ends_meet = near(run[run.len() - 1].end_point(), run[0].start_point());
    // One curve closes on itself only as a full circle.
    let closed = ends_meet && (run.len() > 1 || matches!(run[0], Curve::Arc { .. }));
    Ok((run, closed))
}

/// The unit tangent of `curve` a fraction `s` of the way along it, in the
/// direction it runs.
fn tangent(curve: &Curve, s: f64) -> Option<V2> {
    match curve {
        Curve::Line { from, to } => unit2(sub2(*to, *from)),
        Curve::Arc {
            x_axis,
            y_axis,
            start,
            end,
            ..
        } => {
            let t = start + s * (end - start);
            let (sin, cos) = t.sin_cos();
            let d = [
                -sin * x_axis[0] + cos * y_axis[0],
                -sin * x_axis[1] + cos * y_axis[1],
            ];
            unit2(if end >= start { d } else { [-d[0], -d[1]] })
        }
        Curve::Ellipse { .. } => None,
    }
}

/// A plane across the path in its own plane: the points `w` with
/// `(w - point) . normal` of 0.
#[derive(Clone, Copy, Debug)]
struct Cut {
    point: V2,
    normal: V2,
}

impl Cut {
    fn side(&self, w: V2) -> f64 {
        dot2(sub2(w, self.point), self.normal)
    }
}

/// One curve of the path with the planes it is cut by: its start plane
/// faces along the path into it, its end plane along the path out of it.
#[derive(Clone, Debug)]
struct Piece {
    curve: Curve,
    start: Cut,
    end: Cut,
    /// How far, as an angle, an arc's solid reaches past its start and its
    /// end, where a mitre cuts it at a corner: 0 at a cut across the path.
    reach: [f64; 2],
}

impl Piece {
    /// For a point of the path's plane: its offset across the path (along
    /// the path's normal crossed with its tangent) and whether it lies on
    /// this piece's span, with how far it lies outside its end planes.
    fn local(&self, w: V2) -> Option<(f64, f64)> {
        let excess = (-self.start.side(w)).max(self.end.side(w)).max(0.0);
        match &self.curve {
            Curve::Line { from, to } => {
                let t = unit2(sub2(*to, *from))?;
                Some((dot2(sub2(w, *from), perp(t)), excess))
            }
            Curve::Arc {
                center,
                x_axis,
                y_axis,
                radius,
                start,
                end,
            } => {
                let rel = sub2(w, *center);
                let (u, v) = (dot2(rel, *x_axis), dot2(rel, *y_axis));
                // The span, widened where a mitre lets the solid reach past
                // an end: the cut planes bound it there.
                let (reach_lo, reach_hi) = if end >= start {
                    (self.reach[0], self.reach[1])
                } else {
                    (self.reach[1], self.reach[0])
                };
                let (lo, hi) = (start.min(*end) - reach_lo, start.max(*end) + reach_hi);
                let angle = v.atan2(u);
                let past = (angle - lo).rem_euclid(TAU);
                let rho = u.hypot(v);
                let outside = if past <= hi - lo {
                    0.0
                } else {
                    // The arc length to the nearer end.
                    rho * (past - (hi - lo)).min(TAU - past)
                };
                let direction = self.direction();
                // An arc cut across the path ends where its span does. Its end planes run on
                // through the other side of the circle, so they'd cut off part of one that
                // turns by more than half a circle.
                let excess = if self.reach == [0.0, 0.0] {
                    0.0
                } else {
                    excess
                };
                Some((-direction * (rho - radius), excess.max(outside)))
            }
            Curve::Ellipse { .. } => None,
        }
    }

    /// For an arc, how far along the path (as an angle) the cut at its end
    /// (`at_end`) or start lies past the arc's own end, on the circle about
    /// its centre of radius `r`: 0 for a cut across the path, and `None`
    /// where the circle misses the cut plane. 0 for a line.
    fn beyond(&self, at_end: bool, r: f64) -> Option<f64> {
        let Curve::Arc { center, .. } = &self.curve else {
            return Some(0.0);
        };
        let cut = if at_end { &self.end } else { &self.start };
        let q = sub2(cut.point, *center);
        let e = perp(cut.normal);
        // `cut.point + s e` at distance `r` from the centre, nearest the arc's end.
        let b = dot2(q, e);
        let disc = b * b - dot2(q, q) + r * r;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        let s = if (-b + root).abs() <= (-b - root).abs() {
            -b + root
        } else {
            -b - root
        };
        let x = [q[0] + s * e[0], q[1] + s * e[1]];
        let turn = cross2(q, x).atan2(dot2(q, x)) * self.direction();
        Some(if at_end { turn } else { -turn })
    }

    /// +1 where an arc runs counter-clockwise in the path's plane, -1 where
    /// it runs clockwise; +1 for a line.
    fn direction(&self) -> f64 {
        match &self.curve {
            Curve::Line { .. } | Curve::Ellipse { .. } => 1.0,
            Curve::Arc {
                x_axis,
                y_axis,
                start,
                end,
                ..
            } => {
                let turn = cross2(*x_axis, *y_axis).signum();
                turn * (end - start).signum()
            }
        }
    }

    /// The point of the path's plane at offset `b` across the path, a
    /// fraction `s` of the way along the piece.
    fn place(&self, s: f64, b: f64) -> Option<V2> {
        let p = self.curve.point_at(s);
        let t = tangent(&self.curve, s)?;
        let n = perp(t);
        Some([p[0] + b * n[0], p[1] + b * n[1]])
    }
}

/// A profile swept along a planar path.
#[derive(Clone, Debug)]
pub struct SweepSolid {
    /// The profile in the coordinates (offset across the path, height above
    /// the path's plane).
    pub profile: Profile,
    /// The path's plane: its origin and its x, y and normal axes.
    pub frame: Frame,
    pieces: Vec<Piece>,
    /// Whether the path closes on itself (no end caps).
    pub closed: bool,
}

impl Sweep {
    /// The swept solid. Errs where the path is not planar or not one chain
    /// of lines and arcs, where the profile does not lie across the path or
    /// reaches past an arc's centre, and where the profile's loops are not
    /// closed or cross.
    pub fn solid(&self) -> Result<SweepSolid, String> {
        if self.path.is_empty() {
            return Err("empty path".into());
        }
        if self.path.len() > MAX_PATH_CURVES {
            return Err("too many path curves".into());
        }
        if self
            .path
            .iter()
            .any(|c| matches!(c, Curve3::Ellipse { .. }))
        {
            return Err("ellipse in the path".into());
        }
        let origin = match &self.path[0] {
            Curve3::Line { from, .. } => *from,
            Curve3::Arc { center, .. } | Curve3::Ellipse { center, .. } => *center,
        };
        let normal = match plane_normal(&self.path) {
            Some(n) => n,
            None => {
                let along = match &self.path[0] {
                    Curve3::Line { from, to } => unit3(sub3(*to, *from)),
                    Curve3::Arc { .. } | Curve3::Ellipse { .. } => None,
                }
                .ok_or("path line of no length")?;
                across(along).ok_or("no axis across the path")?
            }
        };
        let x = across(normal).ok_or("no axis in the path's plane")?;
        let frame = Frame {
            origin,
            axes: [x, cross3(normal, x), normal],
        };
        let flat = self
            .path
            .iter()
            .map(|c| c.to_plane(&frame))
            .collect::<Result<Vec<Curve>, String>>()
            .map_err(|_| "path not planar".to_string())?;
        let (run, closed) = chain(&flat)?;

        // The cut planes at the run's ends and joints.
        let count = run.len();
        let mut starts = Vec::with_capacity(count);
        let mut ends = Vec::with_capacity(count);
        for curve in &run {
            let t0 = tangent(curve, 0.0).ok_or("path curve of no length")?;
            let t1 = tangent(curve, 1.0).ok_or("path curve of no length")?;
            starts.push(Cut {
                point: curve.start_point(),
                normal: t0,
            });
            ends.push(Cut {
                point: curve.end_point(),
                normal: t1,
            });
        }
        let joints = if closed { count } else { count - 1 };
        for j in 0..joints {
            let (a, b) = (j, (j + 1) % count);
            let (t_in, t_out) = (ends[a].normal, starts[b].normal);
            let tangent_joint = cross2(t_in, t_out).abs() <= TANGENT && dot2(t_in, t_out) > 0.0;
            if !tangent_joint && dot2(t_in, t_out) <= -1.0 + 1e-9 {
                return Err("path turns back on itself".into());
            }
            let m = unit2([t_in[0] + t_out[0], t_in[1] + t_out[1]]).ok_or("path reverses")?;
            ends[a].normal = m;
            starts[b].normal = m;
        }
        let mut pieces: Vec<Piece> = run
            .into_iter()
            .zip(starts.into_iter().zip(ends))
            .map(|(curve, (start, end))| Piece {
                curve,
                start,
                end,
                reach: [0.0, 0.0],
            })
            .collect();

        // Where the profile's plane crosses the path. On one shaped like a U it
        // does more than once, and the profile stands where its plane is
        // attached.
        let profile_normal = plane_normal(&self.profile).ok_or("profile has no plane")?;
        if dot3(profile_normal, normal).abs() > 1e-6 {
            return Err("profile not across the path".into());
        }
        let n2 = unit2([
            dot3(profile_normal, frame.axes[0]),
            dot3(profile_normal, frame.axes[1]),
        ])
        .ok_or("profile plane")?;
        let anchor = match &self.profile[0] {
            Curve3::Line { from, .. } => *from,
            Curve3::Arc { center, .. } | Curve3::Ellipse { center, .. } => *center,
        };
        let rel = sub3(anchor, origin);
        let q = [dot3(rel, frame.axes[0]), dot3(rel, frame.axes[1])];
        let mut crossings: Vec<(V2, V2)> = Vec::new();
        for piece in &pieces {
            match &piece.curve {
                Curve::Line { from, to } => {
                    let t = unit2(sub2(*to, *from)).ok_or("path line of no length")?;
                    if cross2(t, n2).abs() > 1e-6 {
                        continue;
                    }
                    let s = dot2(sub2(q, *from), t);
                    let length = dot2(sub2(*to, *from), t);
                    if s >= -PIECE_SLACK && s <= length + PIECE_SLACK {
                        crossings.push(([from[0] + s * t[0], from[1] + s * t[1]], t));
                    }
                }
                Curve::Arc { center, radius, .. } => {
                    for sign in [1.0, -1.0] {
                        let u = perp(n2);
                        let p = [
                            center[0] + sign * radius * u[0],
                            center[1] + sign * radius * u[1],
                        ];
                        let (_, outside) = piece.local(p).ok_or("arc")?;
                        if outside <= PIECE_SLACK && dot2(sub2(p, q), n2).abs() <= PLANE_TOLERANCE {
                            let t = [-u[1] * sign, u[0] * sign];
                            let t = if piece.direction() > 0.0 {
                                t
                            } else {
                                [-t[0], -t[1]]
                            };
                            crossings.push((p, t));
                        }
                    }
                }
                Curve::Ellipse { .. } => {}
            }
        }
        let first = *crossings
            .first()
            .ok_or("profile plane meets no path curve")?;
        let near = |a: V2, b: V2| dist2(a, b) <= JOIN_TOLERANCE;
        let (p0, t0) = if crossings.iter().all(|(p, _)| near(*p, first.0)) {
            first
        } else {
            let attached = self
                .attachment
                .ok_or("profile plane meets the path more than once")?;
            let rel = sub3(attached, origin);
            let w = [dot3(rel, frame.axes[0]), dot3(rel, frame.axes[1])];
            *crossings
                .iter()
                .find(|(p, _)| near(*p, w))
                .ok_or("profile plane is attached to none of its crossings")?
        };
        let to3 = |v: V2| add3(scale3(frame.axes[0], v[0]), scale3(frame.axes[1], v[1]));
        let across_path = to3(perp(t0));
        let profile_frame = Frame {
            origin: add3(origin, to3(p0)),
            axes: [across_path, normal, to3(t0)],
        };
        let planar = self
            .profile
            .iter()
            .map(|curve| curve.to_plane(&profile_frame))
            .collect::<Result<Vec<Curve>, String>>()
            .map_err(|e| format!("profile not across the path: {e}"))?;
        let profile = profile(assemble_loops(&planar)?)?;
        // An arc must keep the whole profile on its own side of its centre.
        let (low, high) = profile.range_along([1.0, 0.0]);
        for piece in &mut pieces {
            if let Curve::Arc { radius, .. } = piece.curve {
                let d = piece.direction();
                if radius - d * low <= 0.0 || radius - d * high <= 0.0 {
                    return Err("profile reaches past an arc's centre".into());
                }
                // How far a mitre lets the solid reach past each end.
                for (k, at_end) in [(0, false), (1, true)] {
                    let mut reach: f64 = 0.0;
                    for b in [low, high] {
                        let angle = piece
                            .beyond(at_end, radius - d * b)
                            .ok_or("a mitre at an arc misses the profile")?;
                        reach = reach.max(angle.abs());
                    }
                    piece.reach[k] = if reach > 1e-12 { reach + 1e-9 } else { 0.0 };
                }
            }
        }
        Ok(SweepSolid {
            profile,
            frame,
            pieces,
            closed,
        })
    }
}

impl SweepSolid {
    /// The profile's area and the mean of its offset across the path.
    fn centroid_offset(&self) -> f64 {
        // Green: the first moment about the height axis is half the loop
        // integral of x^2 dy.
        let mut moment = 0.0;
        for (l, depth) in self.profile.loops.iter().zip(&self.profile.depths) {
            let mut m = 0.0;
            for curve in &l.curves {
                let n = match curve {
                    Curve::Line { .. } => 1,
                    Curve::Arc { .. } | Curve::Ellipse { .. } => 256,
                };
                for k in 0..n {
                    let (a, b) = (
                        curve.point_at(k as f64 / n as f64),
                        curve.point_at((k + 1) as f64 / n as f64),
                    );
                    m += (b[1] - a[1]) * (a[0] * a[0] + a[0] * b[0] + b[0] * b[0]) / 3.0;
                }
            }
            let m = 0.5 * m * l.signed_area().signum();
            moment += if depth & 1 == 0 { m } else { -m };
        }
        moment / self.profile.area
    }

    /// Cubic feet: the profile's area times the length its centroid runs.
    pub fn volume(&self) -> f64 {
        let b = self.centroid_offset();
        let mut length = 0.0;
        for piece in &self.pieces {
            match &piece.curve {
                Curve::Line { from, to } => {
                    let Some(t) = unit2(sub2(*to, *from)) else {
                        continue;
                    };
                    let n = perp(t);
                    // How far the cut planes move the centroid's line.
                    let shift = |cut: &Cut| -b * dot2(n, cut.normal) / dot2(t, cut.normal);
                    length += dot2(sub2(*to, *from), t) + shift(&piece.end) - shift(&piece.start);
                }
                Curve::Arc {
                    radius, start, end, ..
                } => {
                    length += (end - start).abs() * (radius - piece.direction() * b);
                }
                Curve::Ellipse { .. } => {}
            }
        }
        let mut wedges = 0.0;
        for piece in &self.pieces {
            if let Curve::Arc { radius, .. } = piece.curve {
                if piece.reach == [0.0, 0.0] {
                    continue;
                }
                // Past a mitred end, each ring of the profile at radius `r`
                // runs on by the angle at which it meets the cut plane.
                let d = piece.direction();
                wedges += self.profile_integral(|b| {
                    let r = radius - d * b;
                    r * (piece.beyond(false, r).unwrap_or(0.0)
                        + piece.beyond(true, r).unwrap_or(0.0))
                });
            }
        }
        self.profile.area * length + wedges
    }

    /// The integral over the profile of `f` of the offset across the path,
    /// by Green's theorem: the loop integral of its antiderivative, which is
    /// tabulated.
    fn profile_integral(&self, f: impl Fn(f64) -> f64) -> f64 {
        const STEPS: usize = 4096;
        let (low, high) = self.profile.range_along([1.0, 0.0]);
        let width = (high - low).max(1e-12);
        let h = width / STEPS as f64;
        let mut table = Vec::with_capacity(STEPS + 1);
        let mut sum = 0.0;
        let mut last = f(low);
        table.push(0.0);
        for k in 1..=STEPS {
            let next = f(low + h * k as f64);
            sum += 0.5 * h * (last + next);
            table.push(sum);
            last = next;
        }
        let antiderivative = |x: f64| {
            let at = ((x - low) / h).clamp(0.0, STEPS as f64);
            let k = (at.floor() as usize).min(STEPS - 1);
            let t = at - k as f64;
            table[k] + t * (table[k + 1] - table[k])
        };
        let mut total = 0.0;
        for (l, depth) in self.profile.loops.iter().zip(&self.profile.depths) {
            let mut m = 0.0;
            for curve in &l.curves {
                let n = 256;
                for k in 0..n {
                    let (a, b) = (
                        curve.point_at(k as f64 / n as f64),
                        curve.point_at((k + 1) as f64 / n as f64),
                    );
                    m += antiderivative(0.5 * (a[0] + b[0])) * (b[1] - a[1]);
                }
            }
            let m = m * l.signed_area().signum();
            total += if depth & 1 == 0 { m } else { -m };
        }
        total
    }

    /// The world point at height `a` above the path's plane over the plane
    /// point `w`.
    fn world(&self, w: V2, a: f64) -> V3 {
        let [x, y, z] = self.frame.axes;
        add3(
            self.frame.origin,
            add3(add3(scale3(x, w[0]), scale3(y, w[1])), scale3(z, a)),
        )
    }

    /// The distance from `p` to the solid's surface.
    pub fn surface_distance(&self, p: V3) -> f64 {
        let [x, y, z] = self.frame.axes;
        let rel = sub3(p, self.frame.origin);
        let w = [dot3(rel, x), dot3(rel, y)];
        let a = dot3(rel, z);
        let last = self.pieces.len() - 1;
        let mut best = f64::INFINITY;
        for (i, piece) in self.pieces.iter().enumerate() {
            let Some((b, excess)) = piece.local(w) else {
                continue;
            };
            let inside = self.profile.signed_distance([b, a]);
            let mut d = inside.abs();
            if !self.closed {
                for (cap, is_cap) in [(&piece.start, i == 0), (&piece.end, i == last)] {
                    if is_cap {
                        d = d.min(cap.side(w).abs().hypot(inside.max(0.0)));
                    }
                }
            }
            best = best.min(d.hypot(excess));
        }
        best
    }

    /// Points on the surface: along every profile curve at stations inside
    /// each piece, and on a grid over each end cap.
    pub fn surface_samples(&self, per_curve: usize) -> Vec<V3> {
        let per_curve = per_curve.max(1);
        let mut out = Vec::new();
        let boundary: Vec<V2> = self
            .profile
            .loops
            .iter()
            .flat_map(|l| l.curves.iter())
            .flat_map(|c| (0..per_curve).map(move |k| c.point_at(k as f64 / per_curve as f64)))
            .collect();
        for piece in &self.pieces {
            let stations = match piece.curve {
                Curve::Line { .. } => 4,
                Curve::Arc { .. } | Curve::Ellipse { .. } => 16,
            };
            for k in 1..stations {
                let s = k as f64 / stations as f64;
                for p in &boundary {
                    if let Some(w) = piece.place(s, p[0]) {
                        out.push(self.world(w, p[1]));
                    }
                }
            }
        }
        if !self.closed {
            let (b_lo, b_hi) = self.profile.range_along([1.0, 0.0]);
            let (a_lo, a_hi) = self.profile.range_along([0.0, 1.0]);
            let n = 12;
            let last = self.pieces.len() - 1;
            for (piece, s) in [(&self.pieces[0], 0.0), (&self.pieces[last], 1.0)] {
                for i in 0..=n {
                    for j in 0..=n {
                        let b = b_lo + (b_hi - b_lo) * i as f64 / n as f64;
                        let a = a_lo + (a_hi - a_lo) * j as f64 / n as f64;
                        if self.profile.signed_distance([b, a]) < 0.0 {
                            if let Some(w) = piece.place(s, b) {
                                out.push(self.world(w, a));
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// The solid's least and greatest corner, from its profile's curves
    /// carried along the path: the mitred corners exactly, arcs to within
    /// their 64 stations' sagitta.
    pub fn bounding_box(&self) -> (V3, V3) {
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        let boundary: Vec<V2> = self
            .profile
            .loops
            .iter()
            .flat_map(|l| l.curves.iter())
            .flat_map(|c| (0..64).map(move |k| c.point_at(k as f64 / 64.0)))
            .collect();
        for piece in &self.pieces {
            let stations = match piece.curve {
                Curve::Line { .. } => 1,
                Curve::Arc { .. } | Curve::Ellipse { .. } => 64,
            };
            for k in 0..=stations {
                let s = k as f64 / stations as f64;
                for p in &boundary {
                    // At a cut plane, the profile point slides along the
                    // path's tangent onto the plane.
                    let Some(mut w) = piece.place(s, p[0]) else {
                        continue;
                    };
                    let cut = if k == 0 {
                        Some(&piece.start)
                    } else if k == stations {
                        Some(&piece.end)
                    } else {
                        None
                    };
                    if let (Curve::Arc { center, .. }, Some(_)) = (&piece.curve, cut) {
                        // On an arc the point turns on its circle onto the cut.
                        let rel = sub2(w, *center);
                        let r = dot2(rel, rel).sqrt();
                        let turn = piece.beyond(k == stations, r).unwrap_or(0.0)
                            * piece.direction()
                            * if k == stations { 1.0 } else { -1.0 };
                        let (sin, cos) = turn.sin_cos();
                        w = [
                            center[0] + cos * rel[0] - sin * rel[1],
                            center[1] + sin * rel[0] + cos * rel[1],
                        ];
                    } else if let (Some(cut), Some(t)) = (cut, tangent(&piece.curve, s)) {
                        let along = dot2(t, cut.normal);
                        if along.abs() > 1e-9 {
                            let shift = -cut.side(w) / along;
                            w = [w[0] + shift * t[0], w[1] + shift * t[1]];
                        }
                    }
                    let q = self.world(w, p[1]);
                    for axis in 0..3 {
                        low[axis] = low[axis].min(q[axis]);
                        high[axis] = high[axis].max(q[axis]);
                    }
                }
            }
        }
        (low, high)
    }

    /// The most volume a saved mesh whose arcs are chords 0.001 ft deep can
    /// lack of the solid's: the profile's arcs carried along the path, and
    /// the path's arcs turned at the profile's nearest radius.
    fn volume_slack(&self) -> f64 {
        let b = self.centroid_offset();
        let (low, high) = self.profile.range_along([1.0, 0.0]);
        let mut slack = 0.0;
        for piece in &self.pieces {
            match &piece.curve {
                Curve::Line { from, to } => {
                    slack += 2.0 / 3.0 * SAGITTA * self.profile.arc_length() * dist2(*from, *to);
                }
                Curve::Arc {
                    radius, start, end, ..
                } => {
                    let d = piece.direction();
                    let nearest = (radius - d * low).min(radius - d * high).max(1e-9);
                    let length = (end - start).abs() * (radius - d * b);
                    let part = self.profile.area * length;
                    slack += 2.0 / 3.0 * SAGITTA * self.profile.arc_length() * length
                        + part * 4.0 * SAGITTA / (3.0 * nearest);
                }
                Curve::Ellipse { .. } => {}
            }
        }
        slack
    }
}

/// Compares a swept solid, in the mesh's coordinates, with a triangle mesh,
/// as [`mesh_agreement`] compares extrusions. `None` where the mesh is empty,
/// indexes outside its vertices or is larger than the reader bounds.
pub fn sweep_mesh_agreement(
    solid: &SweepSolid,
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
    let per_vertex = solid.pieces.len()
        * solid
            .profile
            .loops
            .iter()
            .map(|l| l.curves.len())
            .sum::<usize>()
            .max(1);
    if vertices.len().saturating_mul(per_vertex) > MESH_PAIR_BUDGET {
        return None;
    }
    let vertex_max = vertices
        .iter()
        .map(|v| solid.surface_distance(*v))
        .fold(0.0, f64::max);
    let samples = solid.surface_samples(12);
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
    Some(MeshAgreement {
        volume_deficit: solid.volume() - mesh_volume,
        mesh_volume,
        volume_slack: solid.volume_slack(),
        vertex_max,
        surface_max,
    })
}
