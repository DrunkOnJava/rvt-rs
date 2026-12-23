# RE-568: a wall that ends at a corner of two others isn't part of their joint

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-521 (corners of two layered walls) and RE-565 (joints of three)
**Artefacts:** the same as in RE-567. The exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`
**Status:** Positive. The rule for a corner of two walls is right on 35 of the 36 ends it now reaches, and 31 different walls more have Revit's body.

## 1. Three lines at one point, two walls in the joint

On Snowdon Towers the same small room is repeated ten times. At one of its corners two walls meet, 760533 and 763662 in the first of them, and a third wall that's one foot high, 784980, ends at the same point. rvt-rs counted three walls there, read the end of neither of the two, and drew both plain.

The record says otherwise. An end's own join (`m_controlJoinsSet`) lists the walls it's made with. For both walls it lists the two of them and nothing else. The third wall has a join of its own, and that one names the side of 760533 and not its end: it's a T joint that happens to be at a corner.

## 2. The rule

Where an end's own join is a corner of two walls at its height (RE-521), another wall whose line ends at the same point has no part in it.

Over eleven files 36 different ends are like that, at eleven places of three projects. The rule for a corner of two is Revit's end in every layer on 35 of them. The other, 736143 of Snowdon Towers, is plain in Revit's body.

Whole walls by box and volume, with this rule alone, on thirteen local files:

| Walls with Revit's body | walls | before | now |
|---|---:|---:|---:|
| Snowdon Towers | 1,078 | 745 | 766 |
| BIM4LCA office, timber, as built | 611 | 534 | 540 |
| BIM4LCA office, timber, at permit | 586 | 517 | 523 |
| BIM4LCA office, concrete, at permit | 589 | 538 | 540 |
| BIM4LCA housing, timber, as built | 367 | 311 | 313 |
| BIM4LCA housing, timber, at permit | 355 | 313 | 315 |

The other seven don't change. Counted once each that's 31 walls, and none is lost. One gets further from Revit's: 697710 of Snowdon Towers has 8.4 ft³ too much instead of 4.8, of 3,179. Its end at such a corner is right now, and what it lacked there no longer hides what it has too much elsewhere.

## 3. What is left

- **A mitre with a wall that ends beside it** (1391674 and 1399323 of BIM4LCA's housing) isn't read by this.
- **Two walls that aren't square to each other** with a third at the same point: four ends, two walls of the timber office in both of its versions. They're left as they were.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py walls.jsonl revit.ifc rvt-rs.ifc
```
