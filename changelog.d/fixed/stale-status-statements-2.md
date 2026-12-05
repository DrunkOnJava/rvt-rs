- **Four more statements `main` had moved past are corrected.** The rooms page
  said both phase rules start at Revit 2016; they reach 2015 since RE-372, and the
  2015 `rac_basic` sample keeps its 14 rooms through the fallback, as its later
  saves do. The export diagnostics described `joined_wall_face_inside_the_wall` as
  it was before #2029 cut such an end back (#1474), and gave as an example a
  saved-mesh diagnostic #1706 removed. The site-location row of the support matrix
  said the site is not written to the IFC, which `rvt-ifc --site` does since #2235
  (#2218).
