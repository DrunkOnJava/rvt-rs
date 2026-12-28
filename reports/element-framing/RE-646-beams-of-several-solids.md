# RE-646: a joist's volume and surface, and a mitred beam's section

**Date:** 2026-12-27
**Issues:** #1016 (W7). Follows RE-423, RE-603 and RE-639
**Status:** Positive on Snowdon Towers Structural, the one model with a Revit export that has such beams
**Artefacts:** Snowdon Towers Structural saved by Revit 2025, with Revit 25.4's IFC4 export of it (not public; counts only here), the BIM4LCA office and the housing on terrain, and the pinned samples
**Tools:** `tools/re/qtos_vs_ifc.py`

## 1. What was measured before

RE-423 gives a beam its six quantities where its mesh is one prism. The 142 beams it was measured on are all prisms, so it had nothing to say of any other, and those got a `Length` alone. Snowdon has 917 beams in Revit's export, and 474 K-series joists and 8 LH-series ones are made of 21 to 45 solids each.

## 2. Beams that aren't a prism

Revit writes `NetVolume` and `NetSurfaceArea` on them, and no gross value. Both are those of the mesh rvt-rs draws: the volume of its solids added up (RE-603) and the area of all its faces (RE-639), touching ones included. They are now written where every face is flat and the solids close.

| Snowdon Towers Structural, 917 beams | before | after |
|---|---:|---:|
| `NetVolume` equal | 33 | 517 |
| `NetSurfaceArea` equal | 33 | 517 |
| different | 0 | 0 |

The 484 are the 482 joists and two concrete beams of two solids. Those two have a `CrossSectionArea` and gross values in Revit's export as well, which aren't written: the gross volume is that of one of the two solids, the larger on one beam and the smaller on the other.

## 3. Beams with a prism that isn't theirs

Two concrete beams had wrong values: `CrossSectionArea` differed, and three gross quantities were written that Revit leaves out. Both are level and mitred in plan at both ends. Such a mesh is a prism along the vertical only, so the outline in plan was taken for the section.

Revit's export doesn't extrude a beam that way. revit-ifc (CLEANROOM.md source 5, `IFC_v24.2.0`, cited and not copied) has it try the beam's line and across it (`FamilyInstanceExporter.cs` line 698, `BeamExporter.cs` lines 447 and 450). All 445 extruded beams of the three exports read here run level. Failing that it writes a mesh, with net values and no gross ones.

A prism along the vertical that is lower than the mesh is long in plan is therefore no longer a beam's section. The two beams keep their `NetVolume` and `NetSurfaceArea`, which were right.

| Snowdon Towers Structural, whole census | before | after |
|---|---:|---:|
| equal | 1,606 | 2,574 |
| different | 2 | 0 |
| written, not in Revit's export | 17 | 11 |

The office and the housing don't change.

## 4. Files with no Revit export

Beams gain the two quantities on `rac_advanced` (21, and 23 from 2024) and on `rst_basic` (27 open-web joists, from 2019), and nothing else is added there.

## 5. Open

- Revit gives the two mitred beams a `CrossSectionArea` that is half their surface, as it does a cut column (RE-291). The joists, also meshes, have none. What tells them apart isn't known, so none is written.
- 394 W shapes and 6 channels have rounded fillets, so their meshes aren't flat and they get a `Length` alone.
- A beam deeper than it is long is still read by its longest axis.
