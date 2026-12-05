- **RE-506: a beam a column cuts holds a location line the reader skips
  (#2044).** On Revit 2023 and earlier the exporter cuts a beam at the columns
  its record names (RE-122) and then reads no line for it. Each of the held-out
  `modelo_bim`'s 8 beams holds one. On that file Revit's `Span` is the line's
  length and its `Length` the cut run's, 8 of 8 (counts only; all 8 are level).
  Revit 2024's cloud exports of Autodesk's two structural samples (local only)
  give the line as `Span` on 368 of the 369 correctly read cut lines across the
  three files, but the line, not the cut run, as `Length`, and show the cut
  bodies missing Revit's. The reader is unchanged. RE-428's statements that the
  8 hold no line, and that no BIM4LCA beam is cut by a column, are corrected.
