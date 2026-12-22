- **Pipe insulation (`PipeInsulation`) and duct insulation (`DuctInsulation`)
  records are recovered and written as `IfcCovering`s of predefined type
  `INSULATION`, tied to the pipe or duct they insulate by an
  `IfcRelCoversBldgElements`.** The host is the element the insulation's
  source record names, when it is a pipe or duct curve, fitting or
  accessory of the matching system; the covering also carries the host's
  Revit ElementId as `HostElementId` in its `RvtElementRecordGeometry` set.
  An insulation whose host is missing or of another category is not written
  (#2392).
