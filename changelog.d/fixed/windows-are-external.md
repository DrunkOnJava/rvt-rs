- **A window is external where its wall or roof is, as in today's Revit (RE-576) (#35).** A window's type doesn't say
  whether it's an outside one, so rvt-rs left `IsExternal` out. Revit asks the window's host. All 109 windows of three of
  Autodesk's samples have the value of Revit 2026's exporter now.
