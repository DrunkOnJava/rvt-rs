//! Python bindings via pyo3. Gated behind the `python` Cargo feature
//! so the default Rust build is unaffected.
//!
//! Usage from Python (after installing the wheel that `maturin build
//! --features python` produces):
//!
//! ```python
//! import rvt
//!
//! f = rvt.RevitFile("sample.rfa")
//! print(f.version)              # 2024
//! print(f.part_atom_title)      # "Kitchen Cabinet — Base"
//! print(f.stream_names())       # ["BasicFileInfo", "Contents", ...]
//!
//! doc = f.read_adocument()      # dict | None
//! if doc is not None:
//!     for field in doc["fields"]:
//!         print(field["name"], field["kind"], field.get("id"))
//!
//! ifc_text = f.write_ifc()      # spec-valid IFC4 STEP as str
//! ```
//!
//! Design principle: expose only the stable high-level surface —
//! metadata, walker-read ADocument, IFC export. The low-level
//! byte-pattern / FieldType machinery stays in Rust; Python callers
//! get dicts and strings, no wrapper types to learn.

#![allow(non_local_definitions)]
// pyo3's #[pyclass]/#[pymethods]/#[pyfunction] macros expand into code
// that calls the pyo3 runtime's unsafe helpers inside otherwise-safe
// user function signatures. The Rust 2024 `unsafe_op_in_unsafe_fn` lint
// flags every one of those calls; pyo3 0.22 does not yet wrap them in
// explicit `unsafe {}` blocks. Similarly the macros generate `.into()`
// calls on already-PyErr values (clippy::useless_conversion). Both are
// tracked upstream (pyo3#4382, pyo3#4448) — silence them at the module
// level so the main Rust build stays clean with `-D warnings`.
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(clippy::useless_conversion)]

#[cfg(feature = "fast-alloc")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

use pyo3::exceptions::{PyFileNotFoundError, PyIOError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyAny, PyBool, PyBytes, PyDict, PyList};

use rvt::{RevitFile as RustRevitFile, elem_table, elements, ifc, walker};

fn to_py_io<E: std::fmt::Display>(e: E) -> PyErr {
    PyIOError::new_err(e.to_string())
}
fn to_py_val<E: std::fmt::Display>(e: E) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// `FileNotFoundError` / `IOError` for I/O failures, `ValueError` for input
/// that is not a readable Revit file.
fn to_py_metadata_err(e: rvt::Error) -> PyErr {
    match &e {
        rvt::Error::Io(io) if io.kind() == std::io::ErrorKind::NotFound => {
            PyFileNotFoundError::new_err(e.to_string())
        }
        rvt::Error::Io(_) => PyIOError::new_err(e.to_string()),
        _ => PyValueError::new_err(e.to_string()),
    }
}

fn metadata_to_py<'py>(
    py: Python<'py>,
    metadata: &rvt::metadata::FileMetadata,
) -> PyResult<Bound<'py, PyAny>> {
    let json = serde_json::to_string(metadata).map_err(to_py_val)?;
    py.import("json")?.call_method1("loads", (json,))
}

fn parse_export_quality_mode(mode: &str) -> PyResult<ifc::ExportQualityMode> {
    ifc::ExportQualityMode::parse(mode).map_err(to_py_val)
}

/// The `phase` argument of an export: a phase's name (`str`), its ElementId
/// (`int`), or `None` for the project's last phase. A name is matched first and
/// an ElementId only when no phase has that name, as `rvt-ifc --phase` does.
fn phase_argument(phase: Option<&Bound<'_, PyAny>>) -> PyResult<Option<String>> {
    let Some(phase) = phase.filter(|phase| !phase.is_none()) else {
        return Ok(None);
    };
    if phase.is_instance_of::<PyBool>() {
        return Err(PyTypeError::new_err(
            "phase must be a phase name (str), an ElementId (int) or None, not a bool",
        ));
    }
    if let Ok(name) = phase.extract::<String>() {
        return Ok(Some(name));
    }
    if let Ok(id) = phase.extract::<i64>() {
        return Ok(Some(id.to_string()));
    }
    Err(PyTypeError::new_err(
        "phase must be a phase name (str), an ElementId (int) or None",
    ))
}

/// A `RuntimeWarning` with `message`.
fn warn_runtime(py: Python<'_>, message: &str) -> PyResult<()> {
    let category = py.import("builtins")?.getattr("RuntimeWarning")?;
    py.import("warnings")?
        .call_method1("warn", (message, category))?;
    Ok(())
}

/// What a result says when the project's last phase holds no room and no phase
/// was named, so its rooms are those of an earlier phase (#1359): `what` is the
/// result ("the export writes"), `rooms` how many where the call knows, and
/// `choose` how the caller names the phase.
fn room_fallback_message(what: &str, phase: &str, rooms: Option<usize>, choose: &str) -> String {
    let rooms = rooms.map_or_else(|| "the rooms".to_string(), |n| format!("the {n} room(s)"));
    format!(
        "the project's last phase holds no room, so {what} {rooms} of {phase:?}, the latest phase that holds any; every other element is of the last phase. {choose} to choose the phase exactly; naming the last phase writes no room"
    )
}

/// How an export names the phase.
const CHOOSE_BY_PHASE_ARGUMENT: &str = "Pass phase= (a phase's name or ElementId)";

/// How a read of the elements names it: it takes the phase the handle holds.
const CHOOSE_BY_EXPORT: &str = "Export with phase= (write_ifc, export_diagnostics or schedule_csv; the handle keeps the phase it names)";

/// Warn, as [`room_fallback_message`] says, if the handle's default export
/// falls back to an earlier phase's rooms.
fn warn_room_fallback(
    py: Python<'_>,
    rf: &mut RustRevitFile,
    what: &str,
    choose: &str,
) -> PyResult<()> {
    if let Some(fallback) = rf.room_phase_fallback() {
        let phase = fallback
            .name
            .unwrap_or_else(|| format!("ElementId {}", fallback.id));
        warn_runtime(py, &room_fallback_message(what, &phase, None, choose))?;
    }
    Ok(())
}

/// The default IFC export of `rf` (`ifc::run_export_with_limits`, the build `rvt-ifc`
/// runs), drawing every boxed element from its saved mesh (Revit 2023 to
/// 2027) when `saved_meshes`, at `phase` (`None`: the project's last). Saved
/// graphics only improve bodies: when they cannot be read, or an element's
/// decode only in part, the export keeps the bodies it has and a
/// `RuntimeWarning` says so. A phase the file lacks raises
/// `ValueError`, listing the file's phases. `element_provenance` also lists
/// where each decoded element was read from in the diagnostics (#1325), and
/// `export_decisions` each fail-closed decision per element (#1326).
///
/// The GIL is released for the decode (#1884): other Python threads run
/// meanwhile. The handle stays borrowed for the call, so a second call on it
/// from another thread raises `RuntimeError`, as pyo3 does for any method of a
/// `#[pyclass]` that takes `&mut self`.
#[allow(clippy::too_many_arguments)]
fn export_run(
    py: Python<'_>,
    rf: &mut RustRevitFile,
    mode: ifc::ExportQualityMode,
    walker_limits: walker::WalkerLimits,
    saved_meshes: bool,
    phase: Option<String>,
    element_provenance: bool,
    export_decisions: bool,
) -> PyResult<ifc::ExportRun> {
    let options = ifc::ExportOptions::default()
        .with_mode(mode)
        .with_saved_meshes(if saved_meshes {
            ifc::SavedMeshChoice::Default
        } else {
            ifc::SavedMeshChoice::Off
        })
        .with_phase(phase)
        .with_element_provenance(element_provenance)
        .with_export_decisions(export_decisions);
    let run = py
        .detach(|| ifc::run_export_with_limits(rf, &options, walker_limits))
        .map_err(to_py_val)?;
    for note in &run.notes {
        // A step that did not run, and a saved mesh that decoded only in part,
        // whose element keeps its box (#1884).
        let partial_mesh =
            matches!(note, ifc::ExportNote::SavedMeshes { partial, .. } if *partial > 0);
        if note.skipped().is_some() || partial_mesh {
            warn_runtime(py, &note.to_string())?;
        }
    }
    if let Some(fallback) = &run.diagnostics.room_phase_fallback {
        warn_runtime(
            py,
            &room_fallback_message(
                "the export writes",
                &fallback.phase,
                Some(fallback.rooms),
                CHOOSE_BY_PHASE_ARGUMENT,
            ),
        )?;
    }
    Ok(run)
}

fn write_ifc_with_quality_mode(
    py: Python<'_>,
    rf: &mut RustRevitFile,
    mode: ifc::ExportQualityMode,
    allow_partial: bool,
    saved_meshes: bool,
    phase: Option<String>,
) -> PyResult<String> {
    write_ifc_with_quality_mode_and_limits(
        py,
        rf,
        mode,
        walker::WalkerLimits::default(),
        allow_partial,
        saved_meshes,
        phase,
    )
}

fn write_ifc_with_quality_mode_and_limits(
    py: Python<'_>,
    rf: &mut RustRevitFile,
    mode: ifc::ExportQualityMode,
    walker_limits: walker::WalkerLimits,
    allow_partial: bool,
    saved_meshes: bool,
    phase: Option<String>,
) -> PyResult<String> {
    let run = export_run(
        py,
        rf,
        mode,
        walker_limits,
        saved_meshes,
        phase,
        false,
        false,
    )?;
    // #1833: a reader that stopped at its work budget leaves out what it would
    // have read, and the IFC is still written, with a warning (Griffin,
    // 2026-11-12, "Write it, with a warning").
    if let Some(stops) = run.diagnostics.work_budget_stops() {
        let mut message = String::from(
            "readers stopped at a work budget, so the IFC leaves out what they would have read:",
        );
        for (reader, times) in stops {
            message.push_str(&format!("\n  {reader} stopped {times} time(s)"));
        }
        warn_runtime(py, &message)?;
    }
    // #1075: a stream a resource limit kept from being read leaves the export
    // without what it holds; refuse unless the caller accepts that.
    if !allow_partial && run.diagnostics.is_partial() {
        let mut message =
            String::from("part of the file was not read, so the IFC would be incomplete:");
        for stream in &run.unread {
            message.push_str(&format!("\n  {stream}"));
        }
        message.push_str(
            "\nOpen the file with a larger max_stream_bytes / max_inflate_bytes to read it, or pass allow_partial=True to write the incomplete IFC.",
        );
        return Err(PyValueError::new_err(message));
    }
    mode.validate(&run.diagnostics).map_err(to_py_val)?;
    // The streaming writer refuses a model holding a non-finite number, which
    // the text-returning one would write into a file no IFC reader opens.
    let mut out = Vec::new();
    py.detach(|| {
        ifc::step_writer::write_step_to(
            &run.model,
            &ifc::step_writer::StepOptions::default(),
            &mut out,
        )
    })
    .map_err(to_py_val)?;
    String::from_utf8(out).map_err(to_py_val)
}

fn unread_streams_to_list<'py>(
    py: Python<'py>,
    unread: &[rvt::reader::UnreadStream],
) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    for stream in unread {
        let entry = PyDict::new(py);
        entry.set_item("name", stream.name.as_str())?;
        entry.set_item("stored_bytes", stream.stored_bytes)?;
        entry.set_item("kind", stream.kind.as_str())?;
        entry.set_item("limit", stream.limit)?;
        list.append(entry)?;
    }
    Ok(list)
}

/// Shared serialiser: ADocumentInstance → Python dict. Used by the
/// three ADocument accessors (plain / strict / lossy) so they all
/// return the same shape.
fn instance_to_dict<'py>(
    py: Python<'py>,
    inst: &walker::ADocumentInstance,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("entry_offset", inst.entry_offset)?;
    d.set_item("version", inst.version)?;

    let fields = PyList::empty(py);
    for (name, value) in &inst.fields {
        let fd = PyDict::new(py);
        fd.set_item("name", name)?;
        set_instance_field_items(&fd, value)?;
        fields.append(fd)?;
    }
    d.set_item("fields", fields)?;
    Ok(d)
}

fn set_instance_field_items(
    out: &Bound<'_, PyDict>,
    value: &walker::InstanceField,
) -> PyResult<()> {
    match value {
        walker::InstanceField::Pointer { raw } => {
            out.set_item("kind", "pointer")?;
            out.set_item("slot_a", raw[0])?;
            out.set_item("slot_b", raw[1])?;
        }
        walker::InstanceField::ElementId { tag, id } => {
            out.set_item("kind", "element_id")?;
            out.set_item("tag", *tag)?;
            out.set_item("id", *id)?;
        }
        walker::InstanceField::RefContainer { col_a, col_b } => {
            out.set_item("kind", "ref_container")?;
            out.set_item("count", col_a.len())?;
            out.set_item("col_a", col_a.clone())?;
            out.set_item("col_b", col_b.clone())?;
        }
        walker::InstanceField::Integer {
            value,
            signed,
            size,
        } => {
            out.set_item("kind", "integer")?;
            out.set_item("value", *value)?;
            out.set_item("signed", *signed)?;
            out.set_item("size", *size)?;
        }
        walker::InstanceField::Float { value, size } => {
            out.set_item("kind", "float")?;
            out.set_item("value", *value)?;
            out.set_item("size", *size)?;
        }
        walker::InstanceField::Bool(v) => {
            out.set_item("kind", "bool")?;
            out.set_item("value", *v)?;
        }
        walker::InstanceField::Guid(bytes) => {
            out.set_item("kind", "guid")?;
            out.set_item("bytes", bytes.to_vec())?;
        }
        walker::InstanceField::String(s) => {
            out.set_item("kind", "string")?;
            out.set_item("value", s.as_str())?;
        }
        walker::InstanceField::Vector(items) => {
            out.set_item("kind", "vector")?;
            out.set_item("len", items.len())?;
        }
        walker::InstanceField::Bytes(b) => {
            out.set_item("kind", "bytes")?;
            out.set_item("len", b.len())?;
        }
        _ => {
            out.set_item("kind", "unknown")?;
        }
    }
    Ok(())
}

fn decoded_element_to_dict<'py>(
    py: Python<'py>,
    element: &walker::DecodedElement,
    saved: &elements::parameters::SavedParameters,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    match element.id {
        Some(id) => d.set_item("id", id)?,
        None => d.set_item("id", py.None())?,
    }
    d.set_item("class_name", element.class.as_str())?;

    let range = PyDict::new(py);
    range.set_item("start", element.byte_range.start)?;
    range.set_item("end", element.byte_range.end)?;
    d.set_item("byte_range", range)?;

    let fields = PyList::empty(py);
    for (name, value) in &element.fields {
        let fd = PyDict::new(py);
        fd.set_item("name", name)?;
        set_instance_field_items(&fd, value)?;
        fields.append(fd)?;
    }
    d.set_item("fields", fields)?;

    // #35 — AProperty* values when this row is a value carrier, then the
    // saved parameters of its native record and its type's (RE-207).
    let params = PyList::empty(py);
    for entry in elements::parameters::parameter_entries_from_decoded(element)
        .iter()
        .map(|entry| entry.to_json_value())
        .chain(saved.entries_for(element))
    {
        let json_module = py.import("json")?;
        let entry_json = serde_json::to_string(&entry).map_err(to_py_val)?;
        let entry_obj = json_module.call_method1("loads", (entry_json,))?;
        params.append(entry_obj)?;
    }
    d.set_item("parameters", params)?;

    // M3-07 — decode confidence + provenance.
    let prov_json =
        serde_json::to_string(&element.provenance.to_json_value()).map_err(to_py_val)?;
    let json_module = py.import("json")?;
    let provenance = json_module.call_method1("loads", (prov_json,))?;
    d.set_item("provenance", provenance)?;

    // Lane Five MVP typed projection (null when class is not in the
    // schema-driven MVP set — ArcWall stays on the partition path).
    match elements::typed_json::mvp_typed_view(element) {
        Some(typed) => {
            let json_module = py.import("json")?;
            let typed_json = serde_json::to_string(&typed).map_err(to_py_val)?;
            let typed_obj = json_module.call_method1("loads", (typed_json,))?;
            d.set_item("typed", typed_obj)?;
        }
        None => d.set_item("typed", py.None())?,
    }
    Ok(d)
}

/// Opened Revit file — the primary Python entry point.
///
/// Constructed with a filesystem path. Raises `IOError` on missing
/// files, non-CFB input, or read errors.
#[pyclass(name = "RevitFile", module = "rvt")]
struct PyRevitFile {
    inner: RustRevitFile,
    walker_limits: walker::WalkerLimits,
}

impl PyRevitFile {
    /// The phase an export through this handle names, from its `phase`
    /// argument: the one given, or none, which is the project's last. The
    /// handle keeps the phase it was given, so a call that names none first
    /// takes it back to the last. A phase the file lacks is refused where the
    /// export sets it, before any export runs.
    fn phase_for_export(&mut self, phase: Option<&Bound<'_, PyAny>>) -> PyResult<Option<String>> {
        let phase = phase_argument(phase)?;
        if phase.is_none() && self.inner.export_phase().is_some() {
            self.inner.clear_export_phase();
        }
        Ok(phase)
    }
}

#[pymethods]
impl PyRevitFile {
    /// Open a Revit file with optional size limits.
    ///
    /// `max_file_bytes`, `max_stream_bytes`, `max_inflate_bytes`, and
    /// the walker scan limits cap the resources the reader will use.
    /// Hostile input that would otherwise force multi-GB allocations is
    /// rejected up-front or reported through lossy diagnostics.
    ///
    /// `max_file_bytes`, `max_stream_bytes`, and `max_inflate_bytes`
    /// cap the resources the reader will use. Each defaults to the
    /// Rust-side `OpenLimits::default()` values (2 GiB file, 256 MiB
    /// stream, 256 MiB inflate). Hostile input that would otherwise
    /// force multi-GB allocations is rejected up-front.
    #[new]
    #[pyo3(signature = (path, max_file_bytes=None, max_stream_bytes=None, max_inflate_bytes=None, max_walker_scan_bytes=None, max_walker_candidates=None, max_walker_trial_offsets=None, max_walker_record_decode_bytes=None, max_walker_container_records=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        py: Python<'_>,
        path: &str,
        max_file_bytes: Option<u64>,
        max_stream_bytes: Option<u64>,
        max_inflate_bytes: Option<usize>,
        max_walker_scan_bytes: Option<usize>,
        max_walker_candidates: Option<usize>,
        max_walker_trial_offsets: Option<usize>,
        max_walker_record_decode_bytes: Option<usize>,
        max_walker_container_records: Option<usize>,
    ) -> PyResult<Self> {
        let default = rvt::reader::OpenLimits::default();
        let limits = rvt::reader::OpenLimits {
            max_file_bytes: max_file_bytes.unwrap_or(default.max_file_bytes),
            max_stream_bytes: max_stream_bytes.unwrap_or(default.max_stream_bytes),
            inflate_limits: rvt::compression::InflateLimits {
                max_output_bytes: max_inflate_bytes
                    .unwrap_or(default.inflate_limits.max_output_bytes),
            },
        };
        let walker_default = walker::WalkerLimits::default();
        let walker_limits = walker::WalkerLimits {
            max_scan_bytes: max_walker_scan_bytes.unwrap_or(walker_default.max_scan_bytes),
            max_candidates: max_walker_candidates.unwrap_or(walker_default.max_candidates),
            max_trial_offsets: max_walker_trial_offsets.unwrap_or(walker_default.max_trial_offsets),
            max_per_record_decode_bytes: max_walker_record_decode_bytes
                .unwrap_or(walker_default.max_per_record_decode_bytes),
            max_container_records: max_walker_container_records
                .unwrap_or(walker_default.max_container_records),
        };
        let inner = py
            .detach(|| RustRevitFile::open_with_limits(path, limits))
            .map_err(to_py_io)?;
        Ok(Self {
            inner,
            walker_limits,
        })
    }

    /// Revit release year (e.g. 2024), or `None` if `BasicFileInfo`
    /// can't be parsed.
    #[getter]
    fn version(&mut self) -> Option<u32> {
        self.inner.basic_file_info().ok().map(|b| b.version)
    }

    /// Original file path recorded at save time on the creator's
    /// machine. Often contains Windows-style paths; use `--redact`
    /// in the CLI equivalent if you're surfacing to end users.
    #[getter]
    fn original_path(&mut self) -> Option<String> {
        self.inner
            .basic_file_info()
            .ok()
            .and_then(|b| b.original_path)
    }

    /// Revit build tag (e.g. "20230308_1635(x64)"), if present.
    #[getter]
    fn build(&mut self) -> Option<String> {
        self.inner.basic_file_info().ok().and_then(|b| b.build)
    }

    /// Document GUID from `BasicFileInfo`, if present.
    #[getter]
    fn guid(&mut self) -> Option<String> {
        self.inner.basic_file_info().ok().and_then(|b| b.guid)
    }

    /// PartAtom document title, if the file carries one.
    #[getter]
    fn part_atom_title(&mut self) -> Option<String> {
        self.inner.part_atom().ok().and_then(|p| p.title)
    }

    /// All OLE stream paths (sorted, `/`-separated on every OS).
    fn stream_names(&self) -> Vec<String> {
        self.inner.stream_names()
    }

    /// The streams not read whole so far, over a resource limit or cut short
    /// (#1075), each a dict with `name`, `stored_bytes`, `kind`
    /// (`"stream_too_large"`, `"inflated_member_too_large"`,
    /// `"inflated_total_too_large"` or `"stream_cut_short"`) and `limit`. Empty when nothing was
    /// cut. When not, everything read from this file is missing what those
    /// streams hold; open it again with a larger `max_stream_bytes` /
    /// `max_inflate_bytes`, or, for a stream cut short, copy the file again.
    fn unread_streams<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        unread_streams_to_list(py, self.inner.unread_streams())
    }

    /// Raw bytes of the named OLE stream. Accepts either a
    /// leading-slash path (`"/Formats/Latest"`) or the bare name
    /// (`"Formats/Latest"`) — both resolve the same way. Returns the
    /// raw, *compressed* bytes on streams that hold gzip members
    /// (most of them); callers wanting decompressed content
    /// should pipe through the Rust `compression::inflate_at`
    /// equivalent (pending its own Python binding).
    ///
    /// Raises `IOError` when the stream name doesn't exist. Use
    /// `stream_names()` first to enumerate what's readable.
    fn read_stream<'py>(&mut self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyBytes>> {
        let bytes = self.inner.read_stream(name).map_err(to_py_io)?;
        Ok(PyBytes::new(py, &bytes))
    }

    /// Required streams that are absent — empty list means the file
    /// looks like a Revit file. Useful for validation in scripts.
    fn missing_required_streams(&self) -> Vec<String> {
        self.inner
            .missing_required_streams()
            .into_iter()
            .map(|s| s.to_string())
            .collect()
    }

    /// Decode the schema from `Formats/Latest` and return a count of
    /// classes + fields. The full schema is large; callers that want
    /// it should use `schema_json()`.
    fn schema_summary<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let schema = self.inner.schema().map_err(to_py_val)?;
        let d = PyDict::new(py);
        let total_fields: usize = schema.classes.iter().map(|c| c.fields.len()).sum();
        d.set_item("classes", schema.classes.len())?;
        d.set_item("fields", total_fields)?;
        d.set_item("cpp_types", schema.cpp_types.len())?;
        Ok(d)
    }

    /// Full `BasicFileInfo` as a JSON string. Single-call equivalent
    /// of the four individual getters (`version`, `original_path`,
    /// `build`, `guid`) plus any future fields added to the Rust
    /// `BasicFileInfo` struct. Parse with `json.loads()` in Python.
    ///
    /// Returns `None` if the `BasicFileInfo` stream can't be parsed.
    fn basic_file_info_json(&mut self) -> PyResult<Option<String>> {
        let Some(bfi) = self.inner.basic_file_info().ok() else {
            return Ok(None);
        };
        Ok(Some(serde_json::to_string(&bfi).map_err(to_py_val)?))
    }

    /// Strict variant of [`basic_file_info_json`]. Raises
    /// `ValueError` if the stream is missing or parse fails, instead
    /// of returning `None`. Use when downstream Python code needs
    /// to fail loud on malformed input.
    ///
    /// Python:
    /// ```python
    /// try:
    ///     bfi = json.loads(rf.basic_file_info_json_strict())
    /// except ValueError as e:
    ///     # stream missing or parse failure
    ///     ...
    /// ```
    fn basic_file_info_json_strict(&mut self) -> PyResult<String> {
        let bfi = self.inner.basic_file_info().map_err(to_py_val)?;
        serde_json::to_string(&bfi).map_err(to_py_val)
    }

    /// Full `PartAtom` as a JSON string. Superset of the
    /// `part_atom_title` getter — also includes `id`, `updated`,
    /// `taxonomies`, `categories`, `omniclass`, and `raw_xml` (the
    /// original XML bytes for lossless downstream reuse). Parse with
    /// `json.loads()` in Python.
    ///
    /// Returns `None` if the file has no PartAtom stream (common on
    /// project `.rvt` files; family `.rfa` files almost always carry
    /// one).
    fn part_atom_json(&mut self) -> PyResult<Option<String>> {
        let Some(pa) = self.inner.part_atom().ok() else {
            return Ok(None);
        };
        Ok(Some(serde_json::to_string(&pa).map_err(to_py_val)?))
    }

    /// Strict [`part_atom_json`]: the same JSON, or `ValueError` naming
    /// the cause, `Stream not found: PartAtom` or `Malformed PartAtom
    /// XML: ...`, where `part_atom_json` returns `None` for both (#502).
    fn part_atom_json_strict(&mut self) -> PyResult<String> {
        let pa = self.inner.part_atom().map_err(to_py_val)?;
        serde_json::to_string(&pa).map_err(to_py_val)
    }

    /// Full schema as a JSON string. The Rust-side `SchemaTable` type
    /// already derives `Serialize`, so this is zero-copy relative to
    /// the in-memory schema. Parse with `json.loads()` in Python to
    /// get a structured dict equivalent to `rvt::formats::SchemaTable`.
    ///
    /// Return shape (after `json.loads`):
    ///
    /// ```python
    /// {
    ///     "classes": [
    ///         {
    ///             "name": "ADocument",
    ///             "offset": 123,
    ///             "fields": [
    ///                 {"name": "m_elemTable", "cpp_type": "...",
    ///                  "field_type": {"ElementId": null}},
    ///                 ...
    ///             ],
    ///             "tag": 4,
    ///             "parent": null,
    ///             "declared_field_count": 13,
    ///             "was_parent_only": false,
    ///             "ancestor_tag": null,
    ///         },
    ///         ...
    ///     ],
    ///     "cpp_types": ["ElementId", "std::pair< ElementId, double >", ...],
    ///     "skipped_records": 0,
    /// }
    /// ```
    ///
    /// Typical 11-release corpus schema is ~395 classes / 13,570
    /// fields — the JSON string is on the order of 1-2 MB. For just
    /// counts, prefer `schema_summary()`.
    fn schema_json(&mut self) -> PyResult<String> {
        let schema = self.inner.schema().map_err(to_py_val)?;
        serde_json::to_string(&schema).map_err(to_py_val)
    }

    /// Run the Layer-5a walker and return ADocument's instance fields
    /// as a Python dict, or `None` if the entry-point detector can't
    /// confidently locate an ADocument record in this file. Raises
    /// `ValueError` if the file's schema declares no ADocument class,
    /// which no Revit file lacks (a synthetic file, or a damaged schema),
    /// and `IOError` if a stream cannot be read.
    ///
    /// Return shape when present:
    ///
    /// ```python
    /// {
    ///     "entry_offset": int,     # byte offset in decompressed Global/Latest
    ///     "version": int,          # Revit release year
    ///     "fields": [
    ///         {"name": "m_elemTable", "kind": "pointer", "slot_a": 0, "slot_b": 0},
    ///         {"name": "m_appInfoArr", "kind": "ref_container", "count": 12, ...},
    ///         {"name": "m_ownerFamilyId", "kind": "element_id", "tag": 0, "id": 27},
    ///         ...
    ///     ],
    /// }
    /// ```
    fn read_adocument<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyDict>>> {
        let inst = match walker::read_adocument_with_limits(&mut self.inner, self.walker_limits) {
            Ok(Some(inst)) => inst,
            Ok(None) => return Ok(None),
            Err(e @ rvt::Error::MissingClass(_)) => return Err(to_py_val(e)),
            Err(e) => return Err(to_py_io(e)),
        };
        instance_to_dict(py, &inst).map(Some)
    }

    /// Strict variant of [`read_adocument`]. Raises
    /// `ValueError` if the entry-point detector couldn't confidently
    /// locate the record, OR if any field fell back to raw bytes.
    /// Contract: success means every field decoded cleanly — mirrors
    /// the Rust `walker::read_adocument_strict` bar.
    fn read_adocument_strict<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let Some(inst) = walker::read_adocument_with_limits(&mut self.inner, self.walker_limits)
            .map_err(to_py_val)?
        else {
            return Err(to_py_val("ADocument record not located"));
        };
        let c = inst.completeness();
        if !c.is_fully_typed() {
            return Err(to_py_val(format!(
                "ADocument decode incomplete: {} of {} fields fell back to raw bytes",
                c.raw_bytes_fallback, c.total
            )));
        }
        instance_to_dict(py, &inst)
    }

    /// Lossy variant of [`read_adocument`] with a diagnostics
    /// accumulator exposed to Python. Returns a dict with
    /// `value` (the ADocument dict), `complete` (bool),
    /// `partial_fields` (list of field names that fell back to raw
    /// bytes), `failed_streams` (list), and `confidence` (float or
    /// None — ratio of typed fields).
    ///
    /// Raises `OSError` for stream-level failures (BFI unreadable,
    /// Global/Latest inflate failure, schema parse failure) — same
    /// hard-error cases as the Rust equivalent.
    ///
    /// Python:
    /// ```python
    /// d = rf.read_adocument_lossy()
    /// if d["complete"]:
    ///     print("clean decode", d["value"])
    /// else:
    ///     print(f"partial: {d['confidence']:.0%} typed")
    ///     print(d["partial_fields"])
    /// ```
    fn read_adocument_lossy<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let decoded = walker::read_adocument_lossy_with_limits(&mut self.inner, self.walker_limits)
            .map_err(|e| match e {
                rvt::Error::MissingClass(_) => to_py_val(e),
                e => to_py_io(e),
            })?;
        let out = PyDict::new(py);
        let value = instance_to_dict(py, &decoded.value)?;
        out.set_item("value", value)?;
        out.set_item("complete", decoded.complete)?;
        out.set_item("partial_fields", decoded.diagnostics.partial_fields.clone())?;
        out.set_item("failed_streams", decoded.diagnostics.failed_streams.clone())?;
        let warnings: Vec<String> = decoded
            .diagnostics
            .warnings
            .iter()
            .map(|w| format!("{}: {}", w.code, w.message))
            .collect();
        out.set_item("warnings", warnings)?;
        match decoded.diagnostics.confidence {
            Some(c) => out.set_item("confidence", c as f64)?,
            None => out.set_item("confidence", py.None())?,
        }
        Ok(out)
    }

    /// Schema diagnostics as a dict (the Python surface of
    /// `SchemaTable::diagnostics`). Returns class_count,
    /// parsed_field_count, declared_field_count_sum,
    /// field_count_mismatches, tagged_class_count,
    /// parent_only_class_count, ancestor_tag_count, skipped_records,
    /// cpp_type_count — one dict, all integers.
    ///
    /// Raises `ValueError` if the schema can't be parsed (strict).
    fn schema_diagnostics<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let schema = self.inner.schema().map_err(to_py_val)?;
        let d = schema.diagnostics();
        let out = PyDict::new(py);
        out.set_item("class_count", d.class_count)?;
        out.set_item("parsed_field_count", d.parsed_field_count)?;
        out.set_item("declared_field_count_sum", d.declared_field_count_sum)?;
        out.set_item("field_count_mismatches", d.field_count_mismatches)?;
        out.set_item("tagged_class_count", d.tagged_class_count)?;
        out.set_item("parent_only_class_count", d.parent_only_class_count)?;
        out.set_item("ancestor_tag_count", d.ancestor_tag_count)?;
        out.set_item("skipped_records", d.skipped_records)?;
        out.set_item("cpp_type_count", d.cpp_type_count)?;
        Ok(out)
    }

    /// Conservative production decoded elements as Python dicts.
    ///
    /// Each element has `id`, `class_name`, `byte_range`, `fields`,
    /// `parameters` (as `rvt-elements` lists them) and `typed`. The fields use the same `name` / `kind` shape as
    /// `read_adocument()`. `typed` is the typed projection
    /// (`Level` / `Wall` / `Floor` / `Door` / `Window` / `Room` /
    /// `Material`) or `None` for other classes.
    ///
    /// The elements are those of the export at the phase the handle holds:
    /// the project's last until an export names another (`write_ifc(phase=...)`).
    /// Where the last holds no room, the rooms are those of the latest phase
    /// that holds any, and a `RuntimeWarning` says so.
    fn decoded_elements<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let walker_limits = self.walker_limits;
        let elements: Vec<_> = py
            .detach(|| {
                walker::iter_elements_with_limits(
                    &mut self.inner,
                    walker::PRODUCTION_ELEMENT_MIN_SCORE,
                    walker_limits,
                )
                .map(|found| found.collect::<Vec<_>>())
            })
            .map_err(to_py_val)?;
        if elements.iter().any(|element| element.class == "Room") {
            warn_room_fallback(py, &mut self.inner, "the result includes", CHOOSE_BY_EXPORT)?;
        }

        // Revit 2015 to 2027 only; a file whose parameters cannot be read
        // keeps its elements, with a warning.
        let saved =
            py.detach(|| elements::parameters::saved_parameters_lossy(&mut self.inner, &elements));
        for warning in &saved.diagnostics.warnings {
            let message = std::ffi::CString::new(warning.message.as_str()).unwrap_or_default();
            PyErr::warn(
                py,
                &py.get_type::<pyo3::exceptions::PyUserWarning>(),
                &message,
                1,
            )?;
        }
        let saved = saved.value;

        let out = PyList::empty(py);
        for element in &elements {
            out.append(decoded_element_to_dict(py, element, &saved)?)?;
        }
        Ok(out)
    }

    /// Every element saved in the file, decoded further or not, by ElementId.
    ///
    /// A list of dicts with `id`, `unique_id` (Revit's `UniqueId`), `class_name` and,
    /// where the element has one, `level_id`, `owner_view_id`, `family_id`,
    /// `owner_id`, `created_phase_id`, `demolished_phase_id` and
    /// `design_option_id`, on Revit 2015 to 2027.
    ///
    /// A `UserWarning` says how many of the file's elements aren't in the list,
    /// where a partition is over the limits the file was opened with. Raises
    /// `ValueError` where none can be read.
    fn saved_elements<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let read = py.detach(|| elements::saved_elements_lossy(&mut self.inner));
        for warning in &read.diagnostics.warnings {
            if read.value.is_empty() {
                return Err(PyValueError::new_err(warning.message.clone()));
            }
            let message = std::ffi::CString::new(warning.message.as_str()).unwrap_or_default();
            PyErr::warn(
                py,
                &py.get_type::<pyo3::exceptions::PyUserWarning>(),
                &message,
                1,
            )?;
        }
        let out = PyList::empty(py);
        for element in read.value {
            let entry = PyDict::new(py);
            entry.set_item("id", element.id.get())?;
            entry.set_item("unique_id", element.unique_id)?;
            entry.set_item("class_name", element.class_name)?;
            for (name, id) in [
                ("level_id", element.level_id),
                ("owner_view_id", element.owner_view_id),
                ("family_id", element.family_id),
                ("owner_id", element.owner_id),
                ("created_phase_id", element.created_phase_id),
                ("demolished_phase_id", element.demolished_phase_id),
                ("design_option_id", element.design_option_id),
            ] {
                if let Some(id) = id {
                    entry.set_item(name, id.get())?;
                }
            }
            out.append(entry)?;
        }
        Ok(out)
    }

    /// Count conservative production decoded elements.
    ///
    /// Returns `{ "total": int, "by_class": dict[str, int] }`.
    /// The `total` value matches
    /// `export_diagnostics()["decoded"]["production_walker_elements"]`. The
    /// phase is `decoded_elements`'s.
    fn element_counts<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let walker_limits = self.walker_limits;
        let (total, by_class) = py
            .detach(|| -> Result<_, rvt::Error> {
                let mut by_class = std::collections::BTreeMap::<String, usize>::new();
                let mut total = 0usize;
                for element in walker::iter_elements_with_limits(
                    &mut self.inner,
                    walker::PRODUCTION_ELEMENT_MIN_SCORE,
                    walker_limits,
                )? {
                    total += 1;
                    *by_class.entry(element.class).or_insert(0) += 1;
                }
                Ok((total, by_class))
            })
            .map_err(to_py_val)?;

        if by_class.contains_key("Room") {
            warn_room_fallback(py, &mut self.inner, "the counts include", CHOOSE_BY_EXPORT)?;
        }
        let out = PyDict::new(py);
        out.set_item("total", total)?;
        out.set_item("by_class", by_class)?;
        Ok(out)
    }

    /// Produce an IFC4 STEP string for this Revit file via
    /// `ifc::run_export_with_limits`. Document-level export — project name,
    /// description, units, classifications. Raises `ValueError` if
    /// the file can't be parsed far enough to produce a model, or if
    /// `mode` quality gates are not met.
    ///
    /// Modes:
    /// - `scaffold` — always accept a spec-valid envelope (default)
    /// - `typed-no-geometry` — require validated typed elements
    /// - `geometry` — require typed elements + geometry
    /// - `strict` — geometry + metadata/units/storeys + no warnings
    ///
    /// On a file with no recovered elements, such as the synthetic
    /// fixtures, only `scaffold` succeeds; the stronger modes raise
    /// `ValueError`.
    ///
    /// Raises `ValueError` when a resource limit kept part of the file from
    /// being read (`unread_streams()` lists it), unless `allow_partial=True`.
    /// A reader that stopped at its work budget leaves out what it would have
    /// read, and the IFC is still returned, with a `RuntimeWarning` naming it.
    ///
    /// Every element of a Revit 2015 to 2027 file that would be a bounding
    /// box is drawn from the mesh Revit saved for it where all of a mesh
    /// decodes, as `rvt-ifc` draws them; `saved_meshes=False` keeps their
    /// bounding boxes (`rvt-ifc --no-saved-meshes`). On Revit 2024 to 2027 files a wall that
    /// embeds a curtain wall is drawn from its saved mesh too where Revit
    /// raised its base, and `saved_meshes=False` keeps its record's body.
    ///
    /// `phase` (a phase's name or its ElementId, default the project's last)
    /// exports that phase, as `rvt-ifc --phase` does: an element that does not
    /// exist in it, and a room whose own phase is not it, are left out. A
    /// phase the file lacks raises `ValueError`, listing the file's phases.
    #[pyo3(signature = (mode = "scaffold", allow_partial = false, saved_meshes = true, phase = None))]
    fn write_ifc(
        &mut self,
        py: Python<'_>,
        mode: &str,
        allow_partial: bool,
        saved_meshes: bool,
        phase: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<String> {
        let mode = parse_export_quality_mode(mode)?;
        let phase = self.phase_for_export(phase)?;
        write_ifc_with_quality_mode_and_limits(
            py,
            &mut self.inner,
            mode,
            self.walker_limits,
            allow_partial,
            saved_meshes,
            phase,
        )
    }

    /// Spreadsheet schedule of the decoded model as CSV text
    /// (`rvt::ifc::schedule_csv`): `kind="elements"` (every building
    /// element the IFC export writes, on the storey it puts it on: type,
    /// level, material, placement, size, host) or
    /// `kind="rooms"` (every space the export writes: number, name, level,
    /// area, and `space_kind`, which says whether it is a room, an Area, a
    /// Revit Space or a family instance). `metric=True` writes lengths in
    /// metres; `excel=True` prefixes a UTF-8 byte-order mark for Excel on
    /// Windows. Only decoded values are written; unknowns are empty cells.
    /// `phase` (a phase's name or its ElementId, default the project's last)
    /// schedules that export phase, as `rvt-schedule --phase` does.
    #[pyo3(signature = (kind = "elements", metric = false, excel = false, phase = None))]
    fn schedule_csv(
        &mut self,
        py: Python<'_>,
        kind: &str,
        metric: bool,
        excel: bool,
        phase: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<String> {
        use rvt::ifc::schedule_csv::{CsvOptions, LengthUnit, elements_csv, rooms_csv};
        // The model `rvt-schedule` builds: the document exporter alone, at the
        // phase set on the handle first.
        if let Some(phase) = self.phase_for_export(phase)? {
            self.inner.set_export_phase(&phase).map_err(to_py_val)?;
        }
        let walker_limits = self.walker_limits;
        let model = py
            .detach(|| {
                ifc::RvtDocExporter.export_with_diagnostics_mode_and_limits(
                    &mut self.inner,
                    ifc::ExportQualityMode::Scaffold,
                    walker_limits,
                )
            })
            .map_err(to_py_val)?
            .model;
        warn_room_fallback(
            py,
            &mut self.inner,
            "the schedule lists",
            CHOOSE_BY_PHASE_ARGUMENT,
        )?;
        let options = CsvOptions {
            unit: if metric {
                LengthUnit::Metres
            } else {
                LengthUnit::Feet
            },
            excel_bom: excel,
        };
        match kind {
            "elements" => Ok(py.detach(|| elements_csv(&model, &options))),
            "rooms" => Ok(py.detach(|| rooms_csv(&model, &options))),
            other => Err(PyValueError::new_err(format!(
                "unknown schedule kind {other:?}; expected \"elements\" or \"rooms\""
            ))),
        }
    }

    /// The decoded model as an Excel workbook (`.xlsx`): an overview sheet
    /// first, then the schedules saved in the project whose rows are those of
    /// Revit's own table, then a sheet for each kind of element the IFC export
    /// writes, with every element's quantities and the parameters saved on it
    /// and on its type (`rvt::workbook`). Only what the file holds is written: a
    /// value that was not read is an empty cell.
    ///
    /// `metric=None` takes feet where the project shows lengths in feet or
    /// inches, and metres otherwise or where that isn't read (Revit 2020 and
    /// earlier); `True` writes metres and `False` feet. `phase` is `write_ifc`'s: the workbook is
    /// of the export at that phase, with the quantities the later export
    /// steps add. A `RuntimeWarning` names a room phase fallback, as
    /// `write_ifc`'s does, and a `UserWarning` says when the file's saved
    /// parameters could not be read.
    #[pyo3(signature = (metric = None, phase = None))]
    fn workbook_xlsx<'py>(
        &mut self,
        py: Python<'py>,
        metric: Option<bool>,
        phase: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        use rvt::ifc::schedule_csv::LengthUnit;
        use rvt::workbook::{WorkbookOptions, workbook_lossy};
        let phase = self.phase_for_export(phase)?;
        // `write_ifc`'s model at its default options: the export steps after
        // the document exporter add the quantities the workbook writes.
        let run = export_run(
            py,
            &mut self.inner,
            ifc::ExportQualityMode::Scaffold,
            self.walker_limits,
            true,
            phase,
            false,
            false,
        )?;
        let mut options = WorkbookOptions::new();
        if let Some(metric) = metric {
            options = options.with_unit(if metric {
                LengthUnit::Metres
            } else {
                LengthUnit::Feet
            });
        }
        let workbook = py
            .detach(|| workbook_lossy(&mut self.inner, &run.model, &options))
            .map_err(to_py_val)?;
        for warning in &workbook.diagnostics.warnings {
            let message = std::ffi::CString::new(warning.message.as_str()).unwrap_or_default();
            PyErr::warn(
                py,
                &py.get_type::<pyo3::exceptions::PyUserWarning>(),
                &message,
                1,
            )?;
        }
        Ok(PyBytes::new(py, &workbook.value))
    }

    /// Produce the JSON diagnostics sidecar for the default IFC export.
    ///
    /// The returned string matches `rvt-ifc --diagnostics` and is intended
    /// for bug reports, support bundles, and automated readiness checks.
    /// `saved_meshes` is `write_ifc`'s: the diagnostics describe the export
    /// it writes.
    ///
    /// `phase` is `write_ifc`'s: the diagnostics describe the export it writes.
    ///
    /// `element_provenance` (default `False`) also lists where each decoded
    /// element was read from, as `rvt-ifc --element-provenance` does
    /// (`decoded.element_provenance`): much larger than the rest of the
    /// diagnostics, so off unless asked for.
    ///
    /// `export_decisions` (default `False`) also lists each fail-closed
    /// decision per element (`export_decisions`, as `rvt-ifc
    /// --export-decisions`): why an element was left out, a body is only its
    /// record's box, an opening was not cut or an outline was not read,
    /// bounded per reason.
    #[pyo3(signature = (saved_meshes = true, phase = None, element_provenance = false, export_decisions = false))]
    fn export_diagnostics_json(
        &mut self,
        py: Python<'_>,
        saved_meshes: bool,
        phase: Option<&Bound<'_, PyAny>>,
        element_provenance: bool,
        export_decisions: bool,
    ) -> PyResult<String> {
        let phase = self.phase_for_export(phase)?;
        let run = export_run(
            py,
            &mut self.inner,
            ifc::ExportQualityMode::Scaffold,
            self.walker_limits,
            saved_meshes,
            phase,
            element_provenance,
            export_decisions,
        )?;
        py.detach(|| serde_json::to_string(&run.diagnostics))
            .map_err(to_py_val)
    }

    /// Produce the default IFC export diagnostics as a Python dict.
    /// `element_provenance` and `export_decisions` are
    /// `export_diagnostics_json`'s.
    #[pyo3(signature = (saved_meshes = true, phase = None, element_provenance = false, export_decisions = false))]
    fn export_diagnostics<'py>(
        &mut self,
        py: Python<'py>,
        saved_meshes: bool,
        phase: Option<&Bound<'py, PyAny>>,
        element_provenance: bool,
        export_decisions: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let json = self.export_diagnostics_json(
            py,
            saved_meshes,
            phase,
            element_provenance,
            export_decisions,
        )?;
        let json_module = py.import("json")?;
        json_module.call_method1("loads", (json,))
    }

    /// Parse Global/ElemTable header. Returns a dict with
    /// `{element_count, record_count, header_flag, decompressed_bytes}`.
    /// See `docs/elem-table-record-layout-2026-04-21.md`.
    fn elem_table_header<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let header = elem_table::parse_header(&mut self.inner).map_err(to_py_val)?;
        let d = PyDict::new(py);
        d.set_item("element_count", header.element_count)?;
        d.set_item("record_count", header.record_count)?;
        d.set_item("header_flag", header.header_flag)?;
        d.set_item("decompressed_bytes", header.decompressed_bytes)?;
        Ok(d)
    }

    /// Parse Global/ElemTable records. Returns a list of dicts with
    /// `{offset, id_primary, id_secondary, owner_id}`; `owner_id` is the
    /// ElementId the record's element belongs to, or `None` (RE-31).
    /// Handles the three layout
    /// variants automatically (family 12 B, project 2023 28 B,
    /// project 2024 40 B). On a 34 MB project this returns all
    /// 26,425 records; on a family file, all declared records.
    fn elem_table_records<'py>(&mut self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        let records = elem_table::parse_records(&mut self.inner).map_err(to_py_val)?;
        let list = PyList::empty(py);
        for r in records {
            let d = PyDict::new(py);
            d.set_item("offset", r.offset)?;
            d.set_item("id_primary", r.id_primary)?;
            d.set_item("id_secondary", r.id_secondary)?;
            d.set_item("owner_id", r.owner_id)?;
            list.append(d)?;
        }
        Ok(list)
    }

    /// Return the sorted, deduplicated list of ElementIds declared by
    /// Global/ElemTable. Useful for walker coverage validation —
    /// diff the walker's HandleIndex against this set to find
    /// "declared but not located" elements.
    fn declared_element_ids(&mut self) -> PyResult<Vec<u32>> {
        elem_table::declared_element_ids(&mut self.inner).map_err(to_py_val)
    }

    /// Document identity as a dict: `revit_version`, `build`, `title`,
    /// `last_saved` (ISO 8601 UTC), `worksharing` (e.g. `"Not enabled"`),
    /// `workshared`, `username`, `central_model_path`, `last_save_path`,
    /// `document_guid`, `document_increments`, `locale`,
    /// `single_user_cloud_model`, and `properties` (every `BasicFileInfo`
    /// `Key: value` line as `{"key", "value"}`). Pass `redact=True` to
    /// scrub the user name and user paths before sharing.
    #[pyo3(signature = (redact = false))]
    fn metadata<'py>(&mut self, py: Python<'py>, redact: bool) -> PyResult<Bound<'py, PyAny>> {
        let mut m = self.inner.metadata().map_err(to_py_val)?;
        if redact {
            m.redact();
        }
        metadata_to_py(py, &m)
    }

    fn __repr__(&mut self) -> String {
        let v = self.inner.basic_file_info().ok().map(|b| b.version);
        match v {
            Some(v) => format!("RevitFile(version={v})"),
            None => "RevitFile(version=?)".into(),
        }
    }
}

/// One-shot helper: open a Revit file, run the document-level IFC
/// exporter, return the STEP string. Equivalent to
/// `rvt.RevitFile(path).write_ifc(mode, allow_partial, saved_meshes)`:
/// raises `ValueError` when a resource limit kept part of the file from being
/// read, unless `allow_partial=True`, warns where a reader stopped at its work
/// budget, and draws doors and windows from their
/// saved meshes unless `saved_meshes=False`.
#[pyfunction]
#[pyo3(signature = (path, mode = "scaffold", allow_partial = false, saved_meshes = true, phase = None))]
fn rvt_to_ifc(
    py: Python<'_>,
    path: &str,
    mode: &str,
    allow_partial: bool,
    saved_meshes: bool,
    phase: Option<&Bound<'_, PyAny>>,
) -> PyResult<String> {
    let mut rf = py.detach(|| RustRevitFile::open(path)).map_err(to_py_io)?;
    let mode = parse_export_quality_mode(mode)?;
    let phase = phase_argument(phase)?;
    write_ifc_with_quality_mode(py, &mut rf, mode, allow_partial, saved_meshes, phase)
}

/// Document identity for the file at `path` without loading the whole
/// file — only the two small identity streams are read, so it is the fast
/// path for inventories. Same dict as `RevitFile.metadata()`. Raises
/// `FileNotFoundError` / `IOError` on I/O failure and `ValueError` when
/// the file is not a readable Revit file.
#[pyfunction]
#[pyo3(signature = (path, redact = false))]
fn read_metadata<'py>(py: Python<'py>, path: &str, redact: bool) -> PyResult<Bound<'py, PyAny>> {
    let mut m = rvt::metadata::read_metadata(path).map_err(to_py_metadata_err)?;
    if redact {
        m.redact();
    }
    metadata_to_py(py, &m)
}

/// One-shot helper: open a Revit file, run the default IFC exporter,
/// and return the JSON diagnostics sidecar of the export `rvt_to_ifc`
/// writes with the same `saved_meshes`. `element_provenance` and
/// `export_decisions` are `RevitFile.export_diagnostics_json`'s.
#[pyfunction]
#[pyo3(signature = (path, saved_meshes = true, phase = None, element_provenance = false, export_decisions = false))]
fn rvt_to_ifc_diagnostics(
    py: Python<'_>,
    path: &str,
    saved_meshes: bool,
    phase: Option<&Bound<'_, PyAny>>,
    element_provenance: bool,
    export_decisions: bool,
) -> PyResult<String> {
    let mut rf = py.detach(|| RustRevitFile::open(path)).map_err(to_py_io)?;
    let phase = phase_argument(phase)?;
    let run = export_run(
        py,
        &mut rf,
        ifc::ExportQualityMode::Scaffold,
        walker::WalkerLimits::default(),
        saved_meshes,
        phase,
        element_provenance,
        export_decisions,
    )?;
    py.detach(|| serde_json::to_string(&run.diagnostics))
        .map_err(to_py_val)
}

/// Compiled Python submodule named `_rvt`. Sits under the
/// pure-Python `rvt` package in `python/`, whose `__init__.py`
/// re-exports everything here. That layout ships type stubs
/// (`__init__.pyi`) and a PEP-561 `py.typed` marker alongside the
/// extension so mypy and pyright pick them up.
#[pymodule]
fn _rvt(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyRevitFile>()?;
    m.add_function(wrap_pyfunction!(rvt_to_ifc, m)?)?;
    m.add_function(wrap_pyfunction!(rvt_to_ifc_diagnostics, m)?)?;
    m.add_function(wrap_pyfunction!(read_metadata, m)?)?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add("MVP_TYPED_CLASSES", elements::MVP_TYPED_CLASSES.to_vec())?;
    Ok(())
}
