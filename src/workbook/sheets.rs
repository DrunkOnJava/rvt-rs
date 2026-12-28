//! What the workbook's sheets hold.
//!
//! The columns of a sheet are known only when its last element has been read.
//! So a row keeps its values by the number of their column, in the order the
//! columns were first met, and the sheet puts the columns in order at the end.

use super::schedules::{self, Outcome};
use super::{Book, Cell, Column, Format, Sheet, WorkbookOptions};
use crate::RevitFile;
use crate::builtin_parameter_names::{self, Kind as BuiltIn};
use crate::ifc::IfcModel;
use crate::ifc::entities::{IfcEntity, PropertySet, PropertyValue};
use crate::ifc::export_content::{
    FAMILY_NAME_PROPERTY, ROOM_NAME_PROPERTY, ROOM_NUMBER_PROPERTY, SPACE_KIND_PROPERTY,
    TYPE_NAME_PROPERTY,
};
use crate::ifc::schedule_csv::{LengthUnit, MaterialNames, room_rows};
use crate::ifc::step_writer::{placements, storey_of};
use crate::native_element_parameters::{self, ElementParameter, ElementParameters, ParameterLevel};
use crate::parse_mode::{Diagnostics, Warning};
use std::collections::{BTreeMap, BTreeSet};

/// The most rows a sheet gets. Excel's own limit, 1,048,576, counts the
/// headings too.
const MAX_ROWS: usize = 1_000_000;
const FOOT: f64 = 0.3048;
const POUND: f64 = 0.45359237;
/// The parameter that repeats the name of an element's type.
const TYPE_NAME: i64 = -1_002_001;

/// The classes the export writes, as IFC spells them, and what their sheets
/// are called, in the order of the sheets. A class that isn't here comes after
/// them, under its own name.
const KINDS: &[(&str, &str)] = &[
    ("IfcSpace", "Rooms and spaces"),
    ("IfcWall", "Walls"),
    ("IfcCurtainWall", "Curtain walls"),
    ("IfcPlate", "Panels"),
    ("IfcMember", "Mullions and members"),
    ("IfcDoor", "Doors"),
    ("IfcWindow", "Windows"),
    ("IfcSlab", "Floors and slabs"),
    ("IfcRoof", "Roofs"),
    ("IfcCovering", "Ceilings and coverings"),
    ("IfcStair", "Stairs"),
    ("IfcStairFlight", "Stair flights"),
    ("IfcRamp", "Ramps"),
    ("IfcRampFlight", "Ramp flights"),
    ("IfcRailing", "Railings"),
    ("IfcColumn", "Columns"),
    ("IfcBeam", "Beams"),
    ("IfcFooting", "Foundations"),
    ("IfcReinforcingBar", "Reinforcing bars"),
    ("IfcElementAssembly", "Assemblies"),
    ("IfcFurniture", "Furniture"),
    ("IfcSystemFurnitureElement", "System furniture"),
    ("IfcSanitaryTerminal", "Sanitary fixtures"),
    ("IfcWasteTerminal", "Waste terminals"),
    ("IfcPipeSegment", "Pipes"),
    ("IfcPipeFitting", "Pipe fittings"),
    ("IfcValve", "Valves"),
    ("IfcFireSuppressionTerminal", "Sprinklers"),
    ("IfcDuctSegment", "Ducts"),
    ("IfcDuctFitting", "Duct fittings"),
    ("IfcAirTerminal", "Air terminals"),
    ("IfcFlowTerminal", "Fixtures and equipment"),
    ("IfcLightFixture", "Lighting fixtures"),
    ("IfcElectricAppliance", "Electric appliances"),
    ("IfcSwitchingDevice", "Switches"),
    ("IfcController", "Controllers"),
    ("IfcAlarm", "Alarms"),
    ("IfcAudioVisualAppliance", "Audio-visual appliances"),
    ("IfcCableCarrierSegment", "Conduits and cable trays"),
    ("IfcCableCarrierFitting", "Conduit and tray fittings"),
    ("IfcMedicalDevice", "Medical devices"),
    ("IfcTransportElement", "Lifts and transport"),
    ("IfcShadingDevice", "Shading devices"),
    ("IfcSolarDevice", "Solar devices"),
    ("IfcGeographicElement", "Site and planting"),
    ("IfcBuildingElementProxy", "Other elements"),
];

/// What the numbers of a column measure, and so what its heading says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Measure {
    /// Text, a flag, a count or a number without a unit.
    Plain,
    Length,
    Area,
    Volume,
    Angle,
    /// Numbers in this unit, whatever the lengths are in.
    In(&'static str),
    /// Numbers as Revit keeps them, in a unit that isn't known here.
    Internal,
}

/// A column that the elements of a sheet bring with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Key<'a> {
    /// Of a `Qto_` set.
    Quantity(&'a str, Measure),
    /// A Revit parameter. Each family defines its own, so those of one caption
    /// are one column. An element that has several of a caption by itself has
    /// one for each, `nth` counting them.
    Parameter {
        of_type: bool,
        caption: &'a str,
        nth: usize,
        measure: Measure,
    },
    /// Of a `Pset_` set.
    Property(&'a str, Measure),
}

/// The columns met so far, each with its number.
#[derive(Default)]
struct Columns<'a> {
    keys: Vec<Key<'a>>,
    numbers: BTreeMap<Key<'a>, usize>,
}

impl<'a> Columns<'a> {
    fn number(&mut self, key: Key<'a>) -> usize {
        let next = self.keys.len();
        let number = *self.numbers.entry(key).or_insert(next);
        if number == next {
            self.keys.push(key);
        }
        number
    }
}

/// One element.
struct Row<'a> {
    elevation: f64,
    id: Option<i64>,
    name: &'a str,
    family: Option<&'a str>,
    type_name: Option<&'a str>,
    room_number: Option<&'a str>,
    room_name: Option<&'a str>,
    room_kind: Option<&'a str>,
    room_square_feet: Option<f64>,
    level: Option<&'a str>,
    material: String,
    values: BTreeMap<usize, Cell>,
}

/// The elements of one class.
#[derive(Default)]
struct Kind<'a> {
    columns: Columns<'a>,
    rows: Vec<Row<'a>>,
}

pub(super) fn book(
    file: &mut RevitFile,
    model: &IfcModel,
    options: &WorkbookOptions,
    diagnostics: &mut Diagnostics,
) -> Book {
    let unit = options.unit.unwrap_or_else(|| project_unit(file));
    let mut ids: BTreeSet<u64> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement { type_guid, .. } => type_guid.as_deref()?.parse().ok(),
            _ => None,
        })
        .collect();
    let schedules = schedules::Saved::read(file).unwrap_or_else(|error| {
        diagnostics.warn(Warning::new(
            "saved-schedules-unread",
            format!("saved schedules not read: {error:#}"),
        ));
        schedules::Saved::default()
    });
    // One read of the file for the elements of both.
    ids.extend(schedules.ids());
    let saved = match native_element_parameters::read(file, &ids) {
        Ok(read) => Some(read),
        Err(error) => {
            diagnostics.warn(Warning::new(
                "saved-parameters-unread",
                format!("saved parameters not read: {error:#}"),
            ));
            None
        }
    };
    let nothing = ElementParameters::default();
    let values = saved.as_ref().unwrap_or(&nothing);
    let mut unnamed = BTreeSet::new();
    let kinds = kinds(model, values, unit, &mut unnamed);

    let mut sheets = vec![Sheet::default()];
    let mut overview = Vec::new();
    let mut left_out = Vec::new();
    let names = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                type_guid: Some(id),
                property_set: Some(set),
                ..
            } => Some((
                id.parse().ok()?,
                (
                    text_of(set, FAMILY_NAME_PROPERTY)?,
                    text_of(set, TYPE_NAME_PROPERTY)?,
                ),
            )),
            _ => None,
        })
        .collect();
    for outcome in schedules.outcomes(values, &names, unit) {
        match outcome {
            Outcome::Written(sheet) => {
                overview.push(vec![
                    Cell::Link {
                        text: sheet.name.clone(),
                        sheet: sheets.len(),
                    },
                    count(sheet.rows.len()),
                    Cell::Text("Schedule".into()),
                ]);
                sheets.push(sheet);
            }
            Outcome::LeftOut { name, why } => left_out.push(vec![
                Cell::Text(name),
                Cell::Empty,
                Cell::Text(format!("Schedule, left out: {why}")),
            ]),
        }
    }
    for (class, name, mut kind) in in_order(kinds) {
        kind.rows.sort_by(|a, b| {
            a.elevation
                .total_cmp(&b.elevation)
                .then_with(|| a.room_number.cmp(&b.room_number))
                .then_with(|| a.family.cmp(&b.family))
                .then_with(|| a.type_name.cmp(&b.type_name))
                .then_with(|| a.id.cmp(&b.id))
        });
        for rows in kind.rows.chunks(MAX_ROWS) {
            overview.push(vec![
                Cell::Link {
                    text: name.clone(),
                    sheet: sheets.len(),
                },
                count(rows.len()),
                Cell::Text(class.clone()),
            ]);
            sheets.push(sheet(&name, &kind.columns, rows, unit));
        }
    }
    overview.append(&mut left_out);
    if let Some(first) = sheets.first_mut() {
        *first = Sheet {
            name: "Overview".into(),
            title: Some(title(model, options)),
            notes: notes(model, unit, saved.as_ref(), unnamed.len()),
            columns: vec![
                column("Sheet", Format::General),
                column("Rows", Format::Id),
                column("What it is", Format::General),
            ],
            frozen_columns: 0,
            rows: overview,
        };
    }
    Book { sheets }
}

/// The unit the project shows lengths in: feet for feet and inches in any
/// form, metres for everything else and where it isn't known.
fn project_unit(file: &mut RevitFile) -> LengthUnit {
    let units = file.project_units();
    let shown = match units.as_ref() {
        Ok(Some(units)) => units.unit_of("autodesk.spec.aec:length"),
        _ => None,
    };
    let feet = shown.is_some_and(|shown| {
        let unit = shown.unit.to_ascii_lowercase();
        unit.contains("feet") || unit.contains("foot") || unit.contains("inch")
    });
    if feet {
        LengthUnit::Feet
    } else {
        LengthUnit::Metres
    }
}

/// Every element the export writes, by its class.
fn kinds<'a>(
    model: &'a IfcModel,
    saved: &'a ElementParameters,
    unit: LengthUnit,
    unnamed: &mut BTreeSet<i64>,
) -> BTreeMap<String, Kind<'a>> {
    let mut further: BTreeMap<usize, Vec<&PropertySet>> = BTreeMap::new();
    for entity in &model.entities {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            further.entry(*element).or_default().push(set);
        }
    }
    let placements = placements(model);
    let materials = MaterialNames::new(model);
    let mut areas: BTreeMap<usize, f64> = BTreeMap::new();
    for room in room_rows(model) {
        areas.extend(room.area_square_feet.map(|area| (room.entity_index, area)));
    }
    let mut kinds: BTreeMap<String, Kind<'a>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            property_set,
            material_index,
            material_layer_set_index,
            material_profile_set_index,
            ..
        } = entity
        else {
            continue;
        };
        if placements
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|placement| !placement.is_element())
        {
            continue;
        }
        let tag = type_guid.as_deref();
        let own = |name: &str| property_set.as_ref().and_then(|set| text_of(set, name));
        let storey = storey_of(&placements, index).and_then(|at| model.building_storeys.get(at));
        let kind = kinds.entry(ifc_type.to_ascii_uppercase()).or_default();
        let mut row = Row {
            elevation: storey.map_or(f64::INFINITY, |storey| storey.elevation_feet),
            id: tag.and_then(|tag| tag.parse().ok()),
            name,
            family: own(FAMILY_NAME_PROPERTY),
            type_name: own(TYPE_NAME_PROPERTY),
            room_number: own(ROOM_NUMBER_PROPERTY),
            room_name: own(ROOM_NAME_PROPERTY),
            room_kind: own(SPACE_KIND_PROPERTY),
            room_square_feet: areas.get(&index).copied(),
            level: storey.map(|storey| storey.name.as_str()),
            material: material_layer_set_index
                .and_then(|set| layers(model, set))
                .unwrap_or_else(|| {
                    materials.of(
                        index,
                        ifc_type,
                        *material_index,
                        *material_layer_set_index,
                        *material_profile_set_index,
                    )
                }),
            values: BTreeMap::new(),
        };
        let sets = further.get(&index).into_iter().flatten().copied();
        for set in property_set.iter().chain(sets) {
            add_set(&mut row, &mut kind.columns, set, unit);
        }
        let parameters = tag
            .and_then(|tag| tag.parse::<u64>().ok())
            .and_then(|id| saved.elements.get(&id));
        let mut met: BTreeMap<(bool, &str, Measure), usize> = BTreeMap::new();
        for parameter in parameters.into_iter().flatten() {
            if parameter.parameter_id == TYPE_NAME && row.type_name.is_some() {
                continue;
            }
            let Some(caption) = parameter.name.as_deref().filter(|name| !name.is_empty()) else {
                unnamed.insert(parameter.parameter_id);
                continue;
            };
            let (cell, measure) = parameter_cell(parameter, unit);
            if cell != Cell::Empty {
                let of_type = parameter.level == ParameterLevel::Type;
                let nth = met.entry((of_type, caption, measure)).or_default();
                let number = kind.columns.number(Key::Parameter {
                    of_type,
                    caption,
                    nth: *nth,
                    measure,
                });
                *nth += 1;
                row.values.entry(number).or_insert(cell);
            }
        }
        kind.rows.push(row);
    }
    kinds
}

/// What the layers of a wall, floor or roof are made of, each material once.
fn layers(model: &IfcModel, set: usize) -> Option<String> {
    let mut names: Vec<&str> = Vec::new();
    for layer in &model.material_layer_sets.get(set)?.layers {
        let name = model.materials.get(layer.material_index?)?.name.as_str();
        if !names.contains(&name) {
            names.push(name);
        }
    }
    (!names.is_empty()).then(|| names.join("; "))
}

/// The text of a set's property, where it has one that isn't empty.
fn text_of<'a>(set: &'a PropertySet, name: &str) -> Option<&'a str> {
    let property = set
        .properties
        .iter()
        .find(|property| property.name == name)?;
    match &property.value {
        PropertyValue::Text(text) if !text.is_empty() => Some(text),
        _ => None,
    }
}

/// The quantities and standard properties of `set`. A set with another name
/// is a note of rvt-rs about how it read the element, and stays out.
fn add_set<'a>(
    row: &mut Row<'a>,
    columns: &mut Columns<'a>,
    set: &'a PropertySet,
    unit: LengthUnit,
) {
    let quantities = set.name.starts_with("Qto_");
    if !quantities && !set.name.starts_with("Pset_") {
        return;
    }
    for property in &set.properties {
        // `Reference` repeats the type's name.
        if property.name == "Reference" {
            continue;
        }
        let (cell, measure) = property_cell(&property.value, unit);
        if cell == Cell::Empty {
            continue;
        }
        let number = columns.number(if quantities {
            Key::Quantity(&property.name, measure)
        } else {
            Key::Property(&property.name, measure)
        });
        row.values.entry(number).or_insert(cell);
    }
}

/// The kinds in the order of their sheets, each with its class as IFC spells
/// it and the name of its sheet.
fn in_order(mut kinds: BTreeMap<String, Kind<'_>>) -> Vec<(String, String, Kind<'_>)> {
    let mut out = Vec::with_capacity(kinds.len());
    for (class, name) in KINDS {
        if let Some(kind) = kinds.remove(&class.to_ascii_uppercase()) {
            out.push((class.to_string(), name.to_string(), kind));
        }
    }
    for (class, kind) in kinds {
        let mut name = class.strip_prefix("IFC").unwrap_or(&class).to_lowercase();
        if let Some(first) = name.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        out.push((format!("Ifc{name}"), name, kind));
    }
    out
}

/// A column every sheet may have, in the order of the sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fixed {
    Id,
    RoomNumber,
    RoomName,
    RoomKind,
    RoomArea,
    Family,
    Type,
    Name,
    Level,
    Material,
}

impl Fixed {
    const ALL: [Self; 10] = [
        Self::Id,
        Self::RoomNumber,
        Self::RoomName,
        Self::RoomKind,
        Self::RoomArea,
        Self::Family,
        Self::Type,
        Self::Name,
        Self::Level,
        Self::Material,
    ];

    fn heading(self) -> &'static str {
        match self {
            Self::Id => "ElementId",
            Self::RoomNumber => "Number",
            Self::RoomName => "Room name",
            Self::RoomKind => "Kind",
            Self::RoomArea => "Area",
            Self::Family => "Family",
            Self::Type => "Type",
            Self::Name => "Name",
            Self::Level => "Level",
            Self::Material => "Material",
        }
    }

    fn measure(self) -> Measure {
        match self {
            Self::RoomArea => Measure::Area,
            _ => Measure::Plain,
        }
    }

    fn cell(self, row: &Row<'_>, unit: LengthUnit) -> Cell {
        let text = match self {
            Self::Id => return row.id.map_or(Cell::Empty, Cell::Integer),
            Self::RoomArea => {
                let area = row.room_square_feet;
                return area.map_or(Cell::Empty, |area| from_feet(area, 2, unit));
            }
            Self::RoomNumber => row.room_number,
            Self::RoomName => row.room_name,
            Self::RoomKind => row.room_kind,
            Self::Family => row.family,
            Self::Type => row.type_name,
            Self::Name => Some(row.name),
            Self::Level => row.level,
            Self::Material => Some(row.material.as_str()),
        };
        text.map_or(Cell::Empty, text_cell)
    }
}

fn sheet(name: &str, columns: &Columns<'_>, rows: &[Row<'_>], unit: LengthUnit) -> Sheet {
    let mut fixed = Fixed::ALL.to_vec();
    // The name is `Family:Type:ElementId`, so it says nothing more where
    // every row has the three.
    if rows
        .iter()
        .all(|row| row.family.is_some() && row.type_name.is_some())
    {
        fixed.retain(|column| *column != Fixed::Name);
    }
    // A room's name in the export is `Room-ElementId`.
    if rows
        .iter()
        .any(|row| row.room_number.is_some() || row.room_name.is_some())
    {
        fixed.retain(|column| *column != Fixed::Name);
    }
    fixed.retain(|column| rows.iter().any(|row| column.cell(row, unit) != Cell::Empty));
    // The ElementId and what the element is called stay in view.
    let frozen_columns = fixed
        .iter()
        .take_while(|column| {
            let more = [
                Fixed::RoomKind,
                Fixed::RoomArea,
                Fixed::Level,
                Fixed::Material,
            ];
            !more.contains(column)
        })
        .take(3)
        .count();

    let used: BTreeSet<usize> = rows
        .iter()
        .flat_map(|row| row.values.keys().copied())
        .collect();
    let mut brought: Vec<(usize, Key<'_>)> = columns
        .keys
        .iter()
        .copied()
        .enumerate()
        .filter(|(number, _)| used.contains(number))
        .collect();
    // Quantities, then the element's parameters, then its type's, then IFC's
    // own properties. Parameters go by their caption, the others as met.
    brought.sort_by_cached_key(|(number, key)| match key {
        Key::Quantity(..) => (0, String::new(), 0, *number),
        Key::Parameter {
            of_type,
            caption,
            nth,
            ..
        } => (
            1 + u8::from(*of_type),
            caption.to_lowercase(),
            *nth,
            *number,
        ),
        Key::Property(..) => (3, String::new(), 0, *number),
    });

    let mut all: Vec<Column> = fixed
        .iter()
        .map(|column| Column {
            heading: format!("{}{}", column.heading(), suffix(column.measure(), unit)),
            format: match column {
                Fixed::Id => Format::Id,
                other => format_of(other.measure()),
            },
        })
        .collect();
    let mut taken: BTreeSet<String> = all.iter().map(|c| c.heading.to_lowercase()).collect();
    for (_, key) in &brought {
        let (mut heading, measure) = match key {
            Key::Quantity(name, measure) | Key::Property(name, measure) => (words(name), *measure),
            Key::Parameter {
                caption, measure, ..
            } => ((*caption).to_string(), *measure),
        };
        heading.push_str(&suffix(measure, unit));
        // A parameter often repeats a quantity or a parameter of the type. A
        // second one of the same caption gets its number from the writer.
        if taken.contains(&heading.to_lowercase()) {
            match key {
                Key::Parameter {
                    of_type: true,
                    nth: 0,
                    ..
                } => heading.push_str(" (type)"),
                Key::Parameter { nth: 0, .. } => heading.push_str(" (parameter)"),
                Key::Property(..) => heading.push_str(" (IFC)"),
                _ => {}
            }
        }
        taken.insert(heading.to_lowercase());
        all.push(Column {
            heading,
            format: format_of(measure),
        });
    }

    Sheet {
        name: name.into(),
        title: None,
        notes: Vec::new(),
        columns: all,
        frozen_columns,
        rows: rows
            .iter()
            .map(|row| {
                let values = brought.iter().map(|(number, _)| {
                    let value = row.values.get(number);
                    value.cloned().unwrap_or_default()
                });
                fixed
                    .iter()
                    .map(|c| c.cell(row, unit))
                    .chain(values)
                    .collect()
            })
            .collect(),
    }
}

fn title(model: &IfcModel, options: &WorkbookOptions) -> String {
    [&options.title, &model.project_name]
        .into_iter()
        .flatten()
        .find(|title| !title.trim().is_empty())
        .map_or_else(|| "Revit model".into(), |title| title.trim().into())
}

fn notes(
    model: &IfcModel,
    unit: LengthUnit,
    saved: Option<&ElementParameters>,
    unnamed: usize,
) -> Vec<String> {
    let release = model.global_ids.revit_version.map_or_else(
        || "a Revit file".into(),
        |year| format!("a Revit {year} file"),
    );
    let mut notes = vec![
        format!(
            "Written by rvt-rs {} from {release}. A cell is empty where the element has no such \
             value, or where it was not read.",
            env!("CARGO_PKG_VERSION")
        ),
        "First come the schedules saved in the project, each as Revit last showed it. Then each \
         sheet has the elements of one kind: what they are, their quantities, their Revit \
         parameters, those of their types, and last the standard properties of the IFC export."
            .into(),
        match unit {
            LengthUnit::Feet => {
                "Lengths are in feet, areas in square feet, volumes in cubic feet, angles in \
                 degrees."
            }
            LengthUnit::Metres => {
                "Lengths are in metres, areas in square metres, volumes in cubic metres, angles \
                 in degrees."
            }
        }
        .into(),
    ];
    match saved {
        None => notes.push("The Revit parameters could not be read and are left out.".into()),
        Some(saved) => {
            if unnamed > 0 {
                notes.push(format!(
                    "Left out: {unnamed} built-in parameters whose values the file holds without \
                     their names."
                ));
            }
            if saved.unresolved_family_slots > 0 {
                notes.push(format!(
                    "Left out: {} values of families, because the file does not say which \
                     parameter they belong to.",
                    saved.unresolved_family_slots
                ));
            }
        }
    }
    notes
}

fn column(heading: &str, format: Format) -> Column {
    Column {
        heading: heading.into(),
        format,
    }
}

fn count(number: usize) -> Cell {
    i64::try_from(number).map_or(Cell::Empty, Cell::Integer)
}

fn text_cell(text: &str) -> Cell {
    if text.is_empty() {
        Cell::Empty
    } else {
        Cell::Text(text.into())
    }
}

/// A number without the noise a conversion leaves in its last digits.
fn number(value: f64) -> Cell {
    if !value.is_finite() {
        return Cell::Empty;
    }
    let rounded = (value * 1e9).round() / 1e9;
    Cell::Number(if value.abs() < 1e6 { rounded } else { value })
}

fn format_of(measure: Measure) -> Format {
    match measure {
        Measure::Length | Measure::Volume => Format::Decimals(3),
        Measure::Area | Measure::Angle => Format::Decimals(2),
        Measure::Plain | Measure::In(_) | Measure::Internal => Format::General,
    }
}

/// What a heading says of its numbers.
fn suffix(measure: Measure, unit: LengthUnit) -> String {
    let name = match (measure, unit) {
        (Measure::Plain, _) => return String::new(),
        (Measure::Length, LengthUnit::Metres) => "m",
        (Measure::Length, LengthUnit::Feet) => "ft",
        (Measure::Area, LengthUnit::Metres) => "m²",
        (Measure::Area, LengthUnit::Feet) => "ft²",
        (Measure::Volume, LengthUnit::Metres) => "m³",
        (Measure::Volume, LengthUnit::Feet) => "ft³",
        (Measure::Angle, _) => "°",
        (Measure::In(name), _) => name,
        (Measure::Internal, _) => "Revit's own unit",
    };
    format!(" ({name})")
}

/// `value`, which has `power` lengths in feet, in `unit`.
fn from_feet(value: f64, power: i32, unit: LengthUnit) -> Cell {
    number(match unit {
        LengthUnit::Feet => value,
        LengthUnit::Metres => value * FOOT.powi(power),
    })
}

/// `value`, which has `power` lengths in metres, in `unit`.
fn from_metres(value: f64, power: i32, unit: LengthUnit) -> Cell {
    number(match unit {
        LengthUnit::Feet => value / FOOT.powi(power),
        LengthUnit::Metres => value,
    })
}

/// A property as a cell. [`PropertyValue`] says what each variant is measured in.
fn property_cell(value: &PropertyValue, unit: LengthUnit) -> (Cell, Measure) {
    match value {
        PropertyValue::Text(text)
        | PropertyValue::Label(text)
        | PropertyValue::Identifier(text) => (text_cell(text), Measure::Plain),
        PropertyValue::Integer(value) | PropertyValue::CountValue(value) => {
            (Cell::Integer(*value), Measure::Plain)
        }
        PropertyValue::Boolean(value) => (Cell::Flag(*value), Measure::Plain),
        PropertyValue::Logical(value) => (value.map_or(Cell::Empty, Cell::Flag), Measure::Plain),
        PropertyValue::Real(value) | PropertyValue::Ratio(value) => {
            (number(*value), Measure::Plain)
        }
        PropertyValue::LengthFeet(value) | PropertyValue::PositiveLengthFeet(value) => {
            (from_feet(*value, 1, unit), Measure::Length)
        }
        PropertyValue::AreaSquareFeet(value) => (from_feet(*value, 2, unit), Measure::Area),
        PropertyValue::VolumeCubicFeet(value) => (from_feet(*value, 3, unit), Measure::Volume),
        PropertyValue::AngleRadians(value) => (number(value.to_degrees()), Measure::Angle),
        PropertyValue::TimeSeconds(value) => (number(*value), Measure::In("s")),
        PropertyValue::MassPounds(value) => match unit {
            LengthUnit::Feet => (number(*value), Measure::In("lb")),
            LengthUnit::Metres => (number(value * POUND), Measure::In("kg")),
        },
        PropertyValue::ThermalTransmittance(value) => (number(*value), Measure::In("W/m²K")),
        PropertyValue::VolumetricFlowRate(value) => (number(*value), Measure::In("m³/s")),
        PropertyValue::Pressure(value) => (number(*value), Measure::In("Pa")),
        PropertyValue::Power(value) => (number(*value), Measure::In("W")),
        PropertyValue::ElectricVoltage(value) => (number(*value), Measure::In("V")),
        PropertyValue::ElectricCurrent(value) => (number(*value), Measure::In("A")),
        PropertyValue::Enumerated(labels) => (text_cell(&labels.join(", ")), Measure::Plain),
        // One cell has one value, so a list is text, and its unit is lost
        // unless its values say it themselves.
        PropertyValue::List(values) => {
            let mut texts = Vec::with_capacity(values.len());
            let mut unit_of_all = Measure::Plain;
            for value in values {
                let (cell, measure) = property_cell(value, unit);
                unit_of_all = measure;
                texts.push(match cell {
                    Cell::Empty => String::new(),
                    Cell::Text(text) | Cell::Link { text, .. } => text,
                    Cell::Number(value) => format!("{value}"),
                    Cell::Integer(value) => format!("{value}"),
                    Cell::Flag(true) => "TRUE".into(),
                    Cell::Flag(false) => "FALSE".into(),
                });
            }
            (text_cell(&texts.join(", ")), unit_of_all)
        }
    }
}

/// A saved parameter as a cell.
fn parameter_cell(parameter: &ElementParameter, unit: LengthUnit) -> (Cell, Measure) {
    let value = &parameter.value;
    if let Some(flag) = value.as_bool() {
        return (Cell::Flag(flag), Measure::Plain);
    }
    if parameter.storage_type == "ElementId" {
        let target = parameter.target_name.as_deref().filter(|t| !t.is_empty());
        let family = parameter.target_family.as_deref().filter(|f| !f.is_empty());
        let cell = match (value.as_i64(), family, target) {
            // -1 names nothing, and the ids below it Revit's own categories.
            (None, ..) | (Some(..0), ..) => Cell::Empty,
            (_, Some(family), Some(target)) => Cell::Text(format!("{family}: {target}")),
            (_, None, Some(target)) => Cell::Text(target.into()),
            (Some(id), _, None) => Cell::Integer(id),
        };
        return (cell, Measure::Plain);
    }
    if let Some(text) = value.as_str() {
        return (text_cell(text), Measure::Plain);
    }
    if parameter.storage_type == "Integer" {
        let cell = value.as_i64().map_or(Cell::Empty, Cell::Integer);
        return (cell, Measure::Plain);
    }
    let Some(saved) = value.as_f64() else {
        return (Cell::Empty, Measure::Plain);
    };
    match (parameter.si_unit, parameter.si_value) {
        (Some("m"), Some(si)) => (from_metres(si, 1, unit), Measure::Length),
        (Some("m2"), Some(si)) => (from_metres(si, 2, unit), Measure::Area),
        (Some("m3"), Some(si)) => (from_metres(si, 3, unit), Measure::Volume),
        (Some("rad"), Some(si)) => (number(si.to_degrees()), Measure::Angle),
        _ => {
            let measure = if is_plain_number(parameter) {
                Measure::Plain
            } else {
                Measure::Internal
            };
            (number(saved), measure)
        }
    }
}

/// `ALL_MODEL_COST`: a cost, in the currency of the project.
const COST: i64 = -1_001_205;

/// Whether a saved number has no unit. Any other is in one of Revit's own.
pub(super) fn is_plain_number(parameter: &ElementParameter) -> bool {
    let spec = parameter.spec_type_id.as_deref().unwrap_or_default();
    // `autodesk.spec.aec:number-1.0.0`: a number and nothing more.
    spec.rsplit(':')
        .next()
        .is_some_and(|name| name.split('-').next() == Some("number"))
        || parameter.parameter_id == COST
        || builtin_parameter_names::lookup(parameter.parameter_id)
            .is_some_and(|name| name.kind == BuiltIn::Number)
}

/// `NetSideArea` as `Net side area`. Capitals that stand together stay so.
fn words(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 8);
    for (at, &c) in chars.iter().enumerate() {
        let before = at.checked_sub(1).and_then(|at| chars.get(at)).copied();
        let after = chars.get(at + 1).copied();
        let capital = c.is_uppercase();
        let starts = capital
            && (before.is_some_and(char::is_lowercase)
                || (before.is_some_and(char::is_uppercase)
                    && after.is_some_and(char::is_lowercase)));
        if starts {
            out.push(' ');
        }
        let alone = capital
            && !before.is_some_and(char::is_uppercase)
            && !after.is_some_and(char::is_uppercase);
        if at > 0 && (alone || (starts && after.is_some_and(char::is_lowercase))) {
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}
