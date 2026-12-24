- **Why some doors and windows have no `Reference` in Revit 2021's exports (RE-602) (#2053).** That exporter gives them
  the property set of an opening instead of their own, on 36 doors and windows of three projects. No other version here
  does. rvt-rs writes the door's own, and the census counts these apart now. @WallanceLee's exports led to it.
