//! The Width and Height a door's or window's own parameters give it, from the
//! symbol that draws it (RE-638, #1016).
//!
//! Where a family's Width is an instance parameter, Revit draws each instance
//! of another size by a symbol of its own, whose `FamilyParams` holds that
//! instance's values; its type's holds the default. An entry of `m_params`
//! says which kind its parameter is (`m_instance`).
//!
//! revit-ifc's `WidthCalculator` and `HeightCalculator` (CLEANROOM.md source 5)
//! read the built-in parameter of a door or window and one named as the
//! quantity is, so a family that has no built-in Width and a parameter of its
//! own captioned `Width` gets its value.

use std::collections::{BTreeMap, BTreeSet};

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{self, Options};
use crate::native_json::identifier_i64;
use crate::partition_type_parameters::{WINDOW_HEIGHT_PARAMETER, WINDOW_WIDTH_PARAMETER};

/// The built-in parameter and the caption of each of the two.
const SIZES: [(i64, &str); 2] = [
    (WINDOW_WIDTH_PARAMETER, "Width"),
    (WINDOW_HEIGHT_PARAMETER, "Height"),
];

/// What [`instance_sizes`] reads of a symbol's record.
const SYMBOL_FIELDS: &[&str] = &["m_id", "m_params"];

/// A symbol's instance parameters that hold a number, by parameter id, and
/// whether each of [`SIZES`]' built-in ones is a parameter of the family at all.
#[derive(Default)]
struct Held {
    instance: BTreeMap<i64, f64>,
    built_in: [bool; 2],
}

fn held(params: &[Fv]) -> Held {
    let mut out = Held::default();
    for entry in params {
        let Some(id) = entry.get("m_paramId").and_then(identifier_i64) else {
            continue;
        };
        for (built_in, (parameter, _)) in out.built_in.iter_mut().zip(SIZES) {
            *built_in |= id == parameter;
        }
        let instance = entry.get("m_instance").and_then(Fv::as_bool) == Some(true);
        let value = entry.get("m_value").and_then(Fv::as_f64);
        if let Some(value) = value.filter(|v| instance && v.is_finite() && *v > 0.0) {
            out.instance.insert(id, value);
        }
    }
    out
}

/// The Width and Height, feet, of each of `symbols` whose family makes both of
/// them instance parameters: the built-in one, or, in a family without it, the
/// one parameter captioned `Width` or `Height`. A symbol is left out where
/// either is a type's parameter, is missing, or shares its caption with a
/// parameter of another value.
pub fn instance_sizes(
    rf: &mut RevitFile,
    symbols: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, [f64; 2]>> {
    let mut read: BTreeMap<u64, Held> = BTreeMap::new();
    if symbols.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = Options {
        selected_ids: symbols.clone(),
        graph_classes: Some(BTreeSet::from(["FamilySymbol".to_string()])),
        graph_fields: Some(|class| (class == "FamilySymbol").then_some(SYMBOL_FIELDS)),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let mut params = record
            .graph
            .iter()
            .flat_map(|graph| &graph.objects)
            .filter(|object| object.class_name == "FamilyParams")
            .filter_map(|object| object.fields.get("m_params")?.as_array());
        // The symbol's own is the one there is; nested ones aren't told apart.
        if let (Some(params), None) = (params.next(), params.next()) {
            read.insert(record.identity.element_id, held(params));
        }
        Ok(())
    })?;
    let own: BTreeSet<u64> = read
        .values()
        .flat_map(|held| held.instance.keys())
        .filter_map(|id| u64::try_from(*id).ok())
        .collect();
    let mut captioned: [BTreeSet<i64>; 2] = Default::default();
    if !own.is_empty() {
        let options = Options {
            selected_ids: own,
            releases: native_document::NATIVE_RELEASES,
            ..Options::default()
        };
        native_document::extract_graphs(rf, &options, |record| {
            let caption = record
                .graph
                .iter()
                .flat_map(|graph| &graph.objects)
                .find_map(|object| object.fields.get("m_caption")?.as_str());
            let id = i64::try_from(record.identity.element_id).ok();
            for (ids, (_, name)) in captioned.iter_mut().zip(SIZES) {
                if let (Some(id), true) = (id, caption == Some(name)) {
                    ids.insert(id);
                }
            }
            Ok(())
        })?;
    }
    let size = |held: &Held, axis: usize| -> Option<f64> {
        let mut named = captioned[axis]
            .iter()
            .filter_map(|id| held.instance.get(id).copied());
        let value = if held.built_in[axis] {
            *held.instance.get(&SIZES[axis].0)?
        } else {
            named.next()?
        };
        named
            .all(|other| (other - value).abs() < 1e-9)
            .then_some(value)
    };
    Ok(read
        .iter()
        .filter_map(|(symbol, held)| Some((*symbol, [size(held, 0)?, size(held, 1)?])))
        .collect())
}
