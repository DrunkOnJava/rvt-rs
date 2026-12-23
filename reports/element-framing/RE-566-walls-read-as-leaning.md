# RE-566: ten upright walls read as leaning ones

**Date:** 2026-12-23
**Issues:** #1194, #408 (walls); follows RE-54 (the flip and the cross-section word), RE-126 (its bytes) and RE-565 (joints of three walls or more)
**Artefacts:** the BIM4LCA housing and office, which are two buildings in four versions each, Snowdon Towers Architectural (2024), and Autodesk's `rac_advanced` (2026) and `rac_basic` (2024). Autodesk's samples, Snowdon Towers and Revit's exports of them are local only
**Probe:** `probes/examples/probe_re566_walls_without_a_line.rs`
**Status:** Positive. All ten have a centreline now and Revit's body, and with the walls that meet them ten more different walls are Revit's as a whole. None is lost

## 1. Walls without a centreline

rvt-rs draws a wall from its centreline, its type's layers and its orientation: whether it stands upright, leans or tapers, and whether its exterior is on the other side. A wall that leans is left at its record box. RE-565 found joints on BIM4LCA's timber housing that it couldn't read, since they list an ordinary wall without a centreline. The probe says what each such wall lacks.

On the timber housing four walls have none, 1881695, 1881697, 1881698 and 2188775, and on the concrete one as built six: 2177954, 2178008, 2178056, 2178510, 2178511 and 2178512. They lack nothing. Each is read as a wall that leans, and Revit's bodies of them stand upright.

## 2. Two places that look alike

A wall says its orientation twice. Its native record holds `m_wallCrossSection` (0 leans, 1 upright, 2 tapers) and `m_isFlipped`, by name. The element data of the wall holds them after eight bytes, `ff ff ff ff 01 00 00 00`, and the reader takes what follows the first such eight (RE-54).

Those eight bytes stand in the data once more, 138 to 168 bytes before. What follows them there is something else, `00 00 00 00 · 00 00 00 01 · 00 00 00 00` on nearly every wall. No wall takes such a word, so the reader found nothing and used the native record. On these ten walls it's twelve zero bytes, and those read as a wall that leans and isn't flipped:

| wall | after the first | after the second | native record |
|---|---|---|---|
| 1881695 | 0, 0, 0 | 0, 1, not flipped | 1, not flipped |
| 2188775 | 0, 0, 0 | 2, 1, flipped | 1, flipped |

(The first number is the wall's location line.)

So the native record decides now, and the element data's reading is for a wall without one. Of the walls that have both, 3,865 on eleven files say the same in both places, and the ten above, 14 with the versions counted apart, are all that differ. On Autodesk's samples of Revit 2021 to 2023, 2025 and 2027 (local only) the two agree on all 228 walls that have both. A native record up to Revit 2020 has no such word, so there the element data's reading stays.

## 3. Against Revit's bodies

Walls that are Revit's as a whole, by box (0.002 ft) and volume (0.1%), before and after this change alone:

| file | walls | before | now |
|---|---:|---:|---:|
| BIM4LCA housing, concrete, as built | 369 | 337 | 341 |
| the same, at permit | 345 | 324 | 324 |
| BIM4LCA housing, timber, as built | 367 | 309 | 311 |
| the same, at permit | 355 | 309 | 313 |
| Snowdon Towers, 2024 (local only) | 1,078 | 745 | 745 |
| `rac_advanced`, 2026 (local only) | 146 | 96 | 96 |

Drawn from their centrelines all ten have Revit's body. Eight had it before too, from their record boxes, since nothing cuts their ends at an angle or in steps. Most of the gain is in the walls that meet them, whose joints can be read now: nine ends end as Revit's do that didn't, and none ends worse. The concrete housing at permit, Snowdon Towers and `rac_advanced` have no such wall, and nothing moves there. Neither have the offices and `rac_basic`.

## 4. What is left without a centreline

On Snowdon Towers 43 plain walls have none. 24 are curved and drawn along their arc. Two lean, and their own records say so too: 1483746 and 1618833. The other 17 have no line or orientation in the data that rvt-rs reads. RE-565 counted 20 wall ends there that list one of the 43.

## Reproduce

```bash
cargo run --profile ci -p rvt-probes --example probe_re566_walls_without_a_line -- MODEL.rvt
```
