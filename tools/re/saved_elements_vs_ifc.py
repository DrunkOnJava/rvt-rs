#!/usr/bin/env python3
"""Hold the list of every element saved in a file to Revit's own IFC export of it (#2468).

Revit's export writes an element's ElementId in `Tag`, and makes its GlobalId from its
`UniqueId`: the episode's GUID with the ElementId XORed into its last four bytes. So each element
of the export with a `Tag` says whether the list has the element and has its `UniqueId` right.

    python3 tools/re/saved_elements_vs_ifc.py <elements.jsonl> <revit-export.ifc>

`<elements.jsonl>` is what `probe_2468_every_element --json` prints. This counts, by IFC class,
the export's elements that the list holds, and among them those with the GlobalId that the
`UniqueId` gives. An element can have another GlobalId and the right `UniqueId`: one that its
`IfcGUID` parameter gives, or a part's. Needs IfcOpenShell.
"""

import collections
import json
import sys
import uuid

import ifcopenshell
import ifcopenshell.guid


def global_id(unique_id):
    """The GlobalId Revit makes from a `UniqueId` (`<GUID>-<8 hex digits>`)."""
    episode, element = unique_id[:36], int(unique_id[37:], 16)
    return ifcopenshell.guid.compress(uuid.UUID(int=uuid.UUID(episode).int ^ element).hex)


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    held = {}
    with open(sys.argv[1], encoding="utf-8") as lines:
        for line in lines:
            element = json.loads(line)
            held[str(element["id"])] = element
    model = ifcopenshell.open(sys.argv[2])
    counts, classes = collections.defaultdict(collections.Counter), collections.defaultdict(collections.Counter)
    for product in model.by_type("IfcElement"):
        if product.is_a("IfcFeatureElement") or not product.Tag:
            continue
        element = held.get(product.Tag)
        if element is None:
            counts[product.is_a()]["not listed"] += 1
            continue
        same = global_id(element["unique_id"]) == product.GlobalId
        counts[product.is_a()]["same GlobalId" if same else "another GlobalId"] += 1
        classes[product.is_a()][element["class_name"]] += 1
    total = collections.Counter()
    for kind in counts.values():
        total.update(kind)
    print(f"{len(held)} elements in the list; of Revit's {sum(total.values())} with a Tag: {dict(total)}")
    for kind, found in sorted(counts.items()):
        print(f"  {kind}: {dict(found)}; {', '.join(f'{name} {count}' for name, count in classes[kind].most_common(4))}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
