- **The underside of a monolithic stair landing is Revit's (RE-214, #2258).**
  Where two straight flights meet a landing, Revit runs their sloped undersides
  on into it, and rvt-rs drew it flat, 0.4% to 4.7% too large. The landing now
  takes the flights' own soffit planes. All 51 such landings of the four BIM4LCA
  office files are Revit's body, to 0.000004 ft in the written IFC. A landing met by
  another number of flights, or whose joined shell doesn't close, keeps its flat
  underside. Contributed by shifatrHtH.
