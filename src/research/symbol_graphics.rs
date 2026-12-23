//! A family symbol's saved graphics as a sheet printer reads them (#2288).
//!
//! Each family type's flip variant (the symbol a family instance's
//! `InstanceInfo.m_symbolId` names) has a channel-103 record holding the
//! graphics Revit last regenerated for it: a tree of `GElement`, `GGroup` and
//! `GFilter` nodes over curves (`GLine`, `GArc`, `GEllipse`), solids
//! (`Geometry`: B-rep faces) and nested family instances (`GInstance`). This
//! module reads one symbol's tree into flat arrays, in the symbol's own
//! frame, with nothing settled that depends on the view:
//!
//! - every curve as points, every solid as triangles grouped by face;
//! - each primitive's graphics style (`m_GInfo.m_categoryId`, a `GStyleElem`
//!   id, which gives its subcategory) and `m_GInfo.m_flags`;
//! - the chain of `GFilter` conditions on its way, as stored (`GConditionDir`,
//!   `GConditionInt`, `GConditionCut` and any other), kept for the caller to
//!   test against a view, not tested here;
//! - a nested family instance as its symbol's id and transform, not its
//!   graphics, so a symbol many others place is read once. An embedded
//!   symbol (`m_oEmbeddedSymbolGRep`) has no id of its own: its graphics are
//!   read in place, through its transform.
//!
//! The walk is the one the sheet printer `rvt-prt` makes over the same
//! records, and #2288 checks the two agree primitive by primitive. A solid's
//! faces are tessellated by [`native_saved_mesh::face`], this crate's own,
//! so its triangles are not `rvt-prt`'s; what is compared for a solid is its
//! faces and their area.
//!
//! ## What is measured
//!
//! On Snowdon Towers' seven Revit 2025 models, the 2,089 symbols `rvt-prt`
//! places, nested symbols expanded in place: every curve's points (79,056),
//! graphics style, flags, not-printed branch and condition chain are
//! `rvt-prt`'s, and so are the primitives' kinds and order, but in 8 symbols
//! whose one solid has a single `HermiteSurf` face neither reads (this
//! reader keeps it with no triangles). Of 11,296 solids, 8,739 have
//! `rvt-prt`'s area to 1e-6 and 2,167 to 1%. The other 390 differ by face:
//! - `rvt-prt` evaluates a cone at `v` along the axis, where `v` is the slant
//!   length (RE-311), so its cones and the flat faces they bound are larger
//!   by `1 / cos` of the half angle;
//! - `rvt-prt` gives no triangles for a revolved face with no edge loop (a
//!   sphere's halves) and for some ruled and flat faces;
//! - this crate tessellates a small cylinder or revolved face more coarsely
//!   (a chord error of 0.001 ft) than `rvt-prt` (every pi/32), up to 3% less
//!   area on a 1/2-inch radius, and the flat faces those bound follow;
//! - 43 faces (27 on Facades) this crate does not tessellate.
//!
//! Prior work: RvtIO's `GRepParserV2.cs` and `docs/printing.md`
//! (IOExtend/RvtIO, MIT, at `6176a104`) read the same tree for printing.
//! This reader was not compared with it.
//!
//! Research API, behind `unstable-research`, outside the semver promise.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{self, Options};
use crate::native_parameters::ObjectGraph;
use crate::native_saved_mesh;
use anyhow::Result;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The parameter step a circular or elliptical curve is sampled at, in
/// radians: `rvt-prt`'s, so the two give the same points.
pub const CURVE_STEP: f64 = std::f64::consts::PI / 32.0;
/// `m_GInfo.m_flags` of a bounded arc or ellipse; one without it is a whole
/// turn from its first parameter.
pub const BOUNDED_CURVE: u64 = 0x100_0000;
/// `m_GInfo.m_flags` bit that, on a `GGroup` or `GFilter`, marks a branch
/// Revit does not print (a door's opening outline, reference lines,
/// silhouettes cached for one view: `rvt-prt`'s reading).
pub const NOT_PRINTED_BRANCH: u64 = 0x20;
/// The nesting a walk follows before it stops, as `rvt-prt`'s.
const MAX_DEPTH: usize = 64;

/// Row-major 4x4 affine transform, column vectors, feet.
pub type Transform = [[f64; 4]; 4];
const IDENTITY: Transform = [
    [1., 0., 0., 0.],
    [0., 1., 0., 0.],
    [0., 0., 1., 0.],
    [0., 0., 0., 1.],
];

/// One symbol's saved graphics.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SymbolGraphics {
    /// Every curve's points, in the symbol's frame, feet.
    pub points: Vec<[f64; 3]>,
    /// Every solid's vertices, in the symbol's frame, feet.
    pub vertices: Vec<[f64; 3]>,
    /// Every solid's triangles, indices into [`Self::vertices`].
    pub triangles: Vec<[u32; 3]>,
    /// Every solid's faces: each a run of [`Self::triangles`].
    pub faces: Vec<Face>,
    /// Every filter condition met on the walk, once each.
    pub conditions: Vec<Condition>,
    /// Condition chains, indices into [`Self::conditions`] from the root
    /// outward; chain 0 is the empty one.
    pub chains: Vec<Vec<u32>>,
    /// The primitives in the order the tree holds them.
    pub primitives: Vec<Primitive>,
    /// `Geometry` objects with no face, which are not primitives: Snowdon
    /// Towers HVAC's symbols hold one each.
    pub empty_solids: usize,
    /// Leaves of a class the walk does not read, by class, and how many.
    pub unread: BTreeMap<String, usize>,
    /// What could not be read, with the object it was at.
    pub diagnostics: Vec<String>,
}

/// A solid's face: its triangles `triangles[0]..triangles[1]`.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Face {
    /// The `Face` object's index in the symbol's graph.
    pub object_index: usize,
    pub triangles: [u32; 2],
}

/// What a primitive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrimitiveKind {
    Line,
    Arc,
    Ellipse,
    Solid,
    Instance,
}

/// One primitive and its runs of the flat arrays.
#[derive(Debug, Clone, Serialize)]
pub struct Primitive {
    pub kind: PrimitiveKind,
    /// The object's index in the symbol's graph (in the embedded symbol's,
    /// where [`Self::embedded`]).
    pub object_index: usize,
    /// `m_GInfo.m_categoryId`: the graphics style (`GStyleElem`) it is drawn
    /// in. `None` where the id is negative or not stored.
    pub style: Option<u64>,
    /// `m_GInfo.m_flags`.
    pub flags: u64,
    /// Whether a `GGroup` or `GFilter` on its way has [`NOT_PRINTED_BRANCH`].
    pub not_printed_branch: bool,
    /// Whether it lies in an embedded symbol's graphics.
    pub embedded: bool,
    /// Index into [`SymbolGraphics::chains`].
    pub chain: u32,
    /// A curve's run of [`SymbolGraphics::points`], `start..end`.
    pub points: [u32; 2],
    /// A solid's run of [`SymbolGraphics::faces`], `start..end`.
    pub faces: [u32; 2],
    /// A solid's faces that gave no triangles.
    pub faces_unread: u32,
    /// A nested instance: its symbol and its placement in this symbol's
    /// frame.
    pub instance: Option<NestedInstance>,
    /// An arc's circle and the axes its parameter turns from, which its
    /// points don't tell (RE-542).
    pub arc: Option<Arc>,
}

/// The circle an arc lies on, in the symbol's frame:
/// `center + radius cos t x + radius sin t y`, for `t` in `range`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Arc {
    pub center: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub radius: f64,
    /// `m_endParams`; a whole circle's are as stored.
    pub range: [f64; 2],
}

/// A nested family instance.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct NestedInstance {
    /// `InstanceInfo.m_symbolId`.
    pub symbol: u64,
    /// `InstanceInfo.m_Trf` (`m_3x3` rows, `m_or`), after any embedded
    /// symbol's transform on its way.
    pub transform: Transform,
}

/// A `GFilter` condition, as stored. Fields the class does not hold are
/// `None`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Condition {
    /// `GConditionDir`, `GConditionInt`, `GConditionCut` or another class.
    pub class: String,
    /// `m_comp`.
    pub comparison: Option<i64>,
    /// `m_negateDirCondition`.
    pub negate: bool,
    /// `m_dir`.
    pub direction: Option<[f64; 3]>,
    /// `GConditionInt`'s `m_param` (3: the view's detail level) and
    /// `m_value`.
    pub parameter: Option<i64>,
    pub value: Option<i64>,
    /// `GConditionCut`'s `m_rangeLo` and `m_rangeHi`.
    pub range: Option<[f64; 2]>,
}

/// Read the saved graphics of `symbols`, and of every symbol they nest,
/// from `file`'s channel-103 records. A symbol with no record, or whose
/// record does not decode, is absent from the result.
pub fn read(
    file: &mut RevitFile,
    symbols: &BTreeSet<u64>,
) -> Result<BTreeMap<u64, SymbolGraphics>> {
    let mut out = BTreeMap::new();
    let mut tried = BTreeSet::new();
    let mut wanted: BTreeSet<u64> = symbols.clone();
    // Each pass reads the symbols the last one found nested; nesting is a few
    // levels deep.
    while !wanted.is_empty() {
        tried.extend(wanted.iter().copied());
        let options = Options {
            selected_ids: wanted.clone(),
            channels: BTreeSet::from([103]),
            max_graph_values: 1_000_000,
            max_graph_objects: 1_000_000,
            ..Options::default()
        };
        native_document::extract_graphs(file, &options, |record| {
            if let Some(graph) = record.graph.as_ref() {
                out.insert(record.identity.element_id, decode(graph));
            }
            Ok(())
        })?;
        wanted = out
            .values()
            .flat_map(|symbol| symbol.primitives.iter())
            .filter_map(|primitive| primitive.instance.map(|instance| instance.symbol))
            .filter(|symbol| !tried.contains(symbol))
            .collect();
    }
    Ok(out)
}

/// Every `FamilyInstance` of `file` whose saved graphics name its symbol:
/// `{instance id: (symbol id, placement in the model)}`, from each
/// instance's channel-103 `GInstance` and its `InstanceInfo` (`m_symbolId`,
/// `m_Trf`). A host-cut family with shared nested families holds
/// `InstanceInfo` objects naming those elements before its own, so the
/// `GInstance`'s own is taken where it names one, as `rvt-prt` does.
pub fn placements(file: &mut RevitFile) -> Result<BTreeMap<u64, (u64, Transform)>> {
    let mut instances = BTreeSet::new();
    let list = Options {
        selected_classes: BTreeSet::from(["FamilyInstance".to_string()]),
        graph_classes: Some(BTreeSet::new()),
        ..Options::default()
    };
    native_document::extract_graphs(file, &list, |record| {
        instances.insert(record.identity.element_id);
        Ok(())
    })?;
    let mut out = BTreeMap::new();
    if instances.is_empty() {
        return Ok(out);
    }
    let options = Options {
        selected_ids: instances,
        channels: BTreeSet::from([103]),
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    native_document::extract_graphs(file, &options, |record| {
        if let Some(placed) = record.graph.as_ref().and_then(instance_symbol) {
            out.insert(record.identity.element_id, placed);
        }
        Ok(())
    })?;
    Ok(out)
}

/// The symbol and placement an instance's channel-103 graph names: its
/// first `GInstance`'s `InstanceInfo`, else the graph's first
/// `InstanceInfo`.
pub fn instance_symbol(graph: &ObjectGraph) -> Option<(u64, Transform)> {
    let read = |index: usize| {
        let fields = &graph.objects[index].fields;
        Some((id(&fields["m_symbolId"])?, transform(&fields["m_Trf"])?))
    };
    if let Some(index) = graph
        .objects
        .iter()
        .position(|object| object.class_name == "GInstance")
    {
        let field = &graph.objects[index].fields["m_instanceInfo"];
        let pointer = field
            .as_array()
            .and_then(|items| items.first())
            .unwrap_or(field);
        if let Ok(Some(info)) = native_saved_mesh::pointer(graph, index, pointer) {
            if graph.objects[info].class_name == "InstanceInfo" {
                return read(info);
            }
        }
    }
    let info = graph
        .objects
        .iter()
        .position(|object| object.class_name == "InstanceInfo")?;
    read(info)
}

/// Decode one symbol's channel-103 graph.
pub fn decode(graph: &ObjectGraph) -> SymbolGraphics {
    let mut walk = Walk {
        graph,
        out: SymbolGraphics {
            chains: vec![Vec::new()],
            ..SymbolGraphics::default()
        },
        conditions: HashMap::new(),
        chains: HashMap::from([(Vec::new(), 0)]),
        walked: HashSet::new(),
    };
    if !graph.objects.is_empty() {
        walk.visit(0, &[], IDENTITY, 0, false, false);
    }
    walk.out
}

struct Walk<'a> {
    graph: &'a ObjectGraph,
    out: SymbolGraphics,
    /// Condition objects already in `out.conditions`, by object index.
    conditions: HashMap<usize, u32>,
    chains: HashMap<Vec<u32>, u32>,
    /// Objects already walked. Each is drawn once, where it is first met: a damaged file
    /// may name one from many others, and its drawing would then never end.
    walked: HashSet<usize>,
}

impl Walk<'_> {
    fn note(&mut self, index: usize, message: impl std::fmt::Display) {
        self.out
            .diagnostics
            .push(format!("object {index}: {message}"));
    }

    /// The objects a pointer field (one pointer or a list) names; a null
    /// pointer names none.
    fn targets(&mut self, index: usize, field: &str) -> Vec<usize> {
        let value = &self.graph.objects[index].fields[field];
        let pointers: Vec<&Fv> = match value.as_array() {
            Some(items) => items.iter().collect(),
            None if value.is_null() => Vec::new(),
            None => vec![value],
        };
        let mut out = Vec::new();
        for pointer in pointers {
            match native_saved_mesh::pointer(self.graph, index, pointer) {
                Ok(Some(target)) => out.push(target),
                Ok(None) => {}
                Err(error) => self.note(index, format!("{field}: {error}")),
            }
        }
        out
    }

    fn chain(&mut self, chain: &[u32]) -> u32 {
        if let Some(&id) = self.chains.get(chain) {
            return id;
        }
        let id = self.out.chains.len() as u32;
        self.out.chains.push(chain.to_vec());
        self.chains.insert(chain.to_vec(), id);
        id
    }

    fn condition(&mut self, index: usize) -> u32 {
        if let Some(&id) = self.conditions.get(&index) {
            return id;
        }
        let object = &self.graph.objects[index];
        let f = &object.fields;
        let range = match (f["m_rangeLo"].as_f64(), f["m_rangeHi"].as_f64()) {
            (Some(lo), Some(hi)) => Some([lo, hi]),
            _ => None,
        };
        let condition = Condition {
            class: object.class_name.clone(),
            comparison: f["m_comp"].as_i64(),
            negate: f["m_negateDirCondition"].as_bool().unwrap_or(false),
            direction: vector(&f["m_dir"]),
            parameter: f["m_param"].as_i64(),
            value: f["m_value"].as_i64(),
            range,
        };
        let id = self.out.conditions.len() as u32;
        self.out.conditions.push(condition);
        self.conditions.insert(index, id);
        id
    }

    fn visit(
        &mut self,
        index: usize,
        chain: &[u32],
        matrix: Transform,
        depth: usize,
        not_printed: bool,
        embedded: bool,
    ) {
        if depth > MAX_DEPTH {
            self.note(index, "nesting limit");
            return;
        }
        if !self.walked.insert(index) {
            self.note(index, "met again");
            return;
        }
        let object = &self.graph.objects[index];
        let class = object.class_name.as_str();
        let flags = object.fields["m_GInfo"]["m_flags"].as_u64().unwrap_or(0);
        let not_printed = not_printed
            || (matches!(class, "GGroup" | "GFilter") && flags & NOT_PRINTED_BRANCH != 0);
        let mut chain = chain.to_vec();
        match class {
            "GFilter" => {
                for condition in self.targets(index, "m_oConditions") {
                    let id = self.condition(condition);
                    chain.push(id);
                }
            }
            "GLine" | "GArc" | "GEllipse" => {
                self.curve(index, &chain, matrix, not_printed, embedded);
                return;
            }
            "Geometry" => {
                self.solid(index, &chain, matrix, not_printed, embedded);
                return;
            }
            "GInstance" => {
                self.instance(index, &chain, matrix, depth, not_printed, embedded);
                return;
            }
            _ => {}
        }
        let children = if object.fields["m_subNodes"].is_null() {
            if !matches!(class, "GElement" | "GGroup" | "GFilter") {
                *self.out.unread.entry(class.to_string()).or_default() += 1;
            }
            Vec::new()
        } else {
            self.targets(index, "m_subNodes")
        };
        for child in children {
            self.visit(child, &chain, matrix, depth + 1, not_printed, embedded);
        }
    }

    fn primitive(
        &mut self,
        kind: PrimitiveKind,
        index: usize,
        chain: &[u32],
        not_printed: bool,
        embedded: bool,
    ) -> Primitive {
        let info = &self.graph.objects[index].fields["m_GInfo"];
        Primitive {
            kind,
            object_index: index,
            style: id(&info["m_categoryId"]),
            flags: info["m_flags"].as_u64().unwrap_or(0),
            not_printed_branch: not_printed,
            embedded,
            chain: self.chain(chain),
            points: [0, 0],
            faces: [0, 0],
            faces_unread: 0,
            instance: None,
            arc: None,
        }
    }

    fn curve(
        &mut self,
        index: usize,
        chain: &[u32],
        matrix: Transform,
        not_printed: bool,
        embedded: bool,
    ) {
        let object = &self.graph.objects[index];
        let (kind, points) = match curve_points(&object.class_name, &object.fields) {
            Some(read) => read,
            None => {
                self.note(index, format!("{} not read", object.class_name));
                return;
            }
        };
        let start = self.out.points.len() as u32;
        self.out
            .points
            .extend(points.into_iter().map(|p| apply(&matrix, p)));
        let mut primitive = self.primitive(kind, index, chain, not_printed, embedded);
        primitive.points = [start, self.out.points.len() as u32];
        if kind == PrimitiveKind::Arc {
            primitive.arc = arc(&self.graph.objects[index].fields, &matrix);
        }
        self.out.primitives.push(primitive);
    }

    fn solid(
        &mut self,
        index: usize,
        chain: &[u32],
        matrix: Transform,
        not_printed: bool,
        embedded: bool,
    ) {
        let first_face = self.out.faces.len() as u32;
        let mut unread = 0;
        let faces = self.targets(index, "m_pFaces");
        if faces.is_empty() {
            self.out.empty_solids += 1;
            return;
        }
        for face in faces {
            match native_saved_mesh::face(self.graph, face) {
                Ok(Some(mesh)) if !mesh.triangles.is_empty() => {
                    let base = self.out.vertices.len() as u32;
                    let start = self.out.triangles.len() as u32;
                    self.out
                        .vertices
                        .extend(mesh.vertices.iter().map(|p| apply(&matrix, *p)));
                    self.out.triangles.extend(
                        mesh.triangles
                            .iter()
                            .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
                    );
                    self.out.faces.push(Face {
                        object_index: face,
                        triangles: [start, self.out.triangles.len() as u32],
                    });
                }
                Ok(_) => unread += 1,
                Err(error) => {
                    unread += 1;
                    self.note(face, format!("face: {error}"));
                }
            }
        }
        let mut primitive =
            self.primitive(PrimitiveKind::Solid, index, chain, not_printed, embedded);
        primitive.faces = [first_face, self.out.faces.len() as u32];
        primitive.faces_unread = unread;
        self.out.primitives.push(primitive);
    }

    fn instance(
        &mut self,
        index: usize,
        chain: &[u32],
        matrix: Transform,
        depth: usize,
        not_printed: bool,
        embedded: bool,
    ) {
        let Some(&info) = self.targets(index, "m_instanceInfo").first() else {
            self.note(index, "instance with no InstanceInfo");
            return;
        };
        let fields = &self.graph.objects[info].fields;
        let Some(placed) = transform(&fields["m_Trf"]) else {
            self.note(info, "InstanceInfo.m_Trf not read");
            return;
        };
        let symbol = id(&fields["m_symbolId"]);
        let matrix = multiply(&matrix, &placed);
        if let Some(&root) = self.targets(index, "m_oEmbeddedSymbolGRep").first() {
            self.visit(root, chain, matrix, depth + 1, not_printed, true);
            return;
        }
        let Some(symbol) = symbol else {
            self.note(info, "InstanceInfo.m_symbolId not read");
            return;
        };
        let mut primitive =
            self.primitive(PrimitiveKind::Instance, index, chain, not_printed, embedded);
        primitive.instance = Some(NestedInstance {
            symbol,
            transform: matrix,
        });
        self.out.primitives.push(primitive);
    }
}

/// A curve's points in its own frame: a line's two ends, an arc or ellipse
/// sampled every [`CURVE_STEP`] of its parameter (a whole turn where it is
/// not bounded). `None` where a field is missing or the range is empty.
fn curve_points(class: &str, f: &Fv) -> Option<(PrimitiveKind, Vec<[f64; 3]>)> {
    let ends = f["m_endParams"].as_array()?;
    let (t0, t1) = (ends.first()?.as_f64()?, ends.get(1)?.as_f64()?);
    if !(t0.is_finite() && t1.is_finite()) {
        return None;
    }
    if class == "GLine" {
        let o = vector(&f["m_origin"])?;
        let d = vector(&f["m_dirVec"])?;
        let at = |t: f64| [o[0] + t * d[0], o[1] + t * d[1], o[2] + t * d[2]];
        return Some((PrimitiveKind::Line, vec![at(t0), at(t1)]));
    }
    let flags = f["m_GInfo"]["m_flags"].as_u64().unwrap_or(0);
    let a0 = t0;
    let a1 = if flags & BOUNDED_CURVE == 0 {
        a0 + 2.0 * std::f64::consts::PI
    } else {
        t1
    };
    // An empty range, or one of more than a whole turn, which no curve needs and whose
    // samples would have no bound.
    if a1 <= a0 || a1 - a0 > 2.0 * std::f64::consts::PI + 1e-6 {
        return None;
    }
    let c = vector(&f["m_center"])?;
    let x = vector(&f["m_xVec"])?;
    let y = vector(&f["m_yVec"])?;
    let (kind, rx, ry) = if class == "GArc" {
        let r = f["m_radius"].as_f64()?;
        (PrimitiveKind::Arc, r, r)
    } else {
        (
            PrimitiveKind::Ellipse,
            f["m_xLen"].as_f64()?,
            f["m_yLen"].as_f64()?,
        )
    };
    let n = 2usize.max(((a1 - a0) / CURVE_STEP).ceil() as usize + 1);
    let step = (a1 - a0) / (n - 1) as f64;
    let points = (0..n)
        .map(|i| {
            let t = if i == n - 1 { a1 } else { a0 + i as f64 * step };
            let (cos, sin) = (t.cos() * rx, t.sin() * ry);
            [
                c[0] + cos * x[0] + sin * y[0],
                c[1] + cos * x[1] + sin * y[1],
                c[2] + cos * x[2] + sin * y[2],
            ]
        })
        .collect();
    Some((kind, points))
}

/// A `GArc`'s circle and axes, placed by `matrix`.
fn arc(fields: &Fv, matrix: &Transform) -> Option<Arc> {
    let ends = fields["m_endParams"].as_array()?;
    let radius = fields["m_radius"].as_f64()?;
    if !(radius.is_finite() && radius > 0.0) {
        return None;
    }
    let center = vector(&fields["m_center"])?;
    let at = apply(matrix, center);
    let turned = |axis: [f64; 3]| {
        let end = apply(
            matrix,
            [
                center[0] + axis[0],
                center[1] + axis[1],
                center[2] + axis[2],
            ],
        );
        [end[0] - at[0], end[1] - at[1], end[2] - at[2]]
    };
    Some(Arc {
        center: at,
        x: turned(vector(&fields["m_xVec"])?),
        y: turned(vector(&fields["m_yVec"])?),
        radius,
        range: [ends.first()?.as_f64()?, ends.get(1)?.as_f64()?],
    })
}

/// An `ElementId`'s value, either width; `None` where negative.
fn id(value: &Fv) -> Option<u64> {
    let inner = &value["m_id"];
    let raw = if inner["m_id64"].is_null() {
        inner["m_id"].as_i64()
    } else {
        inner["m_id64"].as_i64()
    }?;
    u64::try_from(raw).ok()
}

fn vector(value: &Fv) -> Option<[f64; 3]> {
    let items = value.as_array()?;
    if items.len() != 3 {
        return None;
    }
    let vector = [items[0].as_f64()?, items[1].as_f64()?, items[2].as_f64()?];
    vector.iter().all(|v| v.is_finite()).then_some(vector)
}

/// `m_Trf`: `m_3x3` rows and `m_or`.
pub(crate) fn transform(value: &Fv) -> Option<Transform> {
    let rows = value["m_3x3"].as_array()?;
    if rows.len() != 3 {
        return None;
    }
    let origin = vector(&value["m_or"])?;
    let mut m = IDENTITY;
    for (i, row) in rows.iter().enumerate() {
        let row = vector(row)?;
        m[i][..3].copy_from_slice(&row);
        m[i][3] = origin[i];
    }
    Some(m)
}

fn multiply(a: &Transform, b: &Transform) -> Transform {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

pub(crate) fn apply(m: &Transform, p: [f64; 3]) -> [f64; 3] {
    let mut out = [0.0; 3];
    for (i, value) in out.iter_mut().enumerate() {
        *value = m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3];
    }
    out
}
