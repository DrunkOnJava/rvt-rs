//! File-local Extensible Storage catalog from the owned Global/Latest graph.
//!
//! Evidence: RE-280 §3 rebuilds each file's preamble with [`decode`] on 31
//! files of Revit 2015 to 2022 plus the 2023 samples and Einhoven, with 0 to 8
//! schemas each. Revit 2015 to 2020 save `ESField`'s `m_unitType`, an `int32`,
//! where 2021 and later save `m_specTypeId`, a `ForgeTypeId`. The catalogue
//! failed for it on every file of those releases that holds a schema until
//! RE-527, and with it every record that holds a stored entity: on
//! `rme_advanced` (2019) 649 of 936 duct fittings and 467 of 489 pipe fittings.
use crate::graph_value::Fv;
use crate::{
    native_extensible_storage::{Catalog, Field, Schema, guid_string},
    native_parameters::{self, GraphLimits, ObjectGraph},
    schema_registry::Registry,
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The fields of the `Global/Latest` document's graph that [`from_graph`]
/// reads: the root's pointer to the app info manager, the manager's array of
/// pointers, and the schema storage's two maps. [`decode`] builds no other
/// field of the document (it reads and checks every one, #1335), and
/// [`from_graph`] is the only reader of that graph: a field it comes to read
/// must be added here.
pub const CATALOG_FIELDS: &[&str] = &[
    "m_pAppInfoManager",
    "m_appInfoArr",
    "m_storedSchemas",
    "m_schemaUsageMap",
];

/// The resource budgets the document is decoded under.
pub fn document_limits() -> GraphLimits {
    GraphLimits {
        max_values: 2_000_000,
        ..Default::default()
    }
}

/// The graph's bytes of a global stream, the stream without its fixed u32
/// footer. Only the independently observed zero-footer envelope is qualified.
pub fn document(bytes: &[u8]) -> Result<&[u8]> {
    ensure!(
        bytes.len() >= 6 && bytes.len() <= 32 * 1024 * 1024,
        "ES global stream size unqualified"
    );
    let end = bytes.len() - 4;
    ensure!(
        bytes[end..] == [0; 4],
        "ES global fixed footer is not the qualified zero value"
    );
    Ok(&bytes[..end])
}

/// The catalog of the global stream `bytes` and what is known of where it
/// was read from. Global object streams carry a fixed u32 footer after the
/// deferred graph.
///
/// A schema with no `ESSchemaStorage` class (Revit 2008 to 2011, before
/// extensible storage) can hold no stored schema: its catalog is empty, and
/// the stream is not read for it.
pub fn decode(bytes: &[u8], registry: &Registry) -> Result<(Catalog, Value)> {
    if registry.named("ESSchemaStorage").is_none() {
        return Ok((
            Catalog::default(),
            json!({"stream":"Global/Latest","scope":"no ESSchemaStorage class in the schema: no extensible storage"}),
        ));
    }
    let (graph, _) = native_parameters::decode_graph_projected(
        document(bytes)?,
        registry,
        &document_limits(),
        None,
        CATALOG_FIELDS,
    )?;
    from_graph(&graph, bytes)
}

/// The catalog in the graph of `bytes`' document, built only of
/// [`CATALOG_FIELDS`] or whole: the same either way.
pub fn from_graph(graph: &ObjectGraph, bytes: &[u8]) -> Result<(Catalog, Value)> {
    let end = bytes.len().saturating_sub(4);
    let root = graph
        .objects
        .first()
        .ok_or_else(|| anyhow::anyhow!("empty global graph"))?;
    ensure!(
        root.class_name == "ADocument",
        "ES catalog requires ADocument root"
    );
    let manager = owned(graph, 0, &root.fields["m_pAppInfoManager"])?;
    ensure!(
        graph.objects[manager].class_name == "AppInfoManager",
        "ES manager class mismatch"
    );
    let pointers = graph.objects[manager].fields["m_appInfoArr"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("ES app info array absent"))?;
    let mut storages = Vec::new();
    for pointer in pointers {
        if pointer["pointer_token"].as_u64() == Some(0) {
            continue;
        }
        let index = owned(graph, manager, pointer)?;
        if graph.objects[index].class_name == "ESSchemaStorage" {
            storages.push(index);
        }
    }
    ensure!(
        storages.len() == 1,
        "ES schema storage missing or ambiguous"
    );
    let storage = &graph.objects[storages[0]];
    let old = storage.fields.get("m_storedSchemas");
    let current = storage.fields.get("m_schemaUsageMap");
    ensure!(
        old.is_some() ^ current.is_some(),
        "ES schema storage layout missing or ambiguous"
    );
    let usage_map = current.is_some();
    let rows = old
        .or(current)
        .and_then(Fv::as_array)
        .ok_or_else(|| anyhow::anyhow!("ES schema entries absent"))?;
    let mut catalog = Catalog::default();
    for row in rows {
        let s = if usage_map {
            &row["second"]["m_schema"]
        } else {
            &row["second"]
        };
        let guid = guid(&row["first"])?;
        ensure!(
            guid == self::guid(&s["m_guid"])?,
            "ES map key and schema GUID disagree"
        );
        let mut fields = Vec::new();
        for f in s["m_fields"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("ES schema fields absent"))?
        {
            let sub = self::guid(&f["m_subSchemaGUID"])?;
            // Neither says how a value is stored; a release's schema has one of them.
            let spec = match (f.get("m_specTypeId"), f.get("m_unitType")) {
                (Some(spec), _) => string(spec, "m_typeId")?,
                (None, Some(_)) => String::new(),
                (None, None) => anyhow::bail!("ES field has neither a spec nor a unit type"),
            };
            fields.push(Field {
                index: u32::try_from(
                    f["m_entryIndex"]
                        .as_u64()
                        .ok_or_else(|| anyhow::anyhow!("invalid ES field index"))?,
                )?,
                name: string(f, "m_fieldName")?,
                type_name: string(f, "m_fieldTypeName")?,
                container_type: i32::try_from(
                    f["m_containerType"]
                        .as_i64()
                        .ok_or_else(|| anyhow::anyhow!("invalid ES container type"))?,
                )?,
                subschema_guid: (sub != "00000000-0000-0000-0000-000000000000").then_some(sub),
                spec_type_id: (!spec.is_empty()).then_some(spec),
                raw_metadata: f.to_json(),
            });
        }
        catalog.insert(Schema {
            guid,
            name: string(s, "m_schemaName")?,
            fields,
            raw_metadata: {
                let mut metadata = s.to_json();
                if usage_map {
                    metadata["_storage_usage"] = row["second"].to_json();
                }
                metadata
            },
        })?;
    }
    Ok((
        catalog,
        json!({"stream":"Global/Latest","inflated_sha256":crate::native_document::lower_hex(&Sha256::digest(bytes)),"graph_bytes":end,"stream_bytes":bytes.len(),"fixed_footer":0,"root_class":"ADocument","app_info_object_index":manager,"storage_object_index":storages[0],"storage_start":storage.start,"storage_end":storage.fields_end,"complete_global_graph":true,"scope":"Owned file-local schemas; general nonzero fixed footers remain unqualified"}),
    ))
}
fn string(v: &Fv, key: &str) -> Result<String> {
    v[key]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| anyhow::anyhow!("ES string {key} absent"))
}
fn guid(v: &Fv) -> Result<String> {
    let v = if v.get("guid_bytes").is_some() {
        v
    } else {
        &v["m_guid"]
    };
    let a = v["guid_bytes"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("ES GUID bytes absent"))?;
    ensure!(a.len() == 16, "ES GUID width");
    let mut b = [0; 16];
    for (dst, src) in b.iter_mut().zip(a) {
        *dst = u8::try_from(
            src.as_u64()
                .ok_or_else(|| anyhow::anyhow!("ES GUID byte invalid"))?,
        )?;
    }
    Ok(guid_string(b))
}
fn owned(g: &ObjectGraph, owner: usize, pointer: &Fv) -> Result<usize> {
    let offset = pointer["offset"]
        .as_u64()
        .ok_or_else(|| anyhow::anyhow!("ES ownership pointer absent"))?;
    let edges: Vec<_> = g
        .edges
        .iter()
        .filter(|e| e.source_object_index == owner && e.pointer_offset as u64 == offset)
        .collect();
    ensure!(edges.len() == 1, "ES owned pointer ambiguous or unresolved");
    let e = edges[0];
    ensure!(
        e.target_object_index < g.objects.len(),
        "ES target outside graph"
    );
    Ok(e.target_object_index)
}
