# RE-567: at a T joint no layer outside a wall's core enters the other wall's

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-73 (T joints), RE-223 (a type's core) and RE-559 (two layers of one function)
**Artefacts:** Autodesk's `rac_advanced` (2026) and `rac_basic` (2024), the BIM4LCA office and housing in their eight versions, and Snowdon Towers Architectural (2024). The exports of Autodesk's samples and Snowdon Towers are local only
**Probe:** `probes/examples/probe_re521_layer_corners.rs`. **Scorer:** `tools/re/wall_layer_corners_vs_ifc.py`, its row "meets another wall's middle"
**Status:** Positive. 43 more T-joint ends of the timber office have Revit's layers in both of its versions, 38 more of its walls have Revit's body, and nothing else changes on thirteen local files.

## 1. A sliver at 43 ends

Of the 77 walls of BIM4LCA's timber office (as built) that are wrong only at their ends, 36 have the same thing wrong: at a T joint some layers go 0.059 ft too far.

Each is a partition of a board, a stud and a board. All three have the function structure (1), and only the stud is in the type's core. The wall it stops at has a board (finish 1, function 4), its timber (1) and another board (4), and its type's core goes from face to face, boards included.

By RE-73 a layer passes the other wall's layers of a larger function number. So the partition's boards, with 1 against 4, passed the other wall's board and stopped at the timber. In Revit's body only the stud does. The boards stop at the face.

## 2. The rule

A layer outside its own wall's core passes the other wall's layers only as far as that wall's core, whatever the functions say. A layer in the core isn't affected: it passes the layers outside the other wall's core (RE-223), and from there it goes by function.

| T-joint ends with one square wall across, every layer Revit's by the rule alone | ends | before | now |
|---|---:|---:|---:|
| BIM4LCA office, timber, as built | 344 | 227 | 270 |
| BIM4LCA office, timber, at permit | 313 | 206 | 249 |
| BIM4LCA office, concrete, as built | 278 | 233 | 233 |
| BIM4LCA office, concrete, at permit | 246 | 194 | 194 |
| BIM4LCA housing, timber, as built | 87 | 72 | 72 |
| BIM4LCA housing, timber, at permit | 70 | 57 | 57 |
| BIM4LCA housing, concrete, as built | 32 | 32 | 32 |
| BIM4LCA housing, concrete, at permit | 28 | 28 | 28 |
| Snowdon Towers | 469 | 311 | 311 |
| `rac_advanced`, 2026 | 114 | 113 | 113 |
| `rac_basic`, 2024 | 28 | 25 | 25 |

The timber office's 43 are the same 43 ends in both of its versions, and no other end changes. So the rule rests on one building. On the other files its two readings are the same: over all eleven, 137 different ends have a wall of such a layer stop at one that's all core, and nothing says otherwise.

Whole walls by box and volume, with this rule alone, on thirteen local files: the timber office goes from 496 to 534 of 611 as built and from 479 to 517 of 586 at permit. They're the same 38 walls. No other file changes and no wall is lost.

## 3. What is left at T joints

- **Beside the other wall's end.** Where that wall's line ends within the stopping wall's thickness, Revit's end is flat at its face more often than not, sometimes layered as at any T joint, and on seven ends of Snowdon Towers it's a corner's, with its layers around the other wall's end. rvt-rs has it flat.
- **Above and below the wall it stops at.** Another wall across the same point counts there although the wall's own record doesn't list it (RE-556). On Snowdon Towers that's right on ten ends and wrong on three, which are flat.
- **The other ends** are cut shorter by something else at some height.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re521_layer_corners -- MODEL.rvt > walls.jsonl
python3 tools/re/wall_layer_corners_vs_ifc.py walls.jsonl revit.ifc rvt-rs.ifc
```
