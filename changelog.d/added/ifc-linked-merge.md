- **Linked Revit files in one IFC (RE-607) (#2290).** `rvt-ifc host.rvt -o out.ifc --link-dir DIR` puts the files that a
  project links into its IFC, too, as Revit's own export does with linked files "In same project". Each link is a site of
  its own with its building and storeys, where the project places it. Its elements, rooms and most
  types have the GlobalIds that Revit's export gives them there. A link that's attached to a linked file is there, too.
  Links that are unloaded or mirrored are left out, as Revit's export dialog does (#2530). Off unless asked for. By
  @WallanceLee.
