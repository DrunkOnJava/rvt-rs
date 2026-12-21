- **Scaffold IFC exports are about 24% faster natively with byte-identical
  output.** Profile-guided optimizations across the hot paths remove
  per-object field-list comparisons and hash lookups in native graph
  decoding (`PlanCache` direct-indexed by interned projection id and class
  tag, with precomputed per-field dispatch), stream `TriangulatedFaceSet`
  vertices and triangle indices straight into the STEP writer with fast
  safe decimal formatting, binary-search larger `Obj` lookups, memoize
  `Global/ElemTable` records and `scan_type_records` on `RevitFile` (with
  batched multi-category and suffix-grouped parameter scans), and eliminate
  per-byte heap allocations on false positives in `partition_type_materials`.
  The seven Snowdon Towers samples export in 73.0 s instead of 95.6 s
  (-23.6%) natively on aarch64 with unchanged output hashes on every file
  and virtually unchanged peak memory (768.8 MB against 762.4 MB).
