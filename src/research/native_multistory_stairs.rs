//! The Levels a stair repeats on, read by member name from its own native record (#1977, RE-642).
//!
//! A stair that is drawn on one storey can stand on others too: Revit's multistory stairs. The
//! record of such a stair, a `StairsElement`, holds a `MultistoryStairsDataCell`, and its
//! `m_levelIdIndexPairSet` lists the Levels on which another one of it stands, by ElementId. It
//! is there, and empty, on a stair of a multistory group that stands on its own Level alone.
//!
//! On Autodesk's Snowdon Towers and `rac_advanced` those are the Levels on which Revit's exports
//! have a copy, 8 of 8, and no other stair of either has one. RE-463 had looked for them in the
//! group's own record, `MultistoryStairs`, which doesn't say.

use std::collections::{BTreeMap, BTreeSet};

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{Options, extract_graphs};
use crate::native_json::{agree, element_id};
use crate::native_parameters::ObjectGraph;

/// A stair that repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatedStair {
    /// The `StairsElement`.
    pub stair: u64,
    /// The Level it is drawn from.
    pub base_level: u64,
    /// The Levels another one of it stands on.
    pub copies_on: BTreeSet<u64>,
}

/// What a `StairsElement` record says of the stair's Levels, where it says it whole.
pub(crate) fn repeated(stair: u64, graph: &ObjectGraph) -> Option<RepeatedStair> {
    let base_level = element_id(graph.objects.first()?.fields.get("m_baseLevelId")?)?;
    let mut copies_on = BTreeSet::new();
    if let Some(cell) = graph
        .objects
        .iter()
        .find(|object| object.class_name == "MultistoryStairsDataCell")
    {
        let levels = cell.fields.get("m_levelIdIndexPairSet")?;
        for entry in levels.get("m_data")?.as_array()? {
            copies_on.insert(element_id(entry.get("m_elementId")?)?);
        }
    }
    copies_on.remove(&base_level);
    Some(RepeatedStair {
        stair,
        base_level,
        copies_on,
    })
}

/// Those of the stairs read that repeat, in the order of their ElementIds. One saved in several
/// copies that don't say the same is `None` ([`agree`]), and left out.
pub(crate) fn repeating(read: BTreeMap<u64, Option<RepeatedStair>>) -> Vec<RepeatedStair> {
    let stairs = read.into_values().flatten();
    stairs.filter(|stair| !stair.copies_on.is_empty()).collect()
}

/// The stairs of the file that repeat, by ElementId.
///
/// The pass that names the stairs ([`crate::native_stairs::native_stair_parts`]) reads them too,
/// on every release but 2024, and then nothing is read here. Otherwise it's one read of the file's
/// records, which keeps no record index on the handle ([`Options::index_records`]): the export
/// calls it once, while the handle still holds the partitions' inflated copies, and a read made
/// after the saved-graphics pass has let them go inflates the whole file again (+408 MiB
/// of peak and +1 s on Snowdon Towers architectural, #1977).
pub fn repeated_stairs(rf: &mut RevitFile) -> anyhow::Result<Vec<RepeatedStair>> {
    if let Some(stairs) = rf.repeated_stairs() {
        return Ok(stairs.to_vec());
    }
    let options = Options {
        selected_classes: ["StairsElement".to_string()].into(),
        releases: crate::native_document::NATIVE_RELEASES,
        index_records: false,
        ..Options::default()
    };
    let mut read: BTreeMap<u64, Option<RepeatedStair>> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() == Some("StairsElement") {
            let id = record.identity.element_id;
            let stair = record.graph.as_ref().and_then(|graph| repeated(id, graph));
            agree(&mut read, id, stair);
        }
        Ok(())
    })?;
    Ok(repeating(read))
}
