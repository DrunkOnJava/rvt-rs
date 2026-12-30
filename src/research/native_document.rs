//! Streaming current-record extraction with structural schemas and native IDs.
use crate::ifc::element_provenance::{CopyRule, ValueSource};
use crate::le_bytes;
use crate::{
    RevitFile, compression,
    native_class_plans::{Kept, PlanCache},
    native_index::{self, Identity},
    native_parameters::{self, ObjectGraph},
    native_segments::{self, GroupSource},
    schema_registry,
};
use anyhow::{Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    sync::Arc,
};

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct ResourceBudget {
    pub max_stream_bytes: u64,
    pub max_group_bytes: usize,
    pub max_graph_values: usize,
    pub max_graph_objects: usize,
}

/// The fields to keep of a record's graph, by its root class
/// ([`Options::graph_fields`]).
pub type GraphFields = fn(&str) -> Option<&'static [&'static str]>;

#[derive(Debug, Clone)]
pub struct Options {
    pub selected_ids: BTreeSet<u64>,
    /// Records whose class is one of these are selected as well as
    /// `selected_ids`; with `selected_ids` empty, only they are.
    // Tracker: B79.
    pub selected_classes: BTreeSet<String>,
    pub channels: BTreeSet<u64>,
    pub max_group_bytes: usize,
    /// The most values a record's graph may hold. Left at [`DEFAULT_GRAPH_VALUES`] it is more
    /// for a longer record.
    pub max_graph_values: usize,
    /// The most objects, as [`Self::max_graph_values`] is.
    pub max_graph_objects: usize,
    /// When set, only records of these classes are decoded as graphs; every
    /// other selected record is emitted with its Element base prefix alone
    /// ([`Record::base`], [`crate::native_element::decode_base`]). That reads
    /// a whole file's phase fields without its graph cost (#328).
    pub graph_classes: Option<BTreeSet<String>>,
    /// The releases the caller's reader is measured on. A release outside
    /// [`FRAMED_RELEASES`] is always refused. The default is 2023 to 2027,
    /// where every reader built on these records was calibrated; a reader
    /// measured on 2015 to 2022 as well (saved parameters, the phase order:
    /// RE-280, RE-281) names [`NATIVE_RELEASES`].
    pub releases: std::ops::RangeInclusive<u32>,
    /// When set, [`extract`] reads no selected record unless one of the
    /// file's parameter definitions has a name this accepts: a reader that
    /// needs only some parameters skips the per-element pass on a file that
    /// defines none of them.
    pub definition_filter: Option<fn(&str) -> bool>,
    /// With [`Self::definition_filter`], whether [`extract`] leaves out a
    /// selected record whose body holds none of the ids of the definitions
    /// the filter accepts. It assumes that a value is saved against its
    /// definition's id itself, a whole little-endian integer in the record's
    /// body (an `Identifier`: 4 bytes from Revit 2015 to 2023, 8 from 2024),
    /// so that a record without the integer's first four bytes holds no
    /// value for the definition and is not decoded. The assumption is
    /// measured, not proven: on Autodesk's 33 sample projects of Revit 2015
    /// to 2023 every record that gave an accepted parameter held one of the
    /// ids, and the exports of every Measure model are unchanged with the
    /// filter (run 41793618569, 111 exports). For a reader that takes
    /// nothing but accepted parameters from the records it selects: not one
    /// that takes values from the records a record names (its type's),
    /// unless they are selected the same way. Off by default (#1237: on a
    /// Revit 2015 to 2023 project the parameters named for a property are on
    /// a handful of the thousands of records the read decoded).
    pub filtered_parameters_only: bool,
    /// Whether each [`Record`] carries what is derived from it beyond its
    /// graph and saved metadata: [`RecordSource::body_sha256`], the default
    /// IFC GUID and the effective IFC parameter. A record read without them
    /// has an empty digest and `None` for the rest, as an element base record
    /// does. Off by default: no reader of the export path uses them, and
    /// deriving them for every record was part of 0.12.0's slower native
    /// passes (#1237). A caller that dumps records with their provenance, as
    /// `native_saved_scene` does, turns it on.
    pub record_extras: bool,
    /// Whether each [`Record`] carries its body bytes ([`Record::body`]). Off
    /// by default: a probe that decodes a body under another reading of the
    /// schema (RE-325) turns it on.
    pub keep_body: bool,
    /// The name of the reader, where it takes a body, profile or outline from
    /// the records it selects: each selected record's partition and offset are
    /// then noted on the handle as a [`CopyRule::Native`] value source of its
    /// element (#1360), while the handle records them. `None` notes nothing.
    pub value_source: Option<&'static str>,
    /// Whether a history whose root holds deferred `Episode` pointers is read
    /// ([`native_index::creation_episodes_with_deferred`], RE-342). Off by
    /// default and set by no reader of the export path: with it off such a
    /// file fails the whole preamble as it always has (every phase, parameter
    /// and routing reader refuses it). Only the research probe of
    /// RE-342, which reads saved graphics on a file of Revit 2015 to 2022 with
    /// [`Self::releases`] widened, turns it on.
    pub deferred_history_episodes: bool,
    /// For a record whose root class this names, the fields of its graph's
    /// objects that are kept: those whose key (a bare field name, or
    /// `Declaring::name` where the class chain declares it more than once) is
    /// in the list, and no other ([`native_parameters::decode_graph_projected`]).
    /// The record is read and checked as a full one is, so it is refused for
    /// the same reasons, but the values of the fields left out are never built.
    /// The list names `m_id` as well, which the check of a record against its
    /// identity reads. A projected record has no [`Record::saved_metadata`],
    /// which is made from the whole graph. A class the function gives `None`
    /// for, and any record with no function here, keeps every field. For a
    /// reader that takes only those fields from the records of those classes
    /// (#1335): the list is a `pub const` beside the one function that reads
    /// the projected graph (`wall_facts`, `Registry::ingest_binding_context`),
    /// so that a field read is added to the list where it is read. The
    /// definitions pass, which [`extract`] makes first, sets its own function
    /// whatever this is.
    pub graph_fields: Option<GraphFields>,
    /// Walk each partition's stored segments, inflating each as it is met,
    /// instead of taking its members from the handle's inflated copy
    /// ([`RevitFile::inflated_partition`]), which the handle then never holds
    /// for this read. The saved-graphics pass walks the same partitions once
    /// for each batch of owners, and the copies it would keep are 36% to 43% of
    /// the peak resident memory of the largest files at that stage (#1694); a
    /// walk without them inflates each partition it visits again, and finds the
    /// same records. Where the handle has a record index of the read's channel,
    /// it inflates only the groups of each partition that hold a record the
    /// read selects, a copy of it included: on the largest files one partition
    /// holds nearly every group, so the index alone leaves nothing to skip
    /// (#1694). A group it skips is never inflated, so neither its members'
    /// inflation nor the group budget is checked here: the read that recorded
    /// the index inflated and walked every group. Off by default: the other
    /// readers share the copy.
    pub uncached_partitions: bool,
    /// Whether a read that finds no record index for its channel builds one and
    /// keeps it on the handle for the reads that follow (#1032). On by default:
    /// the saved-graphics pass reads a file in many batches, and each later
    /// batch inflates only the groups that hold its records. A reader that
    /// reads a file once turns it off: the index costs 48 bytes for each record
    /// of the file, held to the end of the export, where the walk that builds
    /// it is the walk the read makes anyway (#1977). A read with it off leaves
    /// the handle as it found it; one that finds an index uses it either way.
    pub index_records: bool,
}
/// The default [`Options::max_group_bytes`]: one reassembled continuation
/// group's bytes.
pub const DEFAULT_MAX_GROUP_BYTES: usize = 256 * 1024 * 1024;

/// The default [`Options::max_graph_values`] and [`Options::max_graph_objects`].
pub const DEFAULT_GRAPH_VALUES: usize = 100_000;

/// The most values, and the most objects, of one record under the default budget (RE-561).
const LARGE_GRAPH_VALUES: usize = 1_000_000;

/// The value or object budget of a record of `bytes` bytes. One that a reader sets is kept. The
/// default grows with the record, by one for each byte, so that a record is read whole whose
/// history of cuts is long (RE-561), while a short one made of empty containers can't take a
/// reader further than before.
fn graph_budget(requested: usize, bytes: usize) -> usize {
    if requested == DEFAULT_GRAPH_VALUES {
        requested.max(bytes.min(LARGE_GRAPH_VALUES))
    } else {
        requested
    }
}

/// The group budget a read of `file` takes for `requested`. The default
/// follows the file's inflate limit, so `--large-model`, which raises the
/// limit, raises the budget with it: a group is part of a partition the read
/// has inflated, so it is never larger. A budget a caller sets is kept
/// (#1247: a 438 MB project's group stopped every native read with
/// `--large-model` at 256 MiB).
pub(crate) fn group_budget(file: &RevitFile, requested: usize) -> usize {
    if requested == DEFAULT_MAX_GROUP_BYTES {
        requested.max(file.limits().inflate_limits.max_output_bytes)
    } else {
        requested
    }
}

/// The group budget of one partition's walk: `budget` ([`group_budget`]),
/// but no more than the partition's inflated bytes where the handle holds
/// them, since a group is part of them, and never below `requested`. Where
/// they are not held, `requested`.
pub(crate) fn partition_budget(
    budget: usize,
    requested: usize,
    inflated: Option<&compression::InflatedStream>,
) -> usize {
    match inflated {
        Some(stream) => budget.min(stream.bytes().len().max(requested)),
        None => requested,
    }
}

/// The handle's inflated copy of partition `name` for a walk, unless the
/// read walks the stored segments ([`Options::uncached_partitions`]) or the
/// partition does not inflate (then the walk inflates what it can).
fn shared_inflated(
    file: &mut RevitFile,
    name: &str,
    options: &Options,
) -> Option<Arc<compression::InflatedStream>> {
    if options.uncached_partitions {
        return None;
    }
    file.inflated_partition(name).ok()
}

/// The group budget of one walk. Without the handle's copy the walk does not
/// know the partition's inflated size, and a group is never larger than it,
/// so the read's whole budget stands where [`partition_budget`] would narrow it.
fn walk_budget(
    max_group_bytes: usize,
    options: &Options,
    inflated: Option<&compression::InflatedStream>,
) -> usize {
    if options.uncached_partitions {
        max_group_bytes
    } else {
        partition_budget(max_group_bytes, options.max_group_bytes, inflated)
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            selected_ids: BTreeSet::new(),
            selected_classes: BTreeSet::new(),
            channels: BTreeSet::from([102]),
            max_group_bytes: DEFAULT_MAX_GROUP_BYTES,
            max_graph_values: DEFAULT_GRAPH_VALUES,
            max_graph_objects: DEFAULT_GRAPH_VALUES,
            graph_classes: None,
            releases: 2023..=2027,
            definition_filter: None,
            filtered_parameters_only: false,
            record_extras: false,
            keep_body: false,
            value_source: None,
            deferred_history_episodes: false,
            graph_fields: None,
            uncached_partitions: false,
            index_records: true,
        }
    }
}

/// The ids of parameter definitions to find in record bodies
/// ([`Options::filtered_parameters_only`]): each id's low 32 bits, which
/// are the first four bytes of its integer in a record whatever its width.
struct IdNeedles {
    /// A bit for each low 16 bits of an id, to rule most positions out
    /// before the set is asked.
    low: Vec<u64>,
    ids: BTreeSet<u32>,
}

impl IdNeedles {
    /// The word and bit of `low` that `value`'s low 16 bits select.
    fn slot(value: u32) -> (usize, u64) {
        let bit = (value & 0xffff) as usize;
        (bit / 64, 1u64 << (bit % 64))
    }

    fn new(ids: impl IntoIterator<Item = i64>) -> Self {
        let ids: BTreeSet<u32> = ids.into_iter().map(|id| id as u32).collect();
        let mut low = vec![0u64; 1024];
        for &id in &ids {
            let (word, bit) = Self::slot(id);
            low[word] |= bit;
        }
        Self { low, ids }
    }

    /// Whether any of the ids' four bytes is anywhere in `body`.
    fn occur_in(&self, body: &[u8]) -> bool {
        body.windows(4).any(|window| {
            let value = u32::from_le_bytes([window[0], window[1], window[2], window[3]]);
            let (word, bit) = Self::slot(value);
            self.low[word] & bit != 0 && self.ids.contains(&value)
        })
    }
}
#[derive(Debug, Serialize)]
pub struct Record {
    pub identity: Identity,
    pub derived_default_ifc_guid: Option<String>,
    pub derived_identifier_diagnostic: Option<String>,
    pub effective_ifc_parameter: Option<crate::native_metadata::EffectiveIfcParameter>,
    pub effective_ifc_parameter_diagnostic: Option<String>,
    pub channel: u64,
    pub class_name: Option<String>,
    pub status: String,
    pub diagnostic: Option<String>,
    pub source: RecordSource,
    pub graph: Option<ObjectGraph>,
    pub saved_metadata: Option<crate::native_metadata::SavedMetadata>,
    pub metadata_diagnostic: Option<String>,
    /// The record's Element base prefix, where [`Options::graph_classes`]
    /// left its graph undecoded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<crate::native_element::ElementBase>,
    /// The record's body bytes, where [`Options::keep_body`] asks for them.
    #[serde(skip_serializing)]
    pub body: Option<Vec<u8>>,
}
#[derive(Debug, Serialize)]
pub struct RecordSource {
    pub stream: String,
    pub group: GroupSource,
    pub group_record_offset: usize,
    pub body_bytes: usize,
    pub body_sha256: String,
}
#[derive(Debug, Default, Serialize)]
pub struct ClassCoverage {
    pub records: usize,
    pub complete_graphs: usize,
    pub unsupported_graphs: usize,
    pub body_bytes: u64,
    pub complete_graph_body_bytes: u64,
    pub diagnostics: BTreeMap<String, usize>,
}
#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub budgets: ResourceBudget,
    pub global_streams: BTreeMap<String, StreamEnvelope>,
    pub extensible_storage_catalog: Option<crate::native_extensible_storage::Catalog>,
    pub extensible_storage_catalog_source: Option<serde_json::Value>,
    pub extensible_storage_catalog_diagnostic: Option<String>,
    pub classes: BTreeMap<String, ClassCoverage>,
    pub revit_version: u32,
    pub schema_sha256: String,
    pub indexed_elements: usize,
    pub graveyard_records: usize,
    pub selected_indexed_elements: usize,
    pub complete_document_geometry: bool,
    pub serialized_values_not_evaluated: bool,
    pub emitted_records: usize,
    pub complete_graph_records: usize,
    pub unsupported_graph_records: usize,
    pub refused_graph_ids: Vec<u64>,
    pub refused_graph_classes: BTreeMap<String, usize>,
    pub max_graph_values_observed: usize,
    pub max_graph_objects_observed: usize,
    pub projected_metadata_records: usize,
    pub unsupported_metadata_records: usize,
    pub skipped_embedded_content_groups: usize,
    pub skipped_historical_records: usize,
    /// Records emitted from the latest partition holding the element's
    /// records because the partition its stored revision routes to holds
    /// none of them (RE-145, #548).
    pub current_records_outside_route: usize,
    /// Partitions over the file's stream limit, not read (#1075).
    pub unread_partitions: BTreeSet<u32>,
    /// Selected elements with a copy in a partition that was read whose
    /// current record may be in one of [`Self::unread_partitions`]: left out,
    /// not read from that older copy. An element whose only copy is in an
    /// unread partition is in [`Self::selected_ids_without_records`].
    pub routed_to_unread_partitions: BTreeSet<u64>,
    pub requested_ids_absent_from_index: Vec<u64>,
    pub selected_ids_without_records: Vec<u64>,
    pub partitions: BTreeMap<String, native_segments::Statistics>,
    pub parameter_definitions: BTreeMap<i64, crate::native_parameter_definitions::Definition>,
    pub definition_diagnostics: BTreeMap<u64, String>,
    pub unit_formats: BTreeMap<String, crate::graph_value::Fv>,
    pub builtin_catalog_provenance: Option<crate::graph_value::Fv>,
    pub parameter_binding_context: serde_json::Value,
}
/// Integrity-checked member boundaries. The suffix is retained as opaque storage
/// evidence; its meaning and checksum algorithm are not yet decoded.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StreamEnvelope {
    pub prepared_bytes: usize,
    pub member_offset: usize,
    pub member_bytes: usize,
    pub opaque_suffix_bytes: usize,
    pub opaque_suffix_sha256: String,
    pub suffix_interpreted: bool,
}
/// `bytes` as lowercase hex, two digits a byte: `format!("{byte:02x}")` for
/// each, without a `String` for every one (#1237).
pub(crate) fn lower_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut hex = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        hex.push(char::from(DIGITS[usize::from(byte >> 4)]));
        hex.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    hex
}
fn decode_single(prepared: &[u8], offset: usize) -> Result<(Vec<u8>, StreamEnvelope)> {
    let compressed = prepared
        .get(offset..)
        .ok_or_else(|| anyhow::anyhow!("truncated native stream prefix"))?;
    let mut decoder = flate2::bufread::GzDecoder::new(compressed);
    let mut bytes = Vec::new();
    (&mut decoder)
        .take(256 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 256 * 1024 * 1024,
        "native stream inflate budget exceeded"
    );
    let suffix = *decoder.get_ref();
    ensure!(
        suffix.len() <= crate::stream_layout::UNIT_LEN,
        "native stream opaque suffix exceeds one storage page"
    );
    Ok((
        bytes,
        StreamEnvelope {
            prepared_bytes: prepared.len(),
            member_offset: offset,
            member_bytes: compressed.len() - suffix.len(),
            opaque_suffix_bytes: suffix.len(),
            opaque_suffix_sha256: lower_hex(&Sha256::digest(suffix)),
            suffix_interpreted: suffix.is_empty(),
        },
    ))
}

/// [`read_partition`], held with `inflated`, the handle's inflated copy of
/// the stream, where there is one ([`compression::InflatedStream::prepared`]):
/// each walk of an export read and stripped the same stored stream again, a
/// tenth of a Scaffold export of the seven Snowdon Towers samples (55.5 s
/// against 50.6). It is held from the first walk, not from the inflate, so
/// the scans before it, which read only the inflated bytes, run without it
/// and the export peaks no higher.
fn held_or_read_partition<'a>(
    file: &mut RevitFile,
    name: &str,
    inflated: Option<&'a compression::InflatedStream>,
) -> Result<Option<std::borrow::Cow<'a, [u8]>>> {
    let Some(inflated) = inflated else {
        return Ok(read_partition(file, name)?.map(std::borrow::Cow::Owned));
    };
    if let Some(held) = inflated.prepared() {
        return Ok(Some(std::borrow::Cow::Borrowed(held)));
    }
    let Some(read) = read_partition(file, name)? else {
        return Ok(None);
    };
    file.count_held_partition_bytes(read.len());
    Ok(Some(std::borrow::Cow::Borrowed(
        inflated.hold_prepared(read),
    )))
}

/// Partition `name`'s stored bytes without the blocks between its data
/// ([`compression::prepare_stream_for_inflate`]), under the file's own stream
/// limit ([`crate::reader::OpenLimits::max_stream_bytes`], which
/// `--large-model` raises). `None` when it is over the limit, or cut short in the
/// file: [`RevitFile::read_stream`] names it in [`RevitFile::unread_streams`], and
/// the rest of the file is still read (#1075).
fn read_partition(file: &mut RevitFile, name: &str) -> Result<Option<Vec<u8>>> {
    match file.read_prepared_stream(name) {
        Ok(prepared) => Ok(Some(prepared)),
        Err(crate::Error::TooLarge { .. } | crate::Error::StreamCutShort { .. }) => Ok(None),
        Err(err) => Err(err.into()),
    }
}
/// Read one CRC/ISIZE-validated member. Callers needing storage coverage should
/// use `extract`, whose summary records the uninterpreted suffix explicitly.
pub fn read_single(file: &mut RevitFile, name: &str) -> Result<Vec<u8>> {
    Ok(read_single_envelope(file, name)?.0)
}
fn read_single_envelope(file: &mut RevitFile, name: &str) -> Result<(Vec<u8>, StreamEnvelope)> {
    let stored = file.read_stream(name)?;
    let prepared = compression::prepare_stream_for_inflate(name, &stored);
    decode_single(&prepared, if name == "Formats/Latest" { 0 } else { 8 })
}
/// What every native extraction reads before the partitions: the global
/// streams' envelopes, the schema, the element index, the storage increments
/// and the extensible storage catalog, read once per file
/// ([`RevitFile::native_preamble`]).
pub(crate) struct Preamble {
    global_streams: BTreeMap<String, StreamEnvelope>,
    registry: schema_registry::Registry,
    index: native_index::ProjectIndex,
    increments: Vec<native_index::Increment>,
    es_catalog:
        std::result::Result<(crate::native_extensible_storage::Catalog, serde_json::Value), String>,
    /// How each class's objects are decoded, for every pass over the file's records.
    plans: PlanCache,
}
/// Every class name the file's embedded schema declares, in the schema's
/// own order. A reader that selects records by class name (the views reader
/// takes every `DBView*`) asks the file rather than carrying a list that can
/// fall behind a release.
pub(crate) fn class_names(file: &mut RevitFile) -> Result<Vec<String>> {
    let registry = schema_registry::parse(&read_single(file, "Formats/Latest")?)?;
    Ok(registry
        .classes
        .iter()
        .map(|class| class.name.clone())
        .collect())
}

/// The preamble of `file` and the number of deferred history episode pointers
/// it read. With `deferred` unset (every reader of the export path) a history
/// that holds any fails the preamble, whatever the phase, parameter and
/// routing readers built on it; with it set (the research route of RE-342,
/// [`Options::deferred_history_episodes`]) the pointers are read.
pub(crate) fn read_preamble(file: &mut RevitFile, deferred: bool) -> Result<(Preamble, usize)> {
    let release = file.layout_release()?;
    let mut global_streams = BTreeMap::new();
    let mut read = |name: &str| -> Result<Vec<u8>> {
        let (bytes, envelope) = read_single_envelope(file, name)?;
        global_streams.insert(name.to_string(), envelope);
        Ok(bytes)
    };
    let registry = schema_registry::parse(&read("Formats/Latest")?)?;
    let history = read("Global/History")?;
    let (episodes, deferred_pointers) = if deferred {
        native_index::creation_episodes_with_deferred(&history, &registry)?
    } else {
        (native_index::creation_episodes(&history, &registry)?, 0)
    };
    let index = native_index::parse(&read("Global/ElemTable")?, &registry, &episodes, release)?;
    let increments =
        native_index::storage_increments(&read("Global/DocumentIncrementTable")?, &registry)?;
    let es_catalog = read("Global/Latest")
        .and_then(|bytes| crate::native_es_catalog::decode(&bytes, &registry))
        .map_err(|error| format!("{error:#}"));
    let plans = PlanCache::new(&registry);
    Ok((
        Preamble {
            global_streams,
            registry,
            index,
            increments,
            es_catalog,
            plans,
        },
        deferred_pointers,
    ))
}
/// The partition each of `ids` routes to by its stored revision
/// (`native_index::route_episode`), the partition [`extract`] reads its
/// current record from wherever that partition holds one (RE-145, #548). An
/// id the element index does not hold, or whose revision does not route, is
/// left out.
pub(crate) fn routed_partitions(
    file: &mut RevitFile,
    ids: &BTreeSet<u64>,
) -> Result<BTreeMap<u64, u32>> {
    let preamble = file.native_preamble(false)?;
    let present: BTreeSet<u32> = file
        .stream_names()
        .iter()
        .filter_map(|name| name.strip_prefix("Partitions/")?.parse().ok())
        .collect();
    Ok(ids
        .iter()
        .filter_map(|id| {
            let identity = preamble.index.identities.get(id)?;
            native_index::route_episode(identity.stored_revision, &preamble.increments, &present)
                .ok()
                .map(|partition| (*id, partition))
        })
        .collect())
}

/// For each id of `holders`, which maps an element to the partitions that
/// hold a copy of its data, the partition whose copy is current: the one its
/// stored revision routes to where that holds a copy, else the latest that
/// does, as [`extract`] reads records (RE-145, RE-216). An id the element
/// index does not route is left out, and so is one that routes to a partition
/// over the file's stream limit, whose copy was not read (#1075).
pub fn current_partitions(
    file: &mut RevitFile,
    holders: &BTreeMap<u32, BTreeSet<u32>>,
) -> BTreeMap<u32, u32> {
    if holders.is_empty() {
        return BTreeMap::new();
    }
    let ids: BTreeSet<u64> = holders.keys().map(|&id| u64::from(id)).collect();
    let routed = routed_partitions(file, &ids).unwrap_or_default();
    let limit = file.limits().max_stream_bytes;
    let unread: BTreeSet<u32> = file
        .stream_names()
        .iter()
        .filter(|name| file.stream_size(name).is_some_and(|size| size > limit))
        .filter_map(|name| name.strip_prefix("Partitions/")?.parse().ok())
        .collect();
    holders
        .iter()
        .filter_map(|(&id, held)| {
            let routed = *routed.get(&u64::from(id))?;
            if unread.contains(&routed) {
                return None;
            }
            let current = if held.contains(&routed) {
                routed
            } else {
                let latest = *held.last()?;
                if unread.iter().any(|&partition| partition > latest) {
                    return None;
                }
                latest
            };
            Some((id, current))
        })
        .collect()
}

/// Extract selected current indexed records. Unsupported individual object
/// graphs produce explicit records and do not discard other decoded owners.
/// Framing, identity and routing errors abort instead of choosing a candidate.
#[track_caller]
pub fn extract(
    file: &mut RevitFile,
    options: &Options,
    emit: impl FnMut(Record) -> Result<()>,
) -> Result<Summary> {
    let caller = std::panic::Location::caller();
    let pass = definition_pass(file, options, caller)?;
    // Started after the definitions, whose walk notes its own time when it
    // makes them: one walk is counted once.
    let started = recording().then(std::time::Instant::now);
    let definitions = &pass.registry;
    let defined = options.definition_filter.is_none_or(|accepts| {
        definitions
            .definitions
            .values()
            .map(|definition| definition.caption.as_str())
            .chain(
                definitions
                    .builtin_definitions
                    .values()
                    .map(|definition| definition.caption.as_str()),
            )
            .any(accepts)
    });
    let mut nothing = options.clone();
    if !defined {
        // Both selections empty would select every record: select the one
        // class no record has instead, so nothing is read.
        nothing.selected_ids.clear();
        nothing.selected_classes = BTreeSet::from([String::new()]);
    }
    let needles = options
        .definition_filter
        .filter(|_| options.filtered_parameters_only)
        .map(|accepts| {
            IdNeedles::new(
                definitions
                    .definitions
                    .values()
                    .filter(|definition| accepts(&definition.caption))
                    .map(|definition| definition.parameter_id)
                    .chain(
                        definitions
                            .builtin_definitions
                            .values()
                            .filter(|definition| accepts(&definition.caption))
                            .map(|definition| definition.parameter_id),
                    ),
            )
        });
    let mut summary = extract_records(
        file,
        &nothing,
        false,
        Some(definitions),
        needles.as_ref(),
        std::convert::identity,
        emit,
    )?;
    note_walk("extract", caller, &nothing, &summary, started);
    summary.parameter_binding_context = serde_json::json!({
        "bindings": definitions.bindings,
        "family_categories": definitions.family_categories,
        "symbol_families": definitions.symbol_families,
    });
    summary.parameter_definitions = definitions.definitions.clone();
    summary.unit_formats = definitions.unit_formats.clone();
    summary.builtin_catalog_provenance = definitions.builtin_catalog_provenance.clone();
    summary.definition_diagnostics = pass.diagnostics.clone();
    Ok(summary)
}

/// The captions of the file's parameter definitions that `accepts`, from the
/// handle's [`DefinitionPass`] for `options` (read if it has none, and kept
/// for the [`extract`] that follows).
#[track_caller]
pub(crate) fn definition_captions(
    file: &mut RevitFile,
    options: &Options,
    accepts: fn(&str) -> bool,
) -> Result<Vec<String>> {
    let pass = definition_pass(file, options, std::panic::Location::caller())?;
    Ok(pass
        .registry
        .definitions
        .values()
        .map(|definition| definition.caption.as_str())
        .chain(
            pass.registry
                .builtin_definitions
                .values()
                .map(|definition| definition.caption.as_str()),
        )
        .filter(|caption| accepts(caption))
        .map(str::to_string)
        .collect())
}

/// What [`extract`]'s first pass reads: the file's parameter definitions,
/// units and bindings, and why any definition owner did not decode. Every
/// call with the same budgets reads the same, so the handle keeps it
/// (#1237: an export of a Revit 2015 to 2023 file made the pass twice, for
/// its named parameters and its storeys, 0.4 s to 0.9 s each).
pub(crate) struct DefinitionPass {
    registry: crate::native_parameter_definitions::Registry,
    diagnostics: BTreeMap<u64, String>,
    /// What each `UnitsElem` it decoded gives the project's display units, in
    /// walk order ([`crate::native_project_units::units_of`]): the pass decodes
    /// every one a read of the units with the same budgets would (#1816).
    units: Vec<UnitsOutcome>,
}

/// One `UnitsElem`'s [`crate::native_project_units::units_of`], its error
/// kept as the text `{:#}` gives.
pub(crate) type UnitsOutcome =
    std::result::Result<(bool, Option<crate::native_project_units::ProjectUnits>), String>;

/// The [`Options`] a [`DefinitionPass`] depends on: its budgets, graph
/// classes, releases and whether deferred history episodes are read (it sets
/// the channel and clears the selections).
pub(crate) type DefinitionKey = (
    usize,
    usize,
    usize,
    Option<BTreeSet<String>>,
    std::ops::RangeInclusive<u32>,
    bool,
);

/// The [`DefinitionKey`] of `options`.
fn definition_key(options: &Options) -> DefinitionKey {
    // Every field is named, so a new one has to be put in the key or left out
    // of it on purpose: the selections and channel are the pass's own, and
    // the filter applies after it.
    let Options {
        selected_ids: _,
        selected_classes: _,
        channels: _,
        max_group_bytes,
        max_graph_values,
        max_graph_objects,
        graph_classes,
        releases,
        definition_filter: _,
        filtered_parameters_only: _,
        record_extras: _,
        keep_body: _,
        value_source: _,
        deferred_history_episodes,
        graph_fields: _,
        uncached_partitions: _,
        index_records: _,
    } = options;
    (
        *max_group_bytes,
        *max_graph_values,
        *max_graph_objects,
        graph_classes.clone(),
        releases.clone(),
        *deferred_history_episodes,
    )
}

/// The `UnitsElem` outcomes of the [`DefinitionPass`] the handle holds for
/// `options`, without reading one where it holds none: a read of the units
/// alone costs less than the pass (#1816).
#[track_caller]
pub(crate) fn held_definition_units(
    file: &RevitFile,
    options: &Options,
) -> Option<Vec<UnitsOutcome>> {
    let pass = file.native_definitions(&definition_key(options))?;
    // A read the held pass answers makes no pass of its own; the ledger
    // still names it, so its account of who reads the definitions is whole.
    note_event("definitions held", std::panic::Location::caller());
    Some(pass.units.clone())
}

/// The handle's [`DefinitionPass`] for `options`, read if it has none.
fn definition_pass(
    file: &mut RevitFile,
    options: &Options,
    caller: &'static std::panic::Location<'static>,
) -> Result<Arc<DefinitionPass>> {
    let key = definition_key(options);
    if let Some(cached) = file.native_definitions(&key) {
        note_event("definitions held", caller);
        return Ok(cached);
    }
    if file.holds_native_definitions() {
        // Another key's pass is held, and the one slot is about to take this one.
        note_event("definitions replaced", caller);
    }
    let started = recording().then(std::time::Instant::now);
    // Definition owners may follow their users physically. A bounded first pass
    // decodes only schema-declared definition owners; selected output still streams.
    let mut definitions = crate::native_parameter_definitions::Registry::default();
    let mut diagnostics = BTreeMap::new();
    let mut units = Vec::new();
    let mut project_information = Vec::new();
    let mut definition_options = options.clone();
    definition_options.selected_ids.clear();
    definition_options.selected_classes.clear();
    definition_options.channels = BTreeSet::from([102]);
    definition_options.record_extras = false;
    definition_options.keep_body = false;
    definition_options.value_source = None;
    // Whatever the caller's `graph_fields` was: the pass reads a `Family` and
    // a `FamilySymbol` only through `ingest_binding_context`, and builds the
    // fields it lists (#1335).
    definition_options.graph_fields =
        Some(crate::native_parameter_definitions::binding_context_fields);
    let definition_summary = extract_records(
        file,
        &definition_options,
        true,
        None,
        None,
        std::convert::identity,
        |record: Record| {
            if record.class_name.as_deref() == Some(crate::native_project_information::CLASS) {
                let read = record.graph.as_ref();
                project_information.push(read.and_then(crate::native_project_information::texts));
                return Ok(());
            }
            let result = match record.graph.as_ref() {
                Some(graph)
                    if graph
                        .objects
                        .first()
                        .is_some_and(|root| root.class_name == "UnitsElem") =>
                {
                    units.push(
                        crate::native_project_units::units_of(
                            &graph.objects[0],
                            record.identity.element_id,
                        )
                        .map_err(|error| format!("{error:#}")),
                    );
                    definitions.ingest_units(graph)
                }
                Some(graph)
                    if graph.objects.first().is_some_and(|root| {
                        matches!(
                            root.class_name.as_str(),
                            "ParamBinding" | "Family" | "FamilySymbol"
                        )
                    }) =>
                {
                    definitions.ingest_binding_context(graph)
                }
                Some(graph) => {
                    crate::native_parameter_definitions::project(graph).and_then(|definition| {
                        match definition {
                            Some(definition) => definitions.insert(definition),
                            None => Err(anyhow::anyhow!(
                                "definition owner has no nonnull definition"
                            )),
                        }
                    })
                }
                None => Err(anyhow::anyhow!(
                    record
                        .diagnostic
                        .unwrap_or_else(|| "unsupported definition graph".into())
                )),
            };
            if let Err(error) = result {
                diagnostics.insert(record.identity.element_id, error.to_string());
            }
            Ok(())
        },
    )?;
    note_walk(
        "definitions made",
        caller,
        &definition_options,
        &definition_summary,
        started,
    );
    // An export asks for it long after it has let the pass go, so the handle keeps it apart.
    if let [Some(read)] = project_information.as_slice() {
        file.remember_project_information(read);
    }
    definitions.enable_builtin_catalog(&definition_summary.schema_sha256)?;
    definitions.seal_bindings();
    let pass = Arc::new(DefinitionPass {
        registry: definitions,
        diagnostics,
        units,
    });
    file.remember_native_definitions(key, Arc::clone(&pass));
    Ok(pass)
}
/// Every current or historical record of every partition in one channel
/// (#1032): its channel, ElementId, partition and the class tag its body opens
/// with. The first pass that reads that channel alone, with the default group
/// budget and every partition read, records it while it walks every
/// partition for its own records, whatever it selects, and the handle keeps
/// it, one for each channel. Every later such pass of the
/// channel finds the partitions holding its selected records from it, rather
/// than walking every partition for them, and walks only those partitions.
/// Channel 102 holds the elements' records and 103 their saved graphics
/// (#1694).
#[derive(Debug)]
pub struct RecordIndex {
    records: Vec<IndexedRecord>,
    /// Where the group of each record of `records`, in the same order, starts
    /// in its partition's stored bytes ([`GroupSource::first_marker_offset`]):
    /// a walk that inflates the partition again inflates only the groups that
    /// hold the records it reads ([`Options::uncached_partitions`], #1694).
    group_starts: Vec<usize>,
}

thread_local! {
    static WALK_INFLATED_BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The bytes the native record walks of this thread have inflated
/// themselves since it started, rather than taken from the handle's inflated
/// copies ([`Options::uncached_partitions`]): what the saved-graphics pass
/// inflates, for a probe that sets it beside the file's inflated bytes (#1694).
pub fn walk_inflated_bytes() -> u64 {
    WALK_INFLATED_BYTES.with(std::cell::Cell::get)
}

/// Counts a walk's [`native_segments::Statistics::inflated_bytes`] in [`walk_inflated_bytes`]
/// where it walked without the handle's copy.
fn count_walk(inflated: Option<&compression::InflatedStream>, stats: &native_segments::Statistics) {
    if inflated.is_none() {
        WALK_INFLATED_BYTES
            .with(|total| total.set(total.get().saturating_add(stats.inflated_bytes)));
    }
}

/// One native pass, or one use of the handle's definitions pass, as
/// [`record_passes`] keeps them: what a probe needs to see what an export
/// reads and where it reads it again (#1694, #1816 and #1824 each needed a
/// counter of their own).
#[derive(Debug, Clone)]
pub struct PassEntry {
    /// `extract`, `extract_graphs`, `definitions made`, `definitions held`,
    /// `definitions replaced` (another key's pass gave way) or `definitions
    /// dropped` ([`RevitFile`] let it go).
    pub kind: &'static str,
    /// Where the pass was asked for: the caller of [`extract`],
    /// [`extract_graphs`] or the definitions pass's reader.
    pub caller: &'static std::panic::Location<'static>,
    pub value_source: Option<&'static str>,
    pub channels: Vec<u64>,
    pub selected_ids: usize,
    pub selected_classes: Vec<String>,
    /// A hash of the channels, ids and classes selected: two walks with the
    /// same one read the same records.
    pub selection: u64,
    pub uncached: bool,
    /// Partitions the walk visited, and the bytes it inflated itself.
    pub partitions: usize,
    pub inflated_bytes: u64,
    pub emitted: usize,
    pub micros: u128,
}

thread_local! {
    static PASSES: std::cell::RefCell<Option<Vec<PassEntry>>> =
        const { std::cell::RefCell::new(None) };
}

/// Start keeping this thread's passes ([`PassEntry`]), from none. Off until
/// called, so an export keeps nothing and reads no clock unless a probe asks.
pub fn record_passes() {
    PASSES.with(|passes| *passes.borrow_mut() = Some(Vec::new()));
}

/// The passes kept since [`record_passes`], in order; keeping stops.
pub fn take_passes() -> Vec<PassEntry> {
    PASSES.with(|passes| passes.borrow_mut().take().unwrap_or_default())
}

fn recording() -> bool {
    PASSES.with(|passes| passes.borrow().is_some())
}

fn note(entry: impl FnOnce() -> PassEntry) {
    PASSES.with(|passes| {
        if let Some(passes) = passes.borrow_mut().as_mut() {
            passes.push(entry());
        }
    });
}

/// A use of the definitions pass that walks nothing.
pub(crate) fn note_event(kind: &'static str, caller: &'static std::panic::Location<'static>) {
    note(|| PassEntry {
        kind,
        caller,
        value_source: None,
        channels: Vec::new(),
        selected_ids: 0,
        selected_classes: Vec::new(),
        selection: 0,
        uncached: false,
        partitions: 0,
        inflated_bytes: 0,
        emitted: 0,
        micros: 0,
    });
}

fn note_walk(
    kind: &'static str,
    caller: &'static std::panic::Location<'static>,
    options: &Options,
    summary: &Summary,
    started: Option<std::time::Instant>,
) {
    let Some(started) = started else {
        return;
    };
    note(|| PassEntry {
        kind,
        caller,
        value_source: options.value_source,
        channels: options.channels.iter().copied().collect(),
        selected_ids: options.selected_ids.len(),
        selected_classes: options.selected_classes.iter().cloned().collect(),
        selection: {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (
                &options.channels,
                &options.selected_ids,
                &options.selected_classes,
            )
                .hash(&mut hasher);
            hasher.finish()
        },
        uncached: options.uncached_partitions,
        partitions: summary.partitions.len(),
        inflated_bytes: summary
            .partitions
            .values()
            .map(|stats| stats.inflated_bytes)
            .sum(),
        emitted: summary.emitted_records,
        micros: started.elapsed().as_micros(),
    });
}

/// One record of a [`RecordIndex`]: its channel, ElementId, partition, the
/// class tag its body opens with and where its header starts in the
/// partition's inflated bytes (#1325), where the record's group is those bytes
/// ([`native_segments::GroupSource::inflated_offset`]).
pub(crate) type IndexedRecord = (u64, u64, u32, Option<u16>, Option<usize>);

impl RecordIndex {
    /// Every record of the index, in the order the partitions were walked.
    pub(crate) fn records(&self) -> &[IndexedRecord] {
        &self.records
    }
}

/// Extract selected current indexed records' object graphs without the
/// parameter-definition pass [`extract`] makes over every definition owner
/// first, for callers that read objects' fields rather than saved parameter
/// values. A record has no saved metadata: reading it was a third of a graph's
/// decode, and no such caller used it (#1829).
// Tracker: B80.
#[track_caller]
pub fn extract_graphs(
    file: &mut RevitFile,
    options: &Options,
    emit: impl FnMut(Record) -> Result<()>,
) -> Result<Summary> {
    read_graphs(file, options, std::convert::identity, emit)
}

/// As [`extract_graphs`], for a caller that takes little of each record: `read` makes that on
/// the thread that decoded it, where the rest of it is let go of, and `take` is given what it
/// makes in the records' order.
#[track_caller]
pub fn read_graphs<T: Send>(
    file: &mut RevitFile,
    options: &Options,
    read: impl Fn(Record) -> T + Sync,
    take: impl FnMut(T) -> Result<()>,
) -> Result<Summary> {
    let caller = std::panic::Location::caller();
    let started = recording().then(std::time::Instant::now);
    let summary = extract_records(file, options, false, None, None, read, take)?;
    note_walk("extract_graphs", caller, options, &summary, started);
    Ok(summary)
}

/// As [`extract_graphs`], for a caller that only looks at each record: `visit` is lent it, and
/// what's been looked at is let go of on every core, which on one took up to a tenth of an
/// export.
#[track_caller]
pub fn visit_graphs(
    file: &mut RevitFile,
    options: &Options,
    mut visit: impl FnMut(&Record) -> Result<()>,
) -> Result<Summary> {
    let mut seen = Vec::new();
    let mut seen_bytes = 0;
    let summary = read_graphs(file, options, std::convert::identity, |record| {
        visit(&record)?;
        seen_bytes += record.source.body_bytes;
        seen.push(record);
        if seen_bytes >= WAITING_BYTES {
            let_go(std::mem::take(&mut seen), std::mem::take(&mut seen_bytes));
        }
        Ok(())
    });
    let_go(seen, seen_bytes);
    summary
}

/// Drop `records`, whose bodies have `bytes`, on every core.
pub(crate) fn let_go(records: Vec<Record>, bytes: usize) {
    let cores = crate::cores::count().min(records.len());
    if cores < 2 || bytes < SPREAD_BYTES {
        return;
    }
    let records = std::sync::Mutex::new(records.into_iter());
    let work = || {
        loop {
            let next = records.lock().ok().and_then(|mut records| records.next());
            if next.is_none() {
                return;
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..cores {
            scope.spawn(work);
        }
        work();
    });
}

/// The releases the readers built on the native records are measured on by
/// default: Revit 2015 to 2027 (RE-280, RE-281). A reader measured on more of
/// [`FRAMED_RELEASES`] names them in [`Options::releases`].
pub const NATIVE_RELEASES: std::ops::RangeInclusive<u32> = 2015..=2027;

/// The releases whose native records frame: Revit 2008 to 2027. A record
/// group frames as Revit 2023 does from 2008 to 2023 (a 4-byte id) and with
/// an 8-byte id from 2024 (RE-280, RE-510, RE-511). Revit 2011 writes its
/// partition segments with no class tag, and 2008 to 2010 store a partition
/// as one gzip member whose three sections are its channels' groups
/// (`native_segments`). [`Options::releases`] says which of them a reader is
/// measured on.
pub const FRAMED_RELEASES: std::ops::RangeInclusive<u32> = 2008..=2027;

/// A record group's records, `(id, offset, body start, body end)`: a
/// 4-byte (Revit 2015 to 2023) or 8-byte id, a header, the body and its
/// length repeated after it. The group's declared object count must equal
/// the records, and its declared body bytes their bodies', or, on 2015 to
/// 2017, their bodies plus the 4 bytes of trailing length each carries (all
/// 12,005 groups of those releases, none of the 15,757 of 2018 to 2022:
/// RE-280).
pub(crate) fn group_records(
    source: &GroupSource,
    bytes: &[u8],
    version: u32,
) -> Result<Vec<(u64, usize, usize, usize)>> {
    let id_bytes = if version <= 2023 { 4 } else { 8 };
    let header = match source.channel {
        101 => id_bytes + 4,
        102 | 103 => id_bytes + 8,
        _ => anyhow::bail!("unsupported native record channel {}", source.channel),
    };
    let mut pos = 0;
    let mut records = Vec::new();
    let mut body_sum = 0u64;
    while pos < bytes.len() {
        ensure!(
            bytes.len() - pos >= header + 4,
            "truncated channel record header"
        );
        let id = if id_bytes == 4 {
            u64::from(u32::from_le_bytes(bytes[pos..pos + 4].try_into()?))
        } else {
            u64::from_le_bytes(bytes[pos..pos + 8].try_into()?)
        };
        let length = u32::from_le_bytes(bytes[pos + header - 4..pos + header].try_into()?) as usize;
        let start = pos + header;
        let end = start
            .checked_add(length)
            .ok_or_else(|| anyhow::anyhow!("native record size overflow"))?;
        // A 32-bit `usize` lets `end` land within 4 of `usize::MAX`, so
        // `end + 4` must fail closed rather than wrap past the bounds check.
        let next = end
            .checked_add(4)
            .ok_or_else(|| anyhow::anyhow!("native record size overflow"))?;
        ensure!(
            next <= bytes.len()
                && u32::from_le_bytes(bytes[end..next].try_into()?) as usize == length,
            "native record dual lengths disagree"
        );
        records.push((id, pos, start, end));
        body_sum += length as u64;
        pos = next;
    }
    let count = records.len() as u64;
    ensure!(
        count == source.declared_objects
            && (body_sum == source.declared_body_bytes
                || (version <= 2017 && body_sum + 4 * count == source.declared_body_bytes)),
        "native group record counts/body sizes disagree"
    );
    Ok(records)
}
/// How many bytes of record bodies wait to be decoded together, at the most: what's read of them
/// is all held until the last is decoded.
const WAITING_BYTES: usize = 2 << 20;

/// Fewer bytes than this are decoded sooner than threads are started for them.
const SPREAD_BYTES: usize = 64 << 10;

/// A record that a walk chose, to be decoded.
struct Chosen<'a> {
    identity: &'a Identity,
    class_name: Option<String>,
    channel: u64,
    stream: &'a str,
    group: GroupSource,
    offset: usize,
    /// The fields to keep of its graph ([`Options::graph_fields`]).
    kept: Option<Arc<Kept>>,
}

/// What decoding a record takes beside its body.
struct Decoding<'a> {
    options: &'a Options,
    registry: &'a schema_registry::Registry,
    plans: &'a PlanCache,
    catalog: Option<&'a crate::native_extensible_storage::Catalog>,
    /// The parameter definitions its saved metadata is read against. None where a pass reads
    /// graphs alone ([`extract_graphs`]).
    definitions: Option<&'a crate::native_parameter_definitions::Registry>,
    needles: Option<&'a IdNeedles>,
}

/// What a [`Summary`] counts of a record that was decoded.
struct Tally {
    element_id: u64,
    class_name: Option<String>,
    body_bytes: u64,
    /// What its graph took of the limits, or why it isn't read. None where it wasn't to be
    /// ([`Options::graph_classes`]).
    graph: Option<std::result::Result<native_parameters::GraphUsage, String>>,
    /// Whether its saved metadata was read, where it was to be.
    metadata: Option<bool>,
}

impl Decoding<'_> {
    /// `chosen` with what its `body` holds, or none where that's none of the ids looked for.
    fn record(&self, chosen: &Chosen<'_>, body: &[u8]) -> Option<(Tally, Record)> {
        let options = self.options;
        let class = chosen.class_name.as_deref();
        let graph_wanted = options
            .graph_classes
            .as_ref()
            .is_none_or(|classes| class.is_some_and(|class| classes.contains(class)));
        if graph_wanted && self.needles.is_some_and(|needles| !needles.occur_in(body)) {
            return None;
        }
        let mut tally = Tally {
            element_id: chosen.identity.element_id,
            class_name: chosen.class_name.clone(),
            body_bytes: body.len() as u64,
            graph: None,
            metadata: None,
        };
        let mut record = Record {
            identity: chosen.identity.clone(),
            derived_default_ifc_guid: None,
            derived_identifier_diagnostic: None,
            effective_ifc_parameter: None,
            effective_ifc_parameter_diagnostic: None,
            channel: chosen.channel,
            class_name: chosen.class_name.clone(),
            status: String::new(),
            diagnostic: None,
            source: RecordSource {
                stream: chosen.stream.to_string(),
                group: chosen.group.clone(),
                group_record_offset: chosen.offset,
                body_bytes: body.len(),
                body_sha256: String::new(),
            },
            graph: None,
            saved_metadata: None,
            metadata_diagnostic: None,
            base: None,
            body: options.keep_body.then(|| body.to_vec()),
        };
        if !graph_wanted {
            let base = crate::native_element::decode_base(body, self.registry);
            record.status = if base.is_ok() {
                "element_base"
            } else {
                "unsupported_element_base"
            }
            .into();
            record.diagnostic = base.as_ref().err().map(ToString::to_string);
            record.base = base.ok();
            return Some((tally, record));
        }
        match self.graph(chosen, body) {
            Ok((graph, usage)) => {
                record.status = "complete_bounded_graph".into();
                record.graph = Some(graph);
                tally.graph = Some(Ok(usage));
            }
            Err(error) => {
                record.status = "unsupported_graph".into();
                record.diagnostic = Some(error.to_string());
                tally.graph = Some(Err(error.to_string()));
            }
        }
        if options.record_extras {
            record.source.body_sha256 = lower_hex(&Sha256::digest(body));
            match crate::native_metadata::derive_default_ifc_guid(&chosen.identity.unique_id) {
                Ok(guid) => record.derived_default_ifc_guid = Some(guid),
                Err(error) => record.derived_identifier_diagnostic = Some(error.to_string()),
            }
        }
        // A projected graph leaves out what the metadata is made from.
        let whole = record.graph.as_ref().filter(|_| chosen.kept.is_none());
        if let (Some(graph), Some(definitions)) = (whole, self.definitions) {
            let metadata = crate::native_metadata::project_with_definitions(graph, definitions);
            tally.metadata = Some(metadata.is_ok());
            match metadata {
                Ok(metadata) => {
                    let guid = record.derived_default_ifc_guid.as_deref();
                    if let Some((class, guid)) = class.zip(guid) {
                        match crate::native_metadata::effective_ifc_parameter(
                            class,
                            &metadata,
                            guid,
                            definitions,
                        ) {
                            Ok(value) => record.effective_ifc_parameter = value,
                            Err(error) => {
                                record.effective_ifc_parameter_diagnostic = Some(error.to_string());
                            }
                        }
                    }
                    record.saved_metadata = Some(metadata);
                }
                Err(error) => record.metadata_diagnostic = Some(error.to_string()),
            }
        }
        Some((tally, record))
    }

    /// The graph `body` holds, which is the element's own where the record is on its channel.
    fn graph(
        &self,
        chosen: &Chosen<'_>,
        body: &[u8],
    ) -> Result<(ObjectGraph, native_parameters::GraphUsage)> {
        let limits = native_parameters::GraphLimits {
            max_values: graph_budget(self.options.max_graph_values, body.len()),
            max_objects: graph_budget(self.options.max_graph_objects, body.len()),
            ..Default::default()
        };
        let (graph, usage) = native_parameters::decode_graph_cached(
            body,
            self.registry,
            &limits,
            self.catalog,
            chosen.kept.as_deref(),
            self.plans,
        )?;
        if chosen.channel == 102 {
            let root = graph
                .objects
                .first()
                .ok_or_else(|| anyhow::anyhow!("empty owner graph"))?;
            let saved_id = crate::native_metadata::identifier(&root.fields["m_id"])?;
            let id = chosen.identity.element_id;
            ensure!(
                u64::try_from(saved_id).ok() == Some(id),
                "serialized owner identity disagrees with indexed record {id}"
            );
        }
        Ok((graph, usage))
    }

    /// Decode the `waiting` records on every core, `read` each there, and give `take` what it
    /// makes of them, in their order.
    fn read_all<T: Send>(
        &self,
        waiting: &[(Chosen<'_>, Vec<u8>)],
        summary: &mut Summary,
        read: &(impl Fn(Record) -> T + Sync),
        take: &mut impl FnMut(T) -> Result<()>,
    ) -> Result<()> {
        let bytes: usize = waiting.iter().map(|(_, body)| body.len()).sum();
        let cores = if bytes < SPREAD_BYTES {
            1
        } else {
            crate::cores::count()
        };
        let made = crate::cores::map(
            waiting,
            cores,
            || (),
            |(), (chosen, body)| {
                self.record(chosen, body)
                    .map(|(tally, record)| (tally, read(record)))
            },
        );
        for (tally, made) in made.into_iter().flatten() {
            summary.count(tally);
            take(made)?;
        }
        Ok(())
    }
}

impl Summary {
    fn count(&mut self, tally: Tally) {
        self.emitted_records += 1;
        let Some(graph) = tally.graph else {
            return;
        };
        let class = tally.class_name.as_deref().unwrap_or("<unregistered>");
        let coverage = self.classes.entry(class.to_string()).or_default();
        coverage.records += 1;
        coverage.body_bytes += tally.body_bytes;
        match graph {
            Ok(usage) => {
                coverage.complete_graphs += 1;
                coverage.complete_graph_body_bytes += tally.body_bytes;
                self.complete_graph_records += 1;
                self.max_graph_objects_observed =
                    self.max_graph_objects_observed.max(usage.objects);
                self.max_graph_values_observed = self.max_graph_values_observed.max(usage.values);
            }
            Err(diagnostic) => {
                coverage.unsupported_graphs += 1;
                *coverage.diagnostics.entry(diagnostic).or_default() += 1;
                self.unsupported_graph_records += 1;
                self.refused_graph_ids.push(tally.element_id);
                if let Some(class) = tally.class_name {
                    *self.refused_graph_classes.entry(class).or_default() += 1;
                }
            }
        }
        self.projected_metadata_records += usize::from(tally.metadata == Some(true));
        self.unsupported_metadata_records += usize::from(tally.metadata == Some(false));
    }
}

fn extract_records<T: Send>(
    file: &mut RevitFile,
    options: &Options,
    definitions_only: bool,
    definitions: Option<&crate::native_parameter_definitions::Registry>,
    needles: Option<&IdNeedles>,
    read: impl Fn(Record) -> T + Sync,
    mut take: impl FnMut(T) -> Result<()>,
) -> Result<Summary> {
    let version = file.layout_release()?;
    ensure!(
        FRAMED_RELEASES.contains(&version),
        "native record framing is unvalidated for Revit {version}"
    );
    ensure!(
        options.releases.contains(&version),
        "this native reader is not measured on Revit {version}"
    );
    let preamble = file.native_preamble(options.deferred_history_episodes)?;
    let Preamble {
        global_streams,
        registry,
        index,
        increments,
        es_catalog,
        plans,
    } = &*preamble;
    let mut names: Vec<_> = file
        .stream_names()
        .iter()
        .filter(|n| n.starts_with("Partitions/"))
        .cloned()
        .collect();
    names.sort();
    let present: BTreeSet<u32> = names
        .iter()
        .map(|n| n[11..].parse())
        .collect::<Result<_, _>>()?;
    // #1075: a partition over the stream limit is not read, so an element
    // whose current copy it holds is left out rather than read from an older
    // copy in another partition (RE-216).
    let limit = file.limits().max_stream_bytes;
    let unread: BTreeSet<u32> = names
        .iter()
        .filter(|name| file.stream_size(name).is_some_and(|size| size > limit))
        .map(|name| name[11..].parse())
        .collect::<Result<_, _>>()?;
    let selected: BTreeSet<u64> =
        if options.selected_ids.is_empty() && options.selected_classes.is_empty() {
            index.identities.keys().copied().collect()
        } else {
            let ids = options.selected_ids.iter().copied();
            ids.filter(|id| index.identities.contains_key(id)).collect()
        };
    // A record is selected by its id or by the class its body's tag names.
    let is_selected = |id: u64, body: &[u8]| {
        selected.contains(&id)
            || (!options.selected_classes.is_empty()
                && index.identities.contains_key(&id)
                && le_bytes::u16_at(body, 0)
                    .and_then(|tag| registry.class(tag))
                    .is_some_and(|class| options.selected_classes.contains(&class.name)))
    };
    let max_group_bytes = group_budget(file, options.max_group_bytes);
    let mut summary = Summary {
        budgets: ResourceBudget {
            max_stream_bytes: file.limits().max_stream_bytes,
            max_group_bytes,
            max_graph_values: options.max_graph_values,
            max_graph_objects: options.max_graph_objects,
        },
        global_streams: global_streams.clone(),
        revit_version: version,
        schema_sha256: registry.source_sha256.clone(),
        indexed_elements: index.identities.len(),
        graveyard_records: index.graveyard_rows.len(),
        selected_indexed_elements: selected.len(),
        serialized_values_not_evaluated: true,
        requested_ids_absent_from_index: options
            .selected_ids
            .iter()
            .filter(|id| !index.identities.contains_key(id))
            .copied()
            .collect(),
        unread_partitions: unread.clone(),
        ..Default::default()
    };
    match es_catalog {
        Ok((catalog, source)) => {
            summary.extensible_storage_catalog = Some(catalog.clone());
            summary.extensible_storage_catalog_source = Some(source.clone());
        }
        Err(error) => summary.extensible_storage_catalog_diagnostic = Some(error.clone()),
    }
    // An element's stored revision routes it to one partition
    // (`native_index::route_episode`), and its records elsewhere are
    // historical. On some files that partition holds none of the element's
    // records: 6 elements of Einhoven route to `Partitions/1` and 10 of
    // Core Interior to `Partitions/48` (RE-145, #548). Such an element's
    // current record is its copy in the latest partition that holds one,
    // the copy the route itself picks wherever it finds one (569 of 571
    // differing pairs on Core Interior, 887 of 887 on Autodesk's 2021
    // `rac_advanced`). A first pass finds the partitions that hold each
    // selected element's records.
    let mut holders: BTreeMap<(u64, u64), BTreeSet<u32>> = BTreeMap::new();
    // #1032: with the default budgets the handle's record index of the one
    // channel a read selects answers this without a walk, and the walk below
    // visits only the partitions holding a selected record. Each channel has
    // an index of its own: the saved-graphics pass reads channel 103 alone,
    // and with the elements' index only, each of its reads walked every
    // partition twice whatever it selected (#1694).
    let defaults = Options::default();
    let channel = options.channels.first().copied().filter(|_| {
        options.channels.len() == 1
            && options.max_group_bytes == defaults.max_group_bytes
            && unread.is_empty()
    });
    let record_index = channel.and_then(|channel| file.native_record_index_of(channel));
    let mut indexed: Option<(Vec<IndexedRecord>, Vec<usize>)> =
        (channel.is_some() && record_index.is_none() && options.index_records)
            .then(Default::default);
    // #1694: a read reads only the groups that hold a selected record, each
    // copy of it, where the handle has the record index that names them: an id's other copies decide which one is current, as they do in a
    // walk of every group. `None` reads every group.
    let mut wanted_groups: Option<BTreeSet<(u32, usize)>> = None;
    let walked: Option<BTreeSet<u32>> = record_index.as_ref().map(|record_index| {
        let mut groups = BTreeSet::new();
        for (&(channel, id, partition, tag, _), &group) in
            record_index.records.iter().zip(&record_index.group_starts)
        {
            if !options.channels.contains(&channel) {
                continue;
            }
            let by_class = !options.selected_classes.is_empty()
                && index.identities.contains_key(&id)
                && tag
                    .and_then(|tag| registry.class(tag))
                    .is_some_and(|class| options.selected_classes.contains(&class.name));
            if selected.contains(&id) || by_class {
                holders.entry((channel, id)).or_default().insert(partition);
                groups.insert((partition, group));
            }
        }
        wanted_groups = Some(groups);
        holders.values().flatten().copied().collect()
    });
    for name in names.iter().filter(|_| walked.is_none()) {
        let partition: u32 = name[11..].parse()?;
        let inflated = shared_inflated(file, name, options);
        let Some(prepared) = held_or_read_partition(file, name, inflated.as_deref())? else {
            continue;
        };
        let stats = native_segments::walk_inflated(
            &prepared,
            inflated.as_deref(),
            registry,
            walk_budget(max_group_bytes, options, inflated.as_deref()),
            |source, bytes| {
                if source.content_key.is_some() {
                    return Ok(());
                }
                // Every channel's framing is checked here, as the walk below may pass over
                // the groups of the others.
                let records = group_records(source, bytes, version)?;
                if !options.channels.contains(&source.channel) {
                    return Ok(());
                }
                for (id, pos, start, end) in records {
                    let body = &bytes[start..end];
                    if let Some((indexed, group_starts)) = indexed.as_mut() {
                        let tag = le_bytes::u16_at(body, 0);
                        let at = source
                            .inflated_offset
                            .and_then(|base| base.checked_add(pos));
                        indexed.push((source.channel, id, partition, tag, at));
                        group_starts.push(source.first_marker_offset);
                    }
                    if is_selected(id, body) {
                        holders
                            .entry((source.channel, id))
                            .or_default()
                            .insert(partition);
                    }
                }
                Ok(())
            },
        )?;
        count_walk(inflated.as_deref(), &stats);
    }
    if let (Some((records, group_starts)), Some(channel)) = (indexed, channel) {
        file.remember_native_record_index(
            channel,
            RecordIndex {
                records,
                group_starts,
            },
        );
    }
    let decoding = Decoding {
        options,
        registry,
        plans,
        catalog: es_catalog.as_ref().ok().map(|(catalog, _)| catalog),
        definitions,
        needles,
    };
    // The lists of fields the pass keeps, a few at the most (#1335).
    let mut kept: Vec<(&'static [&'static str], Arc<Kept>)> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut seen_ids = BTreeSet::new();
    let mut definition_owners: BTreeMap<u16, bool> = BTreeMap::new();
    // #1360: the partition and offset of each selected current record, noted
    // on the handle once the walk is over.
    let record_sources = options.value_source.is_some() && file.recording_value_sources();
    let mut native_notes: Vec<(u32, ValueSource)> = Vec::new();
    for name in names {
        let partition: u32 = name[11..].parse()?;
        if walked
            .as_ref()
            .is_some_and(|walked| !walked.contains(&partition))
        {
            continue;
        }
        let inflated = shared_inflated(file, &name, options);
        let Some(prepared) = held_or_read_partition(file, &name, inflated.as_deref())? else {
            continue;
        };
        // The embedded-content groups the walk does not inflate, counted as
        // the walk of every group counts them.
        let mut refused_content_groups = 0;
        let mut waiting: Vec<(Chosen<'_>, Vec<u8>)> = Vec::new();
        let mut waiting_bytes = 0;
        let stats = native_segments::walk_selected(
            &prepared,
            inflated.as_deref(),
            registry,
            walk_budget(max_group_bytes, options, inflated.as_deref()),
            |source| {
                let Some(wanted) = &wanted_groups else {
                    return true;
                };
                if source.content_key.is_some() {
                    refused_content_groups += 1;
                    return false;
                }
                wanted.contains(&(partition, source.first_marker_offset))
            },
            |source, bytes| {
                if source.content_key.is_some() {
                    summary.skipped_embedded_content_groups += 1;
                    return Ok(());
                }
                let records = group_records(source, bytes, version)?;
                if !options.channels.contains(&source.channel) {
                    return Ok(());
                }
                for (id, offset, start, end) in records {
                    if !is_selected(id, &bytes[start..end]) {
                        continue;
                    }
                    let identity = &index.identities[&id];
                    let routed = native_index::route_episode(
                        identity.stored_revision,
                        increments,
                        &present,
                    )?;
                    if unread.contains(&routed) {
                        summary.routed_to_unread_partitions.insert(id);
                        continue;
                    }
                    let current = match holders.get(&(source.channel, id)) {
                        Some(held) if !held.contains(&routed) => {
                            let latest =
                                *held.last().expect("an element in holders has a partition");
                            // A later partition that was not read may hold
                            // the current copy (#1075).
                            if unread.iter().any(|&partition| partition > latest) {
                                summary.routed_to_unread_partitions.insert(id);
                                continue;
                            }
                            latest
                        }
                        _ => routed,
                    };
                    if current != partition {
                        summary.skipped_historical_records += 1;
                        continue;
                    }
                    summary.current_records_outside_route += usize::from(current != routed);
                    ensure!(
                        seen.insert((source.channel, id)),
                        "ambiguous current record for {id} in channel{}",
                        source.channel
                    );
                    seen_ids.insert(id);
                    let note = options
                        .value_source
                        .filter(|_| record_sources)
                        .zip(u32::try_from(id).ok());
                    if let Some((reader, element_id)) = note {
                        let copies = holders.get(&(source.channel, id)).map_or(1, BTreeSet::len);
                        let at = source
                            .inflated_offset
                            .and_then(|base| base.checked_add(offset));
                        let value_source = ValueSource::in_partition(
                            reader,
                            CopyRule::Native,
                            copies,
                            partition,
                            at,
                        );
                        native_notes.push((element_id, value_source));
                    }
                    let body = &bytes[start..end];
                    let class_name = le_bytes::u16_at(body, 0)
                        .and_then(|tag| registry.class(tag))
                        .map(|c| c.name.clone());
                    if definitions_only {
                        let first = le_bytes::u16_at(body, 0)
                            .ok_or_else(|| anyhow::anyhow!("truncated definition candidate tag"))?;
                        // Whether a class owns a definition depends on its
                        // tag alone: asked once for each, not for each of
                        // the file's records (#1237).
                        let owns_definition =
                            *definition_owners.entry(first).or_insert_with(|| {
                                let mut tag = first;
                                let mut owns = matches!(
                                    class_name.as_deref(),
                                    Some(
                                        "UnitsElem"
                                            | "ProjectInfo"
                                            | "ParamBinding"
                                            | "Family"
                                            | "FamilySymbol"
                                    )
                                );
                                for _ in 0..128 {
                                    let Some(class) = registry.class(tag) else {
                                        break;
                                    };
                                    owns |= class
                                        .fields
                                        .iter()
                                        .any(|field| field.name == "m_pParamDef");
                                    tag = class.parent_reference.tag;
                                }
                                owns
                            });
                        if !owns_definition {
                            continue;
                        }
                    }
                    let fields = options
                        .graph_fields
                        .and_then(|fields| fields(class_name.as_deref()?));
                    let kept = fields.map(|fields| {
                        let held = kept.iter().find(|(held, _)| *held == fields);
                        let held = held.map(|(_, held)| Arc::clone(held));
                        held.unwrap_or_else(|| {
                            let made = Arc::new(plans.keeping(fields));
                            kept.push((fields, Arc::clone(&made)));
                            made
                        })
                    });
                    waiting_bytes += body.len();
                    let chosen = Chosen {
                        identity,
                        class_name,
                        channel: source.channel,
                        stream: &name,
                        group: source.clone(),
                        offset,
                        kept,
                    };
                    // #1829: they wait to be decoded together, on every core.
                    waiting.push((chosen, body.to_vec()));
                    if waiting_bytes >= WAITING_BYTES {
                        decoding.read_all(&waiting, &mut summary, &read, &mut take)?;
                        waiting.clear();
                        waiting_bytes = 0;
                    }
                }
                Ok(())
            },
        );
        // Those chosen before the walk failed, if it did, are read all the same.
        decoding.read_all(&waiting, &mut summary, &read, &mut take)?;
        drop(waiting);
        let stats = stats?;
        summary.skipped_embedded_content_groups += refused_content_groups;
        count_walk(inflated.as_deref(), &stats);
        summary.partitions.insert(name, stats);
    }
    for (element_id, source) in native_notes {
        file.note_value_source(element_id, source);
    }
    summary.selected_ids_without_records = selected.difference(&seen_ids).copied().collect();
    Ok(summary)
}
