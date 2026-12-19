- **Workshared local models (`Global/DocumentIncrementTable`)**:
  `native_index::storage_increments` now accepts a single compacted,
  unredirected row in `m_localIncrements` when its `greatest_episode`
  and `total_episodes` match `m_increments`'s terminal row, instead of
  refusing every native reader (saved parameters, phases, native area
  regions) with `global/local increment routing tables differ`. All
  other global/local divergences remain refused.
