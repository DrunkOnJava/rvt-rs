- **`rvt-ifc --nested-parts` keeps a family with the parts nested in it (#2368) (#2358).** Each family instance becomes
  the whole of the shared families placed in it, in an `IfcRelAggregates`, so a viewer can select a chandelier with
  its lamps or a steel node with its plates and bolts. The link is the file's own: the outer instance lists the nested
  ones, and each of these names it (read by @Blogbotana in #2358). An outer instance that draws nothing itself is then
  written without a body. Off by default, since Revit's own export writes them unrelated. In Rust it's
  `ExportOptions::with_nested_parts`.
