//! RE-521: which layer of a layered wall meets which at a corner.
//!
//! FACT: at a square corner of two layered walls, Revit's body ends each layer
//! by pairing the two walls' layers up by function, the outer shell with the
//! outer shell, the core with the core and the inner shell with the inner one,
//! strongest function first. In a pair, the layer of the wall that runs through
//! (RE-70) reaches the outer edge of its partner, and the partner stops at its
//! inner edge. The layers interlock only over the height the two walls share;
//! above and below it each wall ends flat.
//!
//! This probe prints what `tools/re/wall_layer_corners_vs_ifc.py` needs to
//! measure that, one JSON object per wall with a centreline:
//! - `id`, the centreline's plan `start` and `end`, the type's `thickness` and
//!   the plan direction of the wall's `exterior` face;
//! - `layers`, exterior first, each `[width, function]`, and `shells`, how thick
//!   the layers outside the type's core are on its exterior and interior side;
//! - `joins`, at the start and the end, the partner wall and whether this wall
//!   runs through there (RE-70), or `null`; `reaches`, how far rvt-rs has each
//!   layer reach there, or `null`; `bands`, the same where the wall stands above
//!   or below its partner, after the two heights between which it holds;
//! - `native`, at the start and the end, the walls the native record joins
//!   there in its order, each with the end it joins by, `[]` where no join lists
//!   that end and `null` where several do; `omitted`, the wall each end's join step
//!   leaves out (RE-488), and `strong`, the ones whose bodies it joins and counts as
//!   strong (RE-556);
//! - `cutters`, the elements other than walls that the native record says cut
//!   the wall or are joined to it (RE-322);
//! - `extended`, how far above its base and its top the wall says the layers go that its
//!   type unlocks there, each with those layers, `[feet, [layer..]]`, and `heights`, the
//!   lowest and the highest height rvt-rs has each layer at, or `null` where all are as
//!   high (RE-564, `tools/re/wall_layer_heights_vs_ifc.py`);
//! - `tapered`, `roof_joined`, and `box`, the wall's element-record box.
//!
//! A curtain wall is `{"curtain": id}`. To standard error it says on how many walls,
//! of any release and with or without a centreline, the record's own list of joins was
//! read, and how many of their ends no join lists (RE-559).
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- \
//!     MODEL.rvt > walls.jsonl

use rvt::RevitFile;
use rvt::research::partition_schema_mvp as mvp;
use rvt::walker::InstanceField;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let recovered =
        mvp::recover_partition_schema_mvp(&mut rf, version, rvt::walker::WalkerLimits::default())?;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let materials: BTreeSet<u32> = rvt::research::partition_type_records::scan_type_records(
        &mut rf,
        version,
        rvt::research::partition_type_records::OST_MATERIALS,
        &declared,
    )?
    .iter()
    .map(|record| record.element_id)
    .collect();
    let id_field = |fields: &[(String, InstanceField)], wanted: &str| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == wanted => Some(*id),
            _ => None,
        })
    };
    let types: BTreeSet<u32> = recovered
        .walls
        .iter()
        .filter_map(|w| id_field(&w.fields, mvp::TYPE_ID_FIELD))
        .collect();
    let layers = rvt::research::partition_compound_structure::scan_type_layers(
        &mut rf, version, &types, &materials, &declared,
    )?;
    let boxes: BTreeMap<u32, [f64; 6]> =
        rvt::research::partition_element_records::scan_category_records(
            &mut rf,
            version,
            rvt::research::partition_element_records::OST_WALLS,
            &declared,
        )?
        .into_iter()
        .map(|record| (record.element_id, record.bbox_feet))
        .collect();
    let ids: BTreeSet<u64> = recovered
        .walls
        .iter()
        .filter_map(|wall| wall.id.map(u64::from))
        .collect();
    let native = rvt::research::native_walls::native_walls(&mut rf, &ids)?;
    let read: Vec<_> = native.values().filter(|wall| wall.joins_read).collect();
    let alone = read
        .iter()
        .flat_map(|wall| &wall.joins)
        .filter(|list| list.as_ref().is_some_and(Vec::is_empty))
        .count();
    eprintln!(
        "Revit {version}: own join lists read on {} of {} walls, {alone} of their {} ends in none",
        read.len(),
        native.len(),
        2 * read.len()
    );
    let mut rows = 0;
    for wall in &recovered.walls {
        if wall.class == mvp::CURTAIN_WALL_CLASS {
            println!("{}", json!({ "curtain": wall.id }));
            continue;
        }
        let (Some(id), Some(axis)) = (wall.id, mvp::wall_axis_from_fields(&wall.fields)) else {
            continue;
        };
        let float = |wanted: &str| {
            wall.fields.iter().find_map(|(name, value)| match value {
                InstanceField::Float { value, .. } if name == wanted => Some(*value),
                _ => None,
            })
        };
        let [Some(nx), Some(ny)] = mvp::WALL_EXTERIOR_FIELDS.map(float) else {
            continue;
        };
        let Some(type_layers) =
            id_field(&wall.fields, mvp::TYPE_ID_FIELD).and_then(|t| layers.get(&t))
        else {
            continue;
        };
        let kept: Vec<Value> = type_layers
            .iter()
            .filter(|layer| layer.width_feet > 0.0)
            .map(|layer| json!([layer.width_feet, layer.function]))
            .collect();
        let joins: Vec<Value> = (0..2)
            .map(|slot| {
                let through = wall.fields.iter().find_map(|(name, value)| match value {
                    InstanceField::Bool(through) if name == mvp::WALL_JOIN_THROUGH_FIELDS[slot] => {
                        Some(*through)
                    }
                    _ => None,
                });
                match (
                    id_field(&wall.fields, mvp::WALL_JOIN_PARTNER_FIELDS[slot]),
                    through,
                ) {
                    (Some(partner), Some(through)) => json!([partner, through]),
                    _ => Value::Null,
                }
            })
            .collect();
        let numbers = |names: &[&str]| -> Vec<Value> {
            names
                .iter()
                .map(|wanted| {
                    wall.fields
                        .iter()
                        .find_map(|(name, value)| match value {
                            InstanceField::Vector(items) if name == wanted => Some(
                                items
                                    .iter()
                                    .map(|item| match item {
                                        InstanceField::Float { value, .. } => json!(value),
                                        _ => Value::Null,
                                    })
                                    .collect(),
                            ),
                            _ => None,
                        })
                        .map_or(Value::Null, Value::Array)
                })
                .collect()
        };
        let record = native.get(&u64::from(id));
        println!(
            "{}",
            json!({
                "id": id,
                "start": axis.start,
                "end": axis.end,
                "thickness": axis.thickness_feet,
                "exterior": [nx, ny],
                "layers": kept,
                "shells": record.and_then(|r| r.shells),
                "joins": joins,
                "reaches": numbers(&mvp::WALL_JOIN_LAYER_REACH_FIELDS),
                "bands": numbers(&mvp::WALL_JOIN_LAYER_BAND_FIELDS),
                "heights": numbers(&[mvp::WALL_LAYER_HEIGHTS_FIELD])[0],
                "extended": record.and_then(|r| r.extended.as_ref()).map(|extended| {
                    json!([
                        [extended.base_feet, extended.base_layers],
                        [extended.top_feet, extended.top_layers],
                    ])
                }),
                "native": record.map(|r| &r.joins),
                "native_start": record.map(|r| r.start),
                "join_types": record.map(|r| r.join_types),
                "omitted": record.map(|r| r.omitted),
                "strong": record.map(|r| r.strong.clone()),
                "cutters": record.map(|r| {
                    let others = r.partners.iter().filter(|other| !native.contains_key(*other));
                    others.collect::<Vec<_>>()
                }),
                "roof_joined": record.map(|r| r.roof_joined),
                "tapered": mvp::wall_is_tapered(&wall.fields),
                "box": boxes.get(&id),
            })
        );
        rows += 1;
    }
    eprintln!("Revit {version}: {rows} walls with a centreline, an exterior and layers");
    Ok(())
}
