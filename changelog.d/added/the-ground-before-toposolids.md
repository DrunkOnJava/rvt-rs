- **The ground of older projects is exported (RE-643, #1158).** Until Revit 2024 brought toposolids, a project's ground
  was a topography surface, and rvt-rs left it out. It's written as Revit does: as the body of the `IfcSite`, which takes
  its name, with sub-regions and the ground under building pads. In files of Revit 2026 and 2027 only the first surface is
  the site's and each other one is an `IfcGeographicElement`. The GLB and the viewer draw it, too. The diagnostics count
  the site's surfaces apart (`exported.site_surfaces`).
