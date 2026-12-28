- **The project, its site and its building have the names of Revit's export** (RE-658). `IfcProject` was named after
  the file and the other two were `Default Site` and `Default Building`. Now `IfcProject` has the project's number as its
  `Name`, the project's name as its `LongName` and its status as its `Phase`, `IfcBuilding` has the building's name, and
  `IfcSite` is `Default` or named after the ground. A text that isn't filled in is empty, as Revit writes it. A script
  that takes the file's name from `IfcProject.Name` finds it in the header's `FILE_NAME`. The building has
  its `Reference` too, `Project Information` in the language of the file, and so has a site that no ground names. The
  header's originating system is the release that saved the file, `Revit 2024, read by rvt-rs`, which the project's
  `Description` used to say.
