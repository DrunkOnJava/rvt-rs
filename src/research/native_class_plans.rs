//! How each class's objects are decoded, worked out once for every decode of a file (#1237,
//! #1335, #1829).
//!
//! A [`ClassPlan`] depends on the schema and the class, and the [`View`] a projected decode
//! builds of a class on the fields it keeps too, and neither on anything else. So a decode that
//! finds one another decode made reads exactly as it would have with its own, and the two may
//! be on different threads.

use crate::graph_value::{Names, intern_names};
use crate::schema_registry::{Class, Registry};
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, HashSet};
use std::convert::Infallible;
use std::ops::Deref;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The most a [`PlanCache`] holds by default, as a sum of costs of about 60 bytes each.
pub const PLAN_CACHE_COST: usize = 1_000_000;
/// What each plan costs besides one for each field: its place in the table and its vectors.
pub const PLAN_ENTRY_COST: usize = 8;

/// The precomputed way to read a field of [`ClassPlan::fields`].
#[derive(Debug, Clone, Copy)]
pub(crate) enum FieldKind {
    Normal,
    ClassDefinitionRef,
    EntityPointer,
    VarSketchParams,
    UnsupportedFlags,
}

/// One field that's read, in the order they are.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlanField {
    /// Its position among its class's fields.
    pub(crate) field_index: usize,
    pub(crate) kind: FieldKind,
    /// Whether a field read before it has its key, so that a decode that doesn't build it still
    /// finds the two where the one that does would.
    pub(crate) is_duplicate: bool,
}

/// One class of a [`ClassPlan`]'s chain, with its part of [`ClassPlan::fields`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlanClass {
    pub(crate) tag: u16,
    /// How many classes there are between it and the object's own.
    pub(crate) distance: usize,
    pub(crate) fields_start: usize,
    pub(crate) fields_end: usize,
}

/// A class's chain of base classes, and the key each of its fields takes in a decoded object:
/// the bare name, or `Declaring::name` where the chain declares that name more than once.
#[derive(Debug)]
pub(crate) struct ClassPlan {
    /// How many classes the chain has.
    pub(crate) lineage_len: usize,
    /// They, in decoding order: the base class first, the object's own last.
    pub(crate) classes: Vec<PlanClass>,
    /// The fields that are read, in decoding order.
    pub(crate) fields: Vec<PlanField>,
    /// The key of each field of each class, by [`PlanClass::distance`] and
    /// [`PlanField::field_index`]; empty for one that isn't read.
    pub(crate) keys: Vec<Vec<String>>,
    /// The object with every field that's read.
    pub(crate) full: View,
}

/// The fields an object is built with, and where each one's value goes (#1694).
#[derive(Debug)]
pub(crate) struct View {
    /// The keys, in the order a `serde_json` map iterates them, shared by every object of the
    /// view and of any other view with the same keys.
    pub(crate) names: Names,
    /// For each of [`ClassPlan::fields`], the position of its key in `names`, or
    /// [`View::NOWHERE`] where the object holds no such field.
    pub(crate) slots: Vec<usize>,
    /// Whether two fields of the object share a key, so that a decode that builds one must
    /// notice the second where it reads it.
    pub(crate) ambiguous: bool,
}

impl View {
    /// Where the value of a field goes that the object doesn't hold.
    pub(crate) const NOWHERE: usize = usize::MAX;

    /// The view of those fields, whose keys are `keys` in decoding order, that are `wanted`.
    fn new(keys: &[&str], wanted: impl Fn(&str) -> bool) -> Self {
        let mut names: Vec<&str> = keys.iter().copied().filter(|key| wanted(key)).collect();
        let fields = names.len();
        names.sort_unstable();
        names.dedup();
        Self {
            slots: keys
                .iter()
                .map(|key| names.binary_search(key).unwrap_or(Self::NOWHERE))
                .collect(),
            ambiguous: names.len() != fields,
            names: intern_names(&names),
        }
    }
}

impl ClassPlan {
    /// The plan of the class `tag`, whose chain may have as many as `room` classes.
    fn new(registry: &Registry, tag: u16, room: usize) -> Result<Self> {
        // The lineage borrows the registry's classes: cloning them, every field name with them,
        // for each object decoded was most of a graph's allocations (#1237).
        let mut lineage: Vec<&Class> = Vec::new();
        let mut current = tag;
        loop {
            ensure!(
                lineage.len() < room,
                "native class recursion budget exceeded"
            );
            let class = registry
                .class(current)
                .ok_or_else(|| anyhow::anyhow!("unknown inline native class {current}"))?;
            current = class.parent_reference.tag;
            lineage.push(class);
            if current < 12 {
                break;
            }
        }
        // Field names are scoped to their declaring class in the schema. Keep the convenient
        // bare keys where they're unambiguous, but qualify every occurrence of an inherited
        // collision (the base's field too). Counting before decoding also handles three or more
        // classes that shadow the same name.
        let read = |flags: u16| flags & 2 == 0;
        let mut named: BTreeMap<&str, usize> = BTreeMap::new();
        for class in &lineage {
            for field in class
                .fields
                .iter()
                .filter(|field| read(field.uninterpreted_flags))
            {
                *named.entry(field.name.as_str()).or_default() += 1;
            }
        }
        let keys: Vec<Vec<String>> = lineage
            .iter()
            .map(|class| {
                class
                    .fields
                    .iter()
                    .map(|field| {
                        if !read(field.uninterpreted_flags) {
                            String::new()
                        } else if named[field.name.as_str()] > 1 {
                            format!("{}::{}", class.name, field.name)
                        } else {
                            field.name.clone()
                        }
                    })
                    .collect()
            })
            .collect();
        let mut classes = Vec::with_capacity(lineage.len());
        let mut fields = Vec::new();
        let mut in_order: Vec<&str> = Vec::new();
        let mut taken = HashSet::new();
        for (distance, class) in lineage.iter().enumerate().rev() {
            let fields_start = fields.len();
            for (field_index, field) in class.fields.iter().enumerate() {
                let flags = field.uninterpreted_flags;
                if !read(flags) {
                    continue;
                }
                let is = |of: &str, name: &str, base: u8, modifier: u8| {
                    class.name == of
                        && field.name == name
                        && field.base == base
                        && field.modifier == modifier
                };
                let kind = if flags != 0 && !(is("VarExpr", "m_refCt", 4, 0) && flags == 4) {
                    FieldKind::UnsupportedFlags
                } else if is("ClassDefinitionRef", "m_ref", 10, 0) {
                    FieldKind::ClassDefinitionRef
                } else if is("ESEntity", "m_blob", 14, 1) {
                    FieldKind::EntityPointer
                } else if is("VarSketchObj", "m_params", 14, 0x54) {
                    FieldKind::VarSketchParams
                } else {
                    FieldKind::Normal
                };
                let key = keys[distance][field_index].as_str();
                in_order.push(key);
                fields.push(PlanField {
                    field_index,
                    kind,
                    is_duplicate: !taken.insert(key),
                });
            }
            classes.push(PlanClass {
                tag: class.tag,
                distance,
                fields_start,
                fields_end: fields.len(),
            });
        }
        let full = View::new(&in_order, |_| true);
        Ok(Self {
            lineage_len: lineage.len(),
            classes,
            fields,
            keys,
            full,
        })
    }

    /// The key of each of [`Self::fields`].
    fn keys_in_order(&self) -> Vec<&str> {
        self.classes
            .iter()
            .flat_map(|class| {
                let keys = &self.keys[class.distance];
                self.fields[class.fields_start..class.fields_end]
                    .iter()
                    .map(move |field| keys[field.field_index].as_str())
            })
            .collect()
    }
}

/// How many entries a page of a [`Table`] has, and how many pages there are: a class tag's two
/// bytes.
const PAGE: usize = 256;

/// The entries of the class tags that share their high byte.
type Page<T> = [OnceLock<Box<T>>; PAGE];

/// What was worked out for each class, for every decode that shares the table.
///
/// It's bounded: what would take it past its limit isn't kept, and only the decode that made it
/// has it. So the bound cannot change a graph, and a schema made to hold plans of tens of
/// thousands of fields gets the decode it always got, not an allocation that grows with the file.
#[derive(Debug)]
struct Table<T> {
    pages: Box<[OnceLock<Box<Page<T>>>; PAGE]>,
    entries: AtomicUsize,
    cost: AtomicUsize,
    limit: usize,
}

/// A value of a [`Table`], or one that only the decode that made it has.
#[derive(Debug)]
pub(crate) enum Held<'a, T> {
    Shared(&'a T),
    Own(Box<T>),
}

impl<T> Deref for Held<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        match self {
            Held::Shared(held) => held,
            Held::Own(made) => made,
        }
    }
}

impl<T> Table<T> {
    fn new(limit: usize) -> Self {
        Self {
            pages: Box::new(std::array::from_fn(|_| OnceLock::new())),
            entries: AtomicUsize::new(0),
            cost: AtomicUsize::new(0),
            limit,
        }
    }

    /// The value of the class `tag`: the one held, or else what `make` gives, with its cost.
    fn get_or_make<E>(
        &self,
        tag: u16,
        make: impl FnOnce() -> std::result::Result<(T, usize), E>,
    ) -> std::result::Result<Held<'_, T>, E> {
        let [page, at] = tag.to_be_bytes().map(usize::from);
        let page = &self.pages[page];
        if let Some(held) = page.get().and_then(|page| page[at].get()) {
            return Ok(Held::Shared(held));
        }
        let (made, cost) = make()?;
        let made = Box::new(made);
        let before = self.cost.fetch_add(cost, Ordering::Relaxed);
        if before.saturating_add(cost) > self.limit {
            self.cost.fetch_sub(cost, Ordering::Relaxed);
            return Ok(Held::Own(made));
        }
        let mut kept = false;
        let held = page.get_or_init(|| Box::new(std::array::from_fn(|_| OnceLock::new())))[at]
            .get_or_init(|| {
                kept = true;
                made
            });
        if kept {
            self.entries.fetch_add(1, Ordering::Relaxed);
        } else {
            // Another thread made the same meanwhile.
            self.cost.fetch_sub(cost, Ordering::Relaxed);
        }
        Ok(Held::Shared(held))
    }
}

/// The class plans of one schema, for every decode that shares them, on whatever thread
/// ([`crate::native_parameters::decode_graph_cached`]).
#[derive(Debug)]
pub struct PlanCache {
    /// The checksum of the schema.
    schema: String,
    plans: Table<ClassPlan>,
}

/// What projected decodes that keep the same fields build of each class
/// ([`PlanCache::keeping`]).
#[derive(Debug)]
pub struct Kept {
    /// The checksum of the schema.
    schema: String,
    fields: Vec<String>,
    views: Table<View>,
}

impl PlanCache {
    /// An empty cache for `registry`'s schema that holds as much as [`PLAN_CACHE_COST`].
    pub fn new(registry: &Registry) -> Self {
        Self::with_limit(registry, PLAN_CACHE_COST)
    }

    /// An empty cache for `registry`'s schema that holds as much as `limit` of cost.
    pub fn with_limit(registry: &Registry, limit: usize) -> Self {
        Self {
            schema: registry.source_sha256.clone(),
            plans: Table::new(limit),
        }
    }

    /// For the projected decodes that keep the fields whose keys are `fields`.
    pub fn keeping(&self, fields: &[&str]) -> Kept {
        Kept {
            schema: self.schema.clone(),
            fields: fields.iter().map(|field| (*field).to_string()).collect(),
            views: Table::new(self.plans.limit),
        }
    }

    /// Whether the plans are of `registry`'s schema.
    pub(crate) fn is_for(&self, registry: &Registry) -> bool {
        self.schema == registry.source_sha256
    }

    /// The plan of the class `tag`, whose chain may have as many as `room` classes where the
    /// plan has yet to be made.
    pub(crate) fn plan(
        &self,
        registry: &Registry,
        tag: u16,
        room: usize,
    ) -> Result<Held<'_, ClassPlan>> {
        self.plans.get_or_make(tag, || {
            let plan = ClassPlan::new(registry, tag, room)?;
            let cost = PLAN_ENTRY_COST + plan.keys.iter().map(Vec::len).sum::<usize>();
            Ok((plan, cost))
        })
    }

    /// The number of plans held.
    pub fn entries(&self) -> usize {
        self.plans.entries.load(Ordering::Relaxed)
    }

    /// The cost of the plans held.
    pub fn cost(&self) -> usize {
        self.plans.cost.load(Ordering::Relaxed)
    }
}

impl Kept {
    /// Whether the views are of `registry`'s schema.
    pub(crate) fn is_for(&self, registry: &Registry) -> bool {
        self.schema == registry.source_sha256
    }

    /// What's kept of the class `tag`, whose plan is `plan`.
    pub(crate) fn view(&self, tag: u16, plan: &ClassPlan) -> Held<'_, View> {
        let Ok(view) = self.views.get_or_make(tag, || {
            let wanted = |key: &str| self.fields.iter().any(|field| field == key);
            let view = View::new(&plan.keys_in_order(), wanted);
            let cost = PLAN_ENTRY_COST + view.slots.len();
            Ok::<_, Infallible>((view, cost))
        });
        view
    }
}
