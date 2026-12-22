//! Throwaway: what the room calculation point's reader sees, step by step.
use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_family_forms::family_records_in;
use rvt::research::native_instance_rooms::{own_points, room_solids, stored_rooms};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut rf = RevitFile::open(&args[0])?;
    let (instance, of): (u64, u64) = (args[1].parse()?, args[2].parse()?);
    let family: u64 = args[3].parse()?;
    println!("stored {:?}", stored_rooms(&mut rf, &BTreeSet::from([instance]))?);
    let class = BTreeSet::from(["RoomCalculationPoint".to_string()]);
    let records = family_records_in(
        &mut rf,
        &BTreeSet::from([family]),
        &class,
        &NATIVE_RELEASES,
        None,
    )?;
    for (family, records) in &records {
        for (id, graph) in records {
            println!("family {family} record {id}");
            for object in &graph.objects {
                println!("   {} {:?}", object.class_name, object.fields);
            }
        }
    }
    println!("own {:?}", own_points(&mut rf, &BTreeMap::from([(instance, of)])));
    let options = Options {
        selected_ids: BTreeSet::from([instance, of]),
        graph_fields: Some(|_| {
            Some(&["m_id", "m_flippedX", "m_flippedY", "m_Trf", "m_3x3", "m_or", "m_familyId"])
        }),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        println!("record {} channel {} {:?}", record.identity.element_id, record.channel, record.class_name);
        for object in record.graph.iter().flat_map(|graph| &graph.objects) {
            println!("   {} {:?}", object.class_name, object.fields);
        }
        Ok(())
    })?;
    for id in &args[4..] {
        let solids = room_solids(&mut rf, &BTreeSet::from([id.parse()?]))?;
        println!("room {id} read={}", solids.len());
    }
    Ok(())
}
