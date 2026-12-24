- **A family's extrusions whose sketch holds an ellipse are rebuilt
  (#156, RE-611).** The sketch reader takes a `GEllipse` as it takes an
  arc, with a semi-axis on each axis, where it refused the form by name. On
  the 29 local Autodesk samples, 90 extrusions are built, 10 on each
  `rac_basic` save of Revit 2019 to 2027. All 81 with a complete saved mesh
  match it, each mesh vertex on the rebuilt surface, and nothing else the
  probe tallies moves. `rvt-ifc --family-extrusions` writes an ellipse as
  chords no deeper than 1.6e-5 ft and draws one more instance, a fridge, on
  each `rac_basic` save of 2024 to 2027. No Revit export scores it. The
  default export is unchanged. Revolutions with an ellipse stay refused.
