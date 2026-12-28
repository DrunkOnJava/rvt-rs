//! Minimal STEP / ISO-10303-21 serializer for `IfcModel` → valid IFC4.
//!
//! This is the serialization half of the IFC export. Given an `IfcModel` in
//! memory, produce a .ifc text file that a spec-compliant reader
//! (IfcOpenShell, BlenderBIM, buildingSMART validator) accepts.
//!
//! The output is intentionally minimal but **structurally valid**: a
//! well-formed IFC4 schema header, the required framework entities
//! (`IfcPerson` / `IfcOrganization` / `IfcApplication` /
//! `IfcOwnerHistory` / `IfcSIUnit` / `IfcUnitAssignment` /
//! `IfcGeometricRepresentationContext`), and an `IfcProject` populated
//! from the model's metadata. As the walker grows, `BuildingElement`
//! and family entities will land too; those extensions plug in here
//! without touching the header-level plumbing.
//!
//! Design principle: string-based emission, no external IFC library
//! dependency, fully `#![deny(unsafe_code)]`-clean.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};

use super::IfcModel;
use super::StairFlightMeasures;
use super::body_styles::BodyStyle;
use super::entities::{Extrusion, OpeningCut, PropertySet, SolidShape};

/// Options controlling STEP serialization.
#[derive(Debug, Clone, Default)]
pub struct StepOptions {
    /// If `Some`, use this Unix timestamp (in seconds) for both the
    /// `FILE_NAME` header and the `IfcOwnerHistory` creation time
    /// instead of `SystemTime::now()`. Setting this makes the
    /// output deterministic — identical `(IfcModel, StepOptions)`
    /// pairs produce byte-identical STEP strings, which makes
    /// STEP-text diffs tractable and regression tests reliable.
    pub timestamp: Option<i64>,
}

/// Serialize an `IfcModel` into an IFC4 STEP text stream. The output
/// includes the ISO-10303-21 envelope and a minimal but spec-valid
/// data section centred on `IfcProject`. Uses current wall-clock
/// timestamp. For deterministic output (e.g. tests), use
/// [`write_step_with_options`] with `StepOptions::timestamp = Some(_)`.
///
/// # Examples
///
/// ```
/// use rvt::RevitFile;
/// use rvt::ifc::{Exporter, RvtDocExporter, write_step};
///
/// let mut rf = RevitFile::open("corpus/tier1/architectural-2024/architectural-2024.rvt")?;
/// let ifc = write_step(&RvtDocExporter.export(&mut rf)?);
/// assert!(ifc.starts_with("ISO-10303-21;"));
/// # Ok::<(), rvt::Error>(())
/// ```
///
/// A model holding a non-finite number is written as given, which no IFC
/// reader opens; [`write_step_to`] refuses it with an error instead.
pub fn write_step(model: &IfcModel) -> String {
    write_step_with_options(model, &StepOptions::default())
}

/// Deterministic-option variant of [`write_step`].
///
/// When `options.timestamp = Some(t)`, the emitted STEP is a pure
/// function of `(model, t)` — no wall-clock access. Use this in
/// tests and regression fixtures.
///
/// A model holding a non-finite number is written as given, which no IFC
/// reader opens; [`write_step_to`] refuses it with an error instead.
pub fn write_step_with_options(model: &IfcModel, options: &StepOptions) -> String {
    write_step_string(model, options, false)
}

/// [`write_step_with_options`], also associating a material with every
/// `IfcSpace` that has one, as Revit's own export does (`rvt-ifc
/// --revit-set-placement`). IFC4's `IfcRelAssociatesMaterial.AllowedElements`
/// takes no `IfcSpace`, so this output breaks that rule, as Revit's does;
/// [`write_step_with_options`] leaves those associations out (#1430).
///
/// A model holding a non-finite number is written as given, which no IFC
/// reader opens; [`write_step_to`] refuses it with an error instead.
pub fn write_step_with_space_materials(model: &IfcModel, options: &StepOptions) -> String {
    write_step_string(model, options, true)
}

fn write_step_string(model: &IfcModel, options: &StepOptions, space_materials: bool) -> String {
    let now = options.timestamp.unwrap_or_else(unix_seconds);
    let mut w = StepWriter::new(now);
    w.space_materials = space_materials;
    w.emit_header(model);
    w.emit_data(model);
    w.finish()
}

/// [`write_step_with_options`], writing the text to `out` as it is built
/// instead of returning it, so a large model's text is never held whole in
/// memory (#1075). The bytes are the same. Returns how many were written.
/// Pass `&mut writer` to keep the writer.
///
/// # Errors
///
/// The first error `out` returns. What was written before it stays written.
pub fn write_step_to<W: std::io::Write>(
    model: &IfcModel,
    options: &StepOptions,
    out: W,
) -> std::io::Result<u64> {
    write_step_to_sink(model, options, false, out)
}

/// [`write_step_to`], also associating a material with every `IfcSpace` that
/// has one, as [`write_step_with_space_materials`] does.
///
/// # Errors
///
/// The first error `out` returns. What was written before it stays written.
pub fn write_step_to_with_space_materials<W: std::io::Write>(
    model: &IfcModel,
    options: &StepOptions,
    out: W,
) -> std::io::Result<u64> {
    write_step_to_sink(model, options, true, out)
}

fn write_step_to_sink<W: std::io::Write>(
    model: &IfcModel,
    options: &StepOptions,
    space_materials: bool,
    mut out: W,
) -> std::io::Result<u64> {
    let now = options.timestamp.unwrap_or_else(unix_seconds);
    let mut w = StepWriter::new(now);
    w.space_materials = space_materials;
    w.sink = Some(Sink {
        writer: &mut out,
        written: 0,
        error: None,
    });
    w.emit_header(model);
    w.emit_data(model);
    w.finish_to_sink()
}

/// The GlobalId [`write_step`] gives each building element, by index into
/// `model.entities`; `None` for an entity that is not a building element.
///
/// Fixed from what the element is rather than where it lands in the file
/// (#400): Revit's own where the file yields it. A slab's further pieces
/// (#331) or a curtain wall's parts share their element's `Tag`, and Revit
/// gives only the first a GlobalId: each further one is derived from that
/// GlobalId and which of the entities sharing the Tag it is (#1840). Any
/// other element's is derived from the document's identity, its ElementId
/// (its `Tag`) and that place. An element with no Tag falls back to its
/// entity type and name. A caller that lists a model's elements reads their
/// GlobalIds here, so that they are the ones the written IFC carries.
pub fn element_global_ids(model: &IfcModel) -> Vec<Option<String>> {
    let document = model.global_ids.document.as_deref().unwrap_or("");
    let mut element_gids: Vec<Option<String>> = vec![None; model.entities.len()];
    let mut element_counts: HashMap<(&str, &str, &str), usize> = HashMap::new();
    // The Revit GlobalId of the first entity carrying each Tag. The file keeps
    // it from save to save, where the document's GUID can change between two
    // saves of one project, which moved every further piece's GlobalId
    // (#1840).
    let mut revit_first: HashMap<&str, &str> = HashMap::new();
    for (entity_idx, entity) in model.entities.iter().enumerate() {
        let super::entities::IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            ..
        } = entity
        else {
            continue;
        };
        let key = match type_guid.as_deref() {
            Some(tag) => ("element", tag, ""),
            None => ("untagged-element", ifc_type.as_str(), name.as_str()),
        };
        let occurrence = element_counts.entry(key).or_default();
        let element_gid = match model.global_ids.elements.get(&entity_idx) {
            Some(revit) => {
                if let (0, Some(tag)) = (*occurrence, type_guid.as_deref()) {
                    revit_first.insert(tag, revit.as_str());
                }
                revit.clone()
            }
            None => match type_guid.as_deref().and_then(|tag| revit_first.get(tag)) {
                Some(first) => stable_guid(first, &["piece", &occurrence.to_string()]),
                None => stable_guid(document, &[key.0, key.1, key.2, &occurrence.to_string()]),
            },
        };
        *occurrence += 1;
        element_gids[entity_idx] = Some(element_gid);
    }
    element_gids
}

/// The `Name` and `LongName` [`write_step`] gives a building element
/// (RE-117, RE-196), by [`written_names`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WrittenNames {
    /// The element's `Name`.
    pub name: String,
    /// True when `name` is the exporter's own `<Revit class>-<ElementId>`,
    /// kept for a space because neither a room number nor a room name was
    /// read: a placeholder made where no source named the element. It is
    /// only ever true for an `IfcSpace`; the other elements' names are not
    /// told apart from their own.
    pub name_is_placeholder: bool,
    /// An `IfcSpace`'s `LongName`, its room name; `None` for any other
    /// element and for a space whose name was not read.
    pub long_name: Option<String>,
}

/// The `Name` and `LongName` [`write_step`] writes for a building element of
/// `ifc_type` with the model name `name`, ElementId `type_guid` and record
/// property set `property_set`.
///
/// An `IfcSpace` is named by its room number and described by its room name,
/// as Revit's own exporter writes it (RE-117): `Name` the number, `LongName`
/// the name. A room with a name and no number is named `<name>:<ElementId>`,
/// the name Revit's exporter falls back to (RE-196); one with neither keeps
/// the model's own name, which is a placeholder (`name_is_placeholder`); one
/// with no name has no `LongName`. Any other element keeps its name.
pub fn written_names(
    ifc_type: &str,
    name: &str,
    type_guid: Option<&str>,
    property_set: Option<&PropertySet>,
) -> WrittenNames {
    use super::entities::PropertyValue;
    use super::export_content::{ROOM_NAME_PROPERTY, ROOM_NUMBER_PROPERTY};
    if !ifc_type.eq_ignore_ascii_case("IFCSPACE") {
        return WrittenNames {
            name: name.to_string(),
            name_is_placeholder: false,
            long_name: None,
        };
    }
    // A room's own text property, when recovered and not blank.
    let room_text = |key: &str| {
        property_set.and_then(|set| {
            set.properties
                .iter()
                .find(|p| p.name == key)
                .and_then(|p| match &p.value {
                    PropertyValue::Text(text) if !text.trim().is_empty() => Some(text.clone()),
                    _ => None,
                })
        })
    };
    let room_name = property_set.and_then(|set| {
        set.properties.iter().find_map(|p| match &p.value {
            PropertyValue::Text(text)
                if p.name == ROOM_NAME_PROPERTY && !text.trim().is_empty() =>
            {
                Some(text.as_str())
            }
            _ => None,
        })
    });
    let unnumbered = room_name
        .zip(type_guid)
        .map(|(room_name, tag)| format!("{room_name}:{tag}"));
    let named = room_text(ROOM_NUMBER_PROPERTY).or(unnumbered);
    // The model's own name for an element it read no name of is
    // `<class>-<ElementId>`, or `<class>-unnamed` without an ElementId.
    let made = name.rsplit_once('-').is_some_and(|(class, id)| {
        !class.is_empty()
            && class.bytes().all(|byte| byte.is_ascii_alphanumeric())
            && match type_guid {
                Some(tag) => id == tag,
                None => id == "unnamed",
            }
    });
    let name_is_placeholder = named.is_none() && made;
    WrittenNames {
        name: named.unwrap_or_else(|| name.to_string()),
        name_is_placeholder,
        long_name: room_text(ROOM_NAME_PROPERTY),
    }
}

/// Attribute layout of the tail an IFC4 building-element instance
/// carries after `IfcProduct`'s seven common attributes
/// (`GlobalId`, `OwnerHistory`, `Name`, `Description`, `ObjectType`,
/// `ObjectPlacement`, `Representation`).
///
/// IFC4 requires an instance to list **every** attribute its entity
/// type declares; an unknown optional occupies its slot as `$`.
/// Omitting the trailing ones entirely — which is what the writer did
/// before #214 — yields a record that most readers tolerate but that
/// no spec-conformant consumer can index, so `IfcColumn.PredefinedType`
/// raised "index 8 is out of range for variant of size 8".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ElementTail {
    /// `Tag` only — the entity declares no `PredefinedType`
    /// (`IfcFurnishingElement`, `IfcFlowController`). Arity 8.
    Tag,
    /// `Tag, PredefinedType` — the shape almost every
    /// `IfcBuildingElement` subtype takes. Arity 9.
    TagPredefined,
    /// `Tag, OverallHeight, OverallWidth, PredefinedType,
    /// OperationType|PartitioningType, UserDefined…Type` —
    /// `IfcDoor` / `IfcWindow`. Arity 13.
    Opening,
    /// `LongName, CompositionType, PredefinedType,
    /// ElevationWithFlooring` — `IfcSpace`, which is an
    /// `IfcSpatialStructureElement` and so declares no `Tag` at all.
    /// Arity 11.
    Space,
    /// `Tag, SteelGrade, NominalDiameter, CrossSectionArea,
    /// BarLength, PredefinedType, BarSurface` —
    /// `IfcReinforcingBar`. Arity 14.
    ReinforcingBar,
    /// `Tag, NumberOfRisers, NumberOfTreads, RiserHeight,
    /// TreadLength, PredefinedType` — `IfcStairFlight`. Arity 13.
    StairFlight,
    /// `Tag, AssemblyPlace, PredefinedType` — `IfcElementAssembly`. Arity 10.
    Assembly,
}

/// Which tail an emitted STEP entity name takes.
///
/// Every value here is the IFC4 EXPRESS declaration, cross-checked
/// against `ifcopenshell.ifcopenshell_wrapper.schema_by_name("IFC4")
/// .declaration_by_name(<name>).attribute_count()`; the same table is
/// re-derived from the schema by `tools/ci/ifc_schema_arity.py` on
/// every emitted file, so a wrong row cannot survive CI.
///
/// Unlisted names fall through to [`ElementTail::TagPredefined`],
/// which is the shape of every remaining `IfcBuildingElement`
/// subtype in IFC4.
fn element_tail_for(ifc_upper: &str) -> ElementTail {
    match ifc_upper {
        "IFCFURNISHINGELEMENT" | "IFCFLOWCONTROLLER" | "IFCFLOWSEGMENT" | "IFCFLOWTERMINAL" => {
            ElementTail::Tag
        }
        "IFCDOOR" | "IFCWINDOW" => ElementTail::Opening,
        "IFCSPACE" => ElementTail::Space,
        "IFCREINFORCINGBAR" => ElementTail::ReinforcingBar,
        "IFCSTAIRFLIGHT" => ElementTail::StairFlight,
        "IFCELEMENTASSEMBLY" => ElementTail::Assembly,
        _ => ElementTail::TagPredefined,
    }
}

/// IFC4's `IfcFlowDirectionEnum`, the values a port's `FlowDirection` is
/// written with (#828).
const PORT_FLOW_DIRECTIONS: [&str; 4] = ["SOURCE", "SINK", "SOURCEANDSINK", "NOTDEFINED"];
/// IFC4's `IfcDistributionPortTypeEnum` but `USERDEFINED`, which needs an
/// `ObjectType` a port is written without: the values a port's
/// `PredefinedType` is written with (#828).
const PORT_TYPES: [&str; 5] = ["CABLE", "CABLECARRIER", "DUCT", "PIPE", "NOTDEFINED"];
/// The values of IFC4's `IfcDistributionSystemEnum` a port's `SystemType`
/// is written with (RE-371, RE-526, RE-530).
const PORT_SYSTEM_TYPES: [&str; 12] = [
    "VENTILATION",
    "EXHAUST",
    "HEATING",
    "CONVEYING",
    "ELECTRICAL",
    "DATA",
    "SEWAGE",
    "DOMESTICHOTWATER",
    "DOMESTICCOLDWATER",
    "FIREPROTECTION",
    "USERDEFINED",
    "NOTDEFINED",
];

/// `raw` as a token of `allowed`, an IFC4 enumeration, or `None`.
fn step_enum_of(raw: &str, allowed: &[&str]) -> Option<String> {
    step_enum_token(raw).filter(|token| allowed.contains(&token.as_str()))
}

/// Accept a `PredefinedType` token only when it is a well-formed STEP
/// enumeration name: uppercase ASCII letters, digits and underscores,
/// starting with a letter.
///
/// An enumeration reference is written bare between dots, so unlike a
/// string it has no escape form — a caller-supplied value with a
/// quote, dot or newline in it would corrupt the record. Rejecting
/// writes `$` instead, which is always legal for an optional
/// attribute. (`tests/fuzz_regressions.rs` drives hostile names
/// through this path.)
fn step_enum_token(raw: &str) -> Option<String> {
    let token = raw.trim().to_ascii_uppercase();
    let mut chars = token.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() => {}
        _ => return None,
    }
    if chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
        Some(token)
    } else {
        None
    }
}

/// The IFC4 type entity an occurrence of `ifc_upper` is typed by, and the
/// attributes that entity declares after `ElementType`, with `predefined`
/// the occurrence's `PredefinedType` (RE-110). An occurrence and its type
/// share one enumeration. `None` for entities rvt-rs does not type.
pub(super) fn type_entity_for(
    ifc_upper: &str,
    predefined: Option<&str>,
) -> Option<(String, String)> {
    // #1989: the one `IfcFlowSegment` rvt-rs writes is a gutter, which Revit's
    // export types by an `IfcPipeSegmentType` `GUTTER`.
    if ifc_upper == "IFCFLOWSEGMENT" {
        return Some(("IFCPIPESEGMENTTYPE".to_string(), ".GUTTER.".to_string()));
    }
    // RE-531: and the one `IfcFlowTerminal` a plumbing fixture, which it types by an
    // entity with no attribute after `ElementType`.
    if ifc_upper == "IFCFLOWTERMINAL" {
        return Some(("IFCDISTRIBUTIONELEMENTTYPE".to_string(), String::new()));
    }
    let pt = format!(
        ".{}.",
        predefined
            .and_then(step_enum_token)
            .unwrap_or_else(|| "NOTDEFINED".into())
    );
    let tail = match ifc_upper {
        "IFCDOOR" | "IFCWINDOW" => format!("{pt},.NOTDEFINED.,$,$"),
        "IFCFURNITURE" => format!(".NOTDEFINED.,{pt}"),
        // RE-543: Revit's exports set none of a bar type's sizes.
        "IFCREINFORCINGBAR" => format!("{pt},$,$,$,$,$,$"),
        // #763: a family instance written as a space; `LongName` follows.
        "IFCSPACE" => format!("{pt},$"),
        // RE-600: an assembly has a type. Revit's exports give a beam system and a truss none (RE-537).
        "IFCELEMENTASSEMBLY" if pt == ".NOTDEFINED." => pt,
        "IFCWALL"
        | "IFCSLAB"
        | "IFCBEAM"
        | "IFCCOLUMN"
        | "IFCMEMBER"
        | "IFCPLATE"
        | "IFCRAILING"
        | "IFCCOVERING"
        | "IFCCURTAINWALL"
        | "IFCFOOTING"
        | "IFCRAMP"
        | "IFCROOF"
        | "IFCSTAIR"
        | "IFCSTAIRFLIGHT"
        | "IFCSHADINGDEVICE"
        | "IFCBUILDINGELEMENTPROXY"
        | "IFCAIRTERMINAL"
        | "IFCALARM"
        | "IFCDUCTFITTING"
        | "IFCDUCTSEGMENT"
        | "IFCELECTRICAPPLIANCE"
        | "IFCLIGHTFIXTURE"
        | "IFCPIPEFITTING"
        | "IFCPIPESEGMENT"
        | "IFCSANITARYTERMINAL"
        | "IFCWASTETERMINAL"
        | "IFCFIRESUPPRESSIONTERMINAL"
        | "IFCSYSTEMFURNITUREELEMENT"
        | "IFCMEDICALDEVICE"
        | "IFCAUDIOVISUALAPPLIANCE"
        | "IFCSWITCHINGDEVICE"
        | "IFCCONTROLLER"
        | "IFCBUILDINGELEMENTPART"
        | "IFCCABLECARRIERSEGMENT"
        | "IFCCABLECARRIERFITTING"
        | "IFCVALVE"
        | "IFCSOLARDEVICE"
        | "IFCTRANSPORTELEMENT"
        | "IFCGEOGRAPHICELEMENT" => pt,
        _ => return None,
    };
    Some((format!("{ifc_upper}TYPE"), tail))
}

/// One IFC type object the writer makes, and the building elements it
/// types (RE-110), by [`type_objects`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct TypeObject {
    /// The type object's IFC entity, such as `IFCWALLTYPE`.
    pub entity: String,
    /// Its `Name`.
    pub name: String,
    /// The ElementId of the type, or of the room an `IfcSpaceType` is made for.
    /// It is the type object's `Tag` as written, except on an `IFCPLATETYPE`,
    /// which is written with none (#1594).
    pub tag: String,
    /// The property sets it holds, in the order the writer writes them:
    /// `Other` (the category and the family name), `Identity Data` (the type
    /// name) and the type's own parameter sets.
    pub property_sets: Vec<PropertySet>,
    /// The elements it types, as indices into `IfcModel::entities`.
    pub elements: Vec<usize>,
    type_id: u32,
    tail: String,
    predefined: String,
    /// Made `USERDEFINED` from `NOTDEFINED` (#2110): its `ElementType` is
    /// `NOTDEFINED`, the value it was given.
    userdefined_from_notdefined: bool,
    global_id: Option<String>,
    first_element: u32,
}

/// The type objects [`write_step`] makes for a model.
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct TypeObjects {
    /// One per type, entity and predefined type of the elements named
    /// `Family:Type` whose type is read (RE-110).
    pub groups: Vec<TypeObject>,
    /// One `IfcSpaceType` per room whose name was read.
    pub rooms: Vec<TypeObject>,
}

impl TypeObjects {
    /// Every type object, the groups and then the rooms'.
    pub fn all(&self) -> impl Iterator<Item = &TypeObject> {
        self.groups.iter().chain(self.rooms.iter())
    }
}

/// The type objects [`write_step`] makes for `model`: which elements are
/// typed by which, and the sets each holds. The writer writes exactly these,
/// so a reader of the model that wants an element's type object asks here
/// rather than grouping the elements again.
pub fn type_objects(model: &IfcModel) -> TypeObjects {
    use super::entities::{IfcEntity, Property, PropertyValue};
    use super::export_content::{
        FAMILY_NAME_PROPERTY, REVIT_OTHER_SET, ROOM_NAME_PROPERTY, ROOM_NUMBER_PROPERTY,
        TYPE_NAME_PROPERTY,
    };
    // A piece folded into another element's body is not written as an
    // element, so it has no type object (#823).
    let (_, folded) = fold_body_pieces(model);
    // Spike 257: the Category an element's `Other` set names, which its
    // type object's own `Other` set repeats, as Revit writes it.
    let mut categories: HashMap<usize, String> = HashMap::new();
    for entity in &model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if set.name != REVIT_OTHER_SET {
            continue;
        }
        if let Some(PropertyValue::Label(category)) = set
            .properties
            .iter()
            .find(|p| p.name == "Category")
            .map(|p| &p.value)
        {
            categories.insert(*element, category.clone());
        }
    }
    let mut groups: Vec<TypeObject> = Vec::new();
    // Each group's place in `groups` by its key: an element found its group
    // by a scan of every group made so far, quadratic in elements (#1845).
    type GroupKey = (u32, String, String, Option<String>);
    let mut group_of: HashMap<GroupKey, usize> = HashMap::new();
    for (entity_idx, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            predefined_type,
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        if folded.contains(&entity_idx) {
            continue;
        }
        // #1977: Revit's export gives the copy of a multistory stair, its
        // flights and its landing no type object, though they share their
        // originals' Tag.
        if super::multistory_stairs::copy_without_type_object(ifc_type, property_set.as_ref()) {
            continue;
        }
        let Some(type_id) = type_guid
            .as_deref()
            .and_then(|tag| tag.parse::<u32>().ok())
            .and_then(|id| model.element_type_ids.get(&id))
        else {
            continue;
        };
        let property_text = |key: &str| {
            property_set.as_ref().and_then(|set| {
                set.properties.iter().find_map(|p| match &p.value {
                    PropertyValue::Text(text) if p.name == key => Some(text.clone()),
                    _ => None,
                })
            })
        };
        let (Some(family), Some(type_name)) = (
            property_text(FAMILY_NAME_PROPERTY),
            property_text(TYPE_NAME_PROPERTY),
        ) else {
            continue;
        };
        let Some((entity_name, mut tail)) =
            type_entity_for(&ifc_type.to_ascii_uppercase(), predefined_type.as_deref())
        else {
            continue;
        };
        // RE-640: the type of a wall left `NOTDEFINED` is `STANDARD` in the exports of Revit 2022
        // to 2026, but for the type of a wall by face or of a family's wall. The exporters before
        // and after leave it.
        let mut predefined = predefined_type.as_deref().and_then(step_enum_token);
        if entity_name == "IFCWALLTYPE"
            && tail == ".NOTDEFINED."
            && matches!(model.global_ids.revit_version, Some(2022..=2026))
            && matches!(
                property_text("RevitClass").as_deref(),
                Some("SWall" | "ArcWall")
            )
        {
            tail = ".STANDARD.".into();
            predefined = Some("STANDARD".into());
        }
        // RE-167: Revit writes a type object per original symbol, with
        // that symbol's GlobalId and the instance's symbol's Tag.
        let global_id = type_guid
            .as_deref()
            .and_then(|tag| tag.parse::<u32>().ok())
            .and_then(|id| model.global_ids.element_types.get(&id))
            .cloned();
        let element_id = type_guid
            .as_deref()
            .and_then(|tag| tag.parse::<u32>().ok())
            .unwrap_or(u32::MAX);
        // Revit writes a type object per entity and predefined type (B73).
        let key = (
            *type_id,
            entity_name.clone(),
            tail.clone(),
            global_id.clone(),
        );
        match group_of.get(&key).copied() {
            Some(index) => {
                let group = &mut groups[index];
                group.elements.push(entity_idx);
                group.first_element = group.first_element.min(element_id);
            }
            None => {
                group_of.insert(key, groups.len());
                // Spike 257: Revit's type parameters Category, Family Name
                // and Type Name, in the sets Revit's export gives a type
                // object.
                let text = |name: &str, value: String| Property {
                    name: name.into(),
                    value: PropertyValue::Text(value),
                };
                let mut other = Vec::new();
                if let Some(category) = categories.get(&entity_idx) {
                    other.push(Property {
                        name: "Category".into(),
                        value: PropertyValue::Label(category.clone()),
                    });
                }
                other.push(text("Family Name", family.clone()));
                let mut property_sets = vec![
                    PropertySet {
                        name: REVIT_OTHER_SET.into(),
                        properties: other,
                    },
                    PropertySet {
                        name: "Identity Data".into(),
                        properties: vec![text("Type Name", type_name.clone())],
                    },
                ];
                // RE-210: Revit's own sets of the type's parameters, each
                // into the set of its name, the properties it does not hold
                // yet.
                let by_entity = model
                    .type_entity_sets
                    .get(type_id)
                    .and_then(|sets| sets.get(entity_name.as_str()))
                    .into_iter()
                    .flatten();
                for extra in model
                    .type_property_sets
                    .get(type_id)
                    .into_iter()
                    .flatten()
                    .chain(by_entity)
                {
                    match property_sets.iter_mut().find(|set| set.name == extra.name) {
                        Some(set) => {
                            for property in &extra.properties {
                                if !set.properties.iter().any(|p| p.name == property.name) {
                                    set.properties.push(property.clone());
                                }
                            }
                        }
                        None => property_sets.push(extra.clone()),
                    }
                }
                groups.push(TypeObject {
                    // #763, RE-543, RE-600: Revit names a family instance's `IfcSpaceType`,
                    // a bar's type and an assembly's after its type alone.
                    name: if matches!(
                        entity_name.as_str(),
                        "IFCSPACETYPE" | "IFCREINFORCINGBARTYPE" | "IFCELEMENTASSEMBLYTYPE"
                    ) {
                        type_name
                    } else {
                        format!("{family}:{type_name}")
                    },
                    entity: entity_name,
                    tag: type_id.to_string(),
                    property_sets,
                    elements: vec![entity_idx],
                    type_id: *type_id,
                    tail,
                    userdefined_from_notdefined: false,
                    predefined: predefined.unwrap_or_else(|| "NOTDEFINED".into()),
                    global_id,
                    first_element: element_id,
                });
            }
        }
    }
    // RE-542: a door type opens the way its doors do, where that is one way.
    let door_operations: HashMap<usize, &str> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::DoorOperations { operations } => Some(operations),
            _ => None,
        })
        .flatten()
        .map(|(index, operation)| (*index, operation.as_str()))
        .collect();
    for group in &mut groups {
        let mut said = group.elements.iter().map(|door| door_operations.get(door));
        let first = said.next().flatten();
        if group.entity == "IFCDOORTYPE" && said.all(|other| other == first) {
            if let Some(operation) = first.and_then(|operation| step_enum_token(operation)) {
                group.tail = format!(".{}.,.{operation}.,$,$", group.predefined);
            }
        }
    }
    // #2110: from 2027 a flight type left `NOTDEFINED` is `USERDEFINED`, as
    // Revit 27.3's export writes it, where every flight it types is a run
    // whose native graph holds a sketched run cell; its `ElementType` is set
    // where the type is emitted. A type with a flight of another or unread
    // style stays `NOTDEFINED` (fail closed).
    let element_id_of = |index: usize| match &model.entities[index] {
        IfcEntity::BuildingElement {
            type_guid: Some(tag),
            ..
        } => tag.parse::<u32>().ok(),
        _ => None,
    };
    // #2110: the same for a stair type every stair of which has no run
    // revit-ifc counts as a flight (`IfcModel::stairs_without_flights`).
    for group in &mut groups {
        let typed = if group.entity.eq_ignore_ascii_case("IFCSTAIRTYPE") {
            &model.stairs_without_flights
        } else {
            &model.sketched_runs
        };
        if group.tail == ".NOTDEFINED."
            && super::category_map::unnamed_type_written_userdefined(
                &group.entity,
                model.global_ids.revit_version,
            )
            && !group.elements.is_empty()
            && group
                .elements
                .iter()
                .all(|&index| element_id_of(index).is_some_and(|id| typed.contains(&id)))
        {
            group.tail = ".USERDEFINED.".into();
            group.predefined = "USERDEFINED".into();
            group.userdefined_from_notdefined = true;
        }
    }
    groups.extend(types_of_untyped_ground(model));
    let mut rooms: Vec<TypeObject> = Vec::new();
    for (entity_idx, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        if !ifc_type.eq_ignore_ascii_case("IFCSPACE") || folded.contains(&entity_idx) {
            continue;
        }
        let room_text = |key: &str| {
            property_set.as_ref().and_then(|set| {
                set.properties.iter().find_map(|p| match &p.value {
                    PropertyValue::Text(text) if p.name == key && !text.trim().is_empty() => {
                        Some(text.clone())
                    }
                    _ => None,
                })
            })
        };
        let Some(room_name) = room_text(ROOM_NAME_PROPERTY) else {
            continue;
        };
        let display = match room_text(ROOM_NUMBER_PROPERTY) {
            Some(number) => format!("{room_name} {number}"),
            None => room_name,
        };
        rooms.push(TypeObject {
            entity: "IFCSPACETYPE".into(),
            name: format!("{display}:{tag}"),
            tag: tag.clone(),
            property_sets: Vec::new(),
            elements: vec![entity_idx],
            type_id: 0,
            tail: String::new(),
            predefined: String::new(),
            userdefined_from_notdefined: false,
            global_id: None,
            first_element: u32::MAX,
        });
    }
    TypeObjects { groups, rooms }
}

/// The type objects of the ground's parts, which have no type in Revit: the sub-divisions of a
/// toposolid, and the surfaces of an older ground that are elements of their own. Revit's export
/// gives each one its own, with the element's name and Tag and no property set (RE-643).
fn types_of_untyped_ground(model: &IfcModel) -> Vec<TypeObject> {
    let in_site: HashSet<usize> = super::site_ground::surfaces(model)
        .iter()
        .copied()
        .collect();
    let mut types = Vec::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let super::entities::IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid: Some(tag),
            predefined_type,
            ..
        } = entity
        else {
            continue;
        };
        // One without a type is named by what it is and its id. One with a type is named by its
        // family and its type before that.
        let untyped = name.split_once(':').is_some_and(|(_, id)| id == tag);
        if ifc_type != "IFCGEOGRAPHICELEMENT" || !untyped || in_site.contains(&index) {
            continue;
        }
        let (Some((entity, tail)), Ok(id)) = (
            type_entity_for(ifc_type, predefined_type.as_deref()),
            tag.parse::<u32>(),
        ) else {
            continue;
        };
        types.push(TypeObject {
            entity,
            name: name.clone(),
            tag: tag.clone(),
            property_sets: Vec::new(),
            elements: vec![index],
            type_id: id,
            predefined: predefined_type
                .as_deref()
                .and_then(step_enum_token)
                .unwrap_or_else(|| "NOTDEFINED".into()),
            tail,
            userdefined_from_notdefined: false,
            global_id: model.global_ids.elements.get(&index).and_then(|own| {
                crate::revit_global_ids::sub_element_global_id(own, super::INSTANCE_AS_TYPE)
            }),
            first_element: id,
        });
    }
    types
}

/// The values of the `Pset_` sets the writer gives the type objects from
/// [`IfcModel::type_entity_sets`] (RE-286), for the diagnostics' parameter
/// value count: the sets of each type object [`type_objects`] makes for the
/// elements named `Family:Type`.
pub(super) fn type_object_pset_values(model: &IfcModel) -> usize {
    type_objects(model)
        .groups
        .iter()
        .filter_map(|group| {
            model
                .type_entity_sets
                .get(&group.type_id)?
                .get(&group.entity)
        })
        .flatten()
        .filter(|set| set.name.starts_with("Pset_"))
        .map(|set| set.properties.len())
        .sum()
}

/// A port's element (index into the model's entities), its point (model
/// feet) and the direction its Z axis points along (#847).
type PortPoint = (usize, [f64; 3], Option<[f64; 3]>);

/// revit-ifc's name for a type entity the writer emits (its `IFCEntityType`
/// enum), as its GUID keys spell it.
// Tracker: B73.
fn revit_ifc_type_entity_name(step_name: &str) -> Option<&'static str> {
    Some(match step_name {
        "IFCDOORTYPE" => "IfcDoorType",
        "IFCWINDOWTYPE" => "IfcWindowType",
        "IFCFURNITURETYPE" => "IfcFurnitureType",
        "IFCWALLTYPE" => "IfcWallType",
        "IFCSLABTYPE" => "IfcSlabType",
        "IFCBEAMTYPE" => "IfcBeamType",
        "IFCCOLUMNTYPE" => "IfcColumnType",
        "IFCMEMBERTYPE" => "IfcMemberType",
        "IFCPLATETYPE" => "IfcPlateType",
        "IFCRAILINGTYPE" => "IfcRailingType",
        "IFCCOVERINGTYPE" => "IfcCoveringType",
        "IFCCURTAINWALLTYPE" => "IfcCurtainWallType",
        "IFCFOOTINGTYPE" => "IfcFootingType",
        "IFCRAMPTYPE" => "IfcRampType",
        "IFCROOFTYPE" => "IfcRoofType",
        "IFCSTAIRTYPE" => "IfcStairType",
        "IFCSTAIRFLIGHTTYPE" => "IfcStairFlightType",
        "IFCSHADINGDEVICETYPE" => "IfcShadingDeviceType",
        "IFCBUILDINGELEMENTPROXYTYPE" => "IfcBuildingElementProxyType",
        "IFCAIRTERMINALTYPE" => "IfcAirTerminalType",
        "IFCALARMTYPE" => "IfcAlarmType",
        "IFCDUCTFITTINGTYPE" => "IfcDuctFittingType",
        "IFCDUCTSEGMENTTYPE" => "IfcDuctSegmentType",
        "IFCELECTRICAPPLIANCETYPE" => "IfcElectricApplianceType",
        "IFCLIGHTFIXTURETYPE" => "IfcLightFixtureType",
        "IFCPIPEFITTINGTYPE" => "IfcPipeFittingType",
        "IFCPIPESEGMENTTYPE" => "IfcPipeSegmentType",
        "IFCSANITARYTERMINALTYPE" => "IfcSanitaryTerminalType",
        "IFCDISTRIBUTIONELEMENTTYPE" => "IfcDistributionElementType",
        "IFCWASTETERMINALTYPE" => "IfcWasteTerminalType",
        "IFCFIRESUPPRESSIONTERMINALTYPE" => "IfcFireSuppressionTerminalType",
        "IFCSYSTEMFURNITUREELEMENTTYPE" => "IfcSystemFurnitureElementType",
        "IFCMEDICALDEVICETYPE" => "IfcMedicalDeviceType",
        "IFCAUDIOVISUALAPPLIANCETYPE" => "IfcAudioVisualApplianceType",
        "IFCSWITCHINGDEVICETYPE" => "IfcSwitchingDeviceType",
        "IFCCONTROLLERTYPE" => "IfcControllerType",
        "IFCBUILDINGELEMENTPARTTYPE" => "IfcBuildingElementPartType",
        "IFCCABLECARRIERSEGMENTTYPE" => "IfcCableCarrierSegmentType",
        "IFCCABLECARRIERFITTINGTYPE" => "IfcCableCarrierFittingType",
        "IFCVALVETYPE" => "IfcValveType",
        "IFCSOLARDEVICETYPE" => "IfcSolarDeviceType",
        "IFCTRANSPORTELEMENTTYPE" => "IfcTransportElementType",
        "IFCREINFORCINGBARTYPE" => "IfcReinforcingBarType",
        "IFCGEOGRAPHICELEMENTTYPE" => "IfcGeographicElementType",
        "IFCSPACETYPE" => "IfcSpaceType",
        _ => return None,
    })
}

/// Render the attribute tail for one building element.
///
/// `tag_quoted` and `name_quoted` are already STEP-quoted (`'…'` or
/// `$`). `predefined` is the bare enum token (`"COLUMN"`), written as
/// `.COLUMN.`; `None` writes `$` — the writer never invents an enum
/// value it did not decode.
fn element_attribute_tail(
    ifc_upper: &str,
    tag_quoted: &str,
    predefined: Option<&str>,
    long_name_quoted: &str,
    overall_height_width_feet: Option<(f64, f64)>,
    flight_measures: Option<StairFlightMeasures>,
) -> String {
    let pt = match predefined.and_then(step_enum_token) {
        Some(token) => format!(".{token}."),
        None => "$".to_string(),
    };
    match element_tail_for(ifc_upper) {
        ElementTail::Tag => tag_quoted.to_string(),
        ElementTail::TagPredefined => format!("{tag_quoted},{pt}"),
        // OverallHeight / OverallWidth are the type's, where read (RE-93),
        // and otherwise `$`.
        ElementTail::Opening => match overall_height_width_feet {
            Some((height, width)) => format!(
                "{tag_quoted},{:.6},{:.6},{pt},$,$",
                height * 0.3048,
                width * 0.3048
            ),
            None => format!("{tag_quoted},$,$,{pt},$,$"),
        },
        // IfcSpace has no Tag attribute — slot 8 is LongName. Before
        // #214 the writer put the type GUID there, which typed as a
        // label but meant the wrong thing; the element's own Name
        // carries the identity instead. CompositionType `.ELEMENT.`
        // matches what Revit's exporter writes for a room.
        //
        // `long_name_quoted` is the room's name from its `RoomName`
        // property, the slot Revit's own exporter puts it in, or `$`
        // (RE-117). The element Name is its room number.
        ElementTail::Space => format!("{long_name_quoted},.ELEMENT.,{pt},$"),
        ElementTail::ReinforcingBar => format!("{tag_quoted},$,$,$,$,{pt},$"),
        // A legacy stair's flight carries its counts and dimensions (#2559):
        // NumberOfRiser, NumberOfTreads, RiserHeight and TreadLength, the two
        // lengths as IfcPositiveLengthMeasure in metres. A flight without
        // them keeps Revit's open slots.
        ElementTail::StairFlight => match flight_measures {
            Some(m)
                if m.risers > 0
                    && m.treads > 0
                    && m.riser_height_feet.is_finite()
                    && m.riser_height_feet > 0.0
                    && m.tread_length_feet.is_finite()
                    && m.tread_length_feet > 0.0 =>
            {
                format!(
                    "{tag_quoted},{},{},{:.6},{:.6},{pt}",
                    m.risers,
                    m.treads,
                    m.riser_height_feet * 0.3048,
                    m.tread_length_feet * 0.3048
                )
            }
            _ => format!("{tag_quoted},$,$,$,$,{pt}"),
        },
        // Revit's exports leave where it is put together open (RE-537).
        ElementTail::Assembly => format!("{tag_quoted},.NOTDEFINED.,{pt}"),
    }
}

struct StepWriter<'a> {
    out: String,
    /// Where [`write_step_to`] sends the text: `out` is handed on whenever it
    /// passes [`SPILL_BYTES`].
    sink: Option<Sink<'a>>,
    next_id: usize,
    /// Unix timestamp (seconds) used for FILE_NAME + IfcOwnerHistory.
    /// Injected at construction so the output is a pure function of
    /// `(model, timestamp)` when a fixed timestamp is supplied.
    timestamp: i64,
    /// Whether an `IfcSpace` keeps its material association, which IFC4's
    /// `IfcRelAssociatesMaterial.AllowedElements` does not allow and Revit's
    /// export writes (#1430): [`write_step_with_space_materials`].
    space_materials: bool,
    /// The first entity whose attributes hold a non-finite number, which
    /// ISO 10303-21's REAL cannot express: [`write_step_to`] refuses the
    /// model rather than write a file no IFC reader opens.
    non_finite: Option<usize>,
    /// What is written once for all that need it, by [`text_key`]: properties, directions, and
    /// the point lists of meshes, which elements that have one mesh in different materials share.
    shared: HashMap<[u64; 2], usize>,
}

/// A writer [`write_step_to`] streams to, the bytes it took and its first
/// error.
struct Sink<'a> {
    writer: &'a mut dyn std::io::Write,
    written: u64,
    error: Option<std::io::Error>,
}

/// How much text [`StepWriter`] holds before handing it to its sink.
const SPILL_BYTES: usize = 1 << 20;

/// The `IfcShapeRepresentation.RepresentationType` IFC4's
/// `IfcShapeRepresentationTypes` accepts for items of every kind in `kinds`
/// (the tokens `emit_solid_shape` returns), or `None` where there are none or
/// no one type holds them all (#1430):
/// - `AdvancedSweptSolid` takes every `IfcSweptAreaSolid`, extruded and
///   revolved ones too;
/// - `SolidModel` takes those and `IfcFacetedBrep`;
/// - `SurfaceOrSolidModel` takes those and `IfcTriangulatedFaceSet`;
/// - `CSG` takes `IfcBooleanResult` alone, and no other type takes one; a mix
///   with a boolean result is written as the union of its items, a
///   triangulated one as a faceted brep.
fn shared_representation_type(
    kinds: &std::collections::BTreeSet<&'static str>,
) -> Option<&'static str> {
    let within = |allowed: &[&str]| kinds.iter().all(|kind| allowed.contains(kind));
    if kinds.len() <= 1 {
        kinds.iter().next().copied()
    } else if within(&["SweptSolid", "AdvancedSweptSolid"]) {
        Some("AdvancedSweptSolid")
    } else if within(&["SweptSolid", "AdvancedSweptSolid", "Brep"]) {
        Some("SolidModel")
    } else if within(&["SweptSolid", "AdvancedSweptSolid", "Brep", "Tessellation"]) {
        Some("SurfaceOrSolidModel")
    } else {
        None
    }
}

/// Whether the default export associates a material with an element of IFC
/// type `ifc_type`. An `IfcSpace` is none of the entities IFC4's
/// `IfcRelAssociatesMaterial.AllowedElements` takes (elements, element types,
/// door and window styles, structural members and ports), so it has none
/// (#1430), though Revit's own export associates one, which
/// [`write_step_with_space_materials`] also does. The consumers that list an
/// element's material (the elements CSV, the viewer's panels) follow this, as
/// they follow `placements`.
pub(super) fn associates_material(ifc_type: &str) -> bool {
    !ifc_type.eq_ignore_ascii_case("IFCSPACE")
}

/// How far the points of an outline reach along each of its two axes.
fn extents(outline: &[(f64, f64)]) -> (f64, f64) {
    let span = |axis: fn(&(f64, f64)) -> f64| {
        let low = outline.iter().map(axis).fold(f64::INFINITY, f64::min);
        let high = outline.iter().map(axis).fold(f64::NEG_INFINITY, f64::max);
        high - low
    };
    (span(|point| point.0), span(|point| point.1))
}

fn length(name: &str, feet: f64) -> super::entities::Property {
    super::entities::Property {
        name: name.into(),
        value: super::entities::PropertyValue::PositiveLengthFeet(feet),
    }
}

/// The token `emit_solid_shape` returns for `shape`, worked out before it is
/// written, so that a compound whose items have no shared type is written
/// with its items as union operands.
fn solid_kind(shape: &SolidShape) -> &'static str {
    match shape {
        SolidShape::ExtrudedArea(_)
        | SolidShape::RevolvedArea { .. }
        | SolidShape::PlacedRevolvedArea { .. }
        | SolidShape::PlacedExtrusion { .. } => "SweptSolid",
        SolidShape::SweptPath { .. } | SolidShape::SweptDisk { .. } => "AdvancedSweptSolid",
        SolidShape::FacetedBrep { .. } => "Brep",
        SolidShape::TriangulatedFaceSet { .. } => "Tessellation",
        SolidShape::BooleanResult { .. } => "CSG",
        SolidShape::Compound(items) => match items.as_slice() {
            [] => "Tessellation",
            [one] => solid_kind(one),
            _ => "CSG",
        },
    }
}

impl StepWriter<'_> {
    /// The `Position` and depth, metres, of an opening's extruded solid: the
    /// shared `solid_position` and the body's `depth_m`, or, for a cut with
    /// its own height (RE-93), a placement that far above the element's and
    /// that height.
    /// A port's `IfcLocalPlacement` at `point_feet` (model feet), its Z axis
    /// along `direction` (model axes) where given, in the frame of its
    /// element's placement `parent`, which sits at `element_location` turned
    /// by `rotation` about Z (#847).
    fn port_placement(
        &mut self,
        parent: usize,
        element_location: Option<[f64; 3]>,
        rotation: Option<f64>,
        point_feet: [f64; 3],
        direction: Option<[f64; 3]>,
    ) -> usize {
        let [ox, oy, oz] = element_location.unwrap_or([0.0; 3]);
        let (dx, dy, dz) = (point_feet[0] - ox, point_feet[1] - oy, point_feet[2] - oz);
        let angle = rotation.unwrap_or(0.0);
        let (c, s) = (angle.cos(), angle.sin());
        let local = [c * dx + s * dy, -s * dx + c * dy, dz];
        let point = self.id();
        self.emit_entity(
            point,
            format!(
                "IFCCARTESIANPOINT(({:.6},{:.6},{:.6}))",
                local[0] * 0.3048,
                local[1] * 0.3048,
                local[2] * 0.3048
            ),
        );
        // The Z axis along `direction`, and a reference direction across
        // it: up for a port that does not point up or down, else +X. Nothing
        // read gives the port's X axis, and IFC's default (+X) leaves none
        // for a Z axis along -X.
        let axes = direction.map(|[x, y, z]| {
            let local = [c * x + s * y, -s * x + c * y, z];
            let z_id = self.id();
            self.emit_entity(
                z_id,
                format!(
                    "IFCDIRECTION(({:.6},{:.6},{:.6}))",
                    local[0], local[1], local[2]
                ),
            );
            let reference = if local[2].abs() < 0.9 {
                "IFCDIRECTION((0.,0.,1.))"
            } else {
                "IFCDIRECTION((1.,0.,0.))"
            };
            let x_id = self.id();
            self.emit_entity(x_id, reference);
            (z_id, x_id)
        });
        let axis = self.id();
        self.emit_entity(
            axis,
            match axes {
                Some((z_id, x_id)) => format!("IFCAXIS2PLACEMENT3D(#{point},#{z_id},#{x_id})"),
                None => format!("IFCAXIS2PLACEMENT3D(#{point},$,$)"),
            },
        );
        let placement = self.id();
        self.emit_entity(placement, format!("IFCLOCALPLACEMENT(#{parent},#{axis})"));
        placement
    }

    fn opening_solid_position(
        &mut self,
        solid_position: usize,
        cut: Option<&OpeningCut>,
        depth_m: f64,
    ) -> (usize, f64) {
        let Some([z, height]) = cut.and_then(|cut| cut.z_range_feet) else {
            return (solid_position, depth_m);
        };
        let point = self.id();
        self.emit_entity(
            point,
            format!("IFCCARTESIANPOINT((0.,0.,{:.6}))", z * 0.3048),
        );
        let position = self.id();
        self.emit_entity(position, format!("IFCAXIS2PLACEMENT3D(#{point},$,$)"));
        (position, height * 0.3048)
    }

    fn new(timestamp: i64) -> Self {
        Self {
            out: String::new(),
            sink: None,
            next_id: 1,
            timestamp,
            space_materials: false,
            non_finite: None,
            shared: HashMap::new(),
        }
    }

    fn id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn emit_line<S: AsRef<str>>(&mut self, line: S) {
        self.out.push_str(line.as_ref());
        self.out.push('\n');
        if self.out.len() >= SPILL_BYTES {
            self.spill();
        }
    }

    fn emit_entity<S: AsRef<str>>(&mut self, id: usize, body: S) {
        let body = body.as_ref();
        if self.non_finite.is_none() && holds_non_finite(body) {
            self.non_finite = Some(id);
        }
        let _ = writeln!(self.out, "#{id}={body};");
        if self.out.len() >= SPILL_BYTES {
            self.spill();
        }
    }

    /// `body` as an entity, or the number of the same one where that is written already. For
    /// what says the same wherever it's used: a direction, or a property, which many sets
    /// hold with one value. Revit's export writes such a property once, too.
    fn emit_shared(&mut self, body: &str) -> usize {
        let key = text_key(body);
        if let Some(&written) = self.shared.get(&key) {
            return written;
        }
        let id = self.id();
        self.emit_entity(id, body);
        self.shared.insert(key, id);
        id
    }

    /// Hand the text held so far to the sink, if there is one; after the
    /// sink's first error the text is dropped unwritten.
    fn spill(&mut self) {
        if let Some(sink) = &mut self.sink {
            if sink.error.is_none() {
                match sink.writer.write_all(self.out.as_bytes()) {
                    Ok(()) => sink.written += self.out.len() as u64,
                    Err(error) => sink.error = Some(error),
                }
            }
            self.out.clear();
        }
    }

    /// Emit `pset` as one `IfcPropertySingleValue` per property, the
    /// `IfcPropertySet` holding them (GlobalId `set_gid`) and the
    /// `IfcRelDefinesByProperties` (GlobalId `rel_gid`) relating it to
    /// `object`.
    /// Emit a property set and its properties, with no relationship: the
    /// set id, for a type object's `HasPropertySets`.
    fn emit_bare_property_set(
        &mut self,
        owner_hist: usize,
        pset: &PropertySet,
        set_gid: &str,
    ) -> usize {
        if pset.name.starts_with("Qto_") {
            return self.emit_element_quantity(owner_hist, pset, set_gid);
        }
        let mut prop_ids: Vec<usize> = Vec::with_capacity(pset.properties.len());
        for prop in &pset.properties {
            let name_esc = escape(&prop.name);
            let value_step = prop.value.to_step();
            let entity = match prop.value {
                super::entities::PropertyValue::List(_) => "IFCPROPERTYLISTVALUE",
                super::entities::PropertyValue::Enumerated(_) => "IFCPROPERTYENUMERATEDVALUE",
                _ => "IFCPROPERTYSINGLEVALUE",
            };
            let property = format!("{entity}('{name_esc}',$,{value_step},$)");
            let property = self.emit_shared(&property);
            // `HasProperties` is a SET.
            if !prop_ids.contains(&property) {
                prop_ids.push(property);
            }
        }
        let refs = prop_ids
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        let set_id = self.id();
        let set_name = escape(&pset.name);
        self.emit_entity(
            set_id,
            format!("IFCPROPERTYSET('{set_gid}',#{owner_hist},'{set_name}',$,({refs}))"),
        );
        set_id
    }

    /// A `Qto_` set as IFC4's `IfcElementQuantity` (#822): each value that is
    /// a quantity ([`super::entities::PropertyValue::quantity`]) as its simple
    /// quantity, any other left out. [`Self::emit_property_set`] writes no set
    /// that has none.
    fn emit_element_quantity(
        &mut self,
        owner_hist: usize,
        pset: &PropertySet,
        set_gid: &str,
    ) -> usize {
        let mut quantity_ids: Vec<usize> = Vec::with_capacity(pset.properties.len());
        for prop in &pset.properties {
            let Some((entity, value)) = prop.value.quantity() else {
                continue;
            };
            let q_id = self.id();
            let name_esc = escape(&prop.name);
            self.emit_entity(q_id, format!("{entity}('{name_esc}',$,$,{value},$)"));
            quantity_ids.push(q_id);
        }
        let refs = quantity_ids
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        let set_id = self.id();
        let set_name = escape(&pset.name);
        self.emit_entity(
            set_id,
            format!("IFCELEMENTQUANTITY('{set_gid}',#{owner_hist},'{set_name}',$,$,({refs}))"),
        );
        set_id
    }

    fn emit_property_set(
        &mut self,
        owner_hist: usize,
        object: usize,
        pset: &PropertySet,
        set_gid: &str,
        rel_gid: &str,
    ) {
        // An IfcElementQuantity holds a quantity at least (#822).
        if pset.name.starts_with("Qto_")
            && pset
                .properties
                .iter()
                .all(|prop| prop.value.quantity().is_none())
        {
            return;
        }
        let set_id = self.emit_bare_property_set(owner_hist, pset, set_gid);
        let rel_id = self.id();
        self.emit_entity(
            rel_id,
            format!(
                "IFCRELDEFINESBYPROPERTIES('{rel_gid}',#{owner_hist},$,$,(#{object}),#{set_id})"
            ),
        );
    }

    /// A wall's `Axis` representation, written as Revit's IFC4 export
    /// writes it: an `IfcIndexedPolyCurve` of an `IfcCartesianPointList3D`
    /// in the `Axis` subcontext, `Curve3D`, through `points`, which are in the
    /// wall's own coordinates, feet: two for a line and three for an arc
    /// ([`super::wall_axes`]).
    fn emit_wall_axis(&mut self, points: &[[f64; 3]], axis_ctx: usize) -> usize {
        let list = points
            .iter()
            .map(|point| {
                let [x, y, z] = point.map(|v| v * 0.3048);
                format!("({x:.6},{y:.6},{z:.6})")
            })
            .collect::<Vec<_>>()
            .join(",");
        let list_id = self.id();
        self.emit_entity(list_id, format!("IFCCARTESIANPOINTLIST3D(({list}))"));
        let segments = if points.len() == 3 {
            "(IFCARCINDEX((1,2,3)))"
        } else {
            "$"
        };
        let curve = self.id();
        self.emit_entity(
            curve,
            format!("IFCINDEXEDPOLYCURVE(#{list_id},{segments},.F.)"),
        );
        let rep = self.id();
        self.emit_entity(
            rep,
            format!("IFCSHAPEREPRESENTATION(#{axis_ctx},'Axis','Curve3D',(#{curve}))"),
        );
        rep
    }

    /// Emit one `IfcProfileDef` subclass from an [`Extrusion`],
    /// dispatching on [`Extrusion::profile_override`]. Returns the
    /// entity ID of the emitted profile so the caller can wire it
    /// into an `IFCEXTRUDEDAREASOLID`.
    ///
    /// - `ex.profile_override = None` emits the default
    ///   `IFCRECTANGLEPROFILEDEF` from `width_feet` × `depth_feet`.
    /// - `Circle { radius }` emits `IFCCIRCLEPROFILEDEF`.
    /// - `IShape { … }` emits `IFCIShapeProfileDef` with a full
    ///   OverallWidth / OverallDepth / WebThickness /
    ///   FlangeThickness attribute set, and FilletRadius where it is known.
    /// - `TShape { … }` emits `IFCTShapeProfileDef`.
    /// - `LShape { … }` emits `IFCLShapeProfileDef` (EdgeRadius,
    ///   LegSlope = $).
    /// - `UShape { … }` emits `IFCUShapeProfileDef`.
    /// - `RectangleHollow { … }` emits
    ///   `IFCRectangleHollowProfileDef`.
    /// - `CircleHollow { … }` emits `IFCCircleHollowProfileDef`.
    /// - `ArbitraryClosed { points }` emits `IFCPOLYLINE` +
    ///   `IFCArbitraryClosedProfileDef`; if the polyline isn't
    ///   already closed (last == first), the writer appends the
    ///   first point at the tail.
    /// - `ArbitraryWithVoids { points, voids }` emits one
    ///   `IFCPOLYLINE` for the outer ring and one per hole, then
    ///   `IFCArbitraryProfileDefWithVoids`.
    ///
    /// All length values are converted from feet to metres at emit
    /// time (factor 0.3048).
    fn emit_profile_def(&mut self, ex: &Extrusion, profile_placement: usize) -> usize {
        use super::entities::ProfileDef;

        let profile_id = self.id();
        match &ex.profile_override {
            None | Some(ProfileDef::Rectangle { .. }) => {
                let (w_ft, d_ft) = match ex.profile_override {
                    Some(ProfileDef::Rectangle {
                        width_feet,
                        depth_feet,
                    }) => (width_feet, depth_feet),
                    _ => (ex.width_feet, ex.depth_feet),
                };
                let x_dim = w_ft * 0.3048;
                let y_dim = d_ft * 0.3048;
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCRECTANGLEPROFILEDEF(.AREA.,$,#{profile_placement},{x_dim:.6},{y_dim:.6})"
                    ),
                );
            }
            Some(ProfileDef::Circle { radius_feet }) => {
                let r = radius_feet * 0.3048;
                self.emit_entity(
                    profile_id,
                    format!("IFCCIRCLEPROFILEDEF(.AREA.,$,#{profile_placement},{r:.6})"),
                );
            }
            Some(ProfileDef::IShape {
                overall_width_feet,
                overall_depth_feet,
                web_thickness_feet,
                flange_thickness_feet,
                fillet_radius_feet,
            }) => {
                let w = overall_width_feet * 0.3048;
                let d = overall_depth_feet * 0.3048;
                let tw = web_thickness_feet * 0.3048;
                let tf = flange_thickness_feet * 0.3048;
                let fillet = fillet_radius_feet
                    .map_or_else(|| "$".into(), |feet| format!("{:.6}", feet * 0.3048));
                // IFCIShapeProfileDef(ProfileType, ProfileName,
                // Position, OverallWidth, OverallDepth,
                // WebThickness, FlangeThickness, FilletRadius?,
                // FlangeEdgeRadius?, FlangeSlope?) — ten attributes
                // in IFC4; the last two are IFC4 additions over
                // IFC2X3 and must still occupy their slots (#214).
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCISHAPEPROFILEDEF(.AREA.,$,#{profile_placement},{w:.6},{d:.6},{tw:.6},{tf:.6},{fillet},$,$)"
                    ),
                );
            }
            Some(ProfileDef::TShape {
                overall_depth_feet,
                flange_width_feet,
                web_thickness_feet,
                flange_thickness_feet,
            }) => {
                let d = overall_depth_feet * 0.3048;
                let fw = flange_width_feet * 0.3048;
                let tw = web_thickness_feet * 0.3048;
                let tf = flange_thickness_feet * 0.3048;
                // IFCTShapeProfileDef(ProfileType, ProfileName,
                // Position, Depth, FlangeWidth, WebThickness,
                // FlangeThickness, FilletRadius?, FlangeEdgeRadius?,
                // WebEdgeRadius?, WebSlope?, FlangeSlope?).
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCTSHAPEPROFILEDEF(.AREA.,$,#{profile_placement},{d:.6},{fw:.6},{tw:.6},{tf:.6},$,$,$,$,$)"
                    ),
                );
            }
            Some(ProfileDef::LShape {
                overall_depth_feet,
                overall_width_feet,
                thickness_feet,
            }) => {
                let d = overall_depth_feet * 0.3048;
                let w = overall_width_feet * 0.3048;
                let t = thickness_feet * 0.3048;
                // IFCLShapeProfileDef(ProfileType, ProfileName,
                // Position, Depth, Width, Thickness, FilletRadius?,
                // EdgeRadius?, LegSlope?).
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCLSHAPEPROFILEDEF(.AREA.,$,#{profile_placement},{d:.6},{w:.6},{t:.6},$,$,$)"
                    ),
                );
            }
            Some(ProfileDef::UShape {
                overall_depth_feet,
                flange_width_feet,
                web_thickness_feet,
                flange_thickness_feet,
            }) => {
                let d = overall_depth_feet * 0.3048;
                let fw = flange_width_feet * 0.3048;
                let tw = web_thickness_feet * 0.3048;
                let tf = flange_thickness_feet * 0.3048;
                // IFCUShapeProfileDef(ProfileType, ProfileName,
                // Position, Depth, FlangeWidth, WebThickness,
                // FlangeThickness, FilletRadius?,
                // EdgeRadius?, FlangeSlope?).
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCUSHAPEPROFILEDEF(.AREA.,$,#{profile_placement},{d:.6},{fw:.6},{tw:.6},{tf:.6},$,$,$)"
                    ),
                );
            }
            Some(ProfileDef::RectangleHollow {
                overall_width_feet,
                overall_depth_feet,
                wall_thickness_feet,
            }) => {
                let w = overall_width_feet * 0.3048;
                let d = overall_depth_feet * 0.3048;
                let t = wall_thickness_feet * 0.3048;
                // IFCRectangleHollowProfileDef(ProfileType, ProfileName,
                // Position, XDim, YDim, WallThickness,
                // InnerFilletRadius?, OuterFilletRadius?).
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,#{profile_placement},{w:.6},{d:.6},{t:.6},$,$)"
                    ),
                );
            }
            Some(ProfileDef::CircleHollow {
                radius_feet,
                wall_thickness_feet,
            }) => {
                let r = radius_feet * 0.3048;
                let t = wall_thickness_feet * 0.3048;
                // IFCCircleHollowProfileDef(ProfileType, ProfileName,
                // Position, Radius, WallThickness).
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCCIRCLEHOLLOWPROFILEDEF(.AREA.,$,#{profile_placement},{r:.6},{t:.6})"
                    ),
                );
            }
            Some(ProfileDef::ArbitraryClosed { points }) => {
                // Build the polyline by emitting one IFCCARTESIANPOINT
                // per vertex, then an IFCPOLYLINE that references them
                // as its Points list. Auto-close by appending the first
                // point if the last doesn't already equal it.
                let mut pts: Vec<(f64, f64)> = points
                    .iter()
                    .map(|(x, y)| (*x * 0.3048, *y * 0.3048))
                    .collect();
                if let (Some(first), Some(last)) = (pts.first().copied(), pts.last().copied()) {
                    if (first.0 - last.0).abs().max((first.1 - last.1).abs()) > 1e-9_f64 {
                        pts.push(first);
                    }
                }
                let mut point_ids: Vec<usize> = Vec::with_capacity(pts.len());
                for (x, y) in &pts {
                    let pt_id = self.id();
                    self.emit_entity(pt_id, format!("IFCCARTESIANPOINT(({x:.6},{y:.6}))"));
                    point_ids.push(pt_id);
                }
                let polyline_id = self.id();
                let refs = point_ids
                    .iter()
                    .map(|id| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(",");
                self.emit_entity(polyline_id, format!("IFCPOLYLINE(({refs}))"));
                // IFCArbitraryClosedProfileDef(ProfileType, ProfileName,
                // OuterCurve).
                self.emit_entity(
                    profile_id,
                    format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{polyline_id})"),
                );
            }
            Some(ProfileDef::IndexedPolyCurve { points, segments }) => {
                let curve_id = self.emit_indexed_poly_curve(points, segments);
                self.emit_entity(
                    profile_id,
                    format!("IFCARBITRARYCLOSEDPROFILEDEF(.AREA.,$,#{curve_id})"),
                );
            }
            Some(ProfileDef::IndexedPolyCurveWithVoids { outer, voids }) => {
                let outer_id = self.emit_indexed_poly_curve(&outer.points, &outer.segments);
                let inner_refs = voids
                    .iter()
                    .map(|void| {
                        format!(
                            "#{}",
                            self.emit_indexed_poly_curve(&void.points, &void.segments)
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                self.emit_entity(
                    profile_id,
                    format!("IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#{outer_id},({inner_refs}))"),
                );
            }
            Some(ProfileDef::ArbitraryWithVoids { points, voids }) => {
                let outer_id = self.emit_closed_polyline(points);
                let inner_ids: Vec<usize> = voids
                    .iter()
                    .map(|hole| self.emit_closed_polyline(hole))
                    .collect();
                let inner_refs = inner_ids
                    .iter()
                    .map(|id| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(",");
                // IFCArbitraryProfileDefWithVoids(ProfileType,
                // ProfileName, OuterCurve, InnerCurves) — four
                // attributes in IFC4, the fourth a set of curves.
                self.emit_entity(
                    profile_id,
                    format!("IFCARBITRARYPROFILEDEFWITHVOIDS(.AREA.,$,#{outer_id},({inner_refs}))"),
                );
            }
        }
        profile_id
    }

    /// Emit an `IFCINDEXEDPOLYCURVE` over `points` (feet in, metres out)
    /// with `segments`, and its `IFCCARTESIANPOINTLIST2D`. Returns the
    /// curve's entity id.
    fn emit_indexed_poly_curve(
        &mut self,
        points: &[(f64, f64)],
        segments: &[super::entities::CurveSegment],
    ) -> usize {
        let coords = points
            .iter()
            .map(|(x, y)| format!("({:.6},{:.6})", x * 0.3048, y * 0.3048))
            .collect::<Vec<_>>()
            .join(",");
        let list_id = self.id();
        self.emit_entity(list_id, format!("IFCCARTESIANPOINTLIST2D(({coords}))"));
        self.emit_segments(list_id, segments)
    }

    /// Emit the `FootPrint` representation of a site element's lines (#2424): an
    /// `IfcGeometricSet` of `IfcIndexedPolyCurve`s per colour, each with an
    /// `IfcStyledItem` and an `IfcCurveStyle` carrying its RGB colour.
    /// Returns the representation's id, or `None` where there is no curve.
    fn emit_site_footprint(
        &mut self,
        geom_ctx: usize,
        footprints: &[super::entities::SiteFootprint],
    ) -> Option<usize> {
        let mut sets = Vec::with_capacity(footprints.len());
        for footprint in footprints {
            let mut items = Vec::with_capacity(footprint.curves.len());
            for curve in &footprint.curves {
                items.push(self.emit_indexed_poly_curve(&curve.points, &curve.segments));
            }
            if items.is_empty() {
                continue;
            }
            let items = items
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            let set = self.id();
            self.emit_entity(set, format!("IFCGEOMETRICSET(({items}))"));
            let [r, g, b] = footprint.rgb;
            let colour = self.id();
            self.emit_entity(
                colour,
                format!(
                    "IFCCOLOURRGB($,{:.6},{:.6},{:.6})",
                    r as f64 / 255.0,
                    g as f64 / 255.0,
                    b as f64 / 255.0
                ),
            );
            let curve_style = self.id();
            self.emit_entity(curve_style, format!("IFCCURVESTYLE($,$,$,#{colour},$)"));
            let styled = self.id();
            self.emit_entity(styled, format!("IFCSTYLEDITEM(#{set},(#{curve_style}),$)"));
            sets.push(format!("#{set}"));
        }
        if sets.is_empty() {
            return None;
        }
        let rep = self.id();
        self.emit_entity(
            rep,
            format!(
                "IFCSHAPEREPRESENTATION(#{geom_ctx},'FootPrint','GeometricSet',({}))",
                sets.join(",")
            ),
        );
        Some(rep)
    }

    /// Emit an `IFCINDEXEDPOLYCURVE` over the points of `list_id`. Returns its entity id.
    fn emit_segments(
        &mut self,
        list_id: usize,
        segments: &[super::entities::CurveSegment],
    ) -> usize {
        use super::entities::CurveSegment;
        let curve_id = self.id();
        let _ = write!(self.out, "#{curve_id}=IFCINDEXEDPOLYCURVE(#{list_id},(");
        for (at, segment) in segments.iter().enumerate() {
            let (kind, points): (_, &[usize]) = match segment {
                CurveSegment::Line(ends) => ("IFCLINEINDEX((", ends),
                CurveSegment::Arc(points) => ("IFCARCINDEX((", points),
            };
            self.out.push_str(if at == 0 { "" } else { "," });
            self.out.push_str(kind);
            for (at, point) in points.iter().enumerate() {
                self.out.push_str(if at == 0 { "" } else { "," });
                // IFC indices count from 1.
                let _ = write!(self.out, "{}", point + 1);
            }
            self.out.push_str("))");
        }
        self.out.push_str("),.F.);\n");
        curve_id
    }

    /// Emit one `IFCCARTESIANPOINT` per vertex plus the
    /// `IFCPOLYLINE` that lists them, closing the ring by repeating
    /// the first point when the caller did not. Returns the polyline
    /// entity id. Coordinates are feet in, metres out.
    fn emit_closed_polyline(&mut self, points: &[(f64, f64)]) -> usize {
        let mut metres: Vec<(f64, f64)> = points
            .iter()
            .map(|(x, y)| (*x * 0.3048, *y * 0.3048))
            .collect();
        if let (Some(first), Some(last)) = (metres.first().copied(), metres.last().copied()) {
            if (first.0 - last.0).abs().max((first.1 - last.1).abs()) > 1e-9_f64 {
                metres.push(first);
            }
        }
        let mut point_ids: Vec<usize> = Vec::with_capacity(metres.len());
        for (x, y) in &metres {
            let pt_id = self.id();
            self.emit_entity(pt_id, format!("IFCCARTESIANPOINT(({x:.6},{y:.6}))"));
            point_ids.push(pt_id);
        }
        let polyline_id = self.id();
        let refs = point_ids
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        self.emit_entity(polyline_id, format!("IFCPOLYLINE(({refs}))"));
        polyline_id
    }

    /// Emit a richer solid body and
    /// return `(solid_entity_id, representation_type_token)`. The
    /// second value is the `IfcShapeRepresentation.RepresentationType`
    /// token that the caller should use: `"SweptSolid"` for
    /// extruded / revolved, `"AdvancedSweptSolid"` for a profile swept
    /// along a directrix, `"CSG"` for boolean results, `"Brep"` for
    /// faceted breps and `"Tessellation"` for triangulated face sets.
    /// IFC4's `IfcShapeRepresentationTypes` accepts only those item
    /// classes under each token (#1430).
    ///
    /// The caller is responsible for wrapping the returned entity
    /// ID in an `IfcShapeRepresentation` + `IfcProductDefinitionShape`
    /// chain.
    ///
    /// `solid_position` is the `IFCAXIS2PLACEMENT3D` that goes into
    /// the swept solid's `Position` slot, and `z_axis` the
    /// `IFCDIRECTION` used as the extrusion direction.
    ///
    /// `Position` is the profile's frame **inside** the object's own
    /// coordinate system, not a second copy of the object placement:
    /// a conforming consumer composes `ObjectPlacement × Position`, so
    /// passing the element's own axis here applies the element
    /// translation twice (#232). Callers that author their profiles in
    /// the element-local frame — every rvt-rs path does — pass the
    /// project-level identity placement.
    // Tracker: IFC-18, IFC-19, IFC-20.
    /// The representation items of `shape`: each of a
    /// [`SolidShape::Compound`]'s solids, else the one solid
    /// [`Self::emit_solid_shape`] writes, with the representation type.
    ///
    /// Where no one type takes all the items of a compound
    /// ([`shared_representation_type`]: a boolean result beside another kind)
    /// they are written as their union, whose operands are solids
    /// (`emit_solid_shape`'s `operand`), under `CSG`.
    fn emit_solid_items(
        &mut self,
        shape: &SolidShape,
        solid_position: usize,
        z_axis: usize,
    ) -> (Vec<usize>, &'static str) {
        match shape {
            SolidShape::Compound(items) if !items.is_empty() => {
                let kinds: std::collections::BTreeSet<&'static str> =
                    items.iter().map(solid_kind).collect();
                let shared = shared_representation_type(&kinds);
                // `CSG` takes boolean results alone, and no other type takes
                // one: without a shared type the items are written as their
                // union, so as operands.
                let operand = shared.is_none();
                let ids: Vec<usize> = items
                    .iter()
                    .map(|item| {
                        self.emit_solid_shape(item, solid_position, z_axis, operand)
                            .0
                    })
                    .collect();
                if let Some(kind) = shared {
                    return (ids, kind);
                }
                match ids.split_first() {
                    Some((first, rest)) => (vec![self.emit_union(*first, rest)], "CSG"),
                    None => (Vec::new(), "CSG"),
                }
            }
            _ => {
                let (id, kind) = self.emit_solid_shape(shape, solid_position, z_axis, false);
                (vec![id], kind)
            }
        }
    }

    /// The surface style `style` of the representation item `item`, as Revit's export gives every
    /// item of a body one (RE-589).
    fn emit_styled_item(&mut self, item: usize, style: Option<usize>) {
        if let Some(style) = style {
            let styled = self.id();
            self.emit_entity(styled, format!("IFCSTYLEDITEM(#{item},(#{style}),$)"));
        }
    }

    /// The `Body` representation of `shape` in `style`. `surface_styles` holds the
    /// `IfcSurfaceStyle` of each of the model's materials.
    fn emit_solid_body(
        &mut self,
        shape: &SolidShape,
        solid_position: usize,
        z_axis: usize,
        geom_ctx: usize,
        style: Option<&BodyStyle>,
        surface_styles: &[Option<usize>],
    ) -> usize {
        let (solid_ids, rep_type) =
            self.emit_body_items(shape, solid_position, z_axis, style, surface_styles);
        let items = solid_ids
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        let body = self.id();
        self.emit_entity(
            body,
            format!("IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','{rep_type}',({items}))"),
        );
        body
    }

    /// The items of a body, each in its surface style, and the type of a representation of them.
    fn emit_body_items(
        &mut self,
        shape: &SolidShape,
        solid_position: usize,
        z_axis: usize,
        style: Option<&BodyStyle>,
        surface_styles: &[Option<usize>],
    ) -> (Vec<usize>, &'static str) {
        let surface_style = |material: Option<usize>| *surface_styles.get(material?)?;
        let parts = match (shape, style) {
            (
                SolidShape::TriangulatedFaceSet {
                    vertices_feet,
                    triangles,
                },
                Some(style),
            ) => style
                .by_material(triangles.len())
                .map(|parts| (vertices_feet, triangles, parts)),
            _ => None,
        };
        if let Some((vertices_feet, triangles, parts)) = parts {
            // One list of points for all the parts, and a face set for each material.
            let (points, corners) = self.emit_point_list(vertices_feet);
            let mut sets = Vec::with_capacity(parts.len());
            for (material, places) in parts {
                let part = places.iter().filter_map(|&place| triangles.get(place));
                let set = self.emit_faces(points, &corners, part, "$");
                self.emit_styled_item(set, surface_style(material));
                sets.push(set);
            }
            (sets, "Tessellation")
        } else {
            let (ids, kind) = self.emit_solid_items(shape, solid_position, z_axis);
            let surface_style = surface_style(style.and_then(BodyStyle::whole));
            for &id in &ids {
                self.emit_styled_item(id, surface_style);
            }
            (ids, kind)
        }
    }

    /// The `Body` representation of a body in its `layers`, each solid of `solids` in the
    /// surface style of its layer's material.
    fn emit_layered_body(
        &mut self,
        layers: &super::body_styles::Layers,
        solids: &[(usize, SolidShape)],
        solid_position: usize,
        z_axis: usize,
        geom_ctx: usize,
        surface_styles: &[Option<usize>],
    ) -> usize {
        let kinds: std::collections::BTreeSet<&'static str> =
            solids.iter().map(|(_, solid)| solid_kind(solid)).collect();
        // Every one is a swept solid or a brep, which have a type in common.
        let rep_type = shared_representation_type(&kinds).unwrap_or("SolidModel");
        let mut items = Vec::with_capacity(solids.len());
        for (layer, solid) in solids {
            let material = layers.material(*layer);
            let style = material.and_then(|material| *surface_styles.get(material)?);
            let (ids, _) = self.emit_solid_items(solid, solid_position, z_axis);
            for id in ids {
                self.emit_styled_item(id, style);
                items.push(format!("#{id}"));
            }
        }
        let body = self.id();
        self.emit_entity(
            body,
            format!(
                "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','{rep_type}',({}))",
                items.join(",")
            ),
        );
        body
    }

    /// The `Body` representation of an element whose body is the representation map `map`, where
    /// its own placement puts it. `unmoved` is the operator that moves nothing, one for all.
    fn emit_mapped_body(
        &mut self,
        map: usize,
        unmoved: &mut Option<usize>,
        geom_ctx: usize,
    ) -> usize {
        let operator = *unmoved.get_or_insert_with(|| {
            let origin = self.id();
            self.emit_entity(origin, "IFCCARTESIANPOINT((0.,0.,0.))");
            let operator = self.id();
            self.emit_entity(
                operator,
                format!("IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#{origin},1.,$)"),
            );
            operator
        });
        let item = self.id();
        self.emit_entity(item, format!("IFCMAPPEDITEM(#{map},#{operator})"));
        let body = self.id();
        self.emit_entity(
            body,
            format!("IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','MappedRepresentation',(#{item}))"),
        );
        body
    }

    /// A triangle mesh as an `IfcTriangulatedFaceSet`, `closed` its attribute of that name.
    fn emit_face_set(
        &mut self,
        vertices_feet: &[[f64; 3]],
        triangles: &[super::entities::BrepTriangle],
        closed: &str,
    ) -> usize {
        let (points, corners) = self.emit_point_list(vertices_feet);
        self.emit_faces(points, &corners, triangles.iter(), closed)
    }

    /// Append the `IfcCartesianPointList3D` numbered `list_id` of `points_feet`, from after its
    /// number to the end of its line.
    fn push_points(&mut self, list_id: usize, points_feet: &[[f64; 3]]) {
        self.out.push_str("IFCCARTESIANPOINTLIST3D((");
        for (i, [x, y, z]) in points_feet.iter().enumerate() {
            let (xm, ym, zm) = (x * 0.3048, y * 0.3048, z * 0.3048);
            if self.non_finite.is_none() && (!xm.is_finite() || !ym.is_finite() || !zm.is_finite())
            {
                self.non_finite = Some(list_id);
            }
            if i > 0 {
                self.out.push(',');
            }
            self.out.push('(');
            push_f64_6(&mut self.out, xm);
            self.out.push(',');
            push_f64_6(&mut self.out, ym);
            self.out.push(',');
            push_f64_6(&mut self.out, zm);
            self.out.push(')');
        }
        self.out.push_str("));\n");
    }

    /// The places of a mesh's corners as an `IfcCartesianPointList3D`, and which of them each
    /// corner is at. The list is one that's written already, where another mesh has the same.
    fn emit_point_list(&mut self, vertices_feet: &[[f64; 3]]) -> (usize, Vec<u32>) {
        // Key to the last digit that's written without saturating huge finite coordinates onto
        // non-finite ones, so `self.non_finite` in `push_points` is never bypassed.
        #[derive(PartialEq, Eq, Hash)]
        enum Coord {
            Scaled(i64),
            Bits(u64),
            NonFinite,
        }
        let millionth = |feet: f64| {
            if !feet.is_finite() {
                return Coord::NonFinite;
            }
            if feet.abs() < 1e12 {
                Coord::Scaled((feet * 0.3048 * 1_000_000.0).round() as i64)
            } else {
                Coord::Bits((feet + 0.0).to_bits())
            }
        };
        let places =
            super::shared_corners::places(vertices_feet.iter().map(|point| point.map(millionth)));
        let first = places.first.iter();
        let points_feet: Vec<[f64; 3]> = first.map(|&corner| vertices_feet[corner]).collect();
        let list = self.emit_places(&points_feet);
        (list, places.of_corner)
    }

    /// `points_feet` as an `IfcCartesianPointList3D`, or the number of the same one.
    fn emit_places(&mut self, points_feet: &[[f64; 3]]) -> usize {
        let start = self.out.len();
        let list_id = self.id();
        let _ = write!(self.out, "#{list_id}=");
        let points = self.out.len();
        self.push_points(list_id, points_feet);
        let text = &self.out[points..];
        let key = text_key(text);
        if let Some(&written) = self.shared.get(&key) {
            self.out.truncate(start);
            self.next_id = list_id;
            return written;
        }
        self.shared.insert(key, list_id);
        if self.out.len() >= SPILL_BYTES {
            self.spill();
        }
        list_id
    }

    /// `triangles` as an `IfcTriangulatedFaceSet` on the point list `list_id`, where `corners` says
    /// which point each corner of the mesh is.
    fn emit_faces<'t>(
        &mut self,
        list_id: usize,
        corners: &[u32],
        triangles: impl Iterator<Item = &'t super::entities::BrepTriangle>,
        closed: &str,
    ) -> usize {
        // A triangle pointing outside the mesh is left out rather than written dangling. So is
        // one with two corners at one place, which has no area, unless there is no other.
        let drawn: Vec<[u32; 3]> = triangles
            .filter_map(|t| {
                let [a, b, c] = [t.0, t.1, t.2].map(|corner| corners.get(corner as usize).copied());
                Some([a?, b?, c?])
            })
            .collect();
        let has_area = |[a, b, c]: &[u32; 3]| a != b && b != c && c != a;
        let none_has = !drawn.iter().any(has_area);
        // `CoordIndex` is 1-based.
        let set_id = self.id();
        let _ = write!(
            self.out,
            "#{set_id}=IFCTRIANGULATEDFACESET(#{list_id},$,{closed},("
        );
        let mut first = true;
        for [a, b, c] in drawn.iter().filter(|t| none_has || has_area(t)) {
            if !first {
                self.out.push(',');
            }
            first = false;
            self.out.push('(');
            push_u32(&mut self.out, a + 1);
            self.out.push(',');
            push_u32(&mut self.out, b + 1);
            self.out.push(',');
            push_u32(&mut self.out, c + 1);
            self.out.push(')');
        }
        self.out.push_str("),$);\n");
        if self.out.len() >= SPILL_BYTES {
            self.spill();
        }
        set_id
    }

    /// The union of solids `first` and `rest`, as nested `IfcBooleanResult`s.
    fn emit_union(&mut self, first: usize, rest: &[usize]) -> usize {
        let mut solid_id = first;
        for other in rest {
            let union = self.id();
            self.emit_entity(
                union,
                format!("IFCBOOLEANRESULT(.UNION.,#{solid_id},#{other})"),
            );
            solid_id = union;
        }
        solid_id
    }

    /// One solid of a body. `operand` says it is an operand of an
    /// `IfcBooleanResult` (a union of a compound's items, or an operand of a
    /// [`SolidShape::BooleanResult`]): IFC4 takes a tessellated operand only
    /// where it is closed (`IfcBooleanResult.FirstOperandClosed` and
    /// `SecondOperandClosed`), and the face set records `Closed` as `$`, so a
    /// triangulated operand is written as the faceted brep of the same
    /// triangles, a solid with no such rule (#1430).
    fn emit_solid_shape(
        &mut self,
        shape: &SolidShape,
        solid_position: usize,
        z_axis: usize,
        operand: bool,
    ) -> (usize, &'static str) {
        match shape {
            SolidShape::ExtrudedArea(ex) => {
                // Same chain as the inline extrusion path — call
                // emit_profile_def then wrap in IFCEXTRUDEDAREASOLID.
                let profile_origin = self.id();
                self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
                let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                let profile_placement = self.id();
                self.emit_entity(
                    profile_placement,
                    format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
                );
                let profile_id = self.emit_profile_def(ex, profile_placement);
                let depth = ex.height_feet * 0.3048;
                let solid_id = self.id();
                self.emit_entity(
                    solid_id,
                    format!(
                        "IFCEXTRUDEDAREASOLID(#{profile_id},#{solid_position},#{z_axis},{depth:.6})"
                    ),
                );
                (solid_id, "SweptSolid")
            }
            SolidShape::RevolvedArea {
                profile,
                axis_origin_feet,
                axis_direction,
                angle_radians,
            } => {
                // Axis-of-revolution: IfcAxis1Placement (Location,
                // Direction). Both location and direction are
                // element-local.
                let axis_origin_id = self.id();
                let [ox, oy, oz] = *axis_origin_feet;
                let (ox, oy, oz) = (ox * 0.3048, oy * 0.3048, oz * 0.3048);
                self.emit_entity(
                    axis_origin_id,
                    format!("IFCCARTESIANPOINT(({ox:.6},{oy:.6},{oz:.6}))"),
                );
                let axis_dir_id = self.id();
                let [dx, dy, dz] = *axis_direction;
                // Normalise to unit vector per IFC4.
                let mag = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-12);
                let (dx, dy, dz) = (dx / mag, dy / mag, dz / mag);
                self.emit_entity(
                    axis_dir_id,
                    format!("IFCDIRECTION(({dx:.6},{dy:.6},{dz:.6}))"),
                );
                let axis1_id = self.id();
                self.emit_entity(
                    axis1_id,
                    format!("IFCAXIS1PLACEMENT(#{axis_origin_id},#{axis_dir_id})"),
                );
                // Profile (same 2D placement boilerplate as
                // extruded-area). Reuse emit_profile_def by wrapping
                // our ProfileDef in a temporary Extrusion — the
                // emit_profile_def signature takes an Extrusion but
                // only reads profile_override / width_feet / depth_feet.
                let profile_origin = self.id();
                self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
                let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                let profile_placement = self.id();
                self.emit_entity(
                    profile_placement,
                    format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
                );
                let wrap_ex = Extrusion {
                    width_feet: 0.0,
                    depth_feet: 0.0,
                    height_feet: 0.0,
                    profile_override: Some(profile.clone()),
                };
                let profile_id = self.emit_profile_def(&wrap_ex, profile_placement);
                let solid_id = self.id();
                // IFCREVOLVEDAREASOLID(SweptArea, Position, Axis, Angle).
                // SI units = radians, writer converts caller's angle
                // (already in radians) at identity.
                self.emit_entity(
                    solid_id,
                    format!(
                        "IFCREVOLVEDAREASOLID(#{profile_id},#{solid_position},#{axis1_id},{angle_radians:.6})"
                    ),
                );
                (solid_id, "SweptSolid")
            }
            SolidShape::PlacedRevolvedArea {
                profile,
                origin_feet,
                axis_direction,
                radial_direction,
                angle_radians,
            } => {
                // IFC's profile and revolution axis share the Position XY
                // plane. Local Y is the revolution axis; local X is radial.
                let unit = |v: [f64; 3]| {
                    let length = v.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-12);
                    v.map(|x| x / length)
                };
                let y = unit(*axis_direction);
                let x = unit(*radial_direction);
                let z = unit([
                    x[1] * y[2] - x[2] * y[1],
                    x[2] * y[0] - x[0] * y[2],
                    x[0] * y[1] - x[1] * y[0],
                ]);
                let x = [
                    y[1] * z[2] - y[2] * z[1],
                    y[2] * z[0] - y[0] * z[2],
                    y[0] * z[1] - y[1] * z[0],
                ];
                let origin = self.id();
                self.emit_entity(
                    origin,
                    format!(
                        "IFCCARTESIANPOINT(({:.6},{:.6},{:.6}))",
                        origin_feet[0] * 0.3048,
                        origin_feet[1] * 0.3048,
                        origin_feet[2] * 0.3048
                    ),
                );
                let normal = self.id();
                self.emit_entity(
                    normal,
                    format!("IFCDIRECTION(({:.15},{:.15},{:.15}))", z[0], z[1], z[2]),
                );
                let radial = self.id();
                self.emit_entity(
                    radial,
                    format!("IFCDIRECTION(({:.15},{:.15},{:.15}))", x[0], x[1], x[2]),
                );
                let position = self.id();
                self.emit_entity(
                    position,
                    format!("IFCAXIS2PLACEMENT3D(#{origin},#{normal},#{radial})"),
                );
                let local_origin = self.id();
                self.emit_entity(local_origin, "IFCCARTESIANPOINT((0.,0.,0.))");
                let local_axis = self.emit_shared("IFCDIRECTION((0.,1.,0.))");
                let axis = self.id();
                self.emit_entity(
                    axis,
                    format!("IFCAXIS1PLACEMENT(#{local_origin},#{local_axis})"),
                );
                let profile_origin = self.id();
                self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
                let profile_position = self.id();
                self.emit_entity(
                    profile_position,
                    format!("IFCAXIS2PLACEMENT2D(#{profile_origin},$)"),
                );
                let wrapped = Extrusion {
                    width_feet: 0.0,
                    depth_feet: 0.0,
                    height_feet: 0.0,
                    profile_override: Some(profile.clone()),
                };
                let profile = self.emit_profile_def(&wrapped, profile_position);
                let id = self.id();
                // Six decimals would turn 2*pi into an almost-closed solid.
                let angle = if (angle_radians - std::f64::consts::TAU).abs() < 1e-10 {
                    std::f64::consts::TAU
                } else {
                    *angle_radians
                };
                self.emit_entity(
                    id,
                    format!("IFCREVOLVEDAREASOLID(#{profile},#{position},#{axis},{angle:.15})"),
                );
                (id, "SweptSolid")
            }
            SolidShape::Compound(items) => {
                // Nested in another solid, the items are one: their union.
                let union = items.len() > 1;
                let parts: Vec<(usize, &'static str)> = items
                    .iter()
                    .map(|item| {
                        self.emit_solid_shape(item, solid_position, z_axis, operand || union)
                    })
                    .collect();
                let Some(((first, kind), rest)) = parts.split_first() else {
                    return self.emit_solid_shape(
                        &SolidShape::TriangulatedFaceSet {
                            vertices_feet: Vec::new(),
                            triangles: Vec::new(),
                        },
                        solid_position,
                        z_axis,
                        operand,
                    );
                };
                if rest.is_empty() {
                    return (*first, *kind);
                }
                let rest: Vec<usize> = rest.iter().map(|(id, _)| *id).collect();
                (self.emit_union(*first, &rest), "CSG")
            }
            SolidShape::BooleanResult { .. } => {
                // Each operand, then IFCBOOLEANRESULT(op, first, second). A
                // wall's profile cuts nest one level per cut down the first
                // operand (#1845), so the chain is walked as a loop, writing
                // in the order recursion did: the innermost first operand,
                // then each level's second operand and its result.
                let mut chain = Vec::new();
                let mut at = shape;
                while let SolidShape::BooleanResult {
                    op,
                    operand_a,
                    operand_b,
                } = at
                {
                    chain.push((op, operand_b.as_ref()));
                    at = operand_a.as_ref();
                }
                let (mut a_id, _) = self.emit_solid_shape(at, solid_position, z_axis, true);
                for (op, operand_b) in chain.into_iter().rev() {
                    let (b_id, _) = self.emit_solid_shape(operand_b, solid_position, z_axis, true);
                    let solid_id = self.id();
                    self.emit_entity(
                        solid_id,
                        format!("IFCBOOLEANRESULT({},#{a_id},#{b_id})", op.as_step_keyword()),
                    );
                    a_id = solid_id;
                }
                (a_id, "CSG")
            }
            SolidShape::FacetedBrep {
                vertices_feet,
                triangles,
            } => {
                // One IfcCartesianPoint per vertex.
                let mut vert_ids: Vec<usize> = Vec::with_capacity(vertices_feet.len());
                for [x, y, z] in vertices_feet {
                    let (xm, ym, zm) = (x * 0.3048, y * 0.3048, z * 0.3048);
                    let pid = self.id();
                    self.emit_entity(pid, format!("IFCCARTESIANPOINT(({xm:.6},{ym:.6},{zm:.6}))"));
                    vert_ids.push(pid);
                }
                // One IfcPolyLoop + IfcFaceBound + IfcFace per triangle.
                // Triangles with out-of-range indices are skipped so
                // downstream parsers don't choke on a dangling ref;
                // debug builds panic instead so the caller learns
                // about bad mesh input during testing.
                let mut face_ids: Vec<usize> = Vec::new();
                for tri in triangles {
                    let idx_a = tri.0 as usize;
                    let idx_b = tri.1 as usize;
                    let idx_c = tri.2 as usize;
                    if idx_a >= vert_ids.len() || idx_b >= vert_ids.len() || idx_c >= vert_ids.len()
                    {
                        debug_assert!(
                            false,
                            "FacetedBrep triangle ({},{},{}) refers to vertex out of range (len={})",
                            tri.0,
                            tri.1,
                            tri.2,
                            vert_ids.len(),
                        );
                        continue;
                    }
                    let (va, vb, vc) = (vert_ids[idx_a], vert_ids[idx_b], vert_ids[idx_c]);
                    let loop_id = self.id();
                    self.emit_entity(loop_id, format!("IFCPOLYLOOP((#{va},#{vb},#{vc}))"));
                    let bound_id = self.id();
                    self.emit_entity(bound_id, format!("IFCFACEBOUND(#{loop_id},.T.)"));
                    let face_id = self.id();
                    self.emit_entity(face_id, format!("IFCFACE((#{bound_id}))"));
                    face_ids.push(face_id);
                }
                // IfcClosedShell wrapping all faces, then IfcFacetedBrep.
                let shell_id = self.id();
                let face_refs = face_ids
                    .iter()
                    .map(|id| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(",");
                self.emit_entity(shell_id, format!("IFCCLOSEDSHELL(({face_refs}))"));
                let brep_id = self.id();
                self.emit_entity(
                    brep_id,
                    format!(
                        "IFCFACETEDBREP(#{brep_id_placeholder})",
                        brep_id_placeholder = shell_id
                    ),
                );
                (brep_id, "Brep")
            }
            SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            } if operand => {
                let count = vertices_feet.len();
                let brep = SolidShape::FacetedBrep {
                    vertices_feet: vertices_feet.clone(),
                    triangles: triangles
                        .iter()
                        .filter(|t| [t.0, t.1, t.2].iter().all(|&i| (i as usize) < count))
                        .cloned()
                        .collect(),
                };
                self.emit_solid_shape(&brep, solid_position, z_axis, false)
            }
            SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            } => (
                self.emit_face_set(vertices_feet, triangles, "$"),
                "Tessellation",
            ),
            SolidShape::SweptPath {
                profile,
                directrix_points_feet,
                fixed_reference,
            } => {
                // IFC-17: IfcFixedReferenceSweptAreaSolid. Profile
                // sweeps along the directrix polyline, orthogonal
                // at every sample, with `fixed_reference` providing
                // the "up" direction.

                // Directrix — one IfcCartesianPoint per vertex, then
                // an IfcPolyline referencing them.
                let mut dir_pt_ids: Vec<usize> = Vec::with_capacity(directrix_points_feet.len());
                for [x, y, z] in directrix_points_feet {
                    let (xm, ym, zm) = (x * 0.3048, y * 0.3048, z * 0.3048);
                    let pt = self.id();
                    self.emit_entity(pt, format!("IFCCARTESIANPOINT(({xm:.6},{ym:.6},{zm:.6}))"));
                    dir_pt_ids.push(pt);
                }
                let directrix = self.id();
                let pt_refs = dir_pt_ids
                    .iter()
                    .map(|id| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(",");
                self.emit_entity(directrix, format!("IFCPOLYLINE(({pt_refs}))"));

                // Profile — same 2D placement pattern as
                // emit_profile_def. Wrap ProfileDef in a temporary
                // Extrusion to reuse the existing helper (its
                // dimensions aren't used since we override via
                // profile_override).
                let profile_origin = self.id();
                self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
                let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                let profile_placement = self.id();
                self.emit_entity(
                    profile_placement,
                    format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
                );
                let wrap_ex = Extrusion {
                    width_feet: 0.0,
                    depth_feet: 0.0,
                    height_feet: 0.0,
                    profile_override: Some(profile.clone()),
                };
                let profile_id = self.emit_profile_def(&wrap_ex, profile_placement);

                // Fixed reference — normalise to unit length.
                let [fx, fy, fz] = *fixed_reference;
                let mag = (fx * fx + fy * fy + fz * fz).sqrt().max(1e-12);
                let (fx, fy, fz) = (fx / mag, fy / mag, fz / mag);
                let fixed_ref_id = self.id();
                self.emit_entity(
                    fixed_ref_id,
                    format!("IFCDIRECTION(({fx:.6},{fy:.6},{fz:.6}))"),
                );

                // IFCFIXEDREFERENCESWEPTAREASOLID(SweptArea, Position,
                //   Directrix, StartParam, EndParam, FixedReference).
                // StartParam / EndParam = $ means use the full
                // directrix from start to end — the IFC4 default.
                let solid_id = self.id();
                self.emit_entity(
                    solid_id,
                    format!(
                        "IFCFIXEDREFERENCESWEPTAREASOLID(#{profile_id},#{solid_position},#{directrix},$,$,#{fixed_ref_id})"
                    ),
                );
                // IFC4 reserves `SweptSolid` for extruded and revolved
                // solids; a fixed-reference sweep is `AdvancedSweptSolid`
                // (IfcShapeRepresentationTypes, #1430).
                (solid_id, "AdvancedSweptSolid")
            }
            SolidShape::SweptDisk {
                points_feet,
                segments,
                radius_feet,
            } => {
                let list = self.id();
                let _ = write!(self.out, "#{list}=");
                self.push_points(list, points_feet);
                let directrix = self.emit_segments(list, segments);
                let solid_id = self.id();
                self.emit_entity(
                    solid_id,
                    format!(
                        "IFCSWEPTDISKSOLID(#{directrix},{:.6},$,$,$)",
                        radius_feet * 0.3048
                    ),
                );
                (solid_id, "AdvancedSweptSolid")
            }
            SolidShape::PlacedExtrusion {
                profile,
                origin_feet,
                axis,
                ref_direction,
                depth_feet,
            } => {
                // RE-52: IfcExtrudedAreaSolid with its own Position, so the
                // profile's plane is stated rather than implied.
                let profile_origin = self.id();
                self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
                let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                let profile_placement = self.id();
                self.emit_entity(
                    profile_placement,
                    format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
                );
                let wrap_ex = Extrusion {
                    width_feet: 0.0,
                    depth_feet: 0.0,
                    height_feet: 0.0,
                    profile_override: Some(profile.clone()),
                };
                let profile_id = self.emit_profile_def(&wrap_ex, profile_placement);
                let unit = |v: [f64; 3]| {
                    let mag = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-12);
                    (v[0] / mag, v[1] / mag, v[2] / mag)
                };
                let [ox, oy, oz] = *origin_feet;
                let origin_id = self.id();
                self.emit_entity(
                    origin_id,
                    format!(
                        "IFCCARTESIANPOINT(({:.6},{:.6},{:.6}))",
                        ox * 0.3048,
                        oy * 0.3048,
                        oz * 0.3048
                    ),
                );
                let (ax, ay, az) = unit(*axis);
                let axis_id = self.id();
                self.emit_entity(axis_id, format!("IFCDIRECTION(({ax:.9},{ay:.9},{az:.9}))"));
                let (rx, ry, rz) = unit(*ref_direction);
                let ref_id = self.id();
                self.emit_entity(ref_id, format!("IFCDIRECTION(({rx:.9},{ry:.9},{rz:.9}))"));
                let position = self.id();
                self.emit_entity(
                    position,
                    format!("IFCAXIS2PLACEMENT3D(#{origin_id},#{axis_id},#{ref_id})"),
                );
                let depth = depth_feet * 0.3048;
                let solid_id = self.id();
                self.emit_entity(
                    solid_id,
                    format!("IFCEXTRUDEDAREASOLID(#{profile_id},#{position},#{z_axis},{depth:.6})"),
                );
                (solid_id, "SweptSolid")
            }
        }
    }

    /// The IfcUnitAssignment: the SI units every value is written in
    /// (#403). The writer converts Revit's feet, square and cubic feet and
    /// pounds on the way out and writes angles in radians, so these are
    /// the units a reader must apply. `model.units`, Revit's display units
    ///, describe the source model and stay out of it; the export
    /// diagnostics report them. A model with a thermal transmittance in any
    /// element's property set also gets kelvin and W/(m²·K), the derived unit
    /// its values are in (RE-194), as Revit's export declares it; one with a
    /// pressure, power, voltage, current or volumetric flow rate, in an
    /// element's or a type object's set, gets pascal, watt, volt, ampere or
    /// m³/s (RE-210).
    // Tracker: IFC-40.
    fn emit_unit_assignment(&mut self, model: &IfcModel) -> Vec<usize> {
        let mut units: Vec<usize> = [
            ("LENGTHUNIT", "$", "METRE"),
            ("AREAUNIT", "$", "SQUARE_METRE"),
            ("VOLUMEUNIT", "$", "CUBIC_METRE"),
            ("PLANEANGLEUNIT", "$", "RADIAN"),
            ("MASSUNIT", ".KILO.", "GRAM"),
            ("TIMEUNIT", "$", "SECOND"),
        ]
        .into_iter()
        .map(|(unit_type, prefix, name)| {
            let id = self.id();
            self.emit_entity(id, format!("IFCSIUNIT(*,.{unit_type}.,{prefix},.{name}.)"));
            id
        })
        .collect();
        // Whether any value written in a property set, on an element or a
        // type object, is of the kind `kind` tests.
        fn any_value(
            value: &super::entities::PropertyValue,
            kind: fn(&super::entities::PropertyValue) -> bool,
        ) -> bool {
            match value {
                super::entities::PropertyValue::List(items) => {
                    items.iter().any(|item| any_value(item, kind))
                }
                value => kind(value),
            }
        }
        let uses = |kind: fn(&super::entities::PropertyValue) -> bool| {
            model
                .entities
                .iter()
                .filter_map(|entity| match entity {
                    super::entities::IfcEntity::ElementPropertySet { set, .. } => Some(set),
                    super::entities::IfcEntity::BuildingElement { property_set, .. } => {
                        property_set.as_ref()
                    }
                    _ => None,
                })
                .chain(model.type_property_sets.values().flatten())
                .any(|set| {
                    set.properties
                        .iter()
                        .any(|property| any_value(&property.value, kind))
                })
        };
        use super::entities::PropertyValue as V;
        let thermal = uses(|v| matches!(v, V::ThermalTransmittance(_)));
        if thermal {
            let (kilogram, second) = (units[4], units[5]);
            let kelvin = self.id();
            self.emit_entity(
                kelvin,
                "IFCSIUNIT(*,.THERMODYNAMICTEMPERATUREUNIT.,$,.KELVIN.)",
            );
            let elements: Vec<usize> = [(kilogram, 1), (kelvin, -1), (second, -3)]
                .into_iter()
                .map(|(unit, exponent)| {
                    let id = self.id();
                    self.emit_entity(id, format!("IFCDERIVEDUNITELEMENT(#{unit},{exponent})"));
                    id
                })
                .collect();
            let derived = self.id();
            self.emit_entity(
                derived,
                format!(
                    "IFCDERIVEDUNIT(({}),.THERMALTRANSMITTANCEUNIT.,$)",
                    elements
                        .iter()
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            );
            units.extend([kelvin, derived]);
        }
        // Revit's air flow, pressure, power, voltage and current parameters
        // (RE-210), in the SI units Revit's export declares for them.
        for (kind, unit_type, name) in [
            (
                (|v| matches!(v, V::Pressure(_))) as fn(&V) -> bool,
                "PRESSUREUNIT",
                "PASCAL",
            ),
            (|v| matches!(v, V::Power(_)), "POWERUNIT", "WATT"),
            (
                |v| matches!(v, V::ElectricVoltage(_)),
                "ELECTRICVOLTAGEUNIT",
                "VOLT",
            ),
            (
                |v| matches!(v, V::ElectricCurrent(_)),
                "ELECTRICCURRENTUNIT",
                "AMPERE",
            ),
        ] {
            if uses(kind) {
                let id = self.id();
                self.emit_entity(id, format!("IFCSIUNIT(*,.{unit_type}.,$,.{name}.)"));
                units.push(id);
            }
        }
        if uses(|v| matches!(v, V::VolumetricFlowRate(_))) {
            let (metre, second) = (units[0], units[5]);
            let elements: Vec<usize> = [(metre, 3), (second, -1)]
                .into_iter()
                .map(|(unit, exponent)| {
                    let id = self.id();
                    self.emit_entity(id, format!("IFCDERIVEDUNITELEMENT(#{unit},{exponent})"));
                    id
                })
                .collect();
            let derived = self.id();
            self.emit_entity(
                derived,
                format!(
                    "IFCDERIVEDUNIT((#{},#{}),.VOLUMETRICFLOWRATEUNIT.,$)",
                    elements[0], elements[1]
                ),
            );
            units.push(derived);
        }
        units
    }

    fn emit_header(&mut self, model: &IfcModel) {
        let project = escape(model.project_name.as_deref().unwrap_or("Untitled"));
        // `escape` makes a string literal safe; this text goes in a comment,
        // where the file's own PartAtom id or version could end it with `*/`
        // and write the rest as STEP (#1845).
        let desc = escape(model.description.as_deref().unwrap_or(
            "Produced by rvt-rs (https://github.com/DrunkOnJava/rvt-rs) — \
                 clean-room Apache-2 Revit reader.",
        ))
        .replace("*/", "* /");
        self.emit_line("ISO-10303-21;");
        self.emit_line("HEADER;");
        // CoordinationView is IFC2X3's view (#2253). IFC4's Reference View
        // has no Boolean operations (its IfcOpeningElement definition), and
        // this writer's bodies include IfcBooleanResult, so the file names
        // Design Transfer View, as Revit's own IFC4 export of that view does.
        self.emit_line("FILE_DESCRIPTION(('ViewDefinition [DesignTransferView_V1.0]'),'2;1');");
        // The system that the data comes from: the release that saved the file.
        let origin = match model.global_ids.revit_version {
            Some(release) => format!("Revit {release}, read by rvt-rs"),
            None => "rvt-rs STEP writer".to_string(),
        };
        self.emit_line(format!(
            "FILE_NAME('{project}.ifc','{}',('rvt-rs'),('DrunkOnJava/rvt-rs'),'rvt-rs {version}','{origin}','');",
            iso_timestamp_from(self.timestamp),
            version = env!("CARGO_PKG_VERSION"),
        ));
        self.emit_line("FILE_SCHEMA(('IFC4'));");
        self.emit_line("ENDSEC;");
        self.emit_line(format!("/* {desc} */"));
    }

    fn emit_data(&mut self, model: &IfcModel) {
        self.emit_line("DATA;");
        let document = model.global_ids.document.as_deref().unwrap_or("");
        // The document's identity seeds only what has no owner entity: the
        // project, site, building and storey fallbacks, classifications,
        // materials, systems and types Revit gives no GlobalId. Its
        // `Unique Document GUID` changes on every save, so a GlobalId seeded
        // from it moved between two saves of one project (#1854). Anything
        // that belongs to an entity is seeded from that entity's written
        // GlobalId instead, with the same key: it holds wherever its owner's
        // does, and two documents share it only where they share the owner's.
        let gid = |key: &[&str]| stable_guid(document, key);

        // Required framework entities (buildingSMART minimum viable).
        let person = self.id();
        self.emit_entity(person, "IFCPERSON($,$,'rvt-rs',$,$,$,$,$)");
        let org = self.id();
        self.emit_entity(
            org,
            "IFCORGANIZATION($,'rvt-rs','Clean-room Apache-2 Revit reader',$,$)",
        );
        let person_and_org = self.id();
        self.emit_entity(
            person_and_org,
            format!("IFCPERSONANDORGANIZATION(#{person},#{org},$)"),
        );
        let application = self.id();
        self.emit_entity(
            application,
            format!(
                "IFCAPPLICATION(#{org},'{}','rvt-rs','rvt_rs')",
                env!("CARGO_PKG_VERSION")
            ),
        );
        let owner_hist = self.id();
        self.emit_entity(
            owner_hist,
            format!(
                "IFCOWNERHISTORY(#{person_and_org},#{application},$,.NOCHANGE.,$,$,$,{})",
                self.timestamp
            ),
        );

        // Unit assignment (IFC-40, #403).
        let unit_entity_ids = self.emit_unit_assignment(model);
        let unit_assignment = self.id();
        let unit_refs = unit_entity_ids
            .iter()
            .map(|id| format!("#{id}"))
            .collect::<Vec<_>>()
            .join(",");
        self.emit_entity(unit_assignment, format!("IFCUNITASSIGNMENT(({unit_refs}))"));

        // Representation context — needs IfcAxis2Placement3D +
        // IfcDirection + IfcCartesianPoint (origin, X, Z axes).
        let origin = self.id();
        self.emit_entity(origin, "IFCCARTESIANPOINT((0.,0.,0.))");
        let z_axis = self.emit_shared("IFCDIRECTION((0.,0.,1.))");
        let x_axis = self.emit_shared("IFCDIRECTION((1.,0.,0.))");
        let axis_placement = self.id();
        self.emit_entity(
            axis_placement,
            format!("IFCAXIS2PLACEMENT3D(#{origin},#{z_axis},#{x_axis})"),
        );
        // With the site (`--site`), true north is +y, written as Revit's export
        // writes it, and the site's placement below carries the turn; without
        // it the context stays as it was, byte for byte.
        let true_north = match model.site_reference {
            Some(_) => {
                let north = self.emit_shared("IFCDIRECTION((0.,1.))");
                format!("#{north}")
            }
            None => "$".to_string(),
        };
        let geom_ctx = self.id();
        self.emit_entity(
            geom_ctx,
            format!(
                "IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-5,#{axis_placement},{true_north})"
            ),
        );

        // Revit's `Axis` subcontext, which a wall's `Axis` curve is in; written
        // only where a wall has one.
        let wall_axes = super::wall_axes::local_points(model);
        let axis_ctx = (!wall_axes.is_empty()).then(|| self.id());
        if let Some(axis_ctx) = axis_ctx {
            self.emit_entity(
                axis_ctx,
                format!(
                    "IFCGEOMETRICREPRESENTATIONSUBCONTEXT('Axis','Model',*,*,*,*,#{geom_ctx},$,.GRAPH_VIEW.,$)"
                ),
            );
        }

        // Root project.
        let information = super::project_names::texts(model);
        let text = |text: &str| format!("'{}'", escape(text));
        let project_texts = match &information {
            Some(own) => format!(
                "{},$,$,{},{}",
                text(own.number),
                text(own.name),
                text(own.status)
            ),
            None => format!(
                "{},{},$,$,$",
                text(model.project_name.as_deref().unwrap_or("Untitled")),
                quoted_or_dollar(&escape(
                    model.description.as_deref().unwrap_or("Exported by rvt-rs")
                )),
            ),
        };
        let project_gid = model
            .global_ids
            .project
            .clone()
            .unwrap_or_else(|| gid(&["project"]));
        let project_id = self.id();
        self.emit_entity(
            project_id,
            format!(
                "IFCPROJECT('{project_gid}',#{owner_hist},{project_texts},(#{geom_ctx}),#{unit_assignment})"
            ),
        );

        // Spatial containment hierarchy — required by IFC4 for any
        // project with building content. We emit a minimal but valid
        // IfcSite → IfcBuilding → IfcBuildingStorey chain with
        // identity placements so downstream viewers (BlenderBIM,
        // IfcOpenShell-based tools, buildingSMART validator) render
        // the file directly without needing to synthesise a host
        // structure. Names default to "Default {Site,Building,Level
        // 1}"; once the walker surfaces site/level instances they'll
        // flow in here.
        //
        // Every IfcSpatialStructureElement needs its own
        // IfcLocalPlacement — we share the `axis_placement` across
        // the three (they're all identity), then chain the
        // placements via `PlacementRelTo` so the coordinate frames
        // compose correctly.
        // The site's own axis, turned as Revit's export turns it, when the
        // site is written: the identity `axis_placement` is shared with the
        // context and the building and storey placements, so it stays as it is.
        let site_axis = match model.site_reference {
            Some(site) => {
                let x = self.id();
                self.emit_entity(
                    x,
                    format!(
                        "IFCDIRECTION(({:.15},{:.15},0.))",
                        site.x_axis[0], site.x_axis[1]
                    ),
                );
                let axis = self.id();
                self.emit_entity(
                    axis,
                    format!("IFCAXIS2PLACEMENT3D(#{origin},#{z_axis},#{x})"),
                );
                axis
            }
            None => axis_placement,
        };
        let site_placement = self.id();
        self.emit_entity(site_placement, format!("IFCLOCALPLACEMENT($,#{site_axis})"));
        let site_gid = model
            .global_ids
            .site
            .clone()
            .unwrap_or_else(|| gid(&["site"]));
        let site_id = self.id();
        // RE-643: the ground, where the project has one from before toposolids, is the site's
        // body. The items are written with the elements' bodies, below.
        let ground: Vec<(usize, SolidShape)> = super::site_ground::surfaces(model)
            .iter()
            .filter_map(|&index| Some((index, super::site_ground::mesh(model, index)?)))
            .collect();
        let site_shape = (!ground.is_empty()).then(|| self.id());
        let site_shape_ref = site_shape.map_or_else(|| "$".to_string(), |id| format!("#{id}"));
        let site_name = super::site_ground::site_name(model);
        let site_name_quoted = text(site_name.unwrap_or("Default"));
        let (latitude, longitude) = model.site_reference.map_or_else(
            || ("$".to_string(), "$".to_string()),
            |site| {
                let angle = |a: [i64; 4]| format!("({},{},{},{})", a[0], a[1], a[2], a[3]);
                (angle(site.latitude), angle(site.longitude))
            },
        );
        self.emit_entity(
            site_id,
            format!(
                "IFCSITE('{}',#{owner_hist},{site_name_quoted},$,$,#{site_placement},{site_shape_ref},$,.ELEMENT.,{latitude},{longitude},$,$,$)",
                site_gid,
            ),
        );

        let building_placement = self.id();
        self.emit_entity(
            building_placement,
            format!("IFCLOCALPLACEMENT(#{site_placement},#{axis_placement})"),
        );
        let building_gid = model
            .global_ids
            .building
            .clone()
            .unwrap_or_else(|| gid(&["building"]));
        let building_id = self.id();
        let building_name = text(
            information
                .as_ref()
                .map_or("Default Building", |own| own.building),
        );
        self.emit_entity(
            building_id,
            format!(
                "IFCBUILDING('{}',#{owner_hist},{building_name},$,$,#{building_placement},$,{building_name},.ELEMENT.,$,$,$)",
                building_gid,
            ),
        );

        // Emit one IfcBuildingStorey per Revit Level. Every storey gets
        // its own IfcLocalPlacement; their IDs are later bundled into a
        // single IfcRelAggregates bound to the building. A model with no
        // decoded Levels has no storey: IFC4 does not require one, and an
        // invented `Level 1` at elevation 0 is not the model's (RE-124).
        // Elements without a storey are contained in the building.
        let mut storey_ids: Vec<usize> = Vec::new();
        let mut storey_placements: Vec<usize> = Vec::new();
        let storeys = model.building_storeys.clone();
        // Revit's own export writes no `ObjectType` from 2026 (#1472): of the five held-out
        // pairs saved by 2026 and 2027 (flowbim's house, and hemanth1986's house and office
        // of each release), 418 typed elements of nine classes had an `ObjectType` that
        // differed from Revit's, and on every one Revit writes none, where its export of the
        // same projects saved by 2025 writes `Family:Type` on every typed element.
        let object_type_left_out = model
            .global_ids
            .revit_version
            .is_some_and(|version| version >= crate::native_stairs::OBJECT_TYPE_LEFT_OUT_FROM);
        let mut storey_gids: Vec<String> = Vec::with_capacity(storeys.len());
        let mut storey_name_counts: HashMap<&str, usize> = HashMap::new();
        for (storey_index, storey) in storeys.iter().enumerate() {
            let occurrence = storey_name_counts.entry(storey.name.as_str()).or_default();
            // RE-48: the Level's own GlobalId where the file yields it.
            let storey_gid = model
                .global_ids
                .storeys
                .get(&storey_index)
                .cloned()
                .unwrap_or_else(|| gid(&["storey", &storey.name, &occurrence.to_string()]));
            *occurrence += 1;
            let placement_id = self.id();
            self.emit_entity(
                placement_id,
                format!("IFCLOCALPLACEMENT(#{building_placement},#{axis_placement})"),
            );
            let id = self.id();
            // Convert feet → metres at emit boundary; IFC4 elevation
            // attribute is in the project's length unit (metres here).
            let elevation_m = storey.elevation_feet * 0.3048;
            let name_escaped = escape(&storey.name);
            let object_type = model
                .storey_properties
                .get(&storey_index)
                .and_then(|properties| properties.object_type.as_deref())
                .filter(|_| !object_type_left_out)
                .unwrap_or_default();
            let object_type = quoted_or_dollar(&escape(object_type));
            self.emit_entity(
                id,
                format!(
                    // `Elevation` is an IfcLengthMeasure (REAL), so it
                    // needs a decimal point — `0` is an INTEGER literal
                    // and ISO-10303-21 does not admit it here (#214).
                    "IFCBUILDINGSTOREY('{storey_gid}',#{owner_hist},'{name_escaped}',$,{object_type},#{placement_id},$,'{name_escaped}',.ELEMENT.,{elevation_m:.6})",
                ),
            );
            storey_gids.push(storey_gid);
            storey_ids.push(id);
            storey_placements.push(placement_id);
        }

        // Aggregation relationships — IfcRelAggregates is how the
        // spatial hierarchy binds in IFC4. Each level of the chain
        // gets one relationship pointing from parent to child.
        let rel_proj_site = self.id();
        self.emit_entity(
            rel_proj_site,
            format!(
                "IFCRELAGGREGATES('{}',#{owner_hist},$,$,#{project_id},(#{site_id}))",
                stable_guid(&project_gid, &["aggregates", "project"]),
            ),
        );
        let rel_site_building = self.id();
        self.emit_entity(
            rel_site_building,
            format!(
                "IFCRELAGGREGATES('{}',#{owner_hist},$,$,#{site_id},(#{building_id}))",
                stable_guid(&site_gid, &["aggregates", "site"]),
            ),
        );
        // IfcRelAggregates needs at least one related object, so a
        // building with no storey has no aggregation below it.
        if !storey_ids.is_empty() {
            let rel_building_storey = self.id();
            let storey_refs = storey_ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            self.emit_entity(
                rel_building_storey,
                format!(
                    "IFCRELAGGREGATES('{}',#{owner_hist},$,$,#{building_id},({storey_refs}))",
                    stable_guid(&building_gid, &["aggregates", "building"]),
                ),
            );
        }

        // #35: the sets Revit's export gives every storey and the building.
        // A model with no decoded Level has neither.
        for (index, (storey_gid, &storey_id)) in storey_gids.iter().zip(&storey_ids).enumerate() {
            for set in &PropertySet::storey_sets_for(model.storey_properties.get(&index)) {
                let key = [storey_gid.as_str(), set.name.as_str()].join("\u{1f}");
                self.emit_property_set(
                    owner_hist,
                    storey_id,
                    set,
                    &stable_guid(storey_gid, &["property-set", &key]),
                    &stable_guid(storey_gid, &["defines-by-properties", &key]),
                );
            }
        }
        if !storeys.is_empty() {
            let mut set = PropertySet::building_set(storeys.len());
            if let Some(own) = &information {
                let reference = super::entities::Property {
                    name: "Reference".into(),
                    value: super::entities::PropertyValue::Identifier(own.reference.into()),
                };
                set.properties.insert(0, reference);
            }
            // RE-263: the storey count only where Revit's two rules for it
            // agree (the maintainer, 2026-10-29).
            if !every_storey_holds_an_element(model) {
                set.properties
                    .retain(|property| property.name != "NumberOfStoreys");
            }
            let key = ["building", set.name.as_str()].join("\u{1f}");
            self.emit_property_set(
                owner_hist,
                building_id,
                &set,
                &stable_guid(&building_gid, &["property-set", &key]),
                &stable_guid(&building_gid, &["defines-by-properties", &key]),
            );
        }

        let named_after = site_name.and_then(super::site_ground::what_it_is);
        if let Some(what) = named_after.or(information.as_ref().map(|own| own.reference)) {
            let set = PropertySet::site_set(what);
            let key = ["site", set.name.as_str()].join("\u{1f}");
            self.emit_property_set(
                owner_hist,
                site_id,
                &set,
                &stable_guid(&site_gid, &["property-set", &key]),
                &stable_guid(&site_gid, &["defines-by-properties", &key]),
            );
        }

        // Classifications — one IfcClassification per source
        // (OmniClass, Uniformat, …), with one IfcClassificationReference
        // per coded item. Each classification gets its own
        // IfcRelAssociatesClassification tying its references back to
        // the project, which is how IFC4 consumers (BlenderBIM,
        // IfcOpenShell's classification viewer) discover code refs.
        //
        // RvtDocExporter populates `model.classifications` from
        // PartAtom's `<category term="...">` blocks. Previously those
        // codes were collected but never emitted; this wires them
        // through the STEP writer so downstream consumers can see
        // them directly.
        let mut classification_counts: HashMap<(&str, &str), usize> = HashMap::new();
        for classification in &model.classifications {
            let source_name = match &classification.source {
                super::entities::ClassificationSource::OmniClass => "OmniClass",
                super::entities::ClassificationSource::Uniformat => "Uniformat",
                super::entities::ClassificationSource::Other(s) => s.as_str(),
            };
            let source_name_escaped = escape(source_name);
            let edition = classification
                .edition
                .as_deref()
                .map(escape)
                .map(|e| format!("'{e}'"))
                .unwrap_or_else(|| "$".into());

            let classification_id = self.id();
            self.emit_entity(
                classification_id,
                format!("IFCCLASSIFICATION($,{edition},$,'{source_name_escaped}',$,$,$)"),
            );

            // One IfcClassificationReference per item; collect their
            // ids so we can bundle them into the IfcRelAssociatesClassification.
            let mut ref_ids: Vec<usize> = Vec::with_capacity(classification.items.len());
            let mut ref_gids: Vec<String> = Vec::with_capacity(classification.items.len());
            for item in &classification.items {
                let code_escaped = escape(&item.code);
                let name_str = item
                    .name
                    .as_deref()
                    .map(escape)
                    .map(|n| format!("'{n}'"))
                    .unwrap_or_else(|| "$".into());
                let ref_id = self.id();
                self.emit_entity(
                    ref_id,
                    format!(
                        // (Location, Identification, Name,
                        //  ReferencedSource, Description, Sort) — six
                        // attributes in IFC4 (#214).
                        "IFCCLASSIFICATIONREFERENCE($,'{code_escaped}',{name_str},#{classification_id},$,$)"
                    ),
                );
                ref_ids.push(ref_id);
                let occurrence = classification_counts
                    .entry((source_name, item.code.as_str()))
                    .or_default();
                ref_gids.push(gid(&[
                    "classification",
                    source_name,
                    &item.code,
                    &occurrence.to_string(),
                ]));
                *occurrence += 1;
            }

            if !ref_ids.is_empty() {
                let refs_list = ref_ids
                    .iter()
                    .map(|id| format!("#{id}"))
                    .collect::<Vec<_>>()
                    .join(",");
                // IfcRelAssociatesClassification binds a set of objects
                // to one classification reference. IFC4's schema
                // requires the RelatingClassification to be a single
                // IfcClassificationReferenceSelect; we pick the last
                // reference as the relating one and treat the rest as
                // project associations. If the project only has one
                // reference this is exact; when there are multiple,
                // each gets its own association relationship.
                for (ref_id, ref_gid) in ref_ids.iter().zip(&ref_gids) {
                    let rel_id = self.id();
                    self.emit_entity(
                        rel_id,
                        format!(
                            "IFCRELASSOCIATESCLASSIFICATION('{ref_gid}',#{owner_hist},$,$,(#{project_id}),#{ref_id})",
                        ),
                    );
                }
                // Silence the warning about an unused local when the
                // outer `for` loop only iterates once.
                let _ = refs_list;
            }
        }

        // BuildingElement emission — one `IFC<TYPE>` instance per decoded
        // Revit element (Wall, Floor, Roof, Ceiling, Door, Window, Column,
        // Beam…). Each element gets its own `IFCLOCALPLACEMENT` relative
        // to whichever storey contains it (index from
        // `BuildingElement.storey_index`; with none it is placed and
        // contained in the building). At the end, elements are grouped by storey and one
        // `IFCRELCONTAINEDINSPATIALSTRUCTURE` is emitted per non-empty
        // storey — which is how IFC4 tools (BlenderBIM, IfcOpenShell)
        // show "Floor 2 contains Wall-7, Wall-8" in the project
        // browser.
        //
        // Geometry (`IfcShapeRepresentation`) is intentionally omitted
        // here — tasks IFC-15 through IFC-22 produce proper
        // representations once Phase-5 geometry lands. For now every
        // element carries its placement + name + GUID, which validates
        // against the IFC4 schema as a "geometry-free" element.
        // Emit IfcMaterials upfront so BuildingElements can reference
        // them. Each material gets:
        //   - IFCMATERIAL with just a name (IFC4 minimum)
        //   - If the material has a color: IFCCOLOURRGB +
        //     IFCSURFACESTYLERENDERING + IFCSURFACESTYLE + IFCSTYLEDITEM,
        //     in an IFCSTYLEDREPRESENTATION of an
        //     IFCMATERIALDEFINITIONREPRESENTATION that names the material,
        //     which is how IFC4 viewers find the colour
        // The color emission is gated because a color-less material
        // is valid IFC4 — we don't want to emit empty rendering
        // records when there's nothing to render.
        let mut material_ids: Vec<usize> = Vec::with_capacity(model.materials.len());
        let mut surface_styles: Vec<Option<usize>> = vec![None; model.materials.len()];
        for (index, mat) in model.materials.iter().enumerate() {
            let mat_id = self.id();
            let name_escaped = escape(&mat.name);
            self.emit_entity(mat_id, format!("IFCMATERIAL('{name_escaped}',$,$)"));
            if let Some(packed) = mat.color_packed {
                let r = (packed & 0xFF) as f64 / 255.0;
                let g = ((packed >> 8) & 0xFF) as f64 / 255.0;
                let b = ((packed >> 16) & 0xFF) as f64 / 255.0;
                let colour_id = self.id();
                self.emit_entity(colour_id, format!("IFCCOLOURRGB($,{r:.6},{g:.6},{b:.6})"));
                let rendering_id = self.id();
                // A colour can be read without its transparency (the two are
                // separate fields of a decoded material): the optional attribute
                // is then left unset rather than written as opaque (#1820).
                let transparency = mat
                    .transparency
                    .map_or_else(|| "$".to_string(), |t| format!("{:.6}", whole_percent(t)));
                self.emit_entity(
                    rendering_id,
                    format!(
                        "IFCSURFACESTYLERENDERING(#{colour_id},{transparency},$,$,$,$,$,$,.FLAT.)"
                    ),
                );
                let style_id = self.id();
                self.emit_entity(
                    style_id,
                    format!("IFCSURFACESTYLE('{name_escaped}',.BOTH.,(#{rendering_id}))"),
                );
                surface_styles[index] = Some(style_id);
                let presentation_id = self.id();
                self.emit_entity(
                    presentation_id,
                    format!("IFCPRESENTATIONSTYLEASSIGNMENT((#{style_id}))"),
                );
                let styled_item_id = self.id();
                self.emit_entity(
                    styled_item_id,
                    format!("IFCSTYLEDITEM($,(#{presentation_id}),'{name_escaped}')"),
                );
                // A styled item with no `Item` styles nothing until a material
                // definition representation hangs it on its material: IFC4's
                // way to give a material its surface style, which a viewer
                // then applies to every element associated with the material.
                // Without it the colour was written and reached no consumer.
                let styled_rep_id = self.id();
                self.emit_entity(
                    styled_rep_id,
                    format!(
                        "IFCSTYLEDREPRESENTATION(#{geom_ctx},'Style','Material',(#{styled_item_id}))"
                    ),
                );
                let material_rep_id = self.id();
                self.emit_entity(
                    material_rep_id,
                    format!(
                        "IFCMATERIALDEFINITIONREPRESENTATION($,$,(#{styled_rep_id}),#{mat_id})"
                    ),
                );
            }
            material_ids.push(mat_id);
        }

        // IFC-28: Emit IfcMaterialLayer + IfcMaterialLayerSet for
        // every compound assembly declared on the model. Layers
        // reference the `material_ids` vector above by index, so
        // layer_set emission MUST follow single-material emission.
        // Track layer-set ids for later IfcRelAssociatesMaterial
        // pairing.
        let mut layer_set_ids: Vec<usize> = Vec::with_capacity(model.material_layer_sets.len());
        for lset in &model.material_layer_sets {
            let mut layer_ids: Vec<usize> = Vec::with_capacity(lset.layers.len());
            for layer in &lset.layers {
                // A layer with no material writes `$` (IFC4 makes
                // IfcMaterialLayer.Material optional). An out-of-range
                // index gets the first material as a defensive fallback;
                // losing the layer would be worse.
                let material_slot = match layer.material_index {
                    None => "$".to_string(),
                    Some(index) => {
                        let mat_id = material_ids
                            .get(index)
                            .copied()
                            .or_else(|| material_ids.first().copied())
                            .unwrap_or(0);
                        if mat_id == 0 {
                            // No materials at all — skip this layer. IFC4
                            // allows IfcMaterialLayerSet with zero layers,
                            // so the set will still emit below, just empty.
                            continue;
                        }
                        format!("#{mat_id}")
                    }
                };
                let layer_id = self.id();
                // IfcMaterialLayer(Material, LayerThickness, IsVentilated=$,
                //                  Name, Description=$, Category=$, Priority=$),
                // IFC4's order: the name is the fourth attribute (#1947).
                // Thickness in metres (feet × 0.3048).
                let thickness_m = layer.thickness_feet * 0.3048;
                let name_slot = match &layer.name {
                    Some(n) => format!("'{}'", escape(n)),
                    None => "$".into(),
                };
                self.emit_entity(
                    layer_id,
                    format!(
                        "IFCMATERIALLAYER({material_slot},{thickness_m:.6},$,{name_slot},$,$,$)"
                    ),
                );
                layer_ids.push(layer_id);
            }
            let set_id = self.id();
            let set_name = escape(&lset.name);
            let desc_slot = match &lset.description {
                Some(d) => format!("'{}'", escape(d)),
                None => "$".into(),
            };
            let layer_refs = if layer_ids.is_empty() {
                "()".to_string()
            } else {
                format!(
                    "({})",
                    layer_ids
                        .iter()
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            };
            // IfcMaterialLayerSet(MaterialLayers, LayerSetName, Description)
            self.emit_entity(
                set_id,
                format!("IFCMATERIALLAYERSET({layer_refs},'{set_name}',{desc_slot})"),
            );
            layer_set_ids.push(set_id);
        }

        // IFC-30: Emit IfcMaterialProfileSet for structural framing
        // (columns / beams) with named cross-sections. Each profile
        // carries a material index + profile name; at IfcMaterialProfile
        // emission time the profile name is also echoed as the
        // associated IfcProfileDef name — downstream tools that care
        // about precise cross-section geometry still need the profile
        // def itself (tracked separately in IFC-24).
        let mut profile_set_ids: Vec<usize> = Vec::with_capacity(model.material_profile_sets.len());
        for pset in &model.material_profile_sets {
            let mut profile_ids: Vec<usize> = Vec::with_capacity(pset.profiles.len());
            for profile in &pset.profiles {
                let mat_id = material_ids
                    .get(profile.material_index)
                    .copied()
                    .or_else(|| material_ids.first().copied())
                    .unwrap_or(0);
                if mat_id == 0 {
                    continue;
                }
                // The profile itself where the model carries it (RE-105);
                // otherwise a 1 x 1 m IfcRectangleProfileDef stand-in, as
                // IfcMaterialProfile requires a profile def reference.
                let profile_def_id = match &profile.profile {
                    Some(def) => {
                        let origin = self.id();
                        self.emit_entity(origin, "IFCCARTESIANPOINT((0.,0.))");
                        let x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                        let placement = self.id();
                        self.emit_entity(
                            placement,
                            format!("IFCAXIS2PLACEMENT2D(#{origin},#{x_axis})"),
                        );
                        let wrap = Extrusion {
                            width_feet: 0.0,
                            depth_feet: 0.0,
                            height_feet: 0.0,
                            profile_override: Some(def.clone()),
                        };
                        self.emit_profile_def(&wrap, placement)
                    }
                    None => {
                        let profile_def_id = self.id();
                        let profile_def_name = escape(&profile.profile_name);
                        self.emit_entity(
                            profile_def_id,
                            format!("IFCRECTANGLEPROFILEDEF(.AREA.,'{profile_def_name}',$,1.,1.)"),
                        );
                        profile_def_id
                    }
                };
                let profile_id = self.id();
                let profile_name = escape(&profile.profile_name);
                let desc_slot = match &profile.description {
                    Some(d) => format!("'{}'", escape(d)),
                    None => "$".into(),
                };
                // IfcMaterialProfile(Name, Description, Material, Profile,
                //                    Priority=$, Category=$)
                self.emit_entity(
                    profile_id,
                    format!(
                        "IFCMATERIALPROFILE('{profile_name}',{desc_slot},#{mat_id},#{profile_def_id},$,$)"
                    ),
                );
                profile_ids.push(profile_id);
            }
            let set_id = self.id();
            let set_name = escape(&pset.name);
            let desc_slot = match &pset.description {
                Some(d) => format!("'{}'", escape(d)),
                None => "$".into(),
            };
            let profile_refs = if profile_ids.is_empty() {
                "()".to_string()
            } else {
                format!(
                    "({})",
                    profile_ids
                        .iter()
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(",")
                )
            };
            // IfcMaterialProfileSet(Name, Description, MaterialProfiles, CompositeProfile)
            self.emit_entity(
                set_id,
                format!("IFCMATERIALPROFILESET('{set_name}',{desc_slot},{profile_refs},$)"),
            );
            profile_set_ids.push(set_id);
        }

        // RE-82: family instances' material constituent sets, as Revit's
        // export writes them: unnamed, one constituent per material named
        // after it, in the category "Materials".
        let mut constituent_set_ids: Vec<Option<usize>> =
            Vec::with_capacity(model.material_constituent_sets.len());
        for cset in &model.material_constituent_sets {
            let mut constituent_ids = Vec::with_capacity(cset.material_indices.len());
            for (position, &material_index) in cset.material_indices.iter().enumerate() {
                let (Some(&mat_id), Some(material)) = (
                    material_ids.get(material_index),
                    model.materials.get(material_index),
                ) else {
                    continue;
                };
                let constituent_id = self.id();
                // IfcMaterialConstituent(Name, Description, Material,
                //   Fraction, Category)
                self.emit_entity(
                    constituent_id,
                    format!(
                        "IFCMATERIALCONSTITUENT('{}',$,#{mat_id},$,'Materials')",
                        escape(cset.names.get(position).unwrap_or(&material.name))
                    ),
                );
                constituent_ids.push(constituent_id);
            }
            if constituent_ids.is_empty() {
                constituent_set_ids.push(None);
                continue;
            }
            let set_id = self.id();
            // IfcMaterialConstituentSet(Name, Description, MaterialConstituents)
            self.emit_entity(
                set_id,
                format!(
                    "IFCMATERIALCONSTITUENTSET($,$,({}))",
                    constituent_ids
                        .iter()
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(",")
                ),
            );
            constituent_set_ids.push(Some(set_id));
        }
        let constituent_set_of: HashMap<usize, usize> = model
            .material_constituent_sets
            .iter()
            .enumerate()
            .flat_map(|(set, cset)| cset.elements.iter().map(move |&entity| (entity, set)))
            .collect();
        let mut element_constituent_pairs: Vec<(usize, usize)> = Vec::new();

        // IFC-21: emit IfcRepresentationMap entities up-front. Each
        // map carries its shape representation (emitted once) and an
        // IFCAXIS2PLACEMENT3D mapping origin; instances reference
        // the map via IFCMAPPEDITEM in their own
        // IfcShapeRepresentation body. The emitted-map ID is stored
        // by index so the per-element loop can look it up from
        // `representation_map_index`.
        let mut representation_map_ids: Vec<usize> =
            Vec::with_capacity(model.representation_maps.len());
        let body_styles = super::body_styles::of(model);
        let map_styles = super::body_styles::of_maps(model, &body_styles);
        for (map_index, rmap) in model.representation_maps.iter().enumerate() {
            // Mapping origin: per IFC4, usually identity (0,0,0)
            // with +X east / +Z up. Non-identity origins are rare —
            // they shift the shared shape relative to the mapped-item
            // transform.
            let [mx, my, mz] = rmap.origin_feet;
            let (mx, my, mz) = (mx * 0.3048, my * 0.3048, mz * 0.3048);
            let map_origin_pt = self.id();
            self.emit_entity(
                map_origin_pt,
                format!("IFCCARTESIANPOINT(({mx:.6},{my:.6},{mz:.6}))"),
            );
            // Reuse the project-level #z_axis / project-level #x_axis
            // directions — identity orientation is the common case.
            let map_placement = self.id();
            self.emit_entity(
                map_placement,
                format!("IFCAXIS2PLACEMENT3D(#{map_origin_pt},#{z_axis},#{x_axis})"),
            );
            // Emit the shared shape body. The emission helper returns the
            // solids' entity ids and the one RepresentationType IFC4 takes
            // for them (SweptSolid, AdvancedSweptSolid, SolidModel,
            // SurfaceOrSolidModel, CSG, Brep or Tessellation), which is the
            // map's own IfcShapeRepresentation's.
            //
            // Passing `map_placement` as the solid `Position` here is
            // not the #232 double-translation: a mapped item resolves
            // as `MappingTarget × MappingOrigin⁻¹ × geometry`, so a
            // Position equal to the MappingOrigin cancels against the
            // inverse rather than compounding. `origin_feet` is
            // `[0,0,0]` on every map rvt-rs builds today, which makes
            // the two placements the same identity frame anyway.
            let (solid_ids, rep_type) = self.emit_solid_items(&rmap.shape, map_placement, z_axis);
            let surface_style = map_styles
                .get(&map_index)
                .and_then(|&material| *surface_styles.get(material)?);
            for &id in &solid_ids {
                self.emit_styled_item(id, surface_style);
            }
            let items = solid_ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            let body_rep_id = self.id();
            self.emit_entity(
                body_rep_id,
                format!("IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','{rep_type}',({items}))"),
            );
            // IFCREPRESENTATIONMAP(MappingOrigin, MappedRepresentation).
            let rep_map_id = self.id();
            self.emit_entity(
                rep_map_id,
                format!("IFCREPRESENTATIONMAP(#{map_placement},#{body_rep_id})"),
            );
            representation_map_ids.push(rep_map_id);
        }

        let mut per_storey_elements: Vec<Vec<usize>> = vec![Vec::new(); storeys.len()];
        // #219: elements no storey join reached. They are contained in
        // the `IfcBuilding` rather than in whichever storey happens to
        // be first — "somewhere in this building" is the honest claim,
        // and putting them on a named storey would state a containment
        // nothing measured.
        let mut unplaced_elements: Vec<usize> = Vec::new();
        // RE-543: but Revit's exports put a reinforcing bar in the site there.
        let mut site_elements: Vec<usize> = Vec::new();
        // A space is a spatial element, not a contained one: it is an
        // aggregated part of its storey (or of the building when no storey
        // join reached it), never in `IfcRelContainedInSpatialStructure`
        // (buildingSMART validation rules SPS002 and SPS007).
        let mut per_storey_spaces: Vec<Vec<usize>> = vec![Vec::new(); storeys.len()];
        let mut unplaced_spaces: Vec<usize> = Vec::new();
        // B63: the elements a space contains, by the space's entity index;
        // they are left out of their storey's containment.
        let mut per_space_elements: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        // Track (element_id, material_index) pairs so we can emit
        // IfcRelAssociatesMaterial per material after the element
        // loop completes.
        let mut element_material_pairs: Vec<(usize, usize)> = Vec::new();
        // Track (element_id, &PropertySet) so property-set emission
        // runs after all element IDs are assigned.
        let mut element_property_sets: Vec<(usize, &PropertySet)> = Vec::new();
        // Map vec index in model.entities → emitted IFC element id.
        // None when that entity wasn't a BuildingElement. Consulted
        // when resolving `host_element_index` for openings + for
        // IfcRelVoidsElement / IfcRelFillsElement emission.
        let mut entity_index_to_el_id: Vec<Option<usize>> = vec![None; model.entities.len()];
        // Each building element's IfcLocalPlacement, for the openings placed
        // in their host's frame (RE-151).
        let mut entity_index_to_placement: Vec<Option<usize>> = vec![None; model.entities.len()];
        // Void/fill tracking: for each element with a host, note
        // (host_el_id, opening_el_id, element_el_id) so the rels can
        // be emitted after the element loop. Openings themselves are
        // also BuildingElements (IfcOpeningElement) but they're never
        // contained in a storey — IFC4 treats them as "virtual"
        // elements that only live through IfcRelVoidsElement.
        let mut void_fill_triples: Vec<(usize, usize, Option<usize>, String)> = Vec::new();
        // #1016 (RE-244): each wall's `Qto_WallBaseQuantities.Width`, the
        // `Depth` of the openings its doors and windows cut, as Revit's export
        // gives every one of them.
        let wall_widths: HashMap<usize, f64> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                super::entities::IfcEntity::ElementPropertySet { element, set }
                    if set.name == "Qto_WallBaseQuantities" =>
                {
                    set.properties
                        .iter()
                        .find_map(|property| match &property.value {
                            super::entities::PropertyValue::PositiveLengthFeet(width)
                                if property.name == "Width" =>
                            {
                                Some((*element, *width))
                            }
                            _ => None,
                        })
                }
                _ => None,
            })
            .collect();
        // #323: parts of an aggregate whose whole is a building element
        // reach the spatial structure through that whole, so they are left
        // out of the storey containment below.
        let is_building_element = |index: usize| {
            matches!(
                model.entities.get(index),
                Some(super::entities::IfcEntity::BuildingElement { .. })
            )
        };
        let aggregate_parts = aggregate_parts_of_elements(model);
        // Where each element goes in the spatial structure: the one decision
        // the server's answers read as well (`placements`).
        let element_placements = placements(model);
        // #400: each building element's GlobalId, see `element_global_ids`.
        // Everything the element owns (its opening, property sets, material
        // association) derives from this one.
        let element_gids = element_global_ids(model);
        // #823: the further pieces of an element of separate loops that are
        // written as items of its body: where the element and the piece are
        // both plain extrusions, or neither has geometry. Any other piece is
        // written as an element of its own.
        let (piece_bodies, _) = fold_body_pieces(model);
        // A mesh that several elements have is written once, as a map of its own.
        let repeated_meshes = super::repeated_meshes::find(&model.entities, &body_styles);
        let layer_styles = super::body_styles::layers(model);
        let mut mesh_maps: HashMap<usize, usize> = HashMap::new();
        let mut unmoved: Option<usize> = None;
        let mut el_id_to_gid: HashMap<usize, &str> = HashMap::new();
        if let Some(site_shape) = site_shape {
            let mut items = Vec::new();
            for (index, mesh) in &ground {
                let style = body_styles.get(index);
                let (faces, _) =
                    self.emit_body_items(mesh, axis_placement, z_axis, style, &surface_styles);
                items.extend(faces.iter().map(|id| format!("#{id}")));
            }
            let body = self.id();
            self.emit_entity(
                body,
                format!(
                    "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','SurfaceModel',({}))",
                    items.join(",")
                ),
            );
            self.emit_entity(
                site_shape,
                format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{body}))"),
            );
        }
        for (entity_idx, entity) in model.entities.iter().enumerate() {
            if element_placements[entity_idx].is_some_and(|placement| !placement.is_element()) {
                continue;
            }
            if let super::entities::IfcEntity::BuildingElement {
                ifc_type,
                name,
                type_guid,
                predefined_type,
                storey_index,
                material_index,
                property_set,
                location_feet,
                rotation_radians,
                extrusion,
                host_element_index,
                material_layer_set_index,
                material_profile_set_index,
                solid_shape,
                representation_map_index,
            } = entity
            {
                // An out-of-range index is a caller bug; treat it as
                // unbound rather than silently dropping the element or
                // pinning it to an unrelated storey.
                let idx = storey_index.filter(|index| *index < storeys.len());
                let placement_parent = match idx {
                    Some(index) => storey_placements[index],
                    None => building_placement,
                };
                // Decide whether to emit a per-element axis placement
                // (with real origin + rotation) or share the project-
                // level identity placement. Sharing keeps byte counts
                // down for elements where no location has been decoded;
                // unique placements matter once geometry attaches to
                // the element and tools read element.position.
                let element_axis = if let Some([x_ft, y_ft, z_ft]) = location_feet {
                    let x_m = x_ft * 0.3048;
                    let y_m = y_ft * 0.3048;
                    let z_m = z_ft * 0.3048;
                    let point_id = self.id();
                    self.emit_entity(
                        point_id,
                        format!("IFCCARTESIANPOINT(({x_m:.6},{y_m:.6},{z_m:.6}))"),
                    );
                    // Rotation is applied about Z only — all Revit
                    // element placements we've seen so far are upright
                    // with yaw-only rotation. Full 3D rotation needs
                    // the BasePoint / ProjectPosition transform chain
                    // (already decoded, not yet threaded here).
                    let x_axis_id = if let Some(angle) = rotation_radians {
                        let cx = angle.cos();
                        let cy = angle.sin();
                        let dir = self.id();
                        self.emit_entity(dir, format!("IFCDIRECTION(({cx:.6},{cy:.6},0.))"));
                        Some(dir)
                    } else {
                        None
                    };
                    let axis_id = self.id();
                    // If we have a yaw rotation, reference our own X-
                    // axis IfcDirection; otherwise reuse the shared
                    // +X axis_placement points at (via `x_axis`).
                    let axis_body = match x_axis_id {
                        Some(d) => format!("IFCAXIS2PLACEMENT3D(#{point_id},#{z_axis},#{d})"),
                        None => format!("IFCAXIS2PLACEMENT3D(#{point_id},#{z_axis},#{x_axis})"),
                    };
                    self.emit_entity(axis_id, axis_body);
                    axis_id
                } else {
                    axis_placement
                };
                let placement_id = self.id();
                self.emit_entity(
                    placement_id,
                    format!("IFCLOCALPLACEMENT(#{placement_parent},#{element_axis})"),
                );
                // The element translation is carried exactly once, by
                // the `IfcLocalPlacement` above. Every swept solid this
                // element emits is authored in the element-local frame
                // (profiles are centred on their own origin), so its
                // `Position` is the project-level identity placement —
                // reusing `element_axis` there made a conforming
                // consumer composing `ObjectPlacement × Position` apply
                // the translation twice (#232). Revit's own exporter
                // splits it the same way: on
                // `2024_Core_Interior_slim.ifc` the `IfcWall`
                // `SweptSolid` bodies sit at `Position = (0,0,0)` with
                // the wall's `IfcLocalPlacement` carrying the location,
                // and the `IfcSlab` / `IfcSpace` bodies do the mirror
                // image — an identity placement with the frame in
                // `Position`. Never both.
                let solid_position = axis_placement;

                // Emit the extrusion chain when geometry is present.
                // Chain: IfcProfileDef subclass → IfcExtrudedAreaSolid
                // → IfcShapeRepresentation → IfcProductDefinitionShape.
                // Profile placement uses a single fresh 2D axis per
                // element (profile-local XY frame centred on origin).
                // Precedence (highest wins):
                //   1. representation_map_index (IFC-21 mapped item)
                //   2. solid_shape              (IFC-18/19/20 solid)
                //   3. extrusion                (IFC-16 extruded area)
                //   4. none                     (Representation = $)
                // #2424: follow the Body with the element's `FootPrint`
                // representation where its saved graphics gave site model
                // lines. The representation is separate from the body and
                // shares the element's `IfcProductDefinitionShape`.
                let footprint = model
                    .site_footprints
                    .get(&entity_idx)
                    .and_then(|footprints| self.emit_site_footprint(geom_ctx, footprints));
                // A wall also gets its `Axis`: consumers that lay walls
                // out from their location lines (joins, outlines, room
                // bounds) read it rather than guess it from the body.
                let axis = wall_axes
                    .get(&entity_idx)
                    .zip(axis_ctx)
                    .map(|(points, axis_ctx)| self.emit_wall_axis(points, axis_ctx));
                let more_reps: String = [footprint, axis]
                    .into_iter()
                    .flatten()
                    .map(|id| format!(",#{id}"))
                    .collect();
                let shape_ref = if let Some(rm_idx) = representation_map_index {
                    representation_map_ids.get(*rm_idx).map(|rep_map_id| {
                        // Mapped item: the instance's own
                        // transformation operator (identity for now —
                        // the element's own IfcLocalPlacement carries
                        // the instance position, and the mapped item
                        // rides on top of that).
                        let tx_op_origin = self.id();
                        self.emit_entity(
                            tx_op_origin,
                            "IFCCARTESIANPOINT((0.,0.,0.))",
                        );
                        // IFC4 uses IfcCartesianTransformationOperator3D
                        // for the mapped-target transform. Identity =
                        // ($,$,ORIGIN,$,$) per spec (Axis1/Axis2 left
                        // null, scale defaults to 1.0, Axis3 null).
                        let tx_op = self.id();
                        self.emit_entity(
                            tx_op,
                            format!(
                                "IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#{tx_op_origin},$,$)"
                            ),
                        );
                        let mapped_item = self.id();
                        self.emit_entity(
                            mapped_item,
                            format!("IFCMAPPEDITEM(#{rep_map_id},#{tx_op})"),
                        );
                        // The instance's IfcShapeRepresentation wraps
                        // the mapped item with representation-type
                        // 'MappedRepresentation' (IFC4 convention for
                        // type-instance shared geometry).
                        let rep_id = self.id();
                        self.emit_entity(
                            rep_id,
                            format!(
                                "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','MappedRepresentation',(#{mapped_item}))"
                            ),
                        );
                        let prod_shape_id = self.id();
                        self.emit_entity(
                            prod_shape_id,
                            format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}{more_reps}))"),
                        );
                        prod_shape_id
                    })
                } else if let Some((layers, solids)) =
                    layer_styles.get(&entity_idx).and_then(|layers| {
                        let mut solids = layers.solids(extrusion.as_ref(), solid_shape.as_ref())?;
                        for piece in piece_bodies.get(&entity_idx).into_iter().flatten() {
                            solids.extend(layers.solids(Some(piece), None)?);
                        }
                        Some((layers, solids))
                    })
                {
                    let rep_id = self.emit_layered_body(
                        layers,
                        &solids,
                        solid_position,
                        z_axis,
                        geom_ctx,
                        &surface_styles,
                    );
                    let prod_shape_id = self.id();
                    self.emit_entity(
                        prod_shape_id,
                        format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}{more_reps}))"),
                    );
                    Some(prod_shape_id)
                } else if let Some(shape) = solid_shape {
                    let style = body_styles.get(&entity_idx);
                    let rep_id = match repeated_meshes.get(&entity_idx) {
                        None => self.emit_solid_body(
                            shape,
                            solid_position,
                            z_axis,
                            geom_ctx,
                            style,
                            &surface_styles,
                        ),
                        Some(first) => {
                            let map = match mesh_maps.get(first) {
                                Some(map) => *map,
                                None => {
                                    let body = self.emit_solid_body(
                                        shape,
                                        solid_position,
                                        z_axis,
                                        geom_ctx,
                                        style,
                                        &surface_styles,
                                    );
                                    let map = self.id();
                                    self.emit_entity(
                                        map,
                                        format!("IFCREPRESENTATIONMAP(#{axis_placement},#{body})"),
                                    );
                                    mesh_maps.insert(*first, map);
                                    map
                                }
                            };
                            self.emit_mapped_body(map, &mut unmoved, geom_ctx)
                        }
                    };
                    let prod_shape_id = self.id();
                    self.emit_entity(
                        prod_shape_id,
                        format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}{more_reps}))"),
                    );
                    Some(prod_shape_id)
                } else if let Some(ex) = extrusion {
                    let depth = ex.height_feet * 0.3048;
                    // IfcProfileDef has a 2D placement; we emit a
                    // fresh 2D origin + direction + 2D axis per
                    // extrusion. Sharing a single 2D placement across
                    // all extrusions would be possible but muddies
                    // byte-by-byte diff tooling, so pay the ~3-entity
                    // cost for clarity.
                    // RE-84: an opening standing for a door or window takes
                    // the same cut to its host's depth as a filled one (#227).
                    let own_cut = (ifc_type == "IFCOPENINGELEMENT")
                        .then(|| model.opening_cuts.get(&entity_idx))
                        .flatten();
                    let [cx, cy] = own_cut.map_or([0.0, 0.0], |c| c.centre_feet);
                    let profile_origin = self.id();
                    self.emit_entity(
                        profile_origin,
                        format!("IFCCARTESIANPOINT(({:.6},{:.6}))", cx * 0.3048, cy * 0.3048),
                    );
                    let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                    let profile_placement = self.id();
                    self.emit_entity(
                        profile_placement,
                        format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
                    );
                    let profile_id = match own_cut {
                        Some(cut) => {
                            let profile_id = self.id();
                            self.emit_entity(
                                profile_id,
                                format!(
                                    "IFCRECTANGLEPROFILEDEF(.AREA.,$,#{profile_placement},{:.6},{:.6})",
                                    cut.x_dim_feet * 0.3048,
                                    cut.y_dim_feet * 0.3048,
                                ),
                            );
                            profile_id
                        }
                        None => self.emit_profile_def(ex, profile_placement),
                    };
                    // Solid-local placement: the identity axis, so the
                    // extrusion sits at the element origin and the
                    // element's own IfcLocalPlacement moves it into
                    // the world exactly once (#232).
                    let (position, depth) =
                        self.opening_solid_position(solid_position, own_cut, depth);
                    let solid_id = self.id();
                    self.emit_entity(
                        solid_id,
                        format!(
                            "IFCEXTRUDEDAREASOLID(#{profile_id},#{position},#{z_axis},{depth:.6})"
                        ),
                    );
                    // #823: each further piece written in this element's
                    // body, a solid of its own in the same frame.
                    let surface_style = body_styles
                        .get(&entity_idx)
                        .and_then(BodyStyle::whole)
                        .and_then(|material| *surface_styles.get(material)?);
                    self.emit_styled_item(solid_id, surface_style);
                    let mut items = vec![format!("#{solid_id}")];
                    for piece in piece_bodies.get(&entity_idx).into_iter().flatten() {
                        let origin = self.id();
                        self.emit_entity(origin, "IFCCARTESIANPOINT((0.000000,0.000000))");
                        let x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                        let placement = self.id();
                        self.emit_entity(
                            placement,
                            format!("IFCAXIS2PLACEMENT2D(#{origin},#{x_axis})"),
                        );
                        let piece_profile = self.emit_profile_def(piece, placement);
                        let piece_solid = self.id();
                        self.emit_entity(
                            piece_solid,
                            format!(
                                "IFCEXTRUDEDAREASOLID(#{piece_profile},#{solid_position},#{z_axis},{:.6})",
                                piece.height_feet * 0.3048
                            ),
                        );
                        self.emit_styled_item(piece_solid, surface_style);
                        items.push(format!("#{piece_solid}"));
                    }
                    // The representation groups the solid inside the
                    // project's 3D geometric context (#geom_ctx) with
                    // the IFC4-standard identifier + type for a
                    // swept-solid body.
                    let rep_id = self.id();
                    self.emit_entity(
                        rep_id,
                        format!(
                            "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','SweptSolid',({}))",
                            items.join(",")
                        ),
                    );
                    let prod_shape_id = self.id();
                    self.emit_entity(
                        prod_shape_id,
                        format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}{more_reps}))"),
                    );
                    Some(prod_shape_id)
                } else {
                    None
                };

                let el_id = self.id();
                // The Name and LongName of an element, a space's number and
                // room name (`written_names`).
                let names =
                    written_names(ifc_type, name, type_guid.as_deref(), property_set.as_ref());
                let name_quoted = quoted_or_dollar(&escape(&names.name));
                let long_name_quoted = names
                    .long_name
                    .as_deref()
                    .map_or_else(|| "$".into(), |text| quoted_or_dollar(&escape(text)));
                // `ObjectType` is `Family:Type` when RE-38 named the
                // element's family and type, as in Revit's own export.
                let property_text = |key: &str| {
                    property_set.as_ref().and_then(|set| {
                        set.properties.iter().find_map(|p| match &p.value {
                            super::entities::PropertyValue::Text(text) if p.name == key => {
                                Some(text.clone())
                            }
                            _ => None,
                        })
                    })
                };
                let object_type_quoted = match (
                    property_text(super::export_content::FAMILY_NAME_PROPERTY),
                    property_text(super::export_content::TYPE_NAME_PROPERTY),
                ) {
                    (Some(family), Some(type_name)) if !object_type_left_out => {
                        quoted_or_dollar(&escape(&format!("{family}:{type_name}")))
                    }
                    _ => "$".into(),
                };
                let tag_quoted = type_guid
                    .as_deref()
                    .map(escape)
                    .map(|t| format!("'{t}'"))
                    .unwrap_or_else(|| "$".into());
                let rep_slot = match shape_ref {
                    Some(id) => format!("#{id}"),
                    None => "$".into(),
                };
                // Every IFC4 instance carries every attribute its
                // entity type declares — an unknown optional is `$`,
                // never an omitted slot (#214). The shared head is
                // IfcProduct's:
                //   (GlobalId, OwnerHist, Name, Desc, ObjectType,
                //    ObjectPlacement, Representation)
                // and `element_attribute_tail` supplies the rest for
                // the type, so a reader can index PredefinedType
                // instead of hitting "index out of range".
                let ifc_upper = ifc_type.to_ascii_uppercase();
                // IFC4's CorrectPredefinedType: a `USERDEFINED` occurrence
                // states its user-defined type in `ObjectType`. With none
                // read the element cannot say which, and the writer invents
                // no value, so its `PredefinedType` is left unset (#1430).
                //
                // From 2027 the occurrence of the classes
                // `category_map::predefined_type_left_out` names states none at
                // all, as Revit's own export does (#1692, #1716), where its type
                // objects still state theirs: `type_objects` takes the enumerator
                // from the element as before, so the types, their GlobalIds and
                // the property sets that depend on it do not change, but for a
                // flight type left `NOTDEFINED` whose flights are all sketched runs,
                // which is `USERDEFINED` (#2110).
                let predefined_left_out = super::category_map::predefined_type_left_out(
                    &ifc_upper,
                    model.global_ids.revit_version,
                );
                let predefined = predefined_type.as_deref().filter(|token| {
                    !predefined_left_out
                        && !(token.eq_ignore_ascii_case("USERDEFINED") && object_type_quoted == "$")
                });
                // RE-93, RE-94: a window's or door's OverallHeight and
                // OverallWidth are its opening's, which Revit's export writes
                // there; `IfcModel::filler_sizes` has what they are worked out
                // to.
                let filler_size = model.filler_sizes.get(&entity_idx);
                let overall = filler_size.map(|size| (size.height_feet, size.width_feet));
                let tail = element_attribute_tail(
                    &ifc_upper,
                    &tag_quoted,
                    predefined,
                    &long_name_quoted,
                    overall,
                    model.stair_flight_measures.get(&entity_idx).copied(),
                );
                let global_id: &str = element_gids[entity_idx]
                    .as_deref()
                    .expect("every building element has a GlobalId");
                el_id_to_gid.insert(el_id, global_id);
                let line = format!(
                    "{ifc_upper}('{global_id}',#{owner_hist},{name_quoted},$,{object_type_quoted},#{placement_id},{rep_slot},{tail})",
                );
                self.emit_entity(el_id, line);
                // RE-84: an opening standing for a door or window that draws
                // no geometry voids its host and fills nothing. Like every
                // opening it lives through that relation, not in a storey.
                let is_space = ifc_upper == "IFCSPACE";
                let hosted_opening = matches!(
                    element_placements[entity_idx],
                    Some(Placement::Opening { .. })
                );
                match element_placements[entity_idx] {
                    Some(Placement::Opening { host }) => {
                        void_fill_triples.push((host, el_id, None, global_id.to_string()));
                    }
                    Some(Placement::InSpace(space)) => {
                        per_space_elements.entry(space).or_default().push(el_id);
                    }
                    Some(Placement::OnStorey(index)) if is_space => {
                        per_storey_spaces[index].push(el_id);
                    }
                    Some(Placement::OnStorey(index)) => per_storey_elements[index].push(el_id),
                    Some(Placement::InBuilding) if is_space => unplaced_spaces.push(el_id),
                    Some(Placement::InBuilding) if ifc_upper == "IFCREINFORCINGBAR" => {
                        site_elements.push(el_id);
                    }
                    Some(Placement::InBuilding) => unplaced_elements.push(el_id),
                    // A part reaches the structure through its whole.
                    Some(Placement::PartOf(_) | Placement::Folded | Placement::InSite) | None => {}
                }
                entity_index_to_el_id[entity_idx] = Some(el_id);
                entity_index_to_placement[entity_idx] = Some(placement_id);
                // IFC-30 / IFC-28: precedence order for material
                // association is profile_set > layer_set > single
                // material. Try each in order; `profile_or_layer_applied`
                // carries the "already emitted" flag through so the
                // single-material path below doesn't double-associate.
                //
                // An IfcSpace is none of the entities IFC4's
                // IfcRelAssociatesMaterial.AllowedElements takes (elements,
                // element types, door and window styles, structural members
                // and ports), so a space is associated with no material
                // (#1430), though Revit's own export associates one, which
                // `write_step_with_space_materials` also does.
                let holds_material = associates_material(ifc_type) || self.space_materials;
                let material_index = material_index.as_ref().filter(|_| holds_material);
                let material_profile_set_index = material_profile_set_index
                    .as_ref()
                    .filter(|_| holds_material);
                let material_layer_set_index =
                    material_layer_set_index.as_ref().filter(|_| holds_material);
                let profile_set_applied = if let Some(ps_idx) = material_profile_set_index {
                    if let Some(&ps_id) = profile_set_ids.get(*ps_idx) {
                        let usage_id = self.id();
                        // IfcMaterialProfileSetUsage(ForProfileSet,
                        //   CardinalPoint=5, ReferenceExtent=$). In IFC4's
                        // IfcCardinalPointReference, 5 is the mid-depth
                        // centre: the profile is centred on the member's
                        // axis, as every profile the exporter writes is.
                        self.emit_entity(
                            usage_id,
                            format!("IFCMATERIALPROFILESETUSAGE(#{ps_id},5,$)"),
                        );
                        let rel_id = self.id();
                        self.emit_entity(
                            rel_id,
                            format!(
                                "IFCRELASSOCIATESMATERIAL('{}',#{owner_hist},$,$,(#{el_id}),#{usage_id})",
                                stable_guid(global_id, &["material-association", global_id]),
                            ),
                        );
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                // IFC-28: material_layer_set_index falls through when
                // profile-set didn't apply. Emits IfcMaterialLayerSetUsage
                // + IfcRelAssociatesMaterial.
                let layer_set_applied = !profile_set_applied
                    && if let Some(ls_idx) = material_layer_set_index {
                        if let Some(&ls_id) = layer_set_ids.get(*ls_idx) {
                            let usage_id = self.id();
                            // IfcMaterialLayerSetUsage(ForLayerSet, LayerSetDirection,
                            //   DirectionSense, OffsetFromReferenceLine, ReferenceExtent).
                            // The element's own usage when the model states
                            // one (RE-58); otherwise .AXIS2. (the extrusion's
                            // Y axis, a wall's thickness), .POSITIVE. from 0,
                            // the IFC4 defaults most exporters emit.
                            // ReferenceExtent stays `$` — undecoded, but its
                            // slot is still written (#214).
                            let usage = model.material_layer_usages.get(&entity_idx);
                            let direction = match usage.map(|u| u.direction) {
                                Some(super::entities::LayerSetDirection::Axis1) => ".AXIS1.",
                                Some(super::entities::LayerSetDirection::Axis3) => ".AXIS3.",
                                _ => ".AXIS2.",
                            };
                            let sense = if usage.is_none_or(|u| u.positive) {
                                ".POSITIVE."
                            } else {
                                ".NEGATIVE."
                            };
                            let offset = usage.map_or_else(
                                || "0.".to_string(),
                                |u| format!("{:.6}", u.offset_feet * 0.3048),
                            );
                            self.emit_entity(
                                usage_id,
                                format!(
                                    "IFCMATERIALLAYERSETUSAGE(#{ls_id},{direction},{sense},{offset},$)"
                                ),
                            );
                            let rel_id = self.id();
                            self.emit_entity(
                            rel_id,
                            format!(
                                "IFCRELASSOCIATESMATERIAL('{}',#{owner_hist},$,$,(#{el_id}),#{usage_id})",
                                stable_guid(global_id, &["material-association", global_id]),
                            ),
                        );
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                if !profile_set_applied && !layer_set_applied {
                    if let Some(m_idx) = material_index {
                        let only_colours = super::site_ground::is_surface(property_set.as_ref());
                        if *m_idx < material_ids.len() && !only_colours {
                            element_material_pairs.push((el_id, *m_idx));
                        }
                    } else if let Some(&set) = constituent_set_of
                        .get(&entity_idx)
                        .filter(|_| holds_material)
                    {
                        element_constituent_pairs.push((el_id, set));
                    }
                }
                if let Some(pset) = property_set {
                    if !pset.properties.is_empty() {
                        element_property_sets.push((el_id, pset));
                    }
                }
                // Void / fill chain: when the element has both an
                // extrusion (describes its volume) and a host_element_
                // index (points at its parent wall/floor), emit an
                // IfcOpeningElement matching the shape + the two
                // binding relationships.
                if let (false, Some(h_idx), Some(ex)) =
                    (hosted_opening, host_element_index, extrusion)
                {
                    {
                        // Emit a second extrusion chain — same shape
                        // as the element, placed on the element's
                        // placement so the void sits where the door
                        // sits. We reuse the element's placement for
                        // simplicity; IFC4 validators accept this. The
                        // solid's own `Position` stays identity for the
                        // same reason it does on the filling element
                        // (#232) — the opening's IfcLocalPlacement
                        // below already carries `element_axis`.
                        // #227: cut to the host wall's thickness where it is
                        // known, else the element's own body.
                        let cut = model.opening_cuts.get(&entity_idx);
                        let x_dim = cut.map_or(ex.width_feet, |c| c.x_dim_feet) * 0.3048;
                        let y_dim = cut.map_or(ex.depth_feet, |c| c.y_dim_feet) * 0.3048;
                        let [cx, cy] = cut.map_or([0.0, 0.0], |c| c.centre_feet);
                        let depth_m = ex.height_feet * 0.3048;
                        let solid = model.opening_solids.get(&entity_idx);
                        let o_rep = if let Some(SolidShape::TriangulatedFaceSet {
                            vertices_feet,
                            triangles,
                        }) = solid
                        {
                            // RE-558: the solid the family cuts.
                            let set = self.emit_face_set(vertices_feet, triangles, ".T.");
                            let o_rep = self.id();
                            self.emit_entity(
                                o_rep,
                                format!(
                                    "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','Tessellation',(#{set}))"
                                ),
                            );
                            o_rep
                        } else {
                            let o_profile_origin = self.id();
                            self.emit_entity(
                                o_profile_origin,
                                format!(
                                    "IFCCARTESIANPOINT(({:.6},{:.6}))",
                                    cx * 0.3048,
                                    cy * 0.3048
                                ),
                            );
                            let o_profile_x = self.emit_shared("IFCDIRECTION((1.,0.))");
                            let o_profile_place = self.id();
                            self.emit_entity(
                                o_profile_place,
                                format!("IFCAXIS2PLACEMENT2D(#{o_profile_origin},#{o_profile_x})"),
                            );
                            let o_profile = self.id();
                            self.emit_entity(
                                o_profile,
                                format!(
                                    "IFCRECTANGLEPROFILEDEF(.AREA.,$,#{o_profile_place},{x_dim:.6},{y_dim:.6})"
                                ),
                            );
                            let (position, depth_m) =
                                self.opening_solid_position(solid_position, cut, depth_m);
                            let o_solid = self.id();
                            self.emit_entity(
                                o_solid,
                                format!(
                                    "IFCEXTRUDEDAREASOLID(#{o_profile},#{position},#{z_axis},{depth_m:.6})"
                                ),
                            );
                            let o_rep = self.id();
                            self.emit_entity(
                                o_rep,
                                format!(
                                    "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','SweptSolid',(#{o_solid}))"
                                ),
                            );
                            o_rep
                        };
                        let o_prod_shape = self.id();
                        self.emit_entity(
                            o_prod_shape,
                            format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{o_rep}))"),
                        );
                        // IfcOpeningElement uses its own placement
                        // (relative to the host wall's) — we reuse the
                        // door/window placement.
                        let o_placement = self.id();
                        self.emit_entity(
                            o_placement,
                            format!("IFCLOCALPLACEMENT(#{placement_parent},#{element_axis})"),
                        );
                        let opening_id = self.id();
                        // #400: an opening exists only because the element
                        // filling it does, so its identity is that element's.
                        let opening_gid = stable_guid(global_id, &["opening", global_id]);
                        // IfcOpeningElement: (GlobalId, OwnerHist, Name,
                        //   Desc, ObjectType, Placement, Rep, Tag,
                        //   PredefinedType). IFC4 adds PredefinedType.
                        //
                        // `Tag` repeats the filling element's own tag.
                        // That is what Revit's exporter does — on
                        // `2024_Core_Interior_slim.ifc` all 138
                        // door/window openings carry the Tag of the
                        // element that fills them — and it invents
                        // nothing: the opening exists only because
                        // that element does.
                        self.emit_entity(
                            opening_id,
                            format!(
                                "IFCOPENINGELEMENT('{opening_gid}',#{owner_hist},'Opening for {name_esc}',$,$,#{o_placement},#{o_prod_shape},{tag_quoted},.OPENING.)",
                                name_esc = escape(name),
                            ),
                        );
                        // RE-244: only where its symbol cuts an outline
                        // (RE-215), which Revit's export draws the opening
                        // as an extrusion of; with no cut loop it writes no
                        // quantities on the opening.
                        let extruded = filler_size.is_some_and(|size| size.cut_loop);
                        if let (true, Some(&width)) = (extruded, wall_widths.get(h_idx)) {
                            let quantities = PropertySet {
                                name: "Qto_OpeningElementBaseQuantities".into(),
                                properties: vec![super::entities::Property {
                                    name: "Depth".into(),
                                    value: super::entities::PropertyValue::PositiveLengthFeet(
                                        width,
                                    ),
                                }],
                            };
                            let set_key = [opening_gid.as_str(), quantities.name.as_str(), "0"]
                                .join("\u{1f}");
                            self.emit_property_set(
                                owner_hist,
                                opening_id,
                                &quantities,
                                &stable_guid(&opening_gid, &["property-set", &set_key]),
                                &stable_guid(&opening_gid, &["defines-by-properties", &set_key]),
                            );
                        }
                        void_fill_triples.push((*h_idx, opening_id, Some(el_id), opening_gid));
                    }
                }
            }
        }

        // RE-237: each element's type name, for the openings of its own
        // geometry below.
        let host_references = super::host_references(model);

        // #1016: whether rvt-rs writes the base quantities at all, which
        // `--no-base-quantities` stops by emptying every `Qto_` set, as
        // Revit's export made with "Export base quantities" off holds no
        // opening quantity either (RE-242).
        let base_quantities_written = model.entities.iter().any(|entity| match entity {
            super::entities::IfcEntity::ElementPropertySet { set, .. } => {
                set.name.starts_with("Qto_") && !set.properties.is_empty()
            }
            _ => false,
        });
        // The walls whose openings get quantities: those with a width of their own, and those that
        // are written as another class, such as a lining, which has no wall's set (RE-608).
        let lining = |host: &usize| match model.entities.get(*host) {
            Some(super::entities::IfcEntity::BuildingElement {
                ifc_type,
                property_set,
                ..
            }) => {
                ifc_type != "IFCWALL"
                    && super::entities::drawn_as_wall(ifc_type, property_set.as_ref())
            }
            _ => false,
        };
        let measured_wall = |host: &usize| {
            wall_widths.contains_key(host) || (base_quantities_written && lining(host))
        };

        // RE-151 (#227): an opening nothing fills, a hole in a floor's sketch.
        // As in Revit's export it is placed in its host's frame, its outline
        // extruded up through the host, and it voids the host without being
        // contained in a storey. #824: so is the opening a face-hosted door
        // or window cuts in its host, numbered among the host's openings.
        // RE-237: either is the host's own geometry, so, as Revit's export
        // writes it, its Pset_OpeningElementCommon.Reference is the host's, and
        // RE-382: so is its Pset_EnvironmentalImpactIndicators.Reference, as on
        // every other opening Revit's export holds.
        // The instance each opening that nothing fills is written as, by its index in
        // `model.entities`, for the group its host is in (RE-599).
        let mut unfilled_openings: HashMap<usize, usize> = HashMap::new();
        for (index, entity) in model.entities.iter().enumerate() {
            let (host, tag, name, outline_feet, depth_feet, number) = match entity {
                super::entities::IfcEntity::VoidOpening {
                    host,
                    tag,
                    name,
                    outline_feet,
                    depth_feet,
                } => (host, tag, name, outline_feet, depth_feet, None),
                super::entities::IfcEntity::HostedCutOpening {
                    host,
                    number,
                    tag,
                    name,
                    outline_feet,
                    depth_feet,
                } => (host, tag, name, outline_feet, depth_feet, Some(*number)),
                _ => continue,
            };
            let (Some(Some(host_el_id)), Some(Some(host_placement))) = (
                entity_index_to_el_id.get(*host),
                entity_index_to_placement.get(*host),
            ) else {
                continue;
            };
            let profile_origin = self.id();
            self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
            let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
            let profile_placement = self.id();
            self.emit_entity(
                profile_placement,
                format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
            );
            let body = Extrusion {
                width_feet: 0.0,
                depth_feet: 0.0,
                height_feet: *depth_feet,
                profile_override: Some(super::entities::ProfileDef::ArbitraryClosed {
                    points: outline_feet.clone(),
                }),
            };
            let profile_id = self.emit_profile_def(&body, profile_placement);
            let solid_id = self.id();
            self.emit_entity(
                solid_id,
                format!(
                    "IFCEXTRUDEDAREASOLID(#{profile_id},#{axis_placement},#{z_axis},{:.6})",
                    depth_feet * 0.3048
                ),
            );
            let rep_id = self.id();
            self.emit_entity(
                rep_id,
                format!("IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','SweptSolid',(#{solid_id}))"),
            );
            let prod_shape_id = self.id();
            self.emit_entity(
                prod_shape_id,
                format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}))"),
            );
            // Its own identity axis, so the solid's Position is never also the
            // placement's (#232).
            let opening_axis = self.id();
            self.emit_entity(opening_axis, format!("IFCAXIS2PLACEMENT3D(#{origin},$,$)"));
            let placement_id = self.id();
            self.emit_entity(
                placement_id,
                format!("IFCLOCALPLACEMENT(#{host_placement},#{opening_axis})"),
            );
            let host_gid = el_id_to_gid.get(host_el_id).copied().unwrap_or_default();
            // #824: Revit's own GlobalId, revit-ifc `OpeningUtil`'s hash of
            // `IfcOpeningElement:<number>:<host GlobalId>` (CLEANROOM.md
            // source 5): all four of the BIM4LCA office roof's (RE-225).
            let opening_gid = match number {
                Some(number) => crate::revit_global_ids::hashed_global_id(&format!(
                    "IfcOpeningElement:{number}:{host_gid}"
                )),
                None => stable_guid(host_gid, &["void-opening", host_gid, tag]),
            };
            let opening_id = self.id();
            self.emit_entity(
                opening_id,
                format!(
                    "IFCOPENINGELEMENT('{opening_gid}',#{owner_hist},{},$,$,#{placement_id},#{prod_shape_id},'{}',.OPENING.)",
                    quoted_or_dollar(&escape(name)),
                    escape(tag),
                ),
            );
            if let Some(reference) = host_references.get(host) {
                for set_name in [
                    "Pset_OpeningElementCommon",
                    "Pset_EnvironmentalImpactIndicators",
                ] {
                    let set = PropertySet {
                        name: set_name.into(),
                        properties: vec![super::entities::Property {
                            name: "Reference".into(),
                            value: super::entities::PropertyValue::Identifier(reference.clone()),
                        }],
                    };
                    self.emit_property_set(
                        owner_hist,
                        opening_id,
                        &set,
                        &stable_guid(
                            &opening_gid,
                            &["property-set", opening_gid.as_str(), set_name],
                        ),
                        &stable_guid(
                            &opening_gid,
                            &["defines-by-properties", opening_gid.as_str(), set_name],
                        ),
                    );
                }
            }
            // RE-151, RE-244: Revit's export gives an opening a floor's
            // sketch makes its `Area`, its outline's, where that outline is
            // not a rectangle, and its `Width` and `Height` where it is: on
            // the office as built the 36 such openings are the 5 whose outline
            // has a notch, whose `Area` this is to 1e-6 m2, and the 31
            // rectangles, which Revit's export gives no `Area` on. A notched
            // outline is what is measured; a quadrilateral that is not a
            // rectangle, and every other kind of unfilled opening, stay
            // without. So does an outline with a corner that is not a right
            // angle: an arc of the sketch is chords there, whose polygon is
            // short of the area Revit takes from the curves themselves.
            if number.is_none() && base_quantities_written {
                let area = outline_feet
                    .iter()
                    .zip(outline_feet.iter().cycle().skip(1))
                    .map(|(from, to)| from.0 * to.1 - to.0 * from.1)
                    .sum::<f64>()
                    .abs()
                    / 2.0;
                // More than four square corners: a rectangle one of whose
                // edges is two sketch lines has four, and whether Revit calls
                // that loop a rectangle is not measured.
                if area > 0.0
                    && super::export_content::square_corner_count(outline_feet)
                        .is_some_and(|corners| corners > 4)
                {
                    let quantities = PropertySet {
                        name: "Qto_OpeningElementBaseQuantities".into(),
                        properties: vec![super::entities::Property {
                            name: "Area".into(),
                            value: super::entities::PropertyValue::AreaSquareFeet(area),
                        }],
                    };
                    self.emit_property_set(
                        owner_hist,
                        opening_id,
                        &quantities,
                        &stable_guid(
                            &opening_gid,
                            &[
                                "property-set",
                                opening_gid.as_str(),
                                "Qto_OpeningElementBaseQuantities",
                            ],
                        ),
                        &stable_guid(
                            &opening_gid,
                            &[
                                "defines-by-properties",
                                opening_gid.as_str(),
                                "Qto_OpeningElementBaseQuantities",
                            ],
                        ),
                    );
                }
            }
            unfilled_openings.insert(index, opening_id);
            void_fill_triples.push((*host, opening_id, None, opening_gid));
        }

        // B55: the opening a wall's edited elevation profile cuts. As in
        // Revit's export it is placed in the wall's frame, its outline in the
        // wall's vertical plane extruded through the wall's thickness.
        for (index, entity) in model.entities.iter().enumerate() {
            let super::entities::IfcEntity::WallProfileOpening {
                host,
                tag,
                name,
                outline_feet,
                axis_turn_radians,
                plane_offset_feet,
                thickness_feet,
            } = entity
            else {
                continue;
            };
            // #1607: a region whose cut is made in its wall's body has no
            // outline left, and is not written.
            if outline_feet.len() < 3 {
                continue;
            }
            let (Some(Some(host_el_id)), Some(Some(host_placement))) = (
                entity_index_to_el_id.get(*host),
                entity_index_to_placement.get(*host),
            ) else {
                continue;
            };
            let profile_origin = self.id();
            self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
            let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
            let profile_placement = self.id();
            self.emit_entity(
                profile_placement,
                format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
            );
            let body = Extrusion {
                width_feet: 0.0,
                depth_feet: 0.0,
                height_feet: *thickness_feet,
                profile_override: Some(super::entities::ProfileDef::ArbitraryClosed {
                    points: outline_feet.clone(),
                }),
            };
            let profile_id = self.emit_profile_def(&body, profile_placement);
            // The profile's X runs along the wall and its Y up; it is extruded
            // from the plane's far face back through the wall.
            let (sin, cos) = axis_turn_radians.sin_cos();
            let start = (plane_offset_feet + thickness_feet / 2.0) * 0.3048;
            let solid_origin = self.id();
            self.emit_entity(
                solid_origin,
                format!(
                    "IFCCARTESIANPOINT(({:.6},{:.6},0.))",
                    -sin * start,
                    cos * start
                ),
            );
            let solid_axis = self.id();
            self.emit_entity(
                solid_axis,
                format!("IFCDIRECTION(({sin:.9},{:.9},0.))", -cos),
            );
            let solid_x = self.id();
            self.emit_entity(solid_x, format!("IFCDIRECTION(({cos:.9},{sin:.9},0.))"));
            let solid_position = self.id();
            self.emit_entity(
                solid_position,
                format!("IFCAXIS2PLACEMENT3D(#{solid_origin},#{solid_axis},#{solid_x})"),
            );
            let solid_id = self.id();
            self.emit_entity(
                solid_id,
                format!(
                    "IFCEXTRUDEDAREASOLID(#{profile_id},#{solid_position},#{z_axis},{:.6})",
                    thickness_feet * 0.3048
                ),
            );
            let rep_id = self.id();
            self.emit_entity(
                rep_id,
                format!("IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','SweptSolid',(#{solid_id}))"),
            );
            let prod_shape_id = self.id();
            self.emit_entity(
                prod_shape_id,
                format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}))"),
            );
            let opening_axis = self.id();
            self.emit_entity(opening_axis, format!("IFCAXIS2PLACEMENT3D(#{origin},$,$)"));
            let placement_id = self.id();
            self.emit_entity(
                placement_id,
                format!("IFCLOCALPLACEMENT(#{host_placement},#{opening_axis})"),
            );
            let host_gid = el_id_to_gid.get(host_el_id).copied().unwrap_or_default();
            let opening_gid = stable_guid(host_gid, &["wall-profile-opening", host_gid, tag]);
            let opening_id = self.id();
            self.emit_entity(
                opening_id,
                format!(
                    "IFCOPENINGELEMENT('{opening_gid}',#{owner_hist},{},$,$,#{placement_id},#{prod_shape_id},'{}',.OPENING.)",
                    quoted_or_dollar(&escape(name)),
                    escape(tag),
                ),
            );
            // As Revit's export writes the opening of a wall's own geometry,
            // its Reference is the wall's type name, in both sets, and none
            // where the wall has none (RE-381).
            if let Some(reference) = host_references.get(host) {
                for set_name in [
                    "Pset_OpeningElementCommon",
                    "Pset_EnvironmentalImpactIndicators",
                ] {
                    let set = PropertySet {
                        name: set_name.into(),
                        properties: vec![super::entities::Property {
                            name: "Reference".into(),
                            value: super::entities::PropertyValue::Identifier(reference.clone()),
                        }],
                    };
                    self.emit_property_set(
                        owner_hist,
                        opening_id,
                        &set,
                        &stable_guid(
                            &opening_gid,
                            &["property-set", opening_gid.as_str(), set_name],
                        ),
                        &stable_guid(
                            &opening_gid,
                            &["defines-by-properties", opening_gid.as_str(), set_name],
                        ),
                    );
                }
            }
            // Where the wall has base quantities, Revit gives the opening a `Height` and a
            // `Width` if it's a rectangle, and the `Area` of its profile if it isn't, and no
            // other quantity (RE-381, RE-608). On the eight such openings read so far `Height`
            // is as long as the profile's first line. Where that one is level the two are the
            // wrong way round, and neither is written. What Revit gives a rectangle with a side
            // of two lines, or one that leans, isn't known.
            let profile_area = super::body_geometry::signed_area(outline_feet).abs();
            let (width, height) = extents(outline_feet);
            let upright = outline_feet.len() == 4
                && (width * height - profile_area).abs() <= 1e-9 * profile_area;
            let first_rises = matches!(
                outline_feet.as_slice(),
                [from, to, ..] if (to.1 - from.1).abs() > (to.0 - from.0).abs()
            );
            let properties = match super::export_content::square_corner_count(outline_feet) {
                Some(4) if upright && first_rises => {
                    vec![length("Height", height), length("Width", width)]
                }
                Some(4) => Vec::new(),
                _ => vec![super::entities::Property {
                    name: "Area".into(),
                    value: super::entities::PropertyValue::AreaSquareFeet(profile_area),
                }],
            };
            if profile_area > 0.0 && !properties.is_empty() && measured_wall(host) {
                let quantities = PropertySet {
                    name: "Qto_OpeningElementBaseQuantities".into(),
                    properties,
                };
                self.emit_property_set(
                    owner_hist,
                    opening_id,
                    &quantities,
                    &stable_guid(
                        &opening_gid,
                        &[
                            "property-set",
                            opening_gid.as_str(),
                            "Qto_OpeningElementBaseQuantities",
                        ],
                    ),
                    &stable_guid(
                        &opening_gid,
                        &[
                            "defines-by-properties",
                            opening_gid.as_str(),
                            "Qto_OpeningElementBaseQuantities",
                        ],
                    ),
                );
            }
            unfilled_openings.insert(index, opening_id);
            void_fill_triples.push((*host, opening_id, None, opening_gid));
        }

        // RE-321: an opening an element cuts in a wall besides the one a door
        // or window fills: a rectangular wall opening's, a cabinet's, a door's
        // in a second wall or a curtain wall's. Placed in the wall's frame as
        // the opening of its elevation profile is, tagged with the cutter's
        // ElementId and named for the wall. Its Reference is the cutter's
        // type name, and its GlobalId Revit's where the cutter is an element
        // of the export: revit-ifc's `OpeningUtil` hashes its number in the
        // wall's openings with the wall's and the cutter's GlobalIds
        // (CLEANROOM.md source 5).
        // RE-386: and the properties its cutter's parameters name in each set
        // of an opening (a door's `FireExit`), which revit-ifc's
        // `OpeningUtil.CreateOpening` hands the opening as it hands the
        // cutter its own.
        let mut cutter_properties: BTreeMap<(usize, &str), Vec<super::entities::Property>> =
            Default::default();
        for entity in &model.entities {
            if let super::entities::IfcEntity::CutterOpeningSet { element, set } = entity {
                cutter_properties
                    .entry((*element, set.name.as_str()))
                    .or_default()
                    .extend(set.properties.iter().cloned());
            }
        }
        for (index, entity) in model.entities.iter().enumerate() {
            let super::entities::IfcEntity::WallCutOpening {
                host,
                number,
                tag,
                name,
                cutter_global_id,
                reference_from,
                outline_feet,
                axis_turn_radians,
                plane_offset_feet,
                thickness_feet,
                recess,
                quantities: with_quantities,
            } = entity
            else {
                continue;
            };
            // RE-554: one whose wall is drawn from its saved mesh, which has the cut,
            // has no outline left, and is not written.
            if outline_feet.len() < 3 {
                continue;
            }
            let (Some(Some(host_el_id)), Some(Some(host_placement))) = (
                entity_index_to_el_id.get(*host),
                entity_index_to_placement.get(*host),
            ) else {
                continue;
            };
            let rep_id = if let Some(SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            }) = model.opening_solids.get(&index)
            {
                // RE-572: the solid the family of a door or window cuts.
                let set = self.emit_face_set(vertices_feet, triangles, ".T.");
                let rep_id = self.id();
                self.emit_entity(
                    rep_id,
                    format!("IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','Tessellation',(#{set}))"),
                );
                rep_id
            } else {
                let profile_origin = self.id();
                self.emit_entity(profile_origin, "IFCCARTESIANPOINT((0.,0.))");
                let profile_x_axis = self.emit_shared("IFCDIRECTION((1.,0.))");
                let profile_placement = self.id();
                self.emit_entity(
                    profile_placement,
                    format!("IFCAXIS2PLACEMENT2D(#{profile_origin},#{profile_x_axis})"),
                );
                let body = Extrusion {
                    width_feet: 0.0,
                    depth_feet: 0.0,
                    height_feet: *thickness_feet,
                    profile_override: Some(super::entities::ProfileDef::ArbitraryClosed {
                        points: outline_feet.clone(),
                    }),
                };
                let profile_id = self.emit_profile_def(&body, profile_placement);
                let (sin, cos) = axis_turn_radians.sin_cos();
                let start = (plane_offset_feet + thickness_feet / 2.0) * 0.3048;
                let solid_origin = self.id();
                self.emit_entity(
                    solid_origin,
                    format!(
                        "IFCCARTESIANPOINT(({:.6},{:.6},0.))",
                        -sin * start,
                        cos * start
                    ),
                );
                let solid_axis = self.id();
                self.emit_entity(
                    solid_axis,
                    format!("IFCDIRECTION(({sin:.9},{:.9},0.))", -cos),
                );
                let solid_x = self.id();
                self.emit_entity(solid_x, format!("IFCDIRECTION(({cos:.9},{sin:.9},0.))"));
                let solid_position = self.id();
                self.emit_entity(
                    solid_position,
                    format!("IFCAXIS2PLACEMENT3D(#{solid_origin},#{solid_axis},#{solid_x})"),
                );
                let solid_id = self.id();
                self.emit_entity(
                    solid_id,
                    format!(
                        "IFCEXTRUDEDAREASOLID(#{profile_id},#{solid_position},#{z_axis},{:.6})",
                        thickness_feet * 0.3048
                    ),
                );
                let rep_id = self.id();
                self.emit_entity(
                    rep_id,
                    format!(
                        "IFCSHAPEREPRESENTATION(#{geom_ctx},'Body','SweptSolid',(#{solid_id}))"
                    ),
                );
                rep_id
            };
            let prod_shape_id = self.id();
            self.emit_entity(
                prod_shape_id,
                format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep_id}))"),
            );
            let opening_axis = self.id();
            self.emit_entity(opening_axis, format!("IFCAXIS2PLACEMENT3D(#{origin},$,$)"));
            let placement_id = self.id();
            self.emit_entity(
                placement_id,
                format!("IFCLOCALPLACEMENT(#{host_placement},#{opening_axis})"),
            );
            let host_gid = el_id_to_gid.get(host_el_id).copied().unwrap_or_default();
            let opening_gid = match cutter_global_id {
                Some(cutter) if !host_gid.is_empty() => crate::revit_global_ids::hashed_global_id(
                    &format!("Opening:{number}Solid:1{host_gid}{cutter}"),
                ),
                _ => stable_guid(host_gid, &["wall-cut-opening", host_gid, tag]),
            };
            let opening_id = self.id();
            self.emit_entity(
                opening_id,
                format!(
                    "IFCOPENINGELEMENT('{opening_gid}',#{owner_hist},{},$,$,#{placement_id},#{prod_shape_id},'{}',{})",
                    quoted_or_dollar(&escape(name)),
                    escape(tag),
                    if *recess { ".RECESS." } else { ".OPENING." },
                ),
            );
            for set_name in [
                "Pset_OpeningElementCommon",
                "Pset_EnvironmentalImpactIndicators",
            ] {
                let mut properties = Vec::new();
                if let Some(reference) = host_references.get(reference_from) {
                    properties.push(super::entities::Property {
                        name: "Reference".into(),
                        value: super::entities::PropertyValue::Identifier(reference.clone()),
                    });
                }
                if let Some(named) = cutter_properties.get(&(*reference_from, set_name)) {
                    properties.extend(named.iter().cloned());
                }
                if properties.is_empty() {
                    continue;
                }
                let set = PropertySet {
                    name: set_name.into(),
                    properties,
                };
                self.emit_property_set(
                    owner_hist,
                    opening_id,
                    &set,
                    &stable_guid(
                        &opening_gid,
                        &["property-set", opening_gid.as_str(), set_name],
                    ),
                    &stable_guid(
                        &opening_gid,
                        &["defines-by-properties", opening_gid.as_str(), set_name],
                    ),
                );
            }
            // RE-321: Revit's `Depth` is the extrusion's depth, and its `Width`
            // and `Height` are the rectangle's extents along the wall and up,
            // which are the right way round on a rectangular opening (not on
            // a door's, RE-244). With base quantities off the wall has none
            // and the opening none either.
            // #1165: the opening a door cuts in a second wall is a rectangle
            // extruded across that wall as the ones above are, and Revit's
            // export measures it the same way round, not swapped as on a
            // door's own opening (RE-244): its `Depth` is that extrusion's
            // extent, the door's width, and its `Height` the outline's. Its
            // `Width` stays out: Revit's is the thickness of the wall the
            // door stands in, and the outline here is 0.2 mm wider than that
            // on two of the four openings read on the BIM4LCA office.
            // RE-572: on one cut from a solid Revit writes the family's own width,
            // height, area and volume, and no depth. They aren't read.
            if measured_wall(host) && !model.opening_solids.contains_key(&index) {
                let (width, height) = extents(outline_feet);
                let mut properties = Vec::new();
                if *with_quantities {
                    properties.push(length("Width", width));
                }
                properties.push(length("Height", height));
                properties.push(length("Depth", *thickness_feet));
                let quantities = PropertySet {
                    name: "Qto_OpeningElementBaseQuantities".into(),
                    properties,
                };
                self.emit_property_set(
                    owner_hist,
                    opening_id,
                    &quantities,
                    &stable_guid(
                        &opening_gid,
                        &[
                            "property-set",
                            opening_gid.as_str(),
                            "Qto_OpeningElementBaseQuantities",
                        ],
                    ),
                    &stable_guid(
                        &opening_gid,
                        &[
                            "defines-by-properties",
                            opening_gid.as_str(),
                            "Qto_OpeningElementBaseQuantities",
                        ],
                    ),
                );
            }
            unfilled_openings.insert(index, opening_id);
            void_fill_triples.push((*host, opening_id, None, opening_gid));
        }

        // IfcRelVoidsElement + IfcRelFillsElement — for each
        // (host, opening, element) triple we collected during
        // element emission, emit:
        //   - IFCRELVOIDSELEMENT(host_wall, opening)
        //   - IFCRELFILLSELEMENT(opening, door/window)
        // Together these tell IFC4 viewers "subtract this opening's
        // volume from the host wall, and fill the hole with this
        // door/window."
        //
        // The host is resolved here, after the element loop, rather
        // than inside it: `entity_index_to_el_id` is only complete
        // once every BuildingElement has been emitted, so resolving
        // inline silently dropped the chain whenever a host happened
        // to sit after its opening in `model.entities`.
        for (host_entity_idx, opening_id, el_id, opening_gid) in &void_fill_triples {
            let Some(host_el_id) = entity_index_to_el_id
                .get(*host_entity_idx)
                .and_then(|slot| *slot)
            else {
                continue;
            };
            let voids_rel = self.id();
            self.emit_entity(
                voids_rel,
                format!(
                    "IFCRELVOIDSELEMENT('{}',#{owner_hist},$,$,#{host_el_id},#{opening_id})",
                    stable_guid(opening_gid, &["voids", opening_gid]),
                ),
            );
            let Some(el_id) = el_id else {
                continue;
            };
            let fills_rel = self.id();
            self.emit_entity(
                fills_rel,
                format!(
                    "IFCRELFILLSELEMENT('{}',#{owner_hist},$,$,#{opening_id},#{el_id})",
                    stable_guid(opening_gid, &["fills", opening_gid]),
                ),
            );
        }

        // #323: one IfcRelAggregates per aggregate, whole to parts. Resolved
        // after the element loop for the same reason as the void chain.
        for entity in &model.entities {
            let super::entities::IfcEntity::Aggregate { whole, parts } = entity else {
                continue;
            };
            if !is_building_element(*whole) {
                continue;
            }
            let Some(whole_el_id) = entity_index_to_el_id.get(*whole).and_then(|slot| *slot) else {
                continue;
            };
            let part_refs: Vec<String> = parts
                .iter()
                .filter(|part| aggregate_parts.contains(part))
                .filter_map(|part| entity_index_to_el_id.get(*part).and_then(|slot| *slot))
                .map(|id| format!("#{id}"))
                .collect();
            if part_refs.is_empty() {
                continue;
            }
            let rel_id = self.id();
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELAGGREGATES('{}',#{owner_hist},$,$,#{whole_el_id},({}))",
                    stable_guid(
                        el_id_to_gid[&whole_el_id],
                        &["aggregates", el_id_to_gid[&whole_el_id]]
                    ),
                    part_refs.join(","),
                ),
            );
        }

        // #2392: one IfcRelCoversBldgElements per insulated duct or pipe, after
        // the element loop for the same reason.
        for entity in &model.entities {
            let super::entities::IfcEntity::HostCoverings { host, coverings } = entity else {
                continue;
            };
            let el_id = |index: usize| entity_index_to_el_id.get(index).and_then(|slot| *slot);
            let Some(host) = el_id(*host) else {
                continue;
            };
            let coverings: Vec<String> = coverings
                .iter()
                .filter_map(|&covering| el_id(covering))
                .map(|id| format!("#{id}"))
                .collect();
            if coverings.is_empty() {
                continue;
            }
            let gid = stable_guid(el_id_to_gid[&host], &["covers", el_id_to_gid[&host]]);
            let rel_id = self.id();
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELCOVERSBLDGELEMENTS('{gid}',#{owner_hist},$,$,#{host},({}))",
                    coverings.join(","),
                ),
            );
        }

        // RE-138 (#528): the joins of ducts and pipes. A connector is an
        // `IfcDistributionPort` named after its element and index, with
        // `SOURCEANDSINK` where its connector's domain gives it no direction
        // and `NOTDEFINED` where the direction is the connector's, which is
        // not read (RE-197), nested in its element
        // by one `IfcRelNests` per element, as Revit's IFC4 export nests them
        // (B83, B84): IFC4 keeps `IfcRelConnectsPortToElement` for a dynamic
        // connection and restricts it to distribution elements. A join is an
        // `IfcRelConnectsPorts` between two ports; a port is shared by every
        // join it is in.
        let mut ports: HashMap<(u32, u32), usize> = HashMap::new();
        let mut nested: BTreeMap<u32, (usize, Vec<usize>)> = BTreeMap::new();
        // #828: each connector's flow direction, `.NOTDEFINED.` where none
        // is read (RE-197), and port type, `$` where none is read.
        let port_attributes: HashMap<(u32, u32), String> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                super::entities::IfcEntity::Port {
                    id,
                    index,
                    predefined_type,
                    flow_direction,
                    system_type,
                    ..
                } => Some((
                    (*id, *index),
                    format!(
                        ".{}.,{},{}",
                        flow_direction
                            .as_deref()
                            .and_then(|flow| step_enum_of(flow, &PORT_FLOW_DIRECTIONS))
                            .unwrap_or_else(|| "NOTDEFINED".into()),
                        predefined_type
                            .as_deref()
                            .and_then(|kind| step_enum_of(kind, &PORT_TYPES))
                            .map_or("$".to_string(), |kind| format!(".{kind}.")),
                        // RE-371: the connector's system's classification.
                        system_type
                            .as_deref()
                            .and_then(|system| step_enum_of(system, &PORT_SYSTEM_TYPES))
                            .map_or("$".to_string(), |system| format!(".{system}."))
                    ),
                )),
                _ => None,
            })
            .collect();
        let port_attribute = |id: u32, index: u32| {
            port_attributes
                .get(&(id, index))
                .map_or(".NOTDEFINED.,$,$", String::as_str)
                .to_string()
        };
        // RE-212: Revit names a port by its flow, `InPort_` for a sink,
        // `OutPort_` for a source and `Port_` otherwise (revit-ifc
        // `ConnectorExporter`).
        let port_prefixes: HashMap<(u32, u32), &'static str> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                super::entities::IfcEntity::Port {
                    id,
                    index,
                    flow_direction: Some(flow),
                    ..
                } => Some((
                    (*id, *index),
                    match flow.to_ascii_uppercase().as_str() {
                        "SINK" => "In",
                        "SOURCE" => "Out",
                        _ => "",
                    },
                )),
                _ => None,
            })
            .collect();
        let port_name = |id: u32, index: u32| {
            format!(
                "{}Port_{id}_{index}",
                port_prefixes.get(&(id, index)).copied().unwrap_or("")
            )
        };
        // #847: where each connector is, by its element, when it is read.
        let mut port_points: HashMap<(u32, u32), PortPoint> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                super::entities::IfcEntity::Port {
                    element,
                    id,
                    index,
                    location_feet: Some(point),
                    direction,
                    flow_direction,
                    ..
                } => {
                    // Revit's export points a port into its pipe where its
                    // flow is SINK, and out of it otherwise (#847).
                    let sink = flow_direction
                        .as_deref()
                        .is_some_and(|flow| flow.eq_ignore_ascii_case("SINK"));
                    let direction = direction.map(|d| if sink { [-d[0], -d[1], -d[2]] } else { d });
                    Some(((*id, *index), (*element, *point, direction)))
                }
                _ => None,
            })
            .collect();
        // #869: a connector joined to a placed connector of a duct or pipe is
        // at the same point, as Revit's export writes every port joined to a
        // segment's (RE1: 118 of 118 on Plumbing, 59 of 59 on Mechanical, at
        // the point). Its own axis points out of its element, the other's
        // reversed, and Revit's export turns a sink's axis round, so the axis
        // written is the other port's where exactly one of the two is a sink,
        // as on every one of RE1's, and reversed where neither or both are
        // (RE-371: Snowdon Towers HVAC's bidirectional pairs). A duct's tap
        // (a connector of a duct segment past its two ends, RE-371) is on its
        // axis, where the element tapped into it does not put its own: it
        // places no other.
        let sinks: HashSet<(u32, u32)> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                super::entities::IfcEntity::Port {
                    id,
                    index,
                    flow_direction: Some(flow),
                    ..
                } if flow.eq_ignore_ascii_case("SINK") => Some((*id, *index)),
                _ => None,
            })
            .collect();
        let taps: HashSet<(u32, u32)> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                super::entities::IfcEntity::Port {
                    element, id, index, ..
                } if *index >= 2
                    && matches!(
                        model.entities.get(*element),
                        Some(super::entities::IfcEntity::BuildingElement { ifc_type, .. })
                            if ifc_type == "IFCDUCTSEGMENT"
                    ) =>
                {
                    Some((*id, *index))
                }
                _ => None,
            })
            .collect();
        for entity in &model.entities {
            let super::entities::IfcEntity::PortConnection {
                a,
                a_id,
                a_index,
                b,
                b_id,
                b_index,
            } = entity
            else {
                continue;
            };
            for (placed, element, open) in [
                ((*a_id, *a_index), *b, (*b_id, *b_index)),
                ((*b_id, *b_index), *a, (*a_id, *a_index)),
            ] {
                if port_points.contains_key(&open) || taps.contains(&placed) {
                    continue;
                }
                if let Some(&(_, point, direction)) = port_points.get(&placed) {
                    let turned = sinks.contains(&placed) == sinks.contains(&open);
                    // `0.0 - v` keeps an exact zero unsigned.
                    let direction = direction.map(|d| if turned { d.map(|v| 0.0 - v) } else { d });
                    port_points.insert(open, (element, point, direction));
                }
            }
        }
        let element_frames: HashMap<usize, (Option<[f64; 3]>, Option<f64>)> = model
            .entities
            .iter()
            .enumerate()
            .filter_map(|(index, entity)| match entity {
                super::entities::IfcEntity::BuildingElement {
                    location_feet,
                    rotation_radians,
                    ..
                } => Some((index, (*location_feet, *rotation_radians))),
                _ => None,
            })
            .collect();
        for entity in &model.entities {
            let super::entities::IfcEntity::PortConnection {
                a,
                a_id,
                a_index,
                b,
                b_id,
                b_index,
            } = entity
            else {
                continue;
            };
            let (Some(a_el), Some(b_el)) = (
                entity_index_to_el_id.get(*a).and_then(|slot| *slot),
                entity_index_to_el_id.get(*b).and_then(|slot| *slot),
            ) else {
                continue;
            };
            let ends = [(a_el, *a_id, *a_index), (b_el, *b_id, *b_index)];
            let mut port_ids = [0usize; 2];
            for (slot, &(element, id, index)) in ends.iter().enumerate() {
                if let Some(&port) = ports.get(&(id, index)) {
                    port_ids[slot] = port;
                    continue;
                }
                let placement = port_points
                    .get(&(id, index))
                    .and_then(|(owner, point, direction)| {
                        let parent = entity_index_to_placement.get(*owner).copied().flatten()?;
                        let (location, rotation) =
                            element_frames.get(owner).copied().unwrap_or((None, None));
                        Some(self.port_placement(parent, location, rotation, *point, *direction))
                    })
                    .map_or("$".to_string(), |placement| format!("#{placement}"));
                let (id_text, index_text) = (id.to_string(), index.to_string());
                let port = self.id();
                self.emit_entity(
                    port,
                    format!(
                        "IFCDISTRIBUTIONPORT('{}',#{owner_hist},'{}','Flow',$,{placement},$,{})",
                        el_id_to_gid.get(&element).map_or_else(
                            || gid(&["port", &id_text, &index_text]),
                            |owner| stable_guid(owner, &["port", &id_text, &index_text]),
                        ),
                        port_name(id, index),
                        port_attribute(id, index),
                    ),
                );
                nested
                    .entry(id)
                    .or_insert((element, Vec::new()))
                    .1
                    .push(port);
                ports.insert((id, index), port);
                port_ids[slot] = port;
            }
            let rel = self.id();
            self.emit_entity(
                rel,
                format!(
                    "IFCRELCONNECTSPORTS('{}',#{owner_hist},$,$,#{},#{},$)",
                    stable_guid(
                        el_id_to_gid.get(&a_el).copied().unwrap_or(document),
                        &[
                            "ports",
                            &a_id.to_string(),
                            &a_index.to_string(),
                            &b_id.to_string(),
                            &b_index.to_string(),
                        ]
                    ),
                    port_ids[0],
                    port_ids[1],
                ),
            );
        }

        // B54: a duct's or pipe's connector no join has given a port.
        for entity in &model.entities {
            let super::entities::IfcEntity::Port {
                element, id, index, ..
            } = entity
            else {
                continue;
            };
            if ports.contains_key(&(*id, *index)) {
                continue;
            }
            let Some(element_id) = entity_index_to_el_id.get(*element).and_then(|slot| *slot)
            else {
                continue;
            };
            let placement = port_points
                .get(&(*id, *index))
                .and_then(|(owner, point, direction)| {
                    let parent = entity_index_to_placement.get(*owner).copied().flatten()?;
                    let (location, rotation) =
                        element_frames.get(owner).copied().unwrap_or((None, None));
                    Some(self.port_placement(parent, location, rotation, *point, *direction))
                })
                .map_or("$".to_string(), |placement| format!("#{placement}"));
            let (id_text, index_text) = (id.to_string(), index.to_string());
            let port = self.id();
            self.emit_entity(
                port,
                format!(
                    "IFCDISTRIBUTIONPORT('{}',#{owner_hist},'{}','Flow',$,{placement},$,{})",
                    el_id_to_gid.get(&element_id).map_or_else(
                        || gid(&["port", &id_text, &index_text]),
                        |owner| stable_guid(owner, &["port", &id_text, &index_text]),
                    ),
                    port_name(*id, *index),
                    port_attribute(*id, *index),
                ),
            );
            nested
                .entry(*id)
                .or_insert((element_id, Vec::new()))
                .1
                .push(port);
            ports.insert((*id, *index), port);
        }
        for (id, (element, element_ports)) in nested {
            let refs: Vec<String> = element_ports
                .iter()
                .map(|port| format!("#{port}"))
                .collect();
            let rel = self.id();
            self.emit_entity(
                rel,
                format!(
                    "IFCRELNESTS('{}',#{owner_hist},'NestedPorts','Flow',#{element},({}))",
                    stable_guid(
                        el_id_to_gid.get(&element).copied().unwrap_or(document),
                        &["nested_ports", &id.to_string()],
                    ),
                    refs.join(","),
                ),
            );
        }

        // RE-541: each HVAC zone, grouping its spaces.
        for (index, entity) in model.entities.iter().enumerate() {
            let super::entities::IfcEntity::Zone { id, name, spaces } = entity else {
                continue;
            };
            let refs: Vec<String> = spaces
                .iter()
                .filter(|space| is_building_element(**space))
                .filter_map(|space| entity_index_to_el_id.get(*space).and_then(|slot| *slot))
                .map(|el| format!("#{el}"))
                .collect();
            if refs.is_empty() {
                continue;
            }
            let id_text = id.to_string();
            let zone_gid = model
                .global_ids
                .elements
                .get(&index)
                .cloned()
                .unwrap_or_else(|| gid(&["zone", &id_text]));
            let zone = self.id();
            self.emit_entity(
                zone,
                format!(
                    "IFCZONE('{zone_gid}',#{owner_hist},'{}',$,$,$)",
                    escape(&format!("{name}:{id}"))
                ),
            );
            use super::entities::{Property, PropertyValue};
            let property = |name: &str, value| Property {
                name: name.into(),
                value,
            };
            for (set, properties) in [
                (
                    "Pset_AirSideSystemInformation",
                    vec![property("Name", PropertyValue::Label(name.clone()))],
                ),
                (
                    "Pset_ZoneCommon",
                    vec![
                        property("Reference", PropertyValue::Identifier(name.clone())),
                        // A Revit zone holds spaces, which are inside.
                        property("IsExternal", PropertyValue::Boolean(false)),
                    ],
                ),
            ] {
                let set = PropertySet {
                    name: set.into(),
                    properties,
                };
                self.emit_property_set(
                    owner_hist,
                    zone,
                    &set,
                    &stable_guid(&zone_gid, &["property-set", &set.name]),
                    &stable_guid(&zone_gid, &["defines-by-properties", &set.name]),
                );
            }
            let group = self.id();
            self.emit_entity(
                group,
                format!(
                    "IFCRELASSIGNSTOGROUP('{}',#{owner_hist},$,$,({}),$,#{zone})",
                    gid(&["zone_spaces", &id_text]),
                    refs.join(","),
                ),
            );
        }

        // RE-543: the bars of each set of reinforcement and area reinforcement. RE-599: what
        // each model group holds, groups before it among them.
        for (index, entity) in model.entities.iter().enumerate() {
            let super::entities::IfcEntity::Group {
                id,
                name,
                object_type,
                members,
            } = entity
            else {
                continue;
            };
            let refs: Vec<String> = members
                .iter()
                .filter_map(|member| {
                    let element = entity_index_to_el_id.get(*member).and_then(|slot| *slot);
                    element.or_else(|| unfilled_openings.get(member).copied())
                })
                .map(|el| format!("#{el}"))
                .collect();
            if refs.is_empty() {
                continue;
            }
            let id_text = id.to_string();
            let group_gid = model
                .global_ids
                .elements
                .get(&index)
                .cloned()
                .unwrap_or_else(|| gid(&["group", &id_text]));
            let group = self.id();
            entity_index_to_el_id[index] = Some(group);
            self.emit_entity(
                group,
                format!(
                    "IFCGROUP('{group_gid}',#{owner_hist},'{}',$,{})",
                    escape(name),
                    quoted_or_dollar(&escape(object_type.as_deref().unwrap_or_default())),
                ),
            );
            let assigned = self.id();
            self.emit_entity(
                assigned,
                format!(
                    "IFCRELASSIGNSTOGROUP('{}',#{owner_hist},$,$,({}),$,#{group})",
                    gid(&["group_members", &id_text]),
                    refs.join(","),
                ),
            );
        }

        // RE-162 (#528), RE-538: each MEP system, grouping its members, its ports
        // among them, and serving the building.
        for (index, entity) in model.entities.iter().enumerate() {
            let (id, name, members, distribution) = match entity {
                super::entities::IfcEntity::System { id, name, members } => {
                    (id, name, members, None)
                }
                super::entities::IfcEntity::DistributionSystem {
                    id,
                    name,
                    object_type,
                    predefined_type,
                    members,
                    ports,
                } => (
                    id,
                    name,
                    members,
                    Some((object_type, predefined_type, ports)),
                ),
                _ => continue,
            };
            let mut member_refs: Vec<String> = members
                .iter()
                .filter(|member| is_building_element(**member))
                .filter_map(|member| entity_index_to_el_id.get(*member).and_then(|slot| *slot))
                .map(|el| format!("#{el}"))
                .collect();
            if member_refs.is_empty() {
                continue;
            }
            let id_text = id.to_string();
            let quoted = |text: &Option<String>| {
                text.as_deref()
                    .map_or_else(|| "$".into(), |text| format!("'{}'", escape(text)))
            };
            let name_text = quoted(name);
            let system = self.id();
            let system_gid = model
                .global_ids
                .elements
                .get(&index)
                .cloned()
                .unwrap_or_else(|| gid(&["system", &id_text]));
            if let Some((object_type, predefined_type, system_ports)) = distribution {
                member_refs.extend(
                    system_ports
                        .iter()
                        .filter_map(|port| ports.get(port))
                        .map(|port| format!("#{port}")),
                );
                // `IfcDistributionSystem` and a port share one enumeration.
                let predefined = predefined_type
                    .as_deref()
                    .and_then(|value| step_enum_of(value, &PORT_SYSTEM_TYPES))
                    .map_or_else(|| "$".into(), |value| format!(".{value}."));
                self.emit_entity(
                    system,
                    format!(
                        "IFCDISTRIBUTIONSYSTEM('{system_gid}',#{owner_hist},{name_text},$,{},$,{predefined})",
                        quoted(object_type),
                    ),
                );
                // Revit names the system's type here, and a circuit, which has none, by
                // its number.
                if let Some(reference) = object_type.as_ref().or(name.as_ref()) {
                    let set = PropertySet {
                        name: "Pset_DistributionSystemCommon".into(),
                        properties: vec![super::entities::Property {
                            name: "Reference".into(),
                            value: super::entities::PropertyValue::Identifier(reference.clone()),
                        }],
                    };
                    self.emit_property_set(
                        owner_hist,
                        system,
                        &set,
                        &stable_guid(&system_gid, &["property-set", &set.name]),
                        &stable_guid(&system_gid, &["defines-by-properties", &set.name]),
                    );
                }
            } else {
                self.emit_entity(
                    system,
                    format!("IFCSYSTEM('{system_gid}',#{owner_hist},{name_text},$,$)"),
                );
            }
            let group = self.id();
            self.emit_entity(
                group,
                format!(
                    "IFCRELASSIGNSTOGROUP('{}',#{owner_hist},$,$,({}),$,#{system})",
                    gid(&["system_members", &id_text]),
                    member_refs.join(","),
                ),
            );
            let serves = self.id();
            self.emit_entity(
                serves,
                format!(
                    "IFCRELSERVICESBUILDINGS('{}',#{owner_hist},$,$,#{system},(#{building_id}))",
                    gid(&["system_building", &id_text]),
                ),
            );
        }

        // RE-47: further sets of an element, such as Pset_StairCommon.
        for entity in &model.entities {
            let super::entities::IfcEntity::ElementPropertySet { element, set } = entity else {
                continue;
            };
            if !is_building_element(*element) || set.properties.is_empty() {
                continue;
            }
            if let Some(el_id) = entity_index_to_el_id.get(*element).and_then(|slot| *slot) {
                element_property_sets.push((el_id, set));
            }
        }

        // IfcPropertySet emission — one set per element that ships
        // properties. Each property becomes an
        // IfcPropertySingleValue, the set wraps them, then an
        // IfcRelDefinesByProperties links the set to its element.
        let mut pset_counts: HashMap<(usize, &str), usize> = HashMap::new();
        for (el_id, pset) in &element_property_sets {
            let occurrence = pset_counts.entry((*el_id, pset.name.as_str())).or_default();
            let set_key = [
                el_id_to_gid[el_id],
                pset.name.as_str(),
                &occurrence.to_string(),
            ]
            .join("\u{1f}");
            *occurrence += 1;
            self.emit_property_set(
                owner_hist,
                *el_id,
                pset,
                &stable_guid(el_id_to_gid[el_id], &["property-set", &set_key]),
                &stable_guid(el_id_to_gid[el_id], &["defines-by-properties", &set_key]),
            );
        }

        // Bucket element_id lists by material_index so each material
        // gets one IfcRelAssociatesMaterial (rather than N, where N
        // is the number of elements using it).
        let mut by_material: Vec<Vec<usize>> = vec![Vec::new(); material_ids.len()];
        // RE-82: one association per constituent set, keyed by its
        // materials' names so its GlobalId does not depend on file order.
        let mut by_constituent_set: Vec<Vec<usize>> =
            vec![Vec::new(); model.material_constituent_sets.len()];
        for (el_id, set) in &element_constituent_pairs {
            by_constituent_set[*set].push(*el_id);
        }
        for (set, elements) in by_constituent_set.iter().enumerate() {
            let Some(Some(set_id)) = constituent_set_ids.get(set) else {
                continue;
            };
            if elements.is_empty() {
                continue;
            }
            let names: Vec<&str> = model.material_constituent_sets[set]
                .material_indices
                .iter()
                .filter_map(|&index| model.materials.get(index).map(|m| m.name.as_str()))
                .collect();
            let mut key = vec!["material-constituents"];
            key.extend(names);
            let rel_id = self.id();
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELASSOCIATESMATERIAL('{}',#{owner_hist},$,$,({}),#{set_id})",
                    gid(&key),
                    elements
                        .iter()
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(","),
                ),
            );
        }

        for (el_id, m_idx) in &element_material_pairs {
            by_material[*m_idx].push(*el_id);
        }
        let mut material_name_counts: HashMap<&str, usize> = HashMap::new();
        for (m_idx, elements) in by_material.iter().enumerate() {
            let material_name = model.materials[m_idx].name.as_str();
            let occurrence = material_name_counts.entry(material_name).or_default();
            let material_key = occurrence.to_string();
            *occurrence += 1;
            if elements.is_empty() {
                continue;
            }
            let rel_id = self.id();
            let refs_list = elements
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELASSOCIATESMATERIAL('{}',#{owner_hist},$,$,({refs_list}),#{})",
                    gid(&["material", material_name, &material_key]),
                    material_ids[m_idx],
                ),
            );
        }

        // RE-110: every element named `Family:Type` whose type is read is
        // typed by one IFC type object per type, as in Revit's own export:
        // named `Family:Type`, its `Tag` the type's ElementId and its
        // GlobalId Revit's. `type_objects` decides which, and what each holds.
        let type_plan = type_objects(model);
        // B73: of the type objects a type is written as, the one holding its
        // lowest ElementId takes the type's own GlobalId; Revit's exporter
        // keys the others by entity and predefined type.
        let mut plain_owner: BTreeMap<u32, (u32, usize)> = Default::default();
        for (index, group) in type_plan.groups.iter().enumerate() {
            if group.global_id.is_some() {
                continue;
            }
            let owner = plain_owner
                .entry(group.type_id)
                .or_insert((group.first_element, index));
            if group.first_element < owner.0 {
                *owner = (group.first_element, index);
            }
        }
        let mut used_gids: std::collections::BTreeSet<String> = Default::default();
        for (
            index,
            TypeObject {
                type_id,
                entity: entity_name,
                name,
                tag,
                tail,
                predefined,
                userdefined_from_notdefined,
                global_id,
                elements,
                property_sets,
                ..
            },
        ) in type_plan.groups.iter().enumerate()
        {
            let revit = match global_id {
                Some(global_id) => Some(global_id.clone()),
                None => model.global_ids.types.get(type_id).and_then(|own| {
                    if plain_owner.get(type_id).map(|(_, owner)| *owner) == Some(index) {
                        return Some(own.clone());
                    }
                    let entity = revit_ifc_type_entity_name(entity_name)?;
                    let suffix = if model.global_ids.revit_version.unwrap_or(0) >= 2025 {
                        " InAssembly: False"
                    } else {
                        ""
                    };
                    Some(crate::revit_global_ids::hashed_global_id(&format!(
                        "{own}Sub-element: Entity: {entity}:{predefined}{suffix}"
                    )))
                }),
            };
            // A type read for several symbols can leave several type objects of
            // one entity and Tag with no Revit GlobalId left to give (the BIM4LCA
            // office at permit has 7 of one mullion type): the first takes the
            // writer's own, each later one a GlobalId that carries its place in
            // the list, so that none repeats (IFC4's IfcRoot.UR1, #1667).
            let type_gid = match revit {
                Some(global_id) if used_gids.insert(global_id.clone()) => global_id,
                _ => {
                    let own = gid(&["type", entity_name, tag]);
                    if used_gids.insert(own.clone()) {
                        own
                    } else {
                        gid(&["type", entity_name, tag, &index.to_string()])
                    }
                }
            };
            let set_ids: Vec<String> = property_sets
                .iter()
                .map(|set| {
                    let set_gid = stable_guid(&type_gid, &["type-pset", &type_gid, &set.name]);
                    format!(
                        "#{}",
                        self.emit_bare_property_set(owner_hist, set, &set_gid)
                    )
                })
                .collect();
            // IFC4's CorrectPredefinedType on every element type: a
            // USERDEFINED type states which user-defined type it is in
            // ElementType. Revit's export writes `$` there (and breaks the
            // rule on the same objects), so rvt-rs names the type by its own
            // Name and leaves PredefinedType, which the type GlobalIds hash,
            // as Revit has it (#1430).
            // An unnamed type (an `IfcSpaceType` whose type name is empty)
            // still states it, as an empty label, since the rule asks that
            // the attribute exist.
            // #2110: a flight type made `USERDEFINED` from
            // `NOTDEFINED` states the value it was given, as Revit 27.3's
            // export does.
            let element_type = if *userdefined_from_notdefined {
                "'NOTDEFINED'".into()
            } else if predefined == "USERDEFINED" {
                format!("'{}'", escape(name))
            } else {
                "$".into()
            };
            // #1594: Revit gives an `IfcPlateType` the Tag of one of its plates, the
            // first of its group in an order of the curtain grid no record holds, so
            // the panel type's own ElementId (still the type's `tag` here) is a
            // wrong Tag on every plate type; none is written.
            let tag_text = if entity_name == "IFCPLATETYPE" {
                "$".to_string()
            } else {
                format!("'{tag}'")
            };
            let tail = if tail.is_empty() {
                String::new()
            } else {
                format!(",{tail}")
            };
            // The type of a part of the ground has none.
            let sets = match set_ids.is_empty() {
                true => "$".to_string(),
                false => format!("({})", set_ids.join(",")),
            };
            let type_el_id = self.id();
            self.emit_entity(
                type_el_id,
                format!(
                    "{entity_name}('{type_gid}',#{owner_hist},{},$,$,{sets},$,{tag_text},{element_type}{tail})",
                    quoted_or_dollar(&escape(name)),
                ),
            );
            let rel_id = self.id();
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELDEFINESBYTYPE('{}',#{owner_hist},$,$,({}),#{type_el_id})",
                    stable_guid(&type_gid, &["defines-by-type", &type_gid]),
                    elements
                        .iter()
                        .filter_map(|index| entity_index_to_el_id[*index])
                        .map(|id| format!("#{id}"))
                        .collect::<Vec<_>>()
                        .join(","),
                ),
            );
        }

        // B78: each room is typed by an `IfcSpaceType` of its own, as Revit's
        // export types all 116 of Core Interior's: named `<name> <number>:
        // <ElementId>`, or `<name>:<ElementId>` for a room with no number
        // (RE-196), its Tag the room's ElementId, and its GlobalId the room's
        // as a sub-element (`InstanceAsType`).
        for room in &type_plan.rooms {
            let Some(el_id) = room
                .elements
                .first()
                .and_then(|index| entity_index_to_el_id.get(*index))
                .and_then(|slot| *slot)
            else {
                continue;
            };
            let Some(space_gid) = el_id_to_gid.get(&el_id) else {
                continue;
            };
            let tag = &room.tag;
            let type_gid =
                crate::revit_global_ids::sub_element_global_id(space_gid, super::INSTANCE_AS_TYPE)
                    .filter(|global_id| used_gids.insert(global_id.clone()))
                    .unwrap_or_else(|| gid(&["space-type", tag]));
            let type_el_id = self.id();
            self.emit_entity(
                type_el_id,
                format!(
                    "IFCSPACETYPE('{type_gid}',#{owner_hist},'{}',$,$,$,$,'{}',$,.NOTDEFINED.,$)",
                    escape(&room.name),
                    escape(tag),
                ),
            );
            let rel_id = self.id();
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELDEFINESBYTYPE('{}',#{owner_hist},$,$,(#{el_id}),#{type_el_id})",
                    stable_guid(&type_gid, &["defines-by-type", &type_gid]),
                ),
            );
        }

        // RE-539: the grids of each storey, in its plane.
        let mut grids_on: HashMap<usize, usize> = HashMap::new();
        for entity in &model.entities {
            let super::entities::IfcEntity::Grid {
                storey,
                name,
                axes,
                global_id_key,
            } = entity
            else {
                continue;
            };
            let (Some(level), true) = (
                storeys.get(*storey),
                matches!(axes.len(), 2 | 3) && axes.iter().all(|set| !set.is_empty()),
            ) else {
                continue;
            };
            let storey_gid = &storey_gids[*storey];
            let nth = grids_on.entry(*storey).or_default();
            let own_gid = gid(&["grid", storey_gid, &nth.to_string()]);
            *nth += 1;
            let grid_gid = global_id_key
                .as_ref()
                .filter(|_| model.global_ids.storeys.contains_key(storey))
                .map(|key| {
                    crate::revit_global_ids::hashed_global_id(&format!(
                        "IfcGrid:{name}:{key}:{storey_gid}"
                    ))
                })
                .filter(|global_id| used_gids.insert(global_id.clone()))
                .unwrap_or(own_gid);
            let point = self.id();
            self.emit_entity(
                point,
                format!(
                    "IFCCARTESIANPOINT((0.,0.,{:.6}))",
                    level.elevation_feet * 0.3048
                ),
            );
            let position = self.id();
            self.emit_entity(position, format!("IFCAXIS2PLACEMENT3D(#{point},$,$)"));
            let placement = self.id();
            self.emit_entity(
                placement,
                format!(
                    "IFCLOCALPLACEMENT(#{},#{position})",
                    storey_placements[*storey]
                ),
            );
            let mut curve_sets = Vec::new();
            let mut sets = Vec::new();
            for set in axes {
                let mut ids = Vec::new();
                for axis in set {
                    let mut points = vec![axis.start_feet.into(), axis.end_feet.into()];
                    let mut segment = super::entities::CurveSegment::Line([0, 1]);
                    if let Some(through) = axis.through_feet {
                        points.insert(1, through.into());
                        segment = super::entities::CurveSegment::Arc([0, 1, 2]);
                    }
                    let curve = self.emit_indexed_poly_curve(&points, &[segment]);
                    let axis_id = self.id();
                    self.emit_entity(
                        axis_id,
                        format!(
                            "IFCGRIDAXIS({},#{curve},.{}.)",
                            quoted_or_dollar(&escape(&axis.name)),
                            if axis.same_sense { "T" } else { "F" },
                        ),
                    );
                    ids.push(format!("#{axis_id}"));
                    let curve_set = self.id();
                    self.emit_entity(curve_set, format!("IFCGEOMETRICCURVESET((#{curve}))"));
                    curve_sets.push(format!("#{curve_set}"));
                }
                sets.push(format!("({})", ids.join(",")));
            }
            sets.resize(3, "$".into());
            let representation = self.id();
            self.emit_entity(
                representation,
                format!(
                    "IFCSHAPEREPRESENTATION(#{geom_ctx},'FootPrint','GeometricCurveSet',({}))",
                    curve_sets.join(",")
                ),
            );
            let shape = self.id();
            self.emit_entity(
                shape,
                format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{representation}))"),
            );
            let grid = self.id();
            self.emit_entity(
                grid,
                format!(
                    "IFCGRID('{grid_gid}',#{owner_hist},'{}',$,$,#{placement},#{shape},{},$)",
                    escape(name),
                    sets.join(","),
                ),
            );
            per_storey_elements[*storey].push(grid);
        }

        let in_storeys = per_storey_elements.iter().enumerate().map(|(index, ids)| {
            let storey_gid = &storey_gids[index];
            let container_gid = stable_guid(storey_gid, &["contains", storey_gid]);
            (storey_ids[index], container_gid, ids)
        });
        let elsewhere = [
            (
                building_id,
                stable_guid(&building_gid, &["contains", "building"]),
                &unplaced_elements,
            ),
            (
                site_id,
                stable_guid(&site_gid, &["contains", "site"]),
                &site_elements,
            ),
        ];
        for (target_storey, container_gid, element_ids) in in_storeys.chain(elsewhere) {
            if element_ids.is_empty() {
                continue;
            }
            let rel_id = self.id();
            let refs_list = element_ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE('{container_gid}',#{owner_hist},$,$,({refs_list}),#{target_storey})",
                ),
            );
        }
        for (idx, space_ids) in per_storey_spaces
            .iter()
            .enumerate()
            .map(|(idx, ids)| (Some(idx), ids))
            .chain(std::iter::once((None, &unplaced_spaces)))
        {
            if space_ids.is_empty() {
                continue;
            }
            let (parent, rel_gid) = match idx {
                Some(index) => (
                    storey_ids[index],
                    stable_guid(&storey_gids[index], &["aggregates", &storey_gids[index]]),
                ),
                None => (
                    building_id,
                    stable_guid(&building_gid, &["aggregates", "building", "spaces"]),
                ),
            };
            let rel_id = self.id();
            let refs_list = space_ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            self.emit_entity(
                rel_id,
                format!("IFCRELAGGREGATES('{rel_gid}',#{owner_hist},$,$,#{parent},({refs_list}))"),
            );
        }
        // B63: each space's furniture, fixtures and equipment.
        for (space, element_ids) in &per_space_elements {
            let Some(space_id) = entity_index_to_el_id.get(*space).and_then(|slot| *slot) else {
                continue;
            };
            let container_gid = stable_guid(
                el_id_to_gid[&space_id],
                &["contains", el_id_to_gid[&space_id]],
            );
            let refs_list = element_ids
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",");
            let rel_id = self.id();
            self.emit_entity(
                rel_id,
                format!(
                    "IFCRELCONTAINEDINSPATIALSTRUCTURE('{container_gid}',#{owner_hist},$,$,({refs_list}),#{space_id})",
                ),
            );
        }
        self.emit_line("ENDSEC;");
    }

    fn finish(self) -> String {
        let mut out = self.out;
        out.push_str("END-ISO-10303-21;\n");
        out
    }

    fn finish_to_sink(mut self) -> std::io::Result<u64> {
        self.out.push_str("END-ISO-10303-21;\n");
        self.spill();
        let written = match self.sink {
            Some(Sink {
                error: Some(error), ..
            }) => return Err(error),
            Some(Sink { written, .. }) => written,
            None => 0,
        };
        match self.non_finite {
            Some(id) => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "entity #{id} holds a number that is not finite (NaN or infinity), which an IFC file cannot hold"
                ),
            )),
            None => Ok(written),
        }
    }
}

/// Push `n` in base 10 onto `out` without going through `core::fmt`.
fn push_u32(out: &mut String, mut n: u32) {
    let mut buf = [0u8; 10];
    let mut pos = buf.len();
    loop {
        pos -= 1;
        buf[pos] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if let Ok(s) = std::str::from_utf8(&buf[pos..]) {
        out.push_str(s);
    }
}

/// Two hashes of an entity's text, by which [`StepWriter::shared`] knows it again.
fn text_key(text: &str) -> [u64; 2] {
    [0_u8, 1].map(|seed| {
        let mut hasher = DefaultHasher::new();
        (seed, text).hash(&mut hasher);
        hasher.finish()
    })
}

/// Push `v` formatted as `{v:.6}` onto `out`, taking a fast integer path when
/// `v` is finite, within ±100 km, and safely away from a halfway tie so `f64`
/// scaling error cannot change the last digit; falls back to `write!("{v:.6}")`
/// otherwise so output is bit-for-bit identical to `std`.
pub(super) fn push_f64_6(out: &mut String, v: f64) {
    let abs = v.abs();
    if abs < 100_000.0 {
        let scaled = abs * 1_000_000.0;
        let frac = scaled - scaled.floor();
        if (frac - 0.5).abs() > 1e-3 {
            let rounded = scaled.round() as u64;
            if v.is_sign_negative() {
                out.push('-');
            }
            push_u32(out, (rounded / 1_000_000) as u32);
            let mut frac_buf = [b'0'; 7];
            frac_buf[0] = b'.';
            let mut f = (rounded % 1_000_000) as u32;
            for slot in frac_buf[1..].iter_mut().rev() {
                *slot = b'0' + (f % 10) as u8;
                f /= 10;
            }
            if let Ok(s) = std::str::from_utf8(&frac_buf) {
                out.push_str(s);
            }
            return;
        }
    }
    let _ = write!(out, "{v:.6}");
}

/// Whether `body`, an entity's attribute list, holds a number formatted from
/// a non-finite `f64` (`NaN`, `inf`, `-inf`). ISO 10303-21's REAL has no such
/// form, and IfcOpenShell refuses the file. Text inside a STEP string literal
/// (single quotes, a quote doubled within) is skipped, so a name that reads
/// `NaN` is not one.
fn holds_non_finite(body: &str) -> bool {
    // Nearly every entity has neither word, which is told sooner than its tokens are.
    if !body.contains("NaN") && !body.contains("inf") {
        return false;
    }
    let bad = |token: &str| matches!(token, "NaN" | "inf" | "-inf" | "+inf");
    let mut in_string = false;
    let mut start: Option<usize> = None;
    for (at, byte) in body.bytes().enumerate() {
        if in_string {
            // A doubled quote ends the literal and opens it again at once.
            in_string = byte != b'\'';
            continue;
        }
        match byte {
            b'\'' | b'(' | b')' | b',' | b' ' => {
                if start.take().is_some_and(|from| bad(&body[from..at])) {
                    return true;
                }
                in_string = byte == b'\'';
            }
            _ => {
                if start.is_none() {
                    start = Some(at);
                }
            }
        }
    }
    start.is_some_and(|from| bad(&body[from..]))
}

/// A material's transparency as Revit's export writes it, in whole percent: its value times
/// 100 in single precision, the fraction dropped (RE-547).
fn whole_percent(transparency: f64) -> f64 {
    f64::from((transparency as f32 * 100.0).trunc()) / 100.0
}

/// STEP-style string escape per ISO-10303-21:
///
/// - Literal apostrophe → `''` (doubled).
/// - Literal backslash → `\\`.
/// - ASCII printable (0x20–0x7E) → pass through.
/// - ASCII control (0x00–0x1F, 0x7F) → `\X\<HH>` (2-hex-digit byte).
/// - Non-ASCII code points:
///   - BMP (≤ U+FFFF): `\X2\<HHHH>\X0\`
///   - Supplementary plane (> U+FFFF): `\X4\<HHHHHHHH>\X0\`
///
/// Previous implementation replaced non-ASCII with underscore, which
/// silently mangled accented project names, CJK text, and any Unicode
/// symbols in Revit metadata. Real RVT files routinely have
/// non-ASCII in title, path, and taxonomy strings; this escape
/// preserves them round-trip per the STEP spec.
///
/// Two consecutive non-ASCII chars produce separate `\X2\<HHHH>\X0\`
/// sequences rather than a concatenated run. The spec allows either
/// form; separate sequences keep the encoder stateless and the
/// output diff-friendly.
pub(crate) fn escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            c if c.is_ascii() => {
                // ASCII control byte.
                out.push_str(&format!("\\X\\{:02X}", c as u32));
            }
            c if (c as u32) <= 0xFFFF => {
                // BMP non-ASCII.
                out.push_str(&format!("\\X2\\{:04X}\\X0\\", c as u32));
            }
            c => {
                // Supplementary plane (emoji, rare scripts).
                out.push_str(&format!("\\X4\\{:08X}\\X0\\", c as u32));
            }
        }
    }
    out
}

fn quoted_or_dollar(s: &str) -> String {
    if s.is_empty() {
        "$".into()
    } else {
        format!("'{s}'")
    }
}

fn iso_timestamp_from(secs: i64) -> String {
    // Format a Unix epoch as ISO 8601. Avoids chrono to stay
    // dep-lean. Pure function — deterministic given its input.
    let (y, m, d, hh, mm, ss) = epoch_to_ymdhms(secs);
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}")
}

/// Wall-clock Unix seconds for the header stamps. `std::time::SystemTime`
/// panics on `wasm32-unknown-unknown` ("time not implemented on this
/// platform"), which made the browser viewer's Export IFC fail on every
/// click; the wasm build reads the JavaScript host clock instead.
fn unix_seconds() -> i64 {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    {
        (js_sys::Date::now() / 1000.0) as i64
    }
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

/// Gregorian breakdown without chrono. Good from 1970 through 2400.
fn epoch_to_ymdhms(secs: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let remainder = secs.rem_euclid(86_400) as u32;
    let hh = remainder / 3600;
    let mm = (remainder % 3600) / 60;
    let ss = remainder % 60;

    // Days since 1970-01-01 → Gregorian date. Algorithm from Howard
    // Hinnant's date.h (public domain).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (y, m, d, hh, mm, ss)
}

/// The GlobalId of an entity Revit gives none (#400): SHA-256 over a fixed
/// namespace, `seed` and `key` (the entity's role and the identities it
/// derives from), as an RFC 9562 version-8 UUID in IFC's 22-character form.
/// `seed` is the GlobalId the writer gives the entity this one belongs to (for
/// an element's further piece, the element's Revit GlobalId, #1840), or the
/// document's identity where it belongs to none (#1854). It depends on
/// nothing about the entity's position in the file, so it survives changes
/// elsewhere in the model, and the namespace keeps it apart from GlobalIds
/// other tools derive.
fn stable_guid(seed: &str, key: &[&str]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(b"rvt-rs ifc GlobalId v1\0");
    hasher.update(seed.as_bytes());
    for part in key {
        hasher.update([0x1f]);
        hasher.update(part.as_bytes());
    }
    let digest = hasher.finalize();
    let mut value = [0u8; 16];
    value.copy_from_slice(&digest[..16]);
    value[6] = (value[6] & 0x0f) | 0x80;
    value[8] = (value[8] & 0x3f) | 0x80;
    crate::revit_global_ids::compress_ifc_guid(value)
}

// Tracker: B63.
/// The elements a space contains, by their entity index: each maps to its
/// space's, and is left out of its storey's containment.
fn elements_in_spaces(model: &IfcModel) -> HashMap<usize, usize> {
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            super::entities::IfcEntity::SpaceContainment { space, elements } => {
                Some(elements.iter().map(move |element| (*element, *space)))
            }
            _ => None,
        })
        .flatten()
        .collect()
}

/// Where [`write_step`] puts a building element in the spatial structure,
/// by [`placements`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Placement {
    /// Not written as an element: a further piece of an element of separate
    /// loops, written as an item of the body of the element that owns it
    /// (#823).
    Folded,
    /// The opening of a door or window that draws no geometry. It voids its
    /// host (an index into `IfcModel::entities`) and is contained nowhere.
    #[non_exhaustive]
    Opening {
        /// The host, an index into `IfcModel::entities`.
        host: usize,
    },
    /// Contained in a space (an index into `IfcModel::entities`).
    InSpace(usize),
    /// A part of an aggregate (#323): it reaches the spatial structure
    /// through its whole (an index into `IfcModel::entities`).
    PartOf(usize),
    /// Contained in a storey (an index into `IfcModel::building_storeys`), or,
    /// for a space, aggregated under it.
    OnStorey(usize),
    /// Contained in the building, or, for a space, aggregated under it: no
    /// storey reached it.
    InBuilding,
    /// Not written as an element: a surface of the ground, which is part of the body of the
    /// `IfcSite` (RE-643).
    InSite,
}

impl Placement {
    /// Whether the file has an element of its own for it.
    pub fn is_element(self) -> bool {
        !matches!(self, Self::Folded | Self::InSite)
    }
}

/// Where [`write_step`] puts each entity of `model` in the spatial structure,
/// by index into `model.entities`; `None` for an entity that is not a
/// building element. The writer writes with exactly this, so a reader that
/// wants an element's storey or whether it is written at all asks here.
pub fn placements(model: &IfcModel) -> Vec<Option<Placement>> {
    let (_, folded) = fold_body_pieces(model);
    let in_spaces = elements_in_spaces(model);
    let wholes = aggregate_wholes(&model.entities);
    let in_site: HashSet<usize> = super::site_ground::surfaces(model)
        .iter()
        .copied()
        .collect();
    model
        .entities
        .iter()
        .enumerate()
        .map(|(index, entity)| {
            let super::entities::IfcEntity::BuildingElement {
                ifc_type,
                storey_index,
                host_element_index,
                ..
            } = entity
            else {
                return None;
            };
            if folded.contains(&index) {
                return Some(Placement::Folded);
            }
            if in_site.contains(&index) {
                return Some(Placement::InSite);
            }
            // An out-of-range index is a caller bug; treat it as unbound
            // rather than silently dropping the element or pinning it to an
            // unrelated storey.
            let storey = storey_index.filter(|storey| *storey < model.building_storeys.len());
            let on_storey = || storey.map_or(Placement::InBuilding, Placement::OnStorey);
            let is_space = ifc_type.eq_ignore_ascii_case("IFCSPACE");
            // RE-84: an opening standing for a door or window that draws no
            // geometry voids its host and fills nothing. Like every opening
            // it lives through that relation, not in a storey.
            if let (true, Some(host)) = (
                ifc_type.eq_ignore_ascii_case("IFCOPENINGELEMENT"),
                host_element_index,
            ) {
                Some(Placement::Opening { host: *host })
            } else if let Some(&space) = in_spaces.get(&index) {
                Some(Placement::InSpace(space))
            } else if is_space {
                Some(on_storey())
            } else if let Some(&whole) = wholes.get(&index) {
                Some(Placement::PartOf(whole))
            } else {
                Some(on_storey())
            }
        })
        .collect()
}

/// The storey of the entity at `index` as [`write_step`] puts it, an index
/// into `IfcModel::building_storeys`, by the `placements` of its model: the
/// storey it is contained in, that of the space that contains it, that of the
/// whole it is a part of, or that of the host an opening cuts. `None` where it
/// is in the building only, or is not written.
pub fn storey_of(placements: &[Option<Placement>], index: usize) -> Option<usize> {
    let mut at = index;
    // A chain of spaces, wholes and hosts is short; a cycle ends the walk.
    for _ in 0..16 {
        match (*placements.get(at)?)? {
            Placement::OnStorey(storey) => return Some(storey),
            Placement::InBuilding | Placement::Folded | Placement::InSite => return None,
            Placement::InSpace(next)
            | Placement::PartOf(next)
            | Placement::Opening { host: next } => {
                at = next;
            }
        }
    }
    None
}

/// The whole of every part of an aggregate whose whole is a building element
/// (#323): the part reaches the spatial structure through that whole. A part
/// of several wholes has the first.
pub(super) fn aggregate_wholes(entities: &[super::entities::IfcEntity]) -> BTreeMap<usize, usize> {
    let is_building_element = |index: usize| {
        matches!(
            entities.get(index),
            Some(super::entities::IfcEntity::BuildingElement { .. })
        )
    };
    let mut wholes = BTreeMap::new();
    for entity in entities {
        let super::entities::IfcEntity::Aggregate { whole, parts } = entity else {
            continue;
        };
        if !is_building_element(*whole) {
            continue;
        }
        for part in parts {
            if *part != *whole && is_building_element(*part) {
                wholes.entry(*part).or_insert(*whole);
            }
        }
    }
    wholes
}

/// The parts of every aggregate whose whole is a building element (#323):
/// they reach the spatial structure through that whole.
pub(super) fn aggregate_parts_of_elements(model: &IfcModel) -> std::collections::BTreeSet<usize> {
    aggregate_wholes(&model.entities).into_keys().collect()
}

/// #823: the further pieces of an element written as items of its body,
/// by their owner, and every piece folded so: where the element and the
/// piece are both plain extrusions, or neither has geometry.
type PieceBodies<'a> = BTreeMap<usize, Vec<&'a Extrusion>>;

fn fold_body_pieces(model: &IfcModel) -> (PieceBodies<'_>, std::collections::BTreeSet<usize>) {
    let plain_body = |index: usize| match model.entities.get(index) {
        Some(super::entities::IfcEntity::BuildingElement {
            extrusion,
            solid_shape: None,
            representation_map_index: None,
            ..
        }) => Some(extrusion.as_ref()),
        _ => None,
    };
    let mut piece_bodies: BTreeMap<usize, Vec<&Extrusion>> = BTreeMap::new();
    let mut folded = std::collections::BTreeSet::new();
    for (owner, pieces) in &model.body_pieces {
        let Some(owner_body) = plain_body(*owner) else {
            continue;
        };
        for piece in pieces {
            match (owner_body, plain_body(*piece)) {
                (Some(_), Some(Some(body))) => {
                    piece_bodies.entry(*owner).or_default().push(body);
                    folded.insert(*piece);
                }
                (None, Some(None)) => {
                    folded.insert(*piece);
                }
                _ => {}
            }
        }
    }
    (piece_bodies, folded)
}

/// Whether every storey of `model` contains an element: an element written
/// in its own `IfcRelContainedInSpatialStructure` with that storey, as the
/// writer places it (`placements`: not a space, a hosted opening, a body
/// piece written as an item of its owner, a part of an aggregate or an
/// element a space contains). Revit's exporter up to IFC 26.0 counts the
/// storeys that contain an element as `NumberOfStoreys`, and from 26.1 every
/// storey, so the two agree only here (RE-263; the maintainer, 2026-10-29).
pub(crate) fn every_storey_holds_an_element(model: &IfcModel) -> bool {
    let mut holding = vec![false; model.building_storeys.len()];
    for (entity, placement) in model.entities.iter().zip(placements(model)) {
        let super::entities::IfcEntity::BuildingElement { ifc_type, .. } = entity else {
            continue;
        };
        match placement {
            Some(Placement::OnStorey(storey)) if !ifc_type.eq_ignore_ascii_case("IFCSPACE") => {
                holding[storey] = true;
            }
            _ => {}
        }
    }
    holding.iter().all(|held| *held)
}

// The pure-helper exception to the ban on unit tests: `holds_non_finite` reads
// no file, and these are the ways it can be wrong, written before it.
#[cfg(test)]
mod tests {
    use super::holds_non_finite;

    #[test]
    fn a_nan_attribute_is_found() {
        assert!(holds_non_finite(
            "IFCCARTESIANPOINT((0.000000,NaN,1.000000))"
        ));
    }

    #[test]
    fn an_infinity_of_either_sign_is_found() {
        assert!(holds_non_finite("IFCCARTESIANPOINT((inf,0.,0.))"));
        assert!(holds_non_finite("IFCCARTESIANPOINT((0.,-inf,0.))"));
    }

    #[test]
    fn a_typed_value_holding_infinity_is_found() {
        assert!(holds_non_finite(
            "IFCPROPERTYSINGLEVALUE('Width',$,IFCLENGTHMEASURE(inf),$)"
        ));
    }

    #[test]
    fn the_last_attribute_with_no_delimiter_after_it_is_read() {
        assert!(holds_non_finite("NaN"));
    }

    #[test]
    fn a_name_that_reads_nan_is_not_a_number() {
        assert!(!holds_non_finite(
            "IFCWALL('2a',#5,'NaN',$,'inf wall',#7,#8,'1')"
        ));
    }

    #[test]
    fn a_doubled_quote_keeps_the_literal_open() {
        assert!(!holds_non_finite("IFCWALL('2a',#5,'it''s NaN',$)"));
        assert!(holds_non_finite("IFCWALL('2a',#5,'it''s',NaN)"));
    }

    #[test]
    fn enumerations_and_finite_numbers_are_not_flagged() {
        assert!(!holds_non_finite(
            "IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.),IFCREAL(1.000000),#12,$,*,.INFORMATION."
        ));
        assert!(!holds_non_finite(""));
    }
}
