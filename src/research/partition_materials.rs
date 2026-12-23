//! Material names, shading colours and transparency (RE-53).
//!
//! From Revit 2015 on they are read from each material's own native record
//! ([`material_records`], RE-547). What follows is how they are found in the bytes, which
//! stands for the releases before.
//!
//! A Revit material is serialised as an object `01 00 00 00 · u64 id` whose
//! class tag sits [`MATERIAL_TAG_OFFSET`] bytes past the id: `0x0a28` on
//! Revit 2024 and `0x0a6b` on Revit 2025 ([`material_object_tag`]). Some of
//! these objects open with the element-data header
//! ([`crate::partition_names::element_data_header`]), which ends in the same
//! `01 00 00 00 · u64 id`; others, the materials families bring with them,
//! sit inside another element's data. Found by the tag, they number exactly
//! the `OST_Materials` records on every file measured.
//!
//! The first frame of this shape after the id holds the material's shading
//! ([`appearance_at`]):
//!
//! ```text
//! ff ff ff ff ff ff ff ff
//! f32   transparency, 0 to 1
//! f32   0.5 on every material measured
//! 4 ×   u32 COLORREF   pattern colours
//! u32   COLORREF       shading colour, r g b 00
//! u32   shininess, 64 by default
//! ```
//!
//! Colour and transparency equal the `IfcSurfaceStyleRendering` Revit's own
//! IFC4 export gives the same material on 123 of 123 materials across
//! Snowdon Towers, Core Interior, RE1 Architecture, Projeto1 and
//! teste_export_2025.
//!
//! Names (RE-58, [`name_at`]) come from the same object: its own name field
//! after the class tag, else a framed string or a name parameter entry
//! further on. Not every material's name is found.

use crate::graph_value::Fv;
use crate::le_bytes;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::{Result, RevitFile};
use std::collections::{BTreeMap, BTreeSet};

/// Releases these layouts are measured on.
pub const MATERIALS_SUPPORTED_REVIT_VERSIONS: &[u32] = &[2024, 2025, 2026, 2027];

/// Offset past a material's ElementId of its object's class tag.
pub const MATERIAL_TAG_OFFSET: usize = 0x47;

/// How far past the id the shading frame is looked for.
pub const APPEARANCE_WINDOW: usize = 0x2000;

/// The material object class tag of `revit_version`, or `None` where it is
/// not measured.
pub fn material_object_tag(revit_version: u32) -> Option<[u8; 2]> {
    match revit_version {
        2024 => Some([0x28, 0x0a]),
        2025 => Some([0x6b, 0x0a]),
        2026 => Some([0x9c, 0x0a]),
        2027 => Some([0xcc, 0x0a]),
        _ => None,
    }
}

/// A material's shading as Revit's shaded views and its IFC export use it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialAppearance {
    /// Shading colour, sRGB.
    pub rgb: [u8; 3],
    /// 0 opaque to 1 fully transparent.
    pub transparency: f32,
    /// Revit's shininess, 0 to 128.
    pub shininess: u32,
}

impl MaterialAppearance {
    /// The colour packed as `0x00BBGGRR`, as [`crate::ifc::MaterialInfo`]
    /// carries it.
    pub fn color_packed(&self) -> u32 {
        u32::from(self.rgb[0]) | (u32::from(self.rgb[1]) << 8) | (u32::from(self.rgb[2]) << 16)
    }
}

/// A material as its own record holds it (RE-547): the `Material` of its `MaterialElem`.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialRecord {
    /// Its name as Revit gives it: `m_name`, from after its first colon where it has one.
    pub name: String,
    /// `m_name` as it's saved.
    pub saved_name: String,
    /// `m_color`, `m_transparency` and `m_shininess`, `None` where one is out of range.
    pub appearance: Option<MaterialAppearance>,
}

/// A material's saved name as Revit's API and its IFC export give it: from after its first
/// colon (RE-547 section 5). Revit takes no colon in a name that's typed, so few have one.
fn shown_name(saved: &str) -> &str {
    match saved.split_once(':') {
        Some((_, shown)) if !shown.is_empty() => shown,
        _ => saved,
    }
}

impl MaterialRecord {
    fn read(material: &Fv) -> Option<Self> {
        let name = material.get("m_name")?.as_str()?;
        let appearance = || {
            let colour = u32::try_from(material.get("m_color")?.as_u64()?).ok()?;
            let [red, green, blue, 0] = colour.to_le_bytes() else {
                return None;
            };
            let transparency = material.get("m_transparency")?.as_f64()?;
            Some(MaterialAppearance {
                rgb: [red, green, blue],
                transparency: Some(transparency as f32).filter(|t| (0.0..=1.0).contains(t))?,
                shininess: u32::try_from(material.get("m_shininess")?.as_u64()?).ok()?,
            })
        };
        (!name.is_empty()).then(|| Self {
            name: shown_name(name).to_string(),
            saved_name: name.to_string(),
            appearance: appearance(),
        })
    }
}

/// The fields [`material_records`] reads.
fn material_record_fields(class: &str) -> Option<&'static [&'static str]> {
    Some(match class {
        "MaterialElem" => &["m_id", "m_name", "m_color", "m_transparency", "m_shininess"],
        _ => &["m_id"],
    })
}

/// Every material of the file as its own record holds it, by ElementId (RE-547). On the 47
/// files measured each material has one record, and every record a name. Empty on a release
/// outside [`NATIVE_RELEASES`] and where the records can't be read. Memoised on the handle.
pub fn material_records(rf: &mut RevitFile) -> std::sync::Arc<BTreeMap<u32, MaterialRecord>> {
    if let Some(read) = rf.cached_material_records() {
        return read;
    }
    let mut materials = BTreeMap::new();
    let options = Options {
        selected_classes: BTreeSet::from(["MaterialElem".to_string()]),
        graph_fields: Some(material_record_fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let read = extract_graphs(rf, &options, |record| {
        let material = record.graph.as_ref().and_then(|graph| {
            graph
                .objects
                .iter()
                .find(|object| object.class_name == "Material")
        });
        if let (Ok(id), Some(material)) = (u32::try_from(record.identity.element_id), material) {
            materials.extend(MaterialRecord::read(&material.fields).map(|read| (id, read)));
        }
        Ok(())
    });
    if read.is_err() {
        materials.clear();
    }
    let materials = std::sync::Arc::new(materials);
    rf.cache_material_records(std::sync::Arc::clone(&materials));
    materials
}

/// The names of those of `declared` that have a material's record, `None` where no record
/// is read.
fn recorded_names(rf: &mut RevitFile, declared: &BTreeSet<u32>) -> Option<BTreeMap<u32, String>> {
    let records = material_records(rf);
    (!records.is_empty()).then(|| {
        records
            .iter()
            .filter(|(id, _)| declared.contains(id))
            .map(|(id, material)| (*id, material.name.clone()))
            .collect()
    })
}

/// The shading frame whose colour starts at `at`.
fn frame_at(buf: &[u8], at: usize) -> Option<MaterialAppearance> {
    let start = at.checked_sub(32)?;
    if buf.get(start..start + 8)? != [0xff; 8] {
        return None;
    }
    let transparency = le_bytes::f32_at(buf, at - 24)?;
    let second = le_bytes::f32_at(buf, at - 20)?;
    // A run of `ff` longer than 8 also frames a read a few bytes early,
    // whose floats are subnormal: Core Interior's Glass reads 2.35e-38 and
    // black there, 0.75 and blue three bytes on.
    let plausible = |v: f32| (0.0..=1.0).contains(&v) && (v == 0.0 || v.is_normal());
    if !plausible(transparency) || !plausible(second) {
        return None;
    }
    // Each COLORREF's high byte is zero.
    for high in [at - 13, at - 9, at - 5, at - 1, at + 3] {
        if *buf.get(high)? != 0 {
            return None;
        }
    }
    let shininess = le_bytes::u32_at(buf, at + 4)?;
    Some(MaterialAppearance {
        rgb: [buf[at], buf[at + 1], buf[at + 2]],
        transparency,
        shininess,
    })
}

/// The Revit 2023 shading frame whose colour starts at `at` (RE-116): the
/// transparency and 0.5 as on 2024, then four pattern slots of `u32`
/// ElementId (`ff` × 4 when unset) and `u32` COLORREF, eight bytes each
/// where 2024 keeps four bare COLORREFs, then the shading colour and the
/// shininess. A material that opens its own data frames it with `ff ff ff
/// ff 9b 0b`; a family's own material does not, so the frame is known by
/// its 0.5 and its slots instead. Revit 2018 and earlier write two slots, not
/// four ([`pattern_slots_32`]), and Revit 2008 to 2013 two `u32`
/// ElementIds between the 0.5 and the slots ([`shading_ids_32`]).
fn frame_at_2023(buf: &[u8], at: usize, slots: usize, ids: usize) -> Option<MaterialAppearance> {
    let slots_at = at.checked_sub(8 * slots)?;
    let ids_at = slots_at.checked_sub(4 * ids)?;
    let transparency = le_bytes::f32_at(buf, ids_at.checked_sub(8)?)?;
    let second = le_bytes::f32_at(buf, ids_at - 4)?;
    let plausible = |v: f32| (0.0..=1.0).contains(&v) && (v == 0.0 || v.is_normal());
    if !plausible(transparency) || second != 0.5 {
        return None;
    }
    for id_at in (ids_at..slots_at).step_by(4) {
        let id = le_bytes::u32_at(buf, id_at)?;
        if id != u32::MAX && id >= 0x0100_0000 {
            return None;
        }
    }
    for slot in (slots_at..at).step_by(8) {
        let id = le_bytes::u32_at(buf, slot)?;
        if id != u32::MAX && id >= 0x0100_0000 {
            return None;
        }
        if *buf.get(slot + 7)? != 0 {
            return None;
        }
    }
    if *buf.get(at + 3)? != 0 {
        return None;
    }
    let shininess = le_bytes::u32_at(buf, at + 4)?;
    Some(MaterialAppearance {
        rgb: [buf[at], buf[at + 1], buf[at + 2]],
        transparency,
        shininess,
    })
}

/// The pattern slots of a 32-bit release's shading frame: four, the
/// foreground and background of the surface and cut patterns, from Revit
/// 2019 on, and two before (measured on 2011 to 2018), one pattern of each.
/// Autodesk's 2017 `rac_basic` frames each material of its 2019 copy with
/// the same bytes, but for the two slots it lacks (RE-181); Autodesk's 2013
/// `rac_advanced` frames its 2015 copy's two (RE-259).
pub fn pattern_slots_32(revit_version: u32) -> usize {
    if revit_version < 2019 { 2 } else { 4 }
}

/// The `u32` ElementIds a 32-bit release's shading frame holds between the
/// 0.5 and the pattern slots: two on Revit 2008 to 2013, `ff` × 4 when
/// unset, and none from Revit 2014 on. Every frame of the local 2008 and
/// 2009 files holds them too (58 and 79 frames, RE-260). Autodesk's 2013
/// `rac_advanced_sample_project` frames Carbon Steel as `00 00 00 3f · ff
/// ff ff ff ff ff ff ff ·` then its 2015 copy's two slots and colour; one
/// of its materials sets the second id.
pub fn shading_ids_32(revit_version: u32) -> usize {
    if revit_version < 2014 { 2 } else { 0 }
}

/// The first shading frame after the material ElementId at `id_at`.
pub fn appearance_at(buf: &[u8], id_at: usize) -> Option<MaterialAppearance> {
    let from = id_at.checked_add(8 + 32)?;
    let to = id_at
        .saturating_add(APPEARANCE_WINDOW)
        .min(buf.len().saturating_sub(8));
    (from..to).find_map(|at| frame_at(buf, at))
}

/// Every material's shading, by ElementId, from its own record
/// ([`material_records`], RE-547), or, where none is read, from every
/// partition. Only ids in `declared` count; an id whose copies disagree is
/// dropped. Empty
/// for a release the layout is not measured on. Memoised on the handle by
/// release and `declared`, as [`scan_material_names`] is.
pub fn scan_material_appearances(
    rf: &mut RevitFile,
    revit_version: u32,
    declared: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, MaterialAppearance>> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    declared.hash(&mut hasher);
    let key = (revit_version, hasher.finish());
    if let Some(cached) = rf.cached_material_appearances(key) {
        return Ok((*cached).clone());
    }
    let appearances = scan_material_appearances_uncached(rf, revit_version, declared)?;
    rf.cache_material_appearances(key, std::sync::Arc::new(appearances.clone()));
    Ok(appearances)
}

/// [`scan_material_appearances`], read afresh.
fn scan_material_appearances_uncached(
    rf: &mut RevitFile,
    revit_version: u32,
    declared: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, MaterialAppearance>> {
    let records = material_records(rf);
    if !records.is_empty() {
        return Ok(records
            .iter()
            .filter(|(id, _)| declared.contains(id))
            .filter_map(|(id, material)| Some((*id, material.appearance?)))
            .collect());
    }
    if let Some(tags) = crate::partition_element_records_2023::schema_tags(revit_version) {
        return Ok(scan_material_appearances_2023(
            rf,
            tags.material,
            pattern_slots_32(revit_version),
            shading_ids_32(revit_version),
            declared,
        ));
    }
    let Some(tag) = material_object_tag(revit_version) else {
        return Ok(BTreeMap::new());
    };
    let mut found: BTreeMap<u32, Option<MaterialAppearance>> = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for at in memchr::memmem::find_iter(buf, &[1u8, 0, 0, 0]) {
            let id_at = at + 4;
            let tag_at = id_at + MATERIAL_TAG_OFFSET;
            if buf.get(tag_at..tag_at + 2) != Some(&tag[..]) {
                continue;
            }
            let Some(id) = le_bytes::u64_at(buf, id_at)
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| declared.contains(id))
            else {
                continue;
            };
            let Some(appearance) = appearance_at(buf, id_at) else {
                continue;
            };
            match found.get_mut(&id) {
                None => {
                    found.insert(id, Some(appearance));
                }
                Some(held) => {
                    if held.as_ref() != Some(&appearance) {
                        *held = None;
                    }
                }
            }
        }
    }
    Ok(found
        .into_iter()
        .filter_map(|(id, appearance)| appearance.map(|a| (id, a)))
        .collect())
}

/// How far past a material's ElementId its name is looked for.
pub const NAME_WINDOW: usize = 0x1000;

/// The BuiltInParameter some materials keep their name under: the entry
/// `i64 -1001203 · u32 0 · u32 n · UTF-16 × n`.
pub const NAME_PARAMETER: i64 = -1_001_203;

/// The tag of the framed string (`ff ff ff ff · tag · u32 n · UTF-16 × n`)
/// that holds a material's name on `revit_version`.
pub fn material_name_frame_tag(revit_version: u32) -> Option<[u8; 2]> {
    match revit_version {
        2024 => Some([0x49, 0x01]),
        2025 => Some([0x5c, 0x01]),
        2026 => Some([0x64, 0x01]),
        2027 => Some([0x68, 0x01]),
        _ => None,
    }
}

/// The `n` UTF-16 code units at `at`, when they are a name: 1 to 256 of
/// them, none a control character or a noncharacter, and valid UTF-16.
fn utf16_name(buf: &[u8], at: usize, n: u32) -> Option<String> {
    let n = usize::try_from(n).ok().filter(|n| (1..=256).contains(n))?;
    let bytes = buf.get(at..at.checked_add(2 * n)?)?;
    let units: Vec<u16> = le_bytes::u16_units(bytes).collect();
    if units.iter().any(|u| !(0x20..0xfffe).contains(u)) {
        return None;
    }
    String::from_utf16(&units).ok()
}

fn is_builtin_parameter(id: i64) -> bool {
    (-2_000_000..=-1_000_000).contains(&id)
}

/// The tag after `ff ff ff ff` that ends a material's own name on
/// `revit_version`.
pub fn material_name_end_tag(revit_version: u32) -> Option<[u8; 2]> {
    match revit_version {
        2024 => Some([0x17, 0x0c]),
        2025 => Some([0x6b, 0x0c]),
        2026 => Some([0xac, 0x0c]),
        2027 => Some([0xe0, 0x0c]),
        _ => None,
    }
}

/// The name that ends at the first `ff ff ff ff` and
/// [`material_name_end_tag`] past the class tag: the one `u32 n · UTF-16 ×
/// n` whose last unit sits right before it. Revit ends a material's own name
/// this way wherever that name sits, past any parameter entries the field
/// holds first.
fn terminated_name(object: &[u8], revit_version: u32) -> Option<String> {
    let end_tag = material_name_end_tag(revit_version)?;
    let terminator = [0xff, 0xff, 0xff, 0xff, end_tag[0], end_tag[1]];
    let from = MATERIAL_TAG_OFFSET + 2;
    let end = from + memchr::memmem::find(object.get(from..)?, &terminator)?;
    let mut names = (1..=256u32).filter_map(|n| {
        let at = end
            .checked_sub(4 + 2 * n as usize)
            .filter(|&at| at >= from)?;
        (le_bytes::u32_at(object, at)? == n)
            .then(|| utf16_name(object, at + 4, n))
            .flatten()
    });
    let name = names.next()?;
    names.next().is_none().then_some(name)
}

/// A material's name from its object at the ElementId `id_at` (RE-58), the
/// first of:
/// - its own name field: after the class tag at [`MATERIAL_TAG_OFFSET`], two
///   to four zero `u32`s, then `u32 n` and the name. A slot followed by a
///   BuiltInParameter id is a parameter entry, not a name;
/// - the name ended by `ff ff ff ff` and [`material_name_end_tag`], found
///   from that end where parameter entries of several kinds come first;
/// - the first string framed with [`material_name_frame_tag`];
/// - the first [`NAME_PARAMETER`] entry.
pub fn name_at(buf: &[u8], id_at: usize, revit_version: u32) -> Option<String> {
    let end = id_at.saturating_add(NAME_WINDOW).min(buf.len());
    let object = buf.get(id_at..end)?;
    let mut at = MATERIAL_TAG_OFFSET + 2;
    let mut zeros = 0;
    while zeros < 4 && le_bytes::u32_at(object, at) == Some(0) {
        at += 4;
        zeros += 1;
    }
    if zeros >= 2 {
        if let Some(n) = le_bytes::u32_at(object, at) {
            if !le_bytes::i64_at(object, at + 4).is_some_and(is_builtin_parameter) {
                if let Some(name) = utf16_name(object, at + 4, n) {
                    return Some(name);
                }
            }
        }
    }
    if let Some(name) = terminated_name(object, revit_version) {
        return Some(name);
    }
    if let Some(tag) = material_name_frame_tag(revit_version) {
        let frame = [0xff, 0xff, 0xff, 0xff, tag[0], tag[1]];
        let framed = memchr::memmem::find_iter(object, &frame).find_map(|hit| {
            let n = le_bytes::u32_at(object, hit + frame.len())?;
            utf16_name(object, hit + frame.len() + 4, n)
        });
        if framed.is_some() {
            return framed;
        }
    }
    let mut entry = NAME_PARAMETER.to_le_bytes().to_vec();
    entry.extend_from_slice(&[0, 0, 0, 0]);
    let parameter = memchr::memmem::find_iter(object, &entry).find_map(|hit| {
        let n = le_bytes::u32_at(object, hit + entry.len())?;
        utf16_name(object, hit + entry.len() + 4, n)
    });
    parameter.or_else(|| closed_name(object))
}

/// Last resort (RE-125): the first string in the object that is closed by
/// eight zero bytes, a `u64` ElementId and `0xff`×8. A material whose own
/// name field is a run of shared-parameter entries (a manufacturer's product,
/// supplier, standard, URL) keeps its name there, after the entries. On the
/// 2026 flowbim.ee house it names the 32 materials no other rule reads, every
/// one a material Revit's export names; it is tried last because on nine
/// other objects it lands on an earlier string.
fn closed_name(object: &[u8]) -> Option<String> {
    (MATERIAL_TAG_OFFSET + 2..object.len().saturating_sub(4)).find_map(|at| {
        let n = le_bytes::u32_at(object, at)?;
        let name = utf16_name(object, at + 4, n)?;
        let after = at + 4 + 2 * usize::try_from(n).ok()?;
        let id = le_bytes::u64_at(object, after + 8)?;
        (object.get(after..after + 8) == Some(&[0u8; 8][..])
            && object.get(after + 16..after + 24) == Some(&[0xffu8; 8][..])
            && u32::try_from(id).is_ok_and(|id| id > 0))
        .then_some(name)
    })
}

/// Every material's name, by ElementId, from its own record
/// ([`material_records`], RE-547), or, where none is read, from every
/// partition (RE-58).
/// Only ids in `declared` count. An id whose copies disagree is dropped,
/// and so is a name read for two or more materials: Revit keeps material
/// names unique, so one of them is misread. Empty for a release the layout
/// is not measured on.
pub fn scan_material_names(
    rf: &mut RevitFile,
    revit_version: u32,
    declared: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, String>> {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    declared.hash(&mut hasher);
    let key = (revit_version, hasher.finish());
    if let Some(cached) = rf.cached_material_names(key) {
        return Ok((*cached).clone());
    }
    let names = scan_material_names_uncached(rf, revit_version, declared)?;
    rf.cache_material_names(key, std::sync::Arc::new(names.clone()));
    Ok(names)
}

/// [`scan_material_names`], read afresh.
fn scan_material_names_uncached(
    rf: &mut RevitFile,
    revit_version: u32,
    declared: &BTreeSet<u32>,
) -> Result<BTreeMap<u32, String>> {
    if let Some(names) = recorded_names(rf, declared) {
        return Ok(names);
    }
    let (Some(tag), Some(_)) = (
        material_object_tag(revit_version),
        material_name_frame_tag(revit_version),
    ) else {
        return Ok(BTreeMap::new());
    };
    let mut found: BTreeMap<u32, Option<String>> = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for at in memchr::memmem::find_iter(buf, &[1u8, 0, 0, 0]) {
            let id_at = at + 4;
            let tag_at = id_at + MATERIAL_TAG_OFFSET;
            if buf.get(tag_at..tag_at + 2) != Some(&tag[..]) {
                continue;
            }
            let Some(id) = le_bytes::u64_at(buf, id_at)
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| declared.contains(id))
            else {
                continue;
            };
            let Some(name) = name_at(buf, id_at, revit_version) else {
                continue;
            };
            match found.get_mut(&id) {
                None => {
                    found.insert(id, Some(name));
                }
                Some(held) => {
                    if held.as_deref() != Some(name.as_str()) {
                        *held = None;
                    }
                }
            }
        }
    }
    let names: BTreeMap<u32, String> = found
        .into_iter()
        .filter_map(|(id, name)| name.map(|n| (id, n)))
        .collect();
    let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names.values() {
        *uses.entry(name.as_str()).or_default() += 1;
    }
    let shared: BTreeSet<String> = uses
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name.to_string())
        .collect();
    Ok(names
        .into_iter()
        .filter(|(_, name)| !shared.contains(name))
        .collect())
}

/// Releases a category's material (RE-91) is read on. Measured on Revit
/// 2024 files and, in [`CATEGORY_MATERIAL_FRAME_2023`]'s layout, on Revit
/// 2023 (RE-115) and 2015 to 2022 (RE-180, RE-181); RE1's 2025 files hold no entry
/// in either layout.
pub const CATEGORY_MATERIAL_SUPPORTED_REVIT_VERSIONS: &[u32] = &[
    2008, 2009, 2010, 2011, 2012, 2013, 2014, 2015, 2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023,
    2024,
];

/// A category's object-styles entry on Revit 2023 (RE-115), after its
/// `BuiltInCategory` (`i32`): an unset `u32`, a `u32` that is 1 or 2 (the
/// entry is held twice), `u32 1`, `ff ff ff ff 3f 01`, eight bytes, then
/// [`CATEGORY_MATERIAL_MARK_2023`] and the material (`u32`, `ff` × 4 when
/// unset). This frame is the bytes from the unset `u32` to the `3f 01`,
/// with the 1-or-2 word skipped. `0x013f` is 2023's tag of `PatternHelper`;
/// 2015 to 2022 write their own (RE-180).
///
/// An entry with no pattern holds a null object (`u32 0`) where the
/// `PatternHelper` object and its eight bytes stand, so the mark is 20 bytes
/// past the category and the material 24 (RE-464): every category of
/// Autodesk's `rac_advanced`, `rme` and `rst` samples of 2015 to 2023, where
/// `rac_basic` holds the patterned entry.
pub const CATEGORY_MATERIAL_FRAME_2023: [u8; 4] = [0xff, 0xff, 0xff, 0xff];
/// See [`CATEGORY_MATERIAL_FRAME_2023`]: `i32 -3000010`, 26 bytes past the
/// category, right before the material.
pub const CATEGORY_MATERIAL_MARK_2023: [u8; 4] = [0x36, 0x39, 0xd2, 0xff];

/// The bytes a category's entry in the document's object styles holds
/// after its `BuiltInCategory` (`i64`), before its material (`u64`): an
/// unset `u64`, `u32 1` and another unset `u64` (RE-91).
pub const CATEGORY_MATERIAL_FRAME: [u8; 20] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xff, 0xff, 0xff,
];

/// The material the document's object styles give `category` (RE-91): the
/// `u64` after its `BuiltInCategory` and [`CATEGORY_MATERIAL_FRAME`]. On
/// Core Interior the Walls entry holds 87, "Default Wall", and Roofs 88,
/// "Default Roof", and every other category is unset; Revit's IFC4 export
/// writes "Default Wall" for each of Core Interior's 356 walls whose layer
/// takes its category's material.
///
/// On Revit 2023 the entry is [`CATEGORY_MATERIAL_FRAME_2023`]'s: on two
/// projects the Walls, Floors and Roofs entries hold the materials Revit's
/// own export writes for their layers that take their category's material
/// (RE-115). An entry with no pattern is read too (RE-464).
///
/// Where the entry is not read, the category's material is the one its
/// graphics styles name ([`native_category_material`], RE-206).
///
/// `None` without the entry or a graphics style naming one, where the entry
/// is unset (0 or all ones), or where copies disagree.
pub fn scan_category_material(
    rf: &mut RevitFile,
    revit_version: u32,
    category: i64,
) -> Result<Option<u32>> {
    let entry = scan_category_material_entry(rf, revit_version, category)?;
    if entry.is_some() {
        return Ok(entry);
    }
    Ok(native_category_material(rf, category).unwrap_or(None))
}

/// The material a category's graphics styles name (RE-206): the
/// `GStyle.m_materialElemId` of each `GStyleElem` whose `m_categoryId` is
/// `category`, where they name exactly one. On Snowdon Towers (2025), whose
/// object-styles Walls entry holds 0 (RE-91), the Walls styles name
/// "Default Wall", the material Revit's IFC4 export writes for the layers
/// that take their category's material. Errs where the native record path
/// does not read the file's release.
pub fn native_category_material(rf: &mut RevitFile, category: i64) -> anyhow::Result<Option<u32>> {
    let styles = match rf.cached_category_style_materials() {
        Some(cached) => cached,
        None => {
            let read = std::sync::Arc::new(category_style_materials(rf)?);
            rf.cache_category_style_materials(std::sync::Arc::clone(&read));
            read
        }
    };
    let mut values = styles.get(&category).into_iter().flatten();
    Ok(match (values.next(), values.next()) {
        (Some(material), None) => Some(*material),
        _ => None,
    })
}

/// The materials each category's graphics styles name, by the category's
/// ElementId (RE-206).
fn category_style_materials(rf: &mut RevitFile) -> anyhow::Result<BTreeMap<i64, BTreeSet<u32>>> {
    let options = Options {
        selected_classes: BTreeSet::from(["GStyleElem".to_string()]),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut out: BTreeMap<i64, BTreeSet<u32>> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = |value: Option<&Fv>| value.and_then(crate::native_json::identifier_i64);
        let Some(category) = graph
            .objects
            .first()
            .and_then(|root| id(root.fields.get("m_categoryId")))
        else {
            return Ok(());
        };
        for object in graph.objects.iter().filter(|o| o.class_name == "GStyle") {
            if let Some(material) =
                id(object.fields.get("m_materialElemId")).and_then(|m| u32::try_from(m).ok())
            {
                out.entry(category).or_default().insert(material);
            }
        }
        Ok(())
    })?;
    Ok(out)
}

/// [`scan_category_material`]'s object-styles entry alone. `None` on a
/// release outside [`CATEGORY_MATERIAL_SUPPORTED_REVIT_VERSIONS`].
fn scan_category_material_entry(
    rf: &mut RevitFile,
    revit_version: u32,
    category: i64,
) -> Result<Option<u32>> {
    if !CATEGORY_MATERIAL_SUPPORTED_REVIT_VERSIONS.contains(&revit_version) {
        return Ok(None);
    }
    if let Some(tags) = crate::partition_element_records_2023::schema_tags(revit_version) {
        return scan_category_material_2023(rf, tags.pattern_helper, category);
    }
    let mut pattern = category.to_le_bytes().to_vec();
    pattern.extend_from_slice(&CATEGORY_MATERIAL_FRAME);
    let mut found: BTreeSet<u64> = BTreeSet::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for at in memchr::memmem::find_iter(buf, &pattern) {
            if let Some(material) = le_bytes::u64_at(buf, at + pattern.len()) {
                found.insert(material);
            }
        }
    }
    let mut values = found.into_iter();
    let (Some(material), None) = (values.next(), values.next()) else {
        return Ok(None);
    };
    Ok(u32::try_from(material)
        .ok()
        .filter(|&id| id != 0 && id != u32::MAX))
}

/// A Revit 2023 material's class tag (RE-113), [`MATERIAL_TAG_OFFSET_2023`]
/// past its `u32` ElementId, behind `00 00 00 · ff ff ff ff`: the place
/// 2024's `0x0a28` has past its `u64` id ([`MATERIAL_TAG_OFFSET`]).
pub const MATERIAL_TAG_2023: [u8; 2] = [0xfb, 0x09];
/// See [`MATERIAL_TAG_2023`].
pub const MATERIAL_TAG_OFFSET_2023: usize = 0x27;

/// Every Revit 2023 material, by ElementId, with its name where it is read
/// (RE-113). A material is an object `01 00 00 00 · u32 id` carrying
/// [`MATERIAL_TAG_2023`], whether it opens an element's data or sits inside
/// another's (a family's own materials); only ids in `declared` count. Its
/// name is its own name field, as RE-58 reads a 2024 one: right after the
/// tag, two to four zero `u32`s, `u32 n` and the name, where no
/// BuiltInParameter id follows the zeros (Revit_IFC5_Einhoven); else the
/// one ending right before the first `ff ff ff ff eb 0b` past the tag, as
/// RE-58 ends a 2024 name before `ff ff ff ff 17 0c` (RE-116);
/// else its first [`NAME_PARAMETER`] entry, `i32 -1001203 · u32 0 · u32 n ·
/// UTF-16 × n`, whose value is a name; else the one its element data gives
/// it ([`crate::partition_names::find_element_data_names_2023`]), which on
/// some materials is an appearance asset's file name instead. An id whose
/// copies disagree has no name, and nor has a name read for two or more
/// materials.
pub fn scan_materials_2023(
    rf: &mut RevitFile,
    declared: &BTreeSet<u32>,
) -> (BTreeSet<u32>, BTreeMap<u32, String>) {
    scan_materials_32(
        rf,
        crate::partition_element_records_2023::REVIT_2023,
        declared,
    )
}

/// [`scan_materials_2023`] on any 32-bit release, Revit 2008 to 2023, with
/// the release's tags of `Material`, `PhysicalParamSet` and `CellList`
/// (RE-180). From Revit 2015 on each material and its name are its own
/// record's ([`material_records`], RE-547). Empty on any other release.
pub fn scan_materials_32(
    rf: &mut RevitFile,
    revit_version: u32,
    declared: &BTreeSet<u32>,
) -> (BTreeSet<u32>, BTreeMap<u32, String>) {
    let Some(tags) = crate::partition_element_records_2023::schema_tags(revit_version) else {
        return (BTreeSet::new(), BTreeMap::new());
    };
    if let Some(names) = recorded_names(rf, declared) {
        return (names.keys().copied().collect(), names);
    }
    let material_tag = tags.material.to_le_bytes();
    const PREFIX: [u8; 7] = [0, 0, 0, 0xff, 0xff, 0xff, 0xff];
    let mut entry = i32::try_from(NAME_PARAMETER)
        .expect("a 32-bit BuiltInParameter")
        .to_le_bytes()
        .to_vec();
    entry.extend_from_slice(&[0, 0, 0, 0]);
    let mut materials = BTreeSet::new();
    let mut found: BTreeMap<u32, Option<String>> = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for tag_at in memchr::memmem::find_iter(buf, &material_tag) {
            let Some(id_at) = tag_at.checked_sub(MATERIAL_TAG_OFFSET_2023) else {
                continue;
            };
            if id_at < 4
                || buf.get(id_at - 4..id_at) != Some(&[1, 0, 0, 0][..])
                || buf.get(tag_at - PREFIX.len()..tag_at) != Some(&PREFIX[..])
            {
                continue;
            }
            let Some(id) = le_bytes::u32_at(buf, id_at).filter(|id| declared.contains(id)) else {
                continue;
            };
            materials.insert(id);
            let end = id_at.saturating_add(NAME_WINDOW).min(buf.len());
            let object = &buf[tag_at + 2..end];
            let name = own_name_field(object)
                .or_else(|| terminated_name_2023(object, tags.physical_param_set))
                .or_else(|| {
                    (revit_version < NAME_BEFORE_PROPERTIES_UNTIL)
                        .then(|| name_before_properties(object))
                        .flatten()
                })
                .or_else(|| {
                    memchr::memmem::find_iter(object, &entry).find_map(|hit| {
                        let n = le_bytes::u32_at(object, hit + entry.len())?;
                        utf16_name(object, hit + entry.len() + 4, n)
                    })
                });
            let Some(name) = name else {
                continue;
            };
            match found.get_mut(&id) {
                None => {
                    found.insert(id, Some(name));
                }
                Some(held) => {
                    if held.as_deref() != Some(name.as_str()) {
                        *held = None;
                    }
                }
            }
        }
    }
    let mut names: BTreeMap<u32, String> = found
        .into_iter()
        .filter_map(|(id, name)| name.map(|n| (id, n)))
        .collect();
    let unnamed: BTreeSet<u32> = materials
        .iter()
        .copied()
        .filter(|id| !names.contains_key(id))
        .collect();
    for stream in rf.partition_stream_names() {
        if let Ok(inflated) = rf.inflated_partition(&stream) {
            for (id, name) in crate::partition_names::find_element_data_names_32(
                inflated.bytes(),
                revit_version,
                &unnamed,
                declared,
            ) {
                names.entry(id).or_insert(name);
            }
        }
    }
    let mut uses: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names.values() {
        *uses.entry(name.as_str()).or_default() += 1;
    }
    let shared: BTreeSet<String> = uses
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(name, _)| name.to_string())
        .collect();
    let names = names
        .into_iter()
        .filter(|(_, name)| !shared.contains(name))
        .collect();
    (materials, names)
}

fn scan_category_material_2023(
    rf: &mut RevitFile,
    pattern_helper: u16,
    category: i64,
) -> Result<Option<u32>> {
    let mut frame = [0xff, 0xff, 0xff, 0xff, 0, 0];
    frame[4..].copy_from_slice(&pattern_helper.to_le_bytes());
    let Ok(category) = i32::try_from(category) else {
        return Ok(None);
    };
    let mut pattern = category.to_le_bytes().to_vec();
    pattern.extend_from_slice(&CATEGORY_MATERIAL_FRAME_2023);
    let mut found: BTreeSet<u32> = BTreeSet::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for at in memchr::memmem::find_iter(buf, &pattern) {
            let entry = |offset: usize, len: usize| buf.get(at + offset..at + offset + len);
            let word = le_bytes::u32_at(buf, at + 8);
            if !matches!(word, Some(1 | 2)) {
                continue;
            }
            let patterned = entry(12, 4) == Some(&[1, 0, 0, 0][..])
                && entry(16, 6) == Some(&frame[..])
                && entry(30, 4) == Some(&CATEGORY_MATERIAL_MARK_2023[..]);
            // RE-464: no pattern, a null object where the PatternHelper stands.
            let unpatterned = entry(16, 4) == Some(&[0, 0, 0, 0][..])
                && entry(20, 4) == Some(&CATEGORY_MATERIAL_MARK_2023[..]);
            let material_at = match (patterned, unpatterned) {
                (true, _) => 34,
                (false, true) => 24,
                (false, false) => continue,
            };
            if let Some(material) = le_bytes::u32_at(buf, at + material_at) {
                found.insert(material);
            }
        }
    }
    let mut values = found.into_iter();
    let (Some(material), None) = (values.next(), values.next()) else {
        return Ok(None);
    };
    Ok(Some(material).filter(|&id| id != 0 && id != u32::MAX))
}

/// [`scan_material_appearances`] on Revit 2023 (RE-116): each material
/// object of [`scan_materials_2023`]'s shape, and its first
/// [`frame_at_2023`] frame.
fn scan_material_appearances_2023(
    rf: &mut RevitFile,
    material: u16,
    slots: usize,
    ids: usize,
    declared: &BTreeSet<u32>,
) -> BTreeMap<u32, MaterialAppearance> {
    const PREFIX: [u8; 7] = [0, 0, 0, 0xff, 0xff, 0xff, 0xff];
    let material_tag = material.to_le_bytes();
    let mut found: BTreeMap<u32, Option<MaterialAppearance>> = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for tag_at in memchr::memmem::find_iter(buf, &material_tag) {
            let Some(id_at) = tag_at.checked_sub(MATERIAL_TAG_OFFSET_2023) else {
                continue;
            };
            if id_at < 4
                || buf.get(id_at - 4..id_at) != Some(&[1, 0, 0, 0][..])
                || buf.get(tag_at - PREFIX.len()..tag_at) != Some(&PREFIX[..])
            {
                continue;
            }
            let Some(id) = le_bytes::u32_at(buf, id_at).filter(|id| declared.contains(id)) else {
                continue;
            };
            let to = id_at
                .saturating_add(APPEARANCE_WINDOW)
                .min(buf.len().saturating_sub(8));
            let Some(appearance) =
                (tag_at + 2 + 40..to).find_map(|at| frame_at_2023(buf, at, slots, ids))
            else {
                continue;
            };
            match found.get_mut(&id) {
                None => {
                    found.insert(id, Some(appearance));
                }
                Some(held) => {
                    if held.as_ref() != Some(&appearance) {
                        *held = None;
                    }
                }
            }
        }
    }
    found
        .into_iter()
        .filter_map(|(id, appearance)| appearance.map(|a| (id, a)))
        .collect()
}

/// The first release whose material names [`name_before_properties`] does
/// not read: from Revit 2012 a name ends before `PhysicalParamSet`'s tag.
const NAME_BEFORE_PROPERTIES_UNTIL: u32 = 2012;

/// The first name `u32 n · UTF-16 × n` in `object` that three equal `f64`s
/// follow, the start of a Revit 2008 to 2011 material's properties. There
/// a material's name is not ended by `PhysicalParamSet`'s tag, and only
/// some materials frame it as a `MaterialElemGroupHelper`; it may follow a
/// list of parameter entries. On every material object of local Revit
/// 2008, 2009, 2010 and 2011 files a name is found this way, and on the
/// 2010 and 2011 files, wherever the object's own `MaterialElemGroupHelper`
/// frame names it too, the two agree (43 of 43) (RE-260).
fn name_before_properties(object: &[u8]) -> Option<String> {
    let limit = object.len().min(NAME_WINDOW);
    (0..limit).find_map(|at| {
        let n = le_bytes::u32_at(object, at)?;
        let name = utf16_name(object, at + 4, n)?;
        let end = at + 4 + 2 * name.encode_utf16().count();
        let first = object.get(end..end + 8)?;
        (object.get(end + 8..end + 16)? == first && object.get(end + 16..end + 24)? == first)
            .then_some(name)
    })
}

/// The name `u32 n · UTF-16 × n` ending right before the first `ff ff ff ff
/// eb 0b` in `object` (RE-116), where exactly one length fits. `0x0beb` is
/// 2023's tag of `PhysicalParamSet`, passed as `physical_param_set`
/// (RE-180).
fn terminated_name_2023(object: &[u8], physical_param_set: u16) -> Option<String> {
    let mut terminator = [0xff, 0xff, 0xff, 0xff, 0, 0];
    terminator[4..].copy_from_slice(&physical_param_set.to_le_bytes());
    let end = memchr::memmem::find(object, &terminator)?;
    let mut names = (1..=256u32).filter_map(|n| {
        let at = end.checked_sub(4 + 2 * n as usize)?;
        (le_bytes::u32_at(object, at)? == n)
            .then(|| utf16_name(object, at + 4, n))
            .flatten()
    });
    let name = names.next()?;
    names.next().is_none().then_some(name)
}

/// The name `u32 n · UTF-16 × n` after two to four zero `u32`s at the start
/// of `object`, the bytes right after a 2023 material's class tag (RE-58's
/// own name field), unless a BuiltInParameter id follows the zeros.
fn own_name_field(object: &[u8]) -> Option<String> {
    let mut at = 0;
    let mut zeros = 0;
    while zeros < 4 && le_bytes::u32_at(object, at) == Some(0) {
        at += 4;
        zeros += 1;
    }
    if zeros < 2 {
        return None;
    }
    let n = le_bytes::u32_at(object, at)?;
    // A slot followed by a BuiltInParameter id is a parameter entry.
    let parameter = le_bytes::i32_at(object, at + 4)?;
    if is_builtin_parameter(i64::from(parameter)) {
        return None;
    }
    // Where the field holds something else, two zeros can still lead to a
    // "name" of private-use or specials-block units; none is a name
    // (RE-109 drops them from 2023 name entries the same way).
    utf16_name(object, at + 4, n).filter(|name| {
        !name
            .chars()
            .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{fff0}'..='\u{ffff}'))
    })
}
