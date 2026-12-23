- **Linked-model references in a host project (experimental).** With
  `unstable-research`, `research::native_linked_models::linked_models` reads
  each placed link's type and instance ElementIds, name, saved path, stored
  rotation and origin from a fully read host file. It opens no linked file,
  reconstructs no geometry and writes no IFC. The Revit 2016-2027 `rst_basic`
  samples, four RE1 models (8 links) and four BIM4LCA housing models (14
  links, 7 rotated linked IFCs) cover the reader. On the Revit 2019 host of
  #2290 the stored transforms match the add-in's `GetTransform()` values.
