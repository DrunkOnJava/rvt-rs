- **Saved parameters on Revit 2008 to 2010 files (RE-511).** `rvt-elements`
  and Python now read the native records of Revit 2008 to 2010, whose
  partitions are each one gzip member, and give their elements their saved
  parameters. No later save of these models was held to check the values
  against. The default IFC export is unchanged.
