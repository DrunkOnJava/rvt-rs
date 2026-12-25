- **An export says which kinds of element it doesn't read (#2547).** Terrain, flexible pipes, fascias, soffits, curtain
  systems, duct linings, MEP fabrication parts and a few others were missing without a word. `rvt-ifc` names and counts
  them now, and so do the diagnostics (`element_record_category_not_read`).
