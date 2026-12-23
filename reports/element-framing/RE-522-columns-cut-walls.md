# RE-522: a wall gives way to a column its own record is cut by

**Date:** 2026-12-21
**Issues:** #1194 (wall ends); follows RE-26 and RE-29 (walls and columns cut by one another from their records' lists), RE-71 to RE-75 (joins), RE-291 (a column's cut and clean pairs), RE-520 (one-layer walls from their mesh)
**Artefacts:** the eight large BIM4LCA models (Revit 2024, CC BY-SA 4.0), of which the four of the office have columns in their walls, and Autodesk's sample projects of Revit 2015 to 2027
**Reference exports:** Revit 24.0.5's published exports for BIM4LCA
**Probe and scorers:** `probes/examples/probe_re522_wall_columns.rs`, `tools/re/wall_columns_vs_ifc.py`, `tools/re/bodies_by_class_vs_ifc.py`
**Status:** positive on one building saved four times by Revit 2024 (`docs/one-project-rules.md`), and limited to that release

## 1. What was wrong

rvt-rs draws a wall from its line, its joins and its layers. None of them says that a column stands in it, so the wall ran on through the column. On the timber office as built 116 of 611 walls did.

## 2. What the records say

A wall and a column that are joined name each other in steps of their native records. Both can hold a `CleanPairGStep`; one of them can hold a `CutPairGStep` besides.

`wall_columns_vs_ifc` takes each wall and column that name each other, spreads points through the space that rvt-rs's uncut bodies share, and asks whose body holds those points in Revit's export:

| model | joined pairs | share space | the wall's record holds the cut | the wall gives way and the column keeps it |
|---|---:|---:|---:|---:|
| office, concrete, as built | 63 | 45 | 45 | 45 |
| office, concrete, at permit | 247 | 176 | 173 | 176 |
| office, timber, as built | 299 | 209 | 208 | 209 |
| office, timber, at permit | 297 | 206 | 205 | 206 |

So on all 631 pairs whose wall holds the cut, Revit takes the column out of the wall. The other five go the same way: two whose step says the outlines overlap and the solids don't (`m_bOutlinesOverlapWithoutInt`), and three where the column's record holds the cut. A pair in which the column gives way would not show here: rvt-rs draws such a column cut already (RE-29, or from its saved mesh), so the two share nothing.

## 3. The rule

Where a wall's own record holds a cut step that names a column, without that flag, the column's body is taken out of the wall's:

- an end inside the column stops at the column's face, every layer alike;
- a wall the column stands in is in two parts, or has a notch where the column fills only a part of its height.

It is read for a wall drawn as one extrusion, or as several standing on each other, and a column drawn as one upright box, whether from its record, its type's section or its saved mesh, whose sides run along and across the wall. Of the office's 462 columns named so, 442 are such boxes. Every other wall and column is left as it is, and so are the five pairs above.

The wall's record says what was cut: `BodyCutSource` `wall_cut_at_joined_columns`, and `CutByElementIds`. Its quantities don't change.

It runs after the saved meshes, so a one-layer wall that stands where its mesh does already ends at the column (RE-520), and nothing is taken twice.

## 4. What it changes

Every wall that changes, against Revit's body (`bodies_by_class_vs_ifc`, Measure [50945540389](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50945540389), on top of RE-520's rule). A shape is right where its box is within 0.002 ft and its volume within 0.1%:

| model | walls | changed | right shape before | after | the rest that changed |
|---|---:|---:|---:|---:|---|
| office, concrete, as built | 607 | 31 | 473 | 486 | 18 nearer |
| office, concrete, at permit | 589 | 58 | 431 | 456 | 32 nearer, 1 further |
| office, timber, as built | 611 | 116 | 272 | 355 | 31 nearer, 2 both |
| office, timber, at permit | 586 | 113 | 224 | 296 | 39 nearer, 2 both |

- **193 walls take Revit's shape and 120 come nearer.** The other five are cut where Revit cuts them, and have another error that the uncut end used to make up for: wall 1621552 is too short at two corners, and walls 1746098 and 1746303 (each on both timber files, nearer in box and further in volume) at one.
- The four housing models, Core Interior, RE1 and the Revit 2025 models don't change.
- **Both ends of a wall within 0.001 ft of Revit's:** 1,972 of the four files' 2,393 walls, from 1,771 (`wall_ends_cv_vs_ifc`, the unfiltered Measure [50978291004](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50978291004), on top of RE-529). It finds no other export changed: 122 of 126 are identical, the samples' and the held-out models' among them.
- Most of those walls are layered. Revit writes each layer as a solid of its own, so by surface area as well only 22 are the same body.

**On other releases** nothing is known. The exports of Autodesk's 58 sample projects of Revit 2015 to 2027, of Core Interior and of RE1 Architecture are the same with the rule and without it on every release (Measure [50951957483](https://github.com/DrunkOnJava/rvt-rs/actions/runs/50951957483)): none has a wall that runs into a column its record is cut by. So the rule is limited to Revit 2024 (`WALL_COLUMN_CUT_REVIT_VERSIONS`).

## 5. What is still wrong

- **An opening the size of a room.** The largest errors left on these walls are glazed partitions whose host wall rvt-rs leaves whole, up to 574 cubic feet on one wall.
- **Corners of unlike walls,** which end flat where Revit ends each layer at its own place.
- **Columns that are no plain box** (20 of 462), since something else is cut out of them.
- **One wall's layers in the GLB:** a wall of the timber office as built that is now in parts is drawn there in one colour.

## Reproduce

The pairs, on a commit that has the probe and draws the walls uncut:

```bash
gh workflow run measure.yml --ref main -f ref=3d24bb18fc0bd166d8d1940c479e2b78f25dc716 -f base=none -f nordic=true -f keep_ifc=true -f models="nordic-office-*" -f scorers=none \
  -f probe=probe_re522_wall_columns -f probe_scorer=wall_columns_vs_ifc
```

What the rule changes:

```bash
gh workflow run measure.yml --ref main -f ref=cf709af5c061526006f131e8129fdd202d8d6dd8 -f base=6891fbae8751eb2c1f5b9ef0bc59950637842922 -f nordic=true -f r2025=true \
  -f scorers=bodies_by_class_vs_ifc
```
