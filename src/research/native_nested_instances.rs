//! Which family instance each nested one is placed in (#2368).
//!
//! A shared family placed in another family is an instance of its own in the project. The two
//! records name each other: the outer instance's `m_subInstTable` lists the nested ones, and
//! each of these has the outer one in `m_superInstanceId`. The reading is from #2358.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::agree;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

/// How deep instances may be nested in one another before the chain is not believed.
const MAX_NESTING: usize = 64;

/// The instance that each of `ids` is nested in, where both records say so. `None` from a
/// record whose copies disagree, and a chain of instances with no outermost one names nothing.
pub(crate) fn outer_instances(
    rf: &mut RevitFile,
    ids: BTreeSet<u64>,
) -> Result<BTreeMap<u64, u64>> {
    // No ids would select every record.
    if ids.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = Options {
        selected_ids: ids,
        releases: NATIVE_RELEASES,
        graph_fields: Some(|_| Some(&["m_id", "m_subInstTable", "m_superInstanceId"])),
        ..Options::default()
    };
    let id_of = |value: &Fv| {
        let id = crate::native_metadata::identifier(value).ok()?;
        u64::try_from(id).ok()
    };
    let mut outer: BTreeMap<u64, Option<u64>> = BTreeMap::new();
    let mut nested: BTreeMap<u64, Option<BTreeSet<u64>>> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let root = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first())
            .filter(|root| root.class_name == "FamilyInstance");
        if let Some(root) = root {
            let id = record.identity.element_id;
            let table = root.fields.get("m_subInstTable").and_then(Fv::as_array);
            let listed = table.map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| id_of(entry.get("first")?))
                    .collect()
            });
            agree(
                &mut outer,
                id,
                root.fields.get("m_superInstanceId").and_then(id_of),
            );
            agree(&mut nested, id, listed);
        }
        Ok(())
    })?;
    let links: BTreeMap<u64, u64> = outer
        .into_iter()
        .filter_map(|(id, of)| {
            let of = of?;
            let listed = nested.get(&of)?.as_ref()?;
            listed.contains(&id).then_some((id, of))
        })
        .collect();
    let ends = |id: u64| {
        let mut at = id;
        for _ in 0..MAX_NESTING {
            match links.get(&at) {
                Some(&next) => at = next,
                None => return true,
            }
        }
        false
    };
    Ok(links
        .iter()
        .filter(|(id, _)| ends(**id))
        .map(|(&id, &of)| (id, of))
        .collect())
}
