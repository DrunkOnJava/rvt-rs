- **Exports take less time, most of all on files with reinforcing bars** (#1829). The records of a file are
  decoded on every core, the plan for reading a class is made once for the whole file, and a set of bars is
  read once where it was read twice. The Windows archives and the Linux and Windows wheels use mimalloc for
  their memory, as the Linux archives did already. On a Windows machine with 4 cores Autodesk's
  `rst_advanced` 2024 takes 1.5 s where 0.31.0 took 2.5 and 0.25.0 took 2.6, and the BIM4LCA office 11.1 s
  where they took 15.2 and 16.2. The office takes 1,061 MB where 0.31.0 took 905. The files that come out
  are the same.
