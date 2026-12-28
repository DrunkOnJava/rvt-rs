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

use super::{Cell, Column, Format, Sheet};
use crate::RevitFile;
use crate::ifc::schedule_csv::LengthUnit;
use crate::native_element_parameters::{ElementParameter, ElementParameters};
use crate::native_phases::PhaseFilter;
use crate::native_project_units::{ProjectUnits, unversioned};
use crate::native_schedules::{
    self, Apart, Cell as Drawn, Field, Filter, FilterValue, Rule, Schedule, Schedules, Sort, Source,
};
use crate::partition_element_records::{
    OST_ROOMS, PartitionElementRecord, scan_category_records_multi,
};
use crate::{elem_table, partition_element_records_2023};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const OST_AREAS: i64 = -2_003_200;
const OST_MEP_SPACES: i64 = -2_003_600;
const OST_REVISIONS: i64 = -2_006_070;
const FAMILY_AND_TYPE: i64 = -1_002_052;
const FAMILY: i64 = -1_002_051;

/// Built-in texts that are saved only where they were given one: an element
/// without one has none. Any other built-in parameter that an element's
/// record doesn't show may have a value that isn't read.
const GIVEN: [i64; 22] = [
    -1_001_203, -1_001_205, -1_001_206, -1_001_208, -1_001_210, -1_001_405, -1_002_500, -1_006_900,
    -1_006_901, -1_006_903, -1_006_904, -1_006_905, -1_006_906, -1_006_907, -1_006_909, -1_010_103,
    -1_010_104, -1_010_105, -1_010_106, -1_010_108, -1_010_109, -1_140_078,
];

/// What a unit is called in Revit, how it is written, what it measures, and
/// how many of it make one of the SI unit.
struct Unit {
    id: &'static str,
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

const FOOT: f64 = 0.3048;

/// The first sign is the one a heading gets.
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
    phases: Arc<PhaseFilter>,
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
        Ok(Self {
            schedules,
            members,
            phases: file.memoised_phase_filter(),
            units: file.project_units().as_ref().clone().ok().flatten(),
        })
    }

    /// The elements whose parameters the schedules need.
    pub(super) fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.members.values().flatten().copied()
    }

    /// Every schedule by its name, with its sheet or why it has none.
    pub(super) fn outcomes(&self, values: &ElementParameters, unit: LengthUnit) -> Vec<Outcome> {
        let mut schedules: Vec<&Schedule> = self.schedules.schedules.values().collect();
        schedules.sort_by(|a, b| natural(&a.name, &b.name));
        schedules
            .into_iter()
            .map(|schedule| {
                let table = Table {
                    saved: self,
                    schedule,
                    values,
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

/// What an element has for a field.
#[derive(Debug, Clone, PartialEq)]
enum Value {
    Unread,
    Empty,
    Text(String),
    Integer(i64),
    Flag(bool),
    /// With the SI unit it is in, or as Revit saves it.
    Number(f64, Option<&'static str>),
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
            Self::Level(..) => 1,
            Self::Text(_) => 3,
            _ => 2,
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

    /// Whether the text that Revit showed says the same, or `None` where that
    /// can't be told.
    fn says(&self, shown: &str) -> Option<bool> {
        match self {
            Self::Unread => None,
            Self::Empty => Some(shown.is_empty()),
            Self::Text(text) | Self::Level(text, _) => Some(text == shown),
            // "Yes" in the language of the file.
            Self::Flag(_) => None,
            Self::Integer(value) => number_says(*value as f64, None, shown),
            Self::Number(value, measures) => number_says(*value, *measures, shown),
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
        // A comma or a point may part thousands or decimals.
        let mut readings = Vec::new();
        let mut places = 0;
        for (thousands, decimal) in [(',', '.'), ('.', ',')] {
            let plain = digits.replace(thousands, "").replace(decimal, ".");
            if let Ok(value) = plain.parse::<f64>() {
                let after = plain.split_once('.').map_or(0, |(_, after)| after.len());
                places = places.max(after);
                readings.push(value);
            }
        }
        (!readings.is_empty()).then(|| Self {
            readings,
            within: 0.5001 * 0.1f64.powi(i32::try_from(places).unwrap_or(9)),
            sign: sign.trim(),
        })
    }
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

/// Whether `shown` is `value`, which is in the SI unit `measures`.
fn number_says(value: f64, measures: Option<&str>, shown: &str) -> Option<bool> {
    let shown = Shown::read(shown)?;
    let near = |value: f64| {
        let mut readings = shown.readings.iter();
        readings.any(|reading| (reading - value).abs() <= shown.within)
    };
    let Some(measures) = measures else {
        // Without a unit a number is itself. With one, its factor isn't known.
        return shown.sign.is_empty().then(|| near(value));
    };
    let mut units = UNITS
        .iter()
        .filter(|unit| unit.measures == measures)
        .filter(|unit| shown.sign.is_empty() || unit.signs.contains(&shown.sign))
        .peekable();
    units.peek()?;
    Some(units.any(|unit| near(value * unit.in_si)))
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

/// One schedule being worked out.
struct Table<'a> {
    saved: &'a Saved,
    schedule: &'a Schedule,
    values: &'a ElementParameters,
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
        let members = self.members()?;
        let keys = self.keys(&members)?;
        let mut order: Vec<u64> = members;
        order.sort_by(|a, b| self.compare(&keys, *a, *b).then_with(|| a.cmp(b)));
        let mut rows = Vec::new();
        self.group(&order, 0, &keys, &mut rows);
        if schedule.grand_total.is_some() {
            rows.push(Row::Total(order.clone()));
        }
        self.check(&rows, drawn)?;
        Ok(self.write(&rows, drawn, &keys))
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
        let mut members: Vec<u64> = all
            .iter()
            .copied()
            .filter(|id| self.in_phase(*id))
            .collect();
        for filter in &self.schedule.filters {
            let field = self.field(filter.field)?;
            let mut kept = Vec::with_capacity(members.len());
            for id in members {
                let passes = passes(self.raw(id, field), &self.value(id, field), filter)
                    .ok_or_else(|| {
                        format!("it is filtered by {}, which isn't read", field.heading)
                    })?;
                if passes {
                    kept.push(id);
                }
            }
            members = kept;
        }
        Ok(members)
    }

    /// Whether the schedule's phase and phase filter show an element.
    fn in_phase(&self, id: u64) -> bool {
        let phases = &self.saved.phases;
        let Some(phase) = self.schedule.phase else {
            return true;
        };
        match self.schedule.category {
            OST_AREAS => return true,
            OST_ROOMS | OST_MEP_SPACES => {
                return phases.room_phases.get(&id).is_none_or(|of| *of == phase);
            }
            _ => {}
        }
        let filter = self
            .schedule
            .phase_filter
            .and_then(|filter| self.saved.schedules.phase_filters.get(&filter));
        let at = |phase: i64| phases.order.iter().position(|of| *of == phase);
        let own = phases.phased.binary_search_by_key(&id, |(id, ..)| *id);
        let (Some(filter), Some(now), Ok(own)) = (filter, at(phase), own) else {
            return true;
        };
        let (_, created, demolished) = phases.phased[own];
        let (Some(created), demolished) = (at(created), at(demolished)) else {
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

    fn value(&self, id: u64, field: &Field) -> Value {
        if !matches!(field.source, Source::Element | Source::Type) {
            return Value::Unread;
        }
        let Some(own) = self.raw(id, field) else {
            let none = self.values.elements.contains_key(&id)
                && (field.parameter_id > 0 || GIVEN.contains(&field.parameter_id));
            return if none { Value::Empty } else { Value::Unread };
        };
        let value = &own.value;
        if let Some(flag) = value.as_bool() {
            return Value::Flag(flag);
        }
        if own.storage_type == "ElementId" {
            let Some(target) = value.as_i64() else {
                return Value::Unread;
            };
            if target == -1 {
                return Value::Empty;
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
                Value::Empty
            } else {
                Value::Text(text.into())
            };
        }
        if own.storage_type == "Integer" {
            return value.as_i64().map_or(Value::Unread, Value::Integer);
        }
        match (own.si_value, own.si_unit, value.as_f64()) {
            (Some(si), Some(unit), _) => Value::Number(si, Some(unit)),
            (_, _, Some(saved)) => Value::Number(saved, None),
            _ => Value::Unread,
        }
    }

    /// Each element's values of the fields that the schedule is sorted by.
    fn keys(&self, members: &[u64]) -> Result<BTreeMap<u64, Vec<Value>>, String> {
        let mut keys = BTreeMap::new();
        for id in members {
            let mut key = Vec::with_capacity(self.schedule.sorts.len());
            for sort in &self.schedule.sorts {
                let field = self.field(sort.field)?;
                let value = self.value(*id, field);
                if value == Value::Unread {
                    return Err(format!(
                        "it is sorted by {}, which isn't read",
                        field.heading
                    ));
                }
                key.push(value);
            }
            keys.insert(*id, key);
        }
        Ok(keys)
    }

    fn compare(&self, keys: &BTreeMap<u64, Vec<Value>>, a: u64, b: u64) -> Ordering {
        let sorts = self.schedule.sorts.iter();
        let pairs = keys[&a].iter().zip(&keys[&b]).zip(sorts);
        pairs
            .map(|((a, b), sort)| {
                let order = a.cmp(b);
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
    fn group(
        &self,
        members: &[u64],
        depth: usize,
        keys: &BTreeMap<u64, Vec<Value>>,
        rows: &mut Vec<Row>,
    ) {
        let Some(sort) = self.schedule.sorts.get(depth) else {
            if self.schedule.itemized {
                rows.extend(members.iter().map(|id| Row::Elements(vec![*id])));
            } else if !members.is_empty() {
                rows.push(Row::Elements(members.to_vec()));
            }
            return;
        };
        let alike = |a: &u64, b: &u64| keys[a][depth].cmp(&keys[b][depth]) == Ordering::Equal;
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

    /// The value of a field for all elements of a row together.
    fn shared(&self, members: &[u64], field: &Field) -> Option<Value> {
        if field.source == Source::Count {
            return Some(Value::Integer(i64::try_from(members.len()).ok()?));
        }
        let mut values = members.iter().map(|id| self.value(*id, field));
        let first = values.next()?;
        if members.len() > 1 && field.totals {
            let Value::Number(mut sum, unit) = first else {
                return Some(Value::Unread);
            };
            for value in values {
                let Value::Number(value, _) = value else {
                    return Some(Value::Unread);
                };
                sum += value;
            }
            return Some(Value::Number(sum, unit));
        }
        values.all(|value| value == first).then_some(first)
    }

    /// Whether the rows are those that Revit drew.
    fn check(&self, rows: &[Row], drawn: &[Vec<Drawn>]) -> Result<(), String> {
        if rows.len() != drawn.len() {
            return Err(format!(
                "it comes out with {} rows, and Revit's table has {}",
                rows.len(),
                drawn.len()
            ));
        }
        let differs = |at: usize| {
            Err(format!(
                "row {} of its table comes out unlike the one that Revit saved",
                at + 1
            ))
        };
        for (at, (row, cells)) in rows.iter().zip(drawn).enumerate() {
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
            let line = |title: Option<String>, members: &[u64]| {
                let first = texts.first().copied().unwrap_or_default();
                if title.is_some_and(|title| title != first) {
                    return false;
                }
                self.shown_fields()
                    .zip(&texts)
                    .skip(1)
                    .all(|(field, text)| {
                        let adds = field.totals || field.source == Source::Count;
                        if text.is_empty() || !adds {
                            return true;
                        }
                        let total = match self.shared(members, field) {
                            // One element has nothing to add up.
                            Some(value) => value,
                            None => Value::Unread,
                        };
                        total.says(text) != Some(false)
                    })
            };
            let agrees = match row {
                Row::Elements(members) => {
                    of_elements
                        && self.shown_fields().zip(cells).all(|(field, cell)| {
                            let Drawn::Computed(text) = cell else {
                                return true;
                            };
                            match self.shared(members, field) {
                                Some(value) => text.is_empty() || value.says(text) != Some(false),
                                // Several elements that differ: Revit says so or nothing.
                                None => text.is_empty() || text.starts_with('<'),
                            }
                        })
                }
                Row::Header(name) => {
                    !of_elements
                        && match name {
                            Value::Empty => texts.iter().all(|text| text.is_empty()),
                            name => name.says(texts.first().unwrap_or(&"")) != Some(false),
                        }
                }
                Row::Footer(name, sort, members) => {
                    let title = match (sort.footer_title, sort.footer_count, name) {
                        (false, false, _) => Some(None),
                        (false, true, _) => Some(Some(members.len().to_string())),
                        (true, count, Value::Text(name) | Value::Level(name, _)) => {
                            Some(Some(if count {
                                format!("{name}: {}", members.len())
                            } else {
                                name.clone()
                            }))
                        }
                        // How a number or an empty name is written isn't known.
                        _ => Some(None),
                    };
                    !of_elements && line(title.flatten(), members)
                }
                Row::Total(members) => {
                    let total = self.schedule.grand_total.as_ref();
                    let title = total.and_then(|total| match (&total.title, total.count) {
                        (Some(title), true) => Some(format!("{title}: {}", members.len())),
                        (Some(title), false) => Some(title.clone()),
                        (None, true) => Some(members.len().to_string()),
                        (None, false) => None,
                    });
                    !of_elements && line(title, members)
                }
                Row::Blank => !of_elements && texts.iter().all(|text| text.is_empty()),
            };
            if !agrees {
                return differs(at);
            }
        }
        Ok(())
    }

    /// The unit that a column shows numbers of `measures` in, and its places.
    fn unit_of(&self, field: &Field, measures: &str, texts: &[&str]) -> (&'static Unit, u8) {
        let spec = match measures {
            "m" => "autodesk.spec.aec:length",
            "m2" => "autodesk.spec.aec:area",
            "m3" => "autodesk.spec.aec:volume",
            _ => "autodesk.spec.aec:angle",
        };
        let project = self
            .saved
            .units
            .as_ref()
            .and_then(|units| units.unit_of(spec));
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
                return (unit, places);
            }
        }
        // Before Revit 2021 the unit isn't named, but the cells may show it.
        let shown = texts.iter().find_map(|text| {
            let shown = Shown::read(text).filter(|shown| !shown.sign.is_empty())?;
            known.clone().find(|unit| unit.signs.contains(&shown.sign))
        });
        let feet = self.unit == LengthUnit::Feet;
        let fallback = known.find(|unit| match unit.id {
            "feet" | "squareFeet" | "cubicFeet" => feet,
            "meters" | "squareMeters" | "cubicMeters" => !feet,
            "degrees" => true,
            _ => false,
        });
        (shown.or(fallback).unwrap_or(&UNITS[3]), 3)
    }

    fn write(&self, rows: &[Row], drawn: &[Vec<Drawn>], keys: &BTreeMap<u64, Vec<Value>>) -> Sheet {
        // Rows of elements only: lines between them would be in the way of
        // sorting and filtering. What a line names becomes a column.
        let mut above: Vec<(usize, &Field)> = Vec::new();
        for (depth, sort) in self.schedule.sorts.iter().enumerate() {
            if let Ok(field) = self.field(sort.field) {
                if field.hidden && (sort.header || sort.footer_title) {
                    above.push((depth, field));
                }
            }
        }
        let shown: Vec<&Field> = self.shown_fields().collect();
        let of_elements: Vec<(&[u64], &[Drawn])> = rows
            .iter()
            .zip(drawn)
            .filter_map(|(row, cells)| match row {
                Row::Elements(members) => Some((members.as_slice(), cells.as_slice())),
                _ => None,
            })
            .collect();
        // A row is one element's for certain where no other has its key.
        let mut alone: Vec<bool> = vec![true; of_elements.len()];
        if self.schedule.itemized {
            for at in 1..of_elements.len() {
                let (a, b) = (of_elements[at - 1].0[0], of_elements[at].0[0]);
                if self.compare(keys, a, b) == Ordering::Equal {
                    alone[at - 1] = false;
                    alone[at] = false;
                }
            }
        }

        let mut columns = Vec::new();
        let mut cells: Vec<Vec<Cell>> = vec![Vec::new(); of_elements.len()];
        let mut unread = Vec::new();
        for (depth, field) in &above {
            let values = of_elements
                .iter()
                .map(|(members, _)| (Some(keys[&members[0]][*depth].clone()), None))
                .collect();
            self.column(field, values, &mut columns, &mut cells);
        }
        for (at, field) in shown.iter().enumerate() {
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
                    (self.shared(members, field), text)
                })
                .collect();
            let none = |(value, text): &(Option<Value>, Option<&str>)| {
                *value == Some(Value::Unread) && text.is_none()
            };
            if !values.is_empty() && values.iter().all(none) {
                unread.push(field.heading.as_str());
            }
            self.column(field, values, &mut columns, &mut cells);
        }
        let mut notes = vec![match self.schedule.itemized {
            true => "A schedule of the project, one row for each element.".to_string(),
            false => "A schedule of the project. Elements that are alike share a row.".to_string(),
        }];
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
        let measures = values.iter().find_map(|(value, _)| match value {
            Some(Value::Number(_, Some(measures))) => Some(*measures),
            _ => None,
        });
        let texts: Vec<&str> = values.iter().filter_map(|(_, text)| *text).collect();
        let unit = measures.map(|measures| self.unit_of(field, measures, &texts));
        // A column with nothing but shown numbers of one unit is of numbers.
        let sign = match unit {
            Some((unit, _)) => unit.signs[0],
            None => {
                let mut signs = texts.iter().map(|text| Shown::read(text).map(|s| s.sign));
                match signs.next().flatten() {
                    Some(sign) if signs.all(|other| other == Some(sign)) => sign,
                    _ => "",
                }
            }
        };
        let of_numbers = texts.iter().all(|text| {
            Shown::read(text).is_some_and(|shown| match unit {
                Some((unit, _)) => shown.sign.is_empty() || unit.signs.contains(&shown.sign),
                None => shown.sign == sign,
            })
        });
        let mut heading = field.groups.join(": ");
        if !heading.is_empty() {
            heading.push_str(": ");
        }
        heading.push_str(&field.heading);
        let unitless = unit.is_none() && (!of_numbers || sign.is_empty());
        if !unitless {
            let sign = if sign == "'" { "ft" } else { sign };
            heading.push_str(&format!(" ({sign})"));
        }
        columns.push(Column {
            heading,
            format: match unit {
                Some((_, places)) => Format::Decimals(places),
                None => Format::General,
            },
        });
        for ((value, text), row) in values.into_iter().zip(rows) {
            let cell = match value {
                Some(Value::Unread) => match text {
                    Some(text) if of_numbers => Shown::read(text)
                        .and_then(|shown| shown.readings.first().copied())
                        .map_or(Cell::Empty, Cell::Number),
                    Some(text) => Cell::Text(text.into()),
                    None => Cell::Empty,
                },
                Some(Value::Empty) => Cell::Empty,
                Some(Value::Text(text) | Value::Level(text, _)) => Cell::Text(text),
                Some(Value::Integer(value)) => Cell::Integer(value),
                Some(Value::Flag(value)) => Cell::Flag(value),
                Some(Value::Number(value, _)) => {
                    let value = value * unit.map_or(1.0, |(unit, _)| unit.in_si);
                    Cell::Number((value * 1e9).round() / 1e9)
                }
                None => Cell::Text("<varies>".into()),
            };
            row.push(cell);
        }
    }
}

/// Whether an element passes a filter, or `None` where that can't be told.
fn passes(raw: Option<&ElementParameter>, value: &Value, filter: &Filter) -> Option<bool> {
    if *value == Value::Unread && !matches!(filter.value, FilterValue::Element(_)) {
        return None;
    }
    let empty = *value == Value::Empty;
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
                Value::Empty => String::new(),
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
