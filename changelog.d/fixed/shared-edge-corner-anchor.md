- **A curved face whose edge ends at a plane's corner a few hundredths of a
  millimetre off the plane's own saved point no longer leaves its element a
  record box.** `refined_plane_edge` anchored an end sample to the plane's
  saved sample only where the sample left the plane; one that lies on the
  plane but off the saved corner (by up to `PLANE_ANCHOR_LIMIT`) is now
  anchored the same way where the gap runs along the curve the two faces
  meet on (the plane's corner lies on the curved surface to within a tenth
  of the gap), so the ring keeps the plane's point that its other edges
  meet. A gap within the plane and across that curve is still refused.
  Families of cylinders cut by planes (round piles and columns with flat
  ends) were refused as `shared edge surface samples disagree` where the
  two corners parted by 1e-6 to 1e-4 ft. Contributed by oguzhanakk.
