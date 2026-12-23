//! RE-551 FACT: an element Revit's MEP tools know stores the room and the MEP space it's in
//! (`m_idRoom` and `m_idSpace` of its `FamInstDesignPropertyManager`), and Revit's exports put
//! it there. One that stores none is in the room around the centre of its box, or around the
//! room calculation point its family carries.
//!
//! It counts, by element class, the family instances whose record stores a room, whose record
//! stores only a space, and which store none, with how many of those the reader finds a room
//! for:
//!
//! - `<class> <n> stored=<n> looked up=<n> in none=<n>`;
//! - `families with a room calculation point <n>`.
//!
//! Counts only: no names or ElementIds. `tools/re/rooms_vs_ifc.py` holds an export's rooms to
//! those of Revit's own export.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re551_instance_rooms -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_instance_rooms::stored_places;
use rvt::research::partition_schema_mvp::{ROOM_ID_FIELD, recover_partition_schema_mvp};
use rvt::walker::WalkerLimits;

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re551_instance_rooms MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let release = rf.basic_file_info()?.version;
    let mut instances: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["FamilyInstance".to_string()]),
        graph_fields: Some(|_| Some(&["m_id"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        instances.insert(record.identity.element_id);
        Ok(())
    })?;
    let mut stored = stored_places(&mut rf, &instances)?;
    stored.retain(|_, place| place.room.is_some());
    let decoded = recover_partition_schema_mvp(&mut rf, release, WalkerLimits::default())?;
    let mut classes: BTreeMap<&str, [usize; 3]> = BTreeMap::new();
    for element in &decoded.products {
        let Some(id) = element
            .id
            .map(u64::from)
            .filter(|id| instances.contains(id))
        else {
            continue;
        };
        let in_one = element.fields.iter().any(|(name, _)| name == ROOM_ID_FIELD);
        let how = match (stored.contains_key(&id), in_one) {
            (true, _) => 0,
            (false, true) => 1,
            (false, false) => 2,
        };
        classes.entry(element.class.as_str()).or_default()[how] += 1;
    }
    for (class, [stored, looked_up, none]) in classes {
        let all = stored + looked_up + none;
        println!("{class} {all} stored={stored} looked up={looked_up} in none={none}");
    }
    let mut with_a_point = 0usize;
    let options = Options {
        selected_classes: BTreeSet::from(["Family".to_string()]),
        graph_fields: Some(|_| Some(&["m_id", "m_hasRoomCalculationPoint"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let objects = record.graph.iter().flat_map(|graph| &graph.objects);
        let mut flags =
            objects.filter_map(|object| object.fields.get("m_hasRoomCalculationPoint")?.as_bool());
        with_a_point += usize::from(flags.next() == Some(true));
        Ok(())
    })?;
    println!("families with a room calculation point {with_a_point}");
    Ok(())
}
