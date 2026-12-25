- **What Revit calls its built-in families is written in the language of the file** (#2339, RE-622): a
  wall in a project saved in Spanish is `Muro básico:…`, in German `Basiswand:…`, where rvt-rs wrote
  `Basic Wall:…`. So are the words for a stair, a bar's shape, a model group, an assembly, a sub-division
  of a toposolid and a Level. A file doesn't hold these names. They're Revit's own, read from it in each of
  its languages. rvt-rs had three of them in Brazilian Portuguese and 17 in Simplified Chinese, which people
  had reported from their projects, and Revit gives the same.
- **Foundation slabs, gutters and storeys have the names and types of Revit's exports, in any language**
  (RE-622): a slab of the Structural Foundations category is `Foundation Slab:…` and no longer `Floor:…`, a
  gutter `Gutter:<type>:<id>`, and a storey has its Level's type as `ObjectType` (`Level:8mm Head`) on files
  from before Revit 2026, as Revit writes it.
