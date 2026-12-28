//! High-level reader API. Opens a `.rvt` / `.rfa` / `.rte` / `.rft` file
//! and exposes its streams + parsed metadata.

use crate::{
    Error, Result,
    basic_file_info::BasicFileInfo,
    class_index, compression,
    part_atom::PartAtom,
    streams::{
        BASIC_FILE_INFO, CONTENTS, FORMATS_LATEST, GLOBAL_CONTENT_DOCUMENTS,
        GLOBAL_DOC_INCREMENT_TABLE, GLOBAL_ELEM_TABLE, GLOBAL_HISTORY, GLOBAL_LATEST,
        GLOBAL_PARTITION_TABLE, PART_ATOM, PROJECT_INFORMATION, REVIT_PREVIEW_4_0,
        TRANSMISSION_DATA,
    },
};
use cfb::CompoundFile;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

/// Default maximum file size accepted by [`RevitFile::open`].
///
/// 2 GiB is above any real-world Revit project we've observed
/// (typical: few MB–a few hundred MB; worksharing extreme: ~1 GiB)
/// and well below "pathological or hostile" territory. Callers with
/// specific larger-file needs should use [`RevitFile::open_with_limits`].
pub const DEFAULT_MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Default maximum stream size accepted by [`RevitFile::read_stream`].
///
/// 256 MiB per stream is comfortably above any observed stream. The
/// largest legitimate stream we've seen in the corpus is ~40 MiB
/// (Global/Latest on a large worksharing project). Hostile input
/// with a claimed huge stream size will be rejected before a
/// multi-GB allocation.
pub const DEFAULT_MAX_STREAM_BYTES: u64 = 256 * 1024 * 1024;

/// The most inflated bytes the handle's partition memo holds at once
/// ([`RevitFile::inflated_partition`]). Each stream is capped, at 1 GiB by
/// default, but not their sum, so a crafted file of many streams held every
/// one (#1833). No real file comes near 16 GiB: the 1.13 GB client model
/// peaks at 5.1 GB in all (docs/viewer-api.md). Past it the memo is let go
/// whole before the next stream joins it; a reader keeps the `Arc` it was
/// given, and a later ask inflates again, so no output changes (Griffin,
/// 2026-11-12, "Bound it at 16 GiB").
const INFLATED_MEMO_BUDGET_BYTES: u64 = 16 << 30;

/// The most bytes the memo of [`RevitFile::header_hits`] holds at once. A hit
/// is a `usize`, and a partition carrying the ten-byte element-data header
/// every ten bytes is held again at 0.8 of its size, for each (stream,
/// header), for the handle's life (#1833). RE-144 counts the header's places
/// on the reference models at 50,951 (Core Interior, every partition), 40,149
/// (RE1 Architecture) and 5,277 (Einhoven): 0.4 MiB at most, and this is 165
/// times that. Past it the memo is dropped whole; a reader keeps the `Arc` it
/// was given and a later ask searches again, so no output changes.
const HEADER_HITS_BUDGET_BYTES: usize = 64 * 1024 * 1024;

/// Limits applied when opening a Revit file. Protects against
/// pathological or hostile input that would otherwise force
/// unbounded memory allocation.
///
/// RVT is a file-upload target, and bounded resource
/// consumption is a DoS-safety requirement, not a nice-to-have.
#[derive(Debug, Clone, Copy)]
pub struct OpenLimits {
    /// Maximum file size accepted. File bytes are read into memory
    /// entirely on open (CFB requires random access), so this
    /// doubles as an upper bound on the initial allocation.
    pub max_file_bytes: u64,
    /// Maximum per-stream size accepted by [`RevitFile::read_stream`].
    /// Streams larger than this cause an error rather than a
    /// multi-GB alloc.
    pub max_stream_bytes: u64,
    /// Inflate limits applied to every `compression::inflate_at`
    /// call sourced from this `RevitFile`. Keeps bounded-decompression
    /// and open-limits consistent so a file opened under restrictive
    /// limits doesn't accidentally re-inflate under permissive ones.
    pub inflate_limits: compression::InflateLimits,
}

impl Default for OpenLimits {
    fn default() -> Self {
        Self {
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_stream_bytes: DEFAULT_MAX_STREAM_BYTES,
            inflate_limits: compression::InflateLimits::default(),
        }
    }
}

/// A stream rvt-rs did not read whole, because of a resource limit (#1075) or
/// because the file does not hold all of it ([`UnreadKind::CutShort`]). Every
/// reader that needed it went on without it, so what it holds is missing from
/// whatever the handle produced; [`RevitFile::unread_streams`] lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UnreadStream {
    /// The stream, e.g. `Partitions/189`.
    pub name: String,
    /// Its stored size in bytes.
    pub stored_bytes: u64,
    /// Which limit stopped it, or that the file cuts it short.
    pub kind: UnreadKind,
    /// That limit in bytes; for [`UnreadKind::CutShort`], how many of its bytes
    /// could be read.
    pub limit: u64,
}

/// One phase of a project: its ElementId and, where the file names it, its
/// name ([`RevitFile::project_phases`]).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[non_exhaustive]
pub struct ProjectPhase {
    /// The phase's ElementId, which [`RevitFile::set_export_phase`] takes as
    /// well as its name.
    pub id: i64,
    /// The phase's name (`ProjectPhase.m_name`), if the file holds one.
    pub name: Option<String>,
}

/// What kept a stream from being read whole ([`UnreadStream`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum UnreadKind {
    /// The stream is larger than [`OpenLimits::max_stream_bytes`] and was not
    /// read at all.
    StreamTooLarge,
    /// One of its gzip members would inflate past
    /// [`compression::InflateLimits::max_output_bytes`] and was left out.
    MemberTooLarge,
    /// Its members together would inflate past
    /// [`compression::InflateLimits::max_stream_total_bytes_for`]; those after
    /// the cap were left out.
    InflatedTotalTooLarge,
    /// Its bytes end, or cannot be read on, before the length the file gives
    /// it: the file is damaged, or was not copied whole. No limit is to blame,
    /// and raising one does not help.
    CutShort,
}

impl UnreadKind {
    /// Short machine-readable name, as the export diagnostics use it.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::StreamTooLarge => "stream_too_large",
            Self::MemberTooLarge => "inflated_member_too_large",
            Self::InflatedTotalTooLarge => "inflated_total_too_large",
            Self::CutShort => "stream_cut_short",
        }
    }
}

impl std::fmt::Display for UnreadStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.kind {
            UnreadKind::StreamTooLarge => "is larger than the stream limit",
            UnreadKind::MemberTooLarge => {
                "has a compressed member that inflates past the inflate limit"
            }
            UnreadKind::InflatedTotalTooLarge => {
                "inflates past the limit on one stream's inflated total"
            }
            UnreadKind::CutShort => {
                return write!(
                    f,
                    "stream {:?} ends after {} of its {} bytes (the file is damaged or was not copied whole), so what it holds is missing",
                    self.name, self.limit, self.stored_bytes
                );
            }
        };
        // The name is text from the file and is quoted, as the phase error's is: a
        // name with a newline or a control character cannot forge a line in a
        // log (#1884).
        write!(
            f,
            "stream {:?} ({} bytes stored) {what} of {} bytes, so what it holds is missing",
            self.name, self.stored_bytes, self.limit
        )
    }
}

/// Opened Revit file. Holds the CFB handle + cached stream bytes.
pub struct RevitFile {
    cfb: CompoundFile<Cursor<Vec<u8>>>,
    /// Limits to apply on subsequent reads. Copied from the
    /// `OpenLimits` passed at construction; defaults to
    /// `OpenLimits::default()` for back-compat `open`/`open_bytes`.
    limits: OpenLimits,
    /// Memoised inflate of multi-member streams, keyed by stream path.
    /// Every `Partitions/*` consumer (element records, arc walls, plan
    /// loops, level records, IFC export overrides, the partition
    /// scanner) used to read and inflate the same streams again, and a
    /// geometry export runs a dozen of those passes over ~180 MiB of
    /// inflated bytes. The streams are immutable for the lifetime of
    /// the handle — `RevitFile` never writes — so one inflate serves
    /// all of them.
    inflated: std::collections::HashMap<String, Arc<compression::InflatedStream>>,
    /// The inflated bytes `inflated` holds, and the prepared streams the
    /// native record walks keep with them, kept under
    /// [`INFLATED_MEMO_BUDGET_BYTES`].
    inflated_bytes: u64,
    /// Every `Partitions/*` stream inflated so far, held or not: the
    /// progress count, which a count of `inflated`'s keys would lower each
    /// time the memo is let go.
    partitions_inflated: BTreeSet<String>,
    /// Memoised `Partitions/NN` string-record extraction. The UTF-16
    /// decode over the whole partition is the single most expensive
    /// step after inflate, and unit recovery, storey names and the
    /// partition MVP each asked for it independently.
    partition_strings: Option<Arc<Vec<crate::object_graph::StringRecord>>>,
    /// Memoised RE-35 second-prologue ElementIds. Every category sweep and
    /// the unattributed count read the same result, so the record chains
    /// are walked once per file.
    second_prologue_ids: Option<Arc<crate::partition_element_records::SecondPrologueIds>>,
    /// Memoised RE-38 family and type names.
    element_names: Option<Arc<crate::partition_names::ElementNames>>,
    /// The curtain panel types that are empty ([`RevitFile::memoised_empty_panel_types`]).
    empty_panel_types: Option<Arc<BTreeSet<u32>>>,
    /// Memoised design option sets and their primary options (RE-40).
    design_options: Option<Arc<crate::partition_design_options::DesignOptions>>,
    /// Memoised phase order and the elements not in the export phase (#328).
    phase_filter: Option<Arc<crate::native_phases::PhaseFilter>>,
    /// The ElementId of the phase [`RevitFile::set_export_phase`] chose.
    chosen_export_phase: Option<i64>,
    /// The Areas of a Revit 2015 to 2023 file the reader left unwritten, by
    /// why (RE-324), set when the Areas are read.
    unwritten_areas: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    /// What became of each frame at the markers of a Revit 2008 to 2023 file
    /// (#1389), set when its element records are recovered.
    element_record_stages: Option<crate::partition_element_records_2023::RecordStages>,
    /// Whether the recovery lists the frames that stop, for the log of
    /// decisions ([`Self::record_frame_decisions`], #1389).
    frame_decisions: bool,
    /// The chain records of Revit 2024 and later, declared, whose entry block
    /// did not read when the Areas were looked for (RE-333).
    dropped_chain_entries: usize,
    /// Memoised production walk: the elements
    /// [`crate::walker::iter_elements_with_control`] yields for a minimum
    /// score and walker limits. An export walks once to write and again for
    /// its diagnostics' class counts; the second reuses the first.
    // Tracker: B71.
    walk: Option<CachedWalk>,
    /// Memoised partition ArcWall scan for a release and walker limits: the
    /// production walk, the partition MVP and the IFC export (twice) each ran
    /// the same scan over every partition.
    arc_wall_scan: Option<CachedArcWallScan>,
    /// Where an export in progress reports each `Partitions/*` stream it
    /// inflates, and how many there are ([`Self::report_partition_inflates_to`]).
    /// Held as `AssertUnwindSafe` so the handle keeps the unwind-safety it
    /// has without one: a control wraps a caller's closure, which is neither.
    partition_progress: Option<(
        std::panic::AssertUnwindSafe<crate::control::WalkerControl>,
        u64,
    )>,
    /// The partition recovery's section in progress, plus one, and its number
    /// of sections; 0 while no recovery runs ([`Self::report_recovery_section`]).
    /// Plain integers, not atomics: interior mutability would take `Freeze` off
    /// the handle, a change to its public traits.
    recovery_section: u64,
    recovery_sections: u64,
    /// Memoised data objects (RE-153) of each partition stream: the
    /// original symbols, railing types and MEP systems each scanned every
    /// partition for them.
    // Tracker: B80.
    data_objects: std::collections::HashMap<String, PartitionDataObjects>,
    /// Memoised offsets of an element-data header in a partition, by stream
    /// and header: a dozen element-data readers each searched every partition
    /// for the release's header.
    header_hits: std::collections::HashMap<(String, Vec<u8>), Arc<Vec<usize>>>,
    /// The bytes `header_hits` holds, one `usize` a hit, kept under
    /// [`HEADER_HITS_BUDGET_BYTES`].
    header_hits_bytes: usize,
    /// Memoised native extraction preamble: each native consumer read
    /// the schema, the element index and the increments again.
    // Tracker: B82.
    native_preamble: Option<Arc<crate::native_document::Preamble>>,
    /// How many deferred history episode pointers the memoised preamble read:
    /// 0 for every file the default reading accepts. Only the research route
    /// of RE-342 reads a history that holds any, and the default reading is
    /// never answered with a preamble that did.
    native_preamble_deferred: usize,
    /// Memoised parameter-definition pass of native extraction, with the
    /// options it was read under (#1237).
    native_definitions: Option<(
        crate::native_document::DefinitionKey,
        Arc<crate::native_document::DefinitionPass>,
    )>,
    /// What the project's information says (RE-646), once that pass has come by it.
    project_information: Option<crate::native_project_information::ProjectInformation>,
    /// Memoised index of every native record's partitions, one for each
    /// channel a pass reads alone (#1032): each native pass walked every
    /// partition again to find its records. 102 holds the elements' records,
    /// 103 their saved graphics (#1694).
    native_record_indexes: BTreeMap<u64, Arc<crate::native_document::RecordIndex>>,
    /// How many of its two end faces the Revit solid of each curtain mullion
    /// keeps, and how many of those ends have a partner, by ElementId, where the
    /// boxes of its curtain wall's mullions say (RE-268, RE-439), set when the
    /// partition's mullions are read, for the pass that draws their bodies from
    /// saved meshes (RE-404).
    mullion_kept_ends: Option<Arc<BTreeMap<u32, crate::partition_schema_mvp::KeptEnds>>>,
    /// The unit axis each curtain mullion runs along, in the model's frame, by
    /// ElementId, set when the partition's mullions are read, for the pass that
    /// draws them from saved meshes (RE-418).
    mullion_axes: Option<Arc<BTreeMap<u32, [f64; 3]>>>,
    /// The columns each wall gives way to (RE-522).
    wall_columns: Option<Arc<BTreeMap<u32, Vec<u32>>>>,
    /// The solid each door's or window's family cuts out of its wall, where it
    /// is, in the model's frame (RE-558).
    opening_solids: Option<Arc<BTreeMap<u32, crate::native_symbol_cuts::CutSolid>>>,
    /// The bars of each set, from the step that names its element to the one that draws them
    /// (RE-543).
    bar_sets: Option<BTreeMap<u64, crate::native_rebar::BarSet>>,
    /// How many layers the type of each wall has (RE-520, RE-569).
    wall_layer_counts: Option<Arc<BTreeMap<u32, usize>>>,
    /// The walls whose saved mesh has cuts that no opening is written for (RE-554).
    walls_with_cuts_left_out: Option<Arc<BTreeSet<u32>>>,
    /// The model groups (RE-599).
    model_groups: Option<Arc<BTreeMap<u64, crate::native_model_groups::ModelGroup>>>,
    /// The stairs that repeat ([`Self::remember_repeated_stairs`]).
    repeated_stairs: Option<Vec<crate::native_multistory_stairs::RepeatedStair>>,
    uneven_rooms: Option<Arc<BTreeSet<u32>>>,
    /// Memoised `Formats/Latest` classes: a dozen partition readers each
    /// read and parsed the schema again for a few class tags.
    schema_classes_memo: Option<Arc<crate::formats::SchemaClasses>>,
    layout_release_memo: Option<u32>,
    /// Memoised display units of the project's `UnitsElem` (RE-445): the
    /// export's model and its diagnostics both ask for them.
    project_units_memo:
        Option<Arc<Result<Option<crate::native_project_units::ProjectUnits>, String>>>,
    /// Memoised material names (RE-58, RE-203), by release and the hash of
    /// the declared ids they were read for: half a dozen material steps of
    /// an export each asked for them.
    material_names: std::collections::HashMap<(u32, u64), Arc<BTreeMap<u32, String>>>,
    /// Memoised material appearances, keyed as `material_names` is:
    /// the material, wall and layer steps of an export each ask for them.
    material_appearances: std::collections::HashMap<
        (u32, u64),
        Arc<BTreeMap<u32, crate::partition_materials::MaterialAppearance>>,
    >,
    /// Memoised materials as their own records hold them (RE-547): the name and
    /// appearance steps both read them.
    material_records: Option<Arc<BTreeMap<u32, crate::partition_materials::MaterialRecord>>>,
    /// Memoised type-definition records (`partition_type_records::scan_type_records`),
    /// by release, category and the hash of the declared ids they were read for.
    type_records: std::collections::HashMap<
        (u32, i64, u64),
        Arc<Vec<crate::partition_type_records::PartitionTypeRecord>>,
    >,
    /// Memoised parsed `Global/ElemTable` records (`elem_table::parse_records`).
    elem_table_records: Option<Arc<Vec<crate::elem_table::ElemRecord>>>,
    /// Memoised declared ElementId set from `Global/ElemTable`.
    elem_table_declared_ids: Option<Arc<BTreeSet<u32>>>,
    /// Memoised materials each category's graphics styles name (RE-206).
    category_style_materials: Option<Arc<BTreeMap<i64, BTreeSet<u32>>>>,
    /// Streams not read whole (#1075): over a limit, or cut short in the file.
    unread_streams: Vec<UnreadStream>,
    /// The readers that stopped at a work budget under this handle's walk
    /// or exports, with how often (#1833, [`crate::budget`]).
    budget_stops: crate::budget::Stops,
    /// Doors and windows written as such though their type's record was not
    /// read (#1247).
    unread_type_doors_windows: BTreeSet<u32>,
    /// Types and text parameters (Fire Rating, Manufacturer) left out because
    /// the copies of a family type table's entry, or an entry and RE-77's,
    /// disagree (RE-354).
    disagreeing_type_texts: BTreeSet<(u32, &'static str)>,
    /// Memoised steps of the walls' native records that name a cutting element
    /// (`research::native_wall_cuts::wall_cut_steps`), by wall, and the walls
    /// whose record was looked for, found or not: the openings the walls
    /// carry and the walls drawn from their saved mesh (RE-340) each asked for
    /// the same records.
    pub(crate) wall_cut_steps_memo: BTreeMap<u64, Vec<crate::native_wall_cuts::WallCutStep>>,
    pub(crate) wall_cut_steps_asked: BTreeSet<u64>,
    /// Of the walls in `wall_cut_steps_asked`, those whose record was read as a
    /// wall's and holds no base join (#1046): the same walk of the records
    /// gives it (`research::native_wall_cuts::walls_with_no_base_join`).
    pub(crate) wall_no_base_join_memo: BTreeSet<u64>,
    /// Family instances written as spaces that were left out because their
    /// family draws no model form (RE-312, #1262), by class.
    bodiless_family_spaces: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    /// How many family instances written as spaces were not checked for a 3D
    /// body, and why, where the check could not run (RE-312).
    bodiless_family_space_error: Option<(usize, String)>,
    /// Family instances left out because their type draws nothing visible
    /// (RE-363), by class, and the error that stopped that check.
    invisible_type_instances:
        BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    invisible_type_error: Option<(usize, String)>,
    /// Curtain panels left out because they are the host panel of another
    /// curtain wall's grid (#1975), by class, and the error that stopped that
    /// check.
    host_panel_instances: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    host_panel_error: Option<(usize, String)>,
    /// Curtain mullions whose host and type could not be checked because the
    /// native reader refused the file or failed (#1158); they are still
    /// written, without the plain-host classification.
    mullion_host_error: Option<(usize, String)>,
    /// Elements a rule of the recovery left out, by the reason the export
    /// diagnostics count them under.
    left_out: BTreeMap<&'static str, Vec<crate::partition_element_records::LeftOutElement>>,
    /// Whether the recovery leaves the reinforcing bars out ([`Self::set_reinforcement_off`]).
    reinforcement_off: bool,
    /// The copy of an element's data each reader took a value from, by
    /// ElementId, noted where the reader chose it (#1360). `None` unless the
    /// export asked for the provenance table: the readers then note nothing.
    value_sources: Option<crate::ifc::element_provenance::ValueSourceNotes>,
}

/// The limits it was opened with and how many streams it has inflated so
/// far; the container's bytes and the caches are left out.
impl std::fmt::Debug for RevitFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RevitFile")
            .field("limits", &self.limits)
            .field("inflated_streams", &self.inflated.len())
            .finish_non_exhaustive()
    }
}

/// A partition stream's data objects, each at its offset (RE-153).
#[cfg(feature = "unstable-research")]
pub type PartitionDataObjects = Arc<Vec<(usize, crate::partition_room_parameters::DataObject)>>;
#[cfg(not(feature = "unstable-research"))]
pub(crate) type PartitionDataObjects =
    Arc<Vec<(usize, crate::partition_room_parameters::DataObject)>>;

/// A memoised walk: its minimum score, its limits and its elements.
type CachedWalk = (
    i64,
    crate::walker::WalkerLimits,
    Arc<Vec<crate::walker::DecodedElement>>,
);

/// A memoised ArcWall scan: its release, its limits and its result.
type CachedArcWallScan = (
    u32,
    crate::walker::WalkerLimits,
    Arc<crate::partition_arc_walls::PartitionArcWallScan>,
);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Summary {
    pub file_size: u64,
    pub streams: Vec<String>,
    pub version: u32,
    pub build: Option<String>,
    pub original_path: Option<String>,
    pub guid: Option<String>,
    pub locale: Option<String>,
    pub partition_stream: Option<String>,
    pub partatom: Option<PartAtom>,
    pub class_name_count: usize,
    pub class_name_sample: Vec<String>,
}

impl RevitFile {
    /// Open a Revit file from disk, under the default [`OpenLimits`].
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when the file cannot be read (its message names the
    /// path), [`Error::NotACfbFile`] when it does not start with the OLE2 /
    /// MS-CFB magic bytes (`D0 CF 11 E0 A1 B1 1A E1`), [`Error::TooLarge`]
    /// when it is larger than [`OpenLimits::max_file_bytes`], and
    /// [`Error::Cfb`] when its container does not open.
    ///
    /// # Examples
    ///
    /// ```
    /// use rvt::RevitFile;
    ///
    /// let mut rf = RevitFile::open("corpus/tier1/architectural-2024/architectural-2024.rvt")?;
    /// let summary = rf.summarize_strict()?;
    /// println!("Revit {}", summary.version);
    /// # Ok::<(), rvt::Error>(())
    /// ```
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with_limits(path, OpenLimits::default())
    }

    /// Open a Revit file from disk with explicit resource limits.
    ///
    /// Stats the file before reading; refuses if file size exceeds
    /// `limits.max_file_bytes` to prevent multi-GB allocations from
    /// a hostile input. Back-compat [`Self::open`] calls this with
    /// `OpenLimits::default()` (2 GiB file, 256 MiB per stream, 256
    /// MiB per inflate).
    ///
    /// ```
    /// use rvt::reader::{OpenLimits, RevitFile};
    ///
    /// // Only accept files up to 100 MB.
    /// let limits = OpenLimits {
    ///     max_file_bytes: 100 * 1024 * 1024,
    ///     ..OpenLimits::default()
    /// };
    /// let path = "corpus/tier1/architectural-2024/architectural-2024.rvt";
    /// let rf = RevitFile::open_with_limits(path, limits)?;
    /// assert!(!rf.stream_names().is_empty());
    ///
    /// // A file over the limit is refused before it is read.
    /// let tiny = OpenLimits { max_file_bytes: 1024, ..OpenLimits::default() };
    /// assert!(matches!(
    ///     RevitFile::open_with_limits(path, tiny),
    ///     Err(rvt::Error::TooLarge { .. })
    /// ));
    /// # Ok::<(), rvt::Error>(())
    /// ```
    pub fn open_with_limits(path: impl AsRef<Path>, limits: OpenLimits) -> Result<Self> {
        let path = path.as_ref();
        // Name the file in I/O errors: a batch run over a folder otherwise
        // reports a bare "No such file or directory". The `ErrorKind` is kept
        // so callers (and the Python bindings) can still match on it.
        let with_path = |e: std::io::Error| {
            Error::Io(std::io::Error::new(
                e.kind(),
                format!("{}: {e}", path.display()),
            ))
        };
        let metadata = std::fs::metadata(path).map_err(with_path)?;
        if metadata.is_dir() {
            return Err(Error::Io(std::io::Error::new(
                std::io::ErrorKind::IsADirectory,
                format!(
                    "{}: is a directory, not a .rvt / .rfa / .rte / .rft file",
                    path.display()
                ),
            )));
        }
        if metadata.len() > limits.max_file_bytes {
            return Err(Error::TooLarge {
                what: "the file".into(),
                size: metadata.len(),
                limit: limits.max_file_bytes,
            });
        }
        let mut f = File::open(path).map_err(with_path)?;
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        f.read_to_end(&mut bytes).map_err(with_path)?;
        Self::open_bytes_with_limits(bytes, limits).map_err(|e| e.in_file(path))
    }

    /// Open a Revit file from an in-memory byte buffer.
    ///
    /// Useful for callers that have the file bytes already (e.g. streamed
    /// over the network). Equivalent to `open` after a `read_to_end`.
    ///
    /// # Errors
    ///
    /// [`Error::NotACfbFile`] when the bytes do not start with the OLE2 /
    /// MS-CFB magic bytes, [`Error::TooLarge`] when they exceed
    /// [`OpenLimits::max_file_bytes`], and [`Error::Cfb`] when the container
    /// does not open.
    ///
    /// # Examples
    ///
    /// ```
    /// use rvt::RevitFile;
    /// // Four bytes that are definitely not a valid CFB file.
    /// let result = RevitFile::open_bytes(b"nope".to_vec());
    /// assert!(matches!(result, Err(rvt::Error::NotACfbFile)));
    /// ```
    pub fn open_bytes(bytes: Vec<u8>) -> Result<Self> {
        Self::open_bytes_with_limits(bytes, OpenLimits::default())
    }

    /// Open-bytes variant with explicit limits. The byte count check
    /// has already been done by the caller if they came through
    /// [`Self::open_with_limits`]; here it's repeated for in-memory
    /// paths that skip disk stat.
    ///
    /// ```
    /// use rvt::reader::{OpenLimits, RevitFile};
    ///
    /// let bytes = std::fs::read("corpus/tier1/architectural-2024/architectural-2024.rvt")?;
    /// let rf = RevitFile::open_bytes_with_limits(bytes.clone(), OpenLimits::default())?;
    /// assert!(!rf.stream_names().is_empty());
    ///
    /// // Bytes over the limit are refused before they are parsed.
    /// let tiny = OpenLimits { max_file_bytes: 1024, ..OpenLimits::default() };
    /// assert!(matches!(
    ///     RevitFile::open_bytes_with_limits(bytes, tiny),
    ///     Err(rvt::Error::TooLarge { .. })
    /// ));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn open_bytes_with_limits(mut bytes: Vec<u8>, limits: OpenLimits) -> Result<Self> {
        if (bytes.len() as u64) > limits.max_file_bytes {
            return Err(Error::TooLarge {
                what: "the in-memory buffer".into(),
                size: bytes.len() as u64,
                limit: limits.max_file_bytes,
            });
        }
        if bytes.len() < 8 || bytes[..8] != [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
            return Err(Error::NotACfbFile);
        }
        crate::difat::end_chain(&mut bytes);
        let cfb = CompoundFile::open(Cursor::new(bytes)).map_err(|e| Error::Cfb {
            op: "open",
            path: None,
            source: e,
        })?;
        Ok(Self {
            cfb,
            limits,
            inflated: std::collections::HashMap::new(),
            inflated_bytes: 0,
            partitions_inflated: BTreeSet::new(),
            partition_strings: None,
            second_prologue_ids: None,
            element_names: None,
            empty_panel_types: None,
            design_options: None,
            phase_filter: None,
            chosen_export_phase: None,
            unwritten_areas: BTreeMap::new(),
            element_record_stages: None,
            frame_decisions: false,
            dropped_chain_entries: 0,
            walk: None,
            arc_wall_scan: None,
            partition_progress: None,
            recovery_section: 0,
            recovery_sections: 0,
            data_objects: std::collections::HashMap::new(),
            header_hits: std::collections::HashMap::new(),
            header_hits_bytes: 0,
            native_preamble: None,
            native_preamble_deferred: 0,
            native_definitions: None,
            project_information: None,
            native_record_indexes: BTreeMap::new(),
            mullion_kept_ends: None,
            mullion_axes: None,
            wall_columns: None,
            opening_solids: None,
            bar_sets: None,
            wall_layer_counts: None,
            walls_with_cuts_left_out: None,
            model_groups: None,
            repeated_stairs: None,
            uneven_rooms: None,
            schema_classes_memo: None,
            layout_release_memo: None,
            project_units_memo: None,
            material_names: std::collections::HashMap::new(),
            material_appearances: std::collections::HashMap::new(),
            material_records: None,
            type_records: std::collections::HashMap::new(),
            elem_table_records: None,
            elem_table_declared_ids: None,
            category_style_materials: None,
            unread_streams: Vec::new(),
            budget_stops: crate::budget::Stops::new(),
            unread_type_doors_windows: BTreeSet::new(),
            disagreeing_type_texts: BTreeSet::new(),
            wall_cut_steps_memo: BTreeMap::new(),
            wall_cut_steps_asked: BTreeSet::new(),
            wall_no_base_join_memo: BTreeSet::new(),
            bodiless_family_spaces: BTreeMap::new(),
            bodiless_family_space_error: None,
            invisible_type_instances: BTreeMap::new(),
            invisible_type_error: None,
            host_panel_instances: BTreeMap::new(),
            host_panel_error: None,
            mullion_host_error: None,
            left_out: BTreeMap::new(),
            reinforcement_off: false,
            value_sources: None,
        })
    }

    /// The streams not read whole since this handle was opened, because of a
    /// resource limit or because the file cuts them short, in the order they
    /// were met (#1075). Empty when
    /// nothing was cut; when not, the readers went on without them, so
    /// anything produced from this handle is missing what they hold.
    pub fn unread_streams(&self) -> &[UnreadStream] {
        &self.unread_streams
    }

    /// The readers that stopped at a work budget since this handle was
    /// opened, with how often (#1833): what was past each budget is missing
    /// from anything produced from this handle, as an unread stream's
    /// content is.
    pub(crate) fn budget_stops(&self) -> &crate::budget::Stops {
        &self.budget_stops
    }

    /// Keep the stops collected under work done for this handle
    /// ([`crate::budget::Notes`]).
    pub(crate) fn keep_budget_stops(&mut self, stops: crate::budget::Stops) {
        for (what, times) in stops {
            *self.budget_stops.entry(what).or_insert(0) += times;
        }
    }

    /// The doors and windows this handle's export wrote as doors and
    /// windows though their type's record was not read (#1247), by
    /// ElementId: whether each draws geometry, or is its opening alone in
    /// Revit's export as a cased opening is, is not known.
    pub(crate) fn unread_type_doors_windows(&self) -> &BTreeSet<u32> {
        &self.unread_type_doors_windows
    }

    pub(crate) fn note_unread_type_doors_windows(&mut self, ids: impl IntoIterator<Item = u32>) {
        self.unread_type_doors_windows.extend(ids);
    }

    /// The type text parameters left out for want of agreeing copies (RE-354).
    pub(crate) fn disagreeing_type_texts(&self) -> &BTreeSet<(u32, &'static str)> {
        &self.disagreeing_type_texts
    }

    pub(crate) fn note_disagreeing_type_texts(
        &mut self,
        keys: impl IntoIterator<Item = (u32, &'static str)>,
    ) {
        self.disagreeing_type_texts.extend(keys);
    }

    /// What became of each frame at the markers of this Revit 2008 to 2023
    /// file in the recovery of its element records (#1389); `None` where that
    /// recovery has not run, or the file takes another layout.
    pub(crate) fn element_record_stages(
        &self,
    ) -> Option<&crate::partition_element_records_2023::RecordStages> {
        self.element_record_stages.as_ref()
    }

    pub(crate) fn note_element_record_stages(
        &mut self,
        stages: crate::partition_element_records_2023::RecordStages,
    ) {
        self.element_record_stages = Some(stages);
    }

    /// Note that the walk dropped the element the record recovery handed under
    /// `id`, because an element with that ElementId was already in it (#1389).
    pub(crate) fn note_id_already_held(&mut self, id: u32) {
        if let Some(stages) = self.element_record_stages.as_mut() {
            stages.note_held(id);
        }
    }

    /// Start or stop listing, as the recovery of a Revit 2008 to 2023 file's
    /// element records goes, each frame that stops (#1389), which the log of
    /// decisions holds. The counts need no list and are kept either way.
    /// Starting drops the memoised production walk, since a walk made without
    /// the list has none to give.
    pub(crate) fn record_frame_decisions(&mut self, on: bool) {
        if on && !self.frame_decisions {
            self.walk = None;
        }
        self.frame_decisions = on;
    }

    /// Whether the recovery lists the frames that stop
    /// ([`Self::record_frame_decisions`]).
    pub(crate) fn recording_frame_decisions(&self) -> bool {
        self.frame_decisions
    }

    /// The family instances written as spaces that this handle's export left
    /// out because their family draws no model form (RE-312), by class, each
    /// with the frame it was read from (#1326).
    pub(crate) fn bodiless_family_spaces(
        &self,
    ) -> &BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>> {
        &self.bodiless_family_spaces
    }

    pub(crate) fn note_bodiless_family_spaces(
        &mut self,
        classes: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    ) {
        self.bodiless_family_spaces = classes;
    }

    /// The family instances left out because their type draws nothing visible
    /// (RE-363), by class.
    pub(crate) fn invisible_type_instances(
        &self,
    ) -> &BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>> {
        &self.invisible_type_instances
    }

    pub(crate) fn note_invisible_type_instances(
        &mut self,
        classes: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    ) {
        self.invisible_type_instances = classes;
    }

    pub(crate) fn invisible_type_error(&self) -> Option<&(usize, String)> {
        self.invisible_type_error.as_ref()
    }

    pub(crate) fn note_invisible_type_error(&mut self, checked: usize, error: String) {
        self.invisible_type_error = Some((checked, error));
    }

    pub(crate) fn host_panel_instances(
        &self,
    ) -> &BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>> {
        &self.host_panel_instances
    }

    pub(crate) fn note_host_panel_instances(
        &mut self,
        classes: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    ) {
        self.host_panel_instances = classes;
    }

    pub(crate) fn host_panel_error(&self) -> Option<&(usize, String)> {
        self.host_panel_error.as_ref()
    }

    pub(crate) fn note_host_panel_error(&mut self, checked: usize, error: String) {
        self.host_panel_error = Some((checked, error));
    }

    pub(crate) fn mullion_host_error(&self) -> Option<&(usize, String)> {
        self.mullion_host_error.as_ref()
    }

    pub(crate) fn note_mullion_host_error(&mut self, checked: usize, error: String) {
        self.mullion_host_error = Some((checked, error));
    }

    /// The elements a rule of the recovery left out, by reason.
    pub(crate) fn left_out(
        &self,
    ) -> &BTreeMap<&'static str, Vec<crate::partition_element_records::LeftOutElement>> {
        &self.left_out
    }

    pub(crate) fn note_left_out(
        &mut self,
        reason: &'static str,
        elements: impl IntoIterator<Item = crate::partition_element_records::LeftOutElement>,
    ) {
        self.left_out.entry(reason).or_default().extend(elements);
    }

    /// Leave the reinforcing bars out of the recovery, or have them again (`rvt-ifc
    /// --no-reinforcement`, #1829). A change drops the memoised production walk, which holds
    /// what the other setting wrote.
    pub(crate) fn set_reinforcement_off(&mut self, off: bool) {
        if std::mem::replace(&mut self.reinforcement_off, off) != off {
            self.walk = None;
        }
    }

    pub(crate) fn reinforcement_off(&self) -> bool {
        self.reinforcement_off
    }

    /// Forget what an earlier production walk noted for its diagnostics: the
    /// Areas left unwritten, the family spaces left out for want of a body,
    /// the error that stopped that check, and the doors and windows written
    /// though their type was not read. The partition recovery notes them, and
    /// only when it finds some, so each walk starts from none: the notes
    /// follow the memoised walk that produced them.
    pub(crate) fn reset_export_notes(&mut self) {
        self.element_record_stages = None;
        self.unwritten_areas.clear();
        self.dropped_chain_entries = 0;
        self.bodiless_family_spaces.clear();
        self.bodiless_family_space_error = None;
        self.invisible_type_instances.clear();
        self.invisible_type_error = None;
        self.host_panel_instances.clear();
        self.host_panel_error = None;
        self.mullion_host_error = None;
        self.left_out.clear();
        self.unread_type_doors_windows.clear();
        self.disagreeing_type_texts.clear();
        if let Some(noted) = self.value_sources.as_mut() {
            noted.clear();
        }
    }

    /// Whether the readers note the copy they took each value from
    /// ([`Self::record_value_sources`]).
    pub(crate) fn recording_value_sources(&self) -> bool {
        self.value_sources.is_some()
    }

    /// Start or stop noting the copy each reader takes a value from (#1360),
    /// which the provenance table lists. Starting drops the memoised
    /// production walk, since a walk made while the readers noted nothing has
    /// no notes to give; stopping drops the notes. A reader that is not asked
    /// notes nothing, so the default export does no extra work.
    pub(crate) fn record_value_sources(&mut self, on: bool) {
        if on == self.value_sources.is_some() {
            return;
        }
        if on {
            self.value_sources = Some(BTreeMap::new());
            self.walk = None;
        } else {
            self.value_sources = None;
        }
    }

    /// Note that a reader took a value of the element `element_id` from
    /// `source`, in place of an earlier note of the same reader's. Does
    /// nothing unless [`Self::record_value_sources`] is on.
    pub(crate) fn note_value_source(
        &mut self,
        element_id: u32,
        source: crate::ifc::element_provenance::ValueSource,
    ) {
        let Some(noted) = self.value_sources.as_mut() else {
            return;
        };
        let sources = noted.entry(element_id).or_default();
        match sources.iter_mut().find(|held| held.reader == source.reader) {
            Some(held) => *held = source,
            None => sources.push(source),
        }
    }

    /// Note for `owner`, under `as_reader`, the value source that `from` has
    /// under `reader`, where the record was read once for `from` and `owner`
    /// uses it: a type's parameters, read for the instances of the type
    /// (#1368). The record is `from`'s, so it is listed in `parts` with
    /// `from`'s id. One that `owner` takes a second value from its own record
    /// under keeps its place. Does nothing unless
    /// [`Self::record_value_sources`] is on and `from` has one.
    pub(crate) fn attribute_value_source(
        &mut self,
        from: u32,
        reader: &str,
        owner: u32,
        as_reader: &str,
    ) {
        let source = self
            .value_sources
            .as_ref()
            .and_then(|noted| noted.get(&from))
            .and_then(|sources| sources.iter().find(|held| held.reader == reader))
            .cloned();
        if let Some(mut source) = source {
            source.reader = as_reader.to_string();
            if from == owner {
                self.note_value_source(owner, source);
                return;
            }
            // The record is the other element's: name it in `parts`.
            if let (true, Some(stream), Some(offset)) = (
                source.parts.is_empty(),
                source.stream.take(),
                source.offset.take(),
            ) {
                source
                    .parts
                    .push(crate::ifc::element_provenance::SourcePart {
                        element_id: from,
                        stream,
                        offset,
                    });
            }
            self.note_value_source(owner, source);
        }
    }

    /// Note for `owner`, under `as_reader`, one source made of the records
    /// that the value sources of `from` under `reader` name, where several
    /// records give the value (the run types of a stair's runs, #1368). It
    /// lists one part for each of `from`; if any of them has no note, nothing
    /// is noted, since a list that left a record out would not be the records
    /// the value was read from. `rule` is how each record's copy was chosen.
    /// Does nothing unless [`Self::record_value_sources`] is on.
    pub(crate) fn attribute_value_sources(
        &mut self,
        from: impl IntoIterator<Item = u32>,
        reader: &str,
        owner: u32,
        as_reader: &str,
        rule: crate::ifc::element_provenance::CopyRule,
    ) {
        let Some(noted) = self.value_sources.as_ref() else {
            return;
        };
        let parts: Option<Vec<crate::ifc::element_provenance::SourcePart>> = from
            .into_iter()
            .map(|id| {
                let source = noted.get(&id)?.iter().find(|held| held.reader == reader)?;
                Some(crate::ifc::element_provenance::SourcePart {
                    element_id: id,
                    stream: source.stream.clone()?,
                    offset: source.offset?,
                })
            })
            .collect();
        let Some(parts) = parts.filter(|parts| !parts.is_empty()) else {
            return;
        };
        let copies = parts.len();
        self.note_value_source(
            owner,
            crate::ifc::element_provenance::ValueSource::from_parts(as_reader, rule, copies, parts),
        );
    }

    /// Take back the note of `reader` for `element_id`, where the value was
    /// not used after all (a record selected, then found not to give the
    /// value). Does nothing unless [`Self::record_value_sources`] is on.
    pub(crate) fn forget_value_source(&mut self, element_id: u32, reader: &str) {
        if let Some(sources) = self
            .value_sources
            .as_mut()
            .and_then(|noted| noted.get_mut(&element_id))
        {
            sources.retain(|held| held.reader != reader);
        }
    }

    /// The notes of [`Self::note_value_source`], by ElementId; `None` unless
    /// [`Self::record_value_sources`] is on.
    pub(crate) fn value_sources(
        &self,
    ) -> Option<&crate::ifc::element_provenance::ValueSourceNotes> {
        self.value_sources.as_ref()
    }

    /// How many family instances written as spaces were not checked for a 3D
    /// body, and why (RE-312).
    pub(crate) fn bodiless_family_space_error(&self) -> Option<&(usize, String)> {
        self.bodiless_family_space_error.as_ref()
    }

    pub(crate) fn note_bodiless_family_space_error(&mut self, checked: usize, error: String) {
        self.bodiless_family_space_error = Some((checked, error));
    }

    fn note_unread(&mut self, unread: UnreadStream) {
        if !self
            .unread_streams
            .iter()
            .any(|known| known.name == unread.name && known.kind == unread.kind)
        {
            self.unread_streams.push(unread);
        }
    }

    /// Record `err` against stream `name` when it is an inflate stopped by a
    /// limit, for readers that inflate a stream themselves.
    pub(crate) fn note_inflate_error(&mut self, name: &str, stored_bytes: usize, err: &Error) {
        if matches!(err, Error::DecompressLimitExceeded(_)) {
            self.note_unread(UnreadStream {
                name: name.to_string(),
                stored_bytes: stored_bytes as u64,
                kind: UnreadKind::MemberTooLarge,
                limit: self.limits.inflate_limits.max_output_bytes as u64,
            });
        }
    }

    /// Resource limits this file was opened under. Use to match
    /// the limits when calling bounded-inflate on extracted stream
    /// bytes.
    pub fn limits(&self) -> OpenLimits {
        self.limits
    }

    /// Drop every inflated partition the handle holds. A later
    /// [`Self::inflated_partition`] inflates its stream again; a reader that
    /// holds the `Arc` it was given keeps it. The saved-graphics pass calls this
    /// once the readers that share the copies are done, so that its own walks
    /// do not hold them at the peak (#1694), and `rvt-dump` after each stream
    /// it writes (#1885).
    pub fn release_inflated_partitions(&mut self) {
        self.inflated.clear();
        self.inflated_bytes = 0;
    }

    /// Count `bytes` a native record walk has held with an inflated copy
    /// ([`compression::InflatedStream::hold_prepared`]) in the memo's budget.
    pub(crate) fn count_held_partition_bytes(&mut self, bytes: usize) {
        self.inflated_bytes = self.inflated_bytes.saturating_add(bytes as u64);
    }

    /// Read and inflate every gzip member of `name`, memoised.
    ///
    /// Repeat calls return the same shared buffer instead of reading
    /// the CFB stream and inflating it again. Use this for any
    /// multi-member stream a pipeline touches more than once —
    /// `Partitions/*` above all, where a geometry export otherwise
    /// inflates the same ~180 MiB a dozen times over.
    pub fn inflated_partition(&mut self, name: &str) -> Result<Arc<compression::InflatedStream>> {
        if let Some(cached) = self.inflated.get(name) {
            return Ok(Arc::clone(cached));
        }
        let raw = self.read_stream(name)?;
        let stored_len = raw.len();
        let limits = self.limits.inflate_limits;
        // The stored bytes are stripped where they are and dropped once the
        // members are inflated, so the stream is held once beside its
        // inflated form, not twice (#1075).
        let (inflated, shortfall) = {
            let prepared = compression::prepare_stream_owned(name, raw);
            compression::InflatedStream::from_prepared_with_limits(&prepared, stored_len, limits)
        };
        if shortfall.members_over_limit > 0 {
            self.note_unread(UnreadStream {
                name: name.to_string(),
                stored_bytes: stored_len as u64,
                kind: UnreadKind::MemberTooLarge,
                limit: limits.max_output_bytes as u64,
            });
        }
        if shortfall.stopped_at_total {
            self.note_unread(UnreadStream {
                name: name.to_string(),
                stored_bytes: stored_len as u64,
                kind: UnreadKind::InflatedTotalTooLarge,
                limit: limits.max_stream_total_bytes_for(stored_len) as u64,
            });
        }
        let inflated = Arc::new(inflated);
        let added = inflated.bytes().len() as u64;
        if self.inflated_bytes.saturating_add(added) > INFLATED_MEMO_BUDGET_BYTES {
            self.inflated.clear();
            self.inflated_bytes = 0;
        }
        self.inflated_bytes = self.inflated_bytes.saturating_add(added);
        self.inflated
            .insert(name.to_string(), Arc::clone(&inflated));
        if name.starts_with("Partitions/") {
            self.partitions_inflated.insert(name.to_string());
        }
        if let Some((control, total)) = &self.partition_progress {
            let done = self.partitions_inflated.len() as u64;
            if done >= *total && self.recovery_section > 0 {
                // The last stream, inflated by the recovery: its section takes
                // over at once, so the card goes from the streams straight to
                // the recovery's count (#1195).
                control.report(
                    crate::control::Stage::PartitionRecovery,
                    (self.recovery_section - 1).min(self.recovery_sections),
                    Some(self.recovery_sections),
                );
            } else {
                control.report(
                    crate::control::Stage::PartitionScan,
                    done.min(*total),
                    Some(*total),
                );
            }
        }
        Ok(inflated)
    }

    /// From now until [`Self::stop_reporting_partition_inflates`], reports to
    /// `control` each time a `Partitions/*` stream is inflated for the first
    /// time, as [`crate::control::Stage::PartitionScan`] with the number
    /// inflated so far out of the number of partition streams. Whichever pass
    /// reads the partitions first inflates them all, in turn, and on a project
    /// that is most of an open's time, in passes that have no control of their
    /// own.
    pub(crate) fn report_partition_inflates_to(&mut self, control: &crate::control::WalkerControl) {
        let total = self.partition_stream_names().len() as u64;
        self.partition_progress = Some((std::panic::AssertUnwindSafe(control.clone()), total));
    }

    pub(crate) fn stop_reporting_partition_inflates(&mut self) {
        self.partition_progress = None;
    }

    /// Reports the partition recovery's section `done` of `total`, as
    /// [`crate::control::Stage::PartitionRecovery`], to the control
    /// [`Self::report_partition_inflates_to`] set, if one is set (#1195). The
    /// recovery has no control of its own. Nothing is reported until every
    /// `Partitions/*` stream is inflated: the first sections inflate them, and
    /// the inflates report themselves, so the two stages do not interleave.
    ///
    /// The last stream's own report, when the recovery inflates it, is this
    /// stage at the section in progress rather than the stream count at its
    /// end, so the card does not say for an instant what comes after the
    /// streams. The section `total` of `total` ends the recovery.
    pub(crate) fn report_recovery_section(&mut self, done: u64, total: u64) {
        self.recovery_sections = total;
        self.recovery_section = if done < total { done + 1 } else { 0 };
        if let Some((control, streams)) = &self.partition_progress {
            if self.partitions_inflated.len() as u64 >= *streams {
                control.report(
                    crate::control::Stage::PartitionRecovery,
                    done.min(total),
                    Some(total),
                );
            }
        }
    }

    /// The data objects (RE-153) of partition stream `name`, each at its
    /// offset in the stream's inflated bytes ([`Self::inflated_partition`]),
    /// memoised.
    // Tracker: B80.
    #[cfg(feature = "unstable-research")]
    pub fn partition_data_objects(&mut self, name: &str) -> Result<PartitionDataObjects> {
        self.memoised_partition_data_objects(name)
    }

    /// `partition_data_objects` for the crate's own readers, with or without
    /// `unstable-research`.
    pub(crate) fn memoised_partition_data_objects(
        &mut self,
        name: &str,
    ) -> Result<PartitionDataObjects> {
        if let Some(cached) = self.data_objects.get(name) {
            return Ok(Arc::clone(cached));
        }
        let inflated = self.inflated_partition(name)?;
        let objects = Arc::new(crate::partition_room_parameters::data_objects(
            inflated.bytes(),
        ));
        self.data_objects
            .insert(name.to_string(), Arc::clone(&objects));
        Ok(objects)
    }

    /// Stored stream `name` as the inflate and the native readers take it,
    /// without the blocks between its data where it is stored in pages
    /// ([`compression::prepare_stream_for_inflate`]): one buffer, cut in place,
    /// not the stored bytes and a second copy of them (#1075).
    pub(crate) fn read_prepared_stream(&mut self, name: &str) -> Result<Vec<u8>> {
        Ok(compression::prepare_stream_owned(
            name,
            self.read_stream(name)?,
        ))
    }

    /// Every offset of `header` in partition `name`'s inflated bytes, in
    /// order, memoised.
    pub(crate) fn header_hits(&mut self, name: &str, header: &[u8]) -> Result<Arc<Vec<usize>>> {
        let key = (name.to_string(), header.to_vec());
        if let Some(cached) = self.header_hits.get(&key) {
            return Ok(Arc::clone(cached));
        }
        let inflated = self.inflated_partition(name)?;
        let hits = Arc::new(crate::cores::places(inflated.bytes(), header));
        let added = hits.len().saturating_mul(size_of::<usize>());
        if self.header_hits_bytes.saturating_add(added) > HEADER_HITS_BUDGET_BYTES {
            self.header_hits.clear();
            self.header_hits_bytes = 0;
        }
        self.header_hits_bytes = self.header_hits_bytes.saturating_add(added);
        self.header_hits.insert(key, Arc::clone(&hits));
        Ok(hits)
    }

    /// What every native extraction reads before the partitions
    /// (`crate::native_document::Preamble`), memoised.
    ///
    /// With `deferred` unset, as every reader of the export path calls it, a
    /// history that holds deferred `Episode` pointers is refused, whether or
    /// not the research route (`deferred` set) has read this file's preamble
    /// before (RE-342).
    // Tracker: B82.
    pub(crate) fn native_preamble(
        &mut self,
        deferred: bool,
    ) -> anyhow::Result<Arc<crate::native_document::Preamble>> {
        if let Some(cached) = &self.native_preamble {
            if !deferred && self.native_preamble_deferred != 0 {
                anyhow::bail!("{}", crate::native_index::INLINE_EPISODES_REFUSED);
            }
            return Ok(Arc::clone(cached));
        }
        let (preamble, pointers) = crate::native_document::read_preamble(self, deferred)?;
        let preamble = Arc::new(preamble);
        self.native_preamble = Some(Arc::clone(&preamble));
        self.native_preamble_deferred = pointers;
        Ok(preamble)
    }

    /// The parameter-definition pass read under `key`, if one has been.
    pub(crate) fn native_definitions(
        &self,
        key: &crate::native_document::DefinitionKey,
    ) -> Option<Arc<crate::native_document::DefinitionPass>> {
        self.native_definitions
            .as_ref()
            .filter(|(held, _)| held == key)
            .map(|(_, pass)| Arc::clone(pass))
    }

    /// Drop the kept parameter-definition pass, whose registry an MEP model
    /// makes tens of MiB: the export does once it has made its last
    /// extraction, so a file read once keeps nothing.
    #[track_caller]
    pub(crate) fn forget_native_definitions(&mut self) {
        if self.native_definitions.take().is_some() {
            crate::native_document::note_event(
                "definitions dropped",
                std::panic::Location::caller(),
            );
        }
    }

    /// Whether a parameter-definition pass is held, under any key.
    pub(crate) fn holds_native_definitions(&self) -> bool {
        self.native_definitions.is_some()
    }

    /// Keep a parameter-definition pass for later extractions under `key`.
    pub(crate) fn remember_native_definitions(
        &mut self,
        key: crate::native_document::DefinitionKey,
        pass: Arc<crate::native_document::DefinitionPass>,
    ) {
        self.native_definitions = Some((key, pass));
    }

    /// What the project's information says, where a parameter-definition pass has read it.
    pub(crate) fn held_project_information(
        &self,
    ) -> Option<&crate::native_project_information::ProjectInformation> {
        self.project_information.as_ref()
    }

    /// Keep what a parameter-definition pass read of the project's information.
    pub(crate) fn remember_project_information(
        &mut self,
        read: &crate::native_project_information::ProjectInformation,
    ) {
        self.project_information = Some(read.clone());
    }

    /// Where every native element record is
    /// (`crate::native_document::RecordIndex`), once a native pass has
    /// recorded it (#1032).
    pub(crate) fn native_record_index(&self) -> Option<Arc<crate::native_document::RecordIndex>> {
        self.native_record_index_of(102)
    }

    /// Where every native record of `channel` is, once a native pass that
    /// read that channel alone has recorded it (#1032, #1694).
    pub(crate) fn native_record_index_of(
        &self,
        channel: u64,
    ) -> Option<Arc<crate::native_document::RecordIndex>> {
        self.native_record_indexes.get(&channel).cloned()
    }

    /// Keep the end faces each curtain mullion's solid keeps (RE-268, RE-404).
    pub(crate) fn remember_mullion_kept_ends(
        &mut self,
        kept: BTreeMap<u32, crate::partition_schema_mvp::KeptEnds>,
    ) {
        self.mullion_kept_ends = Some(Arc::new(kept));
    }

    /// The kept end faces of each curtain mullion
    /// ([`Self::remember_mullion_kept_ends`]), or none where the partition's
    /// mullions were not read.
    pub(crate) fn mullion_kept_ends(
        &self,
    ) -> Option<Arc<BTreeMap<u32, crate::partition_schema_mvp::KeptEnds>>> {
        self.mullion_kept_ends.clone()
    }

    /// Keep the axis each curtain mullion runs along (RE-226, RE-418).
    pub(crate) fn remember_mullion_axes(&mut self, axes: BTreeMap<u32, [f64; 3]>) {
        self.mullion_axes = Some(Arc::new(axes));
    }

    /// The axis each curtain mullion runs along ([`Self::remember_mullion_axes`]),
    /// or none where the partition's mullions were not read.
    pub(crate) fn mullion_axes(&self) -> Option<Arc<BTreeMap<u32, [f64; 3]>>> {
        self.mullion_axes.clone()
    }

    /// Keep the columns each wall gives way to, by ElementId (RE-522).
    pub(crate) fn remember_wall_columns(&mut self, columns: BTreeMap<u32, Vec<u32>>) {
        self.wall_columns = Some(Arc::new(columns));
    }

    /// The columns each wall gives way to ([`Self::remember_wall_columns`]), or
    /// none where the partition's columns were not read.
    pub(crate) fn wall_columns(&self) -> Option<Arc<BTreeMap<u32, Vec<u32>>>> {
        self.wall_columns.clone()
    }

    /// Keep the solid each door's or window's family cuts, by ElementId (RE-558).
    pub(crate) fn remember_opening_solids(
        &mut self,
        solids: BTreeMap<u32, crate::native_symbol_cuts::CutSolid>,
    ) {
        self.opening_solids = Some(Arc::new(solids));
    }

    /// The solid each door's or window's family cuts out of its wall
    /// ([`Self::remember_opening_solids`]), or none where they were not read.
    pub(crate) fn opening_solids(
        &self,
    ) -> Option<Arc<BTreeMap<u32, crate::native_symbol_cuts::CutSolid>>> {
        self.opening_solids.clone()
    }

    /// Keep the bars of each set, by its ElementId, for the step that draws them (RE-543).
    pub(crate) fn keep_bar_sets(&mut self, sets: BTreeMap<u64, crate::native_rebar::BarSet>) {
        self.bar_sets = Some(sets);
    }

    /// The bars [`Self::keep_bar_sets`] kept, once: a second export of this handle reads them
    /// again.
    pub(crate) fn take_bar_sets(&mut self) -> Option<BTreeMap<u64, crate::native_rebar::BarSet>> {
        self.bar_sets.take()
    }

    /// Keep how many layers the type of each wall has, by the wall's ElementId (RE-520).
    pub(crate) fn remember_wall_layer_counts(&mut self, counts: BTreeMap<u32, usize>) {
        self.wall_layer_counts = Some(Arc::new(counts));
    }

    /// How many layers the type of each wall has ([`Self::remember_wall_layer_counts`]),
    /// or none where the partition's wall types were not read.
    pub(crate) fn wall_layer_counts(&self) -> Option<Arc<BTreeMap<u32, usize>>> {
        self.wall_layer_counts.clone()
    }

    /// Keep the model groups that a pass over the records has read (RE-599), and give them back.
    pub(crate) fn remember_model_groups(
        &mut self,
        groups: BTreeMap<u64, crate::native_model_groups::ModelGroup>,
    ) -> Arc<BTreeMap<u64, crate::native_model_groups::ModelGroup>> {
        Arc::clone(self.model_groups.insert(Arc::new(groups)))
    }

    /// The model groups, where a pass has read them ([`Self::remember_model_groups`]).
    pub(crate) fn model_groups(
        &self,
    ) -> Option<Arc<BTreeMap<u64, crate::native_model_groups::ModelGroup>>> {
        self.model_groups.clone()
    }

    /// Keep the stairs that repeat, which a pass over the records has read (RE-642).
    pub(crate) fn remember_repeated_stairs(
        &mut self,
        stairs: Vec<crate::native_multistory_stairs::RepeatedStair>,
    ) {
        self.repeated_stairs = Some(stairs);
    }

    /// The stairs that repeat, where a pass has read them ([`Self::remember_repeated_stairs`]).
    pub(crate) fn repeated_stairs(
        &self,
    ) -> Option<&[crate::native_multistory_stairs::RepeatedStair]> {
        self.repeated_stairs.as_deref()
    }

    /// Keep the walls that hold curtain walls alone and lack the opening of one of
    /// them (RE-554), and those that only doors and windows of other walls cut
    /// (RE-572), by ElementId.
    pub(crate) fn remember_walls_with_cuts_left_out(&mut self, walls: BTreeSet<u32>) {
        self.walls_with_cuts_left_out = Some(Arc::new(walls));
    }

    /// The walls whose saved mesh has a cut that no opening is written for
    /// ([`Self::remember_walls_with_cuts_left_out`]).
    pub(crate) fn walls_with_cuts_left_out(&self) -> Option<Arc<BTreeSet<u32>>> {
        self.walls_with_cuts_left_out.clone()
    }

    /// Keep the rooms and MEP spaces that their outline drawn to their full height
    /// is not, by ElementId (RE-529): the floor or ceiling steps or slopes, or the
    /// outline is approximate.
    pub(crate) fn remember_uneven_rooms(&mut self, rooms: BTreeSet<u32>) {
        self.uneven_rooms = Some(Arc::new(rooms));
    }

    /// The rooms [`Self::remember_uneven_rooms`] kept, or none where no room's
    /// solid was read.
    pub(crate) fn uneven_rooms(&self) -> Option<Arc<BTreeSet<u32>>> {
        self.uneven_rooms.clone()
    }

    /// Keep the record index of `channel` a native pass recorded (#1032).
    pub(crate) fn remember_native_record_index(
        &mut self,
        channel: u64,
        index: crate::native_document::RecordIndex,
    ) {
        self.native_record_indexes.insert(channel, Arc::new(index));
    }

    /// ElementIds `research::partition_element_records::assign_second_prologue_ids`
    /// reads for second-prologue frames from their enclosing partition
    /// records, by stream and frame offset, memoised (RE-35).
    #[cfg(feature = "unstable-research")]
    pub fn second_prologue_ids(
        &mut self,
    ) -> Arc<crate::partition_element_records::SecondPrologueIds> {
        self.memoised_second_prologue_ids()
    }

    /// `second_prologue_ids` for the crate's own readers, with or without
    /// `unstable-research`.
    pub(crate) fn memoised_second_prologue_ids(
        &mut self,
    ) -> Arc<crate::partition_element_records::SecondPrologueIds> {
        if let Some(cached) = &self.second_prologue_ids {
            return Arc::clone(cached);
        }
        let computed =
            Arc::new(crate::partition_element_records::compute_second_prologue_ids(self));
        self.second_prologue_ids = Some(Arc::clone(&computed));
        computed
    }

    /// The memoised material names for `key` (RE-203).
    pub(crate) fn cached_material_names(
        &self,
        key: (u32, u64),
    ) -> Option<Arc<BTreeMap<u32, String>>> {
        self.material_names.get(&key).cloned()
    }

    /// Memoise the material names for `key` (RE-203).
    pub(crate) fn cache_material_names(
        &mut self,
        key: (u32, u64),
        names: Arc<BTreeMap<u32, String>>,
    ) {
        self.material_names.insert(key, names);
    }

    /// The memoised material records (RE-547).
    pub(crate) fn cached_material_records(
        &self,
    ) -> Option<Arc<BTreeMap<u32, crate::partition_materials::MaterialRecord>>> {
        self.material_records.clone()
    }

    /// Memoise the material records (RE-547).
    pub(crate) fn cache_material_records(
        &mut self,
        records: Arc<BTreeMap<u32, crate::partition_materials::MaterialRecord>>,
    ) {
        self.material_records = Some(records);
    }

    /// The memoised material appearances for `key`.
    pub(crate) fn cached_material_appearances(
        &self,
        key: (u32, u64),
    ) -> Option<Arc<BTreeMap<u32, crate::partition_materials::MaterialAppearance>>> {
        self.material_appearances.get(&key).cloned()
    }

    /// Memoise the material appearances for `key`.
    pub(crate) fn cache_material_appearances(
        &mut self,
        key: (u32, u64),
        appearances: Arc<BTreeMap<u32, crate::partition_materials::MaterialAppearance>>,
    ) {
        self.material_appearances.insert(key, appearances);
    }

    /// The memoised type-definition records for `(revit_version, category, declared_hash)`.
    pub(crate) fn cached_type_records(
        &self,
        key: (u32, i64, u64),
    ) -> Option<Arc<Vec<crate::partition_type_records::PartitionTypeRecord>>> {
        self.type_records.get(&key).cloned()
    }

    /// Memoise the type-definition records for `(revit_version, category, declared_hash)`.
    pub(crate) fn cache_type_records(
        &mut self,
        key: (u32, i64, u64),
        records: Arc<Vec<crate::partition_type_records::PartitionTypeRecord>>,
    ) {
        self.type_records.insert(key, records);
    }

    /// The memoised `Global/ElemTable` records, if already parsed.
    pub(crate) fn cached_elem_table_records(
        &self,
    ) -> Option<Arc<Vec<crate::elem_table::ElemRecord>>> {
        self.elem_table_records.clone()
    }

    /// Memoise the parsed `Global/ElemTable` records.
    pub(crate) fn cache_elem_table_records(
        &mut self,
        records: Arc<Vec<crate::elem_table::ElemRecord>>,
    ) {
        self.elem_table_records = Some(records);
    }

    /// The memoised declared ElementId set from `Global/ElemTable`.
    pub(crate) fn cached_elem_table_declared_ids(&self) -> Option<Arc<BTreeSet<u32>>> {
        self.elem_table_declared_ids.clone()
    }

    /// Memoise the declared ElementId set from `Global/ElemTable`.
    pub(crate) fn cache_elem_table_declared_ids(&mut self, ids: Arc<BTreeSet<u32>>) {
        self.elem_table_declared_ids = Some(ids);
    }

    /// The memoised materials each category's graphics styles name (RE-206).
    pub(crate) fn cached_category_style_materials(
        &self,
    ) -> Option<Arc<BTreeMap<i64, BTreeSet<u32>>>> {
        self.category_style_materials.clone()
    }

    /// Memoise the materials each category's graphics styles name (RE-206).
    pub(crate) fn cache_category_style_materials(
        &mut self,
        materials: Arc<BTreeMap<i64, BTreeSet<u32>>>,
    ) {
        self.category_style_materials = Some(materials);
    }

    /// Family and type names from the partition name entries, with each
    /// named type's family candidates, memoised (RE-38). Empty where the
    /// release is not proven or a stream does not parse.
    #[cfg(feature = "unstable-research")]
    pub fn element_names(&mut self) -> Arc<crate::partition_names::ElementNames> {
        self.memoised_element_names()
    }

    /// `element_names` for the crate's own readers, with or without
    /// `unstable-research`.
    pub(crate) fn memoised_element_names(&mut self) -> Arc<crate::partition_names::ElementNames> {
        if let Some(cached) = &self.element_names {
            return Arc::clone(cached);
        }
        let computed =
            Arc::new(crate::partition_names::compute_element_names(self).unwrap_or_default());
        self.element_names = Some(Arc::clone(&computed));
        computed
    }

    /// The curtain panel types that fill a grid cell with nothing
    /// ([`crate::native_instance_types::empty_panel_types`], RE-580), read on the
    /// first request and shared after. None where the native records can't be read.
    pub(crate) fn memoised_empty_panel_types(&mut self) -> Arc<BTreeSet<u32>> {
        if let Some(cached) = &self.empty_panel_types {
            return Arc::clone(cached);
        }
        let computed =
            Arc::new(crate::native_instance_types::empty_panel_types(self).unwrap_or_default());
        self.empty_panel_types = Some(Arc::clone(&computed));
        computed
    }

    /// The partition ArcWall scan of `revit_version` under `limits`, run on
    /// the first request and shared after (the scan reads only the file, the
    /// release and the limits).
    pub(crate) fn memoised_arc_wall_scan(
        &mut self,
        revit_version: u32,
        limits: crate::walker::WalkerLimits,
    ) -> Arc<crate::partition_arc_walls::PartitionArcWallScan> {
        if let Some((version, held, scan)) = &self.arc_wall_scan {
            if *version == revit_version && *held == limits {
                return Arc::clone(scan);
            }
        }
        let computed = Arc::new(crate::partition_arc_walls::compute_partition_arc_walls(
            self,
            revit_version,
            limits,
        ));
        self.arc_wall_scan = Some((revit_version, limits, Arc::clone(&computed)));
        computed
    }

    /// The elements a production walk with `min_score` and `limits` yielded
    /// on this file, when one ran.
    // Tracker: B71.
    pub(crate) fn cached_walk(
        &self,
        min_score: i64,
        limits: crate::walker::WalkerLimits,
    ) -> Option<Arc<Vec<crate::walker::DecodedElement>>> {
        self.walk
            .as_ref()
            .filter(|(score, held, _)| *score == min_score && *held == limits)
            .map(|(_, _, elements)| Arc::clone(elements))
    }

    /// The last production walk's element-record categories, without another
    /// scan. Absent or conflicting categories stay unknown (RE-443).
    pub(crate) fn walked_builtin_categories(&self) -> BTreeMap<u32, Option<i64>> {
        let mut categories = BTreeMap::new();
        if let Some((_, _, elements)) = &self.walk {
            for element in elements.iter() {
                let Some(id) = element.id else { continue };
                let category = element.fields.iter().find_map(|(name, value)| match value {
                    crate::walker::InstanceField::Integer { value, .. }
                        if name == "m_builtinCategory" =>
                    {
                        Some(*value)
                    }
                    _ => None,
                });
                categories
                    .entry(id)
                    .and_modify(|held| {
                        if *held != category {
                            *held = None;
                        }
                    })
                    .or_insert(category);
            }
        }
        categories
    }

    /// Keep a production walk's elements for later walks with the same
    /// `min_score` and `limits`.
    // Tracker: B71.
    pub(crate) fn store_walk(
        &mut self,
        min_score: i64,
        limits: crate::walker::WalkerLimits,
        elements: Arc<Vec<crate::walker::DecodedElement>>,
    ) {
        self.walk = Some((min_score, limits, elements));
    }

    /// Design option sets and their primary options, memoised (RE-40).
    /// Empty where the release is not proven or a stream does not parse.
    #[cfg(feature = "unstable-research")]
    pub fn design_options(&mut self) -> Arc<crate::partition_design_options::DesignOptions> {
        self.memoised_design_options()
    }

    /// `design_options` for the crate's own readers, with or without
    /// `unstable-research`.
    pub(crate) fn memoised_design_options(
        &mut self,
    ) -> Arc<crate::partition_design_options::DesignOptions> {
        if let Some(cached) = &self.design_options {
            return Arc::clone(cached);
        }
        let computed = Arc::new(
            crate::partition_design_options::compute_design_options(self).unwrap_or_default(),
        );
        self.design_options = Some(Arc::clone(&computed));
        computed
    }

    /// The project's phase order and the elements Revit's export leaves
    /// out by phase, memoised (#328, RE-184). Empty where the native record
    /// path does not read the release or the file lists no phases, and
    /// empty with its `read_error` set where it reads the release and the
    /// read failed.
    #[cfg(feature = "unstable-research")]
    pub fn phase_filter(&mut self) -> Arc<crate::native_phases::PhaseFilter> {
        self.memoised_phase_filter()
    }

    /// `phase_filter` for the crate's own readers, with or without
    /// `unstable-research`.
    pub(crate) fn memoised_phase_filter(&mut self) -> Arc<crate::native_phases::PhaseFilter> {
        if let Some(cached) = &self.phase_filter {
            return Arc::clone(cached);
        }
        let computed = Arc::new(
            crate::native_phases::compute_phase_filter(self).unwrap_or_else(|error| {
                crate::native_phases::PhaseFilter {
                    read_error: Some(format!("{error:#}")),
                    ..Default::default()
                }
            }),
        );
        self.phase_filter = Some(Arc::clone(&computed));
        computed
    }

    /// The project's phases in order, the last being the one an export shows
    /// unless [`Self::set_export_phase`] chooses another. Empty where the
    /// export applies no phase: a family, a release whose phases are not read
    /// (Revit 2014 and earlier), or a file whose phases could not be read.
    /// Reads nothing the export does not.
    pub fn project_phases(&mut self) -> Vec<ProjectPhase> {
        if let Ok(release) = self.layout_release() {
            if crate::partition_element_records_2023::is_32bit_release(release)
                && !crate::partition_element_records_2023::applies_phase_filter(release)
            {
                return Vec::new();
            }
        }
        let filter = self.memoised_phase_filter();
        if filter.read_error.is_some() {
            return Vec::new();
        }
        filter
            .order
            .iter()
            .map(|id| ProjectPhase {
                id: *id,
                name: filter.names.get(id).cloned(),
            })
            .collect()
    }

    /// The phase whose rooms an export with no phase named writes in place of
    /// the project's last phase's, which holds none (#1359, Griffin,
    /// 2026-11-05): the latest phase that holds a placed room, with at least
    /// one placed room in it. `None` where the last phase holds a placed room,
    /// where no phase does, where the release's records cannot be scanned for
    /// placement, where a phase is named
    /// ([`Self::set_export_phase`], the last included, is exact), and where
    /// the export applies no phase ([`Self::project_phases`] is empty). Every
    /// other element still follows the last phase.
    pub fn room_phase_fallback(&mut self) -> Option<ProjectPhase> {
        if let Ok(release) = self.layout_release() {
            if crate::partition_element_records_2023::is_32bit_release(release)
                && !crate::partition_element_records_2023::applies_phase_filter(release)
            {
                return None;
            }
        }
        let filter = self.memoised_phase_filter();
        if filter.read_error.is_some() {
            return None;
        }
        let id = filter.room_fallback_in_effect()?;
        Some(ProjectPhase {
            id,
            name: filter.names.get(&id).cloned(),
        })
    }

    /// Choose the phase the export shows, by the phase's name (exactly) or
    /// its ElementId, instead of the project's last (RE-326). Revit's IFC
    /// export shows one phase and leaves out an element that does not exist
    /// in it and a room whose own phase is not it; this changes both. It fails,
    /// naming the phases the file lists, when none matches, and for a file
    /// whose phases are not read or whose release applies no export phase.
    /// [`Self::export_phase`] then reports the ElementId of the phase chosen,
    /// which `phase` may have named by its name or by that id.
    ///
    /// It may be called at any time. Choosing a phase other than the one in
    /// effect drops the memoised production walk, the one read that holds
    /// what the phase leaves out, so the next export reads again at the new
    /// phase; choosing the one in effect keeps it. [`Self::clear_export_phase`]
    /// goes back to the default.
    ///
    /// A phase named is exact: naming the project's last phase writes no room
    /// where the default export falls back to an earlier phase's rooms
    /// ([`Self::room_phase_fallback`]), and so drops the walk made under the
    /// default.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] when the phase is not one of the file's, or
    /// the file's phases cannot be chosen from.
    pub fn set_export_phase(&mut self, phase: &str) -> Result<()> {
        if let Ok(release) = self.layout_release() {
            if crate::partition_element_records_2023::is_32bit_release(release)
                && !crate::partition_element_records_2023::applies_phase_filter(release)
            {
                return Err(Error::InvalidInput(format!(
                    "the export phase is applied to Revit 2015 and later, and this file is \
                     Revit {release}: it writes every element and room whatever its phase"
                )));
            }
        }
        let filter = self.memoised_phase_filter();
        if let Some(error) = &filter.read_error {
            return Err(Error::InvalidInput(format!(
                "the project's phases could not be read ({error}), so the export phase \
                 cannot be chosen"
            )));
        }
        if filter.order.is_empty() {
            return Err(Error::InvalidInput(
                "this file lists no project phases (a family, or a release whose phases are \
                 not read), so no export phase can be chosen"
                    .into(),
            ));
        }
        let Some(id) = filter.find_phase(phase) else {
            return Err(Error::InvalidInput(format!(
                "the file has no phase named or numbered {phase:?}; its phases are {}",
                filter.phases_listing()
            )));
        };
        // A named phase is exact: where the room fallback was in effect, the
        // walk made under it holds rooms this phase leaves out, even when it
        // is the last (#1359).
        let named = filter.with_export_phase(id);
        if filter.differs_in_effect_from(&named) {
            self.walk = None;
        }
        self.phase_filter = Some(Arc::new(named));
        self.chosen_export_phase = Some(id);
        Ok(())
    }

    /// Back to the default export phase, the project's last with the rooms'
    /// fallback ([`Self::room_phase_fallback`]), as it is before
    /// [`Self::set_export_phase`] chooses one: [`Self::export_phase`] is `None`
    /// again. As a choice of another phase does, going back from one drops the
    /// memoised production walk where the default writes anything else; on a
    /// handle that has chosen none this changes nothing.
    pub fn clear_export_phase(&mut self) {
        if self.chosen_export_phase.take().is_none() {
            return;
        }
        let filter = self.memoised_phase_filter();
        let default = filter.with_default_export_phase();
        if filter.differs_in_effect_from(&default) {
            self.walk = None;
        }
        self.phase_filter = Some(Arc::new(default));
    }

    /// The ElementId of the phase [`Self::set_export_phase`] chose, whether it
    /// was given by name or by that id; `None` while the last phase is in
    /// effect, as it is until a phase is chosen.
    pub fn export_phase(&self) -> Option<i64> {
        self.chosen_export_phase
    }

    /// Record the Areas of a Revit 2015 to 2023 file that were left unwritten,
    /// by reason (RE-324), each with the record it was read from (#1326).
    pub(crate) fn set_unwritten_areas(
        &mut self,
        by_reason: BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>>,
    ) {
        self.unwritten_areas = by_reason;
    }

    /// Record the number of declared chain records of a Revit 2024 or later
    /// file whose entry block did not read (RE-333).
    pub(crate) fn set_dropped_chain_entries(&mut self, dropped: usize) {
        self.dropped_chain_entries = dropped;
    }

    /// The declared chain records whose entry block did not read when the
    /// Areas were looked for; 0 until they are (RE-333).
    pub(crate) fn dropped_chain_entries(&self) -> usize {
        self.dropped_chain_entries
    }

    /// The Areas of a Revit 2015 to 2023 file left unwritten because their
    /// region and body are not proven, by the reason their body has none
    /// (RE-324). Empty until the Areas are read.
    pub(crate) fn unwritten_areas(
        &self,
    ) -> &BTreeMap<String, Vec<crate::partition_element_records::LeftOutElement>> {
        &self.unwritten_areas
    }

    /// The `Partitions/*` stream paths in the order Revit numbers them:
    /// by the number after `Partitions/` (`Partitions/9` before
    /// `Partitions/46`), then by name. A higher number is a later partition,
    /// so a reader that keeps the first or the last copy of a record gets the
    /// oldest or the newest.
    pub fn partition_stream_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .stream_names()
            .into_iter()
            .filter(|name| name.starts_with("Partitions/"))
            .collect();
        names.sort_by(|a, b| {
            let number = crate::partition_room_parameters::partition_number;
            (number(a), a).cmp(&(number(b), b))
        });
        names
    }

    /// The project's display unit for every spec, from its `UnitsElem`,
    /// memoised ([`crate::native_project_units::resolve`], RE-445).
    pub(crate) fn project_units(
        &mut self,
    ) -> Arc<Result<Option<crate::native_project_units::ProjectUnits>, String>> {
        if let Some(cached) = &self.project_units_memo {
            return Arc::clone(cached);
        }
        let units = Arc::new(crate::native_project_units::resolve(self));
        self.project_units_memo = Some(Arc::clone(&units));
        units
    }

    /// String records extracted from the `Partitions/NN` stream, memoised.
    ///
    /// See [`crate::object_graph::string_records_from_partitions`] for
    /// what the extraction does; this is the shared-result entry point
    /// that avoids re-running the UTF-16 decode over the whole
    /// partition for every consumer.
    pub fn partition_string_records(
        &mut self,
    ) -> Result<Arc<Vec<crate::object_graph::StringRecord>>> {
        if let Some(cached) = &self.partition_strings {
            return Ok(Arc::clone(cached));
        }
        let records = Arc::new(crate::object_graph::extract_partition_string_records(self)?);
        self.partition_strings = Some(Arc::clone(&records));
        Ok(records)
    }

    /// List all OLE stream paths (sorted). Paths are always returned
    /// with forward-slash separators regardless of host OS — on
    /// Windows, `Path::display()` emits backslashes, but CFB stream
    /// paths are logically `/`-separated.
    pub fn stream_names(&self) -> Vec<String> {
        let mut streams: Vec<_> = self
            .cfb
            .walk()
            .filter(|e| e.is_stream())
            .map(|e| {
                e.path()
                    .display()
                    .to_string()
                    .replace('\\', "/")
                    .trim_start_matches('/')
                    .to_string()
            })
            .collect();
        streams.sort();
        streams
    }

    /// Read a named stream's raw bytes, capped at the file's
    /// configured `max_stream_bytes`.
    ///
    /// For streams larger than the limit, returns an error rather
    /// than allocating a potentially multi-GB `Vec`. Use
    /// [`Self::read_stream_with_limit`] to override per-call.
    ///
    /// A stream refused for its size, or one the file cuts short, is recorded
    /// in [`Self::unread_streams`], since the readers that ask for it go on
    /// without it.
    pub fn read_stream(&mut self, name: &str) -> Result<Vec<u8>> {
        let read = self.read_stream_with_limit(name, self.limits.max_stream_bytes);
        let unread = match &read {
            Err(Error::TooLarge { size, limit, .. }) => Some((
                self.stream_size(name).unwrap_or(*size),
                UnreadKind::StreamTooLarge,
                *limit,
            )),
            Err(Error::StreamCutShort { stored, read, .. }) => {
                Some((*stored, UnreadKind::CutShort, *read))
            }
            _ => None,
        };
        if let Some((stored_bytes, kind, limit)) = unread {
            self.note_unread(UnreadStream {
                name: name.trim_start_matches('/').to_string(),
                stored_bytes,
                kind,
                limit,
            });
        }
        read
    }

    /// Read a named stream's raw bytes, capped at an explicit
    /// byte limit.
    ///
    /// `max_bytes` is the ceiling on output size. A stream whose
    /// declared size (or read position) exceeds this returns
    /// [`Error::TooLarge`], and one that ends before its declared size
    /// [`Error::StreamCutShort`]: a file that was not copied whole can still
    /// open, and half a stream must not pass for all of it.
    pub fn read_stream_with_limit(&mut self, name: &str, max_bytes: u64) -> Result<Vec<u8>> {
        let path = if name.starts_with('/') {
            name.to_string()
        } else {
            format!("/{name}")
        };
        let mut stream = self
            .cfb
            .open_stream(&path)
            .map_err(|_| Error::StreamNotFound(name.to_string()))?;
        // Stream size is known up-front from the CFB directory entry.
        // Reject before reading.
        let stream_size = stream.len();
        if stream_size > max_bytes {
            return Err(Error::TooLarge {
                what: format!("stream '{name}'"),
                size: stream_size,
                limit: max_bytes,
            });
        }
        let cap = (stream_size as usize).min(max_bytes as usize);
        let mut out = Vec::with_capacity(cap);
        // Read in bounded chunks so we can catch the case where a
        // stream's directory-entry size is a lie (malformed CFB).
        let mut buf = [0u8; 8192];
        loop {
            // An error part way is a chain that leads out of the file.
            let n = stream.read(&mut buf).unwrap_or(0);
            if n == 0 {
                break;
            }
            if (out.len() as u64) + (n as u64) > max_bytes {
                return Err(Error::TooLarge {
                    what: format!("stream '{name}'"),
                    size: out.len() as u64 + n as u64,
                    limit: max_bytes,
                });
            }
            out.extend_from_slice(&buf[..n]);
        }
        if (out.len() as u64) < stream_size {
            return Err(Error::StreamCutShort {
                name: name.trim_start_matches('/').to_string(),
                stored: stream_size,
                read: out.len() as u64,
            });
        }
        Ok(out)
    }

    /// Parse `BasicFileInfo`.
    pub fn basic_file_info(&mut self) -> Result<BasicFileInfo> {
        let bytes = self.read_stream(BASIC_FILE_INFO)?;
        BasicFileInfo::from_bytes(&bytes)
    }

    /// Parse `PartAtom` XML.
    pub fn part_atom(&mut self) -> Result<PartAtom> {
        let bytes = self.read_stream(PART_ATOM)?;
        PartAtom::from_bytes(&bytes)
    }

    /// Parse the project-level Atom entry from the `ProjectInformation`
    /// stream (see [`crate::project_information`]). `Ok(None)` when the file
    /// has no such stream — families never do.
    pub fn project_information(&mut self) -> Result<Option<PartAtom>> {
        if !self.stream_names().iter().any(|n| n == PROJECT_INFORMATION) {
            return Ok(None);
        }
        let bytes = self.read_stream(PROJECT_INFORMATION)?;
        crate::project_information::parse(&bytes, self.limits.inflate_limits.max_output_bytes)
            .map(Some)
    }

    /// The document's Atom entry, whichever stream carries it: `PartAtom`
    /// on families and templates, `ProjectInformation` on project files.
    /// `Ok(None)` when neither stream is present.
    pub fn document_atom(&mut self) -> Result<Option<PartAtom>> {
        if self.stream_names().iter().any(|n| n == PART_ATOM) {
            return self.part_atom().map(Some);
        }
        self.project_information()
    }

    /// Extract the PNG thumbnail from `RevitPreview4.0`.
    ///
    /// The raw stream has a ~300-byte Revit-specific header (magic
    /// `62 19 22 05` — the same header magic seen at the start of the
    /// `Contents` stream). The PNG payload begins at the first occurrence
    /// of the standard PNG magic bytes.
    ///
    /// When an `IEND` chunk is present, the returned buffer ends at the
    /// trailing CRC of that chunk — trailing junk after a well-formed PNG
    /// is trimmed. If no `IEND` is found, bytes from PNG magic through
    /// end-of-stream are returned (fail-open for truncated previews).
    pub fn preview_png(&mut self) -> Result<Vec<u8>> {
        let bytes = self.read_stream(REVIT_PREVIEW_4_0)?;
        extract_preview_png(&bytes)
    }

    /// Decompress `Formats/Latest` and extract the class/schema inventory.
    pub fn class_names(&mut self) -> Result<BTreeSet<String>> {
        let bytes = self.read_stream(FORMATS_LATEST)?;
        // Formats/Latest has GZIP magic at offset 0 (no custom header).
        // Wave 2 gate deliberately does **not** strip page trailers here —
        // naive strip regresses opportunistic `class_names` on redistributable
        // corpora (#151 judge: narrow). `inflate_stream_at` stays path-aware
        // for API uniformity but is a no-op strip for Formats.
        let decompressed = compression::inflate_stream_at(FORMATS_LATEST, &bytes, 0)?;
        class_index::extract_class_names(&decompressed)
    }

    /// Decompress `Formats/Latest` and parse it into a full schema table —
    /// classes + fields + C++ type signatures. This is the structured
    /// version of `class_names()`.
    pub fn schema(&mut self) -> Result<crate::formats::SchemaTable> {
        let bytes = self.read_stream(FORMATS_LATEST)?;
        let decompressed = compression::inflate_stream_at(FORMATS_LATEST, &bytes, 0)?;
        crate::formats::parse_schema(&decompressed)
    }

    /// [`Self::schema_classes`], memoised for the crate's own readers.
    pub(crate) fn memoised_schema_classes(&mut self) -> Result<Arc<crate::formats::SchemaClasses>> {
        if let Some(cached) = &self.schema_classes_memo {
            return Ok(Arc::clone(cached));
        }
        let classes = Arc::new(self.schema_classes()?);
        self.schema_classes_memo = Some(Arc::clone(&classes));
        Ok(classes)
    }

    /// The release whose layout the file's records take, which the
    /// partition readers are keyed on: the release of the file's schema
    /// (`research::partition_element_records::schema_release`) when it is
    /// older than the release that saved the file, otherwise the saving
    /// release (`BasicFileInfo`'s version), which metadata and reports
    /// keep (#421). Memoised.
    pub fn layout_release(&mut self) -> Result<u32> {
        if let Some(release) = self.layout_release_memo {
            return Ok(release);
        }
        let saved = self.basic_file_info()?.version;
        let release = match crate::partition_element_records::schema_release(self) {
            Some(schema) if schema < saved => schema,
            _ => saved,
        };
        self.layout_release_memo = Some(release);
        Ok(release)
    }

    /// Every class of the embedded schema with its serialization tag, read by
    /// the schema grammar ([`crate::formats::schema_classes`], #154).
    pub fn schema_classes(&mut self) -> Result<crate::formats::SchemaClasses> {
        let bytes = self.read_stream(FORMATS_LATEST)?;
        let decompressed = compression::inflate_stream_at(FORMATS_LATEST, &bytes, 0)?;
        Ok(crate::formats::schema_classes(&decompressed))
    }

    /// The first `Partitions/NN` stream, in [`Self::partition_stream_names`]'
    /// order: the lowest-numbered.
    pub fn partition_stream_name(&self) -> Option<String> {
        self.partition_stream_names().into_iter().next()
    }

    /// Produce a one-shot summary of everything we can parse.
    ///
    /// Historically this method was mixed — strict on BasicFileInfo
    /// (propagated errors) but lossy on PartAtom / class-names
    /// (swallowed failures via `.ok()` / `.unwrap_or_default()`).
    /// Prefer [`RevitFile::summarize_strict`] or
    /// [`RevitFile::summarize_lossy`] — this wrapper calls through
    /// to the lossy path and discards the diagnostics for backwards
    /// compatibility. It's kept on the stable surface but new
    /// callers should pick the strictness level they actually want.
    #[deprecated(
        since = "0.1.2",
        note = "Use `summarize_strict` for errors-on-any-failure or `summarize_lossy` for Decoded<Summary> with accumulated diagnostics."
    )]
    pub fn summarize(&mut self) -> Result<Summary> {
        self.summarize_lossy().map(|d| d.value)
    }

    /// Strict variant of [`RevitFile::summarize`] — returns
    /// `Err` on any parse failure of a stream it reads, including the
    /// class-name inventory. A missing PartAtom is not a failure (project
    /// files have none) and leaves `partatom` empty. Use when downstream code
    /// can't tolerate a partially-populated `Summary`.
    ///
    /// # Errors
    ///
    /// [`Error::StreamNotFound`] when `BasicFileInfo` or `Formats/Latest` is
    /// missing, [`Error::Cfb`] or [`Error::Io`] when either cannot be read,
    /// [`Error::TooLarge`] when either is larger than
    /// [`OpenLimits::max_stream_bytes`],
    /// [`Error::BasicFileInfo`] or [`Error::PartAtom`] when either does not
    /// parse, and [`Error::Decompress`] or [`Error::DecompressLimitExceeded`]
    /// when `Formats/Latest` does not inflate or inflates past its cap.
    // Tracker: API-04.
    pub fn summarize_strict(&mut self) -> Result<Summary> {
        let streams = self.stream_names();
        let bfi = self.basic_file_info()?;
        // PartAtom: absence is a soft concept — not every file has
        // one. Missing PartAtom is NOT an error here; a failed
        // parse of an existing PartAtom IS.
        let partatom = match self.part_atom() {
            Ok(p) => Some(p),
            Err(Error::StreamNotFound(_)) => None,
            Err(e) => return Err(e),
        };
        let partition_stream = self.partition_stream_name();
        let class_names = self.class_names()?;
        let class_name_count = class_names.len();
        let class_name_sample: Vec<String> = class_names.into_iter().take(30).collect();

        let file_size: u64 = streams.iter().filter_map(|n| self.stream_size(n)).sum();

        Ok(Summary {
            file_size,
            streams,
            version: bfi.version,
            build: bfi.build,
            original_path: bfi.original_path,
            guid: bfi.guid,
            locale: bfi.locale,
            partition_stream,
            partatom,
            class_name_count,
            class_name_sample,
        })
    }

    /// Lossy variant — returns a [`crate::parse_mode::Decoded<Summary>`]
    /// that accumulates partial-parse issues into its
    /// `diagnostics` field instead of aborting. Fails only when
    /// BasicFileInfo itself is unreadable (without it there's
    /// nothing to summarise). Every other failure becomes a
    /// `Diagnostic::fail_stream` entry and the corresponding
    /// `Summary` field uses its default.
    ///
    /// Use when you're summarising a batch of files and want a
    /// best-effort report even for the ones with partial parses.
    // Tracker: API-05.
    pub fn summarize_lossy(&mut self) -> Result<crate::parse_mode::Decoded<Summary>> {
        use crate::parse_mode::{Decoded, Diagnostics};

        let streams = self.stream_names();
        // BasicFileInfo is load-bearing — without it we can't
        // populate any versioned identity. Propagate its error.
        let bfi = self.basic_file_info()?;

        let mut diagnostics = Diagnostics::default();

        let partatom = match self.part_atom() {
            Ok(p) => Some(p),
            Err(Error::StreamNotFound(_)) => None,
            Err(_) => {
                diagnostics.fail_stream("PartAtom");
                None
            }
        };

        let partition_stream = self.partition_stream_name();
        if partition_stream.is_none() {
            diagnostics.fail_stream("Partitions/*");
        }

        let class_names = match self.class_names() {
            Ok(n) => n,
            Err(_) => {
                diagnostics.fail_stream(FORMATS_LATEST);
                Default::default()
            }
        };
        let class_name_count = class_names.len();
        let class_name_sample: Vec<String> = class_names.into_iter().take(30).collect();

        let file_size: u64 = streams.iter().filter_map(|n| self.stream_size(n)).sum();

        let summary = Summary {
            file_size,
            streams,
            version: bfi.version,
            build: bfi.build,
            original_path: bfi.original_path,
            guid: bfi.guid,
            locale: bfi.locale,
            partition_stream,
            partatom,
            class_name_count,
            class_name_sample,
        };

        Ok(if diagnostics.is_empty() {
            Decoded::complete(summary)
        } else {
            Decoded::partial(summary, diagnostics)
        })
    }

    /// Get size of a named stream (returns `None` if missing).
    pub fn stream_size(&self, name: &str) -> Option<u64> {
        let path = if name.starts_with('/') {
            name.to_string()
        } else {
            format!("/{name}")
        };
        self.cfb.entry(&path).ok().map(|e| e.len())
    }

    /// Check the common/invariant streams are all present. Useful for triage:
    /// if any of these is missing, the file is either corrupt or not a Revit file
    /// despite having a valid CFB container.
    pub fn has_revit_signature(&self) -> bool {
        self.missing_required_streams().is_empty()
    }

    /// Diagnostic form of `has_revit_signature` — returns the list of
    /// required streams that are missing, or an empty vec if all are
    /// present. Much more useful than the bool when triaging: "why does
    /// this 2016 file work on Linux but not Windows?" gets a concrete
    /// answer ("missing Global/DocumentIncrementTable") instead of "yes
    /// or no".
    pub fn missing_required_streams(&self) -> Vec<&'static str> {
        let names: BTreeSet<String> = self.stream_names().into_iter().collect();
        let required = [
            BASIC_FILE_INFO,
            CONTENTS,
            FORMATS_LATEST,
            GLOBAL_CONTENT_DOCUMENTS,
            GLOBAL_DOC_INCREMENT_TABLE,
            GLOBAL_ELEM_TABLE,
            GLOBAL_HISTORY,
            GLOBAL_LATEST,
            GLOBAL_PARTITION_TABLE,
            PART_ATOM,
            REVIT_PREVIEW_4_0,
            TRANSMISSION_DATA,
        ];
        required
            .iter()
            .copied()
            .filter(|r| !names.contains(*r))
            .collect()
    }
}

const PNG_MAGIC: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
/// PNG chunk type `IEND` (zero-length terminal chunk).
const PNG_IEND_TYPE: [u8; 4] = [0x49, 0x45, 0x4E, 0x44];

/// Locate PNG magic inside a `RevitPreview4.0` stream and return bytes from
/// that offset through end-of-input (no IEND trim).
fn extract_preview_png_untrimmed(stream: &[u8]) -> Result<Vec<u8>> {
    let pos = stream
        .windows(8)
        .position(|w| w == PNG_MAGIC)
        .ok_or_else(|| Error::StreamNotFound("PNG magic inside RevitPreview4.0".into()))?;
    Ok(stream[pos..].to_vec())
}

/// Locate PNG magic and, when present, trim after the IEND chunk CRC.
fn extract_preview_png(stream: &[u8]) -> Result<Vec<u8>> {
    let mut png = extract_preview_png_untrimmed(stream)?;
    if let Some(end) = png_iend_exclusive_end(&png) {
        png.truncate(end);
    }
    Ok(png)
}

/// Return the exclusive end offset of a well-formed IEND chunk inside `png`,
/// or `None` if no IEND type marker with room for its CRC is found.
///
/// IEND wire layout: `[u32 BE length=0][IEND][u32 CRC]` (12 bytes). We scan
/// for the type bytes and require a 4-byte length field of zero immediately
/// before them plus four CRC bytes after.
fn png_iend_exclusive_end(png: &[u8]) -> Option<usize> {
    // Need at least 4 (len) + 4 (type) + 4 (crc) = 12 bytes for a hit.
    if png.len() < 12 {
        return None;
    }
    for i in 0..=png.len().saturating_sub(8) {
        if png[i..i + 4] != PNG_IEND_TYPE {
            continue;
        }
        // Type must be preceded by a 4-byte big-endian length of zero.
        if i < 4 {
            continue;
        }
        let len_start = i - 4;
        if png[len_start..i] != [0, 0, 0, 0] {
            continue;
        }
        let crc_end = i + 4 + 4; // type + CRC
        if crc_end > png.len() {
            return None;
        }
        return Some(crc_end);
    }
    None
}
