#!/usr/bin/env python3
"""Write docs/accuracy.md: how close rvt-rs's exports are to Revit's own, a row a building.

It reads the results of one full Measure run (`-f nordic=true -f r2025=true -f holdout=true
-f racadv=true -f bimcollab=true`), a folder a model, and takes no figure from anywhere else:

- shapes from `bodies_by_class_vs_ifc.py`,
- properties from `psets_vs_ifc.py` and quantities from `qtos_vs_ifc.py`.

A held-out model has all of them in its `counts.txt`. A building that comes in several versions,
or saved by several releases, has one row (`RULES`), and the range over all of them stands under the
table.

Usage:

    python3 tools/re/accuracy_page.py RESULTS_DIR --run RUN_ID --commit SHA --date YYYY-MM-DD \\
        > docs/accuracy.md
"""

import argparse
import collections
import os
import re
import sys

# The folders a building's figures come from, its name, the Revit that saved it, whose it is, and
# what its export is (research/holdout-models.tsv, research/holdout-archive-models.tsv and
# docs/reference-models.md). The first list has the buildings of which only counts leave the runner
# and no report looks further. The rest are in the second, held out or not.
UNSEEN = [
    (["holdout-bimspeed-warmond-2021"], "Warmond", "2021", "BIM-Speed", "IFC4, through BIMServer.center"),
    (["holdout-bimspeed-gdynia-2021"], "Gdynia", "2021", "BIM-Speed", "IFC2X3"),
    (["holdout-bimspeed-frigento-2020"], "Frigento", "2020", "BIM-Speed", "IFC4"),
    (["holdout-bimwhale-advanced-2021"], "The advanced project", "2021", "BIM Whale", "IFC2X3"),
    (["holdout-rvt-holdout-2024"], "Two-storey house", "2024", "hemanth1986", "IFC4"),
    (["holdout-rvt-holdout-office-2024"], "One-storey office", "2024", "hemanth1986", "IFC4"),
]
SEEN = [
    (["nordic-office-as-built"], "Office, concrete, as built", "2024", "BIM4LCA", "IFC4"),
    (["nordic-housing-concrete-as-built"], "Housing, concrete, as built", "2024", "BIM4LCA", "IFC4"),
    (["core-interior"], "Core Interior", "2024", "magnetar-io", "IFC4, shapes only"),
    (["racadv-2020"], "`rac_advanced`", "2020", "Autodesk", "IFC2X3, by Revit 2021"),
    (["spent-bimspeed-vitoria-before-2018"], "Vitoria, before renovation", "2018", "BIM-Speed", "IFC2X3"),
    (
        ["re1-architecture", "re1-electrical", "re1-mechanical", "re1-plumbing"],
        "RE1, its four models",
        "2025",
        "Drshelden",
        "IFC2X3, by Revit 2026",
    ),
    (["bimcollab-str-2015"], "Structure", "2015", "BIMcollab", "IFC2X3, through Solibri"),
    (["holdout-AA-SingleDwellingHouse-RVT-CIADD"], "Single dwelling house", "2026", "flowbim.ee", "IFC4X3"),
    (["holdout-modelo_bim"], "`modelo_bim`", "2023", "255ribeiro", "IFC4, by Revit 2026"),
    (["holdout-teste_export_2025"], "`teste_export_2025`", "2025", "255ribeiro", "IFC4"),
]
# The other versions and saves of a building above.
OTHERS = {
    "Two-storey house": [f"holdout-rvt-holdout-{year}" for year in (2022, 2025, 2026, 2027)],
    "One-storey office": [f"holdout-rvt-holdout-office-{year}" for year in (2022, 2025, 2026, 2027)],
    "Office, concrete, as built": [
        "nordic-office-permit", "nordic-office-timber-as-built", "nordic-office-timber-permit",
    ],
    "Housing, concrete, as built": [
        "nordic-housing-concrete-permit", "nordic-housing-timber-as-built", "nordic-housing-timber-permit",
    ],
    "`rac_advanced`": [f"racadv-{year}" for year in range(2015, 2020)],
}
# The columns of the shape scorer, and those of the page.
SHAPES = ("right", "split", "corner", "close", "wrong", "none")
SHAPE_ROW = re.compile(r"^(?:bodies by class: )?(Ifc\w+|total) +(\d+) +(\d+) +\S+((?: +\d+){6}) ")
APART_ROW = re.compile(
    r"^surfaces apart: (Ifc\w+|total) \d+: 1 mm (\d+), 5 mm (\d+), 50 mm (\d+), further (\d+)$"
)
VALUES = re.compile(
    r"^(?:psets: )?Revit (values|quantities) on objects rvt-rs writes: \d+; "
    r"equal: (\d+); different: (\d+); missing: (\d+)"
)
FILES = ("counts.txt", "bodies_by_class_vs_ifc.txt", "psets_vs_ifc.txt", "qtos_vs_ifc.txt")
# A class with fewer elements than this on all buildings together has no row.
FEW = 50

INTRO = """\
# How close rvt-rs comes to Revit

Each building on this page was saved by Revit, and Revit exported it to IFC. rvt-rs reads the same
`.rvt` file without Revit. This page compares the two exports, element by element. A script wrote all
of it from [Measure run {run}](https://github.com/DrunkOnJava/rvt-rs/actions/runs/{run}), which
exported every building with rvt-rs `{commit}` on {date}.

## Buildings nobody looks into

These are the best guess at how your own file will do. We don't look at any element of theirs, only at
counts: how many of a kind are off, and what kept rvt-rs from drawing one. Where the counts show that a
rule is wrong, we change it or drop it."""
SEEN_TEXT = """\
## Buildings the rules were worked out on

Here we do look into what's off, so most of these do better."""
WORDS = """\
**Same**: the element's box is within 0.6 mm of Revit's and its volume and surface within 0.1 %, or no
point of its surface is over 1 mm from Revit's. It's the same, too, where one of the two exports has a
solid for each layer of a wall, floor or ceiling, and the other one solid of that shape. **Corner**: a
wall that's the same but for its ends, where rvt-rs ends each layer at its own place and this export of
Revit's draws the wall in one piece.
**5 mm** and **5 cm**: no point of its surface is further than that from Revit's. **Further**: some
point is. **Missing**: rvt-rs writes no shape for it.

An element counts once Revit's export gives it a shape. Openings aren't counted.

**Export** says which IFC Revit wrote, and which Revit where another one than the file's did. IFC2X3 is
the older standard. Two exports went through another program after Revit, which can change them.

Some of what's off is the age of Revit's export. Revit 2021 drew the light source of each lamp as a
solid, for one, and Revit 2026 leaves it out. Where the two differ rvt-rs does as the newer one."""
RANGES = """\
Some of these come in several versions, or saved by several releases of Revit. The table counts one:
{rule}.
How many elements are the same on the worst and the best of them:"""
RULES = ("the save of Revit 2024", "the newest save, and of BIM4LCA's buildings the concrete one as built")
KINDS = """\
## By kind of element

How many elements there are of each kind, and how many of them are the same, on all buildings of a table
together, whatever their export."""
VALUES_TEXT = """\
## Properties and quantities

What rvt-rs writes of the standard property and quantity sets in Revit's export (`Pset_WallCommon`,
`Qto_WallBaseQuantities` and so on), for elements that both files have. rvt-rs leaves a value out when
it can't tell what Revit would write, rather than guess. A dash means that Revit's export has none.

BIMcollab's types were renamed, in another language, after its export was made. So each `Reference`
differs there (RE-198)."""
END = """\
## Where the figures come from

- [Reference models](reference-models.md) says where each building comes from and under which licence.
  Vitoria after its renovation is held out, too. It isn't above, since we look into Vitoria before it.
- `tools/re/bodies_by_class_vs_ifc.py`, `psets_vs_ifc.py` and `qtos_vs_ifc.py` make the comparisons,
  and `tools/re/accuracy_page.py` this page. [Status](status.md) says what rvt-rs reads of a file.
- [Counted apart](counted-apart.md) lists the values on which Revit's own exporters disagree. They
  aren't in these figures."""


def read(results, model):
    """A model's shapes by class and its values, as its files in `results` count them."""
    shapes, values = {}, {}
    for name in FILES:
        path = os.path.join(results, model, name)
        if not os.path.exists(path):
            continue
        with open(path, encoding="utf-8", errors="replace") as lines:
            for line in lines:
                if row := SHAPE_ROW.match(line):
                    counts = [int(row[3]), *map(int, row[4].split())]
                    shapes[row[1]] = collections.Counter(dict(zip(SHAPES, counts)))
                elif row := APART_ROW.match(line):
                    apart = dict(zip(("1 mm", "5 mm", "5 cm", "further"), map(int, row.groups()[1:])))
                    shapes[row[1]].update(apart)
                elif row := VALUES.match(line):
                    values[row[1]] = [int(row[i]) for i in (2, 3, 4)]
    if "total" not in shapes:
        sys.exit(f"{model} has no count of shapes in {results}: is it a full Measure?")
    for name, counts in shapes.items():
        if counts["close"] + counts["wrong"] != sum(counts[k] for k in ("1 mm", "5 mm", "5 cm", "further")):
            sys.exit(f"{model}: the {name} that are off don't add up to those with a distance")
    return shapes, values


def elements(counts):
    return sum(counts[name] for name in SHAPES)


def same(counts):
    return counts["right"] + counts["split"] + counts["1 mm"]


def share(part, whole):
    """A share in whole per cent, which is 100 or 0 only where it's all or none."""
    if not whole:
        return "–"
    percent = 100 * part / whole
    if part and percent < 1:
        return "< 1 %"
    if part < whole and percent > 99:
        return "> 99 %"
    return f"{percent:.0f} %"


def building(results, models):
    shapes, values = collections.defaultdict(collections.Counter), {}
    for model in models:
        more, held = read(results, model)
        for name, counts in more.items():
            shapes[name].update(counts)
        for kind, counts in held.items():
            values[kind] = [a + b for a, b in zip(values.get(kind, [0, 0, 0]), counts)]
    return shapes, values


def shape_table(rows):
    yield "| Building | From | Revit | Export | Elements | Same | Corner | 5 mm | 5 cm | Further | Missing |"
    yield "|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|"
    for name, release, source, export, counts in rows:
        whole = elements(counts)
        cells = [same(counts), *(counts[key] for key in ("corner", "5 mm", "5 cm", "further", "none"))]
        shares = " | ".join(share(cell, whole) for cell in cells)
        yield f"| {name} | {source} | {release} | {export} | {whole:,} | {shares} |"


def ranges(results, buildings):
    """The lowest and the highest share of same elements over a building's versions and saves."""
    for models, name, _, source, _ in buildings:
        if name in OTHERS:
            totals = [building(results, [model])[0]["total"] for model in (*models, *OTHERS[name])]
            shares = sorted(f"{100 * same(counts) / elements(counts):3.0f}" for counts in totals)
            span = " to ".join(dict.fromkeys((shares[0].strip(), shares[-1].strip())))
            yield f"- {name} ({source}), {len(shares)} of them: {span} %"


def kind_table(unseen, seen):
    yield "| Kind | Elements | Same | Elements | Same |"
    yield "|---|---:|---:|---:|---:|"
    yield "| | *buildings nobody looks into* | | *the others* | |"
    kinds = {name for name in (*unseen, *seen) if name != "total"}
    count = {name: elements(unseen[name]) + elements(seen[name]) for name in kinds}
    for name in sorted(kinds, key=lambda name: (-count[name], name)):
        if count[name] >= FEW:
            cells = (f"{elements(c):,} | {share(same(c), elements(c))}" for c in (unseen[name], seen[name]))
            yield f"| `{name}` | {' | '.join(cells)} |"


def value_table(rows):
    yield "| Building | Properties the same | different | left out | Quantities the same | different | left out |"
    yield "|---|---:|---:|---:|---:|---:|---:|"
    for name, values in rows:
        cells = []
        for kind in ("values", "quantities"):
            counts = values.get(kind, [0, 0, 0])
            cells += [f"{n:,}" for n in counts] if any(counts) else ["–"] * 3
        yield f"| {name} | {' | '.join(cells)} |"


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("results")
    parser.add_argument("--run", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--date", required=True)
    args = parser.parse_args()
    tables, spread, kinds, held = [], [], [], []
    for buildings, rule in zip((UNSEEN, SEEN), RULES):
        rows, classes = [], collections.defaultdict(collections.Counter)
        for models, name, release, source, export in buildings:
            shapes, values = building(args.results, models)
            rows.append((name, release, source, export, shapes["total"]))
            held.append((f"{name} ({source})", values))
            for kind, counts in shapes.items():
                classes[kind].update(counts)
        tables.append(list(shape_table(rows)))
        spread.append([RANGES.format(rule=rule), "", *ranges(args.results, buildings)])
        kinds.append(classes)
    intro = INTRO.format(run=args.run, commit=args.commit[:9], date=args.date)
    parts = [
        [intro], tables[0], spread[0], [SEEN_TEXT], tables[1], spread[1], [WORDS],
        [KINDS], kind_table(*kinds), [VALUES_TEXT], value_table(held), [END],
    ]
    print("\n\n".join("\n".join(part) for part in parts))


if __name__ == "__main__":
    main()
