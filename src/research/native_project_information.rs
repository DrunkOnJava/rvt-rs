//! What a project's information says of it, by which Revit's export names the project and its
//! building (RE-646).
//!
//! It's an element of its own, a project's one `ProjectInfo`, and its texts are in its parameters.
//! The `ProjectInformation` stream has them as well, but under names in the language of the Revit
//! that saved the file.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::identifier_i64;
use crate::native_parameters::ObjectGraph;
use anyhow::bail;

/// The texts that an export of a project names it by. One that isn't filled in is empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ProjectInformation {
    /// The project's number (`PROJECT_NUMBER`).
    pub number: String,
    /// Its name (`PROJECT_NAME`).
    pub name: String,
    /// Its status (`PROJECT_STATUS`).
    pub status: String,
    /// The building's name (`PROJECT_BUILDING_NAME`).
    pub building: String,
}

pub(crate) const CLASS: &str = "ProjectInfo";
/// The fields of the record that are read.
pub(crate) const FIELDS: &[&str] = &["m_id", "m_paramSet"];

/// The texts in `graph`, the record's own. `None` where it has none of the four: what they are
/// called in it isn't known then, and an empty name would be a guess.
pub(crate) fn texts(graph: &ObjectGraph) -> Option<ProjectInformation> {
    let mut read = ProjectInformation::default();
    let mut found = false;

    let entries = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "ParamValueSetAString")
        .filter_map(|object| object.fields.get("m_paramSet")?.as_array())
        .flatten();
    for entry in entries {
        let field = match entry.get("m_paramId").and_then(identifier_i64) {
            Some(-1_006_316) => &mut read.number,
            Some(-1_006_317) => &mut read.name,
            Some(-1_006_320) => &mut read.status,
            Some(-1_019_006) => &mut read.building,
            _ => continue,
        };
        if let Some(text) = entry.get("m_value").and_then(Fv::as_str) {
            *field = text.to_string();
            found = true;
        }
    }
    found.then_some(read)
}

/// The project's information, or `None` for a file without it, as a family is. An error where the
/// record can't be read, and where there are several, which no known file has.
pub fn project_information(rf: &mut RevitFile) -> anyhow::Result<Option<ProjectInformation>> {
    // The pass that reads the parameters' definitions comes by the record.
    if let Some(read) = rf.held_project_information() {
        return Ok(Some(read.clone()));
    }
    let options = Options {
        selected_classes: [CLASS.to_string()].into(),
        graph_fields: Some(|_| Some(FIELDS)),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut found = Vec::new();
    extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() == Some(CLASS) {
            found.push(record.graph.as_ref().and_then(texts));
        }
        Ok(())
    })?;
    match (found.pop(), found.len()) {
        (None, _) => Ok(None),
        (Some(Some(read)), 0) => Ok(Some(read)),
        (Some(None), 0) => bail!("the record of the project's information can't be read"),
        (_, others) => bail!("{} records of the project's information", others + 1),
    }
}
