- **RE-505 §8: Revit's map conversion off the origin, and the failed export run again (#2218).** On Autodesk's
  basic sample, whose location is turned 37° and offset, Revit 2024's `Internal` placement writes the map shift and
  turn RE-505 reads from the file, as predicted before the run. The office file's 3879 setup failed again when run
  unchanged, and exported with base quantities off. That export writes the published export's CRS and map numbers,
  the same numbers as the 3857 setup on the same engine. Why the exports fail is not read.
