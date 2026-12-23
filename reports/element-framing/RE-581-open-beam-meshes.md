# RE-581: a beam's saved mesh that doesn't close can still be the whole beam

**Date:** 2026-12-23
**Issues:** #1839 (HWT-25's concrete frame CHL, a Revit 2027 save, counts only); follows RE-517 (a beam ends where its saved mesh does)
**Reference exports:** Revit's own exports of `rst_basic` 2024 and Snowdon Towers Structural 2024 (local only, as in RE-517), of `rac_advanced` 2026 and `rst_advanced` 2019 (local only) and of the BIM4LCA housing and office in concrete and in timber, as built (CC BY-SA 4.0). CHL's stay with HWT-25
**Scorer:** `tools/re/joined_meshes_vs_ifc.py` on `probes/examples/probe_joined_meshes.rs`
**Status:** Positive. On CHL all 16 beams it was made for have Revit's ends now, and no beam or wall there is worse. No file here has an open mesh that's whole, so that rule rests on that one project. The rule for sloping steel sections (§4) gives two rafters of an Autodesk sample Revit's body and twelve tubes of another one within 1 % of its volume, and isn't measured on CHL yet.

## 1. What was left of RE-517

RE-517 takes a beam's ends from its saved mesh where that mesh closes. On CHL 26 beams have one that doesn't, or closes only within 0.001 ft, and it has Revit's ends, faces and heights on all 26. The body along the line has them on 10.

A first rule for the other 16 asked for a flat face over the whole section at both ends of the mesh. It moved none of them. HWT-25 then measured their ends in Revit's own body:

| the 16 beams | |
|---|---:|
| cut on a curve, against a round column | 8 |
| cut by an upright plane at 0.4 to 17 degrees | 6 |
| a square face over the whole section, 495 mm short of where the beam ends | 2 |

So each has at least one end that isn't one flat face over the section, and the mesh is right anyway. The edge of a cut on a curve is saved with other points on the cut than on the beam's sides, which leaves slivers between them.

## 2. The rule

A mesh that isn't closed is the whole beam where it covers what the beam does:

- seen along the beam, the faces that look out of each end cover at least 99 % of the section, however they're turned,
- each of the four sides covers at least 99 % of the drawn beam's, over the length that no end is cut from,
- its width and height are the drawn beam's.

It's read as a closed one then: where both cuts are square the ends of the line's body move, and otherwise the beam is drawn from its mesh.

HWT-25 ran it on CHL ([#1839](https://github.com/DrunkOnJava/rvt-rs/issues/1839), probe and scorer at `e44f969b`). The mesh of each of the 16 covers 99.99 % or more of the section at both ends and all of each side.

| beams whose body has Revit's ends | before | with the rule |
|---|---:|---:|
| mesh open, or closed only within 0.001 ft | 10 of 26 | 26 of 26 |
| mesh closes | 867 of 869 | 869 of 869 |
| no saved mesh | 1 of 19 | 1 of 19 |

## 3. What it says of beams that are known

A beam whose mesh closes is whole, so the measure can be tried on those. `rst_basic`, Snowdon Towers Structural and the four BIM4LCA models have 1,364 beams along a line with a mesh that closes. 1,138 of them have the drawn beam's width and height, and the measure says that 1,115 of those are whole. The other 23 are steel sections that rvt-rs draws as a full rectangle before it reads the mesh, so theirs is the wrong section to hold a mesh to.

| | beams | covered at an end | the mesh's ends against Revit's |
|---|---:|---|---|
| mesh closes, width and height the drawn beam's | 1,115 | 99.8 % or more | equal on 1,114, within 5 cm on 1 |
| the same, a steel section drawn as a rectangle | 23 | 17 to 75 % | equal |
| mesh closes, another width or height | 226 | not to be compared | equal |
| `rst_basic`'s 45-degree braces, mesh open | 14 | 13 % | 0.75 ft too long |

- **The braces** stay as they are. Their mesh runs on past the end that Revit cuts, and the faces that would close it have no boundary. Its height isn't the brace's either.
- **No other beam that's drawn along its line** has an open mesh here, so this rule changes no export.

## 4. Hollow sections that slope

The same run on CHL showed 194 rectangular steel tubes whose closed mesh covers 9 to 22 % of the rectangle they're drawn as. Revit's body of them is a profile with a void. 101 were drawn from their mesh, and 93 as a solid bar, with Revit's ends, faces and heights and several times its volume.

A beam whose mesh fills under 90 % of its rectangle is drawn from the mesh since #2273, but a sloping one only where every face is flat. A plumb cut across a curved face leaves a curve that each Revit release saves with other points, so a project's bodies would differ from save to save. A tube has rounded corners. All 194 are cut square to their line, though, and a square cut leaves only the corners the section already has. So a sloping beam is taken now where both its ends are cut square, too.

Two of Autodesk's samples have such beams, and they were solid there as well:

| sample | beams | volume against Revit's, before | now |
|---|---|---:|---:|
| `rac_advanced` 2026, and its saves of 2024, 2025 and 2027 | 2 rafters, wide flanges W310X28.3 | 8.48 times | 1.00 |
| `rst_advanced` 2019, with the saved bodies of #1158 | 12 braces, round tubes HSS114.3X8.6 | 4.63 times | 1.01 |

Their extents are Revit's within 0.003 ft before and after. `rst_basic` and `rst_advanced` saved by Revit 2015 have twelve such tubes each, too. [Measure run 51413828999](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51413828999), which holds four other changes, moves no other beam for this, and no class of element has fewer right bodies on any of the 66 models held to a Revit export.

The same-project check counts how `rac_advanced`'s beams are drawn on each save of 2025 to 2027. With RE-579 6 were along their line and 31 from their mesh. It's 4 and 33 now.

The braces above are cut plumb and stay. The probe prints the volume of each drawn body, and the scorer holds it to Revit's, since its ends and faces don't show a solid tube. CHL hasn't been run with this second part yet.

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_joined_meshes -- model.rvt meshes.jsonl > joined.txt
python3 tools/re/joined_meshes_vs_ifc.py joined.txt revit.ifc
```
