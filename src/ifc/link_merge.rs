//! A project's linked Revit files in its IFC, on request (#2290).
//!
//! An export holds the project's own model alone unless asked otherwise.
//! [`export_linked_step`] exports each linked file, too, and puts its records
//! in the project's IFC as Revit's export does with linked files "In same
//! project" (RE-607):
//!
//! - Each link is a site of its own in the one IfcProject, with its building
//!   and storeys. The site is where the link's `m_Trf` puts it.
//! - Each object of a link has a new GlobalId, made from the link's and its
//!   own, so a file that's linked twice is there twice.
//! - The links use the project's representation contexts, its owner history
//!   and what that names. The project declares every unit they need.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::reader::OpenLimits;
use crate::research::native_linked_models::{LinkedModel, linked_models};
use crate::research::revit_global_ids::{
    expand_ifc_guid, hashed_global_id, revit_global_ids, sub_element_global_id,
};
use crate::walker::WalkerLimits;
use crate::{ElementId, Error, Result};

use super::export_pipeline::{ExportOptions, run_export_with_limits};
use super::standard_property_sets::is_a;
use super::step_writer::{StepOptions, write_step_to, write_step_to_with_space_materials};
use super::{INSTANCE_AS_TYPE, IfcModel};

const STEP_TAIL: &str = "ENDSEC;\nEND-ISO-10303-21;\n";

const FEET_TO_METRES: f64 = 0.3048;

/// The records that say who made a file, and with what. IFC4 allows an
/// IfcApplication once (its rules UR1 and UR2), and Revit's merged export has
/// the others once, too.
const MAKERS: [&str; 4] = [
    "IFCPERSON",
    "IFCORGANIZATION",
    "IFCPERSONANDORGANIZATION",
    "IFCAPPLICATION",
];

/// One linked model to merge: where the project puts it, and its own IFC.
#[derive(Debug, Clone, Copy)]
pub struct StepLink<'a> {
    /// The GlobalId of the link's instance in the project.
    pub instance_global_id: &'a str,
    /// The three rows of the instance's `m_Trf.m_3x3`.
    pub basis: [[f64; 3]; 3],
    /// The instance's `m_Trf.m_or`, in feet.
    pub origin_feet: [f64; 3],
    /// The linked model's own IFC export.
    pub step: &'a str,
}

/// Where the linked files are, and how they're read.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct LinkOptions<'a> {
    /// The folder that holds the linked files.
    pub folder: &'a Path,
    /// Whether to go on without a linked file that isn't there.
    pub leave_out_missing: bool,
    /// Limits for the exporter's walker.
    pub walker: WalkerLimits,
    /// Limits for opening the files.
    pub open: OpenLimits,
    /// Whether to write the files' notes without the names in them.
    pub anonymize: bool,
}

impl<'a> LinkOptions<'a> {
    /// The linked files in `folder`. Each has to be there, and is read with the
    /// default limits.
    pub fn new(folder: &'a Path) -> Self {
        Self {
            folder,
            leave_out_missing: false,
            walker: WalkerLimits::default(),
            open: OpenLimits::default(),
            anonymize: false,
        }
    }
}

/// One link in the merged export.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LinkedFile {
    /// The link's instance in the project.
    pub instance: ElementId,
    /// The instance's GlobalId.
    pub instance_global_id: String,
    /// The linked file.
    pub path: PathBuf,
}

/// The merged export, its links, and anything that was left out.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct LinkedExport {
    /// The merged ISO 10303-21 text.
    pub step: String,
    /// The links that are in it, by the ElementId of their instance.
    pub links: Vec<LinkedFile>,
    /// What the linked files' exports say of themselves, and the linked files
    /// that aren't there.
    pub warnings: Vec<String>,
    /// Linked files that a limit kept from being read whole. The caller
    /// decides whether to write the export, as for the project's own file.
    pub partial: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
struct Entity {
    id: u32,
    body: String,
}

#[derive(Debug)]
struct StepFile {
    prefix: String,
    entities: Vec<Entity>,
}

impl StepFile {
    fn entity(&self, id: u32, label: &str) -> Result<&Entity> {
        self.entities
            .iter()
            .find(|entity| entity.id == id)
            .ok_or_else(|| invalid(format!("{label}: entity #{id} is missing")))
    }

    fn arguments(&self, id: u32, label: &str) -> Result<Vec<String>> {
        Ok(arguments(&self.entity(id, label)?.body)?.1)
    }

    /// The first entity id above every one there is.
    fn next_free(&self) -> Result<u32> {
        self.entities
            .iter()
            .map(|entity| entity.id)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| invalid("entity ids overflow"))
    }
}

/// The records that a file's one IfcProject ties together.
struct Project {
    id: u32,
    owner_history: Option<u32>,
    site_placement: u32,
    contexts: Vec<u32>,
    units: Option<u32>,
}

impl Project {
    fn of(file: &StepFile, label: &str) -> Result<Self> {
        let id = unique_entity(&file.entities, "IFCPROJECT", label)?;
        let site = unique_entity(&file.entities, "IFCSITE", label)?;
        let args = file.arguments(id, label)?;
        let given = |index: usize| args.get(index).filter(|arg| arg.trim() != "$");
        Ok(Self {
            id,
            owner_history: given(1).map(|arg| reference(arg)).transpose()?,
            site_placement: file
                .arguments(site, label)?
                .get(5)
                .ok_or_else(|| invalid(format!("{label}: IFCSITE has no ObjectPlacement")))
                .and_then(|arg| reference(arg))?,
            contexts: match given(7) {
                Some(list) => tuple_references(list, label)?,
                None => Vec::new(),
            },
            units: given(8).map(|arg| reference(arg)).transpose()?,
        })
    }
}

/// Merge linked files into `host_step`.
///
/// `host_step` and every link's `step` are IFC4 STEP text as written by
/// [`super::write_step`]. With no links the host is returned byte for byte.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] when a file is not one-project IFC text,
/// a link is mirrored or its placement holds no finite rotation, an instance's
/// GlobalId is not an IFC GlobalId, or two objects come out with one GlobalId.
pub fn merge_step(host_step: &str, links: &[StepLink<'_>]) -> Result<String> {
    if links.is_empty() {
        return Ok(host_step.to_owned());
    }
    let mut merged = parse_step(host_step, "host")?;
    let project = Project::of(&merged, "host")?;
    let site = Frame::of_placement(&merged, project.site_placement, "host")?;
    let mut contexts = BTreeMap::new();
    for (name, id) in contexts_of(&merged, &project, "host")? {
        contexts.entry(name).or_insert(id);
    }
    let mut units = units_of(&merged, &project, "host")?;
    let mut makers: HashMap<String, u32> = merged
        .entities
        .iter()
        .filter(|entity| MAKERS.contains(&kind_of(&entity.body)))
        .map(|entity| (entity.body.clone(), entity.id))
        .collect();
    let mut global_ids = HashSet::new();
    for entity in &merged.entities {
        if let Some((_, id)) = global_id(&entity.body)? {
            claim(&mut global_ids, id, "host")?;
        }
    }
    let mut keys = HashSet::new();

    for (index, link) in links.iter().enumerate() {
        let label = format!("linked model {index}");
        let key = link_key(link.instance_global_id, &mut keys, &label)?;
        let placement = site.then(&Frame::of_link(link, &label)?);
        let linked = parse_step(link.step, &label)?;
        let own = Project::of(&linked, &label)?;
        let offset = merged.next_free()?;
        let moved = |id: u32| {
            offset
                .checked_add(id)
                .ok_or_else(|| invalid(format!("{label}: entity ids overflow")))
        };

        // What the merged file has already, by its id in the linked one.
        let mut there = HashMap::from([(own.id, project.id)]);
        there.extend(own.owner_history.zip(project.owner_history));
        for entity in &linked.entities {
            if !MAKERS.contains(&kind_of(&entity.body)) {
                continue;
            }
            let body = rewrite_references(&entity.body, &|old| match there.get(&old) {
                Some(same) => Ok(*same),
                None => moved(old),
            })?;
            let own = moved(entity.id)?;
            let id = *makers.entry(body).or_insert(own);
            if id != own {
                there.insert(entity.id, id);
            }
        }
        let own_contexts = contexts_of(&linked, &own, &label)?;
        for (name, id) in &own_contexts {
            if let Some(same) = contexts.get(name) {
                there.insert(*id, *same);
            }
        }
        let new_id = |old: u32| match there.get(&old) {
            Some(same) => Ok(*same),
            None => moved(old),
        };

        let twice = hashed_twice(&linked)?;
        let axis = moved(linked.next_free()?)?;
        for entity in &linked.entities {
            if there.contains_key(&entity.id) || own.units == Some(entity.id) {
                continue;
            }
            let mut body = rewrite_references(&entity.body, &new_id)?;
            if entity.id == own.site_placement {
                body = format!("IFCLOCALPLACEMENT($,#{axis})");
            }
            if let Some((_, id)) = global_id(&body)? {
                let id = linked_global_id(&key, &id, twice.contains(&entity.id));
                body = set_argument(&body, 0, &format!("'{id}'"))?;
                claim(&mut global_ids, id, &label)?;
            }
            merged.entities.push(Entity {
                id: moved(entity.id)?,
                body,
            });
        }
        merged.entities.extend(placement.entities(axis)?);

        for (name, id) in own_contexts {
            let id = new_id(id)?;
            contexts.entry(name).or_insert(id);
        }
        for (kind, unit) in units_of(&linked, &own, &label)? {
            if let Entry::Vacant(missing) = units.entry(kind) {
                missing.insert(moved(unit)?);
            }
        }
    }

    if let Some(assignment) = project.units {
        let list: Vec<String> = units.values().map(|unit| format!("#{unit}")).collect();
        for entity in &mut merged.entities {
            if entity.id == assignment {
                entity.body = format!("IFCUNITASSIGNMENT(({}))", list.join(","));
            }
        }
    }

    let ids: HashSet<u32> = merged.entities.iter().map(|entity| entity.id).collect();
    if ids.len() != merged.entities.len() {
        return Err(invalid("merged export has duplicate entity ids"));
    }
    let mut output = String::new();
    output.push_str(merged.prefix.trim_end());
    output.push('\n');
    for entity in &merged.entities {
        check_references(&entity.body, &ids)?;
        push_entity(&mut output, entity);
    }
    output.push_str(STEP_TAIL);
    Ok(output)
}

/// Record a GlobalId of the merged file, which has each once.
fn claim(global_ids: &mut HashSet<String>, id: String, label: &str) -> Result<()> {
    match global_ids.replace(id) {
        Some(twice) => Err(invalid(format!("{label}: GlobalId {twice} is there twice"))),
        None => Ok(()),
    }
}

/// What the GlobalIds of a link are made from: that of its instance. Revit's
/// export dialog adds a hyphen to one that's the same as an earlier link's but
/// for the case of its letters (revit-ifc, `IFCCommandOverrideApplication`),
/// as two links made one after the other can be.
fn link_key(instance: &str, keys: &mut HashSet<String>, label: &str) -> Result<String> {
    if expand_ifc_guid(instance).is_none() {
        return Err(invalid(format!(
            "{label}: instance GlobalId {instance:?} is not a 22-character IFC GlobalId"
        )));
    }
    let mut key = instance.to_owned();
    while !keys.insert(key.to_ascii_lowercase()) {
        key.push('-');
    }
    Ok(key)
}

/// The objects of a linked file whose GlobalId goes through the link's twice in
/// Revit's merged export: its elements, rooms, groups and types. The type of a
/// single instance goes once, as it has an id that's made from the instance's,
/// and so does a wall with a curtain grid.
fn hashed_twice(file: &StepFile) -> Result<HashSet<u32>> {
    let mut with_parts = HashSet::new();
    for entity in &file.entities {
        if kind_of(&entity.body) == "IFCRELAGGREGATES" {
            let (_, args) = arguments(&entity.body)?;
            with_parts.extend(args.get(4).map(|whole| reference(whole)).transpose()?);
        }
    }
    let mut twice = HashSet::new();
    let mut elements = HashSet::new();
    let mut types = Vec::new();
    for entity in &file.entities {
        let Some((kind, id)) = global_id(&entity.body)? else {
            continue;
        };
        let has_grid = kind == "IFCCURTAINWALL" && with_parts.contains(&entity.id);
        if is_a(&kind, "IFCTYPEOBJECT") {
            types.push((entity.id, id));
        } else if !has_grid
            && ["IFCELEMENT", "IFCSPACE", "IFCGROUP"]
                .iter()
                .any(|ancestor| is_a(&kind, ancestor))
        {
            twice.insert(entity.id);
            elements.insert(id);
        }
    }
    for (entity, id) in types {
        let instance = sub_element_global_id(&id, INSTANCE_AS_TYPE);
        if instance.is_none_or(|instance| !elements.contains(&instance)) {
            twice.insert(entity);
        }
    }
    Ok(twice)
}

/// The GlobalId that an object of a linked file has in the merged one (RE-607).
///
/// Revit hashes the link's (`key`) and the object's own with a colon between
/// them, and for most objects does that again with the result
/// ([`hashed_twice`]). An id that Revit makes from a text, such as an
/// opening's, a port's or a door type's, comes out otherwise here.
fn linked_global_id(key: &str, own: &str, twice: bool) -> String {
    let id = hashed_global_id(&format!("{key}:{own}"));
    if twice {
        hashed_global_id(&format!("{key}:{id}"))
    } else {
        id
    }
}

/// The contexts of a file's project and their subcontexts, each with what
/// tells it from the others: its identifier, type and target view.
fn contexts_of(file: &StepFile, project: &Project, label: &str) -> Result<Vec<([String; 3], u32)>> {
    let mut contexts = Vec::new();
    for entity in &file.entities {
        let sub = kind_of(&entity.body) == "IFCGEOMETRICREPRESENTATIONSUBCONTEXT";
        if !sub && !project.contexts.contains(&entity.id) {
            continue;
        }
        let args = file.arguments(entity.id, label)?;
        let text = |index: usize| args.get(index).map_or("$", |arg| arg.trim()).to_owned();
        let view = if sub { text(8) } else { "$".to_owned() };
        contexts.push(([text(0), text(1), view], entity.id));
    }
    Ok(contexts)
}

/// The units that a file's project declares, by their type. rvt-rs writes one
/// unit for each type, always the same, and declares those that a file's values
/// need. So a linked file with flow or power can need one that the host lacks.
fn units_of(file: &StepFile, project: &Project, label: &str) -> Result<BTreeMap<String, u32>> {
    let Some(assignment) = project.units else {
        return Ok(BTreeMap::new());
    };
    let args = file.arguments(assignment, label)?;
    let list = args
        .first()
        .ok_or_else(|| invalid(format!("{label}: IFCUNITASSIGNMENT has no Units")))?;
    let mut units = BTreeMap::new();
    for unit in tuple_references(list, label)? {
        let kind = file
            .arguments(unit, label)?
            .get(1)
            .map(|kind| kind.trim().to_owned())
            .ok_or_else(|| invalid(format!("{label}: unit #{unit} has no UnitType")))?;
        units.insert(kind, unit);
    }
    Ok(units)
}

/// A place in the project, metres: an origin and the directions x and z.
#[derive(Debug, Clone, Copy)]
struct Frame {
    origin: [f64; 3],
    x: [f64; 3],
    z: [f64; 3],
}

impl Frame {
    /// Where an IfcLocalPlacement that's relative to nothing puts things.
    fn of_placement(file: &StepFile, placement: u32, label: &str) -> Result<Self> {
        let args = file.arguments(placement, label)?;
        let (Some("$"), Some(axis)) = (args.first().map(|arg| arg.trim()), args.get(1)) else {
            return Err(invalid(format!(
                "{label}: IFCSITE placement #{placement} is relative to another"
            )));
        };
        let args = file.arguments(reference(axis)?, label)?;
        let triple = |index: usize, otherwise: Option<[f64; 3]>| -> Result<[f64; 3]> {
            match (args.get(index).map(|arg| arg.trim()), otherwise) {
                (None | Some("$"), Some(otherwise)) => Ok(otherwise),
                (Some(arg), _) if arg != "$" => {
                    let id = reference(arg)?;
                    let of = file.arguments(id, label)?;
                    of.first()
                        .and_then(|list| numbers(list))
                        .ok_or_else(|| invalid(format!("{label}: #{id} isn't three numbers")))
                }
                _ => Err(invalid(format!("{label}: IFCSITE has no Location"))),
            }
        };
        Ok(Self {
            origin: triple(0, None)?,
            z: triple(1, Some([0.0, 0.0, 1.0]))?,
            x: triple(2, Some([1.0, 0.0, 0.0]))?,
        })
    }

    /// Where a link's `m_Trf` puts it. Its columns are the directions of the
    /// linked model's axes in the project.
    fn of_link(link: &StepLink<'_>, label: &str) -> Result<Self> {
        let [x, y, z] = std::array::from_fn(|k| link.basis.map(|row| row[k]));
        let numbers = [x, y, z, link.origin_feet];
        if !numbers.iter().flatten().all(|value| value.is_finite()) {
            return Err(invalid(format!(
                "{label}: placement contains a non-finite number"
            )));
        }
        let near = |value: f64, wanted: f64| (value - wanted).abs() <= 1e-6;
        let unit = [x, y, z].iter().all(|axis| near(dot(*axis, *axis), 1.0));
        let square = [(x, y), (x, z), (y, z)]
            .iter()
            .all(|(a, b)| near(dot(*a, *b), 0.0));
        if !(unit && square) {
            return Err(invalid(format!("{label}: placement is not a rotation")));
        }
        if is_mirrored(&link.basis) {
            return Err(invalid(format!(
                "{label}: the link is mirrored, which isn't supported"
            )));
        }
        Ok(Self {
            origin: link.origin_feet.map(|value| value * FEET_TO_METRES),
            x,
            z,
        })
    }

    /// `inner`, which is given in this frame, in the project.
    fn then(&self, inner: &Self) -> Self {
        let y = cross(self.z, self.x);
        let turned = |v: [f64; 3]| {
            std::array::from_fn(|k| self.x[k] * v[0] + y[k] * v[1] + self.z[k] * v[2])
        };
        let moved = turned(inner.origin);
        Self {
            origin: std::array::from_fn(|k| self.origin[k] + moved[k]),
            x: turned(inner.x),
            z: turned(inner.z),
        }
    }

    /// The IfcAxis2Placement3D with the entity id `axis`, and what it needs
    /// with the three after it.
    fn entities(&self, axis: u32) -> Result<[Entity; 4]> {
        let last = axis
            .checked_add(3)
            .ok_or_else(|| invalid("entity ids overflow"))?;
        let triple = |v: [f64; 3]| v.map(real).join(",");
        Ok([
            (
                axis,
                format!("IFCAXIS2PLACEMENT3D(#{},#{},#{last})", axis + 1, axis + 2),
            ),
            (
                axis + 1,
                format!("IFCCARTESIANPOINT(({}))", triple(self.origin)),
            ),
            (axis + 2, format!("IFCDIRECTION(({}))", triple(self.z))),
            (last, format!("IFCDIRECTION(({}))", triple(self.x))),
        ]
        .map(|(id, body)| Entity { id, body }))
    }
}

/// Whether a link's `m_Trf.m_3x3` turns what's left-handed into right-handed.
fn is_mirrored([a, b, c]: &[[f64; 3]; 3]) -> bool {
    dot(*a, cross(*b, *c)) < 0.0
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The three numbers of a STEP list.
fn numbers(list: &str) -> Option<[f64; 3]> {
    let inner = list.trim().strip_prefix('(')?.strip_suffix(')')?;
    let values: Option<Vec<f64>> = inner
        .split(',')
        .map(|value| value.trim().parse().ok())
        .collect();
    values?.try_into().ok()
}

fn push_entity(output: &mut String, entity: &Entity) {
    output.push('#');
    output.push_str(&entity.id.to_string());
    output.push('=');
    output.push_str(&entity.body);
    output.push_str(";\n");
}

fn unique_entity(entities: &[Entity], wanted: &str, label: &str) -> Result<u32> {
    let found: Vec<u32> = entities
        .iter()
        .filter(|entity| kind_of(&entity.body) == wanted)
        .map(|entity| entity.id)
        .collect();
    match found.as_slice() {
        [only] => Ok(*only),
        [] => Err(invalid(format!("{label}: no {wanted}"))),
        _ => Err(invalid(format!(
            "{label}: {} {wanted} records; expected one",
            found.len()
        ))),
    }
}

/// Export the project's linked files and merge them into its IFC.
///
/// Each file is looked for in `links.folder` under the name Revit saved for
/// it, the last part of its path, before any of them is exported. They're
/// exported with the same [`ExportOptions`] as the project. Without links this
/// returns the project's IFC unchanged. Left out, and named in the warnings, are
/// a link to another kind of file, one that's unloaded in the project and one
/// that's mirrored, as Revit's export dialog leaves out the last two (RE-607). A
/// link inside a linked file is written, too, where it's attached to that file.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] when a linked file isn't there and
/// `links.leave_out_missing` isn't set, when its export does not pass the
/// quality mode, or when merging fails as in [`merge_step`]. Errors from
/// opening or exporting a linked file are returned as they are.
pub fn export_linked_step(
    host: &mut crate::RevitFile,
    host_model: &IfcModel,
    options: &ExportOptions,
    step_options: &StepOptions,
    links: &LinkOptions<'_>,
) -> Result<LinkedExport> {
    let mut export = LinkedExport {
        step: step_text(host_model, options, step_options)?,
        links: Vec::new(),
        warnings: Vec::new(),
        partial: Vec::new(),
    };
    let models = linked_models(host)
        .map_err(|error| invalid(format!("could not read the host's linked models: {error}")))?;
    let mut found: Vec<(&LinkedModel, PathBuf)> = Vec::new();
    for model in &models {
        // The path is another machine's, with that machine's separators. Only its last part counts.
        let name = model.path.rsplit(['/', '\\', ':']).next();
        let name = name.unwrap_or_default().trim();
        let is_revit = Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("rvt"));
        if !is_revit {
            export.warnings.push(format!(
                "the link {:?} is to {name:?}, which is not a Revit file, so the IFC lacks it",
                model.name
            ));
        } else if model.unloaded {
            // What an unloaded link holds goes without saying.
            if model.parent_id.is_none() {
                export.warnings.push(format!(
                    "the link {:?} is unloaded in the project, so the IFC lacks it",
                    model.name
                ));
            }
        } else if is_mirrored(&model.placement.basis) {
            export.warnings.push(format!(
                "the link {:?} is mirrored, which Revit doesn't export either, so the IFC lacks it",
                model.name
            ));
        } else if let Some(path) = find_file(links.folder, name) {
            found.push((model, path));
        } else {
            let missing = format!(
                "the linked file {name:?} is not in {}",
                links.folder.display()
            );
            if !links.leave_out_missing {
                return Err(invalid(format!(
                    "{missing}; --allow-partial writes the IFC without it"
                )));
            }
            export
                .warnings
                .push(format!("{missing}, so the IFC lacks it"));
        }
    }
    if found.is_empty() {
        return Ok(export);
    }
    let global_ids = revit_global_ids(host)
        .map_err(|error| invalid(format!("could not read the host's GlobalIds: {error}")))?;

    let mut steps: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (model, path) in &found {
        let missing = || {
            invalid(format!(
                "linked model instance {} has no GlobalId in the host",
                model.instance_id
            ))
        };
        let instance = ElementId::from_raw(model.instance_id).ok_or_else(missing)?;
        let instance_global_id = instance
            .as_u32()
            .and_then(|id| global_ids.get(&id))
            .cloned()
            .ok_or_else(missing)?;
        if let Entry::Vacant(first) = steps.entry(path.clone()) {
            first.insert(linked_step(
                path,
                options,
                step_options,
                links,
                &mut export,
            )?);
        }
        export.links.push(LinkedFile {
            instance,
            instance_global_id,
            path: path.clone(),
        });
    }
    let placed: Vec<StepLink<'_>> = found
        .iter()
        .zip(&export.links)
        .map(|((model, path), link)| StepLink {
            instance_global_id: &link.instance_global_id,
            basis: model.placement.basis,
            origin_feet: model.placement.origin,
            step: &steps[path],
        })
        .collect();
    export.step = merge_step(&export.step, &placed)?;
    Ok(export)
}

/// The IFC of one linked file by itself. What it says of itself goes to
/// `export`.
fn linked_step(
    path: &Path,
    options: &ExportOptions,
    step_options: &StepOptions,
    links: &LinkOptions<'_>,
    export: &mut LinkedExport,
) -> Result<String> {
    let mut file = crate::RevitFile::open_with_limits(path, links.open)?;
    let run = run_export_with_limits(&mut file, options, links.walker)?;
    let label = format!("linked model {}", path.display());
    for note in &run.notes {
        export.warnings.push(if links.anonymize {
            format!("{label}: {}", note.anonymized())
        } else {
            format!("{label}: {note}")
        });
    }
    if let Some(stops) = run.diagnostics.work_budget_stops() {
        export.warnings.push(format!(
            "{label}: warning: {} reader(s) stopped at a work budget:",
            stops.len()
        ));
        let lines = crate::cli::work_budget_report(stops);
        export
            .warnings
            .extend(lines.into_iter().map(|line| format!("{label}: {line}")));
    }
    if run.diagnostics.is_partial() {
        export.warnings.push(format!(
            "{label}: {} stream(s) not read whole:",
            run.unread.len()
        ));
        let lines = crate::cli::unread_stream_report(&run.unread);
        export
            .warnings
            .extend(lines.into_iter().map(|line| format!("{label}: {line}")));
        export.partial.push(path.to_owned());
    }
    options
        .mode
        .validate(&run.diagnostics)
        .map_err(|error| invalid(format!("{label}: {error}")))?;
    step_text(&run.model, options, step_options)
}

fn step_text(
    model: &IfcModel,
    options: &ExportOptions,
    step_options: &StepOptions,
) -> Result<String> {
    let mut bytes = Vec::new();
    if options.revit_set_placement {
        write_step_to_with_space_materials(model, step_options, &mut bytes)?;
    } else {
        write_step_to(model, step_options, &mut bytes)?;
    }
    String::from_utf8(bytes)
        .map_err(|error| invalid(format!("the STEP writer wrote invalid UTF-8: {error}")))
}

/// The file of `folder` with this name, whatever the case of its letters.
fn find_file(folder: &Path, name: &str) -> Option<PathBuf> {
    let exact = folder.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(name)
        })
        .map(|entry| entry.path())
        .find(|path| path.is_file())
}

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidInput(message.into())
}

fn short(text: &str) -> String {
    text.chars().take(80).collect()
}

fn parse_step(text: &str, label: &str) -> Result<StepFile> {
    let trimmed = text.trim_end();
    let after_semicolon = trimmed
        .strip_suffix(';')
        .ok_or_else(|| invalid(format!("{label}: STEP end marker missing")))?
        .trim_end();
    let after_end = after_semicolon
        .strip_suffix("END-ISO-10303-21")
        .ok_or_else(|| invalid(format!("{label}: STEP end marker missing")))?
        .trim_end();
    let after_semi = after_end
        .strip_suffix(';')
        .ok_or_else(|| invalid(format!("{label}: STEP end marker malformed")))?
        .trim_end();
    let data = after_semi
        .strip_suffix("ENDSEC")
        .ok_or_else(|| invalid(format!("{label}: STEP data section end missing")))?
        .trim_end();
    let Some(data_start) = find_data_marker(data) else {
        return Err(invalid(format!("{label}: STEP DATA section missing")));
    };
    let prefix_end = data_start + "DATA;".len();
    let prefix = data[..prefix_end].to_owned();
    let body = &data[prefix_end..];
    let statements = split_statements(body, label)?;
    let mut entities = Vec::with_capacity(statements.len());
    let mut ids = HashSet::new();
    for statement in statements {
        let statement = statement.trim();
        if statement.is_empty() {
            continue;
        }
        let Some(rest) = statement.strip_prefix('#') else {
            return Err(invalid(format!(
                "{label}: expected an entity, found {:?}",
                short(statement)
            )));
        };
        let Some((id, body)) = rest.split_once('=') else {
            return Err(invalid(format!(
                "{label}: entity has no '=': {:?}",
                short(statement)
            )));
        };
        let id: u32 = id
            .parse()
            .map_err(|_| invalid(format!("{label}: bad entity id {id:?}")))?;
        if !ids.insert(id) {
            return Err(invalid(format!("{label}: duplicate entity #{id}")));
        }
        let body = body.trim().to_owned();
        if let Err(error) = arguments(&body) {
            return Err(invalid(format!(
                "{label}: entity #{id}: {}",
                error_message(&error)
            )));
        }
        entities.push(Entity { id, body });
    }
    Ok(StepFile { prefix, entities })
}

fn error_message(error: &Error) -> String {
    error.to_string()
}

/// The first `DATA;` token outside STEP strings and comments.
fn find_data_marker(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    let mut in_comment = false;
    while i < bytes.len() {
        if in_comment {
            if bytes[i..].starts_with(b"*/") {
                in_comment = false;
                i += 2;
            } else {
                i += 1;
            }
        } else if in_string {
            if bytes[i] == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_string = false;
            }
            i += 1;
        } else if bytes[i..].starts_with(b"/*") {
            in_comment = true;
            i += 2;
        } else if bytes[i] == b'\'' {
            in_string = true;
            i += 1;
        } else if bytes[i..].starts_with(b"DATA;") && (i == 0 || bytes[i - 1].is_ascii_whitespace())
        {
            return Some(i);
        } else {
            i += 1;
        }
    }
    None
}

/// Split STEP statements at semicolons outside quoted strings.
fn split_statements<'a>(text: &'a str, label: &str) -> Result<Vec<&'a str>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_string = false;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if in_string {
            if byte == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_string = false;
            }
        } else if byte == b'\'' {
            in_string = true;
        } else if byte == b';' {
            out.push(&text[start..i]);
            start = i + 1;
        }
        i += 1;
    }
    if in_string {
        return Err(invalid(format!("{label}: unterminated STEP string")));
    }
    if !text[start..].trim().is_empty() {
        return Err(invalid(format!(
            "{label}: text after the last STEP statement: {:?}",
            short(text[start..].trim())
        )));
    }
    Ok(out)
}

/// The entity type and top-level arguments of a STEP record body.
fn arguments(body: &str) -> Result<(String, Vec<String>)> {
    let Some(open) = body.find('(') else {
        return Err(invalid(format!("not an entity body: {body:?}")));
    };
    let kind = body[..open].trim();
    if kind.is_empty() || !body.trim_end().ends_with(')') {
        return Err(invalid(format!("not an entity body: {:?}", short(body))));
    }
    let close = body.trim_end().len() - 1;
    let inner = &body[open + 1..close];
    let mut args = Vec::new();
    let mut start = 0;
    let mut depth = 0_i32;
    let mut in_string = false;
    let bytes = inner.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if in_string {
            if byte == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_string = false;
            }
        } else if byte == b'\'' {
            in_string = true;
        } else if byte == b'(' {
            depth += 1;
        } else if byte == b')' {
            depth -= 1;
            if depth < 0 {
                return Err(invalid(format!(
                    "unbalanced parentheses in entity body {:?}",
                    short(body)
                )));
            }
        } else if byte == b',' && depth == 0 {
            args.push(inner[start..i].to_owned());
            start = i + 1;
        }
        i += 1;
    }
    if in_string || depth != 0 {
        return Err(invalid(format!(
            "unbalanced parentheses or string in entity body {:?}",
            short(body)
        )));
    }
    if !inner.trim().is_empty() {
        args.push(inner[start..].to_owned());
    }
    Ok((kind.to_owned(), args))
}

fn set_argument(body: &str, index: usize, value: &str) -> Result<String> {
    let (kind, mut args) = arguments(body)?;
    let Some(slot) = args.get_mut(index) else {
        return Err(invalid(format!(
            "{kind} has {} arguments, no argument {index}",
            args.len()
        )));
    };
    *slot = value.to_owned();
    Ok(format!("{kind}({})", args.join(",")))
}

fn reference(arg: &str) -> Result<u32> {
    let arg = arg.trim();
    let Some(digits) = arg.strip_prefix('#') else {
        return Err(invalid(format!(
            "expected an entity reference, found {arg:?}"
        )));
    };
    digits
        .parse()
        .map_err(|_| invalid(format!("bad entity reference {arg:?}")))
}

fn tuple_references(arg: &str, label: &str) -> Result<Vec<u32>> {
    let arg = arg.trim();
    let inner = arg
        .strip_prefix('(')
        .and_then(|arg| arg.strip_suffix(')'))
        .ok_or_else(|| invalid(format!("{label}: expected a list of references")))?;
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    inner
        .split(',')
        .map(reference)
        .collect::<Result<Vec<_>>>()
        .map_err(|error| invalid(format!("{label}: {}", error_message(&error))))
}

/// The entity type of a STEP record body, upper case as rvt-rs writes it.
fn kind_of(body: &str) -> &str {
    body.split('(').next().unwrap_or_default().trim()
}

/// The entity type and GlobalId of a record that has one, an IfcRoot. A quoted
/// first argument alone doesn't tell: a property's name can look like one.
fn global_id(body: &str) -> Result<Option<(String, String)>> {
    if !is_a(kind_of(body), "IFCROOT") {
        return Ok(None);
    }
    let (kind, args) = arguments(body)?;
    let id = args
        .first()
        .and_then(|arg| arg.trim().strip_prefix('\'')?.strip_suffix('\''))
        .filter(|id| expand_ifc_guid(id).is_some())
        .ok_or_else(|| invalid(format!("{:?} has no GlobalId", short(body))))?;
    Ok(Some((kind, id.to_owned())))
}

/// Rewrite every entity reference `#id` in a body, outside quoted strings.
fn rewrite_references(body: &str, lookup: &impl Fn(u32) -> Result<u32>) -> Result<String> {
    let mut out = String::with_capacity(body.len());
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let byte = bytes[i];
        if in_string {
            let ch = body[i..].chars().next().expect("i is in bounds");
            out.push(ch);
            i += ch.len_utf8();
            if byte == b'\'' {
                if bytes.get(i) == Some(&b'\'') {
                    out.push('\'');
                    i += 1;
                } else {
                    in_string = false;
                }
            }
        } else if byte == b'\'' {
            in_string = true;
            out.push('\'');
            i += 1;
        } else if byte == b'#' {
            let digits_start = i + 1;
            let mut end = digits_start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end == digits_start {
                return Err(invalid(format!(
                    "'#' is not followed by an entity id in {:?}",
                    short(body)
                )));
            }
            let old: u32 = body[digits_start..end].parse().map_err(|_| {
                invalid(format!(
                    "bad entity reference #{}",
                    &body[digits_start..end]
                ))
            })?;
            out.push('#');
            out.push_str(&lookup(old)?.to_string());
            i = end;
        } else {
            let ch = body[i..].chars().next().expect("i is in bounds");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    if in_string {
        return Err(invalid(format!("unterminated string in {:?}", short(body))));
    }
    Ok(out)
}

fn check_references(body: &str, ids: &HashSet<u32>) -> Result<()> {
    let bytes = body.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let byte = bytes[i];
        if in_string {
            if byte == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_string = false;
            }
        } else if byte == b'\'' {
            in_string = true;
        } else if byte == b'#' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            let id: u32 = body[start..end]
                .parse()
                .map_err(|_| invalid("bad entity reference in merged export"))?;
            if !ids.contains(&id) {
                return Err(invalid(format!(
                    "merged export references missing entity #{id}"
                )));
            }
            i = end;
            continue;
        }
        i += 1;
    }
    if in_string {
        return Err(invalid("unterminated string in an entity body"));
    }
    Ok(())
}

/// A STEP REAL, never in exponent form.
fn real(value: f64) -> String {
    let value = if value.abs() < 1e-15 { 0.0 } else { value };
    let mut text = format!("{value:.15}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.push('0');
    }
    text
}
