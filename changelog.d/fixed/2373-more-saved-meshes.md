- **More elements are drawn with the shape Revit saved for them (#2373).** Two
  things kept an element as its bounding box though its shape was there: more than
  1,000,000 values in one saved graph, which a large family passes, and a nested
  part marked as scaled that is only turned. Up to 8,000,000 values are now read
  (still 1,000,000 in the browser viewer, where memory is short), and such a part is
  drawn. Export time and peak memory are as before on the BIM4LCA buildings. Found
  and written by red1oon.
