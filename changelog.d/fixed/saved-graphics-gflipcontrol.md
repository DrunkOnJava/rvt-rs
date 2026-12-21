- **A family's `GFlipControl` grip no longer refuses its whole saved mesh.**
  Saved-graphics traversal reported the single-arrow flip grip of a door or
  window family as an unsupported reachable graphics class, which left the
  element as its bounding box. `GFlipControl` is now skipped like
  `GBiFlipControl` (#2373).
