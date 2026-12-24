- **A family's sweeps are rebuilt from their own records (RE-612) (#156).** A `SweepElem`'s profile, a sketch or a
  profile family's type placed on its profile plane, is carried along its path, a sketch or a `Path3d` of lines and
  arcs in one plane, mitred where two curves meet at an angle. On 26 saves of Autodesk's sample projects and the two
  2014 Stertil families, all 393 sweeps with a complete saved mesh match it, 202 of them with a profile family; a
  corner at an arc is held to partial meshes only. Sweeps with a profile that does not close, a flipped profile, a
  segmented path or a path out of plane are refused by name, and no export draws a sweep yet.
