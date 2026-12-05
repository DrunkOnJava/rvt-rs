- **A cylinder face with more than two trim loops is meshed.** A cylinder
  face trimmed by an outer boundary and several holes (a pipe or a round
  housing with several openings), or by three or more pieces, was refused
  as `multiple cylinder trim loops unsupported` and left its element a
  record box. Its loops now share the face's point budget and are meshed
  strip by strip across U by the even-odd rule `band_mesh` already applies
  to two loops; a full turn with several loops, or a face with more than
  64 loops, stays refused. Loops that cross are found first: cutouts that
  overlap inside one boundary are cut as their union (even-odd would fill
  the part they share), and any other crossing is refused. That check
  compares every pair of loops in each strip and counts every pair
  against the strips' work budget. RE-407 found that a different mesher of
  such faces drew 30 furniture of one model at 1.11 times Revit's volume
  (a record box: 16 times); this keeps the two-loop path's strips and adds
  no new tessellation. Contributed by oguzhanakk.
