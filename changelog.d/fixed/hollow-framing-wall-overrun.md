- **Framing that is not its rectangle, and walls that reach past their
  mesh, are drawn from their saved meshes.** A beam drawn along its line as
  a plain `SectionWidth` by `SectionDepth` rectangle whose saved mesh fills
  less than 90 per cent of that rectangle, section for section (a ring, a
  horseshoe, an arch, a thin-walled or open-web section), is drawn from its
  mesh, as a beam of #2158 is; a beam drawn as its type's I or tube section
  keeps it. A beam along its line whose saved graphics hold no surface (a
  family of void forms only, which Revit does not draw) says
  `SavedMeshRefusal` `no_saved_mesh`, as such a family drawn as its record
  box already does. A wall drawn as a plain rectangle that reaches past its
  whole saved mesh along its line, across it or up by more than 0.5 ft and
  5 per cent, or whose mesh fills less than half of it (less than 90 per
  cent where rvt-rs cuts no opening in it), is drawn from its mesh. On
  Autodesk's sample projects of 2024 to 2027 this moves 221 of the 345 beams
  of each `rst_basic` save (light-gauge joists, open-web joists, hollow
  sections, universal beams and a timber type), 2 beams of each
  `rac_advanced` save and 3 walls of each `rac_basic` save; none of them is
  measured against Revit's own export.
