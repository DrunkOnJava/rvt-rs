- **Exports take about a tenth less time, with the same output.** The records a pass has looked at are let go of on
  every core, a pass reads only the groups of records that hold one it asks for, a partition's members are inflated on
  every core, and the check that a face has a solid behind it takes far fewer `atan2`s. With the releases' allocator on
  four Arm cores, `rac_advanced` 2027 takes 6.8 s where it took 7.6 s, Core Interior 5.2 s for 5.9 s, the
  BIM4LCA office 26.7 s for 29.9 s and Snowdon Towers Architectural 32.2 s for 36.7 s. The peak memory is
  higher, by about an eighth on the largest file tested (137 MB: 1.73 GB for 1.54 GB).
