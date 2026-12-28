//! Schema-directed native value prefixes and deferred parameter sets.
//! This decoder requires an independently bounded body. IDs remain serialized
//! references until the caller establishes the file's current identity mapping.
//! Object field keys are bare schema names unless the inheritance chain has
//! multiple serialized declarations of that name; those keys are all emitted
//! as `DeclaringClass::field`. Inline objects have independent naming scopes.
use crate::graph_value::Fv;
use crate::le_bytes;
use crate::native_class_plans::{ClassPlan, FieldKind, Held, Kept, PlanCache, View};
use crate::schema_registry::{Class, Field, Registry};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parameter {
    pub serialized_parameter_id: i64,
    pub storage_type: String,
    pub raw_value: Fv,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parameters {
    pub serialized_element_id: i64,
    pub class_name: String,
    pub derived_fields_end: usize,
    pub parameter_sets_end: usize,
    pub parameters: Vec<Parameter>,
    pub fields: Fv,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldSpan {
    pub class_tag: u16,
    pub name: String,
    pub start: usize,
    pub end: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectFields {
    pub field_spans: Vec<FieldSpan>,
    pub class_tag: u16,
    pub class_name: String,
    pub start: usize,
    pub end: usize,
    pub fields: Fv,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphObject {
    pub class_tag: u16,
    pub class_name: String,
    pub token: u32,
    pub start: usize,
    pub fields_end: usize,
    pub fields: Fv,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectGraph {
    pub consumed_bytes: usize,
    pub objects: Vec<GraphObject>,
    pub edges: Vec<GraphEdge>,
    /// Pointer lookup tables, built once on first use.
    #[serde(skip)]
    pub(crate) lookup: std::sync::OnceLock<PointerLookup>,
}
/// Edges by (source object, pointer offset) and objects by token.
#[derive(Clone, Default)]
pub(crate) struct PointerLookup {
    pub(crate) edges: BTreeMap<(usize, usize), Vec<usize>>,
    pub(crate) tokens: BTreeMap<u64, Vec<usize>>,
}
impl std::fmt::Debug for PointerLookup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PointerLookup")
    }
}
impl ObjectGraph {
    pub(crate) fn lookup(&self) -> &PointerLookup {
        self.lookup.get_or_init(|| {
            let mut lookup = PointerLookup::default();
            for (i, e) in self.edges.iter().enumerate() {
                lookup
                    .edges
                    .entry((e.source_object_index, e.pointer_offset))
                    .or_default()
                    .push(i);
            }
            for (i, o) in self.objects.iter().enumerate() {
                lookup.tokens.entry(o.token as u64).or_default().push(i);
            }
            lookup
        })
    }
}
/// A non-null, non-external serialized pointer resolved within this bounded
/// owning body. Object indices refer to `ObjectGraph::objects`; pointer offsets
/// are absolute byte offsets within the body, including pointers inside inline
/// objects and containers. Null and external references remain in field values
/// but have no local object edge.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub source_object_index: usize,
    pub pointer_offset: usize,
    pub pointer_token: u32,
    pub target_object_index: usize,
    pub target_class_tag: u16,
}
/// Implementation resource budgets, not limits of the RVT format.
#[derive(Debug, Clone, Copy)]
pub struct GraphLimits {
    pub max_values: usize,
    pub max_objects: usize,
    pub max_depth: usize,
}
#[derive(Debug, Clone, Copy, Serialize)]
pub struct GraphUsage {
    pub values: usize,
    pub objects: usize,
}
impl Default for GraphLimits {
    fn default() -> Self {
        Self {
            max_values: 100_000,
            max_objects: 100_000,
            max_depth: 128,
        }
    }
}
/// Experimental strict deferred-object traversal. Returns success only when the
/// entire bounded body is consumed. Pointer sharing is scoped to this body.
pub fn decode_graph(body: &[u8], registry: &Registry) -> Result<ObjectGraph> {
    decode_graph_with_limits(body, registry, &GraphLimits::default())
}
/// Decode with explicit positive resource budgets. Per-container and string
/// allocation checks also remain enforced independently of these graph budgets.
pub fn decode_graph_with_limits(
    body: &[u8],
    registry: &Registry,
    limits: &GraphLimits,
) -> Result<ObjectGraph> {
    decode_graph_with_catalog(body, registry, limits, None)
}
/// Decode file-local dynamic entities when their saved schema catalog is known.
/// Dynamic nodes use class tag zero and an explicit schema GUID, never a
/// fabricated Formats/Latest class identity.
pub fn decode_graph_with_catalog(
    body: &[u8],
    registry: &Registry,
    limits: &GraphLimits,
    catalog: Option<&crate::native_extensible_storage::Catalog>,
) -> Result<ObjectGraph> {
    decode_graph_with_catalog_usage(body, registry, limits, catalog).map(|(graph, _)| graph)
}
/// Decode a graph and return the actual bounded cursor usage for reporting.
pub fn decode_graph_with_catalog_usage(
    body: &[u8],
    registry: &Registry,
    limits: &GraphLimits,
    catalog: Option<&crate::native_extensible_storage::Catalog>,
) -> Result<(ObjectGraph, GraphUsage)> {
    decode_graph_cached(
        body,
        registry,
        limits,
        catalog,
        None,
        &PlanCache::new(registry),
    )
}
/// [`decode_graph_with_catalog_usage`] keeping only the fields of every object
/// whose key is in `keep` (a bare field name, or `Declaring::name` where the
/// class chain declares the name more than once). Any other field is read and
/// checked as the whole decode reads and checks it, and left out of the
/// object's `fields`, which then hold exactly the entries of `keep` that the
/// full decode's do, with the same values. The graph is otherwise the full
/// decode's: it succeeds or fails with the same error, reads the same pointers
/// and objects, and has the same object starts and ends, edges, consumed bytes
/// and usage. A caller that reads only the fields in `keep` of a graph gets
/// what it gets from the full decode, without the values it ignores being
/// built and freed (#1335).
pub fn decode_graph_projected(
    body: &[u8],
    registry: &Registry,
    limits: &GraphLimits,
    catalog: Option<&crate::native_extensible_storage::Catalog>,
    keep: &[&str],
) -> Result<(ObjectGraph, GraphUsage)> {
    let plans = PlanCache::new(registry);
    let kept = plans.keeping(keep);
    decode_graph_cached(body, registry, limits, catalog, Some(&kept), &plans)
}
/// [`decode_graph_with_catalog_usage`], or [`decode_graph_projected`] where the
/// fields to keep are given, taking the class plans from `plans` and leaving
/// there those it makes. The graph is the one the decode without a cache gives.
/// `plans` is of `registry`'s schema, and `kept` came from it.
pub fn decode_graph_cached(
    body: &[u8],
    registry: &Registry,
    limits: &GraphLimits,
    catalog: Option<&crate::native_extensible_storage::Catalog>,
    kept: Option<&Kept>,
    plans: &PlanCache,
) -> Result<(ObjectGraph, GraphUsage)> {
    ensure!(
        limits.max_values > 0 && limits.max_objects > 0 && limits.max_depth > 0,
        "native graph resource budgets must be positive"
    );
    ensure!(
        plans.is_for(registry) && kept.is_none_or(|kept| kept.is_for(registry)),
        "the class plans are of another schema"
    );
    let tag =
        le_bytes::u16_at(body, 0).ok_or_else(|| anyhow::anyhow!("truncated root object tag"))?;
    let mut cursor = Cursor::new(body, registry, catalog, 2, *limits, Spans::None, plans);
    cursor.kept = kept;
    let mut objects = Vec::new();
    let mut edges = Vec::new();
    let mut shared = BTreeMap::<u32, (usize, u16)>::new();
    let mut queue = VecDeque::from([(0, tag, None::<String>)]);
    while let Some((token, tag, schema_guid)) = queue.pop_front() {
        ensure!(
            objects.len() < limits.max_objects,
            "native graph object budget exceeded"
        );
        let start = cursor.pos;
        let pending_start = cursor.pending.len();
        let (name, fields) = if let Some(guid) = &schema_guid {
            (
                "ExtensibleStorageEntity".to_string(),
                cursor.entity_fields(guid)?,
            )
        } else {
            let name = registry
                .class(tag)
                .ok_or_else(|| anyhow::anyhow!("graph class absent"))?
                .name
                .clone();
            let fields = cursor
                .class_in::<true>(tag, 0, true)
                .map_err(|e| anyhow::anyhow!("graph {name} starts{start}: {e}"))?;
            (name, fields)
        };
        let source_object_index = objects.len();
        objects.push(GraphObject {
            class_tag: tag,
            class_name: name,
            token,
            start,
            fields_end: cursor.pos,
            fields,
        });
        for pointer in &cursor.pending[pending_start..] {
            let target_object_index = if let Some(&(index, tag)) = shared.get(&pointer.token) {
                ensure!(
                    tag == pointer.class_tag,
                    "shared native pointer token {} at {} changes class from {} to {}",
                    pointer.token,
                    pointer.offset,
                    tag,
                    pointer.class_tag
                );
                index
            } else {
                // FIFO discovery order is the eventual object-array order.
                // Register before reading the child so shared cycles resolve.
                let index = objects.len() + queue.len();
                ensure!(
                    index < limits.max_objects,
                    "native graph object budget exceeded"
                );
                queue.push_back((
                    pointer.token,
                    pointer.class_tag,
                    pointer.schema_guid.clone(),
                ));
                if pointer.token != u32::MAX {
                    shared.insert(pointer.token, (index, pointer.class_tag));
                }
                index
            };
            edges.push(GraphEdge {
                source_object_index,
                pointer_offset: pointer.offset,
                pointer_token: pointer.token,
                target_object_index,
                target_class_tag: pointer.class_tag,
            });
        }
    }
    ensure!(
        cursor.pos == body.len(),
        "native graph leaves {} unconsumed bytes",
        body.len() - cursor.pos
    );
    let usage = GraphUsage {
        values: cursor.items,
        objects: objects.len(),
    };
    Ok((
        ObjectGraph {
            consumed_bytes: cursor.pos,
            objects,
            edges,
            lookup: Default::default(),
        },
        usage,
    ))
}
/// Decode the field sequence of a caller-established inline/deferred object.
/// The caller supplies the bounded owning body and exact offset/class; this
/// routine does not locate objects or resolve pointer tokens automatically.
pub fn decode_object_fields(
    body: &[u8],
    registry: &Registry,
    start: usize,
    class_tag: u16,
) -> Result<ObjectFields> {
    decode_object_fields_with_limits(body, registry, start, class_tag, &GraphLimits::default())
}
/// [`decode_object_fields`] with explicit resource budgets.
pub fn decode_object_fields_with_limits(
    body: &[u8],
    registry: &Registry,
    start: usize,
    class_tag: u16,
    limits: &GraphLimits,
) -> Result<ObjectFields> {
    decode_object_fields_spanning(body, registry, start, class_tag, limits, Spans::All)
}

/// Which fields' byte spans a decode keeps ([`ObjectFields::field_spans`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spans {
    /// None: a graph decode never reads them.
    None,
    /// Every field's, nested objects' included.
    All,
    /// Those of the fields declared by the class with this tag.
    Class(u16),
}

/// [`decode_object_fields_with_limits`], keeping the spans `spans` names: a
/// span copies its field's name, and a caller that reads one field's span
/// has no use for the rest (#1237).
pub fn decode_object_fields_spanning(
    body: &[u8],
    registry: &Registry,
    start: usize,
    class_tag: u16,
    limits: &GraphLimits,
    spans: Spans,
) -> Result<ObjectFields> {
    ensure!(
        start <= body.len(),
        "native object offset outside bounded body"
    );
    let class_name = registry
        .class(class_tag)
        .ok_or_else(|| anyhow::anyhow!("native object class absent"))?
        .name
        .clone();
    let plans = PlanCache::new(registry);
    let mut cursor = Cursor::new(body, registry, None, start, *limits, spans, &plans);
    let fields = cursor.class::<true>(class_tag, 0)?;
    Ok(ObjectFields {
        class_tag,
        class_name,
        start,
        end: cursor.pos,
        fields,
        field_spans: cursor.spans,
    })
}
struct PendingPointer {
    token: u32,
    class_tag: u16,
    offset: usize,
    schema_guid: Option<String>,
}
struct Cursor<'a> {
    body: &'a [u8],
    registry: &'a Registry,
    catalog: Option<&'a crate::native_extensible_storage::Catalog>,
    pos: usize,
    items: usize,
    pending: Vec<PendingPointer>,
    spans: Vec<FieldSpan>,
    keep_spans: Spans,
    plans: &'a PlanCache,
    limits: GraphLimits,
    /// The fields a projected decode keeps ([`decode_graph_projected`]).
    kept: Option<&'a Kept>,
}
impl<'a> Cursor<'a> {
    fn new(
        body: &'a [u8],
        registry: &'a Registry,
        catalog: Option<&'a crate::native_extensible_storage::Catalog>,
        pos: usize,
        limits: GraphLimits,
        keep_spans: Spans,
        plans: &'a PlanCache,
    ) -> Self {
        Self {
            body,
            registry,
            catalog,
            pos,
            items: 0,
            pending: Vec::new(),
            spans: Vec::new(),
            keep_spans,
            plans,
            limits,
            kept: None,
        }
    }
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("native value size overflow"))?;
        let b = self
            .body
            .get(self.pos..end)
            .ok_or_else(|| anyhow::anyhow!("truncated native field at {}", self.pos))?;
        self.pos = end;
        Ok(b)
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?))
    }
    fn pointer<const BUILD: bool>(&mut self, external: bool) -> Result<Fv> {
        let offset = self.pos;
        let token = self.u32()?;
        let tag = if token != 0 && !external {
            let tag = u16::from_le_bytes(self.take(2)?.try_into()?);
            ensure!(
                self.registry.class(tag).is_some(),
                "unknown native pointer class {tag}"
            );
            self.pending.push(PendingPointer {
                token,
                class_tag: tag,
                offset,
                schema_guid: None,
            });
            Some(tag)
        } else {
            None
        };
        Ok(if BUILD {
            Fv::pointer_value(token, tag, offset)
        } else {
            Fv::Null
        })
    }
    fn entity_pointer<const BUILD: bool>(&mut self) -> Result<Fv> {
        let offset = self.pos;
        let discriminator = i32::from_le_bytes(self.take(4)?.try_into()?);
        ensure!(
            matches!(discriminator, 0 | -1),
            "unqualified ES entity discriminator {discriminator}"
        );
        if discriminator == 0 {
            return Ok(if BUILD {
                Fv::from_value(
                    &json!({"discriminator":0,"state":"serialized_absent","offset":offset}),
                )
            } else {
                Fv::Null
            });
        }
        let raw: [u8; 16] = self.take(16)?.try_into()?;
        let guid = crate::native_extensible_storage::guid_string(raw);
        ensure!(
            self.catalog.is_some_and(|c| c.schemas.contains_key(&guid)),
            "ES entity schema catalog absent for {guid}"
        );
        self.pending.push(PendingPointer {
            token: u32::MAX,
            class_tag: 0,
            offset,
            schema_guid: Some(guid.clone()),
        });
        Ok(if BUILD {
            Fv::from_value(
                &json!({"discriminator":-1,"schema_guid":guid,"state":"serialized_present","offset":offset}),
            )
        } else {
            Fv::Null
        })
    }
    fn entity_fields(&mut self, guid: &str) -> Result<Fv> {
        let schema = self
            .catalog
            .and_then(|c| c.schemas.get(guid))
            .ok_or_else(|| anyhow::anyhow!("ES schema unavailable"))?
            .clone();
        let mut fields = schema.fields.clone();
        fields.sort_by_key(|f| f.index);
        ensure!(
            fields
                .iter()
                .enumerate()
                .all(|(i, f)| f.index as usize == i),
            "ES field indices are not unique and contiguous"
        );
        let mut values = Vec::new();
        for field in fields {
            let start = self.pos;
            let raw_value = self.es_value(&field.type_name, field.container_type)?;
            let (serialized_unit_type_id, unit_status) = match field.spec_type_id.as_deref() {
                Some("autodesk.spec.aec:length-2.0.1") => (
                    Some("autodesk.unit.unit:millimeters-1.0.1"),
                    "qualified_es_default_metric_length",
                ),
                // Revit 2015 to 2020 save a unit type instead, whose values
                // nothing here reads.
                None | Some("") if field.raw_metadata.get("m_unitType").is_some() => {
                    (None, "unqualified_saved_unit_type")
                }
                None | Some("") => (None, "no_saved_spec"),
                _ => (None, "unqualified_spec_storage_units"),
            };
            values.push(json!({"index":field.index,"name":field.name,"type_name":field.type_name,"container_type":field.container_type,"spec_type_id":field.spec_type_id,"subschema_guid":field.subschema_guid,"start":start,"end":self.pos,"raw_value":raw_value,"value_semantics":"serialized_value","serialized_unit_type_id":serialized_unit_type_id,"unit_status":unit_status}));
        }
        Ok(Fv::from_value(
            &json!({"schema_guid":guid,"schema_name":schema.name,"fields":values}),
        ))
    }
    fn es_value(&mut self, name: &str, container: i32) -> Result<Fv> {
        ensure!(
            matches!(container, 0..=2),
            "unqualified ES container {container}"
        );
        let (base, mut modifier) = match name {
            "bool" => (1, 0),
            "char" => (2, 0),
            "short" => (3, 0),
            "int" => (4, 0),
            "int64_t" => (11, 0),
            "float" => (6, 0),
            "double" => (7, 0),
            "TCHAR" => (8, 0x60),
            _ => (14, 0),
        };
        let references = if base == 14 {
            let class = self.registry.named(name).ok_or_else(|| {
                anyhow::anyhow!("ES type absent from saved Formats registry: {name}")
            })?;
            vec![crate::schema_registry::Reference {
                offset: 0,
                tag: class.tag,
                introduces_definition: false,
            }]
        } else {
            vec![]
        };
        if container != 0 {
            ensure!(
                name != "TCHAR",
                "ES character-string array needs explicit element wrapper"
            );
            if container == 2 {
                ensure!(
                    name.starts_with("std::pair<"),
                    "ES map element lacks pair declaration"
                );
            }
            modifier = 0x50;
        }
        self.field::<true>(
            &Field {
                offset: 0,
                name: name.into(),
                descriptor_offset: 0,
                raw_descriptor: 0,
                base,
                modifier,
                uninterpreted_flags: 0,
                array_count: None,
                references,
                nested_descriptor: None,
                end: 0,
            },
            0,
        )
    }
    /// The object of class `tag` at the cursor. With `BUILD` unset nothing is
    /// built: every byte is read, every check made and every pointer noted as
    /// when it is set, and the value is `Null` (#1335).
    fn class<const BUILD: bool>(&mut self, tag: u16, depth: usize) -> Result<Fv> {
        self.class_in::<BUILD>(tag, depth, false)
    }
    /// [`Self::class`], where `top` says the object is one the graph decode
    /// itself starts on, not an inline one inside a field: only then are the
    /// fields chosen by [`Self::kept`] the only ones built.
    fn class_in<const BUILD: bool>(&mut self, tag: u16, depth: usize, top: bool) -> Result<Fv> {
        ensure!(
            depth < self.limits.max_depth,
            "native class recursion budget exceeded"
        );
        let plan = self.plan(tag, depth)?;
        let registry = self.registry;
        // Only the top object of a projected decode holds the kept fields alone;
        // an inline object holds every field it reads.
        let projected: Option<Held<'_, View>> = self
            .kept
            .filter(|_| BUILD && top)
            .map(|kept| kept.view(tag, &plan));
        let view = projected.as_deref().unwrap_or(&plan.full);
        // The object's values in the order of the view's names, each at the slot
        // of its field's key (#1694).
        let mut built: Vec<Fv> = if BUILD {
            vec![Fv::Null; view.names.len()]
        } else {
            Vec::new()
        };
        let mut filled: Option<Vec<bool>> =
            (BUILD && view.ambiguous).then(|| vec![false; view.names.len()]);
        for pc in &plan.classes {
            let c = registry
                .class(pc.tag)
                .ok_or_else(|| anyhow::anyhow!("unknown inline native class {}", pc.tag))?;
            let keeps_spans = self.keeps_spans_of(c.tag);
            for at in pc.fields_start..pc.fields_end {
                let (pf, slot) = (&plan.fields[at], view.slots[at]);
                let f = &c.fields[pf.field_index];
                if matches!(pf.kind, FieldKind::UnsupportedFlags) {
                    anyhow::bail!(
                        "unsupported native field flags {}.{}: {}",
                        c.name,
                        f.name,
                        f.uninterpreted_flags
                    );
                }
                let start = self.pos;
                let kept = BUILD && slot != View::NOWHERE;
                let value = if kept {
                    self.class_field::<true>(c, f, pf.kind, depth, pc.distance)?
                } else {
                    self.class_field::<false>(c, f, pf.kind, depth, pc.distance)?
                };
                if keeps_spans {
                    self.spans.push(FieldSpan {
                        class_tag: c.tag,
                        name: f.name.clone(),
                        start,
                        end: self.pos,
                    });
                }
                if kept {
                    if let Some(filled) = filled.as_mut() {
                        ensure!(
                            !filled.get(slot).copied().unwrap_or(false),
                            "ambiguous native field key {} in declaring class {} (tag {})",
                            plan.keys[pc.distance][pf.field_index],
                            c.name,
                            c.tag
                        );
                        if let Some(cell) = filled.get_mut(slot) {
                            *cell = true;
                        }
                    }
                    if let Some(cell) = built.get_mut(slot) {
                        *cell = value;
                    }
                } else if pf.is_duplicate {
                    anyhow::bail!(
                        "ambiguous native field key {} in declaring class {} (tag {})",
                        plan.keys[pc.distance][pf.field_index],
                        c.name,
                        c.tag
                    );
                }
            }
        }
        Ok(if BUILD {
            Fv::Object(Box::new(crate::graph_value::Obj::from_parts(
                view.names,
                built.into_boxed_slice(),
            )))
        } else {
            Fv::Null
        })
    }
    /// One field `f` of class `c`, the `distance`th of the chain from the
    /// object's own class, as [`Self::class_in`] reads it.
    fn class_field<const BUILD: bool>(
        &mut self,
        c: &Class,
        f: &Field,
        kind: FieldKind,
        depth: usize,
        distance: usize,
    ) -> Result<Fv> {
        match kind {
            FieldKind::Normal | FieldKind::UnsupportedFlags => self
                .field::<BUILD>(f, depth + distance + 1)
                .map_err(|e| anyhow::anyhow!("{}.{} at {}: {e}", c.name, f.name, self.pos)),
            FieldKind::ClassDefinitionRef => {
                // ClassDefinitionRef stores a 16-bit schema class tag. The
                // qualified external reader performs Int16Reader -> ClassesContainer.find.
                let class_tag = u16::from_le_bytes(self.take(2)?.try_into()?);
                Ok(if BUILD {
                    Fv::object([
                        ("class_tag", Fv::U64(u64::from(class_tag))),
                        (
                            "class_name",
                            self.registry
                                .class(class_tag)
                                .map_or(Fv::Null, |class| Fv::Str(class.name.as_str().into())),
                        ),
                    ])
                } else {
                    Fv::Null
                })
            }
            FieldKind::EntityPointer => self.entity_pointer::<BUILD>(),
            FieldKind::VarSketchParams => {
                // Qualified typeless owning-pointer vector: each entry still
                // carries its concrete VarParam class tag in the wire data.
                self.field_as::<BUILD>(f, 0x51, f.array_count, depth + distance + 1)
            }
        }
    }
    /// Whether the spans of the fields class `tag` declares are kept.
    fn keeps_spans_of(&self, tag: u16) -> bool {
        match self.keep_spans {
            Spans::None => false,
            Spans::All => true,
            Spans::Class(only) => only == tag,
        }
    }
    /// The class `tag`'s [`ClassPlan`], made on first use by any decode that
    /// shares this cursor's [`PlanCache`].
    fn plan(&self, tag: u16, depth: usize) -> Result<Held<'a, ClassPlan>> {
        let room = self.limits.max_depth.saturating_sub(depth);
        let plans = self.plans;
        let plan = plans.plan(self.registry, tag, room)?;
        // One another decode made was within the budget at its own depth.
        ensure!(
            plan.lineage_len <= room,
            "native class recursion budget exceeded"
        );
        Ok(plan)
    }
    fn field<const BUILD: bool>(&mut self, f: &Field, depth: usize) -> Result<Fv> {
        self.field_as::<BUILD>(f, f.modifier, f.array_count, depth)
    }
    /// [`Self::field`] reading `f` with `modifier` and `array_count` in place
    /// of its own: a container's items are `f` itself, one level down, which
    /// copying the field for each container was a share of a graph's
    /// allocations (#1237).
    fn field_as<const BUILD: bool>(
        &mut self,
        f: &Field,
        modifier: u8,
        array_count: Option<u32>,
        depth: usize,
    ) -> Result<Fv> {
        ensure!(
            depth < self.limits.max_depth,
            "native field recursion budget exceeded ({})",
            self.limits.max_depth
        );
        ensure!(
            self.items < self.limits.max_values,
            "native field value budget exceeded ({})",
            self.limits.max_values
        );
        self.items += 1;
        match modifier {
            1..=3 if f.base == 14 => self.pointer::<BUILD>(modifier == 3),
            // `0e 04` (`VarParam::m_pSubst`, Revit 2015 to 2017): every instance
            // read is a null token, which the owning and the external layout
            // write alike (RE-323 §5, #2618). A token that is not 0 has no
            // measured layout and is refused.
            4 if f.base == 14 => {
                let offset = self.pos;
                let token = self.u32()?;
                ensure!(
                    token == 0,
                    "native modifier 4 pointer {token} has no measured layout"
                );
                Ok(if BUILD {
                    Fv::pointer_value(token, None, offset)
                } else {
                    Fv::Null
                })
            }
            0x60 if f.base == 8 => {
                let n = self.u32()? as usize;
                ensure!(n <= 1_000_000, "native string unit budget exceeded");
                let bytes = self.take(n * 2)?;
                if BUILD {
                    let units = le_bytes::u16_units(bytes).collect::<Vec<_>>();
                    Ok(Fv::Str(String::from_utf16(&units)?.into_boxed_str()))
                } else {
                    if char::decode_utf16(le_bytes::u16_units(bytes)).any(|unit| unit.is_err()) {
                        let units = le_bytes::u16_units(bytes).collect::<Vec<_>>();
                        String::from_utf16(&units)?;
                    }
                    Ok(Fv::Null)
                }
            }
            0x10 | 0x11 | 0x12 | 0x13 | 0x50 | 0x51 | 0x52 | 0x53 => {
                let n = if modifier < 0x50 {
                    array_count.ok_or_else(|| anyhow::anyhow!("fixed array schema count absent"))?
                } else {
                    self.u32()?
                };
                ensure!(n <= 100_000, "native container count budget exceeded");
                if BUILD {
                    let mut values = Vec::with_capacity(n.min(1024) as usize);
                    for _ in 0..n {
                        values.push(self.field_as::<true>(f, modifier & 0xf, None, depth + 1)?);
                    }
                    Ok(Fv::Array(values.into_boxed_slice()))
                } else {
                    for _ in 0..n {
                        self.field_as::<false>(f, modifier & 0xf, None, depth + 1)?;
                    }
                    Ok(Fv::Null)
                }
            }
            0 => match f.base {
                1 => {
                    let b = self.take(1)?[0];
                    ensure!(b <= 1, "invalid native bool");
                    Ok(if BUILD { Fv::Bool(b != 0) } else { Fv::Null })
                }
                2 => {
                    let b = self.take(1)?[0];
                    Ok(if BUILD {
                        Fv::U64(u64::from(b))
                    } else {
                        Fv::Null
                    })
                }
                3 => {
                    let n = i16::from_le_bytes(self.take(2)?.try_into()?);
                    Ok(if BUILD {
                        Fv::from_i64(i64::from(n))
                    } else {
                        Fv::Null
                    })
                }
                4 => {
                    let n = i32::from_le_bytes(self.take(4)?.try_into()?);
                    Ok(if BUILD {
                        Fv::from_i64(i64::from(n))
                    } else {
                        Fv::Null
                    })
                }
                5 => {
                    let n = self.u32()?;
                    Ok(if BUILD {
                        Fv::U64(u64::from(n))
                    } else {
                        Fv::Null
                    })
                }
                6 => {
                    let n = f32::from_le_bytes(self.take(4)?.try_into()?);
                    ensure!(n.is_finite(), "nonfinite native float");
                    Ok(if BUILD {
                        Fv::from_f64(f64::from(n))
                    } else {
                        Fv::Null
                    })
                }
                7 => {
                    let n = f64::from_le_bytes(self.take(8)?.try_into()?);
                    ensure!(n.is_finite(), "nonfinite native double");
                    Ok(if BUILD { Fv::from_f64(n) } else { Fv::Null })
                }
                9 => {
                    let bytes = self.take(16)?;
                    Ok(if BUILD {
                        Fv::object([(
                            "guid_bytes",
                            Fv::Array(bytes.iter().map(|b| Fv::U64(u64::from(*b))).collect()),
                        )])
                    } else {
                        Fv::Null
                    })
                }
                11 => {
                    let n = i64::from_le_bytes(self.take(8)?.try_into()?);
                    Ok(if BUILD { Fv::from_i64(n) } else { Fv::Null })
                }
                13 => self.field::<BUILD>(
                    f.nested_descriptor
                        .as_deref()
                        .ok_or_else(|| anyhow::anyhow!("nested schema absent"))?,
                    depth + 1,
                ),
                14 => {
                    ensure!(
                        f.references.len() == 1,
                        "inline native reference schema count"
                    );
                    self.class::<BUILD>(f.references[0].tag, depth + 1)
                }
                _ => anyhow::bail!("unsupported native scalar {}", f.base),
            },
            _ => anyhow::bail!("unsupported native modifier {modifier}"),
        }
    }
}
fn identifier(value: &Fv) -> Result<i64> {
    value
        .get("m_id")
        .and_then(|v| v.get("m_id64"))
        .and_then(Fv::as_i64)
        .ok_or_else(|| anyhow::anyhow!("unsupported serialized ElementId value"))
}
/// Decode scalar parameter sets after the schema-directed derived-field prefix.
/// This is not complete record decoding: subsequent geometry and graph objects
/// remain unconsumed. Callers must separately establish current record ownership.
pub fn decode(body: &[u8], registry: &Registry) -> Result<Parameters> {
    let base = crate::native_element::decode_base(body, registry)?;
    let plans = PlanCache::new(registry);
    let mut cursor = Cursor::new(
        body,
        registry,
        None,
        2,
        GraphLimits::default(),
        Spans::None,
        &plans,
    );
    let fields = cursor.class::<true>(base.class_tag, 0)?;
    let derived_fields_end = cursor.pos;
    let mut parameters = Vec::new();
    for (name, class_name, storage) in [
        ("m_pParamValueSetDouble", "ParamValueSetDouble", "Double"),
        ("m_pParamValueSetInt", "ParamValueSetInt", "Integer"),
        ("m_pParamValueSetAString", "ParamValueSetAString", "String"),
        (
            "m_pParamValueSetElementId",
            "ParamValueSetElementId",
            "ElementId",
        ),
    ] {
        let pointer = &fields[name];
        let token = pointer["pointer_token"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("missing parameter pointer"))?;
        if token == 0 {
            continue;
        }
        ensure!(
            token == u64::from(u32::MAX),
            "shared/referenced parameter set requires object-graph resolution"
        );
        let tag = pointer["class_tag"]
            .as_u64()
            .ok_or_else(|| anyhow::anyhow!("parameter set class absent"))? as u16;
        ensure!(
            registry.class(tag).is_some_and(|c| c.name == class_name),
            "parameter set class mismatch"
        );
        let set = cursor.class::<true>(tag, 0)?;
        let pairs = set["m_paramSet"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("parameter pair container absent"))?;
        for pair in pairs {
            let id = identifier(&pair["m_paramId"])?;
            let raw = pair
                .get("m_value")
                .ok_or_else(|| anyhow::anyhow!("parameter value missing"))?;
            let raw_value = if storage == "ElementId" {
                Fv::from_i64(identifier(raw)?)
            } else {
                raw.clone()
            };
            parameters.push(Parameter {
                serialized_parameter_id: id,
                storage_type: storage.into(),
                raw_value,
            });
        }
    }
    Ok(Parameters {
        serialized_element_id: base.id,
        class_name: base.class_name,
        derived_fields_end,
        parameter_sets_end: cursor.pos,
        parameters,
        fields,
    })
}
