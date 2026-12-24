- **Linked Revit files in one IFC (RE-607) (#2290).** `rvt-ifc host.rvt -o out.ifc --link-dir DIR` puts the files that a
  project links into its IFC, too, as Revit's own export does with linked files "In same project". Each link is a site of
  its own with its building and storeys, where the project places it. Its elements, rooms and most
  types have the GlobalIds that Revit's export gives them there. Off unless asked for. By @WallanceLee.
