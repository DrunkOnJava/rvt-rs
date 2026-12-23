- **A saved planar face that's split into regions is drawn region by region (RE-329) (#2426).** Revit splits a face
  where part of it has another material. rvt-rs drew such a face whole, and couldn't read it where a region has a hole
  that another one fills. Each region is a part of its own now, so a glTF export that draws parts in their own material
  has the region's as well. On Autodesk's Snowdon Towers a window that was a box has Revit's body, and on @WallanceLee's
  Revit 2019 project a parking space has all four colours of Revit's mesh, where it had three. What's measured on a mesh
  is measured on the whole face, and two walls of Autodesk's `rac_basic` have a `NetVolume` for the first time. Regions
  that don't tile their face are still refused.
