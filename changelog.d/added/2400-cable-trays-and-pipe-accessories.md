- **Cable trays, their fittings, flexible ducts, pipe and duct accessories, plumbing
  equipment and communication devices are exported (RE-526, #2400).** Every export
  left them out. They are
  written as Revit writes them: a tray as an `IfcCableCarrierSegment`
  `CABLETRAYSEGMENT`, a flexible duct as an `IfcDuctSegment` `FLEXIBLESEGMENT`, a
  pipe accessory as an `IfcValve`, and the other three as an
  `IfcBuildingElementProxy`. Conduits get their type, their name and
  `CONDUITSEGMENT`. Conduits, trays and flexible ducts get their ports and
  connections too: on Revit's exports of five MEP samples every connection of a duct,
  a pipe or a conduit is now written, and none that Revit doesn't write. Reported by
  WallanceLee.
