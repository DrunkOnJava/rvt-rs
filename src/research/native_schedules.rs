//! The schedules that a project's author saved in it (RE-652).
//!
//! The record of a schedule view (`DBViewSchedule`) holds both of its halves.
//! `ScheduleSchema` is the definition: the category, the fields and what they
//! are filtered, sorted and grouped by. `ScheduleData` is the table as Revit
//! last drew it, cell by cell. A cell says what it holds (`m_cellType`): text
//! that belongs to the table (0), a parameter that can be edited (2), nothing
//! (3), or a value that can't be edited (6). The text of a cell is saved with
//! it, but for the parameters that can be edited: Revit reads those from
//! their elements each time, and so has to whoever wants the whole table.
//!
//! The codes of filters, of a field's source and of a phase's status are in
//! the order of the enumerations that Revit's API publishes for them
//! (`ScheduleFilterType`, `ScheduleFieldType`, `ElementOnPhaseStatus`), as
//! far as saved tables show them.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::{agree, identifier_i64};
use crate::native_parameters::ObjectGraph;
use crate::native_saved_mesh::pointer;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

/// The built-in parameters that hold a view's phase and its phase filter.
const VIEW_PHASE: i64 = -1_012_102;
const VIEW_PHASE_FILTER: i64 = -1_012_103;

/// The schedules of a file, the phase filters they name and the levels they
/// are sorted by.
#[derive(Debug, Clone, Default)]
pub struct Schedules {
    /// By ElementId. A schedule whose copies in the file disagree is left out.
    pub schedules: BTreeMap<u64, Schedule>,
    /// What each phase filter shows, by its ElementId.
    pub phase_filters: BTreeMap<i64, PhaseFilter>,
    /// Each level's elevation in feet, by its ElementId. Rows sorted by level
    /// go by elevation, not by name.
    pub elevations: BTreeMap<i64, f64>,
    /// The area scheme of each area, by its ElementId.
    pub area_schemes: BTreeMap<u64, i64>,
    /// The sheets that a sheet list has. A sheet is a drafting view with a
    /// sheet number. One that is turned off for sheet lists isn't here, nor
    /// is one that belongs to a definition that isn't placed.
    pub sheets: BTreeSet<u64>,
}

/// Whether a phase filter shows an element, by the element's status in the
/// view's phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseFilter {
    pub existing: bool,
    pub demolished: bool,
    pub new: bool,
    pub temporary: bool,
}

/// One schedule: its definition, and its table as Revit last drew it.
#[derive(Debug, Clone, PartialEq)]
pub struct Schedule {
    pub name: String,
    /// The `BuiltInCategory` of its elements, -1 for several.
    pub category: i64,
    pub phase: Option<i64>,
    pub phase_filter: Option<i64>,
    /// The area scheme whose areas it lists.
    pub area_scheme: Option<i64>,
    /// Whether each element has a row. If not, elements that are alike in
    /// every field it is sorted by share one.
    pub itemized: bool,
    /// The columns from left to right, hidden ones too.
    pub fields: Vec<Field>,
    pub filters: Vec<Filter>,
    pub sorts: Vec<Sort>,
    pub grand_total: Option<GrandTotal>,
    /// What makes it another thing than a list of the file's elements.
    pub apart: Vec<Apart>,
    /// The rows under the title. The first [`Self::heading_rows`] are its
    /// headings. A table that Revit has not drawn since the file was last
    /// upgraded may have none.
    pub rows: Vec<Vec<Cell>>,
    pub heading_rows: usize,
}

/// What makes a schedule something else than a list of the file's elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Apart {
    /// Its rows are keys that elements choose from, not elements.
    Key,
    Materials,
    LinkedFiles,
    /// It has another schedule in it, or is in one.
    Embedded,
    /// It is a template for other views.
    Template,
    /// It shows only what is on its sheet.
    BySheet,
    /// It belongs to a title block or a family.
    InFamily,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub id: i64,
    pub heading: String,
    /// The headings above it that it shares with its neighbours.
    pub groups: Vec<String>,
    /// -1 for a field with a formula or several parameters.
    pub parameter_id: i64,
    pub hidden: bool,
    pub source: Source,
    /// Whether its numbers are added up in a row of several elements.
    pub totals: bool,
    /// Where it doesn't show the project's unit.
    pub format: Option<Format>,
}

/// Where a field's value comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Element,
    Type,
    Count,
    /// Any other, by its code.
    Other(i64),
}

/// How a field shows its numbers. From Revit 2021 on the unit is named.
#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    pub unit: String,
    pub symbol: String,
    pub accuracy: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Filter {
    pub field: i64,
    pub rule: Rule,
    pub value: FilterValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Equal,
    NotEqual,
    Greater,
    GreaterOrEqual,
    Less,
    LessOrEqual,
    Contains,
    NotContains,
    BeginsWith,
    NotBeginsWith,
    EndsWith,
    NotEndsWith,
    HasValue,
    /// Any other, by its code.
    Other(i64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum FilterValue {
    Integer(i64),
    /// In Revit's internal unit.
    Number(f64),
    Text(String),
    Element(i64),
    Nothing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub field: i64,
    pub descending: bool,
    pub header: bool,
    pub footer: bool,
    /// Whether the footer names the group and counts its elements.
    pub footer_title: bool,
    pub footer_count: bool,
    pub blank_line: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrandTotal {
    /// The text before the count, where it is shown.
    pub title: Option<String>,
    pub count: bool,
}

/// A cell of the drawn table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    /// Text of the table itself: a heading, a group's name, a total.
    Text(String),
    /// A parameter that can be edited. Its value is not here.
    Editable,
    Blank,
    /// A value that can't be edited, as it was shown.
    Computed(String),
    Other(i64),
}

/// The fields that this module reads of a schedule's record: they are a small
/// part of it, since every cell has a style of its own.
fn kept(class: &str) -> Option<&'static [&'static str]> {
    match class {
        "DBViewSchedule" => Some(&[
            "m_id",
            "m_viewName",
            "m_isTemplate",
            "m_famId",
            "m_pParamValueSetElementId",
            "m_paramSet",
            "m_SectionData",
            "m_index",
            "m_tableCells",
            "m_arrCells",
            "m_cellType",
            "m_column",
            "m_text",
            "m_categoryId",
            "m_bInstanceSchedule",
            "m_bMaterialSchedule",
            "m_bRefTable",
            "m_bIncludeLinkedFiles",
            "m_bFilterBySheet",
            "m_isEmbedded",
            "m_pEmbeddedSchema",
            "m_showHeaders",
            "m_showInitialSpacer",
            "m_showGrandTotal",
            "m_showGrandTotalCount",
            "m_showGrandTotalTitle",
            "m_grandTotalTitle",
            "m_titleBlockInstId",
            "m_familyId",
            "m_areaSchemeId",
            "m_headerSet",
            "m_headerIds",
            "m_fieldIds",
            "m_pFields",
            "m_filterArr",
            "m_sortFieldArr",
            "m_columnHeading",
            "m_paramElemId",
            "m_hidden",
            "m_sourceType",
            "m_displayType",
            "m_hasTotals",
            "m_pFormatOptions",
            "m_bUseDefault",
            "m_unitTypeId",
            "m_symbolTypeId",
            "m_accuracy",
            "m_fieldId",
            "m_filterType",
            "m_value",
            "m_sortOrder",
            "m_groupingFlags",
        ]),
        "PhaseFilterElem" => Some(&["m_id", "m_phaseStatusPresentation"]),
        "Level" => Some(&["m_id", "m_origin"]),
        "RoomElem" => Some(&["m_id", "m_areaSchemeId"]),
        "DBViewDrafting" => Some(&["m_id", "m_sheetNumber", "m_bScheduled", "m_unplacedOwnerId"]),
        _ => None,
    }
}

/// The schedules of the file, those of its title blocks and families
/// included. Read on Revit 2015 to 2027.
pub fn read(file: &mut RevitFile) -> Result<Schedules> {
    let options = Options {
        selected_classes: [
            "DBViewSchedule",
            "PhaseFilterElem",
            "Level",
            "RoomElem",
            "DBViewDrafting",
        ]
        .map(String::from)
        .into(),
        releases: NATIVE_RELEASES,
        graph_fields: Some(kept),
        ..Options::default()
    };
    let mut schedules = BTreeMap::new();
    let mut phase_filters = BTreeMap::new();
    let mut elevations = BTreeMap::new();
    let mut area_schemes = BTreeMap::new();
    let mut sheets = BTreeMap::new();
    extract_graphs(file, &options, |record| {
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match graph.objects.first().map(|root| root.class_name.as_str()) {
            Some("DBViewSchedule") => agree(&mut schedules, id, schedule(graph)),
            Some("PhaseFilterElem") => agree(&mut phase_filters, id, phase_filter(graph)),
            Some("Level") => agree(&mut elevations, id, elevation(graph)),
            Some("RoomElem") => {
                let scheme = Object { graph, at: 0 }.id("m_areaSchemeId");
                agree(&mut area_schemes, id, scheme.filter(|id| *id >= 0));
            }
            Some("DBViewDrafting") => {
                let view = Object { graph, at: 0 };
                let numbered = view
                    .text("m_sheetNumber")
                    .is_some_and(|number| !number.is_empty());
                let placed = view.id("m_unplacedOwnerId").is_none_or(|owner| owner < 0);
                let listed = numbered && placed && view.flag("m_bScheduled");
                agree(&mut sheets, id, listed.then_some(()));
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(Schedules {
        schedules: schedules
            .into_iter()
            .filter_map(|(id, schedule)| Some((id, schedule?)))
            .collect(),
        phase_filters: known(phase_filters),
        elevations: known(elevations),
        area_schemes: area_schemes
            .into_iter()
            .filter_map(|(id, scheme)| Some((id, scheme?)))
            .collect(),
        sheets: sheets
            .into_iter()
            .filter_map(|(id, sheet)| sheet.map(|()| id))
            .collect(),
    })
}

/// What was read of every element whose copies agree.
fn known<T>(read: BTreeMap<u64, Option<T>>) -> BTreeMap<i64, T> {
    read.into_iter()
        .filter_map(|(id, value)| Some((i64::try_from(id).ok()?, value?)))
        .collect()
}

/// The height of the plane that a level draws (RE-592).
fn elevation(graph: &ObjectGraph) -> Option<f64> {
    let mut heights = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "Plane")
        .map(|plane| plane.fields.get("m_origin")?.as_array()?.get(2)?.as_f64());
    let height = heights.next()??;
    heights.all(|other| other == Some(height)).then_some(height)
}

/// `m_phaseStatusPresentation` has a value for each status an element can
/// have in a phase: none, past, existing, demolished, new, temporary, future.
/// 0 is not shown.
fn phase_filter(graph: &ObjectGraph) -> Option<PhaseFilter> {
    let shown = graph
        .objects
        .first()?
        .fields
        .get("m_phaseStatusPresentation")?;
    let shows = |status: usize| Some(shown.as_array()?.get(status)?.as_i64()? != 0);
    Some(PhaseFilter {
        existing: shows(2)?,
        demolished: shows(3)?,
        new: shows(4)?,
        temporary: shows(5)?,
    })
}

/// One object of a record, for reading its fields.
#[derive(Clone, Copy)]
struct Object<'a> {
    graph: &'a ObjectGraph,
    at: usize,
}

impl<'a> Object<'a> {
    fn get(self, field: &str) -> Option<&'a Fv> {
        self.graph.objects.get(self.at)?.fields.get(field)
    }

    fn flag(self, field: &str) -> bool {
        self.get(field).and_then(Fv::as_bool).unwrap_or(false)
    }

    fn id(self, field: &str) -> Option<i64> {
        self.get(field).and_then(id_of)
    }

    fn text(self, field: &str) -> Option<String> {
        text_of(self.get(field)?).map(String::from)
    }

    /// The object that `value` points to.
    fn follow(self, value: &Fv) -> Option<Self> {
        let at = pointer(self.graph, self.at, value).ok()??;
        Some(Self { at, ..self })
    }

    /// The objects that a list of pointers names, or `None` where one of them
    /// leads nowhere.
    fn list(self, field: &str) -> Option<Vec<Self>> {
        let list = self.get(field)?.as_array()?;
        list.iter().map(|value| self.follow(value)).collect()
    }
}

/// An id as any release saves it: a number, or a number wrapped in objects.
fn id_of(value: &Fv) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.get("m_id").and_then(Fv::as_i64))
        .or_else(|| identifier_i64(value))
}

/// A text that may be wrapped in an object (`{"m_str": ..}`, `{"m_typeId": ..}`).
fn text_of(value: &Fv) -> Option<&str> {
    ["m_str", "m_typeId"]
        .iter()
        .find_map(|name| value.get(name))
        .unwrap_or(value)
        .as_str()
}

fn schedule(graph: &ObjectGraph) -> Option<Schedule> {
    let root = Object { graph, at: 0 };
    let schemas: Vec<Object<'_>> = (0..graph.objects.len())
        .filter(|at| graph.objects[*at].class_name == "ScheduleSchema")
        .map(|at| Object { graph, at })
        .collect();
    let schema = schemas
        .iter()
        .copied()
        .find(|schema| !schema.flag("m_isEmbedded"))
        .or_else(|| schemas.first().copied())?;

    let ids = schema.get("m_fieldIds")?.as_array()?;
    let fields = schema.list("m_pFields")?;
    // Each id stands for the field at its place.
    if ids.len() != fields.len() {
        return None;
    }
    let headers = schema.get("m_headerSet").and_then(Fv::as_array);
    let header = |id: &Fv| {
        let named = |header: &&Fv| header.get("m_id").and_then(id_of) == id_of(id);
        let header = headers?.iter().find(named)?;
        header.get("m_caption").and_then(text_of).map(String::from)
    };
    let fields = ids
        .iter()
        .zip(fields)
        .map(|(id, object)| field(id_of(id)?, object, header))
        .collect::<Option<Vec<_>>>()?;
    let groups = fields.iter().map(|field| field.groups.len()).max()?;
    let filters = schema.list("m_filterArr")?;
    let sorts = schema.list("m_sortFieldArr")?;

    let named = |parameter: i64| {
        let set = root.follow(root.get("m_pParamValueSetElementId")?)?;
        let entries = set.get("m_paramSet")?.as_array()?;
        let entry = entries
            .iter()
            .find(|entry| entry.get("m_paramId").and_then(id_of) == Some(parameter))?;
        entry.get("m_value").and_then(id_of).filter(|id| *id >= 0)
    };
    let apart = [
        (schema.flag("m_bRefTable"), Apart::Key),
        (schema.flag("m_bMaterialSchedule"), Apart::Materials),
        (schema.flag("m_bIncludeLinkedFiles"), Apart::LinkedFiles),
        (
            schemas.len() > 1 || schema.flag("m_isEmbedded"),
            Apart::Embedded,
        ),
        (root.flag("m_isTemplate"), Apart::Template),
        (schema.flag("m_bFilterBySheet"), Apart::BySheet),
        (
            [
                root.id("m_famId"),
                schema.id("m_titleBlockInstId"),
                schema.id("m_familyId"),
            ]
            .into_iter()
            .flatten()
            .any(|id| id >= 0),
            Apart::InFamily,
        ),
    ];
    Some(Schedule {
        name: root.text("m_viewName")?,
        category: schema.id("m_categoryId")?,
        phase: named(VIEW_PHASE),
        phase_filter: named(VIEW_PHASE_FILTER),
        area_scheme: schema.id("m_areaSchemeId").filter(|id| *id >= 0),
        itemized: schema.get("m_bInstanceSchedule")?.as_bool()?,
        fields,
        filters: filters.into_iter().map(filter).collect::<Option<_>>()?,
        sorts: sorts.into_iter().map(sort).collect::<Option<_>>()?,
        grand_total: schema.flag("m_showGrandTotal").then(|| GrandTotal {
            title: schema
                .flag("m_showGrandTotalTitle")
                .then(|| schema.text("m_grandTotalTitle"))
                .flatten(),
            count: schema.flag("m_showGrandTotalCount"),
        }),
        apart: apart
            .into_iter()
            .filter_map(|(is, apart)| is.then_some(apart))
            .collect(),
        heading_rows: usize::from(schema.flag("m_showInitialSpacer"))
            + if schema.flag("m_showHeaders") {
                1 + groups
            } else {
                0
            },
        rows: rows(root).unwrap_or_default(),
    })
}

fn field(id: i64, object: Object<'_>, header: impl Fn(&Fv) -> Option<String>) -> Option<Field> {
    let format = object
        .get("m_pFormatOptions")
        .and_then(|options| object.follow(options))
        .filter(|options| !options.flag("m_bUseDefault"));
    Some(Field {
        id,
        heading: object.text("m_columnHeading")?,
        groups: object
            .get("m_headerIds")
            .and_then(Fv::as_array)
            .map(|ids| ids.iter().filter_map(header).collect())
            .unwrap_or_default(),
        parameter_id: object.id("m_paramElemId")?,
        hidden: object.flag("m_hidden"),
        source: match object.get("m_sourceType")?.as_i64()? {
            0 => Source::Element,
            1 => Source::Type,
            2 => Source::Count,
            other => Source::Other(other),
        },
        // Revit 2015 and 2016 say it with a flag, later releases with a kind of total.
        totals: object.flag("m_hasTotals")
            || object.get("m_displayType").and_then(Fv::as_i64) == Some(1),
        format: format.map(|options| Format {
            unit: options.text("m_unitTypeId").unwrap_or_default(),
            symbol: options.text("m_symbolTypeId").unwrap_or_default(),
            accuracy: options
                .get("m_accuracy")
                .and_then(Fv::as_f64)
                .unwrap_or_default(),
        }),
    })
}

fn filter(object: Object<'_>) -> Option<Filter> {
    let value = object.get("m_value")?;
    Some(Filter {
        field: object.id("m_fieldId")?,
        rule: match object.get("m_filterType")?.as_i64()? {
            2 => Rule::Equal,
            3 => Rule::NotEqual,
            4 => Rule::Greater,
            5 => Rule::GreaterOrEqual,
            6 => Rule::Less,
            7 => Rule::LessOrEqual,
            8 => Rule::Contains,
            9 => Rule::NotContains,
            10 => Rule::BeginsWith,
            11 => Rule::NotBeginsWith,
            12 => Rule::EndsWith,
            13 => Rule::NotEndsWith,
            16 => Rule::HasValue,
            other => Rule::Other(other),
        },
        value: match value.get("m_storageType")?.as_i64()? {
            1 => FilterValue::Integer(value.get("m_int")?.as_i64()?),
            2 => FilterValue::Number(value.get("m_dbl")?.as_f64()?),
            3 => FilterValue::Text(text_of(value.get("m_str")?)?.into()),
            4 => FilterValue::Element(id_of(value.get("m_elemId")?)?),
            _ => FilterValue::Nothing,
        },
    })
}

fn sort(object: Object<'_>) -> Option<Sort> {
    let flags = object.get("m_groupingFlags")?.as_i64()?;
    Some(Sort {
        field: object.id("m_fieldId")?,
        descending: object.get("m_sortOrder")?.as_i64()? != 0,
        header: flags & 2 != 0,
        footer: flags & 4 != 0,
        blank_line: flags & 16 != 0,
        footer_title: flags & 32 != 0,
        footer_count: flags & 64 != 0,
    })
}

/// The cells of the table's body: the section after the title's.
fn rows(root: Object<'_>) -> Option<Vec<Vec<Cell>>> {
    let graph = root.graph;
    let table = (0..graph.objects.len())
        .find(|at| graph.objects[*at].class_name == "ScheduleData")
        .map(|at| Object { graph, at })?;
    let body = table
        .list("m_SectionData")?
        .into_iter()
        .find(|section| section.get("m_index").and_then(Fv::as_i64) == Some(1))?;
    let rows = body.list("m_tableCells")?;
    rows.into_iter()
        .map(|row| {
            let cells = row.list("m_arrCells")?;
            cells
                .into_iter()
                .enumerate()
                .map(|(at, cell)| {
                    let column = cell.get("m_column")?.as_i64()?;
                    if usize::try_from(column) != Ok(at) {
                        return None;
                    }
                    let text = || cell.text("m_text").unwrap_or_default();
                    Some(match cell.get("m_cellType")?.as_i64()? {
                        0 => Cell::Text(text()),
                        2 => Cell::Editable,
                        3 => Cell::Blank,
                        6 => Cell::Computed(text()),
                        other => Cell::Other(other),
                    })
                })
                .collect()
        })
        .collect()
}
