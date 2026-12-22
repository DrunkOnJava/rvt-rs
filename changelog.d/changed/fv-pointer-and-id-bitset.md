- **Native graph pointer values use a single allocation and hot partition
  scanners use a dense ElementId bitset.** `Fv::Pointer(Box<[Fv; 3]>)`
  removes the `Box<Obj>` wrapper and `Arc<Names>` refcount traffic on
  every pointer field while keeping `size_of::<Fv>()` at 24 bytes. Hot
  `[1, 0, 0, 0]` and name-entry partition scanners now check a dense
  `IdBitSet` (and check the 2-byte material tag before ElementId lookup,
  use a 12-byte exact needle for single-id `find_id_objects` queries, and
  reject control characters before UTF-16 `String` allocation). Measured
  across the seven Snowdon Towers 2025 samples on aarch64, Scaffold export
  is 2.5% faster on top of the hot-path export PR (70.9 s against 72.7 s)
  with slightly lower peak RSS on five of seven files and byte-identical
  STEP output on all seven.
