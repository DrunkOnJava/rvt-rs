- **A material whose saved name has a colon gets the name Revit gives it (RE-547) (#2426).** Revit's API and its IFC
  export give such a name from after its first colon. Revit takes no colon in a name that's typed, so few materials have
  one: none in the 41 files looked at, and two mortars in the Revit 2019 project where WallanceLee found it.
