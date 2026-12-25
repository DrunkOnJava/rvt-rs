- **A device, or what's nested in a door or window, is written if it draws something (RE-79, RE-81) (#2547).** An
  electrical fixture, a switch or a panel that named another one and was named by it was taken for a symbol nested in it
  and left out. So was everything nested in a door or window of a file from before Revit 2024. Revit leaves out only what
  draws nothing, and so does rvt-rs now. In a building that @red1oon compared, 20 fixtures were missing. @puzzbobb found
  the rule behind it, too, and Revit's own field for what is really nested. A Revit 2023 project has its 8 window trims
  now, each with Revit's body.
