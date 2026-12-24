//! Opt-in merge of Revit-linked models into a host IFC export (#2290).
//!
//! A host project saved with Revit links is exported on its own by default.
//! [`export_linked_step`] also exports each linked RVT and merges its STEP
//! records into the host file, placing each link by the host instance's
//! `m_Trf`. Every linked file keeps its own building, storeys and spatial
//! containment. Each linked site is aggregated by the host project, and each
//! linked building's placement is reparented under the host building by its
//! link transform. The linked storeys and their containment are not rewritten.
//!
//! GlobalIds already in the merged file are remapped by the deterministic
//! rule the issue's owner gave:
//! `hashed_global_id("<link instance GlobalId>:<element's own GlobalId>")`.
//! Collisions with the host and with earlier link instances both take that
//! rule. No Revit export of a merged single file is available here, so this
//! is not a claim about the bytes Revit writes for such a file.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::reader::OpenLimits;
use crate::research::native_linked_models::{LinkedModel, linked_models};
use crate::research::revit_global_ids::{expand_ifc_guid, hashed_global_id, revit_global_ids};
use crate::walker::WalkerLimits;
use crate::{Error, Result};

use super::IfcModel;
use super::export_pipeline::{ExportOptions, run_export_with_limits};
use super::step_writer::{StepOptions, write_step_to, write_step_to_with_space_materials};

const STEP_TAIL: &str = "ENDSEC;\nEND-ISO-10303-21;\n";

/// One linked model to merge: its placement in the host and its own STEP text.
#[derive(Debug, Clone, Copy)]
pub struct StepLink<'a> {
    /// The host link instance's 22-character IFC GlobalId. It keys the
    /// deterministic GlobalId remapping.
    pub instance_global_id: &'a str,
    /// The three rows of the host instance's `m_Trf.m_3x3`.
    pub basis: [[f64; 3]; 3],
    /// The host instance's `m_Trf.m_or`, in feet.
    pub origin_feet: [f64; 3],
    /// The linked model's own IFC export.
    pub step: &'a str,
}

/// A host STEP with all its linked models merged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedStep {
    /// The merged ISO 10303-21 text.
    pub step: String,
    /// How many GlobalIds each link needed remapping, in [`StepLink`] order.
    pub renamed_global_ids: Vec<usize>,
}

/// Limits used to read and export every linked file.
#[derive(Debug, Clone, Copy)]
pub struct LinkedLimits {
    /// Limits for the linked files' exporter walker.
    pub walker: WalkerLimits,
    /// Limits for opening the linked RVT files.
    pub open: OpenLimits,
}

/// One link instance written to the merged STEP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedFile {
    /// The host `RvtLinkInstance` ElementId.
    pub instance_id: u64,
    /// The host link instance's GlobalId.
    pub instance_global_id: String,
    /// The linked RVT read for this instance.
    pub path: PathBuf,
    /// How many of its GlobalIds differed from every id already in the file.
    pub renamed_global_ids: usize,
}

/// The merged export, its link instances, and anything its files left out.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedExport {
    /// The merged ISO 10303-21 text.
    pub step: String,
    /// One record per link instance, in the order they were merged.
    pub links: Vec<LinkedFile>,
    /// Notes, work-budget warnings and unread streams from the linked files.
    pub warnings: Vec<String>,
    /// Linked files whose export was partial. The caller decides whether to
    /// write it, as for the host.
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
    fn entity(&self, id: u32) -> Option<&Entity> {
        self.entities.iter().find(|entity| entity.id == id)
    }
}

/// Merge linked STEP files into `host_step`.
///
/// `host_step` and every link's `step` are IFC4 STEP text as written by
/// [`super::write_step`]. With no links the host is returned byte for byte.
/// The host project aggregates each linked site; each linked building is
/// placed under the host building by its link's rigid rotation and origin.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] when a file is not one-project IFC text,
/// a placement is not a finite proper rotation, an instance GlobalId is not
/// an IFC GlobalId, or a remapped GlobalId already exists.
pub fn merge_step(host_step: &str, links: &[StepLink<'_>]) -> Result<MergedStep> {
    if links.is_empty() {
        return Ok(MergedStep {
            step: host_step.to_owned(),
            renamed_global_ids: Vec::new(),
        });
    }
    for (index, link) in links.iter().enumerate() {
        if expand_ifc_guid(link.instance_global_id).is_none() {
            return Err(invalid(format!(
                "linked model {index}: instance GlobalId {:?} is not a 22-character IFC GlobalId",
                link.instance_global_id
            )));
        }
    }

    let host = parse_step(host_step, "host")?;
    let host_project = unique_entity(&host.entities, "IFCPROJECT", "host")?;
    let host_building = unique_entity(&host.entities, "IFCBUILDING", "host")?;
    let _host_site = unique_entity(&host.entities, "IFCSITE", "host")?;
    let host_relation = unique_root_relation(&host.entities, host_project, "host")?;
    let host_building_placement = placement_of(&host, host_building, "host")?;

    let mut next_free = host
        .entities
        .iter()
        .map(|entity| entity.id)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| invalid("host: entity ids overflow"))?;
    let mut seen = HashSet::new();
    let host_entity_ids = host_ids(&host);
    for entity in &host.entities {
        if let Some(guid) = global_id(&entity.body)? {
            if !seen.insert(guid.clone()) {
                return Err(invalid(format!(
                    "host: duplicate GlobalId {guid} on entity #{}",
                    entity.id
                )));
            }
        }
        check_references(&entity.body, &host_entity_ids)?;
    }

    let host_related_arg = host
        .entity(host_relation)
        .ok_or_else(|| invalid("host: root IFCRELAGGREGATES disappeared"))?
        .body
        .clone();
    let (_, host_related_args) = arguments(&host_related_arg)?;
    let related = host_related_args
        .get(5)
        .ok_or_else(|| invalid("host root IFCRELAGGREGATES has no RelatedObjects"))?;
    let mut host_related = tuple_references(related, "host root IFCRELAGGREGATES")?;
    let mut appended = Vec::new();
    let mut renamed_global_ids = Vec::with_capacity(links.len());

    for (index, link) in links.iter().enumerate() {
        let label = format!("linked model {index}");
        let linked = parse_step(link.step, &label)?;
        let project = unique_entity(&linked.entities, "IFCPROJECT", &label)?;
        let building = unique_entity(&linked.entities, "IFCBUILDING", &label)?;
        let site = unique_entity(&linked.entities, "IFCSITE", &label)?;
        let _site_relation = unique_root_relation(&linked.entities, project, &label)?;
        let building_placement = placement_of(&linked, building, &label)?;
        let axes = placement_axes(link, &label)?;

        let max_linked = linked
            .entities
            .iter()
            .map(|entity| entity.id)
            .max()
            .unwrap_or(0);
        let offset = next_free;
        let point = offset
            .checked_add(max_linked)
            .and_then(|id| id.checked_add(1))
            .ok_or_else(|| invalid(format!("{label}: entity ids overflow")))?;
        let z_dir = point
            .checked_add(1)
            .ok_or_else(|| invalid("entity ids overflow"))?;
        let x_dir = point
            .checked_add(2)
            .ok_or_else(|| invalid("entity ids overflow"))?;
        let axis = point
            .checked_add(3)
            .ok_or_else(|| invalid("entity ids overflow"))?;
        next_free = point
            .checked_add(4)
            .ok_or_else(|| invalid("entity ids overflow"))?;

        let new_id = |old: u32| -> Result<u32> {
            if old == project {
                Ok(host_project)
            } else {
                offset
                    .checked_add(old)
                    .ok_or_else(|| invalid(format!("{label}: entity ids overflow")))
            }
        };
        let mut renamed = 0_usize;
        for entity in &linked.entities {
            if entity.id == project {
                continue;
            }
            let (kind, args) = arguments(&entity.body)?;
            if kind.eq_ignore_ascii_case("IFCRELAGGREGATES")
                && args.get(4).and_then(|arg| reference(arg).ok()) == Some(project)
            {
                continue;
            }
            let id = new_id(entity.id)?;
            let mut body = rewrite_references(&entity.body, &new_id)?;
            if entity.id == building_placement {
                // The building's existing placement is also what its storeys
                // and their contents point at. Change that placement in place
                // so the whole building, and only that building, moves.
                body = set_argument(&body, 0, &format!("#{host_building_placement}"))?;
                body = set_argument(&body, 1, &format!("#{axis}"))?;
            }
            if let Some(original) = global_id(&body)? {
                if seen.contains(&original) {
                    let key = format!("{}:{original}", link.instance_global_id);
                    let candidate = hashed_global_id(&key);
                    if seen.contains(&candidate) {
                        return Err(invalid(format!(
                            "{label}: remapped GlobalId {candidate} already exists"
                        )));
                    }
                    body = set_argument(&body, 0, &format!("'{candidate}'"))?;
                    seen.insert(candidate);
                    renamed += 1;
                } else {
                    seen.insert(original);
                }
            }
            appended.push(Entity { id, body });
        }

        // The building's placement relative to the host building is m_Trf.
        let origin = link.origin_feet.map(|value| value * 0.3048);
        appended.push(Entity {
            id: point,
            body: format!(
                "IFCCARTESIANPOINT(({},{},{}))",
                real(origin[0]),
                real(origin[1]),
                real(origin[2])
            ),
        });
        appended.push(Entity {
            id: z_dir,
            body: format!(
                "IFCDIRECTION(({},{},{}))",
                real(axes.z[0]),
                real(axes.z[1]),
                real(axes.z[2])
            ),
        });
        appended.push(Entity {
            id: x_dir,
            body: format!(
                "IFCDIRECTION(({},{},{}))",
                real(axes.x[0]),
                real(axes.x[1]),
                real(axes.x[2])
            ),
        });
        appended.push(Entity {
            id: axis,
            body: format!("IFCAXIS2PLACEMENT3D(#{point},#{z_dir},#{x_dir})"),
        });
        host_related.push(new_id(site)?);
        renamed_global_ids.push(renamed);
    }

    let relation_body = set_argument(
        &host.entity(host_relation).expect("relation exists").body,
        5,
        &format!(
            "({})",
            host_related
                .iter()
                .map(|id| format!("#{id}"))
                .collect::<Vec<_>>()
                .join(",")
        ),
    )?;
    let mut merged = host.entities;
    for entity in &mut merged {
        if entity.id == host_relation {
            entity.body = relation_body.clone();
        }
    }

    let mut output = String::new();
    output.push_str(host.prefix.trim_end());
    output.push('\n');
    for entity in &merged {
        push_entity(&mut output, entity);
    }
    for entity in &appended {
        push_entity(&mut output, entity);
    }
    output.push_str(STEP_TAIL);
    merged.extend(appended);

    let merged_ids: HashSet<u32> = merged.iter().map(|entity| entity.id).collect();
    if merged_ids.len() != merged.len() {
        return Err(invalid("merged export has duplicate entity ids"));
    }
    for entity in &merged {
        check_references(&entity.body, &merged_ids)?;
    }

    Ok(MergedStep {
        step: output,
        renamed_global_ids,
    })
}

fn host_ids(host: &StepFile) -> HashSet<u32> {
    host.entities.iter().map(|entity| entity.id).collect()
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
        .filter(|entity| {
            arguments(&entity.body)
                .map(|(kind, _)| kind.eq_ignore_ascii_case(wanted))
                .unwrap_or(false)
        })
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

fn unique_root_relation(entities: &[Entity], project: u32, label: &str) -> Result<u32> {
    let found: Vec<u32> = entities
        .iter()
        .filter_map(|entity| {
            let (kind, args) = arguments(&entity.body).ok()?;
            if kind.eq_ignore_ascii_case("IFCRELAGGREGATES")
                && args.get(4).and_then(|arg| reference(arg).ok()) == Some(project)
            {
                Some(entity.id)
            } else {
                None
            }
        })
        .collect();
    match found.as_slice() {
        [only] => Ok(*only),
        [] => Err(invalid(format!(
            "{label}: no IFCRELAGGREGATES from its IFCPROJECT"
        ))),
        _ => Err(invalid(format!(
            "{label}: {} root IFCRELAGGREGATES records; expected one",
            found.len()
        ))),
    }
}

fn placement_of(file: &StepFile, building: u32, label: &str) -> Result<u32> {
    let entity = file
        .entity(building)
        .ok_or_else(|| invalid(format!("{label}: building #{building} missing")))?;
    let (_, args) = arguments(&entity.body)?;
    let placement = args
        .get(5)
        .ok_or_else(|| invalid(format!("{label}: IFCBUILDING has no ObjectPlacement")))
        .and_then(|arg| reference(arg))?;
    let placement_entity = file.entity(placement).ok_or_else(|| {
        invalid(format!(
            "{label}: IFCBUILDING placement #{placement} missing"
        ))
    })?;
    let (kind, _) = arguments(&placement_entity.body)?;
    if !kind.eq_ignore_ascii_case("IFCLOCALPLACEMENT") {
        return Err(invalid(format!(
            "{label}: IFCBUILDING placement #{placement} is {kind}, not IFCLOCALPLACEMENT"
        )));
    }
    Ok(placement)
}

struct PlacementAxes {
    x: [f64; 3],
    z: [f64; 3],
}

fn placement_axes(link: &StepLink<'_>, label: &str) -> Result<PlacementAxes> {
    let b = link.basis;
    if !b.iter().flatten().all(|value| value.is_finite())
        || !link.origin_feet.iter().all(|value| value.is_finite())
    {
        return Err(invalid(format!(
            "{label}: placement contains a non-finite number"
        )));
    }
    let col = |k: usize| -> [f64; 3] { [b[0][k], b[1][k], b[2][k]] };
    let x = col(0);
    let y = col(1);
    let z = col(2);
    let dot = |a: [f64; 3], c: [f64; 3]| a[0] * c[0] + a[1] * c[1] + a[2] * c[2];
    let norm = |v: [f64; 3]| dot(v, v).sqrt();
    for (name, value) in [("x", x), ("y", y), ("z", z)] {
        if (norm(value) - 1.0).abs() > 1e-6 {
            return Err(invalid(format!(
                "{label}: placement's {name} column is not a unit vector"
            )));
        }
    }
    for (a_name, a, c_name, c) in [("x", x, "y", y), ("x", x, "z", z), ("y", y, "z", z)] {
        if dot(a, c).abs() > 1e-6 {
            return Err(invalid(format!(
                "{label}: placement's {a_name} and {c_name} columns are not orthogonal"
            )));
        }
    }
    let determinant = dot(
        x,
        [
            y[1] * z[2] - y[2] * z[1],
            y[2] * z[0] - y[0] * z[2],
            y[0] * z[1] - y[1] * z[0],
        ],
    );
    if (determinant - 1.0).abs() > 1e-6 {
        return Err(invalid(format!(
            "{label}: placement is not a proper rotation (determinant {determinant})"
        )));
    }
    Ok(PlacementAxes {
        x: x.map(|value| value / norm(x)),
        z: z.map(|value| value / norm(z)),
    })
}

/// Export each linked RVT a host references and merge them into its IFC.
///
/// The folder `link_dir` is searched for the file name Revit saved in each
/// link (the last component of its Windows path). Links keep the order
/// the host's linked-model reader returns, by
/// instance ElementId. When the host has no
/// links this returns its IFC unchanged. Linked files are opened and exported
/// with the next limits and the same [`ExportOptions`] as the host, then
/// serialised with `step_options`.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] when a link's file is missing, its
/// export does not pass the selected quality mode, or merging fails as in
/// [`merge_step`]. Errors from opening or exporting a linked RVT are
/// returned as they are from [`run_export_with_limits`].
pub fn export_linked_step(
    host: &mut crate::RevitFile,
    host_model: &IfcModel,
    options: &ExportOptions,
    limits: LinkedLimits,
    step_options: &StepOptions,
    link_dir: &Path,
    anonymize: bool,
) -> Result<LinkedExport> {
    let host_step = step_text(host_model, options, step_options)?;
    let models: Vec<LinkedModel> = linked_models(host)
        .map_err(|error| invalid(format!("could not read the host's linked models: {error}")))?;
    if models.is_empty() {
        return Ok(LinkedExport {
            step: host_step,
            links: Vec::new(),
            warnings: Vec::new(),
            partial: Vec::new(),
        });
    }
    let host_guids = revit_global_ids(host)
        .map_err(|error| invalid(format!("could not read the host's GlobalIds: {error}")))?;

    let mut unique: Vec<CachedStep> = Vec::new();
    let mut by_path: HashMap<PathBuf, usize> = HashMap::new();
    let mut placements: Vec<PlacedInstance> = Vec::new();
    let mut warnings = Vec::new();
    let mut partial = Vec::new();

    for model in &models {
        let instance = u32::try_from(model.instance_id)
            .ok()
            .and_then(|id| host_guids.get(&id))
            .cloned()
            .ok_or_else(|| {
                invalid(format!(
                    "linked model instance {} has no GlobalId in the host",
                    model.instance_id
                ))
            })?;
        if expand_ifc_guid(&instance).is_none() {
            return Err(invalid(format!(
                "linked model instance {} has an invalid GlobalId {instance:?}",
                model.instance_id
            )));
        }
        let path = resolve_link(link_dir, &model.path, &model.name)?;
        let index = if let Some(&index) = by_path.get(&path) {
            index
        } else {
            let mut linked_file = crate::RevitFile::open_with_limits(&path, limits.open)?;
            let run = run_export_with_limits(&mut linked_file, options, limits.walker)?;
            let label = path.display();
            for note in &run.notes {
                if anonymize {
                    warnings.push(format!("linked model {label}: {}", note.anonymized()));
                } else {
                    warnings.push(format!("linked model {label}: {note}"));
                }
            }
            if let Some(stops) = run.diagnostics.work_budget_stops() {
                warnings.push(format!(
                    "linked model {label}: warning: {} reader(s) stopped at a work budget:",
                    stops.len()
                ));
                warnings.extend(
                    crate::cli::work_budget_report(stops)
                        .into_iter()
                        .map(|line| format!("linked model {label}: {line}")),
                );
            }
            let is_partial = run.diagnostics.is_partial();
            if is_partial {
                if !run.unread.is_empty() {
                    warnings.push(format!(
                        "linked model {label}: {} stream(s) not read whole:",
                        run.unread.len()
                    ));
                    warnings.extend(
                        crate::cli::unread_stream_report(&run.unread)
                            .into_iter()
                            .map(|line| format!("linked model {label}: {line}")),
                    );
                }
                partial.push(path.clone());
            }
            options
                .mode
                .validate(&run.diagnostics)
                .map_err(|error| invalid(format!("linked model {label}: {error}")))?;
            let step = step_text(&run.model, options, step_options)?;
            let index = unique.len();
            unique.push(CachedStep {
                path: path.clone(),
                step,
            });
            by_path.insert(path.clone(), index);
            index
        };
        placements.push(PlacedInstance {
            instance_global_id: instance,
            instance_id: model.instance_id,
            origin_feet: model.placement.origin,
            basis: model.placement.basis,
            step_index: index,
        });
    }

    let links: Vec<StepLink<'_>> = placements
        .iter()
        .map(|placed| StepLink {
            instance_global_id: &placed.instance_global_id,
            basis: placed.basis,
            origin_feet: placed.origin_feet,
            step: &unique[placed.step_index].step,
        })
        .collect();
    let merged = merge_step(&host_step, &links)?;
    let links = placements
        .iter()
        .zip(merged.renamed_global_ids)
        .map(|(placed, renamed_global_ids)| LinkedFile {
            instance_id: placed.instance_id,
            instance_global_id: placed.instance_global_id.clone(),
            path: unique[placed.step_index].path.clone(),
            renamed_global_ids,
        })
        .collect();
    Ok(LinkedExport {
        step: merged.step,
        links,
        warnings,
        partial,
    })
}

struct CachedStep {
    path: PathBuf,
    step: String,
}

struct PlacedInstance {
    instance_global_id: String,
    instance_id: u64,
    origin_feet: [f64; 3],
    basis: [[f64; 3]; 3],
    step_index: usize,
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

/// The linked file's name is all the host path contributes: a saved Revit
/// path may be absolute on another machine or use Windows separators.
fn resolve_link(link_dir: &Path, saved_path: &str, name: &str) -> Result<PathBuf> {
    let basename = saved_path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(saved_path)
        .trim();
    if basename.is_empty() {
        return Err(invalid(format!(
            "linked model {name:?} has no file name in its saved path {saved_path:?}"
        )));
    }
    let exact = link_dir.join(basename);
    if exact.is_file() {
        return Ok(exact);
    }
    if let Ok(entries) = std::fs::read_dir(link_dir) {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(basename)
                && entry.path().is_file()
            {
                return Ok(entry.path());
            }
        }
    }
    Err(invalid(format!(
        "linked model {name:?} ({saved_path:?}) was not found as {basename:?} in {}; pass --link-dir with the folder holding the linked RVT files",
        link_dir.display()
    )))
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

/// IFC entity types whose first attribute is a GlobalId (`IfcRoot` and its
/// subtypes). A quoted first argument alone is not enough: a property name or
/// a material name can be 22 alphabet characters too. Keep the roots the
/// writer emits here; every `IfcRel*` and every `*TYPE` is a root as well.
fn is_root_kind(kind: &str) -> bool {
    if kind.starts_with("IFCREL") || kind.ends_with("TYPE") {
        return true;
    }
    matches!(
        kind,
        "IFCPROJECT"
            | "IFCPROPERTYSET"
            | "IFCELEMENTQUANTITY"
            | "IFCSITE"
            | "IFCBUILDING"
            | "IFCBUILDINGSTOREY"
            | "IFCSPACE"
            | "IFCZONE"
            | "IFCGROUP"
            | "IFCSYSTEM"
            | "IFCGRID"
            | "IFCAIRTERMINAL"
            | "IFCBEAM"
            | "IFCBUILDINGELEMENTPROXY"
            | "IFCCOLUMN"
            | "IFCCOVERING"
            | "IFCCURTAINWALL"
            | "IFCDISTRIBUTIONPORT"
            | "IFCDOOR"
            | "IFCELECTRICAPPLIANCE"
            | "IFCELEMENTASSEMBLY"
            | "IFCFIRESUPPRESSIONTERMINAL"
            | "IFCFLOWCONTROLLER"
            | "IFCFLOWSEGMENT"
            | "IFCFLOWTERMINAL"
            | "IFCFOOTING"
            | "IFCFURNISHINGELEMENT"
            | "IFCFURNITURE"
            | "IFCGEOGRAPHICELEMENT"
            | "IFCLIGHTFIXTURE"
            | "IFCMEMBER"
            | "IFCOPENINGELEMENT"
            | "IFCPLATE"
            | "IFCRAILING"
            | "IFCRAMP"
            | "IFCREINFORCINGBAR"
            | "IFCROOF"
            | "IFCSANITARYTERMINAL"
            | "IFCSHADINGDEVICE"
            | "IFCSLAB"
            | "IFCSOLARDEVICE"
            | "IFCSTAIR"
            | "IFCSTAIRFLIGHT"
            | "IFCTRANSPORTELEMENT"
            | "IFCVALVE"
            | "IFCWALL"
            | "IFCWASTETERMINAL"
            | "IFCWINDOW"
    )
}

fn global_id(body: &str) -> Result<Option<String>> {
    let (kind, args) = arguments(body)?;
    if !is_root_kind(&kind.to_ascii_uppercase()) {
        return Ok(None);
    }
    let Some(first) = args.first() else {
        return Ok(None);
    };
    let first = first.trim();
    let Some(quoted) = first
        .strip_prefix('\'')
        .and_then(|value| value.strip_suffix('\''))
    else {
        return Ok(None);
    };
    if quoted.contains("''") {
        return Ok(None);
    }
    Ok(expand_ifc_guid(quoted).map(|_| quoted.to_owned()))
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
