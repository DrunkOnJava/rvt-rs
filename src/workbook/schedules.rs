//! The schedules that a project's author saved in it, as sheets (RE-652).
//!
//! A schedule is worked out again from its definition and the elements of the
//! file, and then held against the table that Revit saved with it. It gets a
//! sheet only where the two agree row by row: the same kinds of rows in the
//! same order, the same names of groups, the same counts, and no computed
//! cell that says something else. Any other is named on the overview, with
//! what stood in the way.
//!
//! All values of a row come from its own element. What Revit saved as text is
//! what they are checked against. It fills a cell only where the element's
//! value isn't read and the row can't be another element's.

use super::sheets::is_plain_number;
use super::{Cell, Column, Format, Sheet};
use crate::RevitFile;
use crate::builtin_parameter_names;
use crate::ifc::schedule_csv::LengthUnit;
use crate::native_element_parameters::{ElementParameter, ElementParameters, ParameterLevel};
use crate::native_project_units::{ProjectUnits, unversioned};
use crate::native_schedules::{
    self, Apart, Cell as Drawn, Field, Filter, FilterValue, Rule, Schedule, Schedules, Sort, Source,
};
use crate::partition_area_records::OST_AREAS;
use crate::partition_element_records::{
    OST_MEP_SPACES, OST_ROOMS, PartitionElementRecord, scan_category_records_multi,
};
use crate::{elem_table, partition_element_records_2023};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

const OST_REVISIONS: i64 = -2_006_070;
const OST_SHEETS: i64 = -2_003_100;
const FAMILY_AND_TYPE: i64 = -1_002_052;
const FAMILY: i64 = -1_002_051;
const TYPE: i64 = -1_002_050;

/// Built-in texts that are saved only where they were given one: an element
/// without one has none. Any other built-in parameter that an element's
/// record doesn't show may have a value that isn't read.
const GIVEN: [i64; 22] = [
    -1_001_203, -1_001_205, -1_001_206, -1_001_208, -1_001_210, -1_001_405, -1_002_500, -1_006_900,
    -1_006_901, -1_006_903, -1_006_904, -1_006_905, -1_006_906, -1_006_907, -1_006_909, -1_010_103,
    -1_010_104, -1_010_105, -1_010_106, -1_010_108, -1_010_109, -1_140_078,
];

/// Built-in parameters that are read from a field of the record, and are what
/// Revit shows: a type's names, the level of a room and of a family's
/// instance, the levels of a wall, a column and a beam with a column's
/// offsets (RE-653), and a sheet's number, its name and who drew and checked
/// it.
const FIELDS: [i64; 16] = [
    FAMILY_AND_TYPE,
    FAMILY,
    TYPE,
    -1_001_103,
    -1_001_107,
    -1_001_383,
    -1_002_062,
    -1_002_063,
    -1_002_064,
    -1_002_065,
    -1_002_066,
    -1_006_916,
    -1_007_400,
    -1_007_401,
    -1_007_404,
    -1_007_405,
];

/// Whether what is saved under a parameter is what Revit shows. For a
/// built-in one that is so only as far as it was held against Revit's exports
/// or its tables: the Top Offset saved on a wall isn't always the one that
/// Revit shows (RE-515).
fn is_shown_as_saved(parameter_id: i64) -> bool {
    parameter_id >= 0
        || GIVEN.contains(&parameter_id)
        || FIELDS.contains(&parameter_id)
        || builtin_parameter_names::lookup(parameter_id).is_some()
}

/// What a unit is called in Revit, how it is written, what it measures, and
/// how many of it make one of the SI unit.
struct Unit {
    id: &'static str,
    /// The first one is what a heading gets.
    signs: &'static [&'static str],
    measures: &'static str,
    in_si: f64,
}

const fn unit(
    id: &'static str,
    signs: &'static [&'static str],
    measures: &'static str,
    in_si: f64,
) -> Unit {
    Unit {
        id,
        signs,
        measures,
        in_si,
    }
}

/// The unit of a column.
#[derive(Clone, Copy)]
struct ShownIn {
    unit: &'static Unit,
    places: u8,
    /// Whether the file names it, so that a number without a sign is in it.
    named: bool,
}

/// How many elements may have been added since Revit drew a table. A tenth of
/// them, and no more than this.
const MOST_ADDED: usize = 200;

const FOOT: f64 = 0.3048;

const UNITS: [Unit; 20] = [
    unit("millimeters", &["mm"], "m", 1e3),
    unit("centimeters", &["cm"], "m", 1e2),
    unit("decimeters", &["dm"], "m", 1e1),
    unit("meters", &["m"], "m", 1.0),
    unit("metersCentimeters", &["m"], "m", 1.0),
    unit("feet", &["ft", "'"], "m", 1.0 / FOOT),
    unit("feetFractionalInches", &["ft", "'"], "m", 1.0 / FOOT),
    unit("inches", &["in", "\""], "m", 12.0 / FOOT),
    unit("fractionalInches", &["in", "\""], "m", 12.0 / FOOT),
    unit("squareMillimeters", &["mm²"], "m2", 1e6),
    unit("squareCentimeters", &["cm²"], "m2", 1e4),
    unit("squareMeters", &["m²"], "m2", 1.0),
    unit("squareFeet", &["ft²", "SF"], "m2", 1.0 / (FOOT * FOOT)),
    unit("squareInches", &["in²"], "m2", 144.0 / (FOOT * FOOT)),
    unit("cubicMeters", &["m³"], "m3", 1.0),
    unit("cubicCentimeters", &["cm³"], "m3", 1e6),
    unit("liters", &["L"], "m3", 1e3),
    unit(
        "cubicFeet",
        &["ft³", "CF"],
        "m3",
        1.0 / (FOOT * FOOT * FOOT),
    ),
    unit(
        "cubicYards",
        &["yd³", "CY"],
        "m3",
        1.0 / (27.0 * FOOT * FOOT * FOOT),
    ),
    unit("degrees", &["°"], "rad", 180.0 / std::f64::consts::PI),
];

/// The family and the type of elements, by ElementId.
pub(super) type Names<'a> = BTreeMap<u64, (&'a str, &'a str)>;

/// What the workbook says of one schedule.
pub(super) enum Outcome {
    Written(Sheet),
    LeftOut { name: String, why: String },
}

/// The saved schedules and the elements they are of.
#[derive(Default)]
pub(super) struct Saved {
    schedules: Schedules,
    /// Every placed element of a category that a schedule lists.
    members: BTreeMap<i64, BTreeSet<u64>>,
    /// The project's phases in their order.
    phases: Vec<i64>,
    /// The phases that each element was created and demolished in.
    phased: BTreeMap<u64, (i64, i64)>,
    room_phases: BTreeMap<u64, i64>,
    units: Option<ProjectUnits>,
}

impl Saved {
    pub(super) fn read(file: &mut RevitFile) -> anyhow::Result<Self> {
        let mut schedules = native_schedules::read(file)?;
        // The revisions of a title block, and what is a template or a part of
        // a family, are no schedules of the project.
        schedules.schedules.retain(|_, schedule| {
            schedule.category != OST_REVISIONS
                && !schedule.apart.contains(&Apart::Template)
                && !schedule.apart.contains(&Apart::InFamily)
        });
        let categories: BTreeSet<i64> = schedules
            .schedules
            .values()
            .filter(|schedule| schedule.apart.is_empty())
            .map(|schedule| schedule.category)
            .collect();
        if categories.is_empty() {
            return Ok(Self {
                schedules,
                ..Self::default()
            });
        }
        let release = file.layout_release()?;
        let records = if partition_element_records_2023::is_32bit_release(release) {
            partition_element_records_2023::scan_records(file, release)
        } else {
            let declared = elem_table::declared_ids(&elem_table::parse_records(file)?);
            let wanted: Vec<i64> = categories.iter().copied().collect();
            scan_category_records_multi(file, release, &wanted, &declared)?
        };
        let options = file.memoised_design_options();
        let mut members: BTreeMap<i64, BTreeSet<u64>> = BTreeMap::new();
        for record in &records {
            let category = record.builtin_category;
            let placed = PartitionElementRecord::is_exported_instance(record);
            if placed && categories.contains(&category) && !options.excludes(record) {
                let of = members.entry(category).or_default();
                of.insert(record.element_id.into());
            }
        }
        // Every area, placed or not: a schedule lists both.
        if categories.contains(&OST_AREAS) {
            members.insert(OST_AREAS, schedules.area_schemes.keys().copied().collect());
        }
        if categories.contains(&OST_SHEETS) {
            members.insert(OST_SHEETS, schedules.sheets.clone());
        }
        let phases = file.memoised_phase_filter();
        Ok(Self {
            schedules,
            members,
            phases: phases.order.clone(),
            phased: phases
                .phased
                .iter()
                .map(|(id, created, demolished)| (*id, (*created, *demolished)))
                .collect(),
            room_phases: phases.room_phases.clone(),
            units: file.project_units().as_ref().clone().ok().flatten(),
        })
    }

    /// The elements whose parameters the schedules need.
    pub(super) fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.members.values().flatten().copied()
    }

    /// Every schedule by its name, with its sheet or why it has none. `names`
    /// has the elements of the export.
    pub(super) fn outcomes(
        &self,
        values: &ElementParameters,
        names: &Names<'_>,
        unit: LengthUnit,
    ) -> Vec<Outcome> {
        // An element that isn't in the export has the names of another one of
        // its type.
        let mut names = names.clone();
        let by_type: BTreeMap<i64, (&str, &str)> = names
            .iter()
            .filter_map(|(id, named)| Some((*values.types.get(id)?, *named)))
            .collect();
        for (id, of) in &values.types {
            if let Some(named) = by_type.get(of) {
                names.entry(*id).or_insert(*named);
            }
        }
        let names = &names;
        let mut schedules: Vec<&Schedule> = self.schedules.schedules.values().collect();
        schedules.sort_by(|a, b| natural(&a.name, &b.name));
        schedules
            .into_iter()
            .map(|schedule| {
                let table = Table {
                    saved: self,
                    schedule,
                    values,
                    names,
                    unit,
                };
                match table.sheet() {
                    Ok(sheet) => Outcome::Written(sheet),
                    Err(why) => Outcome::LeftOut {
                        name: schedule.name.clone(),
                        why,
                    },
                }
            })
            .collect()
    }
}

/// What a number is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    /// A quantity, in this SI unit.
    Si(&'static str),
    Plain,
    /// A quantity as Revit saves it, in a unit that isn't known here.
    Internal,
}

/// What an element has for a field.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Unread,
    Empty,
    /// A text that was filled in once and is empty now. Elements that share a
    /// row share this, too: Revit gives them a row apart from those that never
    /// had a text.
    Emptied,
    Text(String),
    Integer(i64),
    Flag(bool),
    Number(f64, Of),
    /// A level's name and elevation.
    Level(String, f64),
}

impl Value {
    /// The order of Revit's rows. Unread values never get here.
    fn cmp(&self, other: &Self) -> Ordering {
        let number = |value: &Self| match value {
            Self::Integer(value) => Some(*value as f64),
            Self::Flag(value) => Some(f64::from(u8::from(*value))),
            Self::Number(value, _) => Some(*value),
            _ => None,
        };
        let rank = |value: &Self| match value {
            Self::Unread | Self::Empty => 0,
            Self::Emptied => 1,
            Self::Level(..) => 2,
            Self::Text(_) => 4,
            _ => 3,
        };
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => natural(a, b),
            (Self::Level(a, low), Self::Level(b, high)) => {
                low.total_cmp(high).then_with(|| natural(a, b))
            }
            _ => match (number(self), number(other)) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                _ => rank(self).cmp(&rank(other)),
            },
        }
    }

    /// [`Value::cmp`], and then the texts letter by letter, so that values
    /// which aren't the same never come out equal.
    fn cmp_exactly(&self, other: &Self) -> Ordering {
        self.cmp(other).then_with(|| match (self, other) {
            (Self::Text(a), Self::Text(b)) | (Self::Level(a, _), Self::Level(b, _)) => a.cmp(b),
            _ => Ordering::Equal,
        })
    }

    fn is_empty(&self) -> bool {
        matches!(self, Self::Empty | Self::Emptied)
    }

    /// Whether the text that Revit showed says the same, or `None` where that
    /// can't be told.
    fn says(&self, shown: &str) -> Option<bool> {
        match self {
            // A flag is "Yes" in the language of the file.
            Self::Unread | Self::Flag(_) => None,
            // Nothing may be shown as zero.
            Self::Empty if Shown::read(shown).is_some_and(|zero| zero.certain() == Some(0.0)) => {
                None
            }
            Self::Empty | Self::Emptied => Some(shown.is_empty()),
            Self::Text(text) | Self::Level(text, _) => Some(text == shown),
            Self::Integer(value) => number_says(*value as f64, Of::Plain, shown),
            Self::Number(value, of) => number_says(*value, *of, shown),
        }
    }
}

/// A number as Revit writes it: what it may mean, half of its last place, and
/// the sign of its unit.
struct Shown<'a> {
    readings: Vec<f64>,
    within: f64,
    sign: &'a str,
}

impl<'a> Shown<'a> {
    fn read(text: &'a str) -> Option<Self> {
        let text = text.trim();
        if text.ends_with(['"', '\'']) {
            return feet_and_inches(text);
        }
        let end = text
            .char_indices()
            .find(|(_, c)| !matches!(c, '0'..='9' | '.' | ',' | '-' | '+'))
            .map_or(text.len(), |(at, _)| at);
        let (digits, sign) = text.split_at(end);
        // A comma or a point may part thousands or decimals. Thousands have
        // three digits after each mark, and don't begin with a zero.
        let mut readings = Vec::new();
        let mut places = 0;
        for (thousands, decimal) in [(',', '.'), ('.', ',')] {
            let whole = digits.split(decimal).next().unwrap_or_default();
            let mut parts = whole.trim_start_matches(['-', '+']).split(thousands);
            let first = parts.next().unwrap_or_default();
            let rest: Vec<&str> = parts.collect();
            let begins = !first.is_empty() && first.len() <= 3 && !first.starts_with('0');
            if !rest.is_empty() && !(begins && rest.iter().all(|part| part.len() == 3)) {
                continue;
            }
            let plain = digits.replace(thousands, "").replace(decimal, ".");
            if let Ok(value) = plain.parse::<f64>() {
                let after = plain.split_once('.').map_or(0, |(_, after)| after.len());
                places = places.max(after);
                if !readings.contains(&value) {
                    readings.push(value);
                }
            }
        }
        (!readings.is_empty()).then(|| Self {
            readings,
            within: 0.5001 * 0.1f64.powi(i32::try_from(places).unwrap_or(9)),
            sign: sign.trim(),
        })
    }

    /// The one number that it can only mean.
    fn certain(&self) -> Option<f64> {
        match self.readings.as_slice() {
            [value] => Some(*value),
            _ => None,
        }
    }
}

/// The unit's sign of a text that is a number for certain.
fn sign_of(text: &str) -> Option<&str> {
    let shown = Shown::read(text)?;
    shown.certain()?;
    Some(shown.sign)
}

/// `5' - 2 1/4"` in feet.
fn feet_and_inches(text: &str) -> Option<Shown<'_>> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (feet, inches) = match rest.split_once('\'') {
        Some((feet, inches)) => (feet.trim().parse::<f64>().ok()?, inches),
        None => (0.0, rest),
    };
    let inches = inches.trim().trim_start_matches('-').trim();
    let mut total = 0.0;
    let mut within = 0.5;
    for part in inches.trim_end_matches('"').split_whitespace() {
        total += match part.split_once('/') {
            Some((above, below)) => {
                let below = below.parse::<f64>().ok().filter(|below| *below > 0.0)?;
                within = 0.5 / below;
                above.parse::<f64>().ok()? / below
            }
            None => part.parse::<f64>().ok()?,
        };
    }
    let value = feet + total / 12.0;
    Some(Shown {
        readings: vec![if negative { -value } else { value }],
        within: within * 1.001 / 12.0,
        sign: "'",
    })
}

/// Whether a text says the same as a number.
fn number_says(value: f64, of: Of, text: &str) -> Option<bool> {
    let shown = Shown::read(text)?;
    let near = |value: f64| {
        let mut readings = shown.readings.iter();
        readings.any(|reading| (reading - value).abs() <= shown.within)
    };
    match of {
        Of::Plain => shown.sign.is_empty().then(|| near(value)),
        Of::Internal => None,
        Of::Si(measures) => {
            let mut units = UNITS
                .iter()
                .filter(|unit| unit.measures == measures)
                .filter(|unit| shown.sign.is_empty() || unit.signs.contains(&shown.sign))
                .peekable();
            units.peek()?;
            Some(units.any(|unit| near(value * unit.in_si)))
        }
    }
}

/// Text by its letters, and numbers in it by their value: `W8x10` before
/// `W14x30`, as Revit sorts.
fn natural(a: &str, b: &str) -> Ordering {
    fn parts(text: &str) -> Vec<(bool, String)> {
        let mut parts: Vec<(bool, String)> = Vec::new();
        for c in text.chars() {
            let digit = c.is_ascii_digit();
            match parts.last_mut().filter(|(is, _)| *is == digit) {
                Some((_, part)) => part.extend(c.to_lowercase()),
                None => parts.push((digit, c.to_lowercase().collect())),
            }
        }
        parts
    }
    let (a, b) = (parts(a), parts(b));
    for ((digit_a, a), (digit_b, b)) in a.iter().zip(&b) {
        let order = if *digit_a && *digit_b {
            let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
            a.len().cmp(&b.len()).then_with(|| a.cmp(b))
        } else {
            a.cmp(b)
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// Why a schedule that needs `field` can't be worked out, with an element to
/// look at.
fn not_read(how: &str, field: &Field, unread: &[u64], of: usize) -> String {
    let heading = &field.heading;
    let one = unread.first().copied().unwrap_or_default();
    if unread.len() == of {
        format!("it is {how} by {heading}, which isn't read")
    } else {
        let some = unread.len();
        format!(
            "it is {how} by {heading}, which isn't read for {some} of its {of} elements, such as {one}"
        )
    }
}

/// Each element's values of the fields that a schedule is sorted by.
type Keys = BTreeMap<u64, Vec<Value>>;

/// A row that the definition gives.
enum Row {
    /// One element, or several that share a row.
    Elements(Vec<u64>),
    /// A line of text above or under a group, and its elements.
    Header(Value),
    Footer(Value, Sort, Vec<u64>),
    Total(Vec<u64>),
    Blank,
}

impl Row {
    fn elements(&self) -> Option<&[u64]> {
        match self {
            Self::Elements(elements) => Some(elements),
            _ => None,
        }
    }
}

/// What of a table that Revit saved says the same as the rows worked out.
#[derive(Default)]
struct Agreeing {
    texts: usize,
    /// The columns with such a text, by their place in the table.
    columns: BTreeSet<usize>,
    /// How many rows of elements have such a text.
    rows: usize,
    /// How many elements were added since Revit drew the table, and the rows
    /// as they were without them.
    added: usize,
    before: Vec<Row>,
}

impl Agreeing {
    /// The cells that Revit drew for each of `rows`. After elements were
    /// added, only a row of the same elements as before has any.
    fn drawn<'a>(&self, rows: &[Row], drawn: &'a [Vec<Drawn>]) -> Vec<&'a [Drawn]> {
        if self.added == 0 {
            return drawn.iter().map(Vec::as_slice).collect();
        }
        let before: BTreeMap<&[u64], &'a [Drawn]> = self
            .before
            .iter()
            .zip(drawn)
            .filter_map(|(row, cells)| Some((row.elements()?, cells.as_slice())))
            .collect();
        rows.iter()
            .map(|row| {
                let cells = row.elements().and_then(|elements| before.get(elements));
                cells.copied().unwrap_or(&[])
            })
            .collect()
    }
}

/// One schedule being worked out.
struct Table<'a> {
    saved: &'a Saved,
    schedule: &'a Schedule,
    values: &'a ElementParameters,
    names: &'a Names<'a>,
    unit: LengthUnit,
}

impl Table<'_> {
    fn sheet(&self) -> Result<Sheet, String> {
        let schedule = self.schedule;
        if let Some(apart) = schedule.apart.first() {
            return Err(match apart {
                Apart::Key => "it lists keys, not elements",
                Apart::Materials => "it is a material takeoff",
                Apart::LinkedFiles => "it has elements of linked files",
                Apart::Embedded => "it has another schedule in it",
                Apart::BySheet => "it shows only what is on its sheet",
                Apart::Template | Apart::InFamily => "it belongs to a template or a family",
            }
            .into());
        }
        let drawn = schedule.rows.get(schedule.heading_rows..).unwrap_or(&[]);
        if drawn.is_empty() {
            return Err("Revit saved no rows to check it against".into());
        }
        let mut members = self.members()?;
        let keys = self.keys(&members)?;
        members.sort_by(|a, b| {
            let order = self.compare(&keys, *a, *b, Value::cmp_exactly);
            order.then_with(|| a.cmp(b))
        });
        let agreeing = self.agreement(&members, &keys, drawn)?;
        let rows = self.rows(&members, &keys);
        let sheet = self.write(&rows, &agreeing.drawn(&rows, drawn), &keys, &agreeing);
        let mut cells = sheet.rows.iter().flatten();
        if cells.all(|cell| matches!(cell, Cell::Empty)) {
            return Err("none of its values is read".into());
        }
        Ok(sheet)
    }

    fn field(&self, id: i64) -> Result<&Field, String> {
        let mut fields = self.schedule.fields.iter();
        fields
            .find(|field| field.id == id)
            .ok_or_else(|| "it names a field that it doesn't have".into())
    }

    /// The elements that the schedule is of, after its phase and its filters.
    fn members(&self) -> Result<Vec<u64>, String> {
        let Some(all) = self.saved.members.get(&self.schedule.category) else {
            return Err("its elements aren't read".into());
        };
        let schemes = &self.saved.schedules.area_schemes;
        let in_scheme = |id: &u64| match &self.schedule.area_scheme {
            Some(scheme) => schemes.get(id) == Some(scheme),
            None => true,
        };
        let mut members: Vec<u64> = all
            .iter()
            .copied()
            .filter(|id| in_scheme(id) && self.in_phase(*id))
            .collect();
        for filter in &self.schedule.filters {
            let field = self.field(filter.field)?;
            let of = members.len();
            let mut kept = Vec::with_capacity(of);
            let mut unread = Vec::new();
            for id in members {
                let raw = self.raw(id, field);
                let raw = raw.filter(|raw| is_shown_as_saved(raw.parameter_id));
                match passes(raw, &self.proven(id, field), filter) {
                    Some(true) => kept.push(id),
                    Some(false) => {}
                    None => unread.push(id),
                }
            }
            if !unread.is_empty() {
                return Err(not_read("filtered", field, &unread, of));
            }
            members = kept;
        }
        Ok(members)
    }

    /// Whether the schedule's phase and phase filter show an element.
    fn in_phase(&self, id: u64) -> bool {
        let saved = self.saved;
        let Some(phase) = self.schedule.phase else {
            return true;
        };
        match self.schedule.category {
            OST_AREAS => return true,
            OST_ROOMS | OST_MEP_SPACES => {
                return saved.room_phases.get(&id).is_none_or(|of| *of == phase);
            }
            _ => {}
        }
        let filter = self.schedule.phase_filter;
        let filter = filter.and_then(|filter| saved.schedules.phase_filters.get(&filter));
        let at = |phase: i64| saved.phases.iter().position(|of| *of == phase);
        let (Some(filter), Some(now), Some((created, demolished))) =
            (filter, at(phase), saved.phased.get(&id))
        else {
            return true;
        };
        let (Some(created), demolished) = (at(*created), at(*demolished)) else {
            return true;
        };
        let gone_now = demolished == Some(now);
        match created.cmp(&now) {
            Ordering::Greater => false,
            _ if demolished.is_some_and(|gone| gone < now) => false,
            Ordering::Equal if gone_now => filter.temporary,
            Ordering::Equal => filter.new,
            Ordering::Less if gone_now => filter.demolished,
            Ordering::Less => filter.existing,
        }
    }

    fn raw(&self, id: u64, field: &Field) -> Option<&ElementParameter> {
        let mut own = self.values.elements.get(&id)?.iter();
        own.find(|own| own.parameter_id == field.parameter_id)
    }

    /// What `id` has for `field`, where that is what Revit shows.
    fn proven(&self, id: u64, field: &Field) -> Value {
        if is_shown_as_saved(field.parameter_id) {
            self.value(id, field)
        } else {
            Value::Unread
        }
    }

    /// What is saved on `id` for `field`.
    fn value(&self, id: u64, field: &Field) -> Value {
        if !matches!(field.source, Source::Element | Source::Type) {
            return Value::Unread;
        }
        let Some(own) = self.raw(id, field) else {
            return self.missing(id, field);
        };
        let value = &own.value;
        if let Some(flag) = value.as_bool() {
            return Value::Flag(flag);
        }
        if own.storage_type == "ElementId" {
            let Some(target) = value.as_i64() else {
                return Value::Unread;
            };
            // Revit shows something here, such as `<By Category>` for a
            // material or the level that an element's host is on.
            if target == -1 {
                return Value::Unread;
            }
            let Some(name) = own.target_name.clone() else {
                return Value::Unread;
            };
            if let Some(elevation) = self.saved.schedules.elevations.get(&target) {
                return Value::Level(name, *elevation);
            }
            return match (own.parameter_id, &own.target_family) {
                (FAMILY_AND_TYPE, Some(family)) => Value::Text(format!("{family}: {name}")),
                (FAMILY, Some(family)) => Value::Text(family.clone()),
                (FAMILY_AND_TYPE | FAMILY, None) => Value::Unread,
                _ => Value::Text(name),
            };
        }
        if let Some(text) = value.as_str() {
            return if text.is_empty() {
                Value::Emptied
            } else {
                Value::Text(text.into())
            };
        }
        if own.storage_type == "Integer" {
            return value.as_i64().map_or(Value::Unread, Value::Integer);
        }
        match (own.si_value, own.si_unit, value.as_f64()) {
            (Some(si), Some(unit), _) => Value::Number(si, Of::Si(unit)),
            (_, _, Some(saved)) if is_plain_number(own) => Value::Number(saved, Of::Plain),
            (_, _, Some(saved)) => Value::Number(saved, Of::Internal),
            _ => Value::Unread,
        }
    }

    /// What an element has that doesn't list the parameter: nothing, but only
    /// where a value would have been read if there were one.
    fn missing(&self, id: u64, field: &Field) -> Value {
        if let Some((family, name)) = self.names.get(&id) {
            match field.parameter_id {
                FAMILY => return Value::Text((*family).into()),
                TYPE => return Value::Text((*name).into()),
                FAMILY_AND_TYPE => return Value::Text(format!("{family}: {name}")),
                _ => {}
            }
        }
        let Some(all) = self.values.elements.get(&id) else {
            return Value::Unread;
        };
        let of_type = |own: &ElementParameter| own.level == ParameterLevel::Type;
        let read = field.source == Source::Element || all.iter().any(of_type);
        let listed = if field.parameter_id > 0 {
            !self.values.unresolved.contains(&id)
        } else {
            GIVEN.contains(&field.parameter_id)
        };
        if read && listed {
            Value::Empty
        } else {
            Value::Unread
        }
    }

    fn keys(&self, members: &[u64]) -> Result<Keys, String> {
        let mut keys: Keys = members.iter().map(|id| (*id, Vec::new())).collect();
        for sort in &self.schedule.sorts {
            let field = self.field(sort.field)?;
            let mut unread = Vec::new();
            for (id, key) in &mut keys {
                let value = self.proven(*id, field);
                if value == Value::Unread {
                    unread.push(*id);
                }
                key.push(value);
            }
            if !unread.is_empty() {
                return Err(not_read("sorted", field, &unread, members.len()));
            }
        }
        Ok(keys)
    }

    fn compare(&self, keys: &Keys, a: u64, b: u64, by: fn(&Value, &Value) -> Ordering) -> Ordering {
        let sorts = self.schedule.sorts.iter();
        let pairs = keys[&a].iter().zip(&keys[&b]).zip(sorts);
        pairs
            .map(|((a, b), sort)| {
                let order = by(a, b);
                if sort.descending {
                    order.reverse()
                } else {
                    order
                }
            })
            .find(|order| *order != Ordering::Equal)
            .unwrap_or(Ordering::Equal)
    }

    /// The rows of `members`, which are alike in the first `depth` fields.
    fn group(&self, members: &[u64], depth: usize, keys: &Keys, rows: &mut Vec<Row>) {
        let Some(sort) = self.schedule.sorts.get(depth) else {
            if self.schedule.itemized {
                rows.extend(members.iter().map(|id| Row::Elements(vec![*id])));
            } else if !members.is_empty() {
                rows.push(Row::Elements(members.to_vec()));
            }
            return;
        };
        let alike = |a: &u64, b: &u64| keys[a][depth] == keys[b][depth];
        let mut groups = members.chunk_by(alike).peekable();
        while let Some(group) = groups.next() {
            let name = || keys[&group[0]][depth].clone();
            if sort.header {
                rows.push(Row::Header(name()));
            }
            self.group(group, depth + 1, keys, rows);
            if sort.footer {
                rows.push(Row::Footer(name(), *sort, group.to_vec()));
            }
            if sort.blank_line && groups.peek().is_some() {
                rows.push(Row::Blank);
            }
        }
    }

    fn shown_fields(&self) -> impl Iterator<Item = &Field> {
        self.schedule.fields.iter().filter(|field| !field.hidden)
    }

    /// The value of a field for all elements of a row together, or `None`
    /// where they differ.
    fn shared(&self, members: &[u64], field: &Field) -> Option<Value> {
        if field.source == Source::Count {
            return Some(Value::Integer(i64::try_from(members.len()).ok()?));
        }
        let values: Vec<Value> = members.iter().map(|id| self.value(*id, field)).collect();
        let first = values.first()?;
        if values.contains(&Value::Unread) {
            return Some(Value::Unread);
        }
        if values.len() > 1 && field.totals {
            let mut sum = None;
            for value in &values {
                match (value, &mut sum) {
                    (Value::Empty | Value::Emptied, _) => {}
                    (Value::Number(value, of), None) => sum = Some((*value, *of)),
                    (Value::Number(value, of), Some((sum, all))) if of == all => *sum += value,
                    _ => return Some(Value::Unread),
                }
            }
            return Some(sum.map_or(Value::Empty, |(sum, of)| Value::Number(sum, of)));
        }
        values
            .iter()
            .all(|value| value == first)
            .then(|| first.clone())
    }

    /// The rows of `members`, which are in their order.
    fn rows(&self, members: &[u64], keys: &Keys) -> Vec<Row> {
        let mut rows = Vec::new();
        self.group(members, 0, keys, &mut rows);
        if self.schedule.grand_total.is_some() {
            rows.push(Row::Total(members.to_vec()));
        }
        rows
    }

    /// What of Revit's table says the same as the rows of `members`. Revit
    /// draws the table again only when the schedule is opened, so elements
    /// that were added since aren't in it. They are the newest, those with
    /// the highest ElementIds, and were made in other sessions than all the
    /// rest. Without them, the rows have to be those of the table, and each
    /// has to have a text that says the same.
    fn agreement(
        &self,
        members: &[u64],
        keys: &Keys,
        drawn: &[Vec<Drawn>],
    ) -> Result<Agreeing, String> {
        let why = match self.check(&self.rows(members, keys), drawn) {
            Ok(agreeing) => return Ok(agreeing),
            Err(why) => why,
        };
        let sessions = &self.values.sessions;
        let mut newest = members.to_vec();
        newest.sort_unstable_by(|a, b| b.cmp(a));
        newest.truncate((members.len() / 10).clamp(1, MOST_ADDED));
        let mut later: BTreeSet<Option<&u32>> = BTreeSet::from([None]);
        for (at, first) in newest.iter().enumerate() {
            later.insert(sessions.get(first));
            let older: Vec<u64> = members.iter().copied().filter(|id| id < first).collect();
            if older.iter().any(|id| later.contains(&sessions.get(id))) {
                continue;
            }
            let rows = self.rows(&older, keys);
            if rows.len() != drawn.len() {
                continue;
            }
            let Ok(mut agreeing) = self.check(&rows, drawn) else {
                continue;
            };
            let of_elements = |row: &&Row| matches!(row, Row::Elements(_));
            if agreeing.rows == rows.iter().filter(of_elements).count() && agreeing.rows > 0 {
                agreeing.added = at + 1;
                agreeing.before = rows;
                return Ok(agreeing);
            }
        }
        Err(why)
    }

    /// What of Revit's table says the same as the rows, where they are its
    /// rows and no text says something else.
    fn check(&self, rows: &[Row], drawn: &[Vec<Drawn>]) -> Result<Agreeing, String> {
        if rows.len() != drawn.len() {
            return Err(format!(
                "it comes out with {} rows, and Revit's table has {}",
                rows.len(),
                drawn.len()
            ));
        }
        let mut agreeing = Agreeing::default();
        for (at, (row, cells)) in rows.iter().zip(drawn).enumerate() {
            match self.row_agrees(row, cells, &mut agreeing.columns) {
                Some(texts) => {
                    agreeing.texts += texts;
                    if texts > 0 && matches!(row, Row::Elements(_)) {
                        agreeing.rows += 1;
                    }
                }
                None => {
                    return Err(format!(
                        "row {} comes out unlike the one that Revit saved",
                        at + 1
                    ));
                }
            }
        }
        Ok(agreeing)
    }

    /// How many texts of a drawn row say the same as `row`, or `None` where
    /// one says something else or it is another kind of row. The columns with
    /// such a text go into `columns`.
    fn row_agrees(
        &self,
        row: &Row,
        cells: &[Drawn],
        columns: &mut BTreeSet<usize>,
    ) -> Option<usize> {
        let of_elements = cells
            .iter()
            .any(|cell| matches!(cell, Drawn::Editable | Drawn::Computed(_)));
        let texts: Vec<&str> = cells
            .iter()
            .map(|cell| match cell {
                Drawn::Text(text) | Drawn::Computed(text) => text.as_str(),
                _ => "",
            })
            .collect();
        let first = texts.first().copied().unwrap_or_default();
        // What can't be told counts for nothing, and against nothing.
        let one = |says: Option<bool>| match says {
            Some(true) => Some(1),
            Some(false) => None,
            None => Some(0),
        };
        let totals = |title: Option<String>, members: &[u64]| {
            let mut agreeing = one(title.map(|title| title == first))?;
            for (field, text) in self.shown_fields().zip(&texts).skip(1) {
                if !text.is_empty() && (field.totals || field.source == Source::Count) {
                    let total = self.shared(members, field);
                    agreeing += one(total.and_then(|total| total.says(text)))?;
                }
            }
            Some(agreeing)
        };
        let count = |members: &[u64]| members.len().to_string();
        match row {
            Row::Elements(members) if of_elements => {
                let mut agreeing = 0;
                for (at, (field, cell)) in self.shown_fields().zip(cells).enumerate() {
                    let Drawn::Computed(text) = cell else {
                        continue;
                    };
                    if !text.is_empty() {
                        let same = match self.shared(members, field) {
                            Some(value) => one(value.says(text))?,
                            // Elements that differ: Revit says so.
                            None => one(Some(text.starts_with('<')))?,
                        };
                        // On an itemized schedule every element row has Count 1
                        // by construction: a mismatch still rejects the row,
                        // but "1" proves nothing about which element sits here.
                        if !(self.schedule.itemized && field.source == Source::Count) {
                            if same > 0 {
                                columns.insert(at);
                            }
                            agreeing += same;
                        }
                    }
                }
                Some(agreeing)
            }
            _ if of_elements => None,
            Row::Elements(_) => None,
            Row::Blank | Row::Header(Value::Empty | Value::Emptied) => {
                texts.iter().all(|text| text.is_empty()).then_some(0)
            }
            Row::Header(name) => one(name.says(first)),
            Row::Footer(name, sort, members) => {
                let title = match (sort.footer_title, sort.footer_count, name) {
                    (false, true, _) => Some(count(members)),
                    (true, true, Value::Text(name) | Value::Level(name, _)) => {
                        Some(format!("{name}: {}", count(members)))
                    }
                    (true, false, Value::Text(name) | Value::Level(name, _)) => Some(name.clone()),
                    // How a number or an empty name is written isn't known.
                    _ => None,
                };
                totals(title, members)
            }
            Row::Total(members) => {
                let total = self.schedule.grand_total.as_ref()?;
                let title = match (&total.title, total.count) {
                    (Some(title), true) => Some(format!("{title}: {}", count(members))),
                    (Some(title), false) => Some(title.clone()),
                    (None, true) => Some(count(members)),
                    (None, false) => None,
                };
                totals(title, members)
            }
        }
    }

    /// The unit that a column shows numbers of `measures` in.
    fn unit_of(&self, field: &Field, measures: &str, texts: &[&str]) -> ShownIn {
        let spec = match measures {
            "m" => "autodesk.spec.aec:length",
            "m2" => "autodesk.spec.aec:area",
            "m3" => "autodesk.spec.aec:volume",
            _ => "autodesk.spec.aec:angle",
        };
        let project = self.saved.units.as_ref();
        let project = project.and_then(|units| units.unit_of(spec));
        let named = match &field.format {
            Some(format) => Some((format.unit.as_str(), Some(format.accuracy))),
            None => project.map(|unit| (unit.unit.as_str(), unit.accuracy)),
        };
        let mut known = UNITS.iter().filter(|unit| unit.measures == measures);
        if let Some((id, accuracy)) = named {
            let id = unversioned(id);
            let id = id.rsplit(':').next().unwrap_or(id);
            if let Some(unit) = known.clone().find(|unit| unit.id == id) {
                let places = match accuracy {
                    _ if unit.id.contains("ractional") => 3,
                    Some(step) if step > 0.0 => (-step.log10()).ceil().clamp(0.0, 6.0) as u8,
                    _ => 2,
                };
                return ShownIn {
                    unit,
                    places,
                    named: true,
                };
            }
        }
        // Before Revit 2021 no unit is named, but the cells may show it.
        let shown = texts.iter().find_map(|text| {
            let shown = Shown::read(text)?;
            known.clone().find(|unit| unit.signs.contains(&shown.sign))
        });
        let feet = self.unit == LengthUnit::Feet;
        let usual = known.find(|unit| match unit.id {
            "feet" | "squareFeet" | "cubicFeet" => feet,
            "meters" | "squareMeters" | "cubicMeters" => !feet,
            "degrees" => true,
            _ => false,
        });
        ShownIn {
            unit: shown.or(usual).unwrap_or(&UNITS[3]),
            places: 3,
            named: false,
        }
    }

    /// Which rows are their elements' for certain, without relying on row
    /// position: those whose agreeing saved texts identify them uniquely in
    /// the whole table. A row with no agreeing saved text, or one whose
    /// agreeing texts match another row's, never copies unread cells from
    /// Revit's saved table.
    fn alone(&self, rows: &[(&[u64], &[Drawn])]) -> Vec<bool> {
        struct AgreedColumn<'a> {
            values: Vec<Value>,
            texts: Vec<&'a str>,
        }
        // Columns where every row has an agreeing saved text (not itemized
        // Count "1", which is identical on every row).
        let mut columns: Vec<AgreedColumn<'_>> = Vec::new();
        for (at, field) in self.shown_fields().enumerate() {
            if self.schedule.itemized && field.source == Source::Count {
                continue;
            }
            let agreed: Option<Vec<(Value, &str)>> = rows
                .iter()
                .map(|(members, drawn)| {
                    let Some(Drawn::Computed(text)) = drawn.get(at) else {
                        return None;
                    };
                    let value = self.shared(members, field)?;
                    let agrees = value.says(text) == Some(true);
                    (agrees && (!text.is_empty() || value.is_empty()))
                        .then_some((value, text.as_str()))
                })
                .collect();
            if let Some(agreed) = agreed {
                let (values, texts) = agreed.into_iter().unzip();
                columns.push(AgreedColumn { values, texts });
            }
        }
        if columns.is_empty() {
            return vec![false; rows.len()];
        }
        let signatures: Vec<Vec<&str>> = (0..rows.len())
            .map(|row| columns.iter().map(|col| col.texts[row]).collect())
            .collect();
        let mut times: BTreeMap<&[&str], usize> = BTreeMap::new();
        for sig in &signatures {
            if sig.iter().any(|text| !text.is_empty()) {
                *times.entry(sig.as_slice()).or_default() += 1;
            }
        }
        let has_number = columns.iter().any(|col| {
            col.values
                .iter()
                .any(|value| matches!(value, Value::Number(..)))
        });
        signatures
            .iter()
            .enumerate()
            .map(|(row, sig)| {
                if sig.iter().all(|text| text.is_empty()) || times.get(sig.as_slice()) != Some(&1) {
                    return false;
                }
                if !has_number {
                    return true;
                }
                // Where a column is a rounded number, confirm no other row's
                // value could also agree with this row's saved texts.
                (0..rows.len()).all(|other| {
                    other == row
                        || columns
                            .iter()
                            .zip(sig)
                            .any(|(col, text)| col.values[other].says(text) == Some(false))
                })
            })
            .collect()
    }

    fn write(&self, rows: &[Row], drawn: &[&[Drawn]], keys: &Keys, agreeing: &Agreeing) -> Sheet {
        let of_elements: Vec<(&[u64], &[Drawn])> = rows
            .iter()
            .zip(drawn)
            .filter_map(|(row, cells)| Some((row.elements()?, *cells)))
            .collect();
        let alone = self.alone(&of_elements);

        let mut columns = Vec::new();
        let mut cells: Vec<Vec<Cell>> = vec![Vec::new(); of_elements.len()];
        let mut unread = Vec::new();
        // The sheet has the rows of elements only: lines between them would
        // be in the way of sorting and filtering. What they name becomes a
        // column, where it isn't one already.
        for (depth, sort) in self.schedule.sorts.iter().enumerate() {
            let Ok(field) = self.field(sort.field) else {
                continue;
            };
            if field.hidden && (sort.header || sort.footer_title) {
                let values = of_elements
                    .iter()
                    .map(|(members, _)| (Some(keys[&members[0]][depth].clone()), None))
                    .collect();
                self.column(field, values, &mut columns, &mut cells);
            }
        }
        for (at, field) in self.shown_fields().enumerate() {
            let proven = field.source == Source::Count
                || is_shown_as_saved(field.parameter_id)
                || agreeing.columns.contains(&at);
            let values: Vec<(Option<Value>, Option<&str>)> = of_elements
                .iter()
                .zip(&alone)
                .map(|((members, drawn), alone)| {
                    let text = match drawn.get(at) {
                        Some(Drawn::Computed(text)) if *alone && !text.is_empty() => {
                            Some(text.as_str())
                        }
                        _ => None,
                    };
                    let value = if proven {
                        self.shared(members, field)
                    } else {
                        Some(Value::Unread)
                    };
                    (value, text)
                })
                .collect();
            let first = columns.len();
            let read = values
                .iter()
                .any(|(value, _)| *value != Some(Value::Unread));
            self.column(field, values, &mut columns, &mut cells);
            let filled = |row: &Vec<Cell>| row.get(first).is_some_and(|cell| *cell != Cell::Empty);
            if !read && !cells.iter().any(filled) {
                unread.push(field.heading.as_str());
            }
        }
        let mut notes = vec![
            if self.schedule.itemized {
                "A schedule saved in the project, with a row for each element.".to_string()
            } else {
                "A schedule saved in the project. Elements that are alike share a row, as in Revit."
                    .to_string()
            },
            match agreeing.texts {
                0 => "It has as many rows as the table that Revit saved with it. That table has \
                      no value to compare."
                    .to_string(),
                1 => "It has the rows of the table that Revit saved with it. The one value that \
                      can be compared is the same."
                    .to_string(),
                some => format!(
                    "It has the rows of the table that Revit saved with it. The {some} values \
                     that can be compared are the same."
                ),
            },
        ];
        if agreeing.added > 0 {
            notes.push(match agreeing.added {
                1 => "The newest element isn't in that table.".to_string(),
                added => format!("The {added} newest elements aren't in that table."),
            });
        }
        if !unread.is_empty() {
            notes.push(format!(
                "Not read, and so left empty: {}.",
                unread.join(", ")
            ));
        }
        Sheet {
            name: self.schedule.name.clone(),
            title: Some(self.schedule.name.clone()),
            notes,
            columns,
            frozen_columns: 0,
            rows: cells,
        }
    }

    /// Adds a column with its values, each with the text that Revit showed
    /// where that may stand in for it.
    fn column(
        &self,
        field: &Field,
        values: Vec<(Option<Value>, Option<&str>)>,
        columns: &mut Vec<Column>,
        rows: &mut [Vec<Cell>],
    ) {
        let kind = values.iter().find_map(|(value, _)| match value {
            Some(Value::Number(_, of)) => Some(*of),
            _ => None,
        });
        let texts: Vec<&str> = values.iter().filter_map(|(_, text)| *text).collect();
        let unit = match kind {
            Some(Of::Si(measures)) => Some(self.unit_of(field, measures, &texts)),
            _ => None,
        };
        // The unit of all texts, where they are numbers of one unit.
        let one_sign = || {
            let mut signs = texts.iter().map(|text| sign_of(text));

            let first = signs.next()??;
            signs.all(|sign| sign == Some(first)).then_some(first)
        };
        // Numbers in Revit's own unit say little. Its texts take their place
        // where every number has one. For an unread column (`kind == None`),
        // require a unit sign so bare digit identifiers like room or space
        // numbers ("102", "001") stay text rather than turning into numbers.
        let has_text = |(value, text): &(Option<Value>, Option<&str>)| {
            text.is_some() || !matches!(value, Some(Value::Number(..)))
        };
        let as_shown = match kind {
            None => one_sign().filter(|sign| !sign.is_empty()),
            Some(Of::Internal) if values.iter().all(has_text) => one_sign(),
            _ => None,
        };
        let suffix = match (unit, as_shown, kind) {
            (Some(shown), ..) => shown.unit.signs[0],
            (None, Some("'"), _) => "ft",
            (None, Some(sign), _) => sign,
            (None, None, Some(Of::Internal)) => "Revit's own unit",
            _ => "",
        };
        let mut heading = field.groups.join(": ");
        if !heading.is_empty() {
            heading.push_str(": ");
        }
        heading.push_str(&field.heading);
        if !suffix.is_empty() {
            heading.push_str(&format!(" ({suffix})"));
        }
        columns.push(Column {
            heading,
            format: match unit {
                Some(shown) => Format::Decimals(shown.places),
                None => Format::General,
            },
        });
        let number = |value: f64| Cell::Number((value * 1e9).round() / 1e9);
        // What a text says, where the column is of what it says.
        let said = |text: &str| match (unit, as_shown, kind) {
            (Some(ShownIn { unit, named, .. }), ..) => {
                let shown = Shown::read(text)?;
                let mut known = UNITS.iter().filter(|of| of.measures == unit.measures);
                let of = match shown.sign {
                    "" => named.then_some(unit)?,
                    sign => known.find(|of| of.signs.contains(&sign))?,
                };
                Some(number(shown.certain()? / of.in_si * unit.in_si))
            }
            (None, Some(_), _) => Some(number(Shown::read(text)?.certain()?)),
            (None, None, None) => Some(Cell::Text(text.into())),
            _ => None,
        };
        for ((value, text), row) in values.into_iter().zip(rows) {
            row.push(match value {
                Some(Value::Unread) => text.and_then(said).unwrap_or_default(),
                Some(Value::Number(..)) if as_shown.is_some() => {
                    text.and_then(said).unwrap_or_default()
                }
                Some(Value::Number(value, _)) => {
                    number(value * unit.map_or(1.0, |shown| shown.unit.in_si))
                }
                Some(Value::Empty | Value::Emptied) => Cell::Empty,
                Some(Value::Text(text) | Value::Level(text, _)) => Cell::Text(text),
                Some(Value::Integer(value)) => Cell::Integer(value),
                Some(Value::Flag(value)) => Cell::Flag(value),
                None => Cell::Text("<varies>".into()),
            });
        }
    }
}

/// Whether an element passes a filter, or `None` where that can't be told.
fn passes(raw: Option<&ElementParameter>, value: &Value, filter: &Filter) -> Option<bool> {
    if *value == Value::Unread && !matches!(filter.value, FilterValue::Element(_)) {
        return None;
    }
    let empty = value.is_empty();
    let order = |other: f64| match value {
        Value::Integer(value) => Some((*value as f64).total_cmp(&other)),
        Value::Flag(value) => Some(f64::from(u8::from(*value)).total_cmp(&other)),
        // Filters hold numbers as Revit saves them.
        Value::Number(..) => {
            let saved = raw?.value.as_f64()?;
            Some(if (saved - other).abs() <= 1e-9 * other.abs().max(1.0) {
                Ordering::Equal
            } else {
                saved.total_cmp(&other)
            })
        }
        _ => None,
    };
    let by_order = |order: Option<Ordering>| match (filter.rule, order) {
        (Rule::Equal, order) => Some(order == Some(Ordering::Equal)),
        (Rule::NotEqual, order) => Some(order != Some(Ordering::Equal)),
        // An element without a value is neither above nor below one.
        (_, None) => empty.then_some(false),
        (Rule::Greater, Some(order)) => Some(order.is_gt()),
        (Rule::GreaterOrEqual, Some(order)) => Some(order.is_ge()),
        (Rule::Less, Some(order)) => Some(order.is_lt()),
        (Rule::LessOrEqual, Some(order)) => Some(order.is_le()),
        _ => None,
    };
    match &filter.value {
        _ if filter.rule == Rule::HasValue => Some(!empty),
        FilterValue::Element(id) => {
            let own = match raw {
                Some(own) => own.value.as_i64()?,
                None if empty => -1,
                None => return None,
            };
            // A level is compared by its height, which needs both.
            match filter.rule {
                Rule::Equal => Some(own == *id),
                Rule::NotEqual => Some(own != *id),
                _ => None,
            }
        }
        FilterValue::Text(text) => {
            let own = match value {
                Value::Text(own) | Value::Level(own, _) => own.to_lowercase(),
                Value::Empty | Value::Emptied => String::new(),
                _ => return None,
            };
            let text = text.to_lowercase();
            Some(match filter.rule {
                Rule::Equal => own == text,
                Rule::NotEqual => own != text,
                Rule::Contains => own.contains(&text),
                Rule::NotContains => !own.contains(&text),
                Rule::BeginsWith => own.starts_with(&text),
                Rule::NotBeginsWith => !own.starts_with(&text),
                Rule::EndsWith => own.ends_with(&text),
                Rule::NotEndsWith => !own.ends_with(&text),
                _ => return None,
            })
        }
        FilterValue::Integer(other) => by_order(order(*other as f64)),
        FilterValue::Number(other) => by_order(order(*other)),
        FilterValue::Nothing => None,
    }
}
