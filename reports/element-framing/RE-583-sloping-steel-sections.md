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

A sloping beam as wide as its type's section takes that section, where the depth its box gives is greater. It's centred where the solved body is: on all 14 braces Revit's body lies within 0.001 ft of it across the line, both ways.

The ends aren't known from this. They're drawn square at the ends of the line, and Revit's are cut plumb. So the beam says where its depth is from (`SectionDepthSource`), and gets no volume or surface from its length.

## 3. Measured

SLOPETABLE

## Reproduce

```bash
cargo run --release -p rvt-probes --example probe_export_ifc -- rst_basic.rvt rvt-rs.ifc
python3 tools/re/mesh_bodies_vs_ifc.py rvt-rs.ifc revit.ifc
```
