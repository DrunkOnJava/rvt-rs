//! A project's site: where Revit places it on the earth, and where its internal coordinates sit in its shared ones
//! (RE-505, #2218).
//!
//! Read from the project's active site record. Every value here equals the `IfcSite` of Revit's own IFC export on
//! the 23 models RE-505 measured (Revit 2023 to 2026): `RefLatitude` and `RefLongitude`, and the `IfcSite`
//! placement's location and x axis. Families and releases the native record reader does not read have none.

use serde::Serialize;

use crate::RevitFile;

/// The active site of a project.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct SiteLocation {
    /// The active site's name, as Revit's export names it (`ProjectSite` in its header), where the file holds one.
    pub name: Option<String>,
    /// Latitude, degrees, north positive.
    pub latitude_degrees: f64,
    /// Longitude, degrees, east positive.
    pub longitude_degrees: f64,
    /// The internal origin's position in shared coordinates, feet: east-west, north-south and elevation. Revit's
    /// export writes it as its `IfcSite` placement's location.
    pub internal_origin_in_shared_feet: [f64; 3],
    /// The angle of the internal x axis in shared coordinates, degrees, counter-clockwise from the shared x axis.
    /// Revit's export writes it as its `IfcSite` placement's x axis.
    pub internal_x_axis_turn_degrees: f64,
}

impl RevitFile {
    /// The project's active site, or `None` when the file holds none this reader can read: a family, a release
    /// before Revit 2023, or records that are missing or not of the measured form (fail closed).
    pub fn site_location(&mut self) -> Option<SiteLocation> {
        let site = crate::research::geo_location::read(self).ok().flatten()?;
        Some(SiteLocation {
            name: site.name.clone(),
            latitude_degrees: site.latitude.to_degrees(),
            longitude_degrees: site.longitude.to_degrees(),
            internal_origin_in_shared_feet: site.internal_origin_in_shared(),
            internal_x_axis_turn_degrees: site.internal_x_axis_turn().to_degrees(),
        })
    }
}
