- **Precast stairs are typed and named as Revit names them.** A stair type
  whose construction value is 2 is now read as Precast Stair, and a stair
  type whose parameter entries include a project or shared parameter's id no
  longer stops its name from being read. On the BIM4LCA housing, the
  half-turn stairs that Revit's export types by `IfcStairType`
  `HALF_TURN_STAIR` (Tag 462868) and names `Precast Stair:Stair:<ElementId>`
  had no type object in rvt-rs's export (#2297, RE-65 §8).
