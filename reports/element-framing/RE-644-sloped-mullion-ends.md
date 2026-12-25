# RE-644: Revit counts every end face of a sloped curtain mullion

**Date:** 2026-12-25
**Issues:** #1158, #1046
**Status:** Positive. Ten areas on each save of one project were 0.9% to 4.1% short, and are Revit's now.
**Artefacts:** `rac_advanced` 2025 (SHA-256 `512e9188…`) with an export by Revit 2025, `rac_basic` 2024 (`bb62c161…`), the BIM4LCA offices as built and Snowdon Towers, each with Revit's export. All but the offices are local only.
**Run:** Measure [51796021798](https://github.com/DrunkOnJava/rvt-rs/actions/runs/51796021798)

## 1. What was wrong

Where a curtain mullion goes on in a straight line, Revit leaves out of its `NetSurfaceArea` the two end faces that meet there (RE-268). rvt-rs did that on sloped mullions, too. In `rac_advanced` ten stand along gables, on two curtain walls. Each area was short by one end face (0.0075 m²), and those of 197756 and 197784 by two.

WallanceLee's #2553 brought them to light. It gives the mullions of files from Revit 2019, 2020 and 2023 this area, and I held those of the 2023 save to an export by Revit 2025. The saves of 2024 to 2027 had the same ten wrong.

## 2. What Revit does

This needs nothing of rvt-rs's: is the area the whole surface of Revit's own solid? These are the mullions of curtain walls and glazed roofs that go on in a straight line at one end or both:

| project | level or upright: whole surface | less | sloped: whole surface | less |
|---|---:|---:|---:|---:|
| `rac_advanced` 2025 | 0 | 1,701 | 10 | 0 |
| `rac_basic` 2024 | 0 | 33 | 7 | 0 |
| office, concrete | 273 | 5,410 | 29 | 0 |

So Revit leaves no end of a sloped mullion out. `rac_advanced`'s ten slope by 15°, `rac_basic`'s seven by 44° to 46°.

The office's 273 are the ones that RE-436 and RE-438 read: another section goes on there, or an oblique mullion or one across lies at the joint. An oblique one lies at the joints of its 29 sloped ones, too, so those were right already. That can't be the reason on `rac_advanced`, where four of the ten's twelve ends have nothing but the continuation.

## 3. The change

An end of a mullion that slopes is counted, whatever it meets (`mullion_ends.rs`). A mullion slopes if it's more than 0.6° off level and off upright.

Every sloped mullion of five exports, as rvt-rs writes it now:

| project | sloped | slope | area equal | different | none in rvt-rs | none in Revit's export |
|---|---:|---|---:|---:|---:|---:|
| `rac_advanced` 2025 | 64 | 11°, 15°, 75° | 28 | 0 | 36 | |
| `rac_basic` 2024 | 7 | 44° to 46° | 0 | 0 | 7 | |
| office, concrete | 38 | 1° to 2°, 89° | 38 | 0 | | |
| office, timber | 38 | 1° to 2°, 89° | 38 | 0 | | |
| Snowdon Towers | 342 | 2°, 80° | | | | 342 |

On `rac_advanced` 2025 as a whole, 3,084 mullions' areas are equal and none differs.

Measure exported 128 models before and after. 123 of the exports are the same, byte for byte. The other five are the four saves of `rac_advanced` from 2024 to 2027 and Snowdon Towers Architectural. Compared line by line, each of the four has ten other `NetSurfaceArea`s, Snowdon has 291, and nothing else moves. Snowdon's can't be checked, since Revit's export of it has none.

## 4. To check it

`tools/re/mullion_ends_vs_boxes.py` reads the ends from the boxes of an export made with `--no-saved-meshes`, and shares no code with the Rust. It prints `PARTNER+SLOPED` for an end like these: Revit keeps 4 on `rac_advanced` 2025 and leaves out none. Mullions with a mitred end aren't in that table, as their boxes aren't Revit's solids.
