- **Cable trays, their fittings, flexible ducts, pipe accessories and plumbing
  equipment are exported (RE-526, #2400).** Every export left them out. They are
  written as Revit writes them: a tray as an `IfcCableCarrierSegment`
  `CABLETRAYSEGMENT`, a flexible duct as an `IfcDuctSegment` `FLEXIBLESEGMENT`, a
  pipe accessory as an `IfcValve`, and plumbing equipment as an
  `IfcBuildingElementProxy`. Conduits get their type, their name and
  `CONDUITSEGMENT`. The ports of conduits and trays are typed as a cable carrier's,
  and where one meets equipment the port and the join that Revit doesn't write are
  gone. Reported by WallanceLee.
