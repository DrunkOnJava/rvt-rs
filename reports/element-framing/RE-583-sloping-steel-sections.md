# RE-583: a sloping steel beam has its type's section, though its record box is too deep for it

**Date:** 2026-12-23
**Issues:** #1839 (a solid bar in place of a steel section, found by HWT-25 on another kind of beam); follows RE-49 (a beam along its line), RE-103 (its type's I section) and RE-470 (its type's tube)
**Artefacts:** SLOPEFILES
**Reader:** `src/research/partition_beam_axes.rs` (`sloping_section`)
**Status:** SLOPESTATUS

## 1. What was wrong

rvt-rs solves a beam's width and depth from its record's box: the section that fills it, swept along the beam's line with square ends. Where the type is an I section or a tube of that width and depth, the beam is drawn as it.

A sloping beam is often cut plumb at its ends, and then it stands taller than one cut square. At 45 degrees the depth comes out over twice the section's. rvt-rs took that as a sign that the type's section didn't fit, and drew the rectangle: a solid bar of the wrong depth.

On `rst_basic` that's 14 braces of 200 mm universal beams, drawn 432 mm deep and solid, with 18.5 times the volume of Revit's.

## 2. The rule

A sloping beam as wide as its type's section takes that section, where the depth its box gives is greater. It's centred on the box. The beam's line has to agree: the centre lies on it, or half the section's depth above or below it.

All 14 braces hang below their line: it runs along the middle of the top flange, 0.333 ft from the centre of a section 0.666 ft deep. Cut in the middle, each has Revit's section in the same place. The centre, the width and the depth agree within 0.0001 ft, the radii of gyration within 0.0003 ft and the area within 0.6 %, which is how finely Revit draws the fillets.

The ends aren't known from this. They're drawn square at the ends of the line, and Revit's are cut plumb. So the beam says where its depth is from (`SectionDepthSource`), and gets no volume or surface from its length.

The braces' saved mesh doesn't close. An open mesh that covers the beam's whole section gives the beam its ends (RE-581), and set against the true section this one covers 2.27 times as much: it's another section, and its ends are wrong. So now an open mesh may cover no more than 1.01 of the section. Of the 501 beams of `rst_basic` 2024 and Snowdon Towers Structural whose mesh closes with the drawn section, none covers more than 1.002.

## 3. Measured

SLOPETABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- rst_basic.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
