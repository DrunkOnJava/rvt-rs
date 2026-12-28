- **Legacy sketched stairs now repeat storey by storey with their flights, railings, landings and stringers (#2559).**
  On the 2019 `rac_advanced` sample, five stairs become ten `IFCSTAIR` bodies with the same names
  on both storeys, twenty flights, the stair railings, ten box landings and thirty-two stringers
  drawn from the saved stair drawing. Raw drawing vertices are converted to the same rvt-rs local
  frame as the stair body before both storey copies are placed. Landings and stringers carry their
  own `BodySource`; their shape and material gaps from Revit's export are recorded in
  `reports/element-framing/RE-649-legacy-sketched-stair-children.md`.
