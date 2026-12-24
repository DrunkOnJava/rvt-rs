//! The outline a door or window cuts in its host, from the native record of
//! the family symbol that draws it (RE-215).
//!
//! A `FamilySymbol` record's `m_pCutLoops` points at one `CurveLoop`, whose
//! `m_curves` are the `GLine`s of the outline the symbol cuts in its host,
//! in the symbol's XZ plane. A `FamilyInstance` names its type in
//! `m_masterSymbolId`, and the symbol that draws it in its `InstanceInfo`
//! object's `m_symbolId`. The two differ where the instance's own parameters
//! change the family's geometry: Core Interior's windows are of type 17335,
//! whose loop is 3.3136 ft square, and are drawn by symbol 19275, whose loop
//! is 4.9213 by 8.8583 ft. Revit's exporter sizes a door or window from that
//! symbol (revit-ifc's `ExporterIFCUtils.GetOriginalSymbol`, CLEANROOM.md
//! source 5). The loop's extent along X and along Z is the `OverallWidth`
//! and `OverallHeight` Revit's export writes on every door and window
//! measured with a cut loop: Core Interior's 132 doors and 6 windows, RE1
//! Architecture's 4 doors, and the door and 3 windows of each of the R2025
//! models 12 to 17 (`reports/element-framing/RE-215-symbol-cut-loops.md`).

use crate::native_json::{element_id, finite_triple, identifier_i64};
use crate::partition_instance_transforms::InstanceTransform;
use crate::vector_math::distance;
use crate::{RevitFile, native_document, native_saved_mesh::pointer};
use std::collections::{BTreeMap, BTreeSet};

/// The farthest apart, in feet, two ends of the loop's lines may be and
/// still join, and the most the loop may stray from its plane.
const JOIN_TOLERANCE_FEET: f64 = 1e-6;

/// The box of the outline a family symbol cuts in its host, in the symbol's
/// own coordinates, feet: its width runs along X and its height along Z.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutLoop {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl CutLoop {
    /// The loop's extent along the symbol's X axis, feet.
    pub fn width_feet(&self) -> f64 {
        self.max[0] - self.min[0]
    }

    /// The loop's extent along the symbol's Z axis, feet.
    pub fn height_feet(&self) -> f64 {
        self.max[2] - self.min[2]
    }

    /// Whether this one lies in the other's plane and within its box.
    fn is_within(&self, other: &CutLoop) -> bool {
        (0..3).all(|i| {
            self.min[i] >= other.min[i] - JOIN_TOLERANCE_FEET
                && self.max[i] <= other.max[i] + JOIN_TOLERANCE_FEET
        })
    }
}

/// The cut loop of a `FamilySymbol` graph: its one loop, or of several the one
/// that holds all the others, as in a sliding window that cuts its wall twice
/// (RE-593). `None` where there's none like that, or where one isn't read
/// ([`one_loop`]).
fn cut_loop(graph: &crate::native_parameters::ObjectGraph) -> Option<CutLoop> {
    let root = graph.objects.first()?;
    let loops = root
        .fields
        .get("m_pCutLoops")?
        .as_array()?
        .iter()
        .map(|loop_pointer| one_loop(graph, loop_pointer))
        .collect::<Option<Vec<CutLoop>>>()?;
    loops
        .iter()
        .find(|outer| loops.iter().all(|inner| inner.is_within(outer)))
        .copied()
}

/// The loop that `loop_pointer` of a `FamilySymbol` graph names: every curve a
/// `GLine`, each line's start the previous line's end, closed, flat in the
/// symbol's XZ plane and with some width and height. Anything else is `None`.
fn one_loop(
    graph: &crate::native_parameters::ObjectGraph,
    loop_pointer: &crate::graph_value::Fv,
) -> Option<CutLoop> {
    let index = pointer(graph, 0, loop_pointer).ok()??;
    let curve_loop = graph.objects.get(index)?;
    if curve_loop.class_name != "CurveLoop"
        || curve_loop
            .fields
            .get("m_open")
            .and_then(crate::graph_value::Fv::as_bool)
            != Some(false)
    {
        return None;
    }
    let mut ends = Vec::new();
    for curve in curve_loop.fields.get("m_curves")?.as_array()? {
        let line = graph.objects.get(pointer(graph, index, curve).ok()??)?;
        if line.class_name != "GLine" {
            return None;
        }
        let origin = line.fields.get("m_origin").and_then(finite_triple)?;
        let direction = line.fields.get("m_dirVec").and_then(finite_triple)?;
        let [start, end] = point2(line.fields.get("m_endParams"))?;
        let at = |t: f64| [0, 1, 2].map(|i| origin[i] + direction[i] * t);
        ends.push((at(start), at(end)));
    }
    if ends.len() < 3 {
        return None;
    }
    let joined = (0..ends.len())
        .all(|i| distance(ends[i].1, ends[(i + 1) % ends.len()].0) <= JOIN_TOLERANCE_FEET);
    if !joined {
        return None;
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for (p, _) in &ends {
        for ((low, high), v) in min.iter_mut().zip(max.iter_mut()).zip(p) {
            *low = low.min(*v);
            *high = high.max(*v);
        }
    }
    let cut = CutLoop { min, max };
    (max[1] - min[1] <= JOIN_TOLERANCE_FEET && cut.width_feet() > 0.0 && cut.height_feet() > 0.0)
        .then_some(cut)
}

fn point2(value: Option<&crate::graph_value::Fv>) -> Option<[f64; 2]> {
    let items = value?.as_array()?;
    let [a, b] = items else {
        return None;
    };
    let p = [a.as_f64()?, b.as_f64()?];
    p.iter().all(|v| v.is_finite()).then_some(p)
}

/// For each of `instances` (family instances' ElementIds), the cut loop of
/// the symbol that draws it (its `InstanceInfo.m_symbolId`). An instance
/// that names no symbol, or whose symbol has no loop [`CutLoop`] reads, is
/// left out. One pass reads the instances and every family symbol, since
/// which symbols they name is known only once they are read. Errs where the
/// native record path does not read the file's release.
pub fn instance_cut_loops(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, CutLoop>> {
    Ok(instance_cut_loops_and_uncut(rf, instances)?.0)
}

/// [`instance_cut_loops`], and the instances in `instances` whose symbol
/// cuts no outline at all: its `m_pCutLoops` is an empty list (#810). An
/// instance whose symbol's loop is read but not supported (an arc, several
/// loops of which none holds the others, a pointer that does not resolve) is in
/// neither.
pub fn instance_cut_loops_and_uncut(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<(BTreeMap<u64, CutLoop>, BTreeSet<u64>)> {
    let cuts = instance_cuts_and_symbols(rf, instances)?;
    Ok((cuts.loops, cuts.uncut))
}

/// The extents of the solid a family symbol cuts where it cuts no loop
/// (`m_complexCutGeoms`, RE-225), in the symbol's own coordinates, feet:
/// along X (the width), Y (across the host) and Z (the height).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutSolidSize {
    /// Extent along the symbol's X axis.
    pub x_feet: f64,
    /// Extent along its Y axis, across the host.
    pub y_feet: f64,
    /// Extent along its Z axis.
    pub z_feet: f64,
}

/// The extents of `vertices`, or `None` when any is not finite or the
/// solid is flat along an axis.
fn cut_solid_size(vertices: &[[f64; 3]]) -> Option<CutSolidSize> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for vertex in vertices {
        for axis in 0..3 {
            lo[axis] = lo[axis].min(vertex[axis]);
            hi[axis] = hi[axis].max(vertex[axis]);
        }
    }
    let size = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    size.iter()
        .all(|extent| extent.is_finite() && *extent > 0.0)
        .then_some(CutSolidSize {
            x_feet: size[0],
            y_feet: size[1],
            z_feet: size[2],
        })
}

/// The solid a family symbol cuts where it cuts no loop (`m_complexCutGeoms`, RE-225): the
/// meshes of its bounded faces, feet. Revit's export cuts a door's or window's opening with it
/// (RE-558).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CutSolid {
    /// The corners of its faces, each face with its own.
    pub vertices: Vec<[f64; 3]>,
    /// The triangles of its faces, indices into `vertices`.
    pub triangles: Vec<[u32; 3]>,
}

/// Two corners of a cut solid nearer than this, feet, are one.
const SAME_CORNER_FEET: f64 = 1e-5;

/// The most corners, each face's own counted, of a cut solid that is joined up. The largest
/// measured has 16 different ones.
const MAX_SOLID_CORNERS: usize = 2_000;

impl CutSolid {
    /// The same solid with each corner once, where its faces close it: every edge of a triangle
    /// is another's, run the other way. `None` where they leave it open.
    fn closed(&self) -> Option<Self> {
        if self.vertices.len() > MAX_SOLID_CORNERS {
            return None;
        }
        let mut vertices: Vec<[f64; 3]> = Vec::new();
        let mut index_of: Vec<u32> = Vec::with_capacity(self.vertices.len());
        for vertex in &self.vertices {
            let near = |other: &[f64; 3]| {
                let apart = |axis: usize| (vertex[axis] - other[axis]).abs();
                (0..3).all(|axis| apart(axis) < SAME_CORNER_FEET)
            };
            let found = vertices.iter().position(near).unwrap_or_else(|| {
                vertices.push(*vertex);
                vertices.len() - 1
            });
            index_of.push(u32::try_from(found).ok()?);
        }
        let mut triangles = Vec::with_capacity(self.triangles.len());
        let mut edges: BTreeSet<(u32, u32)> = BTreeSet::new();
        for triangle in &self.triangles {
            let mut corners = [0; 3];
            for (corner, old) in corners.iter_mut().zip(triangle) {
                *corner = *index_of.get(*old as usize)?;
            }
            let [a, b, c] = corners;
            if a == b || b == c || c == a {
                continue;
            }
            for edge in [(a, b), (b, c), (c, a)] {
                if !edges.insert(edge) {
                    return None;
                }
            }
            triangles.push(corners);
        }
        let shut = edges.iter().all(|&(a, b)| edges.contains(&(b, a)));
        (shut && !triangles.is_empty()).then_some(Self {
            vertices,
            triangles,
        })
    }

    /// The solid where `transform` puts it, from the symbol's coordinates into the model's.
    pub fn placed(&self, transform: &InstanceTransform) -> Self {
        let [x, y, z] = transform.axes;
        let place = |vertex: &[f64; 3]| {
            [0, 1, 2].map(|axis| {
                transform.origin[axis]
                    + vertex[0] * x[axis]
                    + vertex[1] * y[axis]
                    + vertex[2] * z[axis]
            })
        };
        Self {
            vertices: self.vertices.iter().map(place).collect(),
            triangles: self.triangles.clone(),
        }
    }
}

/// What [`instance_cuts_and_symbols`] reads of each instance, by ElementId.
#[derive(Debug, Default)]
pub struct InstanceCuts {
    /// The cut loop of the symbol that draws the instance.
    pub loops: BTreeMap<u64, CutLoop>,
    /// The instances whose symbol cuts no loop at all.
    pub uncut: BTreeSet<u64>,
    /// The symbol that draws each instance.
    pub drawn_by: BTreeMap<u64, u64>,
    /// The element hosting each instance.
    pub hosts: BTreeMap<u64, u64>,
    /// The extents of the solid an instance's symbol cuts where it cuts no
    /// loop.
    pub solids: BTreeMap<u64, CutSolidSize>,
    /// Those solids themselves where their faces close them, by the symbol that cuts them.
    pub symbol_solids: BTreeMap<u64, CutSolid>,
    /// `m_flippedX` and `m_flippedY` of the instance's current record: its
    /// hand flip and facing flip (RE-343).
    pub flips: BTreeMap<u64, [bool; 2]>,
    /// The instance's transform, `InstanceInfo.m_Trf`: the rotation
    /// `m_3x3` applied to the symbol's coordinates, then `m_or` added
    /// (RE-450).
    pub transforms: BTreeMap<u64, InstanceTransform>,
}

/// The transform an `InstanceInfo` object's `m_Trf` holds: its axes the
/// columns of `m_3x3` and its origin `m_or`, every value finite (RE-450).
fn instance_info_transform(info: &crate::graph_value::Fv) -> Option<InstanceTransform> {
    let rows = info.pointer("/m_Trf/m_3x3")?.as_array()?;
    let [r0, r1, r2] = rows else {
        return None;
    };
    let rows = [finite_triple(r0)?, finite_triple(r1)?, finite_triple(r2)?];
    let origin = info.pointer("/m_Trf/m_or").and_then(finite_triple)?;
    let column = |j: usize| [rows[0][j], rows[1][j], rows[2][j]];
    Some(InstanceTransform {
        axes: [column(0), column(1), column(2)],
        origin,
    })
}

/// The element hosting each of `instances`: the first `m_hostId` of its
/// native record, read on Revit 2015 to 2027 and in either shape the schema
/// saves an ElementId, `{"m_id":{"m_id64":n}}` from 2024 and the 4-byte
/// `{"m_id":{"m_id":n}}` before (RE-280, RE-448). [`instance_cuts_and_symbols`]
/// reads the same member (RE-245).
pub fn instance_hosts(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, u64>> {
    let mut hosts = BTreeMap::new();
    if instances.is_empty() {
        return Ok(hosts);
    }
    let options = native_document::Options {
        selected_ids: instances.clone(),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if !instances.contains(&id) {
            return Ok(());
        }
        if let Some(host) = graph.objects.iter().find_map(|object| {
            object
                .fields
                .get("m_hostId")
                .and_then(identifier_i64)
                .and_then(|host| u64::try_from(host).ok())
        }) {
            hosts.insert(id, host);
        }
        Ok(())
    })?;
    Ok(hosts)
}

/// [`instance_cut_loops_and_uncut`], and the symbol that draws each of
/// `instances` (its `InstanceInfo.m_symbolId`), read in the same pass:
/// the type where the instance's own parameters change nothing, else the
/// symbol its parameters make; the element hosting it, the `m_hostId`
/// its current record names (RE-245); and, where the symbol cuts no loop,
/// the extents of the solid it cuts (RE-225); and the hand flip and facing
/// flip its current record holds (`m_flippedX` and `m_flippedY`, RE-343);
/// and its transform (`InstanceInfo.m_Trf`, RE-450). Records are read on
/// Revit 2015 to 2027, an ElementId in either shape the schema saves it
/// (RE-280).
pub fn instance_cuts_and_symbols(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<InstanceCuts> {
    if instances.is_empty() {
        return Ok(InstanceCuts::default());
    }
    let mut flips: BTreeMap<u64, [bool; 2]> = BTreeMap::new();
    let mut transforms: BTreeMap<u64, InstanceTransform> = BTreeMap::new();
    let mut solids: BTreeMap<u64, CutSolidSize> = BTreeMap::new();
    let mut symbol_solids: BTreeMap<u64, CutSolid> = BTreeMap::new();
    let mut drawn_by: BTreeMap<u64, u64> = BTreeMap::new();
    let mut hosts: BTreeMap<u64, u64> = BTreeMap::new();
    let mut loops: BTreeMap<u64, CutLoop> = BTreeMap::new();
    let mut uncut_symbols: BTreeSet<u64> = BTreeSet::new();
    let options = native_document::Options {
        selected_ids: instances.clone(),
        selected_classes: BTreeSet::from(["FamilySymbol".to_string()]),
        value_source: Some("native_opening"),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if record.class_name.as_deref() == Some("FamilySymbol") {
            if let Some(cut) = cut_loop(graph) {
                loops.insert(id, cut);
            } else if graph
                .objects
                .first()
                .and_then(|root| root.fields.get("m_pCutLoops"))
                .and_then(crate::graph_value::Fv::as_array)
                .is_some_and(|items| items.is_empty())
            {
                uncut_symbols.insert(id);
                if let Some(solid) = cut_solid(graph) {
                    if let Some(size) = cut_solid_size(&solid.vertices) {
                        solids.insert(id, size);
                        symbol_solids.extend(solid.closed().map(|solid| (id, solid)));
                    }
                }
            }
        } else if instances.contains(&id) {
            let info = graph
                .objects
                .iter()
                .find(|object| object.class_name == "InstanceInfo");
            if let Some(transform) = info.and_then(|object| instance_info_transform(&object.fields))
            {
                transforms.insert(id, transform);
            }
            if let Some(symbol) = info
                .and_then(|object| object.fields.get("m_symbolId"))
                .and_then(identifier_i64)
                .and_then(|symbol| u64::try_from(symbol).ok())
            {
                drawn_by.insert(id, symbol);
            }
            if let Some(host) = graph
                .objects
                .iter()
                .find_map(|object| object.fields.get("m_hostId").and_then(identifier_i64))
                .and_then(|host| u64::try_from(host).ok())
            {
                hosts.insert(id, host);
            }
            if let Some(root) = graph
                .objects
                .first()
                .filter(|_| record.class_name.as_deref() == Some("FamilyInstance"))
            {
                let flag = |name: &str| {
                    root.fields
                        .get(name)
                        .and_then(crate::graph_value::Fv::as_bool)
                };
                if let Some((x, y)) = flag("m_flippedX").zip(flag("m_flippedY")) {
                    flips.insert(id, [x, y]);
                }
            }
        }
        Ok(())
    })?;
    let uncut = drawn_by
        .iter()
        .filter(|(_, symbol)| uncut_symbols.contains(symbol))
        .map(|(instance, _)| *instance)
        .collect();
    let loops = drawn_by
        .iter()
        .filter_map(|(instance, symbol)| Some((*instance, *loops.get(symbol)?)))
        .collect();
    let solids = drawn_by
        .iter()
        .filter_map(|(instance, symbol)| Some((*instance, *solids.get(symbol)?)))
        .collect();
    let drawing: BTreeSet<u64> = drawn_by.values().copied().collect();
    symbol_solids.retain(|symbol, _| drawing.contains(symbol));
    Ok(InstanceCuts {
        loops,
        uncut,
        drawn_by,
        hosts,
        solids,
        symbol_solids,
        flips,
        transforms,
    })
}

/// The category of the lines in a symbol's saved graphics that belong to no
/// category: the edges of the boxes that bound its forms (RE-318).
const WIRE_CATEGORY: i64 = -1;

/// The visibility bits of a graphics node's `m_GInfo.m_flags`; a node with
/// any of them set is hidden or drawn in a special mode.
const VISIBILITY_FLAG_BITS: u64 = 0x1e0;

/// The extent along X of the lines of no category in the saved graphics of
/// each of `symbols` (FamilySymbol ElementIds), in the symbol's own frame,
/// feet (RE-318). Those lines are the edges of the boxes that bound the
/// symbol's forms, the hidden forms among them, and their extent along X is
/// the `OverallWidth` Revit's export writes for the door or window the
/// symbol draws (revit-ifc's `GetDoorWindowDimensionFromSymbol` takes it
/// from `ExporterIFCUtils.GetMinSymbolWidth`, CLEANROOM.md source 5): on the
/// BIM4LCA office all 537 doors and windows Revit sizes at as built and 533
/// at building permit, where the surfaces and the record box each miss
/// some. Only lines whose visibility bits are clear count. A symbol whose
/// graphics hold an instance or a component reference, whose lines would
/// sit in another frame, one with none of those lines or with an extent that
/// is not finite and positive, and one read twice with different extents, is
/// left out: its door or window keeps the width it had. The reader walks the
/// graph's object list once, which the native record path bounds
/// ([`native_document::Options::max_graph_objects`]), and takes no value from
/// the file without checking it. Errs where the native record path does not
/// read the file's release.
pub fn symbol_wire_widths(
    rf: &mut RevitFile,
    symbols: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, f64>> {
    if symbols.is_empty() {
        return Ok(BTreeMap::new());
    }
    // A symbol read twice with different extents is left out.
    let mut widths: BTreeMap<u64, Option<f64>> = BTreeMap::new();
    let options = native_document::Options {
        selected_ids: symbols.clone(),
        channels: BTreeSet::from([103]),
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        if graph
            .objects
            .iter()
            .any(|object| matches!(object.class_name.as_str(), "GInstance" | "GComponentRef"))
        {
            return Ok(());
        }
        let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
        for object in graph
            .objects
            .iter()
            .filter(|object| object.class_name == "GLine")
        {
            let fields = &object.fields;
            let category = fields
                .pointer("/m_GInfo/m_categoryId/m_id/m_id64")
                .and_then(crate::graph_value::Fv::as_i64);
            let visible = fields
                .pointer("/m_GInfo/m_flags")
                .and_then(crate::graph_value::Fv::as_u64)
                .is_some_and(|flags| flags & VISIBILITY_FLAG_BITS == 0);
            if category != Some(WIRE_CATEGORY) || !visible {
                continue;
            }
            let (Some(origin), Some(direction), Some(ends)) = (
                fields.get("m_origin").and_then(finite_triple),
                fields.get("m_dirVec").and_then(finite_triple),
                point2(fields.get("m_endParams")),
            ) else {
                continue;
            };
            for t in ends {
                let x = origin[0] + direction[0] * t;
                low = low.min(x);
                high = high.max(x);
            }
        }
        if low.is_finite() && high.is_finite() && high > low {
            let width = high - low;
            widths
                .entry(record.identity.element_id)
                .and_modify(|seen| {
                    if seen.is_some_and(|seen| (seen - width).abs() > JOIN_TOLERANCE_FEET) {
                        *seen = None;
                    }
                })
                .or_insert(Some(width));
        }
        Ok(())
    })?;
    Ok(widths
        .into_iter()
        .filter_map(|(symbol, width)| Some((symbol, width?)))
        .collect())
}

/// A family instance hosted on a face of another element through a
/// sketch plane, and the solid the symbol that draws it cuts (#824).
#[derive(Debug, Clone, PartialEq)]
pub struct HostedCut {
    /// The instance's ElementId.
    pub instance: u64,
    /// The element whose face its sketch plane lies on.
    pub host: u64,
    /// The vertices of the cut solid's bounded faces, in the symbol's
    /// coordinates, feet.
    pub vertices: Vec<[f64; 3]>,
}

/// The bounded faces of the solid a `FamilySymbol` graph
/// cuts where it cuts no loop: the `Geometry` objects its `m_complexCutGeoms`
/// names (RE-225). A face with no boundary (an unbounded plane) adds
/// nothing; one that does not mesh leaves the symbol with none.
fn cut_solid(graph: &crate::native_parameters::ObjectGraph) -> Option<CutSolid> {
    let root = graph.objects.first()?;
    if !root.fields.get("m_pCutLoops")?.as_array()?.is_empty() {
        return None;
    }
    let mut found = CutSolid::default();
    for solid in root.fields.get("m_complexCutGeoms")?.as_array()? {
        let index = pointer(graph, 0, solid).ok()??;
        let geometry = graph.objects.get(index)?;
        if geometry.class_name != "Geometry" {
            return None;
        }
        for face in geometry.fields.get("m_pFaces")?.as_array()? {
            let face = pointer(graph, index, face).ok()??;
            if let Some(mesh) = crate::native_saved_mesh::face(graph, face).ok()? {
                let first = u32::try_from(found.vertices.len()).ok()?;
                let moved = |corner: u32| corner.checked_add(first);
                for [a, b, c] in mesh.triangles {
                    found.triangles.push([moved(a)?, moved(b)?, moved(c)?]);
                }
                found.vertices.extend(mesh.vertices);
            }
        }
    }
    (!found.vertices.is_empty()).then_some(found)
}

/// For each of `instances` (family instances' ElementIds) whose `m_hostId`
/// is a `SketchPlane` lying on a face of another element (the plane's
/// `GeomOnPlaneRef.m_geomRef.m_elemId`), and whose symbol (its
/// `InstanceInfo.m_symbolId`) cuts a solid rather than a loop, that element
/// and the solid's vertices (#824): the BIM4LCA office's four roof hatches,
/// on roof 2991742, each cutting a 600 mm square through it. Two passes:
/// the instances, then the planes and symbols they name.
pub fn face_hosted_cuts(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<Vec<HostedCut>> {
    if instances.is_empty() {
        return Ok(Vec::new());
    }
    let mut named: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    let options = native_document::Options {
        selected_ids: instances.clone(),
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let plane = graph
            .objects
            .first()
            .and_then(|root| root.fields.get("m_hostId"))
            .and_then(element_id);
        let symbol = graph
            .objects
            .iter()
            .find(|object| object.class_name == "InstanceInfo")
            .and_then(|object| object.fields.get("m_symbolId"))
            .and_then(element_id);
        if let (Some(plane), Some(symbol)) = (plane, symbol) {
            named.insert(record.identity.element_id, (plane, symbol));
        }
        Ok(())
    })?;
    if named.is_empty() {
        return Ok(Vec::new());
    }
    let mut hosts: BTreeMap<u64, u64> = BTreeMap::new();
    let mut solids: BTreeMap<u64, Vec<[f64; 3]>> = BTreeMap::new();
    let options = native_document::Options {
        selected_ids: named
            .values()
            .flat_map(|(plane, symbol)| [*plane, *symbol])
            .collect(),
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match record.class_name.as_deref() {
            Some("SketchPlane") => {
                if let Some(host) = graph
                    .objects
                    .iter()
                    .find(|object| object.class_name == "GeomOnPlaneRef")
                    .and_then(|object| object.fields.pointer("/m_geomRef/m_elemId"))
                    .and_then(element_id)
                {
                    hosts.insert(id, host);
                }
            }
            Some("FamilySymbol") => {
                if let Some(solid) = cut_solid(graph) {
                    solids.insert(id, solid.vertices);
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(named
        .into_iter()
        .filter_map(|(instance, (plane, symbol))| {
            Some(HostedCut {
                instance,
                host: *hosts.get(&plane)?,
                vertices: solids.get(&symbol)?.clone(),
            })
        })
        .collect())
}
