//! Structural beam systems and trusses, from their own native records (RE-537, #1444).
//!
//! A beam system is a `JoistSystem` record and a truss a `TrussElement`. Each lists the
//! elements it holds:
//!
//! - a beam system in `m_heldBeams`, each entry with the beam's id (`m_existingBeamId`)
//!   and the two ends of its line (`m_ends`, model feet);
//! - a truss in `m_heldElems`, its chords and web (`m_elemId`).
//!
//! On `rst_basic` (2024 save), `rst_advanced` (2019), `rac_advanced` (2024) and Snowdon
//! Towers Structural (2024) these are the parts of all 106 beam systems and 2 trusses in
//! Revit's own IFC4 exports, 868 beams and members, with no other.
//!
//! A beam system's type is the `JoistSystemAttr` its `m_symbolId` names. A truss keeps a
//! family instance of its own (`FamilyInstanceKeeper.m_famInstId`), whose type and family
//! are the truss's. Neither has a Level (`m_assocLevelId` is unset); a truss's lines are
//! drawn from one (`TrussCurveDriver.m_refLevelId`).

use crate::graph_value::Fv;
use crate::native_json::{agree, element_id, finite_triple};
use crate::native_parameters::ObjectGraph;
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// What an assembly is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssemblyKind {
    BeamSystem,
    Truss,
}

/// A beam system or a truss.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeAssembly {
    pub kind: AssemblyKind,
    /// The ElementId of its type.
    pub type_id: Option<u64>,
    pub type_name: Option<String>,
    /// A truss's family. A beam system's is a system family, whose name the file does
    /// not hold.
    pub family_name: Option<String>,
    /// The elements it holds, by ElementId.
    pub members: BTreeSet<u64>,
    /// The lowest end of a beam system's beams' lines, model feet.
    pub lowest_feet: Option<f64>,
    /// The Level a truss is drawn from.
    pub level: Option<u64>,
    /// The stream its record is first met in.
    pub stream: String,
}

/// The fields of the first object of `class`.
fn fields<'a>(graph: &'a ObjectGraph, class: &str) -> Option<&'a Fv> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .map(|object| &object.fields)
}

/// The array `name` of `fields`.
fn array<'a>(fields: &'a Fv, name: &str) -> impl Iterator<Item = &'a Fv> {
    fields
        .get(name)
        .and_then(Fv::as_array)
        .into_iter()
        .flatten()
}

/// A beam system's record.
fn beam_system(graph: &ObjectGraph) -> Option<NativeAssembly> {
    let own = fields(graph, "JoistSystem")?;
    let mut members = BTreeSet::new();
    let mut lowest: Option<f64> = None;
    for held in array(own, "m_heldBeams") {
        let Some(beam) = held.get("m_existingBeamId").and_then(element_id) else {
            continue;
        };
        members.insert(beam);
        for end in array(held, "m_ends").filter_map(finite_triple) {
            lowest = Some(lowest.map_or(end[2], |low| low.min(end[2])));
        }
    }
    Some(NativeAssembly {
        kind: AssemblyKind::BeamSystem,
        type_id: own.get("m_symbolId").and_then(element_id),
        type_name: None,
        family_name: None,
        members,
        lowest_feet: lowest,
        level: None,
        stream: String::new(),
    })
}

/// A truss's record, with the family instance it keeps.
fn truss(graph: &ObjectGraph) -> Option<(NativeAssembly, Option<u64>)> {
    let own = fields(graph, "TrussElement")?;
    let id = |class: &str, name: &str| fields(graph, class)?.get(name).and_then(element_id);
    let assembly = NativeAssembly {
        kind: AssemblyKind::Truss,
        type_id: None,
        type_name: None,
        family_name: None,
        members: array(own, "m_heldElems")
            .filter_map(|held| held.get("m_elemId").and_then(element_id))
            .collect(),
        lowest_feet: None,
        level: id("TrussCurveDriver", "m_refLevelId"),
        stream: String::new(),
    };
    Some((assembly, id("FamilyInstanceKeeper", "m_famInstId")))
}

/// The file's beam systems and trusses that hold an element, by ElementId, on every
/// release the native record path reads. One whose copies in several partitions don't say
/// the same is left out.
pub fn assemblies(rf: &mut RevitFile) -> anyhow::Result<BTreeMap<u64, NativeAssembly>> {
    let options = native_document::Options {
        selected_classes: ["JoistSystem", "JoistSystemAttr", "TrussElement"]
            .map(String::from)
            .into(),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    // Each with the family instance a truss keeps.
    let mut read: BTreeMap<u64, Option<(NativeAssembly, Option<u64>)>> = BTreeMap::new();
    let mut streams: BTreeMap<u64, String> = BTreeMap::new();
    let mut type_names: BTreeMap<u64, Option<String>> = BTreeMap::new();
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        let assembly = match record.class_name.as_deref() {
            Some("JoistSystem") => beam_system(graph).map(|assembly| (assembly, None)),
            Some("TrussElement") => truss(graph),
            Some("JoistSystemAttr") => {
                let name = fields(graph, "SymbolInfo")
                    .and_then(|info| info.get("m_name")?.as_str())
                    .filter(|name| !name.is_empty());
                agree(&mut type_names, id, name.map(str::to_string));
                return Ok(());
            }
            _ => return Ok(()),
        };
        agree(&mut read, id, assembly);
        streams
            .entry(id)
            .or_insert_with(|| record.source.stream.clone());
        Ok(())
    })?;
    let mut out: BTreeMap<u64, NativeAssembly> = BTreeMap::new();
    let mut kept: BTreeMap<u64, u64> = BTreeMap::new();
    for (id, assembly) in read {
        let Some((mut assembly, instance)) = assembly else {
            continue;
        };
        if assembly.members.is_empty() {
            continue;
        }
        assembly.stream = streams.remove(&id).unwrap_or_default();
        kept.extend(instance.map(|instance| (id, instance)));
        out.insert(id, assembly);
    }
    // A truss whose type doesn't read is still a truss.
    let instances: BTreeSet<u64> = kept.values().copied().collect();
    let types = if instances.is_empty() {
        BTreeMap::new()
    } else {
        crate::native_instance_types::instance_types(rf, &instances).unwrap_or_default()
    };
    for (id, assembly) in &mut out {
        match assembly.kind {
            AssemblyKind::BeamSystem => {
                assembly.type_name = assembly
                    .type_id
                    .and_then(|type_id| type_names.get(&type_id).cloned().flatten());
            }
            AssemblyKind::Truss => {
                if let Some(of) = kept.get(id).and_then(|instance| types.get(instance)) {
                    assembly.type_id = Some(of.type_id);
                    assembly.type_name = Some(of.type_name.clone());
                    assembly.family_name = Some(of.family_name.clone());
                }
            }
        }
    }
    Ok(out)
}
