//! Native project identities and creation-episode UniqueIds.
//! Explicit four-field (2023) and five-field (2024 to 2027) ElemTable contracts.
//! Original identity suffixes are retained; they are not current record locators.
use crate::le_bytes;
use crate::{native_extensible_storage::guid_string, native_parameters, schema_registry::Registry};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Increment {
    pub greatest_episode: i64,
    pub total_episodes: u64,
    pub stored_elements: u64,
    /// Chronological (causing increment, remaining element count) versions.
    /// Only the terminal zero-count version redirects an empty increment.
    pub redirects: Vec<(i64, u64)>,
    /// Raw sparse episode pairs; direction/history semantics are not inferred.
    /// Nonempty pairs are accepted only under the single-increment routing invariant.
    pub episode_permutation: Vec<(i64, i64)>,
}
/// The increment ordinal is distinct from its greatest modification episode.
pub fn storage_increments(bytes: &[u8], registry: &Registry) -> Result<Vec<Increment>> {
    let tag =
        le_bytes::u16_at(bytes, 0).ok_or_else(|| anyhow::anyhow!("truncated increment class"))?;
    ensure!(
        registry
            .class(tag)
            .is_some_and(|c| c.name == "DocumentIncrementTable"),
        "unsupported increment root class"
    );
    // The table grows with the document: one Revit 2024 house stores 109,543
    // values in 458,972 bytes. Every file measured spends at least 3.9 bytes
    // per value, so one value per byte bounds it without capping large files.
    let defaults = native_parameters::GraphLimits::default();
    let limits = native_parameters::GraphLimits {
        max_values: defaults.max_values.max(bytes.len()),
        ..defaults
    };
    let root =
        native_parameters::decode_object_fields_with_limits(bytes, registry, 2, tag, &limits)?;
    ensure!(
        bytes.get(root.end..) == Some(&[0; 4]),
        "unsupported increment table terminal"
    );
    let mut increments = reconcile_increment_rows(
        &root.fields["m_increments"],
        &root.fields["m_localIncrements"],
    )?;
    qualify_single_increment_permutation(&mut increments, &root.fields["m_permutation"])?;
    Ok(increments)
}

/// This does not interpret the direction of a sparse episode permutation.
/// With one stored increment and no redirect, all in-range episodes have the
/// same physical route. With several, the one shape read is a single pair from
/// the table's newest episode to an earlier one: on two workshared Revit 2017
/// local saves the elements of both episodes have a record in the partition
/// their own episode routes to, so the pair moves none (#421). More general
/// tables remain explicitly unsupported.
fn qualify_single_increment_permutation(
    increments: &mut [Increment],
    value: &crate::graph_value::Fv,
) -> Result<()> {
    let pairs = value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("increment permutation absent"))?;
    if pairs.is_empty() {
        return Ok(());
    }
    if increments.len() > 1 && is_newest_episode_pair(increments, pairs) {
        return Ok(());
    }
    ensure!(
        increments.len() == 1,
        "multi-increment permutation routing is unsupported"
    );
    let row = &mut increments[0];
    ensure!(
        row.stored_elements > 0 && row.redirects.iter().all(|(target, _)| *target == -1),
        "permuted increment must be stored without redirects"
    );
    let mut keys = BTreeSet::new();
    let mut evidence = Vec::new();
    for pair in pairs {
        let source = pair["first"]["m_id"]
            .as_i64()
            .ok_or_else(|| anyhow::anyhow!("permutation source episode absent"))?;
        let target = pair["second"]
            .as_i64()
            .ok_or_else(|| anyhow::anyhow!("permutation target episode absent"))?;
        ensure!(
            source >= 0
                && source <= row.greatest_episode
                && target >= 0
                && target <= row.greatest_episode,
            "permutation endpoint outside sole increment episode range"
        );
        ensure!(keys.insert(source), "duplicate permutation source episode");
        evidence.push((source, target));
    }
    row.episode_permutation = evidence;
    Ok(())
}

/// Whether `pairs` is one pair whose source is the newest episode of
/// `increments` and whose target is an earlier one.
fn is_newest_episode_pair(increments: &[Increment], pairs: &[crate::graph_value::Fv]) -> bool {
    let ([pair], Some(last)) = (pairs, increments.last()) else {
        return false;
    };
    pair["first"]["m_id"].as_i64() == Some(last.greatest_episode)
        && pair["second"]
            .as_i64()
            .is_some_and(|target| (0..last.greatest_episode).contains(&target))
}

fn reconcile_increment_rows(
    global: &crate::graph_value::Fv,
    local: &crate::graph_value::Fv,
) -> Result<Vec<Increment>> {
    // Global and local stream bookkeeping revisions can differ after a save.
    // Equality is required for every field that determines physical routing;
    // unrelated stream revision counters are not routing equivalence evidence.
    let increments = decode_increment_rows(global)?;
    let local_increments = decode_increment_rows(local)?;
    if increments == local_increments {
        return Ok(increments);
    }
    // A workshared local save can keep the central model's multi-increment
    // history in `m_increments` while compacting this file's own physical
    // storage into a single `Partitions/0` increment in `m_localIncrements`.
    // Accept `m_localIncrements` only when it holds one stored, unredirected
    // increment whose episode range matches the global table's terminal row;
    // any other divergence remains refused.
    if is_compacted_single_local_increment(&increments, &local_increments) {
        return Ok(local_increments);
    }
    // A workshared local save can also end `m_localIncrements` with one row
    // more than the central model's table, for an increment of its own that
    // stores nothing. No episode routes to it, so the shared rows are the
    // routing table (#421).
    if is_one_empty_local_increment_more(&increments, &local_increments) {
        return Ok(increments);
    }
    anyhow::bail!("global/local increment routing tables differ")
}

/// Whether `local` is a single compacted increment (such as a workshared local
/// save storing everything in `Partitions/0`) covering the same episode range
/// as `global`'s terminal row, with stored elements and no redirects.
fn is_compacted_single_local_increment(global: &[Increment], local: &[Increment]) -> bool {
    let ([local_row], Some(last_global)) = (local, global.last()) else {
        return false;
    };
    local_row.stored_elements > 0
        && local_row.greatest_episode == last_global.greatest_episode
        && local_row.total_episodes == last_global.total_episodes
        && local_row.redirects.iter().all(|(target, _)| *target == -1)
        && local_row
            .redirects
            .last()
            .is_none_or(|&(_, count)| count == local_row.stored_elements)
}

/// Whether `local` is `global` with one row after it that stores no element,
/// never did, and has the episode range of the row before it. Routing takes
/// the first row whose range reaches an episode, so it never takes that one.
fn is_one_empty_local_increment_more(global: &[Increment], local: &[Increment]) -> bool {
    let (Some((extra, shared)), Some(last_global)) = (local.split_last(), global.last()) else {
        return false;
    };
    shared == global
        && extra.stored_elements == 0
        && extra.greatest_episode == last_global.greatest_episode
        && extra.total_episodes == last_global.total_episodes
        && extra.redirects == [(-1, 0)]
}

fn decode_increment_rows(value: &crate::graph_value::Fv) -> Result<Vec<Increment>> {
    let rows = value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("increment rows absent"))?;
    let mut result: Vec<Increment> = Vec::new();
    // The row with the greatest episode so far, which routing reaches first
    // for every episode up to it.
    let mut previous: Option<usize> = None;
    for (index, row) in rows.iter().enumerate() {
        let greatest_episode = row["m_greatest"]["m_id"]
            .as_i64()
            .ok_or_else(|| anyhow::anyhow!("greatest episode absent"))?;
        let total_episodes = row["m_totalEpisodes"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("total episode count absent"))?;
        let stored_elements = row["m_totalElements"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("stored element count absent"))?;
        let mut redirects = Vec::new();
        for r in row["m_incrementVersions"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("increment versions absent"))?
        {
            redirects.push((
                r["m_causedByIncrementNumber"]
                    .as_i64()
                    .ok_or_else(|| anyhow::anyhow!("increment redirect absent"))?,
                r["m_totalElements"]
                    .as_u64()
                    .ok_or_else(|| anyhow::anyhow!("redirect element count absent"))?,
            ));
        }
        let row = Increment {
            greatest_episode,
            total_episodes,
            stored_elements,
            redirects,
            episode_permutation: Vec::new(),
        };
        let counted = greatest_episode
            .checked_add(1)
            .and_then(|episodes| u64::try_from(episodes).ok())
            .is_some_and(|episodes| total_episodes >= episodes);
        let forwarder = forwarding_target(&row, index);
        let previous_row = previous.map(|i| &result[i]);
        let ordered = previous_row.is_none_or(|p| greatest_episode >= p.greatest_episode)
            || (forwarder.is_some()
                && previous_row.and_then(|p| forwarding_target(p, previous.unwrap_or(0)))
                    == forwarder);
        ensure!(
            greatest_episode >= -1 && ordered && (counted || forwarder.is_some()),
            "invalid increment episode range"
        );
        if previous_row.is_none_or(|p| greatest_episode >= p.greatest_episode) {
            previous = Some(index);
        }
        result.push(row);
    }
    Ok(result)
}

/// The increment that a row at `index` forwards every episode to, where it
/// stores no element, counts no episode and has one version, caused by a
/// later increment (#1189). Every family file read opens its table with such
/// rows, the increments of the template it was made from: they count no
/// episode, so the range check that every other row meets cannot hold, and
/// one's greatest episode can be below the row before it. Routing takes the
/// first row whose greatest episode reaches an episode, so a row below an
/// earlier one is only accepted where that earlier one forwards to the same
/// increment, which makes the route the same whichever of the two is taken.
fn forwarding_target(row: &Increment, index: usize) -> Option<i64> {
    match row.redirects.as_slice() {
        [(target, 0)]
            if row.stored_elements == 0
                && row.total_episodes == 0
                && usize::try_from(*target).is_ok_and(|t| t > index) =>
        {
            Some(*target)
        }
        _ => None,
    }
}
pub fn route_episode(
    episode: u32,
    increments: &[Increment],
    present: &BTreeSet<u32>,
) -> Result<u32> {
    let initial = increments
        .iter()
        .position(|r| r.greatest_episode >= i64::from(episode))
        .ok_or_else(|| anyhow::anyhow!("modification episode outside increment ranges"))?;
    let mut index = initial;
    // Every redirect goes to a later row (checked below), so a route takes
    // at most one step per row: a template saved 424 times chains 236
    // (#1189).
    for _ in 0..=increments.len() {
        let row = increments
            .get(index)
            .ok_or_else(|| anyhow::anyhow!("increment redirect outside table"))?;
        let mut previous_cause = -2;
        let mut previous_count = u64::MAX;
        for &(cause, count) in &row.redirects {
            ensure!(
                cause >= -1
                    && cause > previous_cause
                    && (cause == -1
                        || (cause as usize > index && (cause as usize) < increments.len()))
                    && count <= previous_count,
                "invalid chronological increment version history"
            );
            previous_cause = cause;
            previous_count = count;
        }
        if let Some(&(_, terminal_count)) = row.redirects.last() {
            ensure!(
                terminal_count == row.stored_elements,
                "increment terminal version count differs from current storage"
            );
        }
        if row.stored_elements > 0 {
            ensure!(
                present.contains(&(index as u32)),
                "active physical increment absent"
            );
            return Ok(index as u32);
        }
        // Earlier nonzero counts describe historical residual populations. They
        // are not current routes. A compaction appends the new increment with
        // count zero; its ordinal is the terminal version's causing increment.
        let &(target, count) = row
            .redirects
            .last()
            .ok_or_else(|| anyhow::anyhow!("unresolved empty increment route"))?;
        ensure!(
            count == 0 && target >= 0 && target as usize > index,
            "unsupported terminal increment redirect relation"
        );
        index = target as usize;
    }
    anyhow::bail!("increment redirect recursion budget exceeded")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Identity {
    pub element_id: u64,
    pub original_id_suffix: u64,
    pub creation_episode: u32,
    pub stored_revision: u32,
    pub other_revision: u32,
    pub row_offset: usize,
    pub raw_fields: Vec<u32>,
    pub owning_element_id: i64,
    pub partition_id: i64,
    pub unique_id: String,
}
/// What the default reading says of a history whose
/// `m_episodeList.m_oEpisodes` is not empty. Every reader but the research
/// route of RE-342 ([`creation_episodes_with_deferred`]) gets this answer, and
/// so a file with such a history fails the whole native preamble, as it
/// always has.
pub const INLINE_EPISODES_REFUSED: &str = "inline history episodes require a different contract";
/// Decode the measured post-root episode section. Its start is determined by
/// schema field traversal; it is not a fixed byte offset or byte-pattern scan.
///
/// A history whose root holds deferred `Episode` pointers is refused
/// ([`INLINE_EPISODES_REFUSED`]): every export reader goes through this
/// reading. [`creation_episodes_with_deferred`] is the research route that
/// reads it.
pub fn creation_episodes(history: &[u8], registry: &Registry) -> Result<Vec<String>> {
    Ok(read_creation_episodes(history, registry, false)?.0)
}
/// [`creation_episodes`], also reading a root whose `m_episodeList.m_oEpisodes`
/// holds deferred `Episode` pointers (STE1200's Revit 2020 family: 109 of
/// them, RE-342): their bodies follow the root in list order and then comes
/// the counted section; the two lists of GUIDs must be equal, or the history
/// is refused. Returns the GUIDs and the number of deferred pointers read.
///
/// A research route only: the saved-graphics probe sets
/// `native_document::Options::deferred_history_episodes` to reach it. No
/// export reader does, and a file that needs it is refused by all of them, as
/// before. No file Measure fetches holds such a history.
pub fn creation_episodes_with_deferred(
    history: &[u8],
    registry: &Registry,
) -> Result<(Vec<String>, usize)> {
    read_creation_episodes(history, registry, true)
}
fn read_creation_episodes(
    history: &[u8],
    registry: &Registry,
    allow_deferred: bool,
) -> Result<(Vec<String>, usize)> {
    let tag =
        le_bytes::u16_at(history, 0).ok_or_else(|| anyhow::anyhow!("truncated history tag"))?;
    ensure!(
        registry
            .class(tag)
            .is_some_and(|c| c.name == "DocumentHistory"),
        "unsupported history class"
    );
    let root = native_parameters::decode_object_fields(history, registry, 2, tag)?;
    let inline = root.fields["m_episodeList"]["m_oEpisodes"].as_array();
    if !allow_deferred && !inline.is_some_and(|items| items.is_empty()) {
        anyhow::bail!("{INLINE_EPISODES_REFUSED}");
    }
    let inline = inline.ok_or_else(|| anyhow::anyhow!("history episode list absent"))?;
    ensure!(
        inline.len() <= 1_000_000,
        "history episode count budget exceeded"
    );
    let episode_class = move || {
        registry
            .named("Episode")
            .ok_or_else(|| anyhow::anyhow!("Episode schema absent"))
    };
    let mut pos = root.end;
    let mut deferred = Vec::new();
    // Only the research route reaches this loop: the default reading refused
    // a root with any pointer above, and then asks for everything else in the
    // order it always has.
    for entry in inline {
        let episode = episode_class()?;
        ensure!(
            entry["class_tag"].as_u64() == Some(u64::from(episode.tag))
                && entry["pointer_token"].as_u64() == Some(u64::from(u32::MAX)),
            "unsupported inline history episode reference"
        );
        let decoded = native_parameters::decode_object_fields(history, registry, pos, episode.tag)?;
        deferred.push(episode_guid(&decoded.fields)?);
        pos = decoded.end;
    }
    let count = le_bytes::u32_at(history, pos)
        .ok_or_else(|| anyhow::anyhow!("history episode count absent"))? as usize;
    ensure!(count <= 1_000_000, "history episode count budget exceeded");
    let episode = episode_class()?;
    pos += 4;
    let mut guids = Vec::new();
    for _ in 0..count {
        let decoded = native_parameters::decode_object_fields(history, registry, pos, episode.tag)?;
        guids.push(episode_guid(&decoded.fields)?);
        pos = decoded.end;
    }
    ensure!(
        history.get(pos..) == Some(&[0; 4]),
        "unsupported history episode trailer"
    );
    ensure!(
        deferred.is_empty() || deferred == guids,
        "inline and counted history episodes differ"
    );
    Ok((guids, deferred.len()))
}
fn episode_guid(fields: &crate::graph_value::Fv) -> Result<String> {
    let values = fields["m_eGUID"]["m_guid"]["m_guid"]["guid_bytes"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("unsupported Episode GUID shape"))?;
    ensure!(values.len() == 16, "invalid Episode GUID width");
    let mut bytes = [0u8; 16];
    for (i, v) in values.iter().enumerate() {
        bytes[i] = u8::try_from(
            v.as_u64()
                .ok_or_else(|| anyhow::anyhow!("invalid GUID byte"))?,
        )?;
    }
    Ok(guid_string(bytes))
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectIndex {
    pub identities: BTreeMap<u64, Identity>,
    pub graveyard_rows: Vec<crate::graph_value::Fv>,
    pub row_stride: usize,
    pub source_fields: crate::graph_value::Fv,
}
#[derive(Clone)]
struct Leaf {
    path: String,
    offset: usize,
    size: usize,
}
/// The class visits and fields, together, that one index row's layout may
/// take (#1833). An `ElemTable` row is 28 or 40 bytes, so a real layout has at
/// most 40 leaves. The depth limit alone let a chain of classes, each naming
/// the next twice, take 2^127 visits.
const LAYOUT_STEP_BUDGET: usize = 10_000;
fn fixed_layout(registry: &Registry, tag: u16) -> Result<(usize, Vec<Leaf>)> {
    fn visit(
        registry: &Registry,
        tag: u16,
        prefix: &str,
        pos: &mut usize,
        leaves: &mut Vec<Leaf>,
        depth: usize,
        steps: &mut usize,
    ) -> Result<()> {
        ensure!(depth < 128, "index layout recursion budget");
        let c = registry
            .class(tag)
            .ok_or_else(|| anyhow::anyhow!("index layout class absent"))?;
        *steps += 1 + c.fields.len();
        ensure!(*steps <= LAYOUT_STEP_BUDGET, "index layout step budget");
        if c.parent_reference.tag >= 12 {
            visit(
                registry,
                c.parent_reference.tag,
                prefix,
                pos,
                leaves,
                depth + 1,
                steps,
            )?;
        }
        for f in &c.fields {
            if f.uninterpreted_flags & 2 != 0 {
                continue;
            }
            ensure!(
                f.uninterpreted_flags == 0 && f.modifier == 0,
                "nonfixed index schema field {}.{}",
                c.name,
                f.name
            );
            let path = if prefix.is_empty() {
                f.name.clone()
            } else {
                format!("{prefix}.{}", f.name)
            };
            if f.base == 14 {
                ensure!(f.references.len() == 1, "index reference field schema");
                visit(
                    registry,
                    f.references[0].tag,
                    &path,
                    pos,
                    leaves,
                    depth + 1,
                    steps,
                )?;
            } else {
                let size = match f.base {
                    1 | 2 => 1,
                    3 => 2,
                    4..=6 => 4,
                    7 | 11 => 8,
                    9 => 16,
                    _ => anyhow::bail!("unsupported index primitive"),
                };
                leaves.push(Leaf {
                    path,
                    offset: *pos,
                    size,
                });
                *pos += size;
            }
        }
        Ok(())
    }
    let mut size = 0;
    let mut leaves = Vec::new();
    visit(registry, tag, "", &mut size, &mut leaves, 0, &mut 0)?;
    Ok((size, leaves))
}
/// Which leaf of the layout each lookup of a row names, once found: one field
/// for each lookup `parse` makes. The layout is the same for every row, so the
/// leaf a prefix names is found at the first row that asks for it, where a
/// lookup that fails fails as it always has, and is not searched for again at
/// each of the file's thousands of rows (#1335).
#[derive(Default)]
struct IndexLeaves {
    id: Option<usize>,
    original_id: Option<usize>,
    creation: Option<usize>,
    modification: Option<usize>,
    user_modification: Option<usize>,
    owner: Option<usize>,
    partition: Option<usize>,
}
fn leaf_value(
    row: &[u8],
    layout: &[Leaf],
    slot: &mut Option<usize>,
    prefix: &str,
) -> Result<(u64, usize)> {
    let at = match *slot {
        Some(at) => at,
        None => {
            let mut matching = layout
                .iter()
                .enumerate()
                .filter(|(_, f)| f.path.starts_with(prefix));
            let at = match (matching.next(), matching.next()) {
                (Some((at, _)), None) => at,
                _ => anyhow::bail!("ambiguous/missing index field {prefix}"),
            };
            *slot = Some(at);
            at
        }
    };
    let f = &layout[at];
    let bytes = row
        .get(f.offset..f.offset + f.size)
        .ok_or_else(|| anyhow::anyhow!("truncated index field"))?;
    Ok((
        match f.size {
            4 => u64::from(u32::from_le_bytes(bytes.try_into()?)),
            8 => u64::from_le_bytes(bytes.try_into()?),
            _ => anyhow::bail!("unsupported index identity width"),
        },
        f.size,
    ))
}
/// Decode the schema-defined ElemRec array from its true root cursor, followed
/// by graveyard records, flags, deferred IdentifierSource and exact terminator.
/// Original suffixes may repeat; current ElementIds must be unique.
pub fn parse(
    index: &[u8],
    registry: &Registry,
    episodes: &[String],
    release: u32,
) -> Result<ProjectIndex> {
    ensure!(index.len() >= 6, "short project element index");
    let tag = u16::from_le_bytes(index[..2].try_into()?);
    let table = registry
        .class(tag)
        .ok_or_else(|| anyhow::anyhow!("index root absent"))?;
    ensure!(
        table.name == "ElemTable" && matches!(table.fields.len(), 4 | 5),
        "unsupported index root schema"
    );
    let array = &table.fields[0];
    ensure!(
        array.name == "m_elemArr" && array.raw_descriptor == 0x500e && array.references.len() == 1,
        "unsupported index array"
    );
    let (stride, layout) = fixed_layout(registry, array.references[0].tag)?;
    ensure!(stride > 0, "empty index layout");
    let count = u32::from_le_bytes(index[2..6].try_into()?) as usize;
    let end = count
        .checked_mul(stride)
        .and_then(|n| n.checked_add(6))
        .ok_or_else(|| anyhow::anyhow!("index array overflow"))?;
    let rows = index
        .get(6..end)
        .ok_or_else(|| anyhow::anyhow!("truncated index array"))?;
    let mut result = BTreeMap::new();
    let mut leaves = IndexLeaves::default();
    for (i, row) in rows.chunks_exact(stride).enumerate() {
        let element_id = leaf_value(row, &layout, &mut leaves.id, "m_id.")?.0;
        let original_id_suffix = leaf_value(
            row,
            &layout,
            &mut leaves.original_id,
            "m_history.m_originalElementId.",
        )?
        .0;
        let creation_episode = u32::try_from(
            leaf_value(
                row,
                &layout,
                &mut leaves.creation,
                "m_history.m_creationDate.",
            )?
            .0,
        )?;
        let stored_revision = u32::try_from(
            leaf_value(
                row,
                &layout,
                &mut leaves.modification,
                "m_history.m_lastModificationDate.",
            )?
            .0,
        )?;
        let other_revision = u32::try_from(
            leaf_value(
                row,
                &layout,
                &mut leaves.user_modification,
                "m_history.m_lastUserModificationDate.",
            )?
            .0,
        )?;
        let (owner, width) = leaf_value(row, &layout, &mut leaves.owner, "m_OwningElementId.")?;
        let owning_element_id = if width == 4 {
            i64::from(owner as u32 as i32)
        } else {
            owner as i64
        };
        let partition_id = i64::from(
            leaf_value(row, &layout, &mut leaves.partition, "m_partitionId.")?.0 as u32 as i32,
        );
        let reverse = episodes
            .len()
            .checked_sub(creation_episode as usize)
            .and_then(|after| after.checked_sub(1))
            .ok_or_else(|| anyhow::anyhow!("creation episode outside history for {element_id}"))?;
        let unique_id = format!("{}-{original_id_suffix:08x}", episodes[reverse]);
        let raw_fields = row
            .chunks_exact(4)
            .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
            .collect();
        let entry = Identity {
            element_id,
            original_id_suffix,
            creation_episode,
            stored_revision,
            other_revision,
            row_offset: 6 + i * stride,
            raw_fields,
            owning_element_id,
            partition_id,
            unique_id,
        };
        ensure!(
            result.insert(element_id, entry).is_none(),
            "duplicate current ElementId {element_id}"
        );
    }
    let mut pos = end;
    let read_u32 = |pos: &mut usize| -> Result<u32> {
        let value = le_bytes::u32_at(index, *pos)
            .ok_or_else(|| anyhow::anyhow!("truncated index trailer"))?;
        *pos += 4;
        Ok(value)
    };
    let grave_count = read_u32(&mut pos)? as usize;
    ensure!(grave_count <= 1_000_000, "graveyard count budget");
    let field = &table.fields[1];
    ensure!(
        field.name == "m_graveyardRecs"
            && field.raw_descriptor == 0x500e
            && field.references.len() == 1,
        "unsupported graveyard schema"
    );
    let mut graveyard_rows = Vec::new();
    for _ in 0..grave_count {
        let decoded =
            native_parameters::decode_object_fields(index, registry, pos, field.references[0].tag)?;
        pos = decoded.end;
        graveyard_rows.push(decoded.fields);
    }
    ensure!(
        table.fields[2].name == "m_pSource" && table.fields[2].raw_descriptor == 0x20e,
        "unsupported index source field"
    );
    // The source is written inline after its pointer word: `u32::MAX` (an
    // unshared object) from Revit 2015, a shared-object token before it
    // (2 on Revit 2014's files). Null (0) is not read.
    let source = read_u32(&mut pos)?;
    ensure!(
        source == u32::MAX || (release < 2015 && source != 0),
        "unsupported identifier source pointer"
    );
    let source_tag =
        le_bytes::u16_at(index, pos).ok_or_else(|| anyhow::anyhow!("source class absent"))?;
    pos += 2;
    // Revit 2023 has only ExpandAllOnLoad. The later contract appends
    // LastElementIdOverride before the deferred source body; consuming it in
    // the older contract would shift m_last and the exact terminal by a byte.
    let flag_names: &[&str] = match table.fields.len() {
        4 => &["m_bExpandAllOnLoad"],
        5 => &["m_bExpandAllOnLoad", "m_bLastElementIdOverride"],
        _ => unreachable!("root field count checked above"),
    };
    for (i, name) in flag_names.iter().enumerate() {
        ensure!(
            table.fields[i + 3].name == *name && table.fields[i + 3].raw_descriptor == 1,
            "unsupported index flag schema"
        );
        ensure!(
            index.get(pos).is_some_and(|v| *v <= 1),
            "invalid index flag"
        );
        pos += 1;
    }
    ensure!(
        registry
            .class(source_tag)
            .is_some_and(|c| c.name == "IdentifierSource"),
        "unsupported identifier source class"
    );
    let source = native_parameters::decode_object_fields(index, registry, pos, source_tag)?;
    pos = source.end;
    ensure!(
        index.get(pos..) == Some(&[0; 4]),
        "unsupported index terminator"
    );
    Ok(ProjectIndex {
        identities: result,
        graveyard_rows,
        row_stride: stride,
        source_fields: source.fields,
    })
}
