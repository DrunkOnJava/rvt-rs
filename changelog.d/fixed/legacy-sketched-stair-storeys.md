- **A legacy sketched stair that repeats is now written once on every storey it stands on (#2559).**
  Its saved drawing holds one cell per storey, and rvt-rs wrote all of them as one IFCSTAIR body. Now
  each storey is its own stair, with only its cell's body at that storey's placement, named and
  identified as a multistory copy with the `MultistoryCopyOf` property. On the 2019 `rac_advanced`
  sample, five stairs become ten and their 9560 triangles stay the same in total. Flights, landings
  and stringers of these stairs are still to come.
