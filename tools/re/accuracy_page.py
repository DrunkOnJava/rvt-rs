#!/usr/bin/env python3
"""Write docs/accuracy.md: how close rvt-rs's exports are to Revit's own, one row a building.

It reads the outputs of one full Measure run (`-f nordic=true -f r2025=true -f holdout=true
-f racadv=true -f bimcollab=true`), a folder for each model, and takes no figure from
anywhere else:

- shapes from `bodies_by_class_vs_ifc.py`,
- properties from `psets_vs_ifc.py` and quantities from `qtos_vs_ifc.py`.

A held-out model has all of them in its `counts.txt`. A building that comes in several
versions, or saved by several releases, is counted once: `BUILDINGS` names the one.

Usage:

    python3 tools/re/accuracy_page.py RESULTS_DIR --run RUN_ID --commit SHA > docs/accuracy.md
"""

import argparse
import collections
import os
import re
import sys

# A building: the Measure folders its rows come from, its name, the Revit that saved it, and
# where it's from. The first list holds those whose elements nobody has looked at while working
# on rvt-rs: only their totals leave the runner. A rule is never worked out on them.
UNSEEN = [
    (["holdout-bimspeed-warmond-2021"], "Warmond", "2021", "BIM-Speed"),
    (["holdout-bimspeed-gdynia-2021"], "Gdynia", "2021", "BIM-Speed"),
    (["holdout-bimspeed-frigento-2020"], "Frigento", "2020", "BIM-Speed"),
    (["holdout-bimspeed-vitoria-project-2018"], "Vitoria, after renovation", "2018", "BIM-Speed"),
    (["holdout-bimwhale-advanced-2021"], "BIM Whale's advanced project", "2021", "andrewisen"),
    (["holdout-AA-SingleDwellingHouse-RVT-CIADD"], "Single dwelling house", "2026", "flowbim.ee"),
    (["holdout-rvt-holdout-2024"], "Two-storey house", "2024", "hemanth1986"),
    (["holdout-rvt-holdout-office-2024"], "One-storey office", "2024", "hemanth1986"),
    (["holdout-modelo_bim"], "`modelo_bim`", "2023", "255ribeiro"),
    (["holdout-teste_export_2025"], "`teste_export_2025`", "2025", "255ribeiro"),
]
SEEN = [
    (["nordic-office-as-built"], "BIM4LCA office, concrete", "2024", "BIM4LCA"),
    (["nordic-housing-concrete-as-built"], "BIM4LCA housing, concrete", "2024", "BIM4LCA"),
    (["core-interior"], "Core Interior", "2024", "magnetar-io"),
    (["racadv-2020"], "Autodesk's `rac_advanced`", "2020", "Autodesk"),
    (
        ["re1-architecture", "re1-electrical", "re1-mechanical", "re1-plumbing"],
        "RE1, its four models",
        "2025",
        "Drshelden",
    ),
    (["bimcollab-str-2015"], "BIMcollab's structure", "2015", "BIMcollab"),
]
SHAPES = ("elements", "right", "split", "corner", "close", "wrong", "none")
SHAPE_ROW = re.compile(r"^(?:bodies by class: )?(Ifc\w+|total) +(\d+) +(\d+) +\S+ +(\d+) +(\d+) +(\d+) +(\d+) +(\d+) ")
VALUES = re.compile(r"^(?:psets: )?Revit (values|quantities) on objects rvt-rs writes: \d+; equal: (\d+); different: (\d+); missing: (\d+)")


def read(results, model):
    """The shapes by class, and the values, that a model's outputs in `results` count."""
    folder = os.path.join(results, model)
    shapes, values = {}, {}
    names = ("counts.txt", "bodies_by_class_vs_ifc.txt", "psets_vs_ifc.txt", "qtos_vs_ifc.txt")
    for name in names:
        path = os.path.join(folder, name)
        if not os.path.exists(path):
            continue
        with open(path, encoding="utf-8", errors="replace") as lines:
            for line in lines:
                if row := SHAPE_ROW.match(line):
                    shapes[row[1]] = collections.Counter(dict(zip(SHAPES, map(int, row.groups()[1:]))))
                elif row := VALUES.match(line):
                    values[row[1]] = [int(row[i]) for i in (2, 3, 4)]
    if "total" not in shapes:
        sys.exit(f"{folder} has no count of shapes: is it a full Measure?")
    return shapes, values


def share(part, whole):
    return f"{100 * part / whole:.0f} %" if whole else "–"


def rows(results, buildings):
    """The table's rows, and the shapes of all these buildings by class."""
    lines, classes = [], collections.defaultdict(collections.Counter)
    for models, name, release, source in buildings:
        total, held = collections.Counter(), {"values": [0, 0, 0], "quantities": [0, 0, 0]}
        for model in models:
            shapes, values = read(results, model)
            total.update(shapes["total"])
            for kind, counts in values.items():
                held[kind] = [a + b for a, b in zip(held[kind], counts)]
            for name_, counts in shapes.items():
                classes[name_].update(counts)
        count = total["elements"]
        same, layers = total["right"], total["split"] + total["corner"]
        off = total["wrong"] + total["none"]
        lines.append(
            f"| {name} | {release} | {count:,} | {share(same, count)} | {share(layers, count)} "
            f"| {share(total['close'], count)} | {share(off, count)} | {written(held['values'])} "
            f"| {written(held['quantities'])} | {source} |"
        )
    return lines, classes


def written(counts):
    """How many of the values rvt-rs writes are Revit's, and how many of Revit's it leaves out."""
    equal, different, missing = counts
    if not equal + different + missing:
        return "–"
    return f"{equal:,} of {equal + different:,}, {missing:,} left out"


def class_rows(unseen, seen):
    order = sorted(set(unseen) | set(seen), key=lambda name: -(unseen[name]["elements"] + seen[name]["elements"]))
    for name in order:
        counts = unseen[name], seen[name]
        if name != "total" and sum(c["elements"] for c in counts) >= 50:
            cells = " | ".join(f"{c['elements']:,} | {share(c['right'], c['elements'])}" for c in counts)
            yield f"| `{name}` | {cells} |"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("results")
    parser.add_argument("--run", required=True)
    parser.add_argument("--commit", required=True)
    args = parser.parse_args()
    unseen, unseen_classes = rows(args.results, UNSEEN)
    seen, seen_classes = rows(args.results, SEEN)
    head = (
        "| Building | Revit | Elements | Same shape | Same, layers cut elsewhere | Nearly | Off "
        "| Properties that are Revit's | Quantities that are Revit's | From |\n"
        "|---|---|---:|---:|---:|---:|---:|---|---|---|"
    )
    print("\n".join([head, *unseen, "", head, *seen, "", *class_rows(unseen_classes, seen_classes)]))


if __name__ == "__main__":
    main()
