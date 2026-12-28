# RE-654: the section and surface of a rolled I beam

**Date:** 2026-12-27
**Issues:** #1016 (W7). Follows RE-103, RE-517 and RE-646
**Status:** Positive. Three areas are written on 377 beams of Snowdon Towers Structural, all equal to Revit's
**Artefacts:** Snowdon Towers Structural saved by Revit 2025 with Revit 25.4's IFC4 export (not public; counts only here), `rst_basic` 2025 with Revit 25.4's export (no base quantities in it), and the pinned samples
**Tools:** `tools/re/qtos_vs_ifc.py`

## 1. What was missing

A beam gets its quantities from a mesh of flat faces (RE-423, RE-646). A rolled I section has rounded fillets, so its mesh isn't one, and it had a `Length` alone. rvt-rs draws such a beam as its type's I section along its line (RE-103), between the ends its mesh has (RE-517). A tube beam already takes its quantities from the drawn section (#1698).

## 2. The rule

A beam gets three areas from the I section it's drawn as, where:

1. its saved mesh has the drawn section's width and height and is cut square at both ends, which are not where the line ends (`mesh_beam_ends::BeamMesh::Ends`);
2. the radius of its fillets is known;
3. the file was saved by Revit 2024 or later. Such a beam ends short of its line, and on older saves Revit 2020 and Revit 2024 disagree on `CrossSectionArea` and `OuterSurfaceArea` of some beams that are cut back (#1158).

`CrossSectionArea` is the section's area with its arcs as arcs, `OuterSurfaceArea` its outline times the length between the ends, and `GrossSurfaceArea` that with the two ends.

| Snowdon Towers Structural, 377 W shapes drawn so | equal | different |
|---|---:|---:|
| `CrossSectionArea` | 377 | 0 |
| `OuterSurfaceArea` | 377 | 0 |
| `GrossSurfaceArea` | 377 | 0 |

No other value of its census changes.

## 3. Why the ends matter

A beam cut otherwise can be a mesh in Revit's export, which has no gross values (RE-646). `rst_basic` has 35 universal beams. Revit writes 18 as an extrusion, 14 as a brep (braces at 45 degrees) and 3 as a clipped solid. The rule gives the areas to those 18 and to none of the other 17. That export has no quantities to compare, but the 18 areas are those of the profiles and depths Revit writes there, to 6e-6 on the surfaces and to the six decimals written on the section.

## 4. What isn't written

`GrossVolume` from the section is up to 8e-5 off Revit's, as Revit's section area is, and on 206 of the 377 beams that is more than the scorer allows. `NetVolume` and `NetSurfaceArea` are those of the solid with its copes, which the drawn section doesn't have: 99 and 34 beams differ. They are left out.

## 5. Files with no Revit export

`rst_basic` gains the three on 18 beams of the 2024 and 2027 saves. The other samples run gain none.

## 6. Open

- 17 W shapes of Snowdon and 6 channels that rvt-rs draws from their mesh.
- The 40 I columns. A column that a slab cuts has another `CrossSectionArea` in Revit's export (RE-291), and nothing read here tells one apart from its section alone.
