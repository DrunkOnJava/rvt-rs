- **A family's `GFlipControl` grip no longer refuses its whole saved mesh.**
  Saved-graphics traversal reported the single-arrow flip grip of a door or
  window family as an unsupported reachable graphics class, which left the
  element as its bounding box. `GFlipControl` is now skipped like
  `GBiFlipControl`: a file's own schema gives it no pointer to a surface.
  On the reporter's Revit 2025 project (not shared), 76 of 80 doors are
  now within 5 cm of Revit's own export, from 7. No public model measured
  here has one. Reported and measured by red1oon (#2373), contributed by
  WallanceLee (#2378).
