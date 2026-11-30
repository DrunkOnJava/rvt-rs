# research-tools/2222: the office per-body count for #2222

`snowdon_count.py <repo> <base.ifc> <head.ifc> <revit.ifc>` with `REVERSE=1`: over the bodies whose face sets differ between two rvt-rs exports, Revit's vertices more than 0.001 ft from rvt-rs's surface, and rvt-rs's vertices more than 0.001 ft from Revit's, on each side (the count RE-495's row 6 makes, with `tools/re/mesh_bodies_vs_ifc.py`'s meshing and distances; the same script as `research-tools/2104/` on `refs/archive/2026-11-30/re-504-tools`, with the reverse direction added).

`out/office-count.out`: the BIM4LCA office as built, base = `97c0cd95` (a commit of #2222, before its policy commit `690c4cc0`), head = `4f8cdf6f`, `97c0cd95` with the strip plan alone turned on in every build (`refs/archive/2026-11-30/measure-2222-strip-plan-on`), both from the exports Measure 46490128276 kept, against Revit's own export from VTT's archive (`tools/ci/fetch-bim4lca.py --pin`): 25 railings move, none changes its count either way.
