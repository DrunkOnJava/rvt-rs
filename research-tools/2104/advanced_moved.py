#!/usr/bin/env python3
"""#2214 outcome 2: which bodies' face sets differ between base and head on the advanced
samples of a Measure run, by Tag, through tools/re/ifc_body_diff.py's text reading.

Usage: advanced_moved.py <repo> <base samples dir> <head samples dir>
"""
import os
import sys

repo, base, head = sys.argv[1:4]
sys.path.insert(0, os.path.join(repo, "tools", "re"))
import ifc_body_diff as D  # noqa: E402

for year in (2024, 2025, 2026, 2027):
    m = f"sample-{year}-racadvancedsampleproject"
    b, h = os.path.join(base, m, "model.ifc"), os.path.join(head, m, "model.ifc")
    if not (os.path.exists(b) and os.path.exists(h)):
        print(m, "not kept")
        continue
    old, new = D.read(b), D.read(h)
    moved = sorted({old[g][1] or g for g in old if g in new and old[g][4] != new[g][4]})
    print(m, "moved", len(moved), "railing 176909", "MOVED" if "176909" in moved else "identical", moved[:12])
