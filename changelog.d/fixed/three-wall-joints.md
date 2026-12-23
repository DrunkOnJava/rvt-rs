- **Where three walls or more meet, their layers end as in Revit's bodies (RE-565) (#1194) (#408).** A wall's record
  lists the walls of a joint in the order Revit joined them. Of those at one height the first two end layer by layer and
  every later one stops at them. rvt-rs drew such ends flat, so most of what was wrong on a timber building was here: on
  the BIM4LCA housing in timber 309 of 367 walls have Revit's body as built, where 274 had, and 309 of 355 at permit,
  where 258 had. A column or a floor that takes a wall's whole end now takes the layers past it as well. No wall that
  had Revit's body loses it.
