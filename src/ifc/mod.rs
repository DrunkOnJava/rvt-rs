//! IFC4 export, and the model the glTF, plan SVG and CSV writers share.
//!
//! [`RvtDocExporter`] reads a [`RevitFile`](crate::RevitFile) into an
//! [`IfcModel`]: the project, its site, building and storeys, and the
//! elements read from the file's element records, each with the ElementId
//! Revit gives it (written as the IFC `Tag`), its class and name, and, where
//! they are read, its type object, storey, materials, property sets and
//! GlobalId. Its body, where it has one, is Revit's shape where the
//! element's data is decoded and its record's box otherwise; an element
//! whose record has no box (an Area, for one) has no body. [`write_step`] serialises the
//! model as deterministic ISO 10303-21 text, and [`gltf`], [`sheet`] and
//! [`schedule_csv`] write the same model as GLB, plan SVG and CSV.
//!
//! To build the model as `rvt-ifc` builds it (the exporter, the project phase,
//! the bodies drawn from saved graphics, Revit's property sets, the
//! base-quantity switch and the record of unread streams), call
//! [`run_export`] with [`ExportOptions`]: `rvt-ifc`, `rvt-gltf`, the Python
//! package, the viewer and `rvt-rs-mcp` all do.
//!
//! What is read on which release and input, category by category, is in
//! `docs/supported-profile.md`, and every export's diagnostics name what was
//! approximated or left out ([`RvtDocExporter::export_with_diagnostics`]).
//!
//! # Quality modes
//!
//! [`ExportQualityMode`] chooses what is written. `scaffold` writes the
//! production elements with whatever geometry is recovered,
//! `typed-no-geometry` strips the geometry, `geometry` attaches recovered
//! curves, loops, hosts and elevations, and `strict` writes what `geometry`
//! does. The export itself never rejects a model: call
//! [`ExportQualityMode::validate`] on the export's diagnostics to refuse an
//! incomplete one, as the CLI and the Python package do for `strict`. The
//! production exporter never writes `HostObjAttr` proxies;
//! [`DiagnosticRvtDocExporter`] keeps low-confidence candidates for research.
//!
//! # Library collaboration
//!
//! `IfcOpenShell` is the validation partner. Output is written in
//! IFC4 STEP (ISO 10303-21) so it interoperates directly with
//! IfcOpenShell, BlenderBIM, and the buildingSMART validator family.
//! No IfcOpenShell runtime dependency is needed — the STEP writer is
//! pure Rust.
//!
//! # Module index
//!
//! IFC4 exporter subsystem:
//!
//! | Module | What it does |
//! |---|---|
//! | [`category_map`] | Revit class → IFC4 type mapping |
//! | [`compare`] | IFC4 STEP file comparison summaries |
//! | [`entities`] | IFC4 entity taxonomy (walls, floors, doors, …) |
//! | [`export_content`] | What each quality mode writes |
//! | [`from_decoded`] | Bridge: decoded Revit elements → IfcModel |
//! | [`step_writer`] | IfcModel → ISO-10303-21 STEP text |
//!
//! The viewer's data model: Rust-side primitives a browser /
//! desktop viewer binds to:
//!
//! | Module | What it does |
//! |---|---|
//! | [`scene_graph`] | Project → storey → element tree + schedule |
//! | [`pbr`] | Revit Material → glTF PBR mapping |
//! | [`camera`] | Orbit-camera state |
//! | [`clipping`] | SectionBox + ViewMode |
//! | [`share`] | ViewerState URL-fragment decoding |
//! | [`gltf`] | glTF 2.0 GLB binary exporter |
//! | [`element_meshes`] | Each element's drawn meshes, as the glTF export draws them |
//! | [`sheet`] | 2D SVG plan view emission |
//! | [`schedule_csv`] | Element and room schedules as CSV (spreadsheets) |
//!
//! Typical viewer pipeline:
//!
//! 1. `IfcModel` produced via [`RvtDocExporter`]
//! 2. [`scene_graph::build_scene_graph`] for the navigation tree
//! 3. [`gltf::model_to_glb`] for the 3D canvas, or
//!    [`sheet::render_plan_svg`] for the 2D drawing panel
//! 4. [`scene_graph::element_info_panel`] powers click-to-inspect
// Tracker: IFC-01, M5-05, VW1-05, VW1-15, VW1-06, VW1-07, VW1-13, VW1-12, VW1-24, VW1-04, VW1-11.

use crate::Result;

pub mod body_geometry;
mod body_styles;
pub mod camera;
pub mod category_map;
pub mod clipping;
pub mod compare;
mod door_operations;
pub mod element_diff;
pub mod element_meshes;
pub mod element_provenance;
pub mod element_record_stages;
pub mod entities;
pub mod export_content;
pub mod export_decisions;
mod export_pipeline;
pub mod family_extrusions;
mod family_revolutions;
pub mod from_decoded;
pub mod gltf;
mod grids;
mod left_out;
pub mod link_merge;
mod mesh_beam_ends;
mod mesh_outlines;
mod mesh_volume;
mod mesh_wall_arcs;
mod mesh_wall_ends;
mod mesh_wall_layers;
mod mesh_wall_quantities;
mod mesh_wall_tops;
mod model_groups;
mod multistory_stairs;
mod nested_parts;
mod opening_solids;
mod opening_voids;
pub mod pbr;
mod project_names;
mod ramp_flights;
mod reinforcing_bars;
mod repeated_meshes;
pub mod revit_property_sets;
pub mod revit_set_placement;
pub mod saved_meshes;
pub mod scene_graph;
pub mod schedule_csv;
pub mod share;
mod shared_corners;
pub mod sheet;
pub mod site_footprints;
mod site_ground;
pub mod standard_property_sets;
pub mod step_writer;
mod storey_properties;
mod wall_axes;
pub mod wall_columns;
mod wall_cut_openings;

pub use export_content::{
    ELEMENT_RECORD_PROPERTY_SET, ExportContentPolicy, is_misleading_proxy_class,
};
pub use export_pipeline::{
    ExportKind, ExportNote, ExportOptions, ExportRun, SavedMeshChoice, run_export,
    run_export_with_limits, run_export_with_limits_and_control,
};
pub use from_decoded::{BuilderOptions, ElementInput, build_ifc_model};
pub use step_writer::write_step;

/// In-memory IFC model — what a successful export produces. Wire format
/// (STEP or IFC-JSON) is a separate concern handled by a serializer.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct IfcModel {
    pub project_name: Option<String>,
    pub description: Option<String>,
    pub entities: Vec<entities::IfcEntity>,
    pub classifications: Vec<entities::Classification>,
    pub units: Vec<entities::UnitAssignment>,
    /// Real building storeys derived from Revit `Level` decoders. When
    /// empty, the STEP writer falls back to a single placeholder
    /// "Level 1" storey so the spatial hierarchy is still valid
    /// IFC4. When populated, each entry emits one `IfcBuildingStorey`
    /// with the Revit level's name + elevation in metres (converted
    /// from feet at emit time).
    pub building_storeys: Vec<Storey>,
    /// Materials available for association with BuildingElements.
    /// BuildingElement.material_index points into this list.
    pub materials: Vec<MaterialInfo>,
    /// Compound material assemblies. Referenced by
    /// `BuildingElement.material_layer_set_index`. Each layer
    /// inside a set references a material in `materials` above by
    /// index, so the two lists share a namespace — a layer can't
    /// reference a material that hasn't been registered there first.
    // Tracker: IFC-28.
    pub material_layer_sets: Vec<entities::MaterialLayerSet>,
    /// Compound structural profile assignments. Referenced
    /// by `BuildingElement.material_profile_set_index`. Used for
    /// columns and beams with named cross-sections (W12x26, HSS,
    /// circular columns). Profiles reference materials in
    /// `materials` above by index.
    // Tracker: IFC-30.
    pub material_profile_sets: Vec<entities::MaterialProfileSet>,
    /// Shared geometry maps for family / type instancing.
    /// Any `BuildingElement` whose `representation_map_index` is
    /// `Some(i)` routes through `representation_maps[i]` via an
    /// `IfcMappedItem` instead of emitting its own body chain. Each
    /// map's shape is serialised once; instances add a ~4-entity
    /// mapped-item wrap. Empty `Vec` leaves writer behaviour
    /// unchanged.
    // Tracker: IFC-21.
    pub representation_maps: Vec<entities::RepresentationMap>,
    /// The GlobalIds Revit's own exporter gives the model's elements and
    /// storeys (RE-48). The writer uses them in place of generated ones.
    #[serde(default)]
    pub global_ids: RevitGlobalIds,
    /// Layered elements' layers across their thickness, by ElementId (the
    /// element's `Tag`, RE-53). The glTF export draws each layer in its
    /// material's colour.
    #[serde(default)]
    pub element_layers: std::collections::BTreeMap<u32, ElementLayers>,
    /// How each element's material layer set lies on it, by index into
    /// `entities` (RE-58). An element with a layer set and no entry here
    /// gets the IFC4 defaults.
    #[serde(default)]
    pub material_layer_usages: std::collections::BTreeMap<usize, entities::MaterialLayerSetUsage>,
    /// The materials each element's type draws its geometry in, by
    /// ElementId (RE-82).
    #[serde(default)]
    pub element_type_materials: std::collections::BTreeMap<u32, Vec<String>>,
    /// Each element's Revit type, by ElementId (RE-110). The writer types
    /// every element named `Family:Type` by an IFC type object of its type.
    #[serde(default)]
    pub element_type_ids: std::collections::BTreeMap<u32, u32>,
    /// The ElementIds of the framing elements written as `IfcMember`
    /// (#2283): the saved-mesh pass gives them a beam's quantities, in the
    /// member's set, where it would give a mullion its own.
    #[serde(default)]
    pub framing_members: std::collections::BTreeSet<u32>,
    /// The ElementIds of the stair runs whose native graph holds a sketched
    /// run cell (#2110): the type writer takes the Revit 2027 `USERDEFINED`
    /// step only for a flight type all of whose flights are such runs.
    #[serde(default)]
    pub sketched_runs: std::collections::BTreeSet<u32>,
    /// The ElementIds of the stairs with no run revit-ifc counts as a
    /// flight, every run being sketched on a path of more than one segment
    /// (#2110): the type writer takes the Revit 2027 `USERDEFINED` step for a
    /// stair type only where every stair it types is one.
    #[serde(default)]
    pub stairs_without_flights: std::collections::BTreeSet<u32>,
    /// Further property sets of each type object, by its type's ElementId:
    /// Revit's own sets of the type's parameters (RE-210,
    /// [`revit_property_sets`]). The writer adds each to the type object's
    /// `HasPropertySets`, merged into a set of the same name.
    #[serde(default)]
    pub type_property_sets: std::collections::BTreeMap<u32, Vec<entities::PropertySet>>,
    /// The standard property sets of each type object, by its type's
    /// ElementId and the STEP name of the type entity (`IFCWALLTYPE`): the
    /// common set's `FireRating` and `LoadBearing` (RE-286; no `IsExternal`,
    /// on which Revit's exporters disagree) and a stair or flight type's
    /// dimensions (RE-286). The writer adds
    /// each to the `HasPropertySets` of the type object of that type and
    /// entity.
    #[serde(default)]
    pub type_entity_sets: std::collections::BTreeMap<
        u32,
        std::collections::BTreeMap<String, Vec<entities::PropertySet>>,
    >,
    /// Material constituent sets (RE-82): an element without a layer,
    /// profile or single material gets the materials its type's geometry
    /// uses, written as IFC4 `IfcMaterialConstituentSet`, as Revit's
    /// export writes family instances.
    #[serde(default)]
    pub material_constituent_sets: Vec<entities::MaterialConstituentSet>,
    /// Openings cut to their host wall's thickness (#227), by index into
    /// `entities` of the filling door or window. A filling element with no
    /// entry gets an opening the shape of its own body.
    #[serde(default)]
    pub opening_cuts: std::collections::BTreeMap<usize, entities::OpeningCut>,
    /// The solid a door's or window's family cuts out of its wall, by index into `entities` of
    /// the door or window and in its frame: its opening's body in the IFC, in place of the box of
    /// `opening_cuts` (RE-558). An [`entities::IfcEntity::WallCutOpening`] it makes in a second
    /// wall has it too, in that wall's frame (RE-572). The glTF export still cuts the box.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub opening_solids: std::collections::BTreeMap<usize, entities::SolidShape>,
    /// Further pieces of an element of separate loops that the STEP writer
    /// puts in their element's body, one item per piece, rather than
    /// writing each as an element of its own (#823), by index into
    /// `entities`: the element, then its pieces. The pieces stay in
    /// `entities`, so the glTF export and the viewer still draw them.
    #[serde(default)]
    pub body_pieces: std::collections::BTreeMap<usize, Vec<usize>>,
    /// What each storey's Level gives beyond its name and elevation (W7,
    /// RE-275), by index into `building_storeys`: the name of its type and
    /// its `EntranceLevel` parameter.
    #[serde(default)]
    pub storey_properties: std::collections::BTreeMap<usize, entities::StoreyProperties>,
    /// Each door's and window's `OverallWidth` and `OverallHeight`, by index
    /// into `entities` (RE-93, RE-94, RE-187, RE-215, #810, RE-318). An
    /// element with no entry gets `$` for both.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub filler_sizes: std::collections::BTreeMap<usize, entities::FillerSize>,
    /// The steps of the walls' native records that write no further opening
    /// (RE-321, RE-338), by why: a rectangular wall opening, a cabinet, a
    /// door in a second wall or a curtain wall whose opening was not proven.
    /// Counted in `exported.wall_cut_openings_left_out`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub wall_cut_openings_left_out: std::collections::BTreeMap<String, usize>,
    /// The ends of walls with an edited elevation profile whose record joins
    /// walls there and that were not read, by why, where the faces read do not
    /// show the end short of or past those walls, so that the wall carries no
    /// `BodyEndRefusal` (#1410, RE-348). Counted in
    /// `exported.wall_end_reads_unmarked`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub wall_end_reads_unmarked: std::collections::BTreeMap<String, usize>,
    /// The ends of walls with an edited elevation profile that go on past it, by
    /// how the line of a sloped end, carried on to the wall's end, stands
    /// against the top of the wall's box, and the level cut-outs carried
    /// (#1473, RE-358). Counted in `exported.wall_profile_height_checks`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub wall_profile_height_checks: std::collections::BTreeMap<String, usize>,
    /// The joins between two connectors that the writer leaves out because a
    /// connector of either end is named with two partners that the two sides'
    /// lists do not settle, by why (RE-371, #1524): the partner both sides
    /// name is kept where there is exactly one, and a join is written only
    /// where each of its ends keeps the other. Counted in
    /// `exported.port_joins_left_out`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub port_joins_left_out: std::collections::BTreeMap<String, usize>,
    /// The ramps, by index in `entities`, that Revit's export writes as a
    /// container (#2007): the export gives each one `IfcRampFlight` that
    /// carries its body, after every step that sets a body.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub container_ramps: std::collections::BTreeSet<usize>,
    /// The width of each of `container_ramps` whose record holds one, feet
    /// (#2186): the export writes it as its flight's
    /// `Qto_RampFlightBaseQuantities.Width`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ramp_flight_widths: std::collections::BTreeMap<usize, f64>,
    /// For a body drawn from its saved graphics whose parts name materials, by
    /// index in `entities`: each part's triangles in the order its body holds
    /// them, and its material (#2112, #2426 option 2, RE-589). The IFC and the
    /// glTF writer draw each part in it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub part_materials: std::collections::BTreeMap<usize, Vec<PartRun>>,
    /// The site's latitude, longitude and turn for `IfcSite`, set only when the
    /// export asks for the site (`ExportOptions::site`, RE-505).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site_reference: Option<SiteReference>,
    /// The site model lines of each element, by index into `entities`, one
    /// group per style (#2424). Written only when the export asks for site
    /// lines (`ExportOptions::site_lines`); empty otherwise.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub site_footprints: std::collections::BTreeMap<usize, Vec<entities::SiteFootprint>>,
}

/// A site as the IFC export writes it, in the form Revit's export writes it
/// (RE-505). The latitude and longitude are IFC's compound plane angles,
/// `IfcSite.RefLatitude` and `RefLongitude`: degrees, minutes, seconds and
/// millionths of a second, each cut toward zero and each carrying the angle's
/// sign (equal on 23 models, one with a western longitude; no southern latitude
/// was measured). The site's placement is turned as the internal x axis is in
/// shared coordinates, as Revit's export turns it, and true north is +y; the
/// placement's location stays at the internal origin.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct SiteReference {
    /// North positive.
    pub latitude: [i64; 4],
    /// East positive.
    pub longitude: [i64; 4],
    /// The `IfcSite` placement's x axis in plan: `(cos t, sin t)` for the turn
    /// `t` of the internal x axis from the shared x axis.
    pub x_axis: [f64; 2],
}

impl SiteReference {
    /// From degrees: latitude north positive, longitude east positive, and the
    /// internal x axis's turn from the shared x axis, counter-clockwise.
    #[must_use]
    pub fn new(latitude: f64, longitude: f64, internal_x_axis_turn: f64) -> Self {
        let turn = internal_x_axis_turn.to_radians();
        Self {
            latitude: compound(latitude),
            longitude: compound(longitude),
            x_axis: [turn.cos(), turn.sin()],
        }
    }
}

// The steps tools/re/geo_site_vs_ifc.py takes, in the same order: rearranged, the
// floating-point cuts can land on the other side of a boundary.
fn compound(degrees: f64) -> [i64; 4] {
    let sign = if degrees < 0.0 { -1 } else { 1 };
    let degrees = degrees.abs();
    let d = degrees.trunc();
    let m = ((degrees - d) * 60.0).trunc();
    let s = (((degrees - d) * 60.0 - m) * 60.0).trunc();
    let u = (((((degrees - d) * 60.0 - m) * 60.0) - s) * 1e6).trunc();
    [d, m, s, u].map(|part| sign * part as i64)
}

/// A layered element's layers across its thickness (RE-53).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ElementLayers {
    /// Unit plan direction, model axes, from the element's inside to its
    /// exterior face.
    pub exterior_normal: [f64; 2],
    /// Exterior first. Membranes, which have no width, are left out.
    pub layers: Vec<LayerBand>,
    /// The layers stack from the top down, as a floor's, roof's or
    /// ceiling's do (RE-57); `exterior_normal` is unused.
    #[serde(default)]
    pub stacked: bool,
    /// The Revit system family of the element's type, which a type with
    /// layers implies (RE-61,
    /// `crate::partition_schema_mvp::system_family`).
    #[serde(default)]
    pub system_family: Option<String>,
}

/// One layer of an [`ElementLayers`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayerBand {
    /// Feet.
    pub width_feet: f64,
    /// The layer material's shading colour, `0x00BBGGRR`; `None` where the
    /// layer takes its category's.
    pub color_packed: Option<u32>,
    /// The layer material's name, where it is read (RE-58).
    #[serde(default)]
    pub name: Option<String>,
    /// 0 opaque to 1 fully transparent.
    pub transparency: f64,
}

/// One saved part's triangles in a body, and the material its render style
/// names (#2112, #2426 option 2).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct PartRun {
    /// How many of the body's triangles, in order, the part holds.
    pub triangles: usize,
    /// Its material, by index in `IfcModel::materials`: the one its face's
    /// render style names, where the element is made of it and its colour is
    /// read (RE-589). `None` where the style names none and the part takes the
    /// element's material.
    pub material_index: Option<usize>,
}

/// GlobalIds Revit's own exporter gives, rebuilt from the file (RE-48,
/// `crate::revit_global_ids`). Empty when the file does not yield them.
#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RevitGlobalIds {
    /// The document's `Unique Document GUID` (BasicFileInfo). The GlobalIds
    /// the writer generates for entities Revit gives none, and that belong to
    /// no other entity, are derived from it (#400), so two documents never
    /// share one. It changes on every save, so an entity that belongs to
    /// another is derived from that entity's GlobalId instead (#1854), and an
    /// element's further pieces from the element's Revit GlobalId (#1840).
    #[serde(default)]
    pub document: Option<String>,
    /// By index in `IfcModel::entities`: building elements and spaces.
    pub elements: std::collections::BTreeMap<usize, String>,
    /// By index in `IfcModel::building_storeys`.
    pub storeys: std::collections::BTreeMap<usize, String>,
    /// By the type's ElementId: the types of `IfcModel::element_type_ids`
    /// (RE-110).
    #[serde(default)]
    pub types: std::collections::BTreeMap<u32, String>,
    /// By an element's ElementId: its type object's GlobalId where that is
    /// not its type's own, as Revit gives a family instance's type the
    /// GlobalId of the instance's original symbol (RE-167).
    #[serde(default)]
    pub element_types: std::collections::BTreeMap<u32, String>,
    /// The project's, site's and building's GlobalIds, where the file gives
    /// them (#878, `revit_global_ids::stored_global_ids`).
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub building: Option<String>,
    /// The file's Revit release, which picks the form of the GlobalId keys
    /// Revit's exporter hashes.
    // Tracker: B73.
    #[serde(default)]
    pub revit_version: Option<u32>,
}

/// A single building storey derived from a Revit `Level` element.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Storey {
    pub name: String,
    /// Elevation in feet (Revit's native unit). The STEP writer
    /// converts to metres at emit time per IFC4 convention.
    pub elevation_feet: f64,
}

/// A single material entry ready for IFC emission, derived from a decoded
/// Revit `Material` element.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialInfo {
    /// Display name ("Concrete", "Glass - Tinted", "Wood - Oak").
    pub name: String,
    /// Packed RGB `0x00BBGGRR` from the Revit material's color.
    /// `None` when the material didn't carry a color.
    pub color_packed: Option<u32>,
    /// Surface transparency in the 0..1 range. 0 = fully opaque.
    pub transparency: Option<f64>,
}

/// Stable schema version for [`ExportDiagnostics`] JSON.
pub const EXPORT_DIAGNOSTICS_SCHEMA_VERSION: u32 = 1;

/// IFC export mode represented in diagnostics sidecars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExportDiagnosticsMode {
    Placeholder,
    Default,
    DiagnosticProxies,
}

/// Result type for callers that want both the IFC model and the
/// user/shareable export diagnostics sidecar in one pass.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct ExportResult {
    pub model: IfcModel,
    pub diagnostics: ExportDiagnostics,
    /// Every fail-closed decision behind [`ExportDiagnostics::skipped`], one
    /// per element, none dropped (#1326). Not serialised:
    /// [`run_export_with_limits_and_control`] makes the bounded
    /// [`export_decisions::ExportDecisionLog`] of them when asked for.
    #[serde(skip)]
    pub decisions: Vec<export_decisions::ExportDecision>,
}

/// JSON-serialisable export diagnostics sidecar.
///
/// The schema is intentionally flat and conservative so CLI, Python,
/// and WASM callers can attach it to issue reports without understanding
/// Revit internals.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct ExportDiagnostics {
    pub schema_version: u32,
    pub mode: ExportDiagnosticsMode,
    pub input: ExportInputDiagnostics,
    pub decoded: DecodedExportDiagnostics,
    pub exported: ExportedModelDiagnostics,
    pub skipped: Vec<SkippedExportItem>,
    pub unsupported_features: Vec<String>,
    pub warnings: Vec<String>,
    pub confidence: ExportConfidenceSummary,
    /// Source-coverage fractions measured from export/decode stats.
    ///
    /// Fractions are set only when a trustworthy denominator exists;
    /// otherwise they stay `None` (fail closed — never invent ratios).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_coverage: Option<SourceCoverageDiagnostics>,
    /// `Formats/Latest` page-boundary / strip-gate integrity (#151).
    /// `None` when the stream is absent from the container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formats_latest_integrity: Option<crate::compression::FormatsLatestIntegrity>,
    /// Each fail-closed decision behind [`Self::skipped`] and the `exported`
    /// body and outline counts, one entry per element, bounded per reason
    /// (#1326). Present only when asked for (`rvt-ifc --export-decisions`,
    /// [`ExportOptions::with_export_decisions`]); without the option the field
    /// is absent and the diagnostics are the bytes they were. Not written in
    /// the IFC file; see [`export_decisions`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_decisions: Option<export_decisions::ExportDecisionLog>,
    /// The rooms of an earlier phase the export writes because the project's
    /// last phase holds no room (#1359, `docs/export-diagnostics.md`). Present
    /// only when no phase was named and the fallback wrote at least one room;
    /// absent otherwise, so every other export's diagnostics are the bytes
    /// they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_phase_fallback: Option<RoomPhaseFallback>,
    /// With `rvt-ifc --revit-property-sets`, how many of the properties
    /// written are built-in parameters whose name was matched on the Snowdon
    /// models alone (RE-515, `builtin_parameter_names`' `local_only`), which
    /// CI does not fetch and so cannot check. Absent without the option, so
    /// every other export's diagnostics are the bytes they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revit_property_sets_local_only_values: Option<usize>,
    /// With `rvt-ifc --revit-property-sets`, the MEP system properties
    /// derived from native systems (RE-538): which property set each system
    /// domain wrote to, elements that took system properties without a saved
    /// native parameter record, system type abbreviation counts, and
    /// classifications that had no measured Revit label. Present when the
    /// option is given and the read ran; absent without the option, so every
    /// other export's diagnostics are the bytes they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revit_property_sets_systems: Option<revit_property_sets::SystemPropertySetDiagnostics>,
}

/// The rooms an export with no phase named writes from an earlier phase,
/// because the project's last phase holds no room (#1359). Every other
/// element still follows the last phase; naming a phase (`rvt-ifc --phase`,
/// Python's `phase=`) is exact and writes none of these.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct RoomPhaseFallback {
    /// The phase the rooms are written from, the latest that holds any: its
    /// name, or `ElementId <n>` where the file names none. `--anonymize`
    /// replaces it.
    pub phase: String,
    /// The placed rooms of that phase, each counted once: the rooms the phase
    /// rule would have left out. Each is then written or left out for its own
    /// reasons, such as having no body.
    pub rooms: usize,
}

/// Where the warning about "Export to IFC As" values the export does not
/// apply begins listing them (#792). The values are the project's own text,
/// so [`ExportDiagnostics::anonymize`] cuts the list there.
const UNAPPLIED_EXPORT_VALUES: &str = "so each keeps its category's entity (#792):";

impl ExportDiagnostics {
    /// Whether a resource limit kept a stream from being read whole
    /// ([`UNREAD_STREAMS_REASON`], #1075), so the export is missing what it
    /// holds. `rvt-ifc`, `rvt-gltf`, Python's `write_ifc` and the MCP
    /// server's exports write nothing then unless a partial export is allowed.
    /// A reader that stopped at its work budget ([`Self::work_budget_stops`])
    /// does not make an export partial: it is written, with a warning
    /// (Griffin, 2026-11-12).
    pub fn is_partial(&self) -> bool {
        self.skipped
            .iter()
            .any(|item| item.reason == UNREAD_STREAMS_REASON)
    }

    /// The readers that stopped at a work budget ([`WORK_BUDGET_REASON`],
    /// #1833), by name, with how often they stopped on the open file: an
    /// export made again adds the stops of a reader it runs again. `None`
    /// when none did.
    pub fn work_budget_stops(&self) -> Option<&std::collections::BTreeMap<String, usize>> {
        self.skipped
            .iter()
            .find(|item| item.reason == WORK_BUDGET_REASON)
            .map(|item| &item.classes)
    }

    /// Replace every name these diagnostics take from the project, so they
    /// can be posted publicly: the file name and the project name become
    /// [`crate::redact::ANONYMIZED`], the levels' and the material sample's
    /// names `Level 1`, `Material 1` and so on in their order, and each
    /// skipped element's sample name, which can name its family and type,
    /// `element-<ElementId>`, and the phase a left-out room sits in, here, in
    /// [`Self::room_phase_fallback`] and in the log of decisions ([`export_decisions::ExportDecisionLog::anonymize`]:
    /// the phase named in the detail of a left-out room's entry, and any other
    /// detail that is not a code rvt-rs writes). The warning listing "Export to IFC As" values
    /// the export does not apply keeps their count and drops the values,
    /// which the project writes; no other warning carries project text
    /// (counts, releases, type ElementIds, unit identifiers), so none is
    /// rewritten. Counts, releases, body sources and ElementIds are kept, and
    /// so is the element provenance: its stream names, offsets and schema class
    /// names are the file's structure, not its text.
    pub fn anonymize(&mut self) {
        use crate::redact::{ANONYMIZED, anonymize_file_name};
        if let Some(path) = self.input.original_path.as_mut() {
            *path = anonymize_file_name(path);
        }
        if let Some(project) = self.input.project_name.as_mut() {
            *project = ANONYMIZED.to_string();
        }
        for (prefix, list) in [
            ("Level", &mut self.exported.storey_names),
            ("Material", &mut self.exported.material_names_sample),
        ] {
            for (index, name) in list.iter_mut().enumerate() {
                *name = format!("{prefix} {}", index + 1);
            }
        }
        for item in &mut self.skipped {
            if item.phase.is_some() {
                item.phase = Some(ANONYMIZED.to_string());
            }
            for name in &mut item.sample_names {
                let id = &name[name.trim_end_matches(|c: char| c.is_ascii_digit()).len()..];
                *name = if id.is_empty() {
                    ANONYMIZED.to_string()
                } else {
                    format!("element-{id}")
                };
            }
        }
        if let Some(fallback) = self.room_phase_fallback.as_mut() {
            fallback.phase = ANONYMIZED.to_string();
        }
        if let Some(log) = self.export_decisions.as_mut() {
            log.anonymize();
        }
        for warning in &mut self.warnings {
            if let Some(at) = warning.find(UNAPPLIED_EXPORT_VALUES) {
                warning.truncate(at + UNAPPLIED_EXPORT_VALUES.len() - 1);
                warning.push('.');
            }
        }
    }
}

/// A10 export source-coverage block (measured when denominators exist).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct SourceCoverageDiagnostics {
    pub status: SourceCoverageStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decoded_element_fraction: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported_element_fraction: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry_element_fraction: Option<f32>,
}

/// Measurement state for [`SourceCoverageDiagnostics`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SourceCoverageStatus {
    Unset,
    Unknown,
    Measured,
}

impl SourceCoverageDiagnostics {
    /// Honest unset stub — no invented fractions.
    pub fn unset() -> Self {
        Self {
            status: SourceCoverageStatus::Unset,
            notes: Some(
                "Export source-coverage fractions are unset: no trustworthy denominator was available; fields stay null."
                    .to_string(),
            ),
            decoded_element_fraction: None,
            exported_element_fraction: None,
            geometry_element_fraction: None,
        }
    }

    /// Measure fractions from existing decode/export counts only.
    ///
    /// Definitions (fail closed when a denominator is zero or untrusted):
    /// - `decoded_element_fraction` = `production_walker_elements /
    ///   elem_table_element_count` (the distinct ElementIds
    ///   `Global/ElemTable` declares) when that parses and
    ///   `0 < walker <= declared` (leave null otherwise).
    /// - `exported_element_fraction` = `building_elements /
    ///   production_walker_elements` when walker &gt; 0 (includes
    ///   non-building production classes such as Level/Material).
    /// - `geometry_element_fraction` = `building_elements_with_geometry /
    ///   building_elements` when building_elements &gt; 0.
    pub fn measure(
        production_walker_elements: usize,
        building_elements: usize,
        building_elements_with_geometry: usize,
        elem_table_element_count: Option<usize>,
    ) -> Self {
        let mut notes: Vec<String> = Vec::new();

        let decoded_element_fraction = match elem_table_element_count {
            None => {
                notes.push(
                    "decoded_element_fraction left null: Global/ElemTable declared ElementIds unavailable."
                        .into(),
                );
                None
            }
            Some(0) => {
                notes.push(
                    "decoded_element_fraction left null: Global/ElemTable declares no ElementIds."
                        .into(),
                );
                None
            }
            Some(_declared) if production_walker_elements == 0 => {
                // Declared table present but nothing on the production path —
                // measurable zero coverage of the declared set.
                Some(0.0)
            }
            Some(declared) if production_walker_elements <= declared => {
                Some(production_walker_elements as f32 / declared as f32)
            }
            Some(declared) => {
                notes.push(format!(
                    "decoded_element_fraction left null: production walker recovered {production_walker_elements} elements but Global/ElemTable declares only {declared} ElementIds (do not invent a ratio)."
                ));
                None
            }
        };

        let exported_element_fraction = if production_walker_elements > 0 {
            Some(building_elements as f32 / production_walker_elements as f32)
        } else {
            notes.push(
                "exported_element_fraction left null: production_walker_elements is 0.".into(),
            );
            None
        };

        let geometry_element_fraction = if building_elements > 0 {
            Some(building_elements_with_geometry as f32 / building_elements as f32)
        } else {
            notes.push(
                "geometry_element_fraction left null: exported building_elements is 0.".into(),
            );
            None
        };

        let any_measured = decoded_element_fraction.is_some()
            || exported_element_fraction.is_some()
            || geometry_element_fraction.is_some();

        if !any_measured {
            return Self::unset();
        }

        notes.insert(
            0,
            "Measured from export diagnostics counts only (production walker, exported building elements, ElementIds declared by Global/ElemTable). Not a converter-grade completeness claim.".into(),
        );

        Self {
            status: SourceCoverageStatus::Measured,
            notes: Some(notes.join(" ")),
            decoded_element_fraction,
            exported_element_fraction,
            geometry_element_fraction,
        }
    }
}

/// Best-effort ElemTable header `element_count` for A10 decoded fraction.
///
/// Returns `None` when the stream is missing or fails to parse — callers
/// must leave `decoded_element_fraction` null rather than invent a total.
/// Distinct non-zero ElementIds `Global/ElemTable` declares. The header's
/// `element_count` is not this: it is the same value on every file of a
/// release (1411 on all 2024 files).
fn elem_table_declared_element_count(rf: &mut crate::RevitFile) -> Option<usize> {
    crate::elem_table::declared_element_ids(rf)
        .ok()
        .map(|ids| ids.iter().filter(|&&id| id != 0).count())
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct ExportInputDiagnostics {
    pub revit_version: Option<u32>,
    pub build: Option<String>,
    /// The file name of the path Revit last saved the file at, without its
    /// folders.
    pub original_path: Option<String>,
    pub project_name: Option<String>,
    pub stream_count: usize,
    pub has_basic_file_info: bool,
    pub has_part_atom: bool,
    pub has_formats_latest: bool,
    pub has_global_latest: bool,
    /// How this file's release is read (#871): the support-matrix row of its
    /// element records and that row's status, `experimental` where too few
    /// files of the release are measured to rely on its elements.
    #[serde(default)]
    pub release_support: Option<crate::capability::ReleaseSupport>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct DecodedExportDiagnostics {
    pub production_walker_elements: usize,
    pub diagnostic_proxy_candidates: usize,
    pub arcwall_records: usize,
    /// Diagnostic (low-confidence) candidate class histogram.
    pub class_counts: std::collections::BTreeMap<String, usize>,
    /// Production `iter_elements` class histogram (ArcWall / Level / Floor / …).
    #[serde(default)]
    pub production_class_counts: std::collections::BTreeMap<String, usize>,
    /// The property values the export writes in IFC common property sets
    /// (`Pset_*`), the sets Revit's exporter fills from element parameters
    /// (#35): each building element's sets, and the storey and building sets.
    /// It equals the values of the file's `Pset_` sets.
    // Tracker: B49.
    #[serde(default)]
    pub parameter_value_count: usize,
    /// Mean provenance confidence across production `iter_elements`.
    // Tracker: M3-07.
    #[serde(default)]
    pub mean_element_confidence: Option<f32>,
    /// Elements whose provenance confidence is below
    /// [`crate::walker::DEFAULT_MIN_ELEMENT_CONFIDENCE`].
    #[serde(default)]
    pub elements_below_min_confidence: usize,
    /// Floor used for the below-min count / default export hide.
    #[serde(default = "default_min_element_confidence_serde")]
    pub min_element_confidence: f32,
    /// The display units of length, area, volume, angle, mass and time, as
    /// the project's `UnitsElem` sets them (RE-445).
    pub recovered_unit_identifiers: Vec<String>,
    /// Those of the six whose unit no IFC unit is known for.
    pub unknown_unit_identifiers: Vec<String>,
    /// The display unit of every spec the project lists, by spec (RE-445).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub project_display_units: std::collections::BTreeMap<String, String>,
    /// The length of each exported wall's native curve, feet, by ElementId
    /// (RE-252):
    /// one of the two lengths Revit's export may write as the wall's
    /// `Qto_WallBaseQuantities.Length`, which the quantity census compares
    /// with the other to count apart a wall whose two lengths differ. It is
    /// not written in the IFC file (the maintainer, 2026-10-27).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub wall_curve_lengths_feet: std::collections::BTreeMap<u32, f64>,
    /// The ElementIds of the exported walls whose native record names the
    /// type the export gives them (RE-253): where Revit's export gives such
    /// a wall another type, the quantity census counts its differing
    /// `Width` apart, the saved file and its export disagreeing. Not
    /// written in the IFC file.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub walls_type_confirmed: std::collections::BTreeSet<u32>,
    /// Where each decoded element was read from, by ElementId (#1325): its
    /// carrier, the stream and byte offset in that stream inflated, where its
    /// ElementId is stored, its class tag and the class that names in the
    /// file's schema, and its native record. Present only when asked for
    /// (`rvt-ifc --element-provenance`,
    /// [`ExportOptions::with_element_provenance`]): the table is large
    /// (`docs/export-diagnostics.md`, "Provenance table size"), so without the
    /// option the field is absent and the diagnostics are the bytes they were
    /// before it existed. Not written in the IFC file; see
    /// [`element_provenance`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_provenance: Option<element_provenance::ElementProvenanceTable>,
    /// Where the element records of a Revit 2008 to 2023 file stopped, stage
    /// by stage, per partition stream and in total (#1389): the markers found,
    /// those with a declared ElementId, those that gave a record, the placed
    /// instances, those with volume, the frames kept, the elements handed to the
    /// export and written, and, when none is written, the stage they stopped at.
    /// Present only for a file that takes that record layout; absent for Revit
    /// 2024 and later, whose rejected frames are in `skipped`. Not written in
    /// the IFC file; see [`element_record_stages`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_record_stages: Option<element_record_stages::ElementRecordStages>,
}

fn default_min_element_confidence_serde() -> f32 {
    crate::walker::DEFAULT_MIN_ELEMENT_CONFIDENCE
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct ExportedModelDiagnostics {
    pub total_entities: usize,
    pub building_elements: usize,
    pub building_elements_with_geometry: usize,
    /// Building elements with no body of their own because their
    /// aggregated parts carry it, as in Revit's export: stairs (RE-39) and
    /// curtain walls (RE-46). Not counted in
    /// [`Self::building_elements_with_geometry`].
    #[serde(default)]
    pub building_elements_carried_by_parts: usize,
    pub by_ifc_type: std::collections::BTreeMap<String, usize>,
    pub classification_count: usize,
    pub unit_assignment_count: usize,
    pub material_count: usize,
    pub storey_count: usize,
    /// Recovered building-storey display names (same order as
    /// [`IfcModel::building_storeys`]). Empty when no levels recovered.
    #[serde(default)]
    pub storey_names: Vec<String>,
    /// Recovered building-storey elevations in feet, same order as
    /// `storey_names`. All-zero means no elevation was recovered — the
    /// Level rows carried names only (#213).
    #[serde(default)]
    pub storey_elevations_feet: Vec<f64>,
    /// Building elements contained in a specific storey rather than
    /// falling to the writer's default container.
    #[serde(default)]
    pub storey_bound_elements: usize,
    /// Sample of recovered material display names (capped) for File
    /// Status / inspect — not a full inventory when counts are large.
    #[serde(default)]
    pub material_names_sample: Vec<String>,
    /// Elements whose compound layers and layer colours were decoded
    /// ([`IfcModel::element_layers`], RE-53). The glTF export draws each
    /// one in its layers where they add up to its body's thickness.
    #[serde(default)]
    pub layered_element_count: usize,
    /// Exported bodies by how they were derived: each record-backed
    /// element's `BodySource` property (#409), such as
    /// `partition_wall_centreline` or `partition_element_record_bbox`.
    #[serde(default)]
    pub body_sources: std::collections::BTreeMap<String, usize>,
    /// Bodies that are only the element record's bounding box: a
    /// `partition_element_record_bbox` body with no recovered plan profile.
    /// They are placed and sized correctly but are not the element's shape
    /// (#409).
    #[serde(default)]
    pub bounding_box_bodies: usize,
    /// Exported bodies whose `BodySource` starts with `partition_`: bodies
    /// synthesized from the element's partition record (record box, beam
    /// axis, cut profile, wall centreline, pipe axis, ...) rather than
    /// decoded from saved graphics. They are approximations of the element's
    /// shape, and each body's `BodySource` property names the construction.
    #[serde(default)]
    pub approximate_bodies: usize,
    /// Of the exported bodies, every one whose `BodySource` names a
    /// synthesized construction rather than decoded saved graphics
    /// (`saved_graphics_mesh`): `partition_*`, `native_*`, `family_type_*`,
    /// `family_extrusions`, `family_revolution`, and any other source that
    /// is neither saved graphics nor a withheld body (`none_*`). Added
    /// alongside [`Self::approximate_bodies`], which keeps its original
    /// `partition_*`-only meaning.
    #[serde(default)]
    pub synthesized_bodies: usize,
    /// The synthesized bodies counted by [`Self::synthesized_bodies`], by
    /// construction family: `partition`, `native`, `family_type`,
    /// `family_extracted` (`family_extrusions` and `family_revolution`) or
    /// `other`.
    #[serde(default)]
    pub synthesized_bodies_by_kind: std::collections::BTreeMap<String, usize>,
    /// `RvtRebarParameters` sets (one per reinforcing bar with derived
    /// properties) that omit `Layout Rule` because the saved layout rule was
    /// absent or had a value outside the measured `RebarLayoutRule` mapping.
    /// Such a bar also omits `Spacing`, since its placing rule is unknown.
    #[serde(default)]
    pub rebar_sets_without_layout_rule: usize,
    /// Of the exported `IfcSpace`s, those drawn as their record's bounding
    /// box (`SpaceOutlineSource` is `record_box`): a room whose outline was
    /// not read from its stored solid, or a family instance written as a space
    /// and drawn as its box. Their plan area is the box's, not the space's
    /// (RE-313). Each is also in `bounding_box_bodies`, except a family
    /// instance turned or tilted off the model's axes, whose `BodySource`
    /// names the turned box.
    #[serde(default)]
    pub bounding_box_spaces: usize,
    /// Of the exported Areas that have no body, why, by reason: the
    /// `AreaBodyRefusal` property of each (RE-317), such as
    /// `boundary_lines_not_readable` or `point_in_no_single_region`.
    #[serde(default)]
    pub area_body_refusals: std::collections::BTreeMap<String, usize>,
    /// Of the exported floors, roofs and ceilings whose corner vertices are
    /// shape-edited and that keep their record's box, why, by reason: the
    /// `SlabShapeRefusal` property of each (#1384, RE-336), such as
    /// `interior_edge_vertices_or_creases` or `corners_not_in_one_plane`.
    #[serde(default)]
    pub slab_shape_refusals: std::collections::BTreeMap<String, usize>,
    /// Of the exported bodies that are still their record's box after the
    /// pass that draws a box from the mesh Revit saved for it, why that mesh
    /// was not used, by reason: the `SavedMeshRefusal` property of each
    /// (#1645): `no_saved_graphics`, `no_saved_mesh`, `no_triangles`,
    /// `element_id_shared`, `partial: ` and the decoder diagnostics that
    /// left the mesh partial (RE-224), their digits written as `#` and joined
    /// by `; `, or `not_a_candidate: ` and why the pass did not look at the
    /// element's saved graphics (`whole_drawn_by_its_parts`, `no_location`,
    /// `no_element_id`, `room_mesh_not_measured`, `class_not_in_scope`).
    #[serde(default)]
    pub saved_mesh_refusals: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls whose base join names a floor, roof or ceiling
    /// with shape-edited corners and that keep their base, why, by reason: the
    /// `BaseCoverRefusal` property of each (#1384, RE-336), such as
    /// `slab_shape_not_read` or `no_element_covers_the_wall_plan`.
    #[serde(default)]
    pub wall_base_refusals: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls with an edited elevation profile that stop short
    /// of the walls their record joins at an end and keep the end their record
    /// gives, why, by reason: the `BodyEndRefusal` property of each (#1396,
    /// RE-337; #1410, RE-348), such as `joined_wall_not_read`,
    /// `joined_wall_face_inside_the_wall`, `base_cut_lost_on_extended_plan`,
    /// `base_not_cut_over_the_extended_plan`, `wall_stands_in_the_added_end` or
    /// `unread_wall_stands_in_the_added_end`.
    #[serde(default)]
    pub wall_end_refusals: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls, how many have an end drawn to the walls their
    /// record joins there, by the `BodyEndSource` property of each (#1410,
    /// RE-348): `wall_end_stepped_to_joined_walls`. Empty when no wall does.
    #[serde(default)]
    pub wall_end_sources: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls cut whole at the floor, roof or footing that
    /// covers all of their plan but a stub, how many, by where the stub lies:
    /// the `TopCoverStub` property of each (#1067, RE-375),
    /// `inside_another_wall`. Revit cuts such a stub with the rest of the wall.
    /// Empty when no wall is.
    #[serde(default)]
    pub wall_top_stubs_cut: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls whose edited elevation profile closes below the top
    /// of their record box, how many have their top taken at the profile's
    /// highest point, by the `ProfileTopSource` property of each (#1600,
    /// RE-378): `wall_top_at_profile_top`. Revit's body ends there, and the
    /// wall's `Height` is the profile's. Empty when no wall does.
    #[serde(default)]
    pub wall_profile_top_sources: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls whose edited elevation profile cuts the wall, how
    /// many have a cut made in the wall's body (the regions RE-151 reads that no
    /// pocket of the profile equals) and the openings Revit's export writes for
    /// the profile (the pockets of the profile against its convex hull) written
    /// beside it, by the `ProfileCutSource` property of each (#1607, RE-380):
    /// `wall_profile_cut_in_body`. A wall whose every region a pocket equals has
    /// no cut (its body is its box and its pockets are its openings), and a wall
    /// whose regions cannot be cut is voided by them, as before; neither is
    /// counted. Empty when no wall has a cut.
    #[serde(default)]
    pub wall_profile_cuts: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls, how many have their base cut at an element their
    /// base join names, by the `BodyBaseSource` property of each (#1384,
    /// RE-336; #1411, RE-349): `wall_base_sloped_at_covering_floor`,
    /// `wall_base_cut_at_covering_floor`, and the two `_in_part` values of a
    /// base cut over the part of the plan the element covers.
    #[serde(default)]
    pub wall_base_sources: std::collections::BTreeMap<String, usize>,
    /// The ends drawn by the rule of `wall_end_sources` that depend on the
    /// order of the walls the record lists: at some height two of them stand
    /// with faces that differ, so that another order would draw another end
    /// (`EndOrderDependent` of each wall, #1410, RE-348). The rest of the ends
    /// would be the same in any order.
    #[serde(default)]
    pub wall_ends_order_dependent: usize,
    /// Of the exported walls with an edited elevation profile that go on past
    /// it, how many have the profile's cut-out carried on to the wall's end, by
    /// the `ProfileStubSource` property of each (#1473, RE-358):
    /// `wall_profile_<what>_past_<where>`, `<what>` being `sloped` (a line
    /// carried along its slope), `level` (a notch's cut-out carried straight
    /// out) or `sloped_and_level`, and `<where>` `the_low_end`, `the_high_end`
    /// or `both_ends` of the profile along its own axis. Empty when no wall
    /// does.
    #[serde(default)]
    pub wall_profile_sources: std::collections::BTreeMap<String, usize>,
    /// Of the exported walls with an edited elevation profile that go on past
    /// it and keep, past it, what the profile's opening gives them at an end,
    /// why, by reason: the `ProfileStubRefusal` property of each (#1473,
    /// RE-358): `profile_cut_not_read_at_the_wall_end`,
    /// `profile_level_cut_between_two_lines`,
    /// `profile_level_cut_spans_the_wall`,
    /// `profile_stub_longer_than_the_wall_is_thick` or
    /// `profile_slope_leaves_the_cut`. A wall holds its first reason only, and
    /// one carried at one end and refused at the other is counted here and in
    /// `wall_profile_sources`.
    #[serde(default)]
    pub wall_profile_refusals: std::collections::BTreeMap<String, usize>,
    /// Of the exported `IfcSpace`s, the rooms whose outline was read from the
    /// faces their stored solid lists, up to the solid's own end, where the
    /// walk of RE-101 did not close them (`SpaceOutlineSource` is
    /// `stored_solid_faces`, RE-316): equal to Revit's area on every such room
    /// measured, but bounded by the solid's list of objects and a gap, so a
    /// closed loop of another element's faces inside the room's box would be
    /// read as the room's.
    #[serde(default)]
    pub resolved_outline_spaces: usize,
    /// Of the exported `IfcSpace`s, the rooms whose outline was read from the
    /// edges of their stored solid, where neither the walk of RE-101 nor the
    /// span of RE-316 reads one (`SpaceOutlineSource` is
    /// `stored_solid_edges`, #90, RE-374): the outline of the solid's floor,
    /// read only where the solid is a prism of it up to 4 ft above the floor.
    #[serde(default)]
    pub edge_outline_spaces: usize,
    /// Of the exported `IfcSpace`s, the rooms whose resolved outline is the
    /// boundary of a region, a column overlapping a wall having been taken
    /// off it, or falls up to 0.02 ft short of their record box on a side
    /// (`SpaceOutlineSource` is `stored_solid_approximate`, RE-316): their
    /// area is approximate, up to 0.68% under Revit's floor area where
    /// Revit's export does not take the column off.
    #[serde(default)]
    pub approximate_outline_spaces: usize,
    /// The exported `IfcSpace`s by what they are: each one's
    /// `RvtElementRecordGeometry.SpaceKind` (#1437), `room`, `area`,
    /// `mep_space` or `family_instance`, taken from the Revit class of the
    /// record it was read from. Their sum with [`Self::spaces_without_kind`]
    /// is `by_ifc_type.IFCSPACE`.
    #[serde(default)]
    pub space_kinds: std::collections::BTreeMap<String, usize>,
    /// The exported `IfcSpace`s that carry no `SpaceKind` (#1437): a space whose
    /// property set is not `RvtElementRecordGeometry` (in principle a wall or
    /// floor read through the schema walker, whose properties are in
    /// `RvtWallGeometry` or `RvtFloorGeometry`, with an "Export to IFC As" that
    /// names `IfcSpace`), which the export leaves without the property rather
    /// than guess. Zero on every model measured.
    #[serde(default)]
    pub spaces_without_kind: usize,
    /// The steps of the walls' native records that name a rectangular wall
    /// opening, a fire hose cabinet, a door in a second wall or a curtain
    /// wall and write no opening for it, by why (RE-321, RE-338):
    /// `curtain_wall_line_not_read`, `curtain_wall_outline_not_a_rectangle`, `curtain_wall_in_a_wall_drawn_from_its_mesh`,
    /// `embedded_wall_box_not_read`, `embedded_wall_line_not_read`,
    /// `embedded_wall_outline_not_a_rectangle`, `embedded_wall_joined_to_another_wall`,
    /// `door_second_wall_parallel_to_door_wall` and the others of
    /// `docs/export-diagnostics.md`. Empty when every step is written or the
    /// export has no geometry.
    #[serde(default)]
    pub wall_cut_openings_left_out: std::collections::BTreeMap<String, usize>,
    /// The ends of walls with an edited elevation profile whose record joins
    /// walls there and that the end rule did not read, by why, where the faces
    /// of the joined walls read do not show the end short of or past them: the
    /// wall carries no marker (a `BodyEndRefusal` is only for a wall the faces
    /// show short or past), so the reasons are counted here alone (#1410,
    /// RE-348): `end_join_curve_not_at_the_box_end`, `end_join_list_not_read`
    /// and the refusals of `wall_end_refusals` that are not marked.
    #[serde(default)]
    pub wall_end_reads_unmarked: std::collections::BTreeMap<String, usize>,
    /// The ends of exported walls with an edited elevation profile that go on
    /// past it, by key (#1473, RE-358): `<carried|kept>_sloped_<low|high>_<rising|falling|level>_<equal|below|above>`
    /// for a sloped end, by whether the end was carried, which end of the
    /// profile it is, whether the line rises or falls towards the wall's end,
    /// and how the line's height there stands against the top of the wall's
    /// box (equal within 0.001 ft, the box above it, the box below it), and
    /// `carried_level_<low|high>` for a level cut-out carried. A measurement:
    /// nothing is carried or kept by it.
    #[serde(default)]
    pub wall_profile_height_checks: std::collections::BTreeMap<String, usize>,
    /// The joins between two connectors that the export leaves out because a
    /// connector of either end is named with two partners that the two sides'
    /// lists do not settle, by reason (RE-371, #1524):
    /// `connector_named_with_conflicting_partners`. A connector has one
    /// physical partner, so one of two is not real; the partner both sides
    /// name is kept where there is exactly one. Empty where no connector is
    /// named with two.
    #[serde(default)]
    pub port_joins_left_out: std::collections::BTreeMap<String, usize>,
    /// The further pieces of an element of separate loops that the STEP
    /// writer folds into the body of the element that owns them instead of
    /// writing each as an element (#823, #1424), by IFC entity. They are the
    /// entities [`step_writer::placements`] marks
    /// [`step_writer::Placement::Folded`], and are in none of
    /// [`Self::building_elements`], [`Self::by_ifc_type`] and the other
    /// counts of the elements the IFC writes. Before #1424 `building_elements`
    /// and `by_ifc_type` counted them, so their figure from before is the
    /// written count plus these (per entity, for `by_ifc_type`); the other
    /// counts took a piece's properties, which clone its owner's, and are not
    /// recoverable from this. Empty where the export folds none.
    #[serde(default)]
    pub body_pieces_folded: std::collections::BTreeMap<String, usize>,
    /// The surfaces of the ground that are written in the body of the `IfcSite` (RE-643). They
    /// aren't elements of the file, so they're in none of the counts of those.
    #[serde(default)]
    pub site_surfaces: usize,
    /// Those of [`Self::site_surfaces`] whose saved mesh couldn't be read. The site is without
    /// them.
    #[serde(default)]
    pub site_surfaces_without_body: usize,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct SkippedExportItem {
    pub reason: String,
    pub count: usize,
    pub classes: std::collections::BTreeMap<String, usize>,
    pub sample_names: Vec<String>,
    /// The phase the left-out elements sit in, for `room_not_in_export_phase`
    /// (RE-326): the phase's name, or `ElementId <n>` where the file names
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct ExportConfidenceSummary {
    pub level: String,
    pub score: f32,
    pub has_project_metadata: bool,
    pub has_typed_elements: bool,
    pub has_geometry: bool,
    pub has_diagnostic_proxies: bool,
    pub warning_count: usize,
    /// Element records of a recovered category
    /// (`crate::partition_element_records::RECOVERED_CATEGORIES`) the
    /// partition scan found but could not export because no ElementId is attributable
    /// to them (the `element_record_without_element_id` skipped item,
    /// RE-30): they sit in records of ElementIds the element table does not
    /// declare. More than one cause is known and one has been measured: on
    /// the one model compared with Revit's export of the same save, all 84 were
    /// the records of elements deleted since the file's last Save As, which a
    /// file saved in place keeps and which are not missing elements (#1838).
    /// An element table read short leaves real elements out, as it did on
    /// Autodesk's Snowdon Towers 2024 architectural sample before RE-41, and
    /// other causes are not ruled out. Non-zero means the model may be
    /// incomplete, and `score` is scaled down by the exported share. Zero is
    /// not a completeness claim.
    #[serde(default)]
    pub unexported_element_records: usize,
}

/// User-facing export quality requirement.
///
/// These modes do not change how bytes are decoded; they define how
/// much recovered model data a caller requires before accepting the
/// generated IFC. `Scaffold` is intentionally permissive and preserves
/// the historical `rvt-ifc` behavior. Stronger modes fail loudly instead
/// of writing an IFC that looks more complete than it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum ExportQualityMode {
    Scaffold,
    TypedNoGeometry,
    Geometry,
    Strict,
}

impl ExportQualityMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Scaffold => "scaffold",
            Self::TypedNoGeometry => "typed-no-geometry",
            Self::Geometry => "geometry",
            Self::Strict => "strict",
        }
    }

    pub fn parse(value: &str) -> std::result::Result<Self, ExportQualityModeParseError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "scaffold" => Ok(Self::Scaffold),
            "typed-no-geometry" | "typed_no_geometry" => Ok(Self::TypedNoGeometry),
            "geometry" => Ok(Self::Geometry),
            "strict" => Ok(Self::Strict),
            _ => Err(ExportQualityModeParseError {
                value: value.to_string(),
            }),
        }
    }

    pub fn validate(
        self,
        diagnostics: &ExportDiagnostics,
    ) -> std::result::Result<(), ExportQualityValidationError> {
        let mut failures = Vec::new();

        match self {
            Self::Scaffold => {}
            Self::TypedNoGeometry => {
                require_typed_elements(diagnostics, &mut failures);
            }
            Self::Geometry => {
                require_typed_elements(diagnostics, &mut failures);
                require_geometry(diagnostics, &mut failures);
            }
            Self::Strict => {
                require_typed_elements(diagnostics, &mut failures);
                require_geometry(diagnostics, &mut failures);
                if !diagnostics.confidence.has_project_metadata {
                    failures.push("no project metadata was recovered".to_string());
                }
                if diagnostics.exported.unit_assignment_count == 0 {
                    failures.push("no Revit unit assignment was recovered".to_string());
                }
                if diagnostics.exported.storey_count == 0 {
                    failures.push("no Revit level/storey data was recovered".to_string());
                }
                if !diagnostics.unsupported_features.is_empty() {
                    failures.push(format!(
                        "unsupported exporter features remain: {}",
                        diagnostics.unsupported_features.join(", ")
                    ));
                }
                if !diagnostics.warnings.is_empty() {
                    failures.push(format!(
                        "{} export warning(s) remain",
                        diagnostics.warnings.len()
                    ));
                }
            }
        }

        if failures.is_empty() {
            Ok(())
        } else {
            Err(ExportQualityValidationError {
                mode: self,
                reason: failures.join("; "),
                confidence_level: diagnostics.confidence.level.clone(),
            })
        }
    }
}

impl std::fmt::Display for ExportQualityMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for ExportQualityMode {
    type Err = ExportQualityModeParseError;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        Self::parse(value)
    }
}

#[derive(Debug, Clone, thiserror::Error)]
#[error(
    "unknown IFC export mode `{value}`; expected scaffold, typed-no-geometry, geometry, or strict"
)]
#[non_exhaustive]
pub struct ExportQualityModeParseError {
    pub value: String,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error(
    "IFC export mode `{mode}` cannot be satisfied: {reason} (confidence level: {confidence_level})"
)]
#[non_exhaustive]
pub struct ExportQualityValidationError {
    pub mode: ExportQualityMode,
    pub reason: String,
    pub confidence_level: String,
}

fn require_typed_elements(diagnostics: &ExportDiagnostics, failures: &mut Vec<String>) {
    if !diagnostics.confidence.has_typed_elements {
        failures.push(format!(
            "no validated typed IFC elements were exported (building_elements={}, confidence_level={})",
            diagnostics.exported.building_elements, diagnostics.confidence.level
        ));
    }
}

fn require_geometry(diagnostics: &ExportDiagnostics, failures: &mut Vec<String>) {
    if !diagnostics.confidence.has_geometry {
        failures.push(format!(
            "no exported building element has geometry (building_elements_with_geometry={})",
            diagnostics.exported.building_elements_with_geometry
        ));
    }
}

/// Trait every IFC exporter implements: [`RvtDocExporter`], the production
/// exporter, [`DiagnosticRvtDocExporter`], which keeps low-confidence
/// candidates for research, and [`PlaceholderExporter`].
pub trait Exporter {
    fn export(&self, rf: &mut crate::RevitFile) -> Result<IfcModel>;
}

/// Placeholder exporter — returns an `IfcModel` whose only filled
/// field is `project_name` (extracted from PartAtom if it parses).
/// Geometry, categories, and per-element entities are absent. Safe
/// to use as a stand-in for downstream tooling that wants to test
/// the `Exporter` plumbing without requiring real model data.
///
/// For the real document-level exporter with spatial hierarchy +
/// classifications, use [`RvtDocExporter`] instead.
#[derive(Debug)]
pub struct PlaceholderExporter;

impl Exporter for PlaceholderExporter {
    fn export(&self, rf: &mut crate::RevitFile) -> Result<IfcModel> {
        let project_name = rf.part_atom().ok().and_then(|pa| pa.title).or_else(|| {
            rf.basic_file_info()
                .ok()
                .and_then(|bfi| bfi.original_path.as_deref().and_then(original_file_stem))
        });
        Ok(IfcModel {
            project_name,
            description: Some(
                "Placeholder export: the project only, no storeys, elements or geometry.".into(),
            ),
            entities: Vec::new(),
            classifications: Vec::new(),
            units: Vec::new(),
            building_storeys: Vec::new(),
            materials: Vec::new(),
            material_layer_sets: Vec::new(),
            material_profile_sets: Vec::new(),
            representation_maps: Vec::new(),
            global_ids: Default::default(),
            element_layers: Default::default(),
            material_layer_usages: Default::default(),
            element_type_materials: Default::default(),
            element_type_ids: Default::default(),
            framing_members: Default::default(),
            sketched_runs: Default::default(),
            stairs_without_flights: Default::default(),
            type_property_sets: Default::default(),
            type_entity_sets: Default::default(),
            material_constituent_sets: Vec::new(),
            opening_cuts: Default::default(),
            opening_solids: Default::default(),
            body_pieces: Default::default(),
            storey_properties: Default::default(),
            filler_sizes: Default::default(),
            wall_cut_openings_left_out: Default::default(),
            wall_end_reads_unmarked: Default::default(),
            wall_profile_height_checks: Default::default(),
            port_joins_left_out: Default::default(),
            container_ramps: Default::default(),
            ramp_flight_widths: Default::default(),
            part_materials: Default::default(),
            site_reference: None,
            site_footprints: Default::default(),
        })
    }
}

impl PlaceholderExporter {
    pub fn export_with_diagnostics(&self, rf: &mut crate::RevitFile) -> Result<ExportResult> {
        let model = self.export(rf)?;
        let (diagnostics, decisions) = build_export_diagnostics_and_decisions(
            rf,
            &model,
            ExportDiagnosticsMode::Placeholder,
            crate::walker::WalkerLimits::default(),
        );
        Ok(ExportResult {
            model,
            diagnostics,
            decisions,
        })
    }
}

/// Document-level exporter — populates an `IfcModel` with project
/// metadata from PartAtom + BasicFileInfo + recovered `autodesk.unit.*`
/// records + (when locatable) ADocument's walker-read instance fields.
/// Produces a spec-valid but structurally
/// minimal IFC4 file when paired with `step_writer::write_step`.
///
/// Current coverage: project name + document description + OmniClass
/// classification references + best-effort project unit assignment.
/// Pending walker expansion: categories from the family-graph
/// references and building-element geometry.
#[derive(Debug)]
pub struct RvtDocExporter;

impl Exporter for RvtDocExporter {
    fn export(&self, rf: &mut crate::RevitFile) -> Result<IfcModel> {
        self.export_with_limits(rf, crate::walker::WalkerLimits::default())
    }
}

impl RvtDocExporter {
    pub fn export_with_limits(
        &self,
        rf: &mut crate::RevitFile,
        limits: crate::walker::WalkerLimits,
    ) -> Result<IfcModel> {
        self.export_with_mode_and_limits(rf, ExportQualityMode::Scaffold, limits)
    }

    /// Export using a quality mode's *content* policy.
    ///
    /// Validation ([`ExportQualityMode::validate`]) is left to the
    /// caller (CLI / Python) so diagnostics can still be written when
    /// a stronger mode rejects the result.
    pub fn export_with_mode_and_limits(
        &self,
        rf: &mut crate::RevitFile,
        quality_mode: ExportQualityMode,
        limits: crate::walker::WalkerLimits,
    ) -> Result<IfcModel> {
        self.export_with_mode_limits_and_control(
            rf,
            quality_mode,
            limits,
            &crate::control::WalkerControl::default(),
        )
    }

    /// Same as [`Self::export_with_mode_and_limits`], walking the elements
    /// through [`crate::walker::iter_elements_with_control`]: `control`
    /// receives the walk's progress, and a cancelled token stops the export
    /// with [`crate::Error::Cancelled`].
    pub fn export_with_mode_limits_and_control(
        &self,
        rf: &mut crate::RevitFile,
        quality_mode: ExportQualityMode,
        limits: crate::walker::WalkerLimits,
        control: &crate::control::WalkerControl,
    ) -> Result<IfcModel> {
        export_rvt_doc(rf, RvtDocExportMode::Default, quality_mode, limits, control)
    }

    /// The IFC model of `rf` and the diagnostics of the export: what was
    /// read, what was approximated (a body drawn as its record's box) and
    /// what was left out, as `rvt-ifc --diagnostics` writes them.
    ///
    /// # Errors
    ///
    /// The errors of reading the file, as [`crate::walker::iter_elements`]
    /// lists them. A class or release rvt-rs does not read is not an error:
    /// it is left out and counted in the diagnostics.
    ///
    /// # Examples
    ///
    /// ```
    /// use rvt::RevitFile;
    /// use rvt::ifc::RvtDocExporter;
    ///
    /// let mut rf = RevitFile::open("corpus/tier1/architectural-2024/architectural-2024.rvt")?;
    /// let result = RvtDocExporter.export_with_diagnostics(&mut rf)?;
    /// println!("{} entities", result.model.entities.len());
    /// println!("{}", serde_json::to_string(&result.diagnostics)?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn export_with_diagnostics(&self, rf: &mut crate::RevitFile) -> Result<ExportResult> {
        self.export_with_diagnostics_and_limits(rf, crate::walker::WalkerLimits::default())
    }

    pub fn export_with_diagnostics_and_limits(
        &self,
        rf: &mut crate::RevitFile,
        limits: crate::walker::WalkerLimits,
    ) -> Result<ExportResult> {
        self.export_with_diagnostics_mode_and_limits(rf, ExportQualityMode::Scaffold, limits)
    }

    pub fn export_with_diagnostics_mode_and_limits(
        &self,
        rf: &mut crate::RevitFile,
        quality_mode: ExportQualityMode,
        limits: crate::walker::WalkerLimits,
    ) -> Result<ExportResult> {
        self.export_with_diagnostics_mode_limits_and_control(
            rf,
            quality_mode,
            limits,
            &crate::control::WalkerControl::default(),
        )
    }

    /// Same as [`Self::export_with_diagnostics_mode_and_limits`], with the
    /// walk's progress reported to `control` and a cancelled token stopping
    /// the export with [`crate::Error::Cancelled`], as
    /// [`Self::export_with_mode_limits_and_control`] does for the model alone.
    /// The diagnostics are built after the walk and report nothing.
    pub fn export_with_diagnostics_mode_limits_and_control(
        &self,
        rf: &mut crate::RevitFile,
        quality_mode: ExportQualityMode,
        limits: crate::walker::WalkerLimits,
        control: &crate::control::WalkerControl,
    ) -> Result<ExportResult> {
        let model = self.export_with_mode_limits_and_control(rf, quality_mode, limits, control)?;
        let (diagnostics, decisions) = build_export_diagnostics_and_decisions(
            rf,
            &model,
            ExportDiagnosticsMode::Default,
            limits,
        );
        Ok(ExportResult {
            model,
            diagnostics,
            decisions,
        })
    }
}

/// Diagnostic document exporter.
///
/// This exporter starts from the same conservative model as
/// [`RvtDocExporter`], then appends low-confidence schema-scan hits as
/// `IFCBUILDINGELEMENTPROXY` elements with `RvtRsDiagnosticCandidate`
/// provenance. It is intended for reverse-engineering and issue
/// attachments, not for normal model exchange.
#[derive(Debug)]
pub struct DiagnosticRvtDocExporter;

impl Exporter for DiagnosticRvtDocExporter {
    fn export(&self, rf: &mut crate::RevitFile) -> Result<IfcModel> {
        self.export_with_limits(rf, crate::walker::WalkerLimits::default())
    }
}

impl DiagnosticRvtDocExporter {
    pub fn export_with_limits(
        &self,
        rf: &mut crate::RevitFile,
        limits: crate::walker::WalkerLimits,
    ) -> Result<IfcModel> {
        // Diagnostic export keeps recovered geometry when present; it
        // does not apply typed-only / mapped-only filters.
        export_rvt_doc(
            rf,
            RvtDocExportMode::DiagnosticProxies,
            ExportQualityMode::Scaffold,
            limits,
            &crate::control::WalkerControl::default(),
        )
    }

    pub fn export_with_diagnostics(&self, rf: &mut crate::RevitFile) -> Result<ExportResult> {
        self.export_with_diagnostics_and_limits(rf, crate::walker::WalkerLimits::default())
    }

    pub fn export_with_diagnostics_and_limits(
        &self,
        rf: &mut crate::RevitFile,
        limits: crate::walker::WalkerLimits,
    ) -> Result<ExportResult> {
        let model = self.export_with_limits(rf, limits)?;
        let (diagnostics, decisions) = build_export_diagnostics_and_decisions(
            rf,
            &model,
            ExportDiagnosticsMode::DiagnosticProxies,
            limits,
        );
        Ok(ExportResult {
            model,
            diagnostics,
            decisions,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RvtDocExportMode {
    Default,
    DiagnosticProxies,
}

/// The file name in a Revit file's original path: all an export reports of
/// the path. Its folders, which can hold the author's account and client
/// names, stay out. The path is Windows-style on every host, so both
/// separators split.
fn original_file_name(path: &str) -> Option<&str> {
    let name = path.rsplit(['\\', '/']).next()?;
    (!name.is_empty()).then_some(name)
}

/// [`original_file_name`] without its Revit extension: an export's name when
/// the file has no PartAtom title.
fn original_file_stem(path: &str) -> Option<String> {
    let name = original_file_name(path)?;
    let lower = name.to_ascii_lowercase();
    let stem = [".rvt", ".rfa", ".rte", ".rft"]
        .iter()
        .find(|ext| lower.ends_with(*ext))
        .map_or(name, |ext| &name[..name.len() - ext.len()]);
    (!stem.is_empty()).then(|| stem.to_string())
}

fn export_rvt_doc(
    rf: &mut crate::RevitFile,
    mode: RvtDocExportMode,
    quality_mode: ExportQualityMode,
    walker_limits: crate::walker::WalkerLimits,
    control: &crate::control::WalkerControl,
) -> Result<IfcModel> {
    rf.report_partition_inflates_to(control);
    // A reader that stops at its work budget while the model is built is
    // kept with the file, where the diagnostics read it (#1833).
    let stops = crate::budget::Notes::open();
    let result = export_rvt_doc_reporting(rf, mode, quality_mode, walker_limits, control);
    rf.keep_budget_stops(stops.close());
    rf.stop_reporting_partition_inflates();
    result
}

fn export_rvt_doc_reporting(
    rf: &mut crate::RevitFile,
    mode: RvtDocExportMode,
    quality_mode: ExportQualityMode,
    walker_limits: crate::walker::WalkerLimits,
    control: &crate::control::WalkerControl,
) -> Result<IfcModel> {
    let policy = ExportContentPolicy::for_quality_mode(quality_mode);
    // Identity from PartAtom if present; fall back to the file name in
    // BasicFileInfo's original path.
    let part = rf.part_atom().ok();
    let bfi = rf.basic_file_info().ok();
    // #421: the release whose layout the records take, which is not the
    // saving release on a file that kept an older release's schema.
    let layout = rf.layout_release().ok();
    let project_name = part.as_ref().and_then(|pa| pa.title.clone()).or_else(|| {
        bfi.as_ref()
            .and_then(|b| b.original_path.as_deref())
            .and_then(original_file_stem)
    });

    let description = {
        let mut d = Vec::new();
        if let Some(b) = &bfi {
            d.push(format!("Revit {} export", b.version));
        }
        if let Some(p) = &part {
            if let Some(id) = &p.id {
                d.push(format!("id={id}"));
            }
        }
        if d.is_empty() {
            None
        } else {
            Some(d.join("; "))
        }
    };

    // OmniClass / Uniformat classification references, if present
    // in PartAtom.
    let mut classifications = Vec::new();
    if let Some(p) = &part {
        let omni_items: Vec<_> = p
            .categories
            .iter()
            .filter(|c| c.term.starts_with(char::is_numeric) && c.term.contains('.'))
            .map(|c| entities::ClassificationItem {
                code: c.term.clone(),
                name: None,
            })
            .collect();
        if !omni_items.is_empty() {
            classifications.push(entities::Classification {
                source: entities::ClassificationSource::OmniClass,
                edition: None,
                items: omni_items,
            });
        }
    }

    // A single IfcProject entity at the model level (step_writer
    // emits its STEP form; other entity types are wired in below
    // from the walker's element stream).
    let mut entities = vec![entities::IfcEntity::Project {
        name: project_name.clone(),
        description: description.clone(),
        long_name: part.as_ref().and_then(|p| p.title.clone()),
    }];

    // L5B-11.7 / Lane Seven — production walker elements honour the
    // quality-mode content policy: HostObjAttr never emits, Levels
    // become storeys, and geometry/host recovery attaches only when
    // the mode asks for it. Walker failure falls through with no
    // element entities — we never regress the metadata-only baseline.
    let mut building_storeys = Vec::new();
    let mut materials = Vec::new();
    let (
        element_layers,
        element_type_materials,
        unplaced_wall_layers,
        element_type_ids,
        element_original_symbols,
        element_flips,
        carrier_joins,
        body_pieces,
        type_entity_sets,
        record_handoffs,
        port_joins_left_out,
        container_ramps,
        ramp_flight_widths,
        framing_members,
        sketched_runs,
        stairs_without_flights,
    ) = append_production_walker_elements(
        rf,
        &mut entities,
        &mut building_storeys,
        &mut materials,
        policy,
        walker_limits,
        control,
    )?;
    if mode == RvtDocExportMode::DiagnosticProxies {
        append_diagnostic_walker_proxy_candidates(rf, &mut entities, walker_limits);
    }

    // #218 / RE-24 — the Revit `Level` elements themselves, with their
    // own names and elevations, replace whatever the walker produced.
    // Runs before the ArcWall path so its `building_storeys.is_empty()`
    // guard keeps the recovered set, and before
    // `apply_element_record_storeys`, whose replacement half is a
    // no-op once the storeys carry real, distinct elevations.
    let mut level_storey_bind = crate::level_bind::LevelStoreyBind::new();
    let mut storey_properties = std::collections::BTreeMap::new();
    let levels_read = layout.is_some_and(|revit_version| {
        apply_partition_level_storeys(
            rf,
            revit_version,
            &mut entities,
            &mut building_storeys,
            &mut level_storey_bind,
            &mut storey_properties,
        )
    });
    // Recovered Levels none of which is a building story: Revit's export of
    // such a file has no storey, and contains its elements in the building
    // (revit-ifc `Exporter.BeginDocumentExportCommon`; #1842). No storey is
    // made up for it from walls or element heights below.
    let no_building_story = levels_read && building_storeys.is_empty();

    // RE-14.3 / RE-15 — shared partition ArcWall path. Production
    // `iter_elements` also merges validated ArcWalls as
    // `DecodedElement`s for API consumers; IFC emission of those
    // walls remains here so storey indices from recovered elevations
    // stay attached. Dedup against walker-emitted ElementIds is
    // defensive (walker→IFC currently skips ArcWall class).
    //
    // See `reports/element-framing/RE-14.3-synthesis.md` and
    // `reports/element-framing/RE-15-arcwall-trailer-synthesis.md`.
    if let Some(revit_version) = layout {
        let scan = rf.memoised_arc_wall_scan(revit_version, walker_limits);
        let level_names = collect_partition_building_storey_names(rf);
        let recovery =
            crate::partition_arc_walls::recover_storeys_from_arc_walls(&scan.walls, &level_names);
        if building_storeys.is_empty() && !no_building_story {
            building_storeys = recovery.storeys;
        }
        let existing_ids: std::collections::HashSet<u32> = entities
            .iter()
            .filter_map(|e| match e {
                entities::IfcEntity::BuildingElement { type_guid, .. } => {
                    type_guid.as_ref().and_then(|g| g.parse().ok())
                }
                _ => None,
            })
            .collect();
        for wall in &scan.walls {
            // Every match the scan keeps has an ElementId whose native record is
            // a wall (RE-440): one with none is left out there.
            let Some(id) = wall.element_id() else {
                continue;
            };
            if existing_ids.contains(&id) {
                continue;
            }
            let geometry = if policy.include_geometry {
                arcwall_geometry_from_partition_wall(wall)
            } else {
                None
            };
            let storey_index = wall.base_elevation_feet().and_then(|elev| {
                crate::partition_arc_walls::storey_index_for_elevation(&building_storeys, elev)
            });
            let property_set = arcwall_property_set(wall);
            let name = format!("ArcWall-{id}");
            entities.push(entities::IfcEntity::BuildingElement {
                ifc_type: "IFCWALL".to_string(),
                name,
                type_guid: Some(id.to_string()),
                predefined_type: category_map::lookup("ArcWall")
                    .and_then(|m| m.predefined_type)
                    .map(str::to_string),
                storey_index,
                material_index: None,
                property_set,
                location_feet: geometry.as_ref().map(|(location, _, _)| *location),
                rotation_radians: geometry.as_ref().map(|(_, rotation, _)| *rotation),
                extrusion: geometry.map(|(_, _, extrusion)| extrusion),
                host_element_index: None,
                material_layer_set_index: None,
                material_profile_set_index: None,
                solid_shape: None,
                representation_map_index: None,
            });
        }
    }

    // #219 / RE-27 — every element whose record named exactly one
    // Revit `Level` is contained in that Level's storey. Runs before
    // the #213 elevation join because the file *states* this binding
    // where the elevation join infers one, and the elevation join
    // leaves an already-bound element alone.
    apply_record_level_reference_storeys(&mut entities, &building_storeys, &level_storey_bind);

    // #213 — element-record base elevations become storey elevations,
    // then bind. Runs after every element source has contributed so it
    // sees the whole record set, and before the geometry strip so the
    // no-geometry modes (where no record bbox was attached in the
    // first place) find nothing to bind and change nothing.
    apply_element_record_storeys(
        &mut entities,
        &mut building_storeys,
        &mut storey_properties,
        no_building_story,
    );
    put_parts_with_their_wholes(&mut entities);
    // B63: the family instances in a room are contained in its space (RE-551).
    export_content::contain_in_spaces(&mut entities, &record_handoffs);
    // B54: a family instance's connectors are ports, joined or not.
    attach_family_instance_ports(rf, &mut entities, &element_type_ids, &carrier_joins);
    // RE-541: the zones that group its spaces.
    attach_zones(rf, &mut entities);
    // RE-543: each reinforcing bar along its own line, and the groups that hold them.
    let revit_version = rf.basic_file_info().ok().map(|info| info.version);
    let bars = reinforcing_bars::attach(
        rf,
        &mut entities,
        &building_storeys,
        &mut materials,
        revit_version,
    );
    // #824: the openings a face-hosted door's or window's symbol cuts in the
    // element whose face hosts it.
    attach_hosted_cut_openings(rf, &mut entities);
    // RE-321: the openings a rectangular wall opening, a cabinet, a door in
    // a second wall and a curtain wall cut in a wall, which nothing fills.
    let early_opening_cuts = policy
        .include_geometry
        .then(|| opening_cuts_through_hosts(&entities, &record_handoffs));
    let wall_cut_openings_left_out = match &early_opening_cuts {
        Some(cuts) => {
            wall_cut_openings::attach_wall_cut_openings(rf, &mut entities, cuts, &record_handoffs)
        }
        None => Default::default(),
    };
    // RE-599: the model groups, once every element and opening they hold is there.
    model_groups::attach(rf, &mut entities);

    if policy.include_geometry {
        // RE-539: the grid lines that cross each storey.
        grids::attach(rf, &mut entities, &building_storeys, revit_version);
    } else {
        export_content::strip_building_element_geometry(&mut entities);
    }

    let recovered_units = recover_project_units(rf);
    let mut global_ids = revit_model_global_ids(
        rf,
        &entities,
        &building_storeys,
        &element_type_ids,
        &element_original_symbols,
        &element_flips,
    );
    reinforcing_bars::give_global_ids(rf, &bars, &mut global_ids);
    let (material_layer_sets, material_layer_usages) =
        material_layer_sets_from_layers(&mut entities, &element_layers, &mut materials);
    let mut material_constituent_sets =
        material_constituent_sets_from_types(&entities, &element_type_materials, &mut materials);
    let layer_constituent_sets = layer_materials_without_layer_sets(
        &mut entities,
        &element_layers,
        &unplaced_wall_layers,
        &material_constituent_sets,
        &mut materials,
    );
    material_constituent_sets.extend(layer_constituent_sets);
    let material_profile_sets =
        material_profile_sets_from_sections(&mut entities, &mut material_constituent_sets);
    let opening_cuts = early_opening_cuts
        .unwrap_or_else(|| opening_cuts_through_hosts(&entities, &record_handoffs));
    let filler_sizes = filler_sizes_from_handoffs(&record_handoffs);
    // RE-542: which way each door opens.
    door_operations::attach(rf, &mut entities, &filler_sizes);
    let mut wall_end_reads_unmarked = std::collections::BTreeMap::<String, usize>::new();
    for property in record_handoffs.values().flatten() {
        if let (export_content::WALL_END_NOT_MARKED_PROPERTY, entities::PropertyValue::Text(why)) =
            (property.name.as_str(), &property.value)
        {
            *wall_end_reads_unmarked.entry(why.clone()).or_insert(0) += 1;
        }
    }

    if policy.include_geometry {
        apply_placement_origins(&mut entities, &record_handoffs, &opening_cuts);
        // #1607: after everything that reads a wall's body or its openings.
        export_content::cut_wall_profiles(&mut entities);
    }
    let mut wall_profile_height_checks = std::collections::BTreeMap::<String, usize>::new();
    for property in record_handoffs.values().flatten() {
        if let (export_content::WALL_PROFILE_CHECK_PROPERTY, entities::PropertyValue::Text(key)) =
            (property.name.as_str(), &property.value)
        {
            *wall_profile_height_checks.entry(key.clone()).or_insert(0) += 1;
        }
    }

    Ok(IfcModel {
        project_name,
        description,
        entities,
        classifications,
        units: recovered_units.assignments,
        building_storeys,
        materials,
        material_layer_sets,
        material_profile_sets,
        representation_maps: Vec::new(),
        global_ids,
        element_layers,
        material_layer_usages,
        element_type_materials,
        element_type_ids,
        framing_members,
        sketched_runs,
        stairs_without_flights,
        type_property_sets: Default::default(),
        type_entity_sets,
        material_constituent_sets,
        opening_cuts,
        opening_solids: Default::default(),
        body_pieces,
        storey_properties,
        filler_sizes,
        wall_cut_openings_left_out,
        wall_end_reads_unmarked,
        wall_profile_height_checks,
        port_joins_left_out,
        container_ramps,
        ramp_flight_widths,
        part_materials: Default::default(),
        site_reference: None,
        site_footprints: Default::default(),
    })
}

/// RE-361 (#1494): a door set in no wall is placed at its stored origin, as
/// Revit's export places it, where its hand-offs hold one
/// ([`export_content::PLACEMENT_ORIGIN_PROPERTIES`]). Its record box stays where
/// it is in the world: the body becomes the box's rectangle placed at the old
/// centre, turned with the element, so a saved mesh, which is taken in the
/// element's frame after this, is in the new frame. Run last, after the
/// storeys are bound by the element's base and the openings are cut, which
/// read the box's centre and base. A door that has gained a host, an opening,
/// a shape of its own or a representation map keeps its placement.
fn apply_placement_origins(
    entities: &mut [entities::IfcEntity],
    record_handoffs: &std::collections::BTreeMap<usize, Vec<entities::Property>>,
    opening_cuts: &std::collections::BTreeMap<usize, entities::OpeningCut>,
) {
    for (&index, handoffs) in record_handoffs {
        let [Some(ox), Some(oy), Some(oz)] =
            export_content::PLACEMENT_ORIGIN_PROPERTIES.map(|name| handoff_length(handoffs, name))
        else {
            continue;
        };
        if opening_cuts.contains_key(&index) {
            continue;
        }
        let Some(entities::IfcEntity::BuildingElement {
            ifc_type,
            location_feet: Some(location),
            rotation_radians,
            extrusion: Some(body),
            solid_shape,
            host_element_index: None,
            representation_map_index: None,
            property_set: Some(set),
            ..
        }) = entities.get_mut(index)
        else {
            continue;
        };
        if !ifc_type.eq_ignore_ascii_case("IfcDoor")
            || solid_shape.is_some()
            || body.profile_override.is_some()
        {
            continue;
        }
        let (sin, cos) = rotation_radians.unwrap_or(0.0).sin_cos();
        let (dx, dy) = (location[0] - ox, location[1] - oy);
        *solid_shape = Some(entities::SolidShape::PlacedExtrusion {
            profile: entities::ProfileDef::Rectangle {
                width_feet: body.width_feet,
                depth_feet: body.depth_feet,
            },
            origin_feet: [dx * cos + dy * sin, dy * cos - dx * sin, location[2] - oz],
            axis: [0.0, 0.0, 1.0],
            ref_direction: [1.0, 0.0, 0.0],
            depth_feet: body.height_feet,
        });
        *location = [ox, oy, oz];
        set.properties.push(entities::Property {
            name: export_content::PLACEMENT_ORIGIN_SOURCE_PROPERTY.into(),
            value: entities::PropertyValue::Text(
                export_content::NO_OPENING_PLACEMENT_ORIGIN_SOURCE.into(),
            ),
        });
    }
}

/// #227: each door or window whose body is a plain rectangular extrusion
/// cuts its host wall exactly through the wall's thickness. The host's plan
/// outline is measured along both axes of the filling element's frame; the
/// axis on which it is thin (at most 3 ft, and under half its extent on the
/// other axis) crosses the wall, and the opening takes the band the outline
/// covers there. The other axis and the height keep the body's size. A host
/// at an angle to the element, or curved, is thick on both axes and keeps
/// the body-shaped opening.
fn opening_cuts_through_hosts(
    entities: &[entities::IfcEntity],
    record_handoffs: &std::collections::BTreeMap<usize, Vec<entities::Property>>,
) -> std::collections::BTreeMap<usize, entities::OpeningCut> {
    const MAX_THICKNESS_FEET: f64 = 3.0;
    let mut cuts = std::collections::BTreeMap::new();
    for (index, entity) in entities.iter().enumerate() {
        let entities::IfcEntity::BuildingElement {
            ifc_type,
            host_element_index: Some(host),
            extrusion: Some(body),
            solid_shape: None,
            representation_map_index: None,
            location_feet: Some(location),
            rotation_radians,
            ..
        } = entity
        else {
            continue;
        };
        if body.profile_override.is_some() {
            continue;
        }
        let handoffs = record_handoffs
            .get(&index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let window_cut =
            |base: Option<entities::OpeningCut>| filler_type_cut(entity, handoffs, base).or(base);
        if let Some(cut) = tapered_host_window_cut(entity, handoffs, &entities[*host]) {
            if let Some(cut) = window_cut(Some(cut)) {
                cuts.insert(index, cut);
            }
            continue;
        }
        let Some(entities::IfcEntity::BuildingElement {
            location_feet: host_location,
            rotation_radians: host_rotation,
            ..
        }) = entities.get(*host)
        else {
            continue;
        };
        let Some((outline, _)) =
            body_geometry::element_body(&entities[*host], &[]).and_then(|host_body| {
                let host_placement = body_geometry::Placement::new(*host_location, *host_rotation);
                body_geometry::plan_outline(host_body, &host_placement)
            })
        else {
            if let Some(cut) = window_cut(None) {
                cuts.insert(index, cut);
            }
            continue;
        };
        let angle = rotation_radians.unwrap_or(0.0);
        let axes = [[angle.cos(), angle.sin()], [-angle.sin(), angle.cos()]];
        let band = |axis: [f64; 2]| {
            outline
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &(x, y)| {
                    let v = (x - location[0]) * axis[0] + (y - location[1]) * axis[1];
                    (lo.min(v), hi.max(v))
                })
        };
        let (x_band, y_band) = (band(axes[0]), band(axes[1]));
        let (x_width, y_width) = (x_band.1 - x_band.0, y_band.1 - y_band.0);
        // RE-225: where a window's symbol cuts a solid and no loop, Revit's
        // export cuts the opening to that solid: as deep across the wall as
        // the solid's Y extent, centred on the wall, and as tall as its Z
        // extent, down from the body's top (the BIM4LCA office's windows).
        // A door's keeps its box: on the office its solid gives none of
        // Revit's openings.
        let solid = cut_solid_size(handoffs).filter(|_| ifc_type.eq_ignore_ascii_case("IfcWindow"));
        let solid_z = solid.map(|[_, _, height]| [body.height_feet - height, height]);
        let cut = if y_width <= MAX_THICKNESS_FEET && y_width < x_width / 2.0 && y_width > 0.0 {
            Some(entities::OpeningCut {
                x_dim_feet: body.width_feet,
                y_dim_feet: solid.map_or(y_width, |[_, depth, _]| depth),
                centre_feet: [0.0, (y_band.0 + y_band.1) / 2.0],
                z_range_feet: solid_z,
            })
        } else if x_width <= MAX_THICKNESS_FEET && x_width < y_width / 2.0 && x_width > 0.0 {
            Some(entities::OpeningCut {
                x_dim_feet: solid.map_or(x_width, |[_, depth, _]| depth),
                y_dim_feet: body.depth_feet,
                centre_feet: [(x_band.0 + x_band.1) / 2.0, 0.0],
                z_range_feet: solid_z,
            })
        } else {
            None
        };
        let cut = if solid.is_some() {
            cut
        } else {
            window_cut(cut)
        };
        if let Some(cut) = cut {
            cuts.insert(index, cut);
        }
    }
    cuts
}

/// The extents along X, Y and Z of the solid a door's or window's symbol
/// cuts where it cuts no loop (RE-225,
/// [`export_content::CUT_SOLID_SIZE_PROPERTIES`]), feet.
fn cut_solid_size(handoffs: &[entities::Property]) -> Option<[f64; 3]> {
    let [width, depth, height] = export_content::CUT_SOLID_SIZE_PROPERTIES;
    Some([
        handoff_positive_length(handoffs, width)?,
        handoff_positive_length(handoffs, depth)?,
        handoff_positive_length(handoffs, height)?,
    ])
}

/// Each door's and window's `OverallWidth` and `OverallHeight` from its
/// hand-offs, by entity index, and whether its symbol cuts an outline.
///
/// RE-93, RE-94: they are its opening's, which Revit's export writes there.
/// RE-187: a door with no opening read takes its type's Width and Height,
/// which Revit's export writes there too. RE-215: before either, the extents
/// of the outline the symbol that draws it cuts, which Revit's exporter sizes
/// it from. #810: where the symbol cuts no loop and no opening is read, the
/// record box along its own X axis and its height, ahead of the type's size,
/// which on the BIM4LCA office is 10 mm short of Revit's. RE-318: where the
/// symbol's saved graphics hold lines of no category, their extent along X is
/// the width, ahead of the record box's.
fn filler_sizes_from_handoffs(
    record_handoffs: &std::collections::BTreeMap<usize, Vec<entities::Property>>,
) -> std::collections::BTreeMap<usize, entities::FillerSize> {
    let [.., width_key, height_key] = export_content::FILLER_OPENING_PROPERTIES;
    let [type_width, type_height] = export_content::DOOR_TYPE_SIZE_PROPERTIES;
    let [cut_width, cut_height] = export_content::CUT_LOOP_SIZE_PROPERTIES;
    let [box_width, box_height] = export_content::INSTANCE_BOX_SIZE_PROPERTIES;
    record_handoffs
        .iter()
        .filter_map(|(&index, handoffs)| {
            let length = |key: &str| handoff_positive_length(handoffs, key);
            let symbol_width = length(export_content::SYMBOL_WIRE_WIDTH_PROPERTY);
            let (height_feet, width_feet) = length(cut_height)
                .zip(length(cut_width))
                .or_else(|| length(height_key).zip(length(width_key)))
                .or_else(|| length(box_height).zip(symbol_width.or_else(|| length(box_width))))
                .or_else(|| length(type_height).zip(length(type_width)))?;
            Some((
                index,
                entities::FillerSize {
                    width_feet,
                    height_feet,
                    cut_loop: length(cut_width).is_some(),
                },
            ))
        })
        .collect()
}

/// A length property of an element's own property set, feet.
fn length_property(entity: &entities::IfcEntity, wanted: &str) -> Option<f64> {
    let entities::IfcEntity::BuildingElement {
        property_set: Some(set),
        ..
    } = entity
    else {
        return None;
    };
    set.properties
        .iter()
        .find_map(|property| match &property.value {
            entities::PropertyValue::LengthFeet(value) if property.name == wanted => Some(*value),
            _ => None,
        })
}

/// RE-89: a window's opening in a tapered wall (RE-86), as Revit's export
/// cuts it: a vertical box its host type's thickness deep across the wall,
/// centred on the window's own origin (RE-87), and the window's width along
/// it. On Snowdon Towers every Solar Wall window's opening is centred there.
/// `None` unless the filler is a window turned along its host's line with
/// its origin read, and the host is tapered with its thickness read.
fn tapered_host_window_cut(
    filler: &entities::IfcEntity,
    handoffs: &[entities::Property],
    host: &entities::IfcEntity,
) -> Option<entities::OpeningCut> {
    let entities::IfcEntity::BuildingElement {
        ifc_type,
        location_feet: Some(location),
        rotation_radians: Some(rotation),
        extrusion: Some(body),
        ..
    } = filler
    else {
        return None;
    };
    let entities::IfcEntity::BuildingElement {
        location_feet: Some(host_location),
        rotation_radians: Some(host_rotation),
        property_set: Some(host_set),
        ..
    } = host
    else {
        return None;
    };
    if !ifc_type.eq_ignore_ascii_case("IfcWindow")
        || !host_set.properties.iter().any(|property| {
            property.name == "BodySource"
                && matches!(&property.value, entities::PropertyValue::Text(source)
                    if source == export_content::WALL_TAPERED_BODY_SOURCE)
        })
    {
        return None;
    }
    let thickness = length_property(host, "Thickness").filter(|t| t.is_finite() && *t > 0.0)?;
    let [ox, oy] =
        export_content::INSTANCE_ORIGIN_PROPERTIES.map(|name| handoff_length(handoffs, name));
    let origin = [ox?, oy?];
    // The window must run along its host's line, either way.
    if (rotation - host_rotation).sin().abs() > 1e-6 {
        return None;
    }
    let host_left = [-host_rotation.sin(), host_rotation.cos()];
    let filler_left = [-rotation.sin(), rotation.cos()];
    let side = host_left[0] * filler_left[0] + host_left[1] * filler_left[1];
    let across = |point: [f64; 2]| {
        (point[0] - host_location[0]) * host_left[0] + (point[1] - host_location[1]) * host_left[1]
    };
    let offset = side * (across(origin) - across([location[0], location[1]]));
    offset.is_finite().then_some(entities::OpeningCut {
        x_dim_feet: body.width_feet,
        y_dim_feet: thickness,
        centre_feet: [0.0, offset],
        z_range_feet: None,
    })
}

/// A length among an element's hand-offs, feet.
fn handoff_length(handoffs: &[entities::Property], wanted: &str) -> Option<f64> {
    handoffs.iter().find_map(|property| match &property.value {
        entities::PropertyValue::LengthFeet(value) if property.name == wanted => Some(*value),
        _ => None,
    })
}

/// A real among an element's hand-offs.
fn handoff_real(handoffs: &[entities::Property], wanted: &str) -> Option<f64> {
    handoffs.iter().find_map(|property| match &property.value {
        entities::PropertyValue::Real(value) if property.name == wanted => Some(*value),
        _ => None,
    })
}

/// A positive length among an element's hand-offs, feet.
fn handoff_positive_length(handoffs: &[entities::Property], wanted: &str) -> Option<f64> {
    handoffs.iter().find_map(|property| match &property.value {
        entities::PropertyValue::PositiveLengthFeet(value) if property.name == wanted => {
            Some(*value)
        }
        _ => None,
    })
}

/// How far a window's record box may reach past the opening its type gives
/// it on each side, feet (RE-93): the frame and trim around the opening.
/// On Snowdon Towers it is 0.21 to 0.26 ft; a box further off, or short of
/// the opening, is a window placed otherwise (a sill moved off its type's
/// default), which keeps the opening `base` gives it.
pub const WINDOW_TRIM_MAX_FEET: f64 = 0.5;

/// RE-93, RE-94: a window's or door's opening as Revit's export cuts it,
/// from its type (`crate::partition_schema_mvp::FillerOpening`), centred
/// on its origin along its X axis. Across the wall it keeps `base`'s band,
/// or the body's depth. `None` unless the element reports its opening
/// ([`export_content::FILLER_OPENING_PROPERTIES`]), its width runs along
/// one of its body's axes, and its record box holds the opening with at
/// most [`WINDOW_TRIM_MAX_FEET`] to spare on each side and at top and
/// bottom. An opening that's the outline its own symbol cuts
/// ([`export_content::FILLER_OPENING_OWN_LOOP_PROPERTY`]) needs only its middle
/// in the box, which a shutter or a sill can make much larger (RE-593).
fn filler_type_cut(
    filler: &entities::IfcEntity,
    handoffs: &[entities::Property],
    base: Option<entities::OpeningCut>,
) -> Option<entities::OpeningCut> {
    let entities::IfcEntity::BuildingElement {
        ifc_type,
        location_feet: Some(location),
        rotation_radians,
        extrusion: Some(body),
        ..
    } = filler
    else {
        return None;
    };
    if !ifc_type.eq_ignore_ascii_case("IfcWindow") && !ifc_type.eq_ignore_ascii_case("IfcDoor") {
        return None;
    }
    let [cx, cy, ax, ay, base_z, width, height] = export_content::FILLER_OPENING_PROPERTIES;
    let centre = [handoff_length(handoffs, cx)?, handoff_length(handoffs, cy)?];
    let [ax, ay] = [handoff_real(handoffs, ax)?, handoff_real(handoffs, ay)?];
    let base_z = handoff_length(handoffs, base_z)?;
    let width = handoff_positive_length(handoffs, width)?;
    let height = handoff_positive_length(handoffs, height)?;
    let angle = rotation_radians.unwrap_or(0.0);
    let local_x = [angle.cos(), angle.sin()];
    let local_y = [-angle.sin(), angle.cos()];
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let offset = [centre[0] - location[0], centre[1] - location[1]];
    let along_x = (dot([ax, ay], local_x).abs() - 1.0).abs() <= 1e-6;
    let along_y = (dot([ax, ay], local_y).abs() - 1.0).abs() <= 1e-6;
    // An opening edge on the box's own edge fits, whatever the round-off.
    let spare = -1e-6..=WINDOW_TRIM_MAX_FEET;
    let own_loop = handoffs
        .iter()
        .any(|property| property.name == export_content::FILLER_OPENING_OWN_LOOP_PROPERTY);
    let fits = |lo: f64, hi: f64, box_lo: f64, box_hi: f64| {
        if own_loop {
            (box_lo..=box_hi).contains(&((lo + hi) / 2.0))
        } else {
            spare.contains(&(lo - box_lo)) && spare.contains(&(box_hi - hi))
        }
    };
    let z0 = base_z - location[2];
    if !fits(z0, z0 + height, 0.0, body.height_feet) {
        return None;
    }
    // `base` crosses the wall on the axis the window's width does not run
    // along, or it is not this window's wall.
    if along_x && base.is_none_or(|cut| cut.x_dim_feet == body.width_feet) {
        let c = dot(offset, local_x);
        let half = body.width_feet / 2.0;
        fits(c - width / 2.0, c + width / 2.0, -half, half).then(|| {
            let (y_dim_feet, y_centre) = base.map_or((body.depth_feet, 0.0), |cut| {
                (cut.y_dim_feet, cut.centre_feet[1])
            });
            entities::OpeningCut {
                x_dim_feet: width,
                y_dim_feet,
                centre_feet: [c, y_centre],
                z_range_feet: Some([z0, height]),
            }
        })
    } else if along_y && base.is_none_or(|cut| cut.y_dim_feet == body.depth_feet) {
        let c = dot(offset, local_y);
        let half = body.depth_feet / 2.0;
        fits(c - width / 2.0, c + width / 2.0, -half, half).then(|| {
            let (x_dim_feet, x_centre) = base.map_or((body.width_feet, 0.0), |cut| {
                (cut.x_dim_feet, cut.centre_feet[0])
            });
            entities::OpeningCut {
                x_dim_feet,
                y_dim_feet: width,
                centre_feet: [x_centre, c],
                z_range_feet: Some([z0, height]),
            }
        })
    } else {
        None
    }
}

/// RE-82: one constituent set per distinct set of type materials, for each
/// element with no layer set, profile set or single material. Constituents
/// are in name order, as Revit's export writes them; materials not yet in
/// `materials` are added by name.
/// Material profile sets for the steel members drawn as their type's I
/// section (RE-103, RE-104, RE-105): one per type, named after it, pairing
/// its one material with the I its body is. Each such member takes the
/// profile set in place of its material constituent set, so it is written
/// with an `IfcMaterialProfileSetUsage`. A member whose constituent set holds
/// other than one material keeps it.
fn material_profile_sets_from_sections(
    entities: &mut [entities::IfcEntity],
    constituent_sets: &mut Vec<entities::MaterialConstituentSet>,
) -> Vec<entities::MaterialProfileSet> {
    let mut sets: Vec<entities::MaterialProfileSet> = Vec::new();
    for (entity_index, entity) in entities.iter_mut().enumerate() {
        let entities::IfcEntity::BuildingElement {
            property_set: Some(property_set),
            extrusion,
            solid_shape,
            material_profile_set_index,
            ..
        } = entity
        else {
            continue;
        };
        let text = |wanted: &str| {
            property_set
                .properties
                .iter()
                .find_map(|property| match &property.value {
                    entities::PropertyValue::Text(text) if property.name == wanted => {
                        Some(text.clone())
                    }
                    _ => None,
                })
        };
        if text("SectionShape").as_deref() != Some("I") {
            continue;
        }
        let Some(type_name) = text("TypeName") else {
            continue;
        };
        let profile = match (solid_shape.as_ref(), extrusion.as_ref()) {
            (
                Some(entities::SolidShape::PlacedExtrusion {
                    profile: profile @ entities::ProfileDef::IShape { .. },
                    ..
                }),
                _,
            ) => profile.clone(),
            (
                None,
                Some(entities::Extrusion {
                    profile_override: Some(profile @ entities::ProfileDef::IShape { .. }),
                    ..
                }),
            ) => profile.clone(),
            _ => continue,
        };
        let Some(constituents) = constituent_sets
            .iter_mut()
            .find(|set| set.elements.contains(&entity_index))
        else {
            continue;
        };
        let [material_index] = constituents.material_indices[..] else {
            continue;
        };
        constituents
            .elements
            .retain(|&element| element != entity_index);
        let existing = sets.iter().position(|set| {
            set.name == type_name
                && set.profiles.iter().all(|held| {
                    held.material_index == material_index && held.profile.as_ref() == Some(&profile)
                })
        });
        let index = existing.unwrap_or_else(|| {
            sets.push(entities::MaterialProfileSet {
                name: type_name.clone(),
                description: None,
                profiles: vec![entities::MaterialProfile {
                    material_index,
                    profile_name: type_name.clone(),
                    description: None,
                    profile: Some(profile.clone()),
                }],
            });
            sets.len() - 1
        });
        *material_profile_set_index = Some(index);
    }
    constituent_sets.retain(|set| !set.elements.is_empty());
    sets
}

fn material_constituent_sets_from_types(
    entities: &[entities::IfcEntity],
    element_type_materials: &std::collections::BTreeMap<u32, Vec<String>>,
    materials: &mut Vec<MaterialInfo>,
) -> Vec<entities::MaterialConstituentSet> {
    let mut sets: Vec<entities::MaterialConstituentSet> = Vec::new();
    let mut set_of: std::collections::BTreeMap<Vec<usize>, usize> = Default::default();
    for (entity_index, entity) in entities.iter().enumerate() {
        let entities::IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            material_index: None,
            material_layer_set_index: None,
            material_profile_set_index: None,
            ..
        } = entity
        else {
            continue;
        };
        let Some(names) = type_guid
            .as_deref()
            .and_then(|tag| tag.parse::<u32>().ok())
            .and_then(|id| element_type_materials.get(&id))
        else {
            continue;
        };
        // RE-550: revit-ifc gives a covering one material, its first solid's, or none where
        // that has none. Which solid is the first isn't read, so one of several gets none.
        let unnamed = |name: &String| name == crate::partition_type_materials::UNNAMED_MATERIAL;
        if ifc_type == "IFCCOVERING" && (names.len() != 1 || names.iter().any(unnamed)) {
            continue;
        }
        let mut sorted: Vec<&String> = names.iter().collect();
        sorted.sort();
        sorted.dedup();
        let indices: Vec<usize> = sorted
            .into_iter()
            .map(
                |name| match materials.iter().position(|m| &m.name == name) {
                    Some(found) => found,
                    None => {
                        materials.push(MaterialInfo {
                            name: name.clone(),
                            color_packed: None,
                            transparency: None,
                        });
                        materials.len() - 1
                    }
                },
            )
            .collect();
        let set = *set_of.entry(indices.clone()).or_insert_with(|| {
            sets.push(entities::MaterialConstituentSet {
                material_indices: indices,
                names: Vec::new(),
                elements: Vec::new(),
            });
            sets.len() - 1
        });
        sets[set].elements.push(entity_index);
    }
    sets
}

/// The index of the material named `name` in `materials`, added with the
/// band's colour when it is not there yet; a material that has no colour
/// takes the band's.
fn layer_material_index(band: &LayerBand, name: &str, materials: &mut Vec<MaterialInfo>) -> usize {
    match materials.iter().position(|m| m.name == name) {
        Some(found) => {
            let material = &mut materials[found];
            if material.color_packed.is_none() && band.color_packed.is_some() {
                material.color_packed = band.color_packed;
                material.transparency = Some(band.transparency);
            }
            found
        }
        None => {
            materials.push(MaterialInfo {
                name: name.to_string(),
                color_packed: band.color_packed,
                transparency: band.color_packed.map(|_| band.transparency),
            });
            materials.len() - 1
        }
    }
}

/// RE-88: a wall whose layers are read but whose body is not a layer set
/// (tapered, curved, cut or profiled, RE-86, RE-75) takes them as Revit's
/// export does for any wall: a type of one layer its material, and a type
/// of several an unnamed constituent set of its layers, exterior first,
/// each named after its material and a material's k-th occurrence " (k)"
/// after it. On Snowdon Towers that is Revit's association on every wall
/// rvt-rs writes a layer set for (143 of 143 single materials, 823 of 824
/// constituent sets with the same materials, order and names).
///
/// Left alone: an element with a layer set, a material, a profile set or a
/// constituent set already (`taken`), a floor's, roof's or ceiling's
/// stacked layers, and a type with any layer whose material name is not
/// read.
fn layer_materials_without_layer_sets(
    entities: &mut [entities::IfcEntity],
    element_layers: &std::collections::BTreeMap<u32, ElementLayers>,
    unplaced_wall_layers: &std::collections::BTreeMap<u32, Vec<LayerBand>>,
    taken: &[entities::MaterialConstituentSet],
    materials: &mut Vec<MaterialInfo>,
) -> Vec<entities::MaterialConstituentSet> {
    let taken: std::collections::BTreeSet<usize> = taken
        .iter()
        .flat_map(|set| set.elements.iter().copied())
        .collect();
    let mut sets: Vec<entities::MaterialConstituentSet> = Vec::new();
    let mut set_of: std::collections::BTreeMap<(Vec<usize>, Vec<String>), usize> =
        Default::default();
    for (index, entity) in entities.iter_mut().enumerate() {
        let entities::IfcEntity::BuildingElement {
            type_guid,
            material_index,
            material_layer_set_index: None,
            material_profile_set_index: None,
            ..
        } = entity
        else {
            continue;
        };
        if material_index.is_some() || taken.contains(&index) {
            continue;
        }
        let id = type_guid.as_deref().and_then(|tag| tag.parse::<u32>().ok());
        let Some(layers) = id
            .and_then(|id| element_layers.get(&id))
            .filter(|layers| !layers.stacked)
            .map(|layers| &layers.layers)
            .or_else(|| id.and_then(|id| unplaced_wall_layers.get(&id)))
            .filter(|layers| !layers.is_empty())
        else {
            continue;
        };
        let Some(names) = layers
            .iter()
            .map(|band| band.name.clone())
            .collect::<Option<Vec<String>>>()
        else {
            continue;
        };
        let indices: Vec<usize> = layers
            .iter()
            .zip(&names)
            .map(|(band, name)| layer_material_index(band, name, materials))
            .collect();
        if let [only] = indices.as_slice() {
            *material_index = Some(*only);
            continue;
        }
        let mut seen: std::collections::BTreeMap<&str, usize> = Default::default();
        let labels: Vec<String> = names
            .iter()
            .map(|name| {
                let count = seen.entry(name.as_str()).or_insert(0);
                *count += 1;
                if *count == 1 {
                    name.clone()
                } else {
                    format!("{name} ({count})")
                }
            })
            .collect();
        let set = *set_of
            .entry((indices.clone(), labels.clone()))
            .or_insert_with(|| {
                sets.push(entities::MaterialConstituentSet {
                    material_indices: indices,
                    names: labels,
                    elements: Vec::new(),
                });
                sets.len() - 1
            });
        sets[set].elements.push(index);
    }
    sets
}

/// How a layered element's layers lie on its extruded body (RE-58): a
/// floor's, roof's or ceiling's from the top of the body down its third
/// axis; a wall's from its exterior face across the plan axis its exterior
/// normal runs along. `None` unless the layers add up to the body's
/// thickness within [`body_geometry::LAYER_THICKNESS_TOLERANCE_FEET`] and
/// a wall's exterior normal runs along one of its placement's plan axes.
fn material_layer_set_usage(
    layers: &ElementLayers,
    extrusion: &entities::Extrusion,
    rotation_radians: Option<f64>,
) -> Option<entities::MaterialLayerSetUsage> {
    let total: f64 = layers.layers.iter().map(|band| band.width_feet).sum();
    let fits =
        |extent: f64| (extent - total).abs() <= body_geometry::LAYER_THICKNESS_TOLERANCE_FEET;
    if layers.stacked {
        let height = extrusion.height_feet;
        return fits(height).then_some(entities::MaterialLayerSetUsage {
            direction: entities::LayerSetDirection::Axis3,
            positive: false,
            offset_feet: height,
        });
    }
    let (outer, _) = body_geometry::extrusion_rings(extrusion)?;
    let angle = rotation_radians.unwrap_or(0.0);
    let (cos, sin) = (angle.cos(), angle.sin());
    let [nx, ny] = layers.exterior_normal;
    let local = [nx * cos + ny * sin, -nx * sin + ny * cos];
    let (axis, direction, toward) = if local[1].abs() >= local[0].abs() {
        (1, entities::LayerSetDirection::Axis2, local[1])
    } else {
        (0, entities::LayerSetDirection::Axis1, local[0])
    };
    if local[1 - axis].abs() > 1e-6 {
        return None;
    }
    let coordinate = |p: &(f64, f64)| if axis == 0 { p.0 } else { p.1 };
    let (low, high) = outer
        .iter()
        .map(coordinate)
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
    if !fits(high - low) {
        return None;
    }
    Some(if toward > 0.0 {
        entities::MaterialLayerSetUsage {
            direction,
            positive: false,
            offset_feet: high,
        }
    } else {
        entities::MaterialLayerSetUsage {
            direction,
            positive: true,
            offset_feet: low,
        }
    })
}

/// A layer set's identity: its type name, and each layer's material and
/// thickness bits.
type LayerSetKey = (String, Vec<(Option<usize>, u64)>);

/// The material layer sets of layered elements (RE-58): one per type name
/// and layer sequence, shared by its elements, each layer with its material
/// where the material's name is read (added to `materials` with its colour
/// when it is not already there) and its thickness; and each element's
/// usage of its set, by entity index. An element with a single layer and no
/// named material gets none: the set would say only what its body does.
fn material_layer_sets_from_layers(
    entities: &mut [entities::IfcEntity],
    element_layers: &std::collections::BTreeMap<u32, ElementLayers>,
    materials: &mut Vec<MaterialInfo>,
) -> (
    Vec<entities::MaterialLayerSet>,
    std::collections::BTreeMap<usize, entities::MaterialLayerSetUsage>,
) {
    let mut sets: Vec<entities::MaterialLayerSet> = Vec::new();
    let mut set_of: std::collections::BTreeMap<LayerSetKey, usize> =
        std::collections::BTreeMap::new();
    let mut usages = std::collections::BTreeMap::new();
    for (index, entity) in entities.iter_mut().enumerate() {
        let entities::IfcEntity::BuildingElement {
            type_guid,
            extrusion: Some(extrusion),
            rotation_radians,
            material_layer_set_index,
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        let Some(layers) = type_guid
            .as_deref()
            .and_then(|tag| tag.parse::<u32>().ok())
            .and_then(|id| element_layers.get(&id))
        else {
            continue;
        };
        if layers.layers.len() < 2 && layers.layers.iter().all(|band| band.name.is_none()) {
            continue;
        }
        let Some(usage) = material_layer_set_usage(layers, extrusion, *rotation_radians) else {
            continue;
        };
        let type_name = property_set
            .as_ref()
            .and_then(|set| {
                set.properties
                    .iter()
                    .find_map(|property| match &property.value {
                        entities::PropertyValue::Text(text)
                            if property.name == export_content::TYPE_NAME_PROPERTY =>
                        {
                            Some(text.clone())
                        }
                        _ => None,
                    })
            })
            .unwrap_or_default();
        let key: Vec<(Option<usize>, u64)> = layers
            .layers
            .iter()
            .map(|band| {
                let material = band.name.as_ref().map(|name| {
                    match materials.iter().position(|m| &m.name == name) {
                        Some(found) => {
                            let material = &mut materials[found];
                            if material.color_packed.is_none() && band.color_packed.is_some() {
                                material.color_packed = band.color_packed;
                                material.transparency = Some(band.transparency);
                            }
                            found
                        }
                        None => {
                            materials.push(MaterialInfo {
                                name: name.clone(),
                                color_packed: band.color_packed,
                                transparency: band.color_packed.map(|_| band.transparency),
                            });
                            materials.len() - 1
                        }
                    }
                });
                (material, band.width_feet.to_bits())
            })
            .collect();
        // Revit names a layer set `Family:Type` (RE-61).
        let set_name = match &layers.system_family {
            Some(family) if !type_name.is_empty() => format!("{family}:{type_name}"),
            _ => type_name,
        };
        let set = *set_of
            .entry((set_name.clone(), key.clone()))
            .or_insert_with(|| {
                sets.push(entities::MaterialLayerSet {
                    name: set_name,
                    layers: key
                        .iter()
                        .map(|&(material_index, width)| entities::MaterialLayer {
                            material_index,
                            thickness_feet: f64::from_bits(width),
                            name: None,
                        })
                        .collect(),
                    description: None,
                });
                sets.len() - 1
            });
        *material_layer_set_index = Some(set);
        usages.insert(index, usage);
    }
    (sets, usages)
}

/// The GlobalId each element of `rf` stores in its own parameters (RE-540), empty on a
/// release whose parameters aren't read.
fn stored_element_global_ids(rf: &mut crate::RevitFile) -> std::collections::BTreeMap<u32, String> {
    let (Ok(release), Ok(records)) = (rf.layout_release(), crate::elem_table::parse_records(rf))
    else {
        return Default::default();
    };
    let declared = crate::elem_table::declared_ids(&records);
    crate::partition_ifc_export_overrides::scan_element_global_ids(rf, release, &declared)
        .unwrap_or_default()
}

/// Revit's own GlobalIds (RE-48): for each building element whose `Tag`
/// is an ElementId the file gives one to, by entity index, and for each
/// storey whose name is exactly one Level's (Revit keeps Level names
/// unique), that Level's. A Tag carried by more than one entity, such as
/// the further pieces of a slab (#331), goes to the first, so no GlobalId
/// is written twice.
fn revit_model_global_ids(
    rf: &mut crate::RevitFile,
    entities: &[entities::IfcEntity],
    storeys: &[Storey],
    element_type_ids: &std::collections::BTreeMap<u32, u32>,
    element_original_symbols: &std::collections::BTreeMap<u32, u32>,
    element_flips: &std::collections::BTreeMap<u32, bool>,
) -> RevitGlobalIds {
    let mut out = RevitGlobalIds {
        document: rf
            .basic_file_info()
            .ok()
            .and_then(|info| info.document_guid().map(str::to_owned)),
        ..RevitGlobalIds::default()
    };
    out.revit_version = rf.basic_file_info().ok().map(|info| info.version);
    let levels = match rf.layout_release().ok() {
        Some(version) => crate::partition_level_records::recover_partition_levels(rf, version)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    // #878: the GlobalIds the file stores, which Revit's export writes.
    let stored = crate::revit_global_ids::stored_global_ids(
        rf,
        &levels.iter().map(|level| level.element_id).collect(),
    );
    // RE-459: where the file stores none, Revit's export gives the project, the
    // building and the site the project's own GUID with the fake id of each
    // XORed in, on the releases it was measured on.
    let revit_year = out.revit_version.unwrap_or(0);
    let project_guid = crate::revit_global_ids::project_guid_of(rf)
        .filter(|_| crate::revit_global_ids::PROJECT_GUID_RELEASES.contains(&revit_year));
    let project_level = |stored: &Option<String>, fake_id: i32| {
        stored.clone().or_else(|| {
            project_guid
                .map(|guid| crate::revit_global_ids::revit_ifc_global_id(guid, fake_id as u32))
        })
    };
    out.project = project_level(&stored.project, crate::revit_global_ids::PROJECT_ELEMENT_ID);
    out.site = project_level(&stored.site, crate::revit_global_ids::SITE_ELEMENT_ID);
    out.building = project_level(
        &stored.building,
        crate::revit_global_ids::BUILDING_ELEMENT_ID,
    );
    let ids = crate::revit_global_ids::revit_global_ids(rf).unwrap_or_default();
    let revit_version = revit_year;
    // RE-459: the storeys of a file of 2017 to 2022 are the project's GUID with
    // the Level's ElementId XORed in, and of 2023 to 2027 each Level's own
    // episode's; before that, or after, none is written and the writer derives it.
    let from_project = project_guid
        .filter(|_| crate::revit_global_ids::PROJECT_GUID_STOREY_RELEASES.contains(&revit_year));
    for (index, storey) in storeys.iter().enumerate() {
        let mut named = levels.iter().filter(|level| level.name == storey.name);
        if let (Some(level), None) = (named.next(), named.next()) {
            let global_id = stored
                .levels
                .get(&level.element_id)
                .cloned()
                .or_else(|| {
                    from_project.map(|guid| {
                        crate::revit_global_ids::revit_ifc_global_id(guid, level.element_id)
                    })
                })
                .or_else(|| {
                    ids.get(&level.element_id).cloned().filter(|_| {
                        crate::revit_global_ids::STOREY_EPISODE_RELEASES.contains(&revit_year)
                    })
                });
            if let Some(global_id) = global_id {
                out.storeys.insert(index, global_id);
            }
        }
    }
    if ids.is_empty() {
        return out;
    }
    let mut first: std::collections::BTreeMap<u32, usize> = Default::default();
    // Revit's exporter reads no stored GlobalId of a curtain wall.
    let mut curtain_walls: std::collections::BTreeSet<u32> = Default::default();
    for (index, entity) in entities.iter().enumerate() {
        let id = match entity {
            entities::IfcEntity::BuildingElement {
                type_guid: Some(tag),
                ifc_type,
                ..
            } => match tag.parse::<u32>() {
                // RE-543: a bar's is made from its element's, which its group may have.
                Ok(_) if ifc_type == "IFCREINFORCINGBAR" => continue,
                Ok(id) => {
                    if ifc_type == "IFCCURTAINWALL" {
                        curtain_walls.insert(id);
                    }
                    id
                }
                Err(_) => continue,
            },
            // RE-538, RE-541, RE-543: a system's, zone's or group's GlobalId is its own
            // element's.
            entities::IfcEntity::DistributionSystem { id, .. }
            | entities::IfcEntity::Zone { id, .. }
            | entities::IfcEntity::Group { id, .. } => *id,
            _ => continue,
        };
        first.entry(id).or_insert(index);
    }
    // RE-540: an element that stores a GlobalId has that one, unless an element of a
    // lower id has it: a pipe that is split keeps its parent's in both halves. One whose
    // own is taken that way has none here, and the writer derives it. Nor does a stored
    // one stand where the project, a storey or a type has it.
    let own_ids = stored_element_global_ids(rf);
    let types = element_type_ids.values().filter_map(|id| ids.get(id));
    let above = [&out.project, &out.building, &out.site];
    let reserved: std::collections::BTreeSet<String> = types
        .chain(out.storeys.values())
        .chain(above.into_iter().flatten())
        .cloned()
        .collect();
    let mut taken: std::collections::BTreeSet<&str> = Default::default();
    for (id, index) in &first {
        let free = |global_id: &&String| !taken.contains(global_id.as_str());
        let stored = own_ids
            .get(id)
            .filter(|own| !curtain_walls.contains(id) && !reserved.contains(*own))
            .filter(free);
        if let Some(global_id) = stored.or_else(|| ids.get(id).filter(free)) {
            taken.insert(global_id);
            out.elements.insert(*index, global_id.clone());
        }
    }
    for type_id in element_type_ids.values() {
        if let Some(global_id) = ids.get(type_id) {
            out.types.insert(*type_id, global_id.clone());
        }
    }
    // RE-167: Revit gives a family instance's type its original symbol's
    // GlobalId, and a door's or window's a hash of it with the door's flip
    // (B72). An instance that uses its own geometry has no original symbol;
    // its type, a door's too, is a sub-element of it (`InstanceAsType`).
    let mut doors_and_windows: std::collections::BTreeSet<u32> = Default::default();
    // RE-545: a family written as a covering, a stair or a slab keeps its one type.
    let mut of_one_type: std::collections::BTreeSet<u32> = Default::default();
    // The doors and windows set in a host: RE-167 says only that a door with
    // no host is not flipped.
    let mut hosted: std::collections::BTreeSet<u32> = Default::default();
    for entity in entities {
        let entities::IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            host_element_index,
            ..
        } = entity
        else {
            continue;
        };
        if revit_version < 2024
            && matches!(ifc_type.as_str(), "IFCCOVERING" | "IFCSTAIR" | "IFCSLAB")
        {
            of_one_type.extend(tag.parse::<u32>());
        }
        if ifc_type != "IFCDOOR" && ifc_type != "IFCWINDOW" {
            continue;
        }
        if let Ok(id) = tag.parse::<u32>() {
            doors_and_windows.insert(id);
            if host_element_index.is_some() {
                hosted.insert(id);
            }
        }
    }
    for (element, original) in element_original_symbols {
        if of_one_type.contains(element) {
            continue;
        }
        if *original == crate::partition_schema_mvp::INSTANCE_GEOMETRY {
            if let Some(global_id) = ids.get(element).and_then(|own| {
                crate::revit_global_ids::sub_element_global_id(own, INSTANCE_AS_TYPE)
            }) {
                out.element_types.insert(*element, global_id);
            }
            continue;
        }
        let Some(global_id) = ids.get(original) else {
            continue;
        };
        if doors_and_windows.contains(element) && revit_version < 2024 {
            // RE-545: before 2024 the symbol that draws a door or window is of one side
            // already. Up to 2021 its type is a sub-element of it. Revit 2022's and 2023's
            // exporters don't agree on theirs, so its GlobalId is one of rvt-rs's own.
            let style = if revit_version <= 2021 {
                crate::revit_global_ids::sub_element_global_id(global_id, DOOR_STYLE)
            } else {
                let key = format!("rvt-rs: the type drawn by {global_id}");
                Some(crate::revit_global_ids::hashed_global_id(&key))
            };
            out.element_types
                .extend(style.map(|style| (*element, style)));
        } else if doors_and_windows.contains(element) {
            // A hosted door whose flip was not read (its host's frame or its
            // facing) gets no Revit GlobalId for its type rather than one
            // hashed with a guessed flip; the writer derives one (#1947).
            let flipped = match element_flips.get(element) {
                Some(&flipped) => flipped,
                None if hosted.contains(element) => continue,
                None => false,
            };
            out.element_types.insert(
                *element,
                door_type_global_id(global_id, flipped, revit_version),
            );
        } else if element_type_ids.get(element) != Some(original) {
            out.element_types.insert(*element, global_id.clone());
        }
    }
    out
}

/// revit-ifc's sub-element index for a family instance written as its own
/// type (`IFCFamilyInstanceSubElements.InstanceAsType`).
const INSTANCE_AS_TYPE: u16 = 2048;

/// revit-ifc's sub-element index for the type of a door or window
/// (`IFCDoorSubElements.DoorStyle`, `IFCWindowSubElements.WindowStyle`), up to its 22.5
/// and in its 23.1. Its 22.6 and 23.2.3 hash the type's GlobalId, as later ones do
/// (`door_type_global_id`).
const DOOR_STYLE: u16 = 21;

/// How far, in feet, a cut solid's corner may lie from its plan footprint's
/// and its ends from the host's faces (#824).
const HOSTED_CUT_TOLERANCE_FEET: f64 = 1e-6;

/// A prism's plan outline, counter-clockwise, with its lowest and highest Z.
type PrismFootprint = (Vec<(f64, f64)>, f64, f64);

/// The plan footprint of a cut solid placed by `transform`, where the solid
/// is a prism standing upright: the convex hull of its vertices in plan,
/// counter-clockwise, when every vertex lies on one of its corners, with the
/// solid's lowest and highest Z. `None` for any other solid.
fn prism_footprint(
    vertices: &[[f64; 3]],
    transform: &crate::partition_instance_transforms::InstanceTransform,
) -> Option<PrismFootprint> {
    let placed: Vec<[f64; 3]> = vertices
        .iter()
        .map(|v| {
            [0, 1, 2].map(|i| {
                transform.origin[i] + (0..3).map(|j| transform.axes[j][i] * v[j]).sum::<f64>()
            })
        })
        .collect();
    let low = placed.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let high = placed
        .iter()
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let mut points: Vec<(f64, f64)> = placed.iter().map(|p| (p[0], p[1])).collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    points.dedup_by(|a, b| {
        (a.0 - b.0).abs() <= HOSTED_CUT_TOLERANCE_FEET
            && (a.1 - b.1).abs() <= HOSTED_CUT_TOLERANCE_FEET
    });
    if points.len() < 3 {
        return None;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    // Andrew's monotone chain, lower then upper.
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for pass in [false, true] {
        let start = hull.len();
        let ordered: Vec<(f64, f64)> = if pass {
            points.iter().rev().copied().collect()
        } else {
            points.clone()
        };
        for point in ordered {
            while hull.len() >= start + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
    }
    let on_corner = |p: &(f64, f64)| {
        hull.iter().any(|c| {
            (c.0 - p.0).abs() <= HOSTED_CUT_TOLERANCE_FEET
                && (c.1 - p.1).abs() <= HOSTED_CUT_TOLERANCE_FEET
        })
    };
    (hull.len() >= 3 && points.iter().all(on_corner)).then_some((hull, low, high))
}

/// Write the opening each face-hosted door or window cuts in the element
/// whose face hosts it (#824), as Revit's export writes it: the plan
/// footprint of the solid its symbol cuts
/// ([`crate::native_symbol_cuts::face_hosted_cuts`]), placed by the
/// instance's transform (RE-87), extruded up through the host in the host's
/// frame and tagged with the host's ElementId. Only where that solid is a
/// prism standing upright through the host's whole thickness and the host is
/// one element drawn as an extrusion; any other cut is left out. On the
/// BIM4LCA office, roof 2991742's four 600 mm hatch openings.
fn attach_hosted_cut_openings(rf: &mut crate::RevitFile, entities: &mut Vec<entities::IfcEntity>) {
    let candidates: std::collections::BTreeSet<u64> = entities
        .iter()
        .filter_map(|entity| match entity {
            entities::IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if ifc_type == "IFCDOOR" || ifc_type == "IFCWINDOW" => tag.parse().ok(),
            _ => None,
        })
        .collect();
    let Ok(cuts) = crate::native_symbol_cuts::face_hosted_cuts(rf, &candidates) else {
        return;
    };
    if cuts.is_empty() {
        return;
    }
    let revit_version = rf.layout_release().unwrap_or(0);
    let ids = cuts
        .iter()
        .filter_map(|cut| u32::try_from(cut.instance).ok())
        .collect();
    let Ok(transforms) =
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
    else {
        return;
    };
    let mut openings = Vec::new();
    // Revit's export names each after its host and its place among the
    // host's openings, the cutting instance with the highest ElementId first:
    // `Basic Roof:YP-1:2991742:1` is hatch 2896992's, `:4` hatch 2053330's.
    // The place is among every cut naming the host, counted before any is
    // declined below: an opening that is not written still takes its number,
    // so the ones after it keep Revit's names and GlobalIds (#1947).
    let mut cut_counts: std::collections::BTreeMap<u64, u32> = Default::default();
    let mut cuts = cuts;
    cuts.sort_by_key(|cut| std::cmp::Reverse(cut.instance));
    // The one building element carrying each tag (`None` where several do),
    // found once: each cut scanned every entity for its host, cuts × entities
    // (#1845). The openings join `entities` only after the loop.
    let mut holders: std::collections::HashMap<&str, Option<usize>> = Default::default();
    for (index, entity) in entities.iter().enumerate() {
        if let entities::IfcEntity::BuildingElement {
            type_guid: Some(held),
            ..
        } = entity
        {
            holders
                .entry(held.as_str())
                .and_modify(|holder| *holder = None)
                .or_insert(Some(index));
        }
    }
    for cut in cuts {
        let number = {
            let count = cut_counts.entry(cut.host).or_insert(0);
            *count += 1;
            *count
        };
        let Some(transform) = u32::try_from(cut.instance)
            .ok()
            .and_then(|id| transforms.get(&id))
        else {
            continue;
        };
        let Some((footprint, low, high)) = prism_footprint(&cut.vertices, transform) else {
            continue;
        };
        let tag = cut.host.to_string();
        let Some(&Some(host)) = holders.get(tag.as_str()) else {
            continue;
        };
        let entity = &entities[host];
        let entities::IfcEntity::BuildingElement {
            name,
            location_feet: Some([x, y, z]),
            rotation_radians,
            extrusion: Some(body),
            solid_shape: None,
            ..
        } = entity
        else {
            continue;
        };
        let depth = body.height_feet;
        if !depth.is_finite()
            || depth <= 0.0
            || low > z + HOSTED_CUT_TOLERANCE_FEET
            || high < z + depth - HOSTED_CUT_TOLERANCE_FEET
        {
            continue;
        }
        let (sin, cos) = (-rotation_radians.unwrap_or(0.0)).sin_cos();
        let outline_feet = footprint
            .iter()
            .map(|(px, py)| {
                let (dx, dy) = (px - x, py - y);
                (dx * cos - dy * sin, dx * sin + dy * cos)
            })
            .collect();
        openings.push(entities::IfcEntity::HostedCutOpening {
            host,
            number,
            tag,
            name: format!("{name}:{number}"),
            outline_feet,
            depth_feet: depth,
        });
    }
    entities.extend(openings);
}

/// Give each family instance written as a distribution element or a proxy a
/// port for each of its symbol's connectors that Revit's export writes one
/// for, with its flow direction, joined or not; the writer skips a port a
/// join has already given it. The ducts' and pipes' ports, written by then,
/// take their flow direction from the same pass
/// (`crate::native_connectors::connector_ports`, RE-212), and then every
/// joined pair is given Revit's directions ([`apply_partner_directions`]). A
/// file whose release the native record path does not read keeps the ports
/// of its joins only, with no direction.
fn attach_family_instance_ports(
    rf: &mut crate::RevitFile,
    entities: &mut Vec<entities::IfcEntity>,
    element_type_ids: &std::collections::BTreeMap<u32, u32>,
    carrier_joins: &std::collections::BTreeSet<export_content::CarrierJoin>,
) {
    let mut carriers = std::collections::BTreeSet::new();
    let instances: Vec<(usize, u32, u32)> = entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| {
            let entities::IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } = entity
            else {
                return None;
            };
            if !export_content::is_distribution_element(ifc_type)
                && ifc_type != "IFCBUILDINGELEMENTPROXY"
            {
                return None;
            }
            let id = tag.parse::<u32>().ok()?;
            if ifc_type == "IFCCABLECARRIERFITTING" {
                carriers.insert(u64::from(id));
            }
            Some((index, id, *element_type_ids.get(&id)?))
        })
        .collect();
    let segments: std::collections::BTreeSet<u64> = entities
        .iter()
        .filter_map(|entity| match entity {
            entities::IfcEntity::Port { id, .. } => Some(u64::from(*id)),
            _ => None,
        })
        .collect();
    if instances.is_empty() && segments.is_empty() {
        return;
    }
    let symbols = instances
        .iter()
        .map(|(_, id, symbol)| (u64::from(*id), u64::from(*symbol)))
        .collect();
    let Ok(read) = crate::native_connectors::connector_ports(rf, &symbols, &carriers, &segments)
    else {
        return;
    };
    for entity in entities.iter_mut() {
        let entities::IfcEntity::Port {
            id,
            index,
            predefined_type,
            flow_direction,
            system_type,
            ..
        } = entity
        else {
            continue;
        };
        if predefined_type.as_deref() == Some(crate::native_connectors::CABLE_CARRIER_PORT) {
            continue;
        }
        if let Some(calculation) = read.segments.get(&(u64::from(*id), *index)) {
            if let Some(direction) = calculation.direction {
                *flow_direction =
                    crate::native_connectors::flow_direction_of(direction).map(str::to_string);
            }
            *system_type = calculation
                .system_type
                .and_then(crate::native_connectors::distribution_system_of)
                .map(str::to_string);
        }
    }
    // #869: a connector no placed duct or pipe port joins is at its point in
    // its symbol, through the instance's transform (RE-87).
    // A duct's tap (RE-371) is on its axis, not where the element tapped into
    // it puts its own connector: it places none.
    let placed: std::collections::BTreeSet<(u32, u32)> = entities
        .iter()
        .filter_map(|entity| match entity {
            entities::IfcEntity::Port {
                element,
                id,
                index,
                location_feet: Some(_),
                ..
            } if !(*index >= 2
                && matches!(
                    entities.get(*element),
                    Some(entities::IfcEntity::BuildingElement { ifc_type, .. })
                        if ifc_type == "IFCDUCTSEGMENT"
                )) =>
            {
                Some((*id, *index))
            }
            _ => None,
        })
        .collect();
    let mut joined_to_placed = std::collections::BTreeSet::new();
    for entity in entities.iter() {
        if let entities::IfcEntity::PortConnection {
            a_id,
            a_index,
            b_id,
            b_index,
            ..
        } = entity
        {
            if placed.contains(&(*a_id, *a_index)) {
                joined_to_placed.insert((*b_id, *b_index));
            }
            if placed.contains(&(*b_id, *b_index)) {
                joined_to_placed.insert((*a_id, *a_index));
            }
        }
    }
    let revit_version = rf.layout_release().unwrap_or(0);
    let transforms = if PORT_PLACEMENT_REVIT_VERSIONS.contains(&revit_version) {
        let ids = instances.iter().map(|(_, id, _)| *id).collect();
        crate::partition_instance_transforms::scan_instance_transforms(rf, revit_version, &ids)
            .unwrap_or_default()
    } else {
        std::collections::BTreeMap::new()
    };
    for (element, id, _) in instances {
        let transform = transforms.get(&id);
        for port in read.instances.get(&u64::from(id)).into_iter().flatten() {
            let place = transform
                .zip(port.frame)
                .filter(|_| !joined_to_placed.contains(&(id, port.index)))
                .map(|(transform, frame)| {
                    let through = |v: [f64; 3]| {
                        [0, 1, 2].map(|i| (0..3).map(|j| transform.axes[j][i] * v[j]).sum::<f64>())
                    };
                    let offset = through(frame.origin);
                    (
                        [0, 1, 2].map(|i| transform.origin[i] + offset[i]),
                        through(frame.z_axis),
                    )
                });
            entities.push(entities::IfcEntity::Port {
                element,
                id,
                index: port.index,
                predefined_type: Some(
                    crate::native_connectors::port_type_of_domain(port.domain).to_string(),
                ),
                flow_direction: port.flow_direction.map(str::to_string),
                location_feet: place.map(|(point, _)| point),
                direction: place.map(|(_, axis)| axis),
                system_type: port.system_type.map(str::to_string),
            });
        }
    }
    // RE-526: a conduit or cable tray joined to equipment at a connector with a port.
    for join in carrier_joins {
        let ((element, id, index), (_, other, other_index)) = (join.carrier, join.equipment);
        let ported = |id: u32, index: u32| {
            read.instances
                .get(&u64::from(id))
                .is_some_and(|ports| ports.iter().any(|port| port.index == index))
        };
        if !ported(other, other_index) {
            continue;
        }
        // A fitting is an instance, whose ports are written above.
        if !ported(id, index) {
            entities.push(entities::IfcEntity::Port {
                element,
                id,
                index,
                predefined_type: Some(crate::native_connectors::CABLE_CARRIER_PORT.to_string()),
                flow_direction: Some("SOURCEANDSINK".to_string()),
                location_feet: None,
                direction: None,
                system_type: Some(crate::native_connectors::CABLE_CARRIER_SYSTEM.to_string()),
            });
        }
        let mut ends = [join.carrier, join.equipment];
        ends.sort();
        let [(a, a_id, a_index), (b, b_id, b_index)] = ends;
        entities.push(entities::IfcEntity::PortConnection {
            a,
            a_id,
            a_index,
            b,
            b_id,
            b_index,
        });
    }
    let segments = read.segments.keys().copied().collect();
    apply_partner_directions(entities, &segments);
    apply_partner_systems(entities);
    write_distribution_systems(entities, &read.systems);
}

/// Write each HVAC zone that holds an exported space (RE-541). A file with no MEP space
/// has no zone to look for.
fn attach_zones(rf: &mut crate::RevitFile, entities: &mut Vec<entities::IfcEntity>) {
    let is_mep_space = |set: &entities::PropertySet| {
        set.properties.iter().any(|property| {
            property.name == export_content::SPACE_KIND_PROPERTY
                && matches!(&property.value, entities::PropertyValue::Text(kind)
                    if kind == export_content::SPACE_KIND_MEP_SPACE)
        })
    };
    let spaces: std::collections::BTreeMap<u64, usize> = entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| match entity {
            entities::IfcEntity::BuildingElement {
                type_guid: Some(tag),
                property_set: Some(set),
                ..
            } if is_mep_space(set) => Some((tag.parse().ok()?, index)),
            _ => None,
        })
        .collect();
    if spaces.is_empty() {
        return;
    }
    for (id, zone) in crate::native_zones::zones(rf).unwrap_or_default() {
        let members: Vec<usize> = zone
            .spaces
            .iter()
            .filter_map(|space| spaces.get(space).copied())
            .collect();
        if let (Ok(id), false) = (u32::try_from(id), members.is_empty()) {
            entities.push(entities::IfcEntity::Zone {
                id,
                name: zone.name,
                spaces: members,
            });
        }
    }
}

/// Write each of `systems` that has an exported member as Revit's IFC4 exports do
/// (RE-538), in place of the `IfcSystem` its data object gave (RE-162) where there is
/// one. That one's members are not kept: on `rme_advanced` the data objects put a curtain
/// wall, two stairs and a duct in two air systems that Revit's export has in neither.
fn write_distribution_systems(
    entities: &mut Vec<entities::IfcEntity>,
    systems: &std::collections::BTreeMap<u64, crate::native_connectors::MepSystem>,
) {
    let mut by_id: std::collections::HashMap<u32, usize> = Default::default();
    let mut held: std::collections::HashMap<u32, usize> = Default::default();
    for (index, entity) in entities.iter().enumerate() {
        match entity {
            entities::IfcEntity::BuildingElement {
                type_guid: Some(tag),
                ..
            } => {
                if let Ok(id) = tag.parse() {
                    by_id.entry(id).or_insert(index);
                }
            }
            entities::IfcEntity::System { id, .. } => {
                held.insert(*id, index);
            }
            _ => {}
        }
    }
    let narrow = |id: &u64| u32::try_from(*id).ok();
    for (id, system) in systems {
        let Some(id) = narrow(id) else {
            continue;
        };
        let members: std::collections::BTreeSet<usize> = system
            .members
            .iter()
            .filter_map(|member| by_id.get(&narrow(member)?).copied())
            .collect();
        // One with no exported member isn't written, and with no members here it takes
        // the place of the one its data object gave, which isn't either.
        let at = held.get(&id).copied();
        if members.is_empty() && at.is_none() {
            continue;
        }
        let entity = entities::IfcEntity::DistributionSystem {
            id,
            name: system.name.clone(),
            object_type: system.type_name.clone(),
            predefined_type: system.predefined_type.map(str::to_string),
            members: members.into_iter().collect(),
            ports: system
                .ports
                .iter()
                .filter_map(|(element, index)| Some((narrow(element)?, *index)))
                .collect(),
        };
        match at {
            Some(index) => entities[index] = entity,
            None => entities.push(entity),
        }
    }
}

/// A duct or pipe port whose own system is not read (a family instance
/// whose record the native path does not decode, on 2015 to 2022) takes the
/// system of the port joined to it (RE-371): every one of the 2,634 joins of
/// Revit's export of Snowdon Towers HVAC joins two ports of the same
/// `SystemType`.
fn apply_partner_systems(entities: &mut [entities::IfcEntity]) {
    let mut systems: std::collections::BTreeMap<(u32, u32), String> =
        std::collections::BTreeMap::new();
    for entity in entities.iter() {
        if let entities::IfcEntity::Port {
            id,
            index,
            system_type: Some(system),
            ..
        } = entity
        {
            systems.insert((*id, *index), system.clone());
        }
    }
    let mut taken: std::collections::BTreeMap<(u32, u32), String> =
        std::collections::BTreeMap::new();
    for entity in entities.iter() {
        if let entities::IfcEntity::PortConnection {
            a_id,
            a_index,
            b_id,
            b_index,
            ..
        } = entity
        {
            for (own, other) in [
                ((*a_id, *a_index), (*b_id, *b_index)),
                ((*b_id, *b_index), (*a_id, *a_index)),
            ] {
                if let (false, Some(system)) = (systems.contains_key(&own), systems.get(&other)) {
                    taken.entry(own).or_insert_with(|| system.clone());
                }
            }
        }
    }
    for entity in entities.iter_mut() {
        if let entities::IfcEntity::Port {
            id,
            index,
            predefined_type,
            system_type: system_type @ None,
            ..
        } = entity
        {
            if matches!(predefined_type.as_deref(), Some("DUCT" | "PIPE")) {
                if let Some(system) = taken.get(&(*id, *index)) {
                    *system_type = Some(system.clone());
                }
            }
        }
    }
}

/// Releases a family instance's unjoined ports are placed on (#869): 2025,
/// the RE1 models', and 2024, the BIM4LCA office's, where all 43 such ports
/// are within 0.01 ft of Revit's with its axis. 2026 and 2027 (RE-346)
/// write 2025's records, and Autodesk's samples saved by them place every
/// port as their 2025 saves do.
const PORT_PLACEMENT_REVIT_VERSIONS: &[u32] = &[2024, 2025, 2026, 2027];

/// Two joined duct or pipe connectors have one flow between them (RE-533). revit-ifc
/// writes a join from whichever of its two elements it exports first, by that
/// element's own `Connector.Direction`: an `InPort` and an `OutPort`, or
/// `SOURCEANDSINK` on both where it is bidirectional. It exports elements in the
/// order of their ids, so the one with the lower ElementId decides, but where a
/// duct's or pipe's end (`segments`) has a direction: that one stands against the
/// direction a terminal's family names, as on 34 of the 35 joins where the two
/// differ. Where the first one's direction is not read, the other's stands.
fn apply_partner_directions(
    entities: &mut [entities::IfcEntity],
    segments: &std::collections::BTreeSet<(u64, u32)>,
) {
    type Connector = (u32, u32);
    let flows = |kind: Option<&str>| matches!(kind, Some("DUCT" | "PIPE"));
    let mut own: std::collections::BTreeMap<Connector, Option<String>> =
        std::collections::BTreeMap::new();
    for entity in entities.iter() {
        if let entities::IfcEntity::Port {
            id,
            index,
            predefined_type,
            flow_direction,
            ..
        } = entity
        {
            if flows(predefined_type.as_deref()) {
                own.insert((*id, *index), flow_direction.clone());
            }
        }
    }
    let opposite = |flow: &str| match flow {
        "SINK" => "SOURCE",
        "SOURCE" => "SINK",
        _ => "SOURCEANDSINK",
    };
    let mut joined: std::collections::BTreeMap<Connector, String> =
        std::collections::BTreeMap::new();
    for entity in entities.iter() {
        let entities::IfcEntity::PortConnection {
            a_id,
            a_index,
            b_id,
            b_index,
            ..
        } = entity
        else {
            continue;
        };
        let (a, b) = ((*a_id, *a_index), (*b_id, *b_index));
        let directed = |end: Connector| {
            segments.contains(&(u64::from(end.0), end.1))
                && matches!(own.get(&end), Some(Some(flow)) if flow != "SOURCEANDSINK")
        };
        let (first, second) = match (directed(a), directed(b)) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => (a.min(b), a.max(b)),
        };
        let (Some(of_first), Some(of_second)) = (own.get(&first), own.get(&second)) else {
            continue;
        };
        let (flow, other) = match (of_first, of_second) {
            (Some(flow), _) => (flow.clone(), opposite(flow).to_string()),
            (None, Some(flow)) => (opposite(flow).to_string(), flow.clone()),
            (None, None) => continue,
        };
        joined.insert(first, flow);
        joined.insert(second, other);
    }
    for entity in entities.iter_mut() {
        if let entities::IfcEntity::Port {
            id,
            index,
            flow_direction,
            ..
        } = entity
        {
            if let Some(flow) = joined.remove(&(*id, *index)) {
                *flow_direction = Some(flow);
            }
        }
    }
}

/// A door's or window's type GlobalId as Revit's exporter makes it
/// (revit-ifc `GUIDUtil`): MD5 of `<original symbol's GlobalId>Sub-element:
/// Flipped: <True|False>`, then ` InAssembly: False` from revit-ifc 25.4 on,
/// read as a .NET GUID. A file of Revit 2025 or later takes the suffix (RE1,
/// exported by Revit 2026), one of 2024 not (Core Interior, exported by
/// Revit 2024, all 138 of its doors and windows).
fn door_type_global_id(symbol_global_id: &str, flipped: bool, revit_version: u32) -> String {
    crate::revit_global_ids::hashed_global_id(&format!(
        "{symbol_global_id}Sub-element:Flipped: {}{}",
        if flipped { "True" } else { "False" },
        if revit_version >= 2025 {
            " InAssembly: False"
        } else {
            ""
        }
    ))
}

/// True when an emitted `IFCSLAB` carries no resolved thickness.
///
/// The property is written positively by the record-backed slab path
/// and negatively by the plan-loop annotation path, so a slab with
/// neither — or with `false` — is one whose extrusion depth rvt-rs
/// does not know.
fn slab_thickness_unresolved(entity: &entities::IfcEntity) -> bool {
    let entities::IfcEntity::BuildingElement {
        ifc_type,
        property_set,
        ..
    } = entity
    else {
        return false;
    };
    if ifc_type != "IFCSLAB" {
        return false;
    }
    !property_set.as_ref().is_some_and(|set| {
        set.properties.iter().any(|property| {
            property.name == "ThicknessResolved"
                && matches!(property.value, entities::PropertyValue::Boolean(true))
        })
    })
}

/// Property recorded on a building element whose body came from a
/// partition element record's bounding box.
pub(crate) const RECORD_BBOX_BODY_SOURCE: &str = "partition_element_record_bbox";

/// Property name carrying how an element reached its storey. Only
/// written when a storey was actually resolved, so its absence is the
/// honest "unbound" state rather than a claim of failure.
pub(crate) const STOREY_BIND_SOURCE_PROPERTY: &str = "StoreyBindSource";

/// Value of [`STOREY_BIND_SOURCE_PROPERTY`] for the #213 join.
pub(crate) const STOREY_BIND_RECORD_ELEVATION: &str = "record_base_elevation";

/// Value of [`STOREY_BIND_SOURCE_PROPERTY`] for a part of another element, such
/// as a stair's landing, whose record names no Level: its whole's storey (#2395).
pub(crate) const STOREY_BIND_AGGREGATE_WHOLE: &str = "aggregate_whole";

/// Value of [`STOREY_BIND_SOURCE_PROPERTY`] for the plate join —
/// see [`STOREY_BIND_TOP_FACE_TYPES`].
pub(crate) const STOREY_BIND_RECORD_TOP_ELEVATION: &str = "record_top_elevation";

/// IFC types whose record **top** face sits at the storey elevation.
///
/// Revit hangs a floor plate *below* the level that hosts it, so a
/// slab's recorded base is never a storey elevation while its top
/// often is. Measured over the 100 record-backed plates on
/// `2024_Core_Interior.rvt` against the storey Revit's own export
/// assigns each of them (#212, RE-22):
///
/// | join | bound | correct | wrong |
/// |---|---:|---:|---:|
/// | base `z` equals a recovered storey elevation | 0 | 0 | 0 |
/// | top `z` equals a recovered storey elevation | 51 | 51 | 0 |
///
/// The 49 that stay unbound sit either 2 in below their level (the
/// structural-slab / architectural-topping interface) or on one of
/// the four storeys #213's column-derived elevation set does not
/// contain. They keep `storey_index: None` rather than being placed
/// by proximity.
const STOREY_BIND_TOP_FACE_TYPES: &[&str] = &["IFCSLAB", "IFCSHADINGDEVICE"];

/// IFC types whose recorded base elevation *is* a storey elevation.
///
/// Measured on `2024_Core_Interior.rvt` against the fifteen
/// `IfcBuildingStorey.Elevation` values in Revit's own export, over the
/// element records the #211 instance rule selects:
///
/// | category | distinct base elevations | equal to a storey | not a storey |
/// |---|---:|---:|---:|
/// | `OST_Columns` | 11 | 11 | 0 |
/// | `OST_Doors` | 11 | 11 | 0 |
/// | `OST_Walls` | 13 | 12 (adds −40 ft) | 1 (56.4167 ft) |
/// | `OST_Windows` | 6 | 0 | 6 (sill heights: 80.73, 95.73, …) |
///
/// A window sits at its sill height above the level that hosts it, so
/// its record base is never a storey elevation; a wall may start
/// mid-storey. Only `IFCCOLUMN` therefore *supplies* elevations, which
/// keeps #213's measured "no false positives" claim exactly as it was
/// recorded. Every record-bodied element still *binds* to the
/// resulting set by exact match — see [`record_base_elevation_feet`].
const STOREY_ELEVATION_SOURCE_TYPES: &[&str] = &["IFCCOLUMN"];

/// Measured base elevation of an element that is allowed to define a
/// storey elevation (see [`STOREY_ELEVATION_SOURCE_TYPES`]).
fn record_storey_elevation_source_feet(entity: &entities::IfcEntity) -> Option<f64> {
    let entities::IfcEntity::BuildingElement { ifc_type, .. } = entity else {
        return None;
    };
    if !STOREY_ELEVATION_SOURCE_TYPES.contains(&ifc_type.as_str()) {
        return None;
    }
    record_base_elevation_feet(entity)
}

/// Measured elevation an element binds to a storey by, plus the
/// [`STOREY_BIND_SOURCE_PROPERTY`] value that says which face it is.
///
/// Plates bind by their top face
/// ([`STOREY_BIND_TOP_FACE_TYPES`]); everything else binds by its
/// base, exactly as #213 recorded.
fn record_storey_bind_elevation_feet(entity: &entities::IfcEntity) -> Option<(f64, &'static str)> {
    let base = record_base_elevation_feet(entity)?;
    let entities::IfcEntity::BuildingElement {
        ifc_type,
        extrusion,
        ..
    } = entity
    else {
        return None;
    };
    if !STOREY_BIND_TOP_FACE_TYPES.contains(&ifc_type.as_str()) {
        return Some((base, STOREY_BIND_RECORD_ELEVATION));
    }
    // Fail closed: without a recovered body there is no top face to
    // bind by, and the base is known not to be a storey elevation.
    let height = extrusion.as_ref()?.height_feet;
    if !height.is_finite() || height <= 0.0 {
        return None;
    }
    Some((base + height, STOREY_BIND_RECORD_TOP_ELEVATION))
}

/// Measured base elevation of an element whose body came from a
/// record bbox, in feet.
fn record_base_elevation_feet(entity: &entities::IfcEntity) -> Option<f64> {
    let entities::IfcEntity::BuildingElement {
        property_set,
        location_feet,
        ..
    } = entity
    else {
        return None;
    };
    // A wall whose joins resolved (RE-26) and a column its joined
    // walls cut (#239, RE-29) carry a different `BodySource`, and
    // both are still record-backed bodies: the wall solver only moves
    // the two plan ends of the run, and on the recorded edge no
    // column cut moves the box's `z` at either end — all 256 agree
    // with Revit's own world `z` exactly — so the elevation this
    // reads is the same byte in every case. So is a beam drawn as its record
    // box along its line (RE-328): it is still placed at the record box's
    // plan centre and base, so `location_feet` is that base exactly as for
    // the record box it replaces. It is listed so that these beams bind by
    // their base as they did before that body; leaving it out would change
    // a written value (their storey binding), listing it changes none. A
    // column or beam drawn as its type's I or hollow section is the same: the
    // section replaces the record box's footprint and must fit it, and the
    // element stays at the box's plan centre and base (#1947).
    let from_record = property_set.as_ref().is_some_and(|set| {
        set.properties.iter().any(|property| {
            property.name == "BodySource"
                && matches!(
                    &property.value,
                    entities::PropertyValue::Text(text)
                        if text == RECORD_BBOX_BODY_SOURCE
                            || text == export_content::BEAM_BOX_BODY_SOURCE
                            || text == crate::element_record_wall_joins::WALL_BODY_JOIN_TRIMMED
                            || text == crate::element_record_column_cuts::COLUMN_BODY_JOIN_CUT
                            || text == crate::element_record_beam_cuts::BEAM_BODY_COLUMN_CUT
                            || text == export_content::COLUMN_I_SECTION_BODY_SOURCE
                            || text == export_content::COLUMN_HOLLOW_SECTION_BODY_SOURCE
                )
        })
    });
    if !from_record {
        return None;
    }
    location_feet.map(|[_, _, z]| z)
}

/// #218 / RE-24: replace the storey list with the Revit `Level`
/// elements recovered from the partition streams, names and
/// elevations together.
///
/// Fail closed twice over:
///
/// - `crate::partition_level_records::scan_partition_levels` returns
///   nothing unless every standalone `OST_Levels` record owns exactly
///   one accepted name/elevation block and no two levels share an
///   elevation. A partial recovery is never emitted as a smaller
///   building.
/// - Storey indices recorded against the previous list are dropped,
///   because they no longer refer to the same storeys.
///
/// Unlike [`apply_element_record_storeys`] this pairs a *name* with an
/// elevation, because the file states the pairing: the elevation is
/// read out of a parameter block whose owner slot carries the Level's
/// own `ElementId`, so nothing is joined by rank. See
/// `reports/element-framing/RE-24-level-records.md`.
///
/// Returns whether Levels were recovered. The storeys it then leaves are the
/// file's, none at all where no Level is a building story (#1842).
fn apply_partition_level_storeys(
    rf: &mut crate::RevitFile,
    revit_version: u32,
    entities: &mut [entities::IfcEntity],
    building_storeys: &mut Vec<Storey>,
    level_storey_bind: &mut crate::level_bind::LevelStoreyBind,
    storey_properties: &mut std::collections::BTreeMap<usize, entities::StoreyProperties>,
) -> bool {
    let Ok(levels) = crate::partition_level_records::recover_partition_levels(rf, revit_version)
    else {
        return false;
    };
    if levels.is_empty() {
        return false;
    }
    for entity in entities.iter_mut() {
        if let entities::IfcEntity::BuildingElement { storey_index, .. } = entity {
            *storey_index = None;
        }
    }
    // RE-118: only a building story is a storey of Revit's export. Revit's
    // exporter walks the Levels by elevation, ties by ElementId, as
    // `recover_partition_levels` returns them. It gives a Level that is not a
    // building story the nearest building story below it. One below every
    // building story gets none, and its elements are contained in the
    // building (revit-ifc, CLEANROOM.md source 5:
    // `Exporter.BeginDocumentExportCommon`, `LevelUtil.FindAllLevels`; #1842).
    let mut level_ids = Vec::new();
    let mut storeys = Vec::new();
    let mut below: Option<usize> = None;
    for level in levels {
        if level.building_story == Some(false) {
            if let Some(index) = below {
                level_storey_bind.record_level(Some(level.element_id), index);
            }
            continue;
        }
        // The Level's own ElementId is what a building element's record
        // names (#219, RE-27), so the storey it became is reachable by id
        // rather than by rank or elevation.
        let index = storeys.len();
        level_storey_bind.record_level(Some(level.element_id), index);
        level_ids.push((index, level.element_id));
        storeys.push(Storey {
            name: level.name,
            elevation_feet: level.elevation_feet,
        });
        below = Some(index);
    }
    *building_storeys = storeys;
    // W7, RE-275: what each Level's own record gives its storey.
    *storey_properties = storey_properties::read(rf, &level_ids);
    // The storeys' read is the export's last native extraction: a Revit 2015
    // to 2023 file's named parameters made the first (#1237). The definition
    // pass they shared is dropped so the rest of the export does not hold it.
    // The project's display units come from that pass too, so they are read,
    // and memoised, before it goes; read after, they walk the file again (#1816).
    rf.project_units();
    rf.forget_native_definitions();
    true
}

/// Value of [`STOREY_BIND_SOURCE_PROPERTY`] for the #219 join.
pub(crate) const STOREY_BIND_RECORD_LEVEL_REFERENCE: &str = "record_level_reference";

/// #219 / RE-27: contain each element in the storey of the Revit
/// `Level` its partition element record names.
///
/// The record's counted reference list at `+0x88` carries the host
/// Level as a plain ElementId slot;
/// `crate::element_record_level_refs::unique_level_reference` accepts
/// it when exactly one recovered Level is named. A column or wall that
/// names two, its base and top constraint, takes its base constraint
/// (`crate::element_record_level_refs::base_constraint_level`, RE-59).
///
/// Fail closed twice more here:
///
/// - a named Level that is not in `level_storey_bind` — which holds
///   only the fifteen Levels #218's recovery validated — binds nothing;
/// - an index outside `building_storeys` binds nothing.
///
/// Measured on `2024_Core_Interior.rvt` against the #213 / #212
/// elevation join, over every element both joins answer: 537 of 537
/// agree, 0 disagree. See
/// `reports/element-framing/RE-27-level-reference-storey-bind.md`.
fn apply_record_level_reference_storeys(
    entities: &mut [entities::IfcEntity],
    building_storeys: &[Storey],
    level_storey_bind: &crate::level_bind::LevelStoreyBind,
) {
    if level_storey_bind.is_empty() {
        return;
    }
    let in_site: std::collections::HashSet<usize> = entities
        .iter()
        .find_map(|entity| match entity {
            entities::IfcEntity::SiteGround { surfaces, .. } => Some(surfaces.iter().copied()),
            _ => None,
        })
        .into_iter()
        .flatten()
        .collect();
    for (entity_index, entity) in entities.iter_mut().enumerate() {
        if in_site.contains(&entity_index) {
            continue;
        }
        let Some(level_id) = record_level_element_id(entity) else {
            continue;
        };
        let Some(index) = level_storey_bind.storey_index_for_level_id(level_id) else {
            continue;
        };
        if index >= building_storeys.len() {
            continue;
        }
        if let entities::IfcEntity::BuildingElement {
            storey_index,
            property_set,
            ..
        } = entity
        {
            *storey_index = Some(index);
            if let Some(set) = property_set.as_mut() {
                set.properties.push(entities::Property {
                    name: STOREY_BIND_SOURCE_PROPERTY.into(),
                    value: entities::PropertyValue::Text(STOREY_BIND_RECORD_LEVEL_REFERENCE.into()),
                });
            }
        }
    }
}

/// How many exported elements, parts of an aggregate left out, reached
/// their storey by each join, for the storey warning.
#[derive(Debug, Default)]
struct StoreyBindCounts {
    /// Through the Level ElementId the record names (#219, RE-27).
    level_reference: usize,
    /// Through a measured base or top elevation (#213, #212).
    elevation: usize,
    /// In a storey with no `StoreyBindSource`.
    other: usize,
    /// In no storey: contained in the building.
    unbound: usize,
}

impl StoreyBindCounts {
    /// The warning's clause on the elements. It names every join that
    /// placed at least one element and says "all" where one placed them
    /// all, so a count of zero is never described.
    fn sentence(&self) -> String {
        const LEVEL_REFERENCE: &str = "reached their storey through the Level ElementId their \
             own element record names (#219, RE-27; the base constraint where it names two, RE-59)";
        let total = self.level_reference + self.elevation + self.other + self.unbound;
        if self.level_reference == total {
            return format!("all {total} element(s) {LEVEL_REFERENCE}.");
        }
        let mut clauses = vec![format!(
            "{} of the {total} element(s) {LEVEL_REFERENCE}",
            self.level_reference
        )];
        if self.elevation > 0 {
            clauses.push(format!(
                "{} through a measured elevation match (#213)",
                self.elevation
            ));
        }
        if self.other > 0 {
            clauses.push(format!("{} through another rule", self.other));
        }
        if self.unbound > 0 {
            clauses.push(format!(
                "{} reached no storey and are contained in the building",
                self.unbound
            ));
        }
        let last = clauses.pop().unwrap_or_default();
        match clauses.len() {
            0 => format!("{last}."),
            1 => format!("{} and {last}.", clauses[0]),
            _ => format!("{}, and {last}.", clauses.join(", ")),
        }
    }
}

/// How an emitted element reached its storey, when it reached one.
fn storey_bind_source(entity: &entities::IfcEntity) -> Option<&str> {
    let entities::IfcEntity::BuildingElement { property_set, .. } = entity else {
        return None;
    };
    property_set
        .as_ref()?
        .properties
        .iter()
        .find_map(|property| {
            if property.name != STOREY_BIND_SOURCE_PROPERTY {
                return None;
            }
            match &property.value {
                entities::PropertyValue::Text(text) => Some(text.as_str()),
                _ => None,
            }
        })
}

/// The host `Level` ElementId an emitted element carries, when its
/// record named exactly one (#219, RE-27).
fn record_level_element_id(entity: &entities::IfcEntity) -> Option<u32> {
    let entities::IfcEntity::BuildingElement { property_set, .. } = entity else {
        return None;
    };
    property_set
        .as_ref()?
        .properties
        .iter()
        .find_map(|property| {
            if property.name != crate::element_record_level_refs::LEVEL_ELEMENT_ID_PROPERTY {
                return None;
            }
            match property.value {
                entities::PropertyValue::Integer(value) => u32::try_from(value).ok(),
                _ => None,
            }
        })
}

/// #213: derive storey elevations from the element-record bounding-box
/// distribution, then contain each recorded element in the storey whose
/// elevation matches its base.
///
/// Both halves fail closed:
///
/// - The storey set is replaced **only** when the recovered storeys
///   carry no elevation of their own (all at one value, which on the
///   current corpora means every Level row defaulted to 0.0) and at
///   least `crate::element_record_storeys::MIN_DISTINCT_ELEVATIONS`
///   distinct elevations were measured. A file whose ArcWall trailers
///   already gave real elevations keeps them, and so does a file whose
///   recovered Levels include no building story (`no_building_story`): it
///   has no storey, as Revit's export of it has none (#1842).
/// - Binding is an exact elevation match, and an element whose base
///   matches no storey — or matches more than one — keeps
///   `storey_index: None` and falls to the writer's default container.
///
/// Level *names* are not paired with the measured elevations unless
/// there is exactly one name per elevation; see
/// `crate::element_record_storeys` for why a rank join is not
/// defensible on `2024_Core_Interior.rvt`.
fn apply_element_record_storeys(
    entities: &mut [entities::IfcEntity],
    building_storeys: &mut Vec<Storey>,
    storey_properties: &mut std::collections::BTreeMap<usize, entities::StoreyProperties>,
    no_building_story: bool,
) {
    use crate::element_record_storeys as records;

    let measured = records::distinct_base_elevations_feet(
        entities
            .iter()
            .filter_map(record_storey_elevation_source_feet),
    );
    if measured.len() < records::MIN_DISTINCT_ELEVATIONS {
        return;
    }

    if !no_building_story && records::storeys_lack_elevation_evidence(building_storeys) {
        let level_names: Vec<String> = building_storeys
            .iter()
            .map(|storey| storey.name.clone())
            .collect();
        let recovery = records::storeys_from_base_elevations(&measured, &level_names);
        if recovery.storeys.is_empty() {
            return;
        }
        // Storey indices recorded against the previous list no longer
        // mean anything; drop them rather than silently re-point an
        // element at an unrelated storey.
        for entity in entities.iter_mut() {
            if let entities::IfcEntity::BuildingElement { storey_index, .. } = entity {
                *storey_index = None;
            }
        }
        // A Level's type name belongs to the storey that Level became, by
        // index; none of the replacement list's storeys is that Level.
        storey_properties.clear();
        *building_storeys = recovery.storeys;
    }

    let wholes = step_writer::aggregate_wholes(entities);
    for (index, entity) in entities.iter_mut().enumerate() {
        // A stair's landing is a part of the stair, on the stair's storey,
        // wherever its top is (#2395).
        if wholes.contains_key(&index) {
            continue;
        }
        // An element the #219 reference join already placed keeps that
        // storey: the file states it, this join infers it.
        if matches!(
            entity,
            entities::IfcEntity::BuildingElement {
                storey_index: Some(_),
                ..
            }
        ) {
            continue;
        }
        let Some((elevation, bind_source)) = record_storey_bind_elevation_feet(entity) else {
            continue;
        };
        let Some(index) = records::unique_storey_index_for_elevation(building_storeys, elevation)
        else {
            continue;
        };
        if let entities::IfcEntity::BuildingElement {
            storey_index,
            property_set,
            ..
        } = entity
        {
            *storey_index = Some(index);
            if let Some(set) = property_set.as_mut() {
                set.properties.push(entities::Property {
                    name: STOREY_BIND_SOURCE_PROPERTY.into(),
                    value: entities::PropertyValue::Text(bind_source.into()),
                });
            }
        }
    }
}

/// Put each part of another element that is in no storey yet, such as a stair's
/// landing, in its whole's ([`STOREY_BIND_AGGREGATE_WHOLE`], #2395). The writer
/// reaches a part through its whole either way; a reader of the model reads the
/// part's own.
fn put_parts_with_their_wholes(entities: &mut [entities::IfcEntity]) {
    for (part, whole) in step_writer::aggregate_wholes(entities) {
        let Some(entities::IfcEntity::BuildingElement {
            storey_index: Some(storey),
            ..
        }) = entities.get(whole)
        else {
            continue;
        };
        let storey = *storey;
        if let Some(entities::IfcEntity::BuildingElement {
            storey_index: storey_index @ None,
            property_set,
            ..
        }) = entities.get_mut(part)
        {
            *storey_index = Some(storey);
            if let Some(set) = property_set.as_mut() {
                set.properties.push(entities::Property {
                    name: STOREY_BIND_SOURCE_PROPERTY.into(),
                    value: entities::PropertyValue::Text(STOREY_BIND_AGGREGATE_WHOLE.into()),
                });
            }
        }
    }
}

/// Placeholder thickness used only when the ArcWall trailer has no
/// recoverable width (RE-15 / #88: exact 4/6/8/10/12″ values were
/// falsified in standard trailers). Callers must surface this via
/// property-set / diagnostics — it is not a decoded value. WallType
/// width join remains future work.
pub(crate) const UNRESOLVED_ARCWALL_THICKNESS_FEET: f64 = 8.0 / 12.0;

fn collect_partition_building_storey_names(rf: &mut crate::RevitFile) -> Vec<String> {
    let Ok(records) = rf.partition_string_records() else {
        return Vec::new();
    };
    crate::partition_name_candidates::building_storey_name_candidates(
        records.iter().map(|r| r.value.as_str()),
    )
}

fn arcwall_property_set(
    wall: &crate::partition_arc_walls::PartitionArcWall,
) -> Option<entities::PropertySet> {
    let mut properties = Vec::new();
    if let Some(id) = wall.element_id() {
        properties.push(entities::Property {
            name: "ElementId".into(),
            value: entities::PropertyValue::Integer(id as i64),
        });
    }
    if let Some(id) = wall.type_id() {
        properties.push(entities::Property {
            name: "TypeId".into(),
            value: entities::PropertyValue::Integer(id as i64),
        });
    }
    if let Some(elev) = wall.base_elevation_feet() {
        properties.push(entities::Property {
            name: "BaseElevation".into(),
            value: entities::PropertyValue::LengthFeet(elev),
        });
    }
    if let Some(height) = wall.height_feet() {
        properties.push(entities::Property {
            name: "UnconnectedHeight".into(),
            value: entities::PropertyValue::LengthFeet(height),
        });
    }
    properties.push(entities::Property {
        name: "ThicknessResolved".into(),
        value: entities::PropertyValue::Boolean(wall.thickness_feet().is_some()),
    });
    properties.push(entities::Property {
        name: "PartitionOffset".into(),
        value: entities::PropertyValue::Integer(wall.offset as i64),
    });
    properties.push(entities::Property {
        name: "PartitionStream".into(),
        value: entities::PropertyValue::Text(wall.partition.clone()),
    });
    if properties.is_empty() {
        None
    } else {
        Some(entities::PropertySet {
            name: "RvtArcWall".into(),
            properties,
        })
    }
}

fn arcwall_geometry_from_partition_wall(
    wall: &crate::partition_arc_walls::PartitionArcWall,
) -> Option<([f64; 3], f64, entities::Extrusion)> {
    arcwall_geometry_from_record(&wall.record, wall.thickness_feet())
}

fn arcwall_geometry_from_record(
    record: &crate::arc_wall_record::ArcWallRecord,
    thickness_feet: Option<f64>,
) -> Option<([f64; 3], f64, entities::Extrusion)> {
    let (sx, sy, sz) = record.start_point();
    let (ex, ey, ez) = record.end_point();
    if ![sx, sy, sz, ex, ey, ez]
        .into_iter()
        .all(|coord| coord.is_finite())
    {
        return None;
    }

    let length_feet = from_decoded::wall_segment_length_feet([sx, sy], [ex, ey]);
    if !length_feet.is_finite() || length_feet < 0.01 {
        return None;
    }

    // Height must come from the record Z delta — do not invent 10 ft.
    let height_feet = record.height_feet()?;
    let depth_feet = thickness_feet.unwrap_or(UNRESOLVED_ARCWALL_THICKNESS_FEET);
    let location_feet = [(sx + ex) / 2.0, (sy + ey) / 2.0, sz.min(ez)];
    let rotation_radians = from_decoded::wall_segment_angle_radians([sx, sy], [ex, ey]);
    Some((
        location_feet,
        rotation_radians,
        entities::Extrusion {
            width_feet: length_feet,
            depth_feet,
            height_feet,
            profile_override: None,
        },
    ))
}

#[derive(Debug, Default)]
struct RecoveredProjectUnits {
    assignments: Vec<entities::UnitAssignment>,
    /// The display units of the six specs the IFC assigns a unit to that
    /// no IFC unit is known for.
    unknown_identifiers: Vec<String>,
    /// The display unit of every spec the project lists (RE-445).
    display_units: std::collections::BTreeMap<String, String>,
    /// Why the project's `UnitsElem` was not read, where it was not.
    read_error: Option<String>,
}

/// The spec whose display unit each IFC unit type takes (RE-445). Mass is
/// the structural spec, the one Revit's Project Units list under Common
/// beside length, area, volume, angle and time.
const IFC_UNIT_SPECS: [(entities::IfcUnitType, &str); 6] = [
    (entities::IfcUnitType::Length, "autodesk.spec.aec:length"),
    (entities::IfcUnitType::Area, "autodesk.spec.aec:area"),
    (entities::IfcUnitType::Volume, "autodesk.spec.aec:volume"),
    (entities::IfcUnitType::PlaneAngle, "autodesk.spec.aec:angle"),
    (
        entities::IfcUnitType::Mass,
        "autodesk.spec.aec.structural:mass",
    ),
    (entities::IfcUnitType::Time, "autodesk.spec.aec:time"),
];

/// The project's display units, from its `UnitsElem` (RE-445): each IFC
/// unit type takes the unit of its spec. Values are still written in SI
/// units, as the IFC's unit assignment declares them; these describe the
/// source model.
fn recover_project_units(rf: &mut crate::RevitFile) -> RecoveredProjectUnits {
    match rf.project_units().as_ref() {
        Ok(Some(units)) => recovered_from_display_units(units),
        Ok(None) => RecoveredProjectUnits::default(),
        Err(error) => RecoveredProjectUnits {
            read_error: Some(error.clone()),
            ..RecoveredProjectUnits::default()
        },
    }
}

fn recovered_from_display_units(
    units: &crate::native_project_units::ProjectUnits,
) -> RecoveredProjectUnits {
    let mut assignments = Vec::new();
    let mut unknown_identifiers = Vec::new();
    for (unit_type, spec) in IFC_UNIT_SPECS {
        let Some(display) = units.unit_of(spec) else {
            continue;
        };
        let emission = entities::ForgeUnit::from_forge_identifier(&display.unit)
            .ifc_emission()
            .filter(|emission| unit_type_for_emission(emission) == unit_type);
        match emission {
            Some(emission) => assignments.push(entities::UnitAssignment {
                forge_identifier: display.unit.clone(),
                ifc_mapping: Some(ifc_mapping_label(&emission)),
            }),
            None => unknown_identifiers.push(display.unit.clone()),
        }
    }
    RecoveredProjectUnits {
        assignments,
        unknown_identifiers,
        display_units: units
            .specs
            .iter()
            .map(|(spec, display)| (spec.clone(), display.unit.clone()))
            .collect(),
        read_error: None,
    }
}

fn unit_type_for_emission(emission: &entities::IfcUnitEmission) -> entities::IfcUnitType {
    match emission {
        entities::IfcUnitEmission::Si { unit_type, .. }
        | entities::IfcUnitEmission::ConversionBased { unit_type, .. } => *unit_type,
    }
}

fn ifc_mapping_label(emission: &entities::IfcUnitEmission) -> String {
    match emission {
        entities::IfcUnitEmission::Si {
            unit_type,
            prefix,
            name,
        } => match prefix {
            Some(prefix) => format!("{}:{prefix}:{name}", unit_type.as_step_token()),
            None => format!("{}:{name}", unit_type.as_step_token()),
        },
        entities::IfcUnitEmission::ConversionBased {
            unit_type,
            derived_name,
            factor_to_si,
            si_base_name,
        } => format!(
            "{}:{derived_name}:factor_to_{si_base_name}={factor_to_si}",
            unit_type.as_step_token()
        ),
    }
}

/// What the production walker's elements give beside their entities: each
/// layered element's layers (RE-53), the materials each element's type
/// draws in (RE-82), and the layers of walls their data does not place
/// (RE-88), all by ElementId, and the joins of conduits and cable trays with
/// equipment (RE-526).
type WalkerElementData = (
    std::collections::BTreeMap<u32, ElementLayers>,
    std::collections::BTreeMap<u32, Vec<String>>,
    std::collections::BTreeMap<u32, Vec<LayerBand>>,
    std::collections::BTreeMap<u32, u32>,
    std::collections::BTreeMap<u32, u32>,
    std::collections::BTreeMap<u32, bool>,
    std::collections::BTreeSet<export_content::CarrierJoin>,
    std::collections::BTreeMap<usize, Vec<usize>>,
    std::collections::BTreeMap<u32, std::collections::BTreeMap<String, Vec<entities::PropertySet>>>,
    std::collections::BTreeMap<usize, Vec<entities::Property>>,
    std::collections::BTreeMap<String, usize>,
    std::collections::BTreeSet<usize>,
    std::collections::BTreeMap<usize, f64>,
    std::collections::BTreeSet<u32>,
    std::collections::BTreeSet<u32>,
    std::collections::BTreeSet<u32>,
);

fn append_production_walker_elements(
    rf: &mut crate::RevitFile,
    entities: &mut Vec<entities::IfcEntity>,
    building_storeys: &mut Vec<Storey>,
    materials: &mut Vec<MaterialInfo>,
    policy: ExportContentPolicy,
    walker_limits: crate::walker::WalkerLimits,
    control: &crate::control::WalkerControl,
) -> Result<WalkerElementData> {
    // A failed walk leaves the metadata-only model; a cancelled one stops.
    let walk = crate::walker::iter_elements_with_control(
        rf,
        crate::walker::PRODUCTION_ELEMENT_MIN_SCORE,
        walker_limits,
        control,
    );
    if let Err(crate::Error::Cancelled) = walk {
        return Err(crate::Error::Cancelled);
    }
    if let Ok(decoded_iter) = walk {
        // M3-07: hide low-confidence rows from default IFC emission.
        let filtered = decoded_iter
            .filter(|e| e.meets_confidence(crate::walker::DEFAULT_MIN_ELEMENT_CONFIDENCE));
        let append = export_content::append_typed_production_elements(
            filtered,
            entities,
            building_storeys,
            policy,
        );
        materials.extend(append.materials);
        return Ok((
            append.element_layers,
            append.element_type_materials,
            append.unplaced_wall_layers,
            append.element_type_ids,
            append.element_original_symbols,
            append.element_flips,
            append.carrier_joins,
            append.body_pieces,
            append.type_entity_sets,
            append.record_handoffs,
            append.port_joins_left_out,
            append.container_ramps,
            append.ramp_flight_widths,
            append.framing_members,
            append.sketched_runs,
            append.stairs_without_flights,
        ));
    }
    // Rust implements Default for tuples of up to 12 elements; this one has 16.
    Ok((
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
    ))
}

fn append_diagnostic_walker_proxy_candidates(
    rf: &mut crate::RevitFile,
    entities: &mut Vec<entities::IfcEntity>,
    walker_limits: crate::walker::WalkerLimits,
) {
    for candidate in collect_diagnostic_walker_proxy_candidates(rf, walker_limits).candidates {
        let name = match candidate.decoded.id {
            Some(id) => format!("{}-{}", candidate.decoded.class, id),
            None => format!(
                "{}-offset-{:x}",
                candidate.decoded.class, candidate.decoded.byte_range.start
            ),
        };
        let property_set = diagnostic_candidate_property_set(&candidate.decoded, candidate.score);

        entities.push(entities::IfcEntity::BuildingElement {
            ifc_type: "IFCBUILDINGELEMENTPROXY".to_string(),
            name,
            type_guid: candidate.decoded.id.map(|id| id.to_string()),
            // Diagnostic candidates are unclassified by construction —
            // asserting a PredefinedType would be a claim the scan
            // cannot make. The slot is still written, as `$`.
            predefined_type: None,
            storey_index: None,
            material_index: None,
            property_set: Some(property_set),
            location_feet: None,
            rotation_radians: None,
            extrusion: None,
            host_element_index: None,
            material_layer_set_index: None,
            material_profile_set_index: None,
            solid_shape: None,
            representation_map_index: None,
        });
    }
}

#[derive(Debug, Clone)]
struct DiagnosticProxyCandidate {
    decoded: crate::walker::DecodedElement,
    score: i64,
}

#[derive(Debug, Default, Clone)]
struct DiagnosticProxyCandidateCollection {
    candidates: Vec<DiagnosticProxyCandidate>,
    warnings: Vec<String>,
}

fn collect_diagnostic_walker_proxy_candidates(
    rf: &mut crate::RevitFile,
    walker_limits: crate::walker::WalkerLimits,
) -> DiagnosticProxyCandidateCollection {
    let mut collection = DiagnosticProxyCandidateCollection::default();

    let formats_raw = match rf.read_stream(crate::streams::FORMATS_LATEST) {
        Ok(raw) => raw,
        Err(err) => {
            collection
                .warnings
                .push(format!("Unable to read Formats/Latest: {err}"));
            return collection;
        }
    };
    let formats_d = match crate::compression::inflate_stream_at(
        crate::streams::FORMATS_LATEST,
        &formats_raw,
        0,
    ) {
        Ok(bytes) => bytes,
        Err(err) => {
            collection
                .warnings
                .push(format!("Unable to inflate Formats/Latest: {err}"));
            return collection;
        }
    };
    let schema = match crate::formats::parse_schema(&formats_d) {
        Ok(schema) => schema,
        Err(err) => {
            collection
                .warnings
                .push(format!("Unable to parse Formats/Latest schema: {err}"));
            return collection;
        }
    };
    let raw = match rf.read_stream(crate::streams::GLOBAL_LATEST) {
        Ok(raw) => raw,
        Err(err) => {
            collection
                .warnings
                .push(format!("Unable to read Global/Latest: {err}"));
            return collection;
        }
    };
    let (_, latest) =
        match crate::compression::inflate_stream_auto(crate::streams::GLOBAL_LATEST, &raw) {
            Ok(inflated) => inflated,
            Err(err) => {
                collection
                    .warnings
                    .push(format!("Unable to inflate Global/Latest: {err}"));
                return collection;
            }
        };

    let class_by_name: std::collections::HashMap<&str, &crate::formats::ClassEntry> = schema
        .classes
        .iter()
        .map(|class| (class.name.as_str(), class))
        .collect();
    let scan = crate::walker::scan_candidates_with_limits(
        &schema,
        &latest,
        crate::walker::DIAGNOSTIC_ELEMENT_MIN_SCORE,
        walker_limits,
    );
    if let Some(hit) = scan.limit_hit {
        collection
            .warnings
            .push(format!("{}: {}", hit.code(), hit.message()));
    }
    let mut seen_ids = std::collections::BTreeSet::<u32>::new();
    let mut seen_offsets = std::collections::BTreeSet::<usize>::new();

    for candidate in scan.candidates {
        if candidate.score >= crate::walker::PRODUCTION_ELEMENT_MIN_SCORE {
            continue;
        }
        let Some(class) = class_by_name.get(candidate.class_name.as_str()).copied() else {
            continue;
        };
        let mut decoded = crate::walker::decode_instance_with_limits(
            &latest,
            candidate.offset,
            class,
            walker_limits,
        );
        let self_id = crate::walker::find_self_id_field(class)
            .and_then(|index| decoded.fields.get(index))
            .and_then(|(_, field)| match field {
                crate::walker::InstanceField::ElementId { id, .. } if *id != 0 => Some(*id),
                _ => None,
            });
        if let Some(id) = self_id {
            if !seen_ids.insert(id) {
                continue;
            }
            decoded.id = Some(id);
        } else if !seen_offsets.insert(candidate.offset) {
            continue;
        }

        collection.candidates.push(DiagnosticProxyCandidate {
            decoded,
            score: candidate.score,
        });
    }

    collection
}

fn diagnostic_candidate_property_set(
    decoded: &crate::walker::DecodedElement,
    score: i64,
) -> entities::PropertySet {
    let mut properties = vec![
        entities::Property {
            name: "DiagnosticReason".into(),
            value: entities::PropertyValue::Text(
                "low-confidence schema scan candidate; omitted from default export".into(),
            ),
        },
        entities::Property {
            name: "DecodedClass".into(),
            value: entities::PropertyValue::Text(decoded.class.clone()),
        },
        entities::Property {
            name: "SourceStream".into(),
            value: entities::PropertyValue::Text(crate::streams::GLOBAL_LATEST.into()),
        },
        entities::Property {
            name: "ByteStart".into(),
            value: entities::PropertyValue::Integer(usize_to_i64_saturating(
                decoded.byte_range.start,
            )),
        },
        entities::Property {
            name: "ByteEnd".into(),
            value: entities::PropertyValue::Integer(usize_to_i64_saturating(
                decoded.byte_range.end,
            )),
        },
        entities::Property {
            name: "CandidateScore".into(),
            value: entities::PropertyValue::Integer(score),
        },
    ];
    if let Some(id) = decoded.id {
        properties.push(entities::Property {
            name: "ElementId".into(),
            value: entities::PropertyValue::Integer(i64::from(id)),
        });
    }

    entities::PropertySet {
        name: "RvtRsDiagnosticCandidate".into(),
        properties,
    }
}

fn usize_to_i64_saturating(value: usize) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

/// Build the JSON diagnostics sidecar for an exported IFC model.
///
/// This function is intentionally best-effort: stream/schema failures are
/// reported in `warnings` instead of making the already-created IFC model
/// unusable for bug reports.
pub fn build_export_diagnostics(
    rf: &mut crate::RevitFile,
    model: &IfcModel,
    mode: ExportDiagnosticsMode,
) -> ExportDiagnostics {
    build_export_diagnostics_with_limits(rf, model, mode, crate::walker::WalkerLimits::default())
}

pub fn build_export_diagnostics_with_limits(
    rf: &mut crate::RevitFile,
    model: &IfcModel,
    mode: ExportDiagnosticsMode,
    walker_limits: crate::walker::WalkerLimits,
) -> ExportDiagnostics {
    build_export_diagnostics_and_decisions(rf, model, mode, walker_limits).0
}

/// [`build_export_diagnostics_with_limits`], also giving every decision the
/// `skipped` section is counted from (#1326), none dropped.
pub(crate) fn build_export_diagnostics_and_decisions(
    rf: &mut crate::RevitFile,
    model: &IfcModel,
    mode: ExportDiagnosticsMode,
    walker_limits: crate::walker::WalkerLimits,
) -> (ExportDiagnostics, Vec<export_decisions::ExportDecision>) {
    use export_decisions::{DecisionStage, ExportDecision};
    let bfi = rf.basic_file_info().ok();
    let layout = rf.layout_release().ok();
    let part = rf.part_atom().ok();
    let stream_names = rf.stream_names();
    let diagnostic_candidates = collect_diagnostic_walker_proxy_candidates(rf, walker_limits);
    let exported = exported_model_diagnostics(model);
    let diagnostic_proxy_elements = count_diagnostic_proxy_elements(model);
    let arcwall_records = count_arcwall_records(model);
    let candidate_class_counts = diagnostic_candidate_class_counts(&diagnostic_candidates);
    let mut walker_stats = production_walker_stats(rf, walker_limits);
    let production_class_counts = walker_stats.class_counts.clone();
    // Match Python `decoded_elements()` / `element_counts()["total"]`:
    // count every production `iter_elements` hit (Levels/Materials
    // included), not only IFC BuildingElement rows.
    let production_walker_elements: usize = production_class_counts.values().copied().sum();

    let mut skipped = Vec::new();
    let mut decisions: Vec<ExportDecision> = Vec::new();
    // The ElementIds below the minimum confidence, which the stage report of a
    // Revit 2008 to 2023 file sets against the elements it handed to the export.
    let below_min_ids: std::collections::BTreeSet<u32> = if rf.element_record_stages().is_some() {
        walker_stats
            .below_min_confidence
            .iter()
            .filter_map(|element| element.element_id)
            .collect()
    } else {
        std::collections::BTreeSet::new()
    };
    let below_min = left_out_decisions(
        "below_min_element_confidence",
        None,
        std::mem::take(&mut walker_stats.below_min_confidence),
    );
    if let Some(item) = counted_item(
        "below_min_element_confidence",
        None,
        &below_min,
        ClassesBy::Nothing,
    ) {
        skipped.push(item);
    }
    decisions.extend(below_min);
    if mode == ExportDiagnosticsMode::Default && !diagnostic_candidates.candidates.is_empty() {
        skipped.push(SkippedExportItem {
            phase: None,
            reason: "low_confidence_schema_scan_candidate".into(),
            count: diagnostic_candidates.candidates.len(),
            classes: candidate_class_counts.clone(),
            sample_names: diagnostic_candidates
                .candidates
                .iter()
                .take(12)
                .map(diagnostic_candidate_display_name)
                .collect(),
        });
        decisions.extend(diagnostic_candidates.candidates.iter().map(|candidate| {
            let mut decision = ExportDecision::new(
                DecisionStage::ElementSkipped,
                "low_confidence_schema_scan_candidate",
            );
            decision.element_id = candidate.decoded.id;
            decision.class = Some(candidate.decoded.class.clone());
            decision.stream = Some(crate::streams::GLOBAL_LATEST.to_string());
            decision.offset = Some(candidate.decoded.byte_range.start);
            decision
        }));
    }
    let (geometry_gaps, gap_decisions) = geometry_gap_skipped_items(model);
    skipped.extend(geometry_gaps.iter().cloned());
    decisions.extend(gap_decisions);
    // RE-30: element frames of a recovered category that carry no
    // attributable ElementId are rejected by the fail-closed decode, so a
    // file made mostly of them exports a fraction of its model while
    // looking complete. Count them so the sidecar says so.
    let unattributed_frames = layout
        .and_then(|version| {
            crate::partition_element_records::scan_unattributed_frames(rf, version).ok()
        })
        .unwrap_or_default();
    let unattributed_total = unattributed_frames.len();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_without_element_id",
        None,
        unattributed_frames,
        ClassesBy::Class,
    );
    // #1389: on a Revit 2008 to 2023 file the layout above is not read, and
    // the counts of what became of each frame at its markers are the ones the
    // recovery of its records made as it decided.
    // A placeholder export writes none of what was decoded, so it has no
    // report. Every other export of a file of this layout has one, even when
    // each count is zero: that is what says where the records stopped. A family
    // reads its elements from `Global/Latest`, and `rvt-ifc` prints no line for
    // one (the file name tells; the streams do not, as a synthetic project
    // carries a `PartAtom` stream too).
    let element_record_stages = match rf.element_record_stages() {
        Some(stages) if mode != ExportDiagnosticsMode::Placeholder => Some(
            element_record_stages::ElementRecordStages::build(stages, model, &below_min_ids),
        ),
        _ => None,
    };
    if let Some(report) = &element_record_stages {
        skipped.extend(report.skipped_item());
        // The frames themselves are listed only for the log of decisions.
        if rf.recording_frame_decisions() {
            if let Some(stages) = rf.element_record_stages() {
                decisions.extend(element_record_stages::frame_stopped_decisions(
                    &stages.stopped,
                ));
            }
        }
    }
    // #309: placed instances with no 3D body are left out by design, as
    // Revit's own export leaves them out. They are not missing, so they
    // do not count toward `unexported_element_records`.
    let not_written = layout
        .and_then(|version| {
            crate::partition_element_records::scan_instances_not_written(rf, version).ok()
        })
        .unwrap_or_default();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_without_volume",
        None,
        not_written.volumeless,
        ClassesBy::Class,
    );
    // #2547: elements of kinds that aren't read. A file from before Revit 2024 notes its own as
    // its records are read.
    record_left_out(
        &mut skipped,
        &mut decisions,
        crate::partition_element_records::CATEGORY_NOT_READ_REASON,
        None,
        not_written.unread,
        ClassesBy::Class,
    );
    // RE-345: a shaft opening is cut from the floors, ceilings and roofs it
    // passes through on Revit 2024 only. On a later release those stay whole,
    // so the shafts are counted, to say what the export left out. They are
    // not elements of the IFC, so they do not count toward
    // `unexported_element_records`.
    let shafts_not_cut = layout
        .and_then(|version| crate::partition_element_records::scan_shafts_not_cut(rf, version).ok())
        .unwrap_or_default();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "shaft_opening_not_cut",
        None,
        shafts_not_cut,
        ClassesBy::Class,
    );
    // #319: elements in a non-primary design option are left out as
    // Revit's own export leaves them out. They are not missing either.
    let non_primary = layout
        .and_then(|version| {
            crate::partition_design_options::scan_non_primary_option_instances(rf, version).ok()
        })
        .unwrap_or_default();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_in_non_primary_design_option",
        None,
        non_primary,
        ClassesBy::Class,
    );
    // #328: elements that do not exist in the export phase (the project's
    // last, or the one `--phase` names) are left out as Revit's own export
    // leaves them out (RE-184). A room is left out by its own phase, and
    // counted by the phase it sits in (RE-326).
    let phase_excluded = layout
        .and_then(|version| crate::native_phases::scan_phase_excluded_instances(rf, version).ok())
        .unwrap_or_default();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_not_in_export_phase",
        None,
        phase_excluded.elements,
        ClassesBy::Class,
    );
    // #1359: the rooms of the fallback phase, which the last phase's lack of
    // rooms brought in. The handle says so, as `rvt-schedule` and the Python
    // warnings do, and the scan above counts nothing for it, so a scan that
    // failed leaves this as it was.
    let room_phase_fallback = rf.room_phase_fallback().map(|phase| {
        let filter = rf.memoised_phase_filter();
        RoomPhaseFallback {
            phase: filter.phase_label(phase.id),
            rooms: filter.room_fallback_rooms,
        }
    });
    if !phase_excluded.rooms.is_empty() {
        let phases = rf.memoised_phase_filter();
        let mut rooms_by_phase: std::collections::BTreeMap<
            i64,
            Vec<crate::partition_element_records::LeftOutElement>,
        > = std::collections::BTreeMap::new();
        for (phase, room) in &phase_excluded.rooms {
            rooms_by_phase.entry(*phase).or_default().push(room.clone());
        }
        for (phase, rooms) in rooms_by_phase {
            record_left_out(
                &mut skipped,
                &mut decisions,
                "room_not_in_export_phase",
                Some(phases.phase_label(phase)),
                rooms,
                ClassesBy::Class,
            );
        }
    }
    // #309: empty curtain panels are left out as Revit's own export leaves
    // them out, recognised by their type's own record (RE-580) or their
    // family's name. A type of theirs with a material set would contradict
    // that, and is reported.
    let empty_panels = layout
        .and_then(|version| {
            crate::partition_schema_mvp::scan_empty_curtain_panels(rf, version).ok()
        })
        .unwrap_or_default();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_empty_curtain_panel",
        None,
        empty_panels.panels,
        ClassesBy::Class,
    );
    // RE-324: on Revit 2015 to 2023 an Area is written only where its region
    // and body are proven. The others are not written, and not claimed to be
    // left out by Revit's export: its exporter drops an Area with no
    // enclosed boundary and rvt-rs does not read whether one encloses an area.
    let unwritten_areas: Vec<crate::partition_element_records::LeftOutElement> =
        rf.unwritten_areas().values().flatten().cloned().collect();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "area_without_proven_body",
        None,
        unwritten_areas,
        ClassesBy::Detail,
    );

    let recovered_units = recover_project_units(rf);
    let mut warnings = diagnostic_candidates.warnings;
    // RE-333: a declared chain record whose entry block does not read is not
    // seen, an Area among them with it.
    let dropped_chain_entries = rf.dropped_chain_entries();
    if dropped_chain_entries > 0 {
        warnings.push(format!(
            "{dropped_chain_entries} declared chain record(s), counted by ElementId, of this Revit 2024 or later file have an entry block that does not read in some partition (it does not fit the record, or an entry's second word is not -1); an Area among them is not seen, and an area boundary line among them is not among the lines an Area is checked against (RE-333)."
        ));
    }
    // #328: a failed read of the project's phases leaves the filter empty, so
    // every element is written, including any that Revit's export leaves out
    // for its phase.
    if let Some(error) = &rf.memoised_phase_filter().read_error {
        warnings.push(format!(
            "The project's phases could not be read ({error}); elements that do not exist in the export phase are written (#328, RE-184)."
        ));
    }
    // #1247: a door or window whose type's record was not read is written as
    // a door or window, not as its opening alone, which it may be.
    let unread_type_doors_windows = rf.unread_type_doors_windows().len();
    if unread_type_doors_windows > 0 && mode != ExportDiagnosticsMode::Placeholder {
        warnings.push(format!(
            "{unread_type_doors_windows} door(s) and window(s) are written as doors and windows \
             though nothing read tells whether their type draws geometry: its parameter block \
             holds no geometry map, and its native record was not read. One that is a cased \
             opening in Revit is its opening alone in Revit's export (#1247)."
        ));
    }
    // RE-354: a type whose family type table entries for a Fire Rating or a
    // Manufacturer disagree gets neither copy.
    let disagreeing_type_texts = rf.disagreeing_type_texts().len();
    if disagreeing_type_texts > 0 && mode != ExportDiagnosticsMode::Placeholder {
        warnings.push(format!(
            "{disagreeing_type_texts} type text parameter(s) (Fire Rating or Manufacturer) are left \
             out because the copies of a family type table's entry, or an entry and the id-first \
             form, give different values (RE-354)."
        ));
    }
    // RE-312: a family instance written as a space whose family draws no
    // model form has no 3D body, and is left out as Revit's own export leaves
    // it out. A check that could not run keeps every instance.
    let bodiless_spaces: Vec<crate::partition_element_records::LeftOutElement> = rf
        .bodiless_family_spaces()
        .values()
        .flatten()
        .cloned()
        .collect();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_family_space_without_body",
        None,
        bodiless_spaces,
        ClassesBy::Class,
    );
    if let Some((checked, error)) = rf.bodiless_family_space_error() {
        warnings.push(format!(
            "{checked} family instance(s) written as spaces could not be checked for a 3D body \
             ({error}); they are written, though Revit's export leaves out one whose family draws \
             no model form (RE-312)."
        ));
    }
    // RE-363: a plumbing fixture whose type draws nothing visible has no body
    // for Revit's exporter to write. A check that could not run keeps them all.
    let invisible_types: Vec<crate::partition_element_records::LeftOutElement> = rf
        .invisible_type_instances()
        .values()
        .flatten()
        .cloned()
        .collect();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_family_type_draws_nothing",
        None,
        invisible_types,
        ClassesBy::Class,
    );
    if let Some((checked, error)) = rf.invisible_type_error() {
        warnings.push(format!(
            "{checked} plumbing fixture type(s) could not be checked for visible geometry \
             ({error}); their instances are written, though Revit's export leaves out one whose \
             type draws nothing visible (RE-363)."
        ));
    }
    // #1975: a curtain panel that is the host panel of another curtain wall's
    // grid is left out as Revit's own export leaves it out. A check that could
    // not run keeps every panel.
    let host_panels: Vec<crate::partition_element_records::LeftOutElement> = rf
        .host_panel_instances()
        .values()
        .flatten()
        .cloned()
        .collect();
    record_left_out(
        &mut skipped,
        &mut decisions,
        "element_record_curtain_host_panel",
        None,
        host_panels,
        ClassesBy::Class,
    );
    if let Some((checked, error)) = rf.host_panel_error() {
        warnings.push(format!(
            "{checked} curtain panel(s) could not be checked for being the host panel of another \
             curtain wall ({error}); they are written, though Revit's export leaves a host panel \
             out (#1975)."
        ));
    }
    if let Some((checked, error)) = rf.mullion_host_error() {
        warnings.push(format!(
            "{checked} curtain mullion(s) could not be checked against their host and type \
             ({error}); they are written without the plain-host classification (#1158)."
        ));
    }
    for (reason, elements) in rf.left_out() {
        record_left_out(
            &mut skipped,
            &mut decisions,
            reason,
            None,
            elements.clone(),
            ClassesBy::Class,
        );
    }
    if !empty_panels.types_with_material.is_empty() {
        warnings.push(format!(
            "{} empty curtain panel type(s) carry a material, which an empty panel should not: {:?}",
            empty_panels.types_with_material.len(),
            empty_panels.types_with_material
        ));
    }
    // Surface ArcWall partition-scan limit hits so crafted large
    // Partitions/* streams are visible in the diagnostics sidecar.
    if let Some(version) = layout {
        if let Some(hit) = rf.memoised_arc_wall_scan(version, walker_limits).limit_hit {
            warnings.push(format!("{}: {}", hit.code(), hit.message()));
        }
    }
    if exported.building_elements == 0 {
        warnings.push("No building elements were exported; output is scaffold-only.".into());
    } else if let Some(version) =
        layout.filter(|&version| crate::partition_element_records_2023::is_32bit_release(version))
    {
        // RE-81, RE-102, RE-107, RE-109, RE-111 to RE-115, RE-180: what a
        // 2008 to 2023 export carries, and what it does not (RE-181). Design
        // options are applied on 2016 to 2023 (RE-315), the export phase on
        // 2015 to 2023 (RE-372).
        let filters = if crate::partition_element_records_2023::applies_export_filters(version) {
            format!(
                "The export phase and design options are applied for {version}: elements that \
                 do not exist in the last phase or are in a non-primary design option are left \
                 out."
            )
        } else if crate::partition_element_records_2023::applies_phase_filter(version) {
            format!(
                "The export phase is applied for {version}: elements that do not exist in the \
                 last phase are left out. Design options are not (they are on 2016 to 2023): \
                 an element in a non-primary design option is written."
            )
        } else {
            format!(
                "Neither the export phase nor design options are applied for {version} (the \
                 phase is from 2015, design options from 2016): elements outside the last \
                 phase or in a non-primary design option are written."
            )
        };
        // RE-364, RE-593: nothing on 2015 to 2020 marks a wall that leans, so there each is
        // drawn upright.
        let (walls, wall_gaps) =
            if crate::partition_compound_structure::WALL_JOIN_32BIT_REVIT_VERSIONS
                .contains(&version)
            {
                (
                    "a straight wall is drawn along its location line, joined by its join lists \
                     where those are read and cut as the shape saved for it is",
                    "A wall's joined-wall lists, end steps, profile openings and `Length`",
                )
            } else {
                ("walls keep their record box", "Wall joins and profiles")
            };
        warnings.push(format!(
            "Revit {version}: elements come from their records with their ElementId, category and \
             bounding box, doors and windows with their host wall, rooms with their outline, \
             and, where its Levels are read, each element on the storey of the Level its \
             record names; family instances, walls, floors and roofs carry their family and \
             type names, and family instances their type's materials. Layers become \
             material layer sets where their materials are named, a layer that takes its \
             category's material taking the object styles' one, and {walls}. \
             {filters} {wall_gaps}, parameters and \
             \"Export to IFC As\" overrides are not read for {version}, and components \
             nested in doors and windows are left out."
        ));
    }
    // #421: a file that kept an older release's schema is read with that
    // release's readers, so its support is that release's.
    let read_as = layout.or_else(|| bfi.as_ref().map(|b| b.version));
    if let (Some(saved), Some(read_as)) = (bfi.as_ref().map(|b| b.version), layout) {
        if read_as != saved {
            warnings.push(format!(
                "Saved by Revit {saved} but keeps Revit {read_as}'s schema, so its records are read \
                 as Revit {read_as}'s (#421)."
            ));
        }
    }
    if let Ok(table) = crate::elem_table::layout(rf) {
        if matches!(table.framing, crate::elem_table::RecordFraming::Implicit) {
            warnings.push(
                "Global/ElemTable's records fit neither its 28- nor its 40-byte layout, so the \
                 declared ElementIds are not known and no element record is read (#421)."
                    .into(),
            );
        }
    }
    let release_support = read_as.map(crate::capability::release_support);
    if let Some((version, support)) = read_as
        .zip(release_support.as_ref())
        .filter(|(_, support)| support.status == "experimental")
    {
        warnings.push(format!(
            "Revit {version} is read experimentally ({} in docs/support-matrix.json): too few \
             files of this release are measured against Revit's own export to rely on its \
             elements, which may be missing, extra or of another class.",
            support.capability.as_deref().unwrap_or("no row")
        ));
    }
    append_geometry_gap_warnings(&mut warnings, &exported, &geometry_gaps);
    if model.units.is_empty() {
        warnings
            .push("No Revit display units were recovered; the IFC declares the SI units its values are written in.".into());
    }
    if let Some(error) = &recovered_units.read_error {
        warnings.push(format!(
            "The project's display units were not read: {error} (RE-445)."
        ));
    }
    if !recovered_units.unknown_identifiers.is_empty() {
        warnings.push(format!(
            "Revit display units with no IFC unit were preserved in diagnostics: {}",
            recovered_units.unknown_identifiers.join(", ")
        ));
    }
    if model.building_storeys.is_empty() {
        warnings.push(
            "No Revit levels were recovered: the IFC has no storey, and its elements are \
             contained in the building (RE-124)."
                .into(),
        );
    } else {
        let elevation_fallback = model
            .building_storeys
            .iter()
            .filter(|storey| storey.name.starts_with("Elevation "))
            .count();
        let named = model.building_storeys.len() - elevation_fallback;
        // #219 / RE-27: how the elements reached their storey: through
        // the Level ElementId their record names, through a measured
        // elevation match, otherwise, or not at all. A part of an
        // aggregate is placed through its whole and is not counted.
        let parts: std::collections::HashSet<usize> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                entities::IfcEntity::Aggregate { parts, .. } => Some(parts.iter().copied()),
                _ => None,
            })
            .flatten()
            .collect();
        let placements = step_writer::placements(model);
        let mut storey_binds = StoreyBindCounts::default();
        for (index, entity) in model.entities.iter().enumerate() {
            let entities::IfcEntity::BuildingElement { storey_index, .. } = entity else {
                continue;
            };
            if parts.contains(&index)
                || placements
                    .get(index)
                    .copied()
                    .flatten()
                    .is_some_and(|placement| !placement.is_element())
            {
                continue;
            }
            match (storey_index, storey_bind_source(entity)) {
                (None, _) => storey_binds.unbound += 1,
                (Some(_), Some(STOREY_BIND_RECORD_LEVEL_REFERENCE)) => {
                    storey_binds.level_reference += 1
                }
                (
                    Some(_),
                    Some(STOREY_BIND_RECORD_ELEVATION | STOREY_BIND_RECORD_TOP_ELEVATION),
                ) => storey_binds.elevation += 1,
                (Some(_), _) => storey_binds.other += 1,
            }
        }
        if named > 0 && storey_binds.level_reference == 0 {
            warnings.push(format!(
                "{named} building storey name(s) came from partition Level-like strings (RE-15/#86 via PR #117); ElementId↔Level binding is still pending."
            ));
        } else if named > 0 {
            warnings.push(format!(
                "{named} building storey name(s) came from partition Level records; {}",
                storey_binds.sentence()
            ));
        }
        if elevation_fallback > 0 {
            warnings.push(format!(
                "{elevation_fallback} building storey(s) lack a confident partition Level name and keep elevation fallback labels."
            ));
        }
        // #213: when the storey elevations were measured from element
        // records, say so, and say how many recovered Level names went
        // unplaced — a reader comparing `storey_count` against the
        // recovered `Level` class count should not have to guess why
        // the two differ.
        let level_names = production_class_counts
            .get("Level")
            .copied()
            .unwrap_or_default();
        if elevation_fallback == model.building_storeys.len() && exported.storey_bound_elements > 0
        {
            warnings.push(format!(
                "{} building storey elevation(s) were measured from partition element-record bounding boxes and {} building element(s) bound to them by an exact record-face elevation match (base face, or top face for slabs and shading devices) (#213, #212); the {level_names} recovered Level name string(s) could not be paired with those elevations and are not asserted as storey names.",
                model.building_storeys.len(),
                exported.storey_bound_elements,
            ));
        }
    }
    let unresolved_thickness = model
        .entities
        .iter()
        .filter(|entity| {
            matches!(
                entity,
                entities::IfcEntity::BuildingElement {
                    name,
                    property_set: Some(pset),
                    ..
                } if name.starts_with("ArcWall-")
                    && pset.properties.iter().any(|p| {
                        p.name == "ThicknessResolved"
                            && matches!(p.value, entities::PropertyValue::Boolean(false))
                    })
            )
        })
        .count();
    if unresolved_thickness > 0 {
        warnings.push(format!(
            "{unresolved_thickness} ArcWall records lack recovered thickness; RE-15/#88 falsified exact inch widths in the standard trailer, so IFC depth uses an unresolved placeholder pending WallType width join."
        ));
    }
    if let Some(item) = skipped
        .iter()
        .find(|item| item.reason == "low_confidence_schema_scan_candidate")
    {
        warnings.push(format!(
            "Suppressed {} low-confidence schema scan candidates from default export.",
            item.count
        ));
    }
    if unattributed_total > 0 {
        // First, because it is the one that changes what the output is
        // good for, and the viewer shows only the first warning inline.
        warnings.insert(
            0,
            format!(
                "{unattributed_total} element record(s) in this file belong to ElementIds its element table does not declare, so they are not exported. On the one model compared with Revit's export of the same save, such records were elements deleted since the file's last Save As (#1838); if nothing was deleted, the model is likely incomplete (RE-30, RE-35)."
            ),
        );
    }
    if mode == ExportDiagnosticsMode::DiagnosticProxies && diagnostic_proxy_elements > 0 {
        warnings.push(
            "Diagnostic proxy elements are low-confidence scan candidates, not validated model elements."
                .into(),
        );
    }
    if mode == ExportDiagnosticsMode::Placeholder {
        warnings.push("Placeholder export mode omits decoded elements by design.".into());
    } else if !walker_stats.unapplied_export_values.is_empty() {
        let total: usize = walker_stats.unapplied_export_values.values().sum();
        let mut counts: Vec<(&String, &usize)> =
            walker_stats.unapplied_export_values.iter().collect();
        counts.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let listed: Vec<String> = counts
            .iter()
            .map(|(value, n)| format!("{value} {n}"))
            .collect();
        warnings.push(format!(
            "{total} element(s) carry an \"Export to IFC As\" value the export does not apply, {UNAPPLIED_EXPORT_VALUES} {}.",
            listed.join(", ")
        ));
    }

    let formats_latest_integrity = match rf.read_stream(crate::streams::FORMATS_LATEST) {
        Ok(stored) => {
            let diag = crate::compression::diagnose_formats_latest_integrity(&stored);
            if diag.integrity_status == crate::compression::FormatsIntegrityStatus::Uncertain {
                warnings.push(format!(
                    "Formats/Latest multipage integrity uncertain (checksum-page strip disabled; {}).",
                    crate::compression::RVT_FORMATS_MULTIPAGE_UNVERIFIED
                ));
            }
            Some(diag)
        }
        Err(_) => None,
    };

    let has_project_metadata = model.project_name.is_some()
        || bfi.is_some()
        || part.as_ref().and_then(|p| p.title.as_ref()).is_some();
    let confidence = export_confidence_summary(
        mode,
        &exported,
        has_project_metadata,
        diagnostic_proxy_elements,
        warnings.len(),
        unattributed_total,
    );

    let mut diagnostics = ExportDiagnostics {
        schema_version: EXPORT_DIAGNOSTICS_SCHEMA_VERSION,
        mode,
        input: ExportInputDiagnostics {
            revit_version: bfi.as_ref().map(|b| b.version),
            build: bfi.as_ref().and_then(|b| b.build.clone()),
            original_path: bfi
                .as_ref()
                .and_then(|b| b.original_path.as_deref())
                .and_then(original_file_name)
                .map(str::to_string),
            project_name: model
                .project_name
                .clone()
                .or_else(|| part.as_ref().and_then(|p| p.title.clone())),
            stream_count: stream_names.len(),
            has_basic_file_info: bfi.is_some(),
            has_part_atom: part.is_some(),
            has_formats_latest: stream_names
                .iter()
                .any(|name| name == crate::streams::FORMATS_LATEST),
            has_global_latest: stream_names
                .iter()
                .any(|name| name == crate::streams::GLOBAL_LATEST),
            release_support,
        },
        decoded: DecodedExportDiagnostics {
            production_walker_elements,
            diagnostic_proxy_candidates: diagnostic_candidates.candidates.len(),
            arcwall_records,
            class_counts: candidate_class_counts,
            parameter_value_count: pset_property_value_count(model),
            production_class_counts,
            mean_element_confidence: walker_stats.mean_element_confidence,
            elements_below_min_confidence: walker_stats.elements_below_min_confidence,
            min_element_confidence: crate::walker::DEFAULT_MIN_ELEMENT_CONFIDENCE,
            recovered_unit_identifiers: model
                .units
                .iter()
                .map(|unit| unit.forge_identifier.clone())
                .collect(),
            unknown_unit_identifiers: recovered_units.unknown_identifiers,
            project_display_units: recovered_units.display_units,
            wall_curve_lengths_feet: walker_stats.wall_curve_lengths_feet,
            walls_type_confirmed: walker_stats.walls_type_confirmed,
            element_provenance: None,
            element_record_stages,
        },
        source_coverage: {
            let coverage = SourceCoverageDiagnostics::measure(
                production_walker_elements,
                exported.building_elements,
                exported.building_elements_with_geometry,
                elem_table_declared_element_count(rf),
            );
            Some(coverage)
        },
        exported,
        skipped,
        unsupported_features: unsupported_export_features(model),
        warnings,
        confidence,
        formats_latest_integrity,
        export_decisions: None,
        room_phase_fallback,
        revit_property_sets_local_only_values: None,
        revit_property_sets_systems: None,
    };
    record_unread_streams(&mut diagnostics, rf.unread_streams());
    record_work_budget_stops(&mut diagnostics, rf.budget_stops());
    (diagnostics, decisions)
}

/// How a skipped item's `classes` are keyed.
#[derive(Clone, Copy)]
enum ClassesBy {
    /// By the decisions' class.
    Class,
    /// By the decisions' detail.
    Detail,
    /// Not at all.
    Nothing,
}

/// The element-skipped decisions of `reason` for `elements`, with `phase`'s
/// name as the detail of those that have none (#1326).
fn left_out_decisions(
    reason: &str,
    phase: Option<&str>,
    elements: Vec<crate::partition_element_records::LeftOutElement>,
) -> Vec<export_decisions::ExportDecision> {
    elements
        .into_iter()
        .map(|element| {
            let mut decision = export_decisions::ExportDecision::new(
                export_decisions::DecisionStage::ElementSkipped,
                reason,
            );
            decision.element_id = element.element_id;
            decision.class = Some(element.class);
            decision.stream = element.stream;
            decision.offset = element.offset;
            decision.detail = element.detail.or_else(|| phase.map(str::to_string));
            decision
        })
        .collect()
}

/// The `skipped` item of `decisions`, all of one `reason` (and `phase`), or
/// `None` for none: the count is how many there are, the classes are counted
/// from them as `by` says.
fn counted_item(
    reason: &str,
    phase: Option<String>,
    decisions: &[export_decisions::ExportDecision],
    by: ClassesBy,
) -> Option<SkippedExportItem> {
    if decisions.is_empty() {
        return None;
    }
    let mut classes = std::collections::BTreeMap::new();
    for decision in decisions {
        let key = match by {
            ClassesBy::Class => decision.class.as_ref(),
            ClassesBy::Detail => decision.detail.as_ref(),
            ClassesBy::Nothing => None,
        };
        if let Some(key) = key {
            *classes.entry(key.clone()).or_insert(0) += 1;
        }
    }
    Some(SkippedExportItem {
        phase,
        reason: reason.into(),
        count: decisions.len(),
        classes,
        sample_names: Vec::new(),
    })
}

/// Make the decisions of `reason` for `elements` and the `skipped` item they
/// are counted in, in that order, when there are any.
fn record_left_out(
    skipped: &mut Vec<SkippedExportItem>,
    decisions: &mut Vec<export_decisions::ExportDecision>,
    reason: &str,
    phase: Option<String>,
    elements: Vec<crate::partition_element_records::LeftOutElement>,
    by: ClassesBy,
) {
    let made = left_out_decisions(reason, phase.as_deref(), elements);
    if let Some(item) = counted_item(reason, phase, &made, by) {
        skipped.push(item);
    }
    decisions.extend(made);
}

/// The skipped-item reason for streams a resource limit kept from being read
/// whole (#1075); its `classes` map each such stream's name to how many
/// limits stopped it.
pub const UNREAD_STREAMS_REASON: &str = "stream_not_read_resource_limit";

/// How each warning about a stream not read whole begins.
const UNREAD_STREAM_WARNING: &str = "Not read whole: ";

/// The [`SkippedExportItem::reason`] of the readers that stopped at a work
/// budget (#1833, #1845), counted by reader in its `classes`.
pub const WORK_BUDGET_REASON: &str = "work_budget_reached";

/// The start of each warning [`record_unread_streams`] writes for a reader
/// that stopped at its work budget.
const WORK_BUDGET_WARNING: &str = "Work budget reached: ";

/// Put the streams that were not read whole
/// ([`crate::RevitFile::unread_streams`], #1075) into `diagnostics`: one
/// skipped item ([`UNREAD_STREAMS_REASON`]) and a warning per stream, in
/// place of any an earlier call wrote. The export built every element it
/// could without them, so what they hold is missing; call this again after
/// a later step (saved meshes, Revit property sets) has read more streams.
pub fn record_unread_streams(
    diagnostics: &mut ExportDiagnostics,
    unread: &[crate::reader::UnreadStream],
) {
    diagnostics
        .skipped
        .retain(|item| item.reason != UNREAD_STREAMS_REASON);
    diagnostics
        .warnings
        .retain(|warning| !warning.starts_with(UNREAD_STREAM_WARNING));
    if !unread.is_empty() {
        let mut streams = std::collections::BTreeMap::new();
        for stream in unread {
            *streams.entry(stream.name.clone()).or_insert(0) += 1;
        }
        diagnostics.skipped.push(SkippedExportItem {
            phase: None,
            reason: UNREAD_STREAMS_REASON.into(),
            count: streams.len(),
            classes: streams,
            sample_names: Vec::new(),
        });
        for stream in unread {
            if stream.kind == crate::reader::UnreadKind::CutShort {
                diagnostics.warnings.push(format!(
                    "{UNREAD_STREAM_WARNING}{stream}; the export is incomplete. Copy or download the file again."
                ));
                continue;
            }
            diagnostics.warnings.push(format!(
                "{UNREAD_STREAM_WARNING}{stream}; the export is incomplete. Raise the limit to read it: rvt-ifc --large-model (or --max-stream-bytes / --max-inflate-bytes), or OpenLimits / RevitFile(max_stream_bytes=..., max_inflate_bytes=...) from Rust and Python."
            ));
        }
    }
    diagnostics.confidence.warning_count = diagnostics.warnings.len();
}

/// Put the readers that stopped at a work budget under this handle
/// ([`crate::RevitFile::budget_stops`], #1833, #1845) into `diagnostics`:
/// one skipped item ([`WORK_BUDGET_REASON`]) counting the stops by reader,
/// and a warning per reader, in place of any an earlier call wrote. Each
/// left out what was past its budget, as a stream a limit kept out is.
pub(crate) fn record_work_budget_stops(
    diagnostics: &mut ExportDiagnostics,
    stopped: &crate::budget::Stops,
) {
    diagnostics
        .skipped
        .retain(|item| item.reason != WORK_BUDGET_REASON);
    diagnostics
        .warnings
        .retain(|warning| !warning.starts_with(WORK_BUDGET_WARNING));
    if !stopped.is_empty() {
        diagnostics.skipped.push(SkippedExportItem {
            phase: None,
            reason: WORK_BUDGET_REASON.into(),
            count: stopped.values().sum(),
            classes: stopped
                .iter()
                .map(|(what, times)| ((*what).to_owned(), *times))
                .collect(),
            sample_names: Vec::new(),
        });
        for (what, times) in stopped {
            diagnostics.warnings.push(format!(
                "{WORK_BUDGET_WARNING}{what} stopped {times} time(s) at its work budget, and what it would have read is missing from the export. No real model is known to reach one; a file built to make the reader do unbounded work does."
            ));
        }
    }
    diagnostics.confidence.warning_count = diagnostics.warnings.len();
}

/// Recount [`ExportDiagnostics::exported`] after changing `model`, as
/// [`saved_meshes::attach`] does.
pub fn recount_exported(diagnostics: &mut ExportDiagnostics, model: &IfcModel) {
    diagnostics.exported = exported_model_diagnostics(model);
    diagnostics.decoded.parameter_value_count = pset_property_value_count(model);
    if let Some(coverage) = &mut diagnostics.source_coverage {
        // The third share, of the elements read, doesn't change after the model is built.
        let exported = &diagnostics.exported;
        if coverage.exported_element_fraction.is_some() {
            coverage.exported_element_fraction = share(
                exported.building_elements,
                diagnostics.decoded.production_walker_elements,
            );
        }
        if coverage.geometry_element_fraction.is_some() {
            coverage.geometry_element_fraction = share(
                exported.building_elements_with_geometry,
                exported.building_elements,
            );
        }
    }
}

/// `part` as a share of `whole`, where there is any.
fn share(part: usize, whole: usize) -> Option<f32> {
    (whole > 0).then_some(part as f32 / whole as f32)
}

/// Leave every base quantity out of `model`: each [`entities::PropertySet`]
/// named `Qto_`, as Revit's exporter leaves them out when its export
/// setup's "Export base quantities" is off (RE-242). Returns how many
/// quantities were left out.
pub fn leave_out_base_quantities(model: &mut IfcModel) -> usize {
    fn is_quantities(set: &entities::PropertySet) -> bool {
        set.name.starts_with("Qto_")
    }
    let mut left_out = 0;
    for entity in &mut model.entities {
        let set = match entity {
            entities::IfcEntity::BuildingElement {
                property_set: Some(set),
                ..
            } => set,
            entities::IfcEntity::ElementPropertySet { set, .. } => set,
            _ => continue,
        };
        if is_quantities(set) {
            left_out += set.properties.len();
            set.properties.clear();
        }
    }
    for sets in model.type_property_sets.values_mut() {
        for set in sets.iter() {
            if is_quantities(set) {
                left_out += set.properties.len();
            }
        }
        sets.retain(|set| !is_quantities(set));
    }
    left_out
}

/// Which construction family a body's `BodySource` belongs to when it is
/// synthesized rather than decoded saved graphics. `None` for
/// `saved_graphics_mesh` and for withheld bodies (`none_*`, no body).
fn synthesized_body_kind(source: &str) -> Option<&'static str> {
    if source == saved_meshes::SAVED_MESH_BODY_SOURCE || source.starts_with("none_") {
        return None;
    }
    if source.starts_with("partition_") {
        Some("partition")
    } else if source.starts_with("native_") {
        Some("native")
    } else if source.starts_with("family_type_") {
        Some("family_type")
    } else if source == family_extrusions::FAMILY_EXTRUSION_BODY_SOURCE
        || source == family_revolutions::BODY_SOURCE
    {
        Some("family_extracted")
    } else {
        Some("other")
    }
}

/// Counts `RvtRebarParameters` sets that omit `Layout Rule`. Exposed for
/// integration tests of the diagnostic (not a stability API).
#[doc(hidden)]
pub fn count_rebar_sets_without_layout_rule(entities: &[entities::IfcEntity]) -> usize {
    entities
        .iter()
        .filter(|entity| match entity {
            entities::IfcEntity::BuildingElement {
                property_set: Some(set),
                ..
            } => {
                set.name == "RvtRebarParameters"
                    && !set.properties.iter().any(|p| p.name == "Layout Rule")
            }
            entities::IfcEntity::ElementPropertySet { set, .. } => {
                set.name == "RvtRebarParameters"
                    && !set.properties.iter().any(|p| p.name == "Layout Rule")
            }
            _ => false,
        })
        .count()
}

fn exported_model_diagnostics(model: &IfcModel) -> ExportedModelDiagnostics {
    let mut by_ifc_type = std::collections::BTreeMap::<String, usize>::new();
    let mut building_elements = 0usize;
    let mut building_elements_with_geometry = 0usize;
    let mut storey_bound_elements = 0usize;
    let wholes = wholes_carried_by_parts(model);
    let mut building_elements_carried_by_parts = 0usize;
    let mut body_sources = std::collections::BTreeMap::<String, usize>::new();
    let mut bounding_box_bodies = 0usize;
    let mut approximate_bodies = 0usize;
    let mut synthesized_bodies = 0usize;
    let mut synthesized_bodies_by_kind = std::collections::BTreeMap::<String, usize>::new();
    let rebar_sets_without_layout_rule = count_rebar_sets_without_layout_rule(&model.entities);
    let mut bounding_box_spaces = 0usize;
    let mut area_body_refusals = std::collections::BTreeMap::<String, usize>::new();
    let mut slab_shape_refusals = std::collections::BTreeMap::<String, usize>::new();
    let mut saved_mesh_refusals = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_base_refusals = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_end_refusals = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_end_sources = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_top_stubs_cut = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_profile_top_sources = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_profile_cuts = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_base_sources = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_ends_order_dependent = 0usize;
    let mut wall_profile_sources = std::collections::BTreeMap::<String, usize>::new();
    let mut wall_profile_refusals = std::collections::BTreeMap::<String, usize>::new();
    let mut resolved_outline_spaces = 0usize;
    let mut edge_outline_spaces = 0usize;
    let mut approximate_outline_spaces = 0usize;
    let mut space_kinds = std::collections::BTreeMap::<String, usize>::new();
    let mut spaces_without_kind = 0usize;
    let mut body_pieces_folded = std::collections::BTreeMap::<String, usize>::new();
    let site_surfaces = site_ground::surfaces(model);
    // Where the writer puts each element: an element is bound to a storey when
    // the export contains it in one, through its space, its whole or its host
    // as well as directly.
    let placements = step_writer::placements(model);
    for (index, entity) in model.entities.iter().enumerate() {
        if let entities::IfcEntity::BuildingElement {
            ifc_type,
            location_feet,
            extrusion,
            solid_shape,
            representation_map_index,
            property_set,
            ..
        } = entity
        {
            // #1424: a piece the writer folds into another element's body is
            // not written as an element. It clones its owner's properties,
            // so it is counted apart and in none of the counts of the
            // elements the IFC holds.
            if matches!(placements[index], Some(step_writer::Placement::Folded)) {
                *body_pieces_folded.entry(ifc_type.clone()).or_insert(0) += 1;
                continue;
            }
            if matches!(placements[index], Some(step_writer::Placement::InSite)) {
                continue;
            }
            // An opening (RE-84) is listed by type but is not a building
            // element: it has no body of its own, only the void it cuts.
            if ifc_type == "IFCOPENINGELEMENT" {
                *by_ifc_type.entry(ifc_type.clone()).or_insert(0) += 1;
                continue;
            }
            let properties = property_set.iter().flat_map(|set| &set.properties);
            let mut source = None;
            let mut space_outline = None;
            let mut space_kind = None;
            let mut profile_resolved = false;
            for property in properties {
                match (property.name.as_str(), &property.value) {
                    (
                        export_content::AREA_BODY_REFUSAL_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *area_body_refusals.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::SLAB_SHAPE_REFUSAL_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *slab_shape_refusals.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::SAVED_MESH_REFUSAL_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *saved_mesh_refusals.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_BASE_REFUSAL_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_base_refusals.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_END_REFUSAL_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_end_refusals.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_END_SOURCE_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_end_sources.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_TOP_STUB_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_top_stubs_cut.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_PROFILE_TOP_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_profile_top_sources.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_PROFILE_CUT_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_profile_cuts.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_BASE_SOURCE_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_base_sources.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_PROFILE_SOURCE_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_profile_sources.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_PROFILE_REFUSAL_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => *wall_profile_refusals.entry(text.clone()).or_insert(0) += 1,
                    (
                        export_content::WALL_END_ORDER_DEPENDENT_PROPERTY,
                        entities::PropertyValue::Integer(count),
                    ) => {
                        wall_ends_order_dependent += usize::try_from(*count).unwrap_or(0);
                    }
                    ("BodySource", entities::PropertyValue::Text(text)) => source = Some(text),
                    (
                        export_content::SPACE_OUTLINE_SOURCE_PROPERTY,
                        entities::PropertyValue::Text(text),
                    ) => space_outline = Some(text),
                    (export_content::SPACE_KIND_PROPERTY, entities::PropertyValue::Text(text)) => {
                        space_kind = Some(text)
                    }
                    ("ProfileResolved", entities::PropertyValue::Boolean(true)) => {
                        profile_resolved = true
                    }
                    _ => {}
                }
            }
            if ifc_type == "IFCSPACE" {
                match space_kind {
                    Some(kind) => *space_kinds.entry(kind.clone()).or_insert(0) += 1,
                    None => spaces_without_kind += 1,
                }
            }
            if let Some(source) = source {
                *body_sources.entry(source.clone()).or_insert(0) += 1;
                if source.starts_with("partition_") {
                    approximate_bodies += 1;
                }
                if let Some(kind) = synthesized_body_kind(source) {
                    synthesized_bodies += 1;
                    *synthesized_bodies_by_kind
                        .entry(kind.to_string())
                        .or_insert(0) += 1;
                }
                // A beam drawn as its record box along its line (RE-328) is
                // still the record box's extents, only turned to the line.
                if (source == export_content::RECORD_BBOX_BODY_SOURCE
                    || source == export_content::BEAM_BOX_BODY_SOURCE)
                    && !profile_resolved
                {
                    bounding_box_bodies += 1;
                }
            }
            if ifc_type == "IFCSPACE"
                && space_outline
                    .is_some_and(|text| text == export_content::SPACE_OUTLINE_RECORD_BOX)
            {
                bounding_box_spaces += 1;
            }
            if ifc_type == "IFCSPACE" {
                match space_outline.map(String::as_str) {
                    Some(export_content::SPACE_OUTLINE_STORED_SOLID_FACES) => {
                        resolved_outline_spaces += 1;
                    }
                    Some(export_content::SPACE_OUTLINE_STORED_SOLID_APPROXIMATE) => {
                        approximate_outline_spaces += 1;
                    }
                    Some(export_content::SPACE_OUTLINE_STORED_SOLID_EDGES) => {
                        edge_outline_spaces += 1;
                    }
                    _ => {}
                }
            }
            building_elements += 1;
            *by_ifc_type.entry(ifc_type.clone()).or_insert(0) += 1;
            if step_writer::storey_of(&placements, index).is_some() {
                storey_bound_elements += 1;
            }
            if location_feet.is_some()
                && (extrusion.is_some()
                    || solid_shape.is_some()
                    || representation_map_index.is_some())
            {
                building_elements_with_geometry += 1;
            } else if wholes.contains(&index) {
                building_elements_carried_by_parts += 1;
            }
        }
    }

    const MATERIAL_NAME_SAMPLE_CAP: usize = 12;
    ExportedModelDiagnostics {
        // What was taken out after the model was built keeps its place, and isn't written. And
        // some say a thing of others alone.
        total_entities: model
            .entities
            .iter()
            .filter(|entity| {
                !matches!(
                    entity,
                    entities::IfcEntity::LeftOut { .. }
                        | entities::IfcEntity::WallAxes { .. }
                        | entities::IfcEntity::SiteGround { .. }
                        | entities::IfcEntity::ProjectInformation { .. }
                )
            })
            .count(),
        building_elements,
        building_elements_with_geometry,
        building_elements_carried_by_parts,
        by_ifc_type,
        classification_count: model.classifications.len(),
        unit_assignment_count: model.units.len(),
        material_count: model.materials.len(),
        storey_count: model.building_storeys.len(),
        storey_names: model
            .building_storeys
            .iter()
            .map(|s| s.name.clone())
            .collect(),
        storey_elevations_feet: model
            .building_storeys
            .iter()
            .map(|s| s.elevation_feet)
            .collect(),
        storey_bound_elements,
        material_names_sample: model
            .materials
            .iter()
            .take(MATERIAL_NAME_SAMPLE_CAP)
            .map(|m| m.name.clone())
            .collect(),
        layered_element_count: model.element_layers.len(),
        body_sources,
        bounding_box_bodies,
        approximate_bodies,
        synthesized_bodies,
        synthesized_bodies_by_kind,
        rebar_sets_without_layout_rule,
        bounding_box_spaces,
        area_body_refusals,
        slab_shape_refusals,
        saved_mesh_refusals,
        wall_base_refusals,
        wall_end_refusals,
        wall_end_sources,
        wall_top_stubs_cut,
        wall_profile_top_sources,
        wall_profile_cuts,
        wall_base_sources,
        wall_ends_order_dependent,
        wall_profile_sources,
        wall_profile_refusals,
        resolved_outline_spaces,
        edge_outline_spaces,
        approximate_outline_spaces,
        space_kinds,
        spaces_without_kind,
        wall_cut_openings_left_out: model.wall_cut_openings_left_out.clone(),
        wall_end_reads_unmarked: model.wall_end_reads_unmarked.clone(),
        wall_profile_height_checks: model.wall_profile_height_checks.clone(),
        port_joins_left_out: model.port_joins_left_out.clone(),
        body_pieces_folded,
        site_surfaces: site_surfaces.len(),
        site_surfaces_without_body: site_surfaces
            .iter()
            .filter(|index| site_ground::mesh(model, **index).is_none())
            .count(),
    }
}

#[derive(Debug)]
struct GeometryGapBucket {
    reason: &'static str,
    stage: export_decisions::DecisionStage,
    count: usize,
    classes: std::collections::BTreeMap<String, usize>,
    sample_names: Vec<String>,
    /// One decision per element added (#1326).
    decisions: Vec<export_decisions::ExportDecision>,
}

impl GeometryGapBucket {
    fn new(reason: &'static str, stage: export_decisions::DecisionStage) -> Self {
        Self {
            reason,
            stage,
            count: 0,
            classes: std::collections::BTreeMap::new(),
            sample_names: Vec::new(),
            decisions: Vec::new(),
        }
    }

    fn add(&mut self, ifc_type: &str, name: &str, element_id: Option<u32>) {
        self.count += 1;
        *self.classes.entry(ifc_type.to_string()).or_insert(0) += 1;
        if self.sample_names.len() < 12 {
            self.sample_names.push(name.to_string());
        }
        let mut decision = export_decisions::ExportDecision::new(self.stage, self.reason);
        decision.element_id = element_id;
        decision.class = Some(ifc_type.to_string());
        self.decisions.push(decision);
    }

    fn into_parts(
        self,
    ) -> (
        Option<SkippedExportItem>,
        Vec<export_decisions::ExportDecision>,
    ) {
        let item = (self.count > 0).then(|| SkippedExportItem {
            phase: None,
            reason: self.reason.into(),
            count: self.count,
            classes: self.classes,
            sample_names: self.sample_names,
        });
        (item, self.decisions)
    }
}

/// The element's Revit ElementId, which the export writes as its `Tag`.
fn element_tag(type_guid: &Option<String>) -> Option<u32> {
    type_guid.as_deref().and_then(|tag| tag.parse().ok())
}

/// The building elements that are the whole of an `IfcRelAggregates` with at
/// least one part that has a body: the parts carry the whole's body, as Revit's
/// export draws a stair (RE-39) and a curtain wall (RE-46). A whole whose parts
/// have no body is not carried, and still lacks its body (RE-440). The one rule
/// the export summary's `building_elements_carried_by_parts` and the geometry
/// gaps both read, so an element is never counted as both.
fn wholes_carried_by_parts(model: &IfcModel) -> std::collections::BTreeSet<usize> {
    let has_body = |index: usize| {
        matches!(
            model.entities.get(index),
            Some(entities::IfcEntity::BuildingElement {
                extrusion,
                solid_shape,
                representation_map_index,
                ..
            }) if extrusion.is_some() || solid_shape.is_some() || representation_map_index.is_some()
        )
    };
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            entities::IfcEntity::Aggregate { whole, parts }
                if parts.iter().any(|&part| has_body(part)) =>
            {
                Some(*whole)
            }
            _ => None,
        })
        .collect()
}

/// The geometry gaps of `model` as `skipped` items, and the decision behind
/// each element counted in them (#1326). A piece the writer folds into another
/// element's body is none of the elements counted (#1424).
fn geometry_gap_skipped_items(
    model: &IfcModel,
) -> (
    Vec<SkippedExportItem>,
    Vec<export_decisions::ExportDecision>,
) {
    use export_decisions::DecisionStage;
    let mut unsupported_curve =
        GeometryGapBucket::new("unsupported_geometry_curve", DecisionStage::BodyNotDrawn);
    let mut unsupported_profile =
        GeometryGapBucket::new("unsupported_geometry_profile", DecisionStage::BodyNotDrawn);
    let mut unresolved_host = GeometryGapBucket::new(
        "unsupported_geometry_unresolved_host",
        DecisionStage::OpeningNotCut,
    );
    let mut missing_level = GeometryGapBucket::new(
        "unsupported_geometry_missing_level",
        DecisionStage::StoreyNotBound,
    );
    let mut missing_dimensions = GeometryGapBucket::new(
        "unsupported_geometry_missing_dimensions",
        DecisionStage::BodyNotDrawn,
    );
    let mut floor_boundary_only = GeometryGapBucket::new(
        "floor_boundary_annotation_only",
        DecisionStage::OutlineNotRead,
    );

    let placements = step_writer::placements(model);
    // A whole whose aggregated parts carry its body, as Revit's export draws a
    // stair (RE-39) and a curtain wall (RE-46), lacks no body of its own: it is
    // counted in `building_elements_carried_by_parts` (RE-440).
    let wholes = wholes_carried_by_parts(model);
    // A part of an aggregate reaches the spatial structure through its whole
    // (#323), so it is in no storey of its own only where its whole is none:
    // the stair flights and landings of a model are in the storey of their stair
    // (#1842).
    let aggregate_parts = step_writer::aggregate_parts_of_elements(model);
    for (index, entity) in model.entities.iter().enumerate() {
        let entities::IfcEntity::BuildingElement {
            ifc_type,
            name,
            storey_index,
            location_feet,
            extrusion,
            host_element_index,
            solid_shape,
            representation_map_index,
            property_set,
            type_guid,
            ..
        } = entity
        else {
            continue;
        };
        // #1424: a piece folded into another element's body is no element of
        // the IFC and clones its owner's properties and storey: a gap it
        // shares with its owner is one gap. Nor is a surface of the ground in the
        // `IfcSite` one (RE-643).
        if placements[index].is_some_and(|placement| !placement.is_element()) {
            continue;
        }
        let id = element_tag(type_guid);

        let has_body_shape =
            extrusion.is_some() || solid_shape.is_some() || representation_map_index.is_some();
        let floor_annotation = property_set
            .as_ref()
            .is_some_and(|p| p.name == "RvtFloorGeometry");

        // Honest partial recovers: do not dump them into the hard
        // "unsupported_geometry_*" buckets used for walls missing curves.
        if floor_annotation && !has_body_shape {
            floor_boundary_only.add(ifc_type, name, id);
            continue;
        }

        if storey_index.is_none() && !aggregate_parts.contains(&index) {
            missing_level.add(ifc_type, name, id);
        }
        if location_feet.is_none() {
            unsupported_curve.add(ifc_type, name, id);
        }
        let carried_by_parts = !has_body_shape && wholes.contains(&index);
        if !has_body_shape && !carried_by_parts {
            missing_dimensions.add(ifc_type, name, id);
        }
        if location_feet.is_some() && !has_body_shape && !carried_by_parts {
            unsupported_profile.add(ifc_type, name, id);
        }
        if hosted_geometry_type(ifc_type) && host_element_index.is_none() {
            unresolved_host.add(ifc_type, name, id);
        }
    }

    let mut items = Vec::new();
    let mut decisions = Vec::new();
    for bucket in [
        unsupported_curve,
        unsupported_profile,
        unresolved_host,
        missing_level,
        missing_dimensions,
        floor_boundary_only,
    ] {
        let (item, made) = bucket.into_parts();
        items.extend(item);
        decisions.extend(made);
    }
    (items, decisions)
}

/// The decisions behind `exported.bounding_box_bodies`,
/// `exported.bounding_box_spaces`, `exported.area_body_refusals`,
/// `exported.slab_shape_refusals`, `exported.wall_base_refusals`,
/// `exported.wall_end_refusals`, `exported.wall_profile_refusals` and
/// `exported.saved_mesh_refusals` (#1326, #1384, #1396, #1473, #1645), read
/// from `model` as
/// [`exported_model_diagnostics`] counts them: a body that is only its
/// record's box, a room or space whose outline is its record's box, an Area
/// with no body, a shape-edited floor kept as its box, a wall that keeps its
/// base and a wall that keeps its end, each with its ElementId. A piece the
/// writer folds into another element's body (#1424) has none: it clones its
/// owner's properties and is not an element the IFC holds.
pub(crate) fn model_decisions(model: &IfcModel) -> Vec<export_decisions::ExportDecision> {
    use export_decisions::{DecisionStage, ExportDecision};
    let mut decisions = Vec::new();
    let placements = step_writer::placements(model);
    for (index, entity) in model.entities.iter().enumerate() {
        let entities::IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        if placements[index].is_some_and(|placement| !placement.is_element()) {
            continue;
        }
        if ifc_type == "IFCOPENINGELEMENT" {
            continue;
        }
        let id = element_tag(type_guid);
        let mut source = None;
        let mut space_outline = None;
        let mut refusals: Vec<&String> = Vec::new();
        let mut slab_refusals: Vec<&String> = Vec::new();
        let mut base_refusals: Vec<&String> = Vec::new();
        let mut end_refusals: Vec<&String> = Vec::new();
        let mut profile_refusals: Vec<&String> = Vec::new();
        let mut saved_refusals: Vec<&String> = Vec::new();
        let mut profile_resolved = false;
        for property in property_set.iter().flat_map(|set| &set.properties) {
            match (property.name.as_str(), &property.value) {
                (
                    export_content::AREA_BODY_REFUSAL_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => refusals.push(text),
                (
                    export_content::SLAB_SHAPE_REFUSAL_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => slab_refusals.push(text),
                (
                    export_content::WALL_BASE_REFUSAL_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => base_refusals.push(text),
                (
                    export_content::WALL_END_REFUSAL_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => end_refusals.push(text),
                (
                    export_content::WALL_PROFILE_REFUSAL_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => profile_refusals.push(text),
                (
                    export_content::SAVED_MESH_REFUSAL_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => saved_refusals.push(text),
                ("BodySource", entities::PropertyValue::Text(text)) => source = Some(text),
                (
                    export_content::SPACE_OUTLINE_SOURCE_PROPERTY,
                    entities::PropertyValue::Text(text),
                ) => space_outline = Some(text),
                ("ProfileResolved", entities::PropertyValue::Boolean(true)) => {
                    profile_resolved = true
                }
                _ => {}
            }
        }
        let mut push = |stage, reason: &str, detail: Option<&String>| {
            let mut decision = ExportDecision::new(stage, reason);
            decision.element_id = id;
            decision.class = Some(ifc_type.clone());
            decision.detail = detail.cloned();
            decisions.push(decision);
        };
        for text in refusals {
            push(
                DecisionStage::OutlineNotRead,
                "area_body_refused",
                Some(text),
            );
        }
        for text in slab_refusals {
            push(
                DecisionStage::BodyLeftAsBox,
                "slab_shape_refused",
                Some(text),
            );
        }
        for text in base_refusals {
            push(
                DecisionStage::BodyLeftAsBox,
                "wall_base_cut_refused",
                Some(text),
            );
        }
        for text in end_refusals {
            push(
                DecisionStage::BodyLeftAsBox,
                "wall_end_extension_refused",
                Some(text),
            );
        }
        for text in profile_refusals {
            push(
                DecisionStage::BodyLeftAsBox,
                "wall_profile_extension_refused",
                Some(text),
            );
        }
        for text in saved_refusals {
            push(
                DecisionStage::BodyLeftAsBox,
                "saved_mesh_not_used",
                Some(text),
            );
        }
        if let Some(source) = source {
            if (source == export_content::RECORD_BBOX_BODY_SOURCE
                || source == export_content::BEAM_BOX_BODY_SOURCE)
                && !profile_resolved
            {
                push(
                    DecisionStage::BodyLeftAsBox,
                    "body_is_record_box",
                    Some(source),
                );
            }
        }
        if ifc_type == "IFCSPACE"
            && space_outline.is_some_and(|text| text == export_content::SPACE_OUTLINE_RECORD_BOX)
        {
            push(
                DecisionStage::OutlineNotRead,
                "space_outline_is_record_box",
                None,
            );
        }
    }
    decisions
}

fn hosted_geometry_type(ifc_type: &str) -> bool {
    matches!(
        ifc_type,
        "IFCDOOR" | "IFCWINDOW" | "IFCOPENINGELEMENT" | "IFCOPENINGSTANDARDCASE"
    )
}

fn append_geometry_gap_warnings(
    warnings: &mut Vec<String>,
    exported: &ExportedModelDiagnostics,
    geometry_gaps: &[SkippedExportItem],
) {
    if exported.building_elements > 0 && exported.building_elements_with_geometry == 0 {
        warnings.push(
            "No exported building elements include decoded geometry; see skipped diagnostics for missing curve/profile/dimension data."
                .into(),
        );
    }
    if geometry_gaps.is_empty() {
        return;
    }

    let summary = geometry_gaps
        .iter()
        .map(|item| format!("{}={}", item.reason, item.count))
        .collect::<Vec<_>>()
        .join(", ");
    warnings.push(format!(
        "Unsupported or incomplete geometry was reported: {summary}."
    ));
}

fn count_arcwall_records(model: &IfcModel) -> usize {
    model
        .entities
        .iter()
        .filter(|entity| {
            matches!(
                entity,
                entities::IfcEntity::BuildingElement { name, .. } if name.starts_with("ArcWall-")
            )
        })
        .count()
}

fn count_diagnostic_proxy_elements(model: &IfcModel) -> usize {
    model
        .entities
        .iter()
        .filter(|entity| {
            matches!(
                entity,
                entities::IfcEntity::BuildingElement {
                    property_set: Some(property_set),
                    ..
                } if property_set.name == "RvtRsDiagnosticCandidate"
            )
        })
        .count()
}

fn diagnostic_candidate_class_counts(
    collection: &DiagnosticProxyCandidateCollection,
) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for candidate in &collection.candidates {
        *out.entry(candidate.decoded.class.clone()).or_insert(0) += 1;
    }
    out
}

fn diagnostic_candidate_display_name(candidate: &DiagnosticProxyCandidate) -> String {
    match candidate.decoded.id {
        Some(id) => format!("{}-{id}", candidate.decoded.class),
        None => format!(
            "{}-offset-{:x}",
            candidate.decoded.class, candidate.decoded.byte_range.start
        ),
    }
}

fn unsupported_export_features(model: &IfcModel) -> Vec<String> {
    let exported = exported_model_diagnostics(model);
    let mut features = Vec::new();
    if model.units.is_empty() {
        features.push("project_units_from_revit_bytes".into());
    }
    if model.building_storeys.is_empty() {
        features.push("revit_levels_to_ifc_storeys".into());
    }
    if exported.building_elements_with_geometry == 0 {
        features.push("real_file_element_geometry".into());
    } else if exported.building_elements_with_geometry < exported.building_elements {
        // Some categories carry a recovered body and others do not — a
        // narrower, still-honest claim than "no geometry at all" (#204
        // landed IFCCOLUMN bodies while Floors/Rooms stay annotations).
        features.push("partial_element_geometry".into());
    }
    // A host element's layers, each with its material and width, are read
    // from its type's compound structure (RE-53, RE-112) and written as an
    // `IfcMaterialLayerSetUsage` (RE-58: Revit's on 88 of 88 sets on Core
    // Interior and 15 of 15 on RE1 Architecture). The gap is a host element
    // written without them.
    if model.entities.iter().any(host_element_without_layers) {
        features.push("revit_compound_assemblies_and_walltype_widths".into());
    }
    if model.materials.is_empty() {
        features.push("revit_material_display_names".into());
    }
    let slab_count = exported.by_ifc_type.get("IFCSLAB").copied().unwrap_or(0);
    if slab_count == 0 {
        features.push("floor_plan_loop_slab_export".into());
    } else if model.entities.iter().any(slab_thickness_unresolved) {
        // A plan-loop slab is a boundary annotation with no thickness.
        // A record-backed slab carries the recorded bbox `z` extent,
        // which agrees with the reference export's
        // `IfcExtrudedAreaSolid.Depth` on 79 of 80 slabs and sums to
        // it on the 80th (#212, RE-22), so it does not raise this.
        features.push("floor_slab_extrusion_thickness".into());
    }
    let has_typed_door = exported.by_ifc_type.get("IFCDOOR").copied().unwrap_or(0) > 0;
    let has_typed_window = exported.by_ifc_type.get("IFCWINDOW").copied().unwrap_or(0) > 0;
    if !has_typed_door || !has_typed_window {
        features.push("typed_door_window_discrimination_and_host_binding".into());
    } else if model.entities.iter().any(|e| {
        matches!(
            e,
            entities::IfcEntity::BuildingElement { ifc_type, host_element_index, .. }
                if (ifc_type == "IFCDOOR" || ifc_type == "IFCWINDOW")
                    && host_element_index.is_none()
        )
    }) {
        // Typed Door/Window recovered (#211) but not attached to a host
        // wall — the discrimination half of the old composite feature is
        // closed, the host-binding half is not.
        features.push("door_window_host_wall_binding".into());
    }
    // RE-19 stands: an `IFCWALL` recovered from a partition element record
    // (#211) is not a schema-field wall decode. Only a wall carrying a
    // non-element-record body clears this feature.
    let has_schema_wall = model.entities.iter().any(|e| {
        matches!(
            e,
            entities::IfcEntity::BuildingElement { ifc_type, name, property_set, .. }
                if ifc_type == "IFCWALL"
                    && name.starts_with("Wall-")
                    && !matches!(
                        property_set,
                        Some(set) if set.name == ELEMENT_RECORD_PROPERTY_SET
                    )
        )
    });
    if !has_schema_wall {
        features.push("schema_field_wall_instances".into());
    }
    // #35: Revit's parameters reach IFC through the common property sets.
    // rvt-rs writes the values it reads (B49); the rest of an element's
    // parameters are not read, so a model with some is still partial.
    if pset_property_value_count(model) == 0 {
        features.push("revit_element_parameters_to_ifc_property_sets".into());
    } else {
        features.push("partial_revit_element_parameters".into());
    }
    features
}

#[derive(Debug, Default)]
struct ProductionWalkerStats {
    class_counts: std::collections::BTreeMap<String, usize>,
    mean_element_confidence: Option<f32>,
    elements_below_min_confidence: usize,
    /// The elements counted in `elements_below_min_confidence`, each with its
    /// record's place where it has one (#1326).
    below_min_confidence: Vec<crate::partition_element_records::LeftOutElement>,
    /// Exported elements whose "Export to IFC As" value the export does not
    /// apply, by `"<value> on <class>"` (#792).
    unapplied_export_values: std::collections::BTreeMap<String, usize>,
    /// [`DecodedExportDiagnostics::wall_curve_lengths_feet`].
    wall_curve_lengths_feet: std::collections::BTreeMap<u32, f64>,
    /// [`DecodedExportDiagnostics::walls_type_confirmed`].
    walls_type_confirmed: std::collections::BTreeSet<u32>,
}

fn production_walker_stats(
    rf: &mut crate::RevitFile,
    walker_limits: crate::walker::WalkerLimits,
) -> ProductionWalkerStats {
    let mut stats = ProductionWalkerStats::default();
    let Ok(elements) = crate::walker::walk_shared(
        rf,
        crate::walker::PRODUCTION_ELEMENT_MIN_SCORE,
        walker_limits,
        &crate::control::WalkerControl::default(),
    ) else {
        return stats;
    };
    let mut sum = 0.0_f32;
    let mut n = 0usize;
    let min_c = crate::walker::DEFAULT_MIN_ELEMENT_CONFIDENCE;
    for el in elements.iter() {
        *stats.class_counts.entry(el.class.clone()).or_insert(0) += 1;
        sum += el.provenance.confidence;
        n += 1;
        if !el.meets_confidence(min_c) {
            stats.elements_below_min_confidence += 1;
            let (stream, offset) = element_provenance::placement(el);
            stats
                .below_min_confidence
                .push(crate::partition_element_records::LeftOutElement {
                    element_id: el.id,
                    class: el.class.clone(),
                    stream,
                    offset,
                    detail: None,
                });
        } else {
            if let Some(value) = export_content::unapplied_export_value(el) {
                *stats
                    .unapplied_export_values
                    .entry(format!("{value} on {}", el.class))
                    .or_insert(0) += 1;
            }
            if let Some(id) = el.id {
                if let Some(length) = el.fields.iter().find_map(|(name, value)| match value {
                    crate::walker::InstanceField::Float { value, .. }
                        if name == crate::partition_schema_mvp::WALL_CURVE_LENGTH_FIELD =>
                    {
                        Some(*value)
                    }
                    _ => None,
                }) {
                    stats.wall_curve_lengths_feet.insert(id, length);
                }
                if el.fields.iter().any(|(name, value)| {
                    name == crate::partition_schema_mvp::WALL_TYPE_CONFIRMED_FIELD
                        && matches!(value, crate::walker::InstanceField::Bool(true))
                }) {
                    stats.walls_type_confirmed.insert(id);
                }
            }
        }
    }
    if n > 0 {
        stats.mean_element_confidence = Some(sum / n as f32);
    }
    stats
}

/// Each element's type name, the `Reference` in any of its `Pset_` sets or what an element
/// left out had there, by its index in `model.entities`: what an opening of the element's own
/// geometry (a floor's sketch void, a face-hosted cut) carries as its
/// `Pset_OpeningElementCommon.Reference` and
/// `Pset_EnvironmentalImpactIndicators.Reference`, as Revit's export writes
/// them (RE-237, RE-382).
pub(crate) fn host_references(model: &IfcModel) -> std::collections::HashMap<usize, String> {
    let mut out = std::collections::HashMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if let entities::IfcEntity::LeftOut {
            reference: Some(reference),
            ..
        } = entity
        {
            out.insert(index, reference.clone());
        }
        let entities::IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if !set.name.starts_with("Pset_") || out.contains_key(element) {
            continue;
        }
        let reference = set.properties.iter().find_map(|property| {
            match (&property.name[..], &property.value) {
                (
                    "Reference",
                    entities::PropertyValue::Identifier(text)
                    | entities::PropertyValue::Label(text),
                ) if !text.is_empty() => Some(text.clone()),
                _ => None,
            }
        });
        if let Some(reference) = reference {
            out.insert(*element, reference);
        }
    }
    out
}

/// A wall, a slab other than a stair landing, a roof or a ceiling written
/// with no material layer set: an element of a host type, whose layers the
/// type's compound structure holds, whose layers were not read.
fn host_element_without_layers(entity: &entities::IfcEntity) -> bool {
    let entities::IfcEntity::BuildingElement {
        ifc_type,
        predefined_type,
        material_layer_set_index: None,
        ..
    } = entity
    else {
        return false;
    };
    let predefined = predefined_type.as_deref();
    match ifc_type.to_ascii_uppercase().as_str() {
        "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCROOF" => true,
        "IFCSLAB" => predefined != Some("LANDING"),
        "IFCCOVERING" => predefined == Some("CEILING"),
        _ => false,
    }
}

/// The property values `write_step` writes in `Pset_` sets, counted as it
/// emits them: every building element's own set and further sets, then each
/// storey's sets and the building's when the model has a storey, and an
/// opening of its host's own geometry's `Reference` twice (RE-237, RE-382). A piece the
/// writer folds into another element's body writes none (#1424): it is no
/// element of the IFC, though it holds the sets of its owner.
fn pset_property_value_count(model: &IfcModel) -> usize {
    let values = |set: &entities::PropertySet| {
        if set.name.starts_with("Pset_") {
            set.properties.len()
        } else {
            0
        }
    };
    let placements = step_writer::placements(model);
    let is_written_element = |index: usize| {
        matches!(
            model.entities.get(index),
            Some(entities::IfcEntity::BuildingElement { .. })
        ) && !matches!(placements.get(index), Some(Some(placement)) if !placement.is_element())
    };
    let elements: usize = model
        .entities
        .iter()
        .enumerate()
        .map(|(index, entity)| match entity {
            entities::IfcEntity::BuildingElement {
                property_set: Some(set),
                ..
            } if is_written_element(index) => values(set),
            entities::IfcEntity::ElementPropertySet { element, set }
                if is_written_element(*element) =>
            {
                values(set)
            }
            // RE-538: a system's one value, its `Reference`.
            entities::IfcEntity::DistributionSystem {
                name,
                object_type,
                members,
                ..
            } if members.iter().any(|member| is_written_element(*member)) => {
                usize::from(object_type.is_some() || name.is_some())
            }
            // RE-541: a zone's `Reference`, `IsExternal` and air-side `Name`.
            entities::IfcEntity::Zone { spaces, .. }
                if spaces.iter().any(|space| is_written_element(*space)) =>
            {
                3
            }
            _ => 0,
        })
        .sum();
    let references = host_references(model);
    // RE-237, RE-382: an opening of its host's own geometry holds the host's
    // type name twice, in `Pset_OpeningElementCommon` and
    // `Pset_EnvironmentalImpactIndicators`.
    let openings = 2 * model
        .entities
        .iter()
        .filter(|entity| match entity {
            entities::IfcEntity::VoidOpening { host, .. }
            | entities::IfcEntity::HostedCutOpening { host, .. } => references.contains_key(host),
            _ => false,
        })
        .count();
    // RE-321: a wall's cut opening holds its cutter's type name twice, in
    // `Pset_OpeningElementCommon` and `Pset_EnvironmentalImpactIndicators`,
    // and (RE-386) each property its cutter's parameters name in its set.
    let mut cutter_values = std::collections::BTreeMap::<usize, usize>::new();
    for entity in &model.entities {
        if let entities::IfcEntity::CutterOpeningSet { element, set } = entity {
            *cutter_values.entry(*element).or_default() += values(set);
        }
    }
    let wall_cuts: usize = model
        .entities
        .iter()
        .map(|entity| match entity {
            entities::IfcEntity::WallCutOpening {
                reference_from,
                outline_feet,
                ..
            } if outline_feet.len() >= 3 => {
                2 * usize::from(references.contains_key(reference_from))
                    + cutter_values.get(reference_from).copied().unwrap_or(0)
            }
            _ => 0,
        })
        .sum();
    // RE-381: so does the opening of a wall's own elevation profile, where the
    // wall has one and the opening is written (a region cut in the wall's body
    // has no outline left).
    let wall_profiles = 2 * model
        .entities
        .iter()
        .filter(|entity| match entity {
            entities::IfcEntity::WallProfileOpening {
                host, outline_feet, ..
            } => outline_feet.len() >= 3 && references.contains_key(host),
            _ => false,
        })
        .count();
    let storeys: usize = (0..model.building_storeys.len())
        .flat_map(|index| {
            entities::PropertySet::storey_sets_for(model.storey_properties.get(&index))
        })
        .map(|set| values(&set))
        .sum();
    let information = project_names::texts(model);
    let building = if model.building_storeys.is_empty() {
        0
    } else {
        values(&entities::PropertySet::building_set(
            model.building_storeys.len(),
        )) + usize::from(information.is_some())
            - usize::from(!step_writer::every_storey_holds_an_element(model))
    };
    // RE-643, RE-658: the site's `Reference`.
    let site = usize::from(
        information.is_some()
            || site_ground::site_name(model)
                .and_then(site_ground::what_it_is)
                .is_some(),
    );
    elements
        + storeys
        + building
        + site
        + openings
        + wall_cuts
        + wall_profiles
        + step_writer::type_object_pset_values(model)
}

fn export_confidence_summary(
    mode: ExportDiagnosticsMode,
    exported: &ExportedModelDiagnostics,
    has_project_metadata: bool,
    diagnostic_proxy_elements: usize,
    warning_count: usize,
    unexported_element_records: usize,
) -> ExportConfidenceSummary {
    let has_typed_elements = exported
        .by_ifc_type
        .iter()
        .any(|(ifc_type, count)| *count > 0 && ifc_type != "IFCBUILDINGELEMENTPROXY");
    let has_geometry = exported.building_elements_with_geometry > 0;
    let has_diagnostic_proxies = diagnostic_proxy_elements > 0;
    let level = if mode == ExportDiagnosticsMode::Placeholder || exported.building_elements == 0 {
        "scaffold"
    } else if has_geometry {
        "geometry"
    } else if has_diagnostic_proxies {
        "diagnostic_partial"
    } else if has_typed_elements {
        "typed_no_geometry"
    } else {
        "proxy_only"
    };

    let mut score = 0.10f32;
    if has_project_metadata {
        score += 0.15;
    }
    if exported.unit_assignment_count > 0 {
        score += 0.10;
    }
    let mut element_score = 0.0f32;
    if exported.building_elements > 0 {
        element_score += 0.20;
    }
    if has_typed_elements {
        element_score += 0.20;
    }
    if has_geometry {
        element_score += 0.25;
    }
    // Records the scan found but could not export (RE-30) are elements the
    // IFC is missing, so the element terms only count for the exported
    // share. Metadata and units are recovered either way.
    if unexported_element_records > 0 {
        let exported_elements = exported.building_elements as f32;
        element_score *=
            exported_elements / (exported_elements + unexported_element_records as f32);
    }
    score += element_score;
    if has_diagnostic_proxies {
        score -= 0.05;
    }

    ExportConfidenceSummary {
        level: level.into(),
        score: score.clamp(0.0, 1.0),
        has_project_metadata,
        has_typed_elements,
        has_geometry,
        has_diagnostic_proxies,
        warning_count,
        unexported_element_records,
    }
}
