//! Forward-only physical partition markers and continuation groups.
//! Class tags come from the structural registry, never gzip/name searching.
//!
//! Measured in RE-148 (content keys and the keyed `ContentMarker` count) and
//! RE-163 (content documents split by channel).
use crate::le_bytes;
use crate::{compression::InflatedStream, schema_registry::Registry};
use anyhow::{Result, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{borrow::Cow, io::Read};

/// The partition header word of Revit 2011 (RE-510): its segments are those
/// of 2012 on with no class tag before them, the marker classes being absent
/// from its schema. Each is `m_continuationBits`, `m_segmentSize`,
/// `m_uncompressedSize` and `m_objectCount` (the last two in the other order
/// from 2012's), the channel and the gzip member, then its size again as a
/// checkback; a word of 0 where the flags would be starts the opaque
/// terminal.
const TAGLESS_HEADER: u32 = 6;

/// The partition header words of Revit 2008 (4) and of 2009 and 2010 (5),
/// whose schemas have no marker classes either (RE-511). After the header a
/// partition is one gzip member, then an opaque terminal under one storage
/// page. The member holds the partition's records as three sections, those
/// of channels 101, 102 and 103 in that order, each listing the same
/// elements in the same order and closed by an empty record:
///
/// - channel 101: `id`, `length`, the body, `length`; closed by an `id` of
///   `u32::MAX`;
/// - channels 102 and 103: on 2009 and 2010 `id`, a word, `length`, the body,
///   `length`, closed by an `id` of `u32::MAX` and a word of 1; on 2008 the
///   same with no `id`, closed by a word of 1. Such a record's id is that
///   of channel 101's record in the same place.
///
/// and a word of 0 after the last. [`walk_selected`] gives each section as
/// one group, framed as from 2011 on ([`crate::native_document`]'s
/// `group_records`), with the ids of a 2008 section written in.
const SINGLE_MEMBER_HEADERS: [u32; 2] = [4, 5];

#[derive(Debug, Clone, Serialize)]
pub struct GroupSource {
    pub content_key: Option<[u8; 16]>,
    /// The element count the keyed `ContentMarker` before the group states
    /// (`m_nElementCount`); `None` outside a keyed block.
    pub content_element_count: Option<u32>,
    pub channel: u64,
    pub first_marker_offset: usize,
    pub segment_count: usize,
    pub declared_objects: u64,
    pub declared_body_bytes: u64,
    /// Where the group's bytes start in the partition's inflated bytes
    /// ([`crate::RevitFile::inflated_partition`]; `rvt-dump`'s
    /// `Partitions_NN.decomp`), when they are those bytes: the segments are
    /// consecutive whole members of it. `None` when the group was inflated
    /// again or joined from segments that are not consecutive, whose bytes
    /// are a copy with no place in the stream (#1325).
    #[serde(skip_serializing)]
    pub inflated_offset: Option<usize>,
}
#[derive(Debug, Default, Clone, Serialize)]
pub struct Statistics {
    pub segments: usize,
    pub groups: usize,
    pub content_sections: usize,
    pub inflated_bytes: u64,
    pub trailing_padding_bytes: usize,
    pub opaque_terminal_bytes: usize,
    pub opaque_terminal_sha256: String,
}
struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("partition marker overflow"))?;
        let b = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| anyhow::anyhow!("truncated partition marker at {}", self.pos))?;
        self.pos = end;
        Ok(b)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into()?))
    }
}
/// The member of `inflated` at `offset`, and its index among the stream's
/// members, where it is the whole gzip member `compressed`, as the decoder in
/// [`walk_inflated`] would read it: a header with no optional fields, the
/// DEFLATE stream, then a CRC and ISIZE that match the member, ending at the
/// segment's end, within the group budget.
fn whole_member<'a>(
    inflated: &'a InflatedStream,
    offset: usize,
    compressed: &[u8],
    max_group_bytes: usize,
) -> Option<(usize, &'a [u8])> {
    let (index, member) = inflated.member_index(offset)?;
    let consumed = inflated.member_consumed(index)?;
    let trailer = compressed.get(consumed..)?;
    if compressed.get(3) != Some(&0) || trailer.len() != 8 || member.len() > max_group_bytes {
        return None;
    }
    let crc = inflated.member_crc_at(offset)?;
    (trailer[..4] == crc.to_le_bytes() && trailer[4..] == (member.len() as u32).to_le_bytes())
        .then_some((index, member))
}
/// A continuation group's bytes while its segments are joined: borrowed from
/// the inflated stream when they are consecutive whole members of it, which
/// are stored one after the other, and copied otherwise (#1075).
struct Group<'a> {
    data: Cow<'a, [u8]>,
    /// The first and last member of the stream that `data` is the span of,
    /// while it is one.
    span: Option<(usize, usize)>,
    /// The walk's `wanted` refused the group: none of its segments is
    /// inflated and `data` stays empty ([`walk_selected`]).
    skipped: bool,
}
/// Walk a checksum-prepared partition. Each callback receives a complete
/// continuation group, not a claimed live element. Maximum reassembled group
/// size is an explicit caller budget. Gzip CRC, ISIZE, boundary, checkback and
/// continuation flags are checked before a group is exposed.
pub fn walk(
    prepared: &[u8],
    registry: &Registry,
    max_group_bytes: usize,
    callback: impl FnMut(&GroupSource, &[u8]) -> Result<()>,
) -> Result<Statistics> {
    walk_inflated(prepared, None, registry, max_group_bytes, callback)
}
/// [`walk`], taking each segment's inflated bytes from `inflated`, the same
/// stream's members inflated once for every reader of the file
/// ([`crate::RevitFile::inflated_partition`]), where it holds them, rather
/// than inflating them again. A member is taken only where it is the
/// whole segment, with a CRC and ISIZE that match it; any other segment is
/// inflated and checked as [`walk`] does.
// Tracker: B82.
pub fn walk_inflated(
    prepared: &[u8],
    inflated: Option<&InflatedStream>,
    registry: &Registry,
    max_group_bytes: usize,
    callback: impl FnMut(&GroupSource, &[u8]) -> Result<()>,
) -> Result<Statistics> {
    walk_selected(
        prepared,
        inflated,
        registry,
        max_group_bytes,
        |_| true,
        callback,
    )
}
/// [`walk_inflated`], inflating only the groups `wanted` takes. `wanted` is
/// asked at each group's first segment, before it is inflated, and sees the
/// group's channel, content key and `first_marker_offset`; its declared counts
/// are the first segment's alone. A group it refuses is never inflated and
/// never reaches `callback`: its markers, continuation flags, channel, content
/// key and checkback are checked as every group's are, and its gzip members,
/// their CRC and ISIZE and the group budget are not, since none of its bytes is
/// read. [`Statistics::inflated_bytes`] counts the groups inflated. For a reader
/// that knows from an earlier walk of the same stream which groups hold the
/// records it reads (#1694).
pub fn walk_selected(
    prepared: &[u8],
    inflated: Option<&InflatedStream>,
    registry: &Registry,
    max_group_bytes: usize,
    mut wanted: impl FnMut(&GroupSource) -> bool,
    mut callback: impl FnMut(&GroupSource, &[u8]) -> Result<()>,
) -> Result<Statistics> {
    ensure!(max_group_bytes > 0, "zero partition group budget");
    if registry.named("SegmentMarker").is_none() {
        if let Some(header) =
            le_bytes::u32_at(prepared, 0).filter(|header| SINGLE_MEMBER_HEADERS.contains(header))
        {
            return walk_single_member(
                prepared,
                inflated,
                max_group_bytes,
                header == SINGLE_MEMBER_HEADERS[1],
                wanted,
                callback,
            );
        }
    }
    let tag = |name: &str| {
        registry
            .named(name)
            .map(|c| c.tag)
            .ok_or_else(|| anyhow::anyhow!("partition schema class absent: {name}"))
    };
    // Revit 2011's schema has none of the marker classes: its partitions
    // write the same segments with no class tag (see `TAGLESS_HEADER`).
    let tagless = registry.named("SegmentMarker").is_none()
        && le_bytes::u32_at(prepared, 0) == Some(TAGLESS_HEADER);
    let (content_tag, content_key_tag, segment_tag, checkback_tag) = if tagless {
        (None, None, None, None)
    } else {
        (
            Some(tag("ContentMarker")?),
            Some(tag("ContentKey")?),
            Some(tag("SegmentMarker")?),
            Some(tag("SegmentCheckback")?),
        )
    };
    // The 2016 and 2017 schemas have no `SignatureMarker` class and their
    // partitions write none (#421); it is required only where it is met.
    let signature_tag = registry.named("SignatureMarker").map(|c| c.tag);
    let mut r = Reader {
        bytes: prepared,
        pos: 0,
    };
    r.take(8)?;
    let mut stats = Statistics::default();
    let mut content_key = None;
    let mut content_element_count = None;
    let mut last_size = None;
    let mut active: Option<(GroupSource, Group<'_>)> = None;
    let mut pending_tagless: Option<(u32, u32, u32, u32)> = None;
    loop {
        let offset = r.pos;
        if tagless {
            let flags = r.u32()?;
            if flags == 0 {
                // The terminal: what follows is opaque, as after 2012's
                // terminal content marker.
                ensure!(active.is_none(), "partition ends in a continued segment");
                let tail = &prepared[offset..];
                ensure!(
                    tail.len() <= crate::compression::REVIT_STORED_PAGE_BYTES,
                    "partition opaque terminal exceeds one storage page"
                );
                stats.trailing_padding_bytes = tail.iter().take_while(|&&v| v == 0).count();
                stats.opaque_terminal_bytes = tail.len();
                stats.opaque_terminal_sha256 = Sha256::digest(tail)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                return Ok(stats);
            }
            let size = r.u32()?;
            let raw = r.u32()?;
            let count = r.u32()?;
            // Read below as a tagged segment is, from these four words.
            pending_tagless = Some((flags, count, size, raw));
        }
        let next = if tagless { 0 } else { r.u16()? };
        if pending_tagless.is_none() && Some(next) == content_tag {
            ensure!(
                active.is_none(),
                "content boundary interrupts continued segment"
            );
            let token = r.u32()?;
            let count = if token == 0 {
                content_key = None;
                content_element_count = None;
                r.u32()?
            } else {
                ensure!(
                    token == u32::MAX && Some(r.u16()?) == content_key_tag,
                    "unsupported content key pointer"
                );
                let count = r.u32()?;
                content_key = Some(r.take(16)?.try_into()?);
                content_element_count = Some(count);
                count
            };
            if token == 0 && count == u32::MAX {
                let tail = &prepared[r.pos..];
                ensure!(
                    tail.len() <= crate::compression::REVIT_STORED_PAGE_BYTES,
                    "partition opaque terminal exceeds one storage page"
                );
                stats.trailing_padding_bytes = tail.iter().take_while(|&&v| v == 0).count();
                stats.opaque_terminal_bytes = tail.len();
                stats.opaque_terminal_sha256 = Sha256::digest(tail)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>();
                return Ok(stats);
            }
            stats.content_sections += 1;
        } else if pending_tagless.is_some() || Some(next) == segment_tag {
            let (flags, count, size, raw) = match pending_tagless.take() {
                Some(words) => words,
                None => (r.u32()?, r.u32()?, r.u32()?, r.u32()?),
            };
            if size == 0 {
                ensure!(
                    flags == 0 && count == 0 && raw == 0 && active.is_none(),
                    "invalid empty segment marker"
                );
                continue;
            }
            // `m_continuationBits` is `(n << 2) | flags`: flag 1 continues the
            // previous segment, flag 2 continues into the next. `n` is 1 on
            // every segment from Revit 2018 on and 100 or more before, rising
            // through a stream (#421); it is not read beyond being set.
            ensure!(
                flags >> 2 != 0 && size >= 18,
                "unsupported segment flags/size at {offset}"
            );
            let channel = r.u64()?;
            let compressed_at = r.pos;
            let compressed = r.take(size as usize - 8)?;
            let from_previous = flags & 1 != 0;
            let to_next = flags & 2 != 0;
            // A continuation takes its group's answer; a segment whose
            // continuation flag disagrees with the walk is inflated, and
            // refused by the check below as it always was.
            let skipped = match &active {
                Some((_, group)) if from_previous => group.skipped,
                None if !from_previous => !wanted(&GroupSource {
                    content_key,
                    content_element_count,
                    channel,
                    first_marker_offset: offset,
                    segment_count: 1,
                    declared_objects: u64::from(count),
                    declared_body_bytes: u64::from(raw),
                    inflated_offset: None,
                }),
                _ => false,
            };
            let (bytes, member_index) = match inflated
                .filter(|_| !skipped)
                .and_then(|stream| whole_member(stream, compressed_at, compressed, max_group_bytes))
            {
                Some((index, member)) => (Cow::Borrowed(member), Some(index)),
                None if skipped => (Cow::Borrowed(&[][..]), None),
                None => {
                    let mut decoder = flate2::bufread::GzDecoder::new(compressed);
                    let mut bytes = Vec::new();
                    (&mut decoder)
                        .take((max_group_bytes as u64).saturating_add(1))
                        .read_to_end(&mut bytes)?;
                    ensure!(
                        bytes.len() <= max_group_bytes,
                        "inflated segment group budget exceeded"
                    );
                    ensure!(
                        decoder.get_ref().is_empty(),
                        "gzip does not consume exact declared segment boundary"
                    );
                    (Cow::Owned(bytes), None)
                }
            };
            stats.segments += 1;
            stats.inflated_bytes += bytes.len() as u64;
            last_size = Some(size);
            ensure!(
                from_previous == active.is_some(),
                "segment continuation state mismatch at {offset}"
            );
            if let Some((source, group)) = &mut active {
                ensure!(
                    source.channel == channel && source.content_key == content_key,
                    "continuation channel/content mismatch"
                );
                ensure!(
                    group
                        .data
                        .len()
                        .checked_add(bytes.len())
                        .is_some_and(|n| n <= max_group_bytes),
                    "reassembled group budget exceeded"
                );
                // The next member of the stream continues the span: the group
                // is that much more of the stream's bytes, not a copy.
                let continued = match (group.span, member_index, inflated) {
                    (Some((first, last)), Some(index), Some(stream))
                        if last.checked_add(1) == Some(index) =>
                    {
                        stream
                            .members_span(first, index)
                            .map(|span| (first, index, span))
                    }
                    _ => None,
                };
                // A refused group has no member to continue and holds nothing.
                if let Some((first, index, span)) = continued {
                    group.data = Cow::Borrowed(span);
                    group.span = Some((first, index));
                } else if !group.skipped {
                    group.span = None;
                    group.data.to_mut().extend_from_slice(&bytes);
                }
                source.segment_count += 1;
                source.declared_objects += u64::from(count);
                source.declared_body_bytes += u64::from(raw);
            } else {
                active = Some((
                    GroupSource {
                        content_key,
                        content_element_count,
                        channel,
                        first_marker_offset: offset,
                        segment_count: 1,
                        declared_objects: u64::from(count),
                        declared_body_bytes: u64::from(raw),
                        inflated_offset: None,
                    },
                    Group {
                        data: bytes,
                        span: member_index.map(|index| (index, index)),
                        skipped,
                    },
                ));
            }
            if !to_next {
                let (mut source, group) = active.take().unwrap();
                if !group.skipped {
                    source.inflated_offset = match (group.span, inflated) {
                        (Some((first, _)), Some(stream)) => stream.member_start(first),
                        _ => None,
                    };
                    callback(&source, &group.data)?;
                }
                stats.groups += 1;
            }
            // A tagless segment is followed by its checkback at once.
            if tagless {
                ensure!(
                    last_size == Some(r.u32()?),
                    "segment checkback mismatch after {offset}"
                );
                last_size = None;
            }
        } else if Some(next) == checkback_tag {
            ensure!(
                last_size == Some(r.u32()?),
                "segment checkback mismatch at {offset}"
            );
            last_size = None;
        } else if Some(next) == signature_tag {
            ensure!(active.is_none(), "signature interrupts continued segment");
            let count = r.u32()? as usize;
            ensure!(count <= 1_000_000, "partition signature budget exceeded");
            r.take(count)?;
            let units = r.u32()? as usize;
            ensure!(
                units <= 1_000_000,
                "partition signature string budget exceeded"
            );
            let text = le_bytes::u16_units(r.take(units * 2)?).collect::<Vec<_>>();
            String::from_utf16(&text)?;
        } else {
            anyhow::bail!("unsupported partition marker {next} at {offset}");
        }
    }
}

/// One section of a Revit 2008 to 2010 partition's member: where its
/// records' bytes start and end (without the closing record), their count
/// and their bodies' bytes.
struct Section {
    start: usize,
    end: usize,
    records: u64,
    body_bytes: u64,
}

/// The records of the section at `pos` of `member`, `with_id` saying whether
/// each opens with its id (channel 101 always; 102 and 103 from 2009) and
/// `word` whether a word follows the id (channels 102 and 103). With
/// `expected`, the section holds exactly that many records, and with
/// `ids` their ids are those of channel 101's records in order.
fn section(
    member: &[u8],
    mut pos: usize,
    with_id: bool,
    word: bool,
    expected: Option<&[u32]>,
    ids: &mut Vec<u32>,
) -> Result<(Section, usize)> {
    let at = |pos: usize| {
        le_bytes::u32_at(member, pos)
            .ok_or_else(|| anyhow::anyhow!("truncated partition record at {pos}"))
    };
    let start = pos;
    let header = 4 * (usize::from(with_id) + usize::from(word) + 1);
    let mut records = 0u64;
    let mut body_bytes = 0u64;
    loop {
        let id = with_id.then(|| at(pos)).transpose()?;
        let length = at(pos + header - 4)? as usize;
        let end = pos
            .checked_add(header)
            .and_then(|start| start.checked_add(length))
            .ok_or_else(|| anyhow::anyhow!("partition record size overflow"))?;
        ensure!(
            at(end)? as usize == length,
            "partition record dual lengths disagree at {pos}"
        );
        let index = usize::try_from(records)?;
        let closing = match expected {
            // The section is as long as channel 101's: the record after the
            // last is its closing record.
            Some(expected) => index == expected.len(),
            None => id == Some(u32::MAX),
        };
        if closing {
            ensure!(
                length == 0
                    && (!with_id || id == Some(u32::MAX))
                    && (!word || at(pos + 4 * usize::from(with_id))? == 1),
                "partition section does not close at {pos}"
            );
            return Ok((
                Section {
                    start,
                    end: pos,
                    records,
                    body_bytes,
                },
                end + 4,
            ));
        }
        match (expected, id) {
            (Some(expected), Some(id)) => ensure!(
                expected[index] == id,
                "partition section lists another element at {pos}"
            ),
            (None, Some(id)) => ids.push(id),
            _ => {}
        }
        records += 1;
        body_bytes += length as u64;
        pos = end + 4;
    }
}

/// [`walk_selected`] on a Revit 2008 to 2010 partition
/// ([`SINGLE_MEMBER_HEADERS`]): its member inflated, each of its three
/// sections a group of its channel. `with_ids` is whether the sections of
/// channels 102 and 103 write their ids (2009 and 2010); without, each
/// record is given channel 101's id in the same place, in a copy.
fn walk_single_member(
    prepared: &[u8],
    inflated: Option<&InflatedStream>,
    max_group_bytes: usize,
    with_ids: bool,
    mut wanted: impl FnMut(&GroupSource) -> bool,
    mut callback: impl FnMut(&GroupSource, &[u8]) -> Result<()>,
) -> Result<Statistics> {
    const MEMBER_AT: usize = 8;
    let compressed = prepared
        .get(MEMBER_AT..)
        .ok_or_else(|| anyhow::anyhow!("truncated partition header"))?;
    // The handle's copy of the member, where it holds it whole.
    let shared = inflated.and_then(|stream| {
        let (index, _) = stream.member_index(MEMBER_AT)?;
        let length = stream.member_consumed(index)?.checked_add(8)?;
        let (index, member) = whole_member(
            stream,
            MEMBER_AT,
            compressed.get(..length)?,
            max_group_bytes,
        )?;
        Some((member, length, stream.member_start(index)))
    });
    let (member, consumed, base): (Cow<'_, [u8]>, usize, Option<usize>) = match shared {
        Some((member, length, base)) => (Cow::Borrowed(member), length, base),
        None => {
            let mut decoder = flate2::bufread::GzDecoder::new(compressed);
            let mut bytes = Vec::new();
            (&mut decoder)
                .take((max_group_bytes as u64).saturating_add(1))
                .read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() <= max_group_bytes,
                "inflated partition member budget exceeded"
            );
            let consumed = compressed.len() - decoder.get_ref().len();
            (Cow::Owned(bytes), consumed, None)
        }
    };
    let tail = &compressed[consumed..];
    ensure!(
        tail.len() <= crate::compression::REVIT_STORED_PAGE_BYTES,
        "partition opaque terminal exceeds one storage page"
    );
    let mut ids = Vec::new();
    let (first, pos) = section(&member, 0, true, false, None, &mut ids)?;
    let (second, pos) = section(&member, pos, with_ids, true, Some(&ids), &mut Vec::new())?;
    let (third, pos) = section(&member, pos, with_ids, true, Some(&ids), &mut Vec::new())?;
    ensure!(
        member.len().checked_sub(pos) == Some(4) && le_bytes::u32_at(&member, pos) == Some(0),
        "partition member does not end after its third section"
    );
    let mut stats = Statistics {
        segments: 1,
        inflated_bytes: member.len() as u64,
        trailing_padding_bytes: tail.iter().take_while(|&&v| v == 0).count(),
        opaque_terminal_bytes: tail.len(),
        opaque_terminal_sha256: Sha256::digest(tail)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>(),
        ..Default::default()
    };
    for (channel, section) in [(101u64, first), (102, second), (103, third)] {
        let written = channel == 101 || with_ids;
        let source = GroupSource {
            content_key: None,
            content_element_count: None,
            channel,
            // Distinct for each section and the same on every walk.
            first_marker_offset: MEMBER_AT + section.start,
            segment_count: 1,
            declared_objects: section.records,
            declared_body_bytes: section.body_bytes,
            inflated_offset: base
                .filter(|_| written)
                .and_then(|base| base.checked_add(section.start)),
        };
        stats.groups += 1;
        if !wanted(&source) {
            continue;
        }
        let bytes = &member[section.start..section.end];
        if written {
            callback(&source, bytes)?;
            continue;
        }
        // Revit 2008: each record given its id, as 2009 writes it.
        let mut copy = Vec::with_capacity(bytes.len() + 4 * ids.len());
        let mut pos = 0;
        for id in &ids {
            let length = le_bytes::u32_at(bytes, pos + 4)
                .ok_or_else(|| anyhow::anyhow!("truncated partition record"))?
                as usize;
            let next = pos + 8 + length + 4;
            copy.extend_from_slice(&id.to_le_bytes());
            copy.extend_from_slice(&bytes[pos..next]);
            pos = next;
        }
        callback(&source, &copy)?;
    }
    Ok(stats)
}
