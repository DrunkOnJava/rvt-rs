- **An export reads and strips each partition's stored stream once, not once
  per native record walk.** The walks read the segment framing between the
  stream's gzip members, so each read the stored stream again and stripped
  its checksum pages, where the handle already held the members inflated.
  The first walk of a partition now keeps the stripped stream with the
  handle's inflated copy, counted in the same memory budget and let go with
  it. The seven Snowdon Towers samples export in 50.6 s, not 55.5 s,
  natively, and in 133.6 s, not 138.8 s, as WebAssembly, with the same
  peak memory. Exports are unchanged.
