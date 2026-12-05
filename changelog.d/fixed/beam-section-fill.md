- **Framing whose section is not its rectangle is drawn from its saved
  mesh.** A beam drawn along its line as a plain `SectionWidth` by
  `SectionDepth` rectangle whose saved mesh fills less than 90 per cent of
  that rectangle, section for section (a ring, a horseshoe, an arch, a
  light-gauge or open-web joist, a hollow section), is drawn from its mesh,
  as a beam of #2158 is; a beam drawn as its type's I or tube section keeps
  it. A beam not drawn as a level extrusion (a sloped one) is taken only
  when every face of its mesh is flat, since the curve a plumb cut leaves on
  a curved face is drawn by the release that saved the file. A beam along
  its line whose saved graphics hold no surface (a family of void forms
  only, which Revit does not draw) says `SavedMeshRefusal` `no_saved_mesh`,
  as such a family drawn as its record box already does. On Autodesk's
  `rst_basic` sample this moves 207 of the 345 beams drawn along their
  line in each of the 2024 to 2027 saves, alike in every save. Held to Revit
  2024's own export of the 2024 save (a cloud export, kept locally; the cloud
  engine has not been checked against desktop Revit for beams), all 207
  are within 1 per cent of Revit's volume and within 0.01 ft of its length
  and section, where their rectangles were within 1 per cent of its volume
  on none. It also moves 6 `PA-2.50x200` beams in each BIM4LCA concrete
  housing file, all within the saved-mesh scorer's bar of Revit's export, and 536
  beams of Snowdon Towers' structural sample, which no Revit export holds:
  501 open-web joists, angles and channels, and 35 rectangular concrete
  beams whose meshes are 0.9 to 6.2 ft shorter than their lines, for a
  reason not read yet. Contributed by oguzhanakk.
