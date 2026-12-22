- **Saved parameters on Revit 2011 to 2014 files (RE-510).** `rvt-elements`
  and Python now read the native records of Revit 2011 to 2014, and give
  their elements their saved parameters, where they gave none. On Autodesk's
  2013 `rac_advanced` sample every one of the 59,683 values it shares with
  its 2015 save is equal. The default IFC export is unchanged. Revit 2008 to
  2010 files still have none: their partitions hold no record channels to
  read.
