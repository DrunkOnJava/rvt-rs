- **A family's extrusions whose sketch holds an ellipse are rebuilt
  (#156, RE-611).** The sketch reader takes a `GEllipse` as it takes an
  arc, with a semi-axis on each axis, where it refused the form by name. All
  137 such extrusions of Autodesk's samples are built, and all 123 with a
  complete saved mesh match it. `rvt-ifc --family-extrusions` writes an
  ellipse as chords no deeper than 1.6e-5 ft and draws one more instance, a
  fridge, on each `rac_basic` save of 2024 to 2027. On the 2024 save it's
  Revit's own body. The default export is unchanged. Revolutions with an
  ellipse stay refused.
