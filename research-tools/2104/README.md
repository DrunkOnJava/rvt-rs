# research-tools/2104: RE-504's per-body counts

Revit's vertices more than a bar (0.001 ft unless `BAR` says otherwise) from rvt-rs's surface, over the bodies whose face sets differ between two rvt-rs exports: the count RE-495's row 6 makes (`research-tools/2111/row6c.py` on `refs/archive/2026-11-20/measure-2111-reads`), here with `tools/re/mesh_bodies_vs_ifc.py`'s own meshing (each file's site frame undone) and distances.

- `snowdon_count.py <repo> <base.ifc> <head.ifc> <revit.ifc>`: the count, body by body. `BAR=0.0012` or `BAR=0.0015` for another bar.
- `gated_counts.sh <run id>`: the count on the four BIM4LCA housing building files and Snowdon Towers Architectural from a Measure run's kept exports. Set `SCRATCH` and `RVT_RS`; Revit's housing exports come from VTT's archive by `tools/ci/fetch-bim4lca.py --pin`.
- `advanced_moved.py <repo> <base samples dir> <head samples dir>`: which advanced-sample bodies' face sets differ, by Tag.

Kept outputs (`out/`): Snowdon with the ungated rule (`snowdon_count.out`, Measure 46419333619's kept exports), the gated version's summary (`gated-counts.log`, Measure 46441153632), and the housing as-built files at 0.0012 and 0.0015 ft (`bar-*.out`, ungated). The per-body outputs of the housing counts at 0.001 ft (ungated and gated) were deleted with their downloads; their figures are in RE-504 §4 and the Measure runs keep the exports they were read from.
