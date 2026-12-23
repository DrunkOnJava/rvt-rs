- **A door's or window's opening is the solid its family cuts (RE-558) (#1194) (#408).** Most families cut a straight
  outline out of their wall. Others cut a solid, for a sill that steps up behind the frame or a splayed reveal, and
  rvt-rs cut that solid's box, up to 38% too much. Now the opening is the solid itself, as in Revit's own exports:
  all 1,379 openings of this kind on nine files of three projects are Revit's, corner for corner. The GLB still cuts
  the box. In Rust the solids are in the new `IfcModel::opening_solids`.
