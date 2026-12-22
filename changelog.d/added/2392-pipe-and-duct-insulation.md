- **Pipe and duct insulation is exported (#2392).** Each is an `IfcCovering`
  `INSULATION`, tied to the pipe, duct, fitting or accessory it covers by an
  `IfcRelCoversBldgElements`, as Revit's exporter relates them. The covering's
  `HostElementId` names the same element. Insulation of something that is not in the
  export is left out and counted. No public file holds any, so it is checked on a
  contributor's Revit 2019 MEP project alone. By WallanceLee.
