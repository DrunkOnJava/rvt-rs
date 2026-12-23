- **A wall's layers have a base and a top of their own where Revit gives them one (RE-564) (#1194) (#408).** A wall type
  can unlock layers at its base or its top, and each wall then says how far they go: a cladding that runs down over
  the floor's edge, or one that starts at the ground while the core goes on to the footing. rvt-rs drew every layer
  over the wall's full height. On Autodesk's `rac_advanced` 96 of 146 walls have Revit's body, where 84 had, and on
  BIM4LCA's housing and office 25 more different walls do. No wall that had it loses it.
