- **`source_coverage` and `total_entities` of the diagnostics are those of the file as it's written (#2547).** Both were
  worked out before the last steps of an export and left like that. So an element that a later step leaves out, such as
  a device that draws nothing, still counted as exported. `geometry_element_fraction` didn't know of a body that a later
  step added or withheld.
