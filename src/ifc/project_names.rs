//! What an export calls the project, its site and its building (RE-658).
//!
//! Revit's exporter takes all three from the project's information: the project's number, name
//! and status, and the building's name. The site is `Default` where no ground names it (RE-643).

use super::IfcModel;
use super::entities::IfcEntity;
use crate::RevitFile;
use crate::built_in_names::Names;

/// Give `model` what the project's information says. Whether there is any: a family or template
/// without a `ProjectInformation` stream (or a synthetic fixture) has none.
pub(super) fn attach(rf: &mut RevitFile, model: &mut IfcModel) -> anyhow::Result<bool> {
    if !rf
        .stream_names()
        .iter()
        .any(|name| name == crate::streams::PROJECT_INFORMATION)
    {
        return Ok(false);
    }
    let Some(read) = crate::native_project_information::project_information(rf)? else {
        return Ok(false);
    };
    model.entities.push(IfcEntity::ProjectInformation {
        number: read.number,
        name: read.name,
        status: read.status,
        building: read.building,
        reference: Names::of(rf).name("Project Information").to_string(),
    });
    Ok(true)
}

/// What the project's information says, as [`IfcEntity::ProjectInformation`] holds it.
pub(super) struct Texts<'a> {
    pub number: &'a str,
    pub name: &'a str,
    pub status: &'a str,
    pub building: &'a str,
    pub reference: &'a str,
}

pub(super) fn texts(model: &IfcModel) -> Option<Texts<'_>> {
    model.entities.iter().find_map(|entity| match entity {
        IfcEntity::ProjectInformation {
            number,
            name,
            status,
            building,
            reference,
        } => Some(Texts {
            number,
            name,
            status,
            building,
            reference,
        }),
        _ => None,
    })
}
