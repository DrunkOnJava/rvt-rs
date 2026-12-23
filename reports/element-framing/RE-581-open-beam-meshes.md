# RE-581: a beam's saved mesh that doesn't close can still be the whole beam

**Date:** 2026-12-23
**Issues:** #1839 (HWT-25's concrete frame CHL, a Revit 2027 save, counts only); follows RE-517 (a beam ends where its saved mesh does)
**Reference exports:** Revit's own exports of `rst_basic` 2024 and Snowdon Towers Structural 2024 (local only, as in RE-517) and of the BIM4LCA housing and office in concrete and in timber, as built (CC BY-SA 4.0). CHL's stay with HWT-25
**Scorer:** `tools/re/joined_meshes_vs_ifc.py` on `probes/examples/probe_joined_meshes.rs`
**Status:** Positive on the files here, where it changes nothing yet: every open mesh it would accept is drawn already. The case it's for is on CHL. WHOLESTATUS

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

Whether it takes CHL's 16 beams isn't known yet. The probe prints the shares now, and the scorer counts what a mesh lacks, so the next run there will say.

## 3. Held to Revit's exports

The share of the section that an open mesh's faces cover at its ends, on the 30 beams and members here that have one:

| | beams | covered at an end | the mesh against Revit's body |
|---|---:|---|---|
| `rst_basic`, 45-degree braces | 14 | 6 to 20 % | 0.75 ft too long |
| `rst_basic`, others | 9 | 99.9 to 100.1 % | equal |
| Snowdon Towers Structural | 4 | 100 % | equal |
| BIM4LCA offices | 3 | 100 % | equal |

- **The braces** stay as they are. Their mesh runs on past the end that Revit cuts, and the faces that would close it have no boundary.
- **The other 16** are drawn from their mesh already, in place of a box.
- **Of the beams drawn along their line** none here has an open mesh but the braces, so no export changes. WHOLERESULT

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_joined_meshes -- model.rvt meshes.jsonl > joined.txt
python3 tools/re/joined_meshes_vs_ifc.py joined.txt revit.ifc
```
