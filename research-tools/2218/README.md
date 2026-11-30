# research-tools/2218: where a Revit file keeps its site location (#2218 step 1, first part)

Byte observations only. Each script reads a `.rvt` through `olefile` and inflates Revit's truncated gzip members itself (10-byte header, raw DEFLATE), so no build is needed: `uv run --no-project --with olefile --with numpy python3 -I <script> ...`.

- `site_from_ifc.py IFC`: the `IfcSite` `RefLatitude` and `RefLongitude` of Revit's export, in decimal degrees.
- `find_latlon.py RVT LAT LON`: every little-endian f64, at all eight byte alignments of every stream and inflated member, within 2e-5 rad (or the same in degrees) of the two values.
- `row_at.py RVT STREAM MEMBER POS`: the 16 bytes before the latitude as hex, the latitude, the longitude and the next six 8-byte slots as f64.
- `dump_at.py RVT STREAM MEMBER POS BEFORE AFTER`: a hex dump around a position.

Result, 2026-11-30: on RE1 Architecture, Electrical, Mechanical and Plumbing, 2024 Core Interior and Snowdon Towers Architectural, the latitude and longitude of Revit's export occur once per file as two adjacent f64 radians in one `Partitions` member, equal to the export's values to the millionth of a second (the export cuts, not rounds). Five of the six rows are 16 `0xFF` bytes, the pair, six slots (unread) and a GUID; RE1 Plumbing's member holds the pair with other bytes around it. Values a few arc-seconds away also occur (4, 33 and 28 in RE1 Architecture, Core Interior and Snowdon) and are unread.
