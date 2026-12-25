- **What's nested in a device, a door or a window is written if it draws something (RE-79, RE-81) (#2547).** An electrical
  fixture nested in another was left out, and so was everything nested in a door or window of a file from before Revit
  2024. Revit leaves out only what draws nothing, and so does rvt-rs now. In a building that @red1oon compared, 20 fixtures
  were missing. A Revit 2023 project has its 8 window trims, each with Revit's body.
