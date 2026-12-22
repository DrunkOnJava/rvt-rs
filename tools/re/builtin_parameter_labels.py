#!/usr/bin/env python3
"""Name built-in parameter ids by pairing them with Revit's own property sets (RE-515, #1962).

A built-in parameter's saved value carries its negative id and no name: the
file holds no definition for it (RE-207 §7). Revit's IFC export with "Export
Revit property sets" writes an element's visible parameters by name, one set
per parameter group (RE-210 §2): the instance's on the product whose Tag is
the element's id, the type's on the type object whose Tag is the type's id
(or on the product, in sets named with "(Type)", where the type has no type
object).

This reads, for each model, the built-in values
`probe_re515_builtin_parameter_values` prints and Revit's export, and pairs
each value with the properties of the record it was read from (the element,
or its type) that hold the same value:

- a Double against a length, area or volume (feet to metres to the power 1,
  2 or 3), an angle (radians) or a plain number;
- an Integer against an IfcInteger, or 0 and 1 against an IfcBoolean;
- a String against a non-empty text, label or identifier;
- an ElementId against the label of the material or family type it names
  (`<family> : <type>`, or the type's name), as Revit writes it.

For each id, every (set, property) a value matched is a candidate. A
candidate is contradicted where the record holds both the id and the
property, and the values differ. An id is named when one candidate has the
most matches less contradictions, at least `MIN_MATCHES` matches, at most
`MAX_CONTRADICTED` of its pairings contradicted, and at least one record
where it matched and the runner-up did not: values that are equal on every
record (two Yes/No parameters always off) cannot tell their names apart and
are left unnamed, and so are two ids named alike from the same records,
whose values agree on each of them. Revit writes only the parameters an
element shows, and a category can hide one (a curtain wall shows no Base
Extension Distance), so each id named also lists the IFC classes of the
elements it matched on and that Revit's export shows it on, for at least
`MIN_SHOWN` of their records that hold a value. Its group is the set it was matched in (without "(Type)"),
and its kind is the measure that matched (length, area, volume, angle,
number, integer, boolean, text or element).

With the lines of `probe_re515_builtin_parameter_values --slots`, each of a
family slot's four fields is paired on its own, as `<id>/<field>`: the field
named is the one Revit's export shows.

Usage:
    probe_re515_builtin_parameter_values MODEL.rvt > MODEL.builtins.jsonl
    python3 tools/re/builtin_parameter_labels.py OUT.json \\
        MODEL_A.builtins.jsonl REVIT_A.ifc [MODEL_B.builtins.jsonl REVIT_B.ifc ...]

OUT.json gets every id's candidates with their counts and the models they
came from, and the ids named; a summary is printed. With `--rust` before
OUT.json, the ids named are also printed as the rows of
`src/research/builtin_parameter_names.rs`'s `NAMES`: give it both the
values' and the slots' lines of each model (one file each, or both in one).
With `--table`, each id the reader names is printed with the records it matched and
was contradicted on, on the R2025 models and on the Snowdon ones apart (an
export whose file name starts with "Snowdon"), counting only the values
the reader names (the probe's "name"). An id in `LEFT_OUT` is not
named, whatever the rules give.

Needs IfcOpenShell (the version tools/ci/requirements-ifc.txt pins).
"""

import collections
import json
import math
import os
import sys

import ifcopenshell
import ifcopenshell.util.unit

FOOT = 0.3048
MIN_MATCHES = 2
# A class is listed for a name only where Revit's export shows the property
# on this share of the class's records that hold a value.
MIN_SHOWN = 0.9
# A name matched on one value alone (a length always 0) may be a coincidence.
MIN_DISTINCT = 2
MAX_CONTRADICTED = 0.05
RELATIVE = 1e-6
ABSOLUTE = 1e-9
TYPE_SUFFIX = "(Type)"
# Ids that pass the rules above and are still left out, with why: Revit's
# export shows another value than the one read on some elements, which the
# pairing of one record at a time does not see (RE-515 §6).
LEFT_OUT = {
    # Revit writes the height a wall attached to a level reaches, not the
    # height saved (5 walls), and differs on 2 unconnected walls.
    -1001101: "Revit's export differs on 7 walls of Snowdon Architectural",
    # Revit writes none on the 18 walls it exports as curtain panels
    # (IfcPlate), which rvt-rs writes as curtain walls.
    -1001109: "Revit's export has none on 18 walls of Snowdon Architectural",
    -1140040: "Revit's export differs on 4 lighting fixtures of Snowdon Architectural",
}


def group_of(model_name):
    """Which models a count is from: the Snowdon ones (local only) or the rest."""
    return "snowdon" if model_name.startswith("Snowdon") else "r2025"
POWERS = {
    "IfcLengthMeasure": 1,
    "IfcPositiveLengthMeasure": 1,
    "IfcNonNegativeLengthMeasure": 1,
    "IfcAreaMeasure": 2,
    "IfcVolumeMeasure": 3,
}
KINDS = {1: "length", 2: "area", 3: "volume"}
NUMBERS = {"IfcReal", "IfcNumericMeasure", "IfcRatioMeasure", "IfcPositiveRatioMeasure",
           "IfcNormalisedRatioMeasure", "IfcCountMeasure"}
TEXTS = {"IfcText", "IfcLabel", "IfcIdentifier"}


def own_set(name):
    return not (name.startswith("Pset_") or name.startswith("Qto_") or name.startswith("Rvt"))


def close(a, b):
    return abs(a - b) <= max(ABSOLUTE, RELATIVE * max(abs(a), abs(b)))


def revit_sets(path):
    """Tag -> {"own": {(set, name): (value, IFC type)}, "type_suffixed": {...}}.

    Lengths, areas and volumes are in metres, angles in radians. Products of
    one Tag are taken together; openings, which share their door's or
    window's Tag, are left out.
    """
    model = ifcopenshell.open(path)
    scale = ifcopenshell.util.unit.calculate_unit_scale(model)
    angle = ifcopenshell.util.unit.calculate_unit_scale(model, "PLANEANGLEUNIT")

    def add(out, psets):
        for pset in psets:
            if pset is None or not pset.is_a("IfcPropertySet") or not own_set(pset.Name or ""):
                continue
            name = pset.Name
            target = out["own"]
            if name.endswith(TYPE_SUFFIX):
                name, target = name[: -len(TYPE_SUFFIX)], out["type_suffixed"]
            for prop in pset.HasProperties or ():
                if not prop.is_a("IfcPropertySingleValue") or prop.NominalValue is None:
                    continue
                value, kind = prop.NominalValue.wrappedValue, prop.NominalValue.is_a()
                if kind in POWERS and isinstance(value, (int, float)):
                    value = value * scale ** POWERS[kind]
                elif kind == "IfcPlaneAngleMeasure" and isinstance(value, (int, float)):
                    value = value * angle
                target[(name, prop.Name)] = (value, kind)

    by_tag = collections.defaultdict(lambda: {"own": {}, "type_suffixed": {}, "classes": set()})
    for product in model.by_type("IfcObject"):
        if product.is_a("IfcOpeningElement") or not getattr(product, "Tag", None):
            continue
        psets = [
            rel.RelatingPropertyDefinition
            for rel in getattr(product, "IsDefinedBy", ()) or ()
            if rel.is_a("IfcRelDefinesByProperties")
        ]
        add(by_tag[product.Tag], psets)
        by_tag[product.Tag]["classes"].add(product.is_a())
    for type_object in model.by_type("IfcTypeObject"):
        if getattr(type_object, "Tag", None):
            add(by_tag[type_object.Tag], type_object.HasPropertySets or ())
            # A type object's elements' class: IfcWindowType's is IfcWindow.
            by_tag[type_object.Tag]["classes"].add(type_object.is_a().removesuffix("Type"))
    return by_tag


def matches(entry, value, kind):
    """The kind an entry's value matches Revit's (value, IFC type) as, or None."""
    storage, ours = entry["storage_type"], entry["value"]
    if storage == "Double" and isinstance(ours, (int, float)) and isinstance(value, (int, float)):
        if kind in POWERS:
            power = POWERS[kind]
            if close(ours * FOOT**power, value):
                return KINDS[power]
            # Revit 2025's export writes some type lengths divided by 304.8
            # squared (a window type's sill height, its nested families'
            # sizes: RE-210 §9).
            if power == 1 and close(ours * FOOT / 304.8**2, value):
                return KINDS[power]
            return None
        if kind == "IfcPlaneAngleMeasure":
            return "angle" if close(ours, value) else None
        if kind in NUMBERS:
            return "number" if close(ours, value) else None
        return None
    if storage == "Integer" and isinstance(ours, (int, bool)):
        if kind == "IfcBoolean" and int(ours) in (0, 1):
            return "boolean" if bool(int(ours)) == bool(value) else None
        if kind == "IfcInteger" and not isinstance(value, bool):
            return "integer" if int(ours) == value else None
        return None
    if storage == "String" and isinstance(ours, str) and ours and kind in TEXTS:
        return "text" if ours == value else None
    if storage == "ElementId" and kind in TEXTS and entry.get("target_name"):
        name, family = entry["target_name"], entry.get("target_family")
        labels = {name}
        if family:
            labels.add(f"{family} : {name}")
            labels.add(f"{family}: {name}")
        return "element" if value in labels else None
    return None


def comparable(entry, kind):
    """Whether Revit's property of IFC type `kind` could hold the entry's value."""
    storage = entry["storage_type"]
    if storage == "Double":
        return kind in POWERS or kind == "IfcPlaneAngleMeasure" or kind in NUMBERS
    if storage == "Integer":
        return kind in ("IfcBoolean", "IfcInteger")
    if storage == "String":
        return kind in TEXTS and isinstance(entry["value"], str) and entry["value"] != ""
    if storage == "ElementId":
        return kind in TEXTS and bool(entry.get("target_name"))
    return False


def rank(observations):
    """(set, name) -> counts over `observations`, best first."""
    observations = list(observations)
    candidates = collections.defaultdict(lambda: {
        "match": 0, "contra": 0, "kinds": collections.Counter(), "models": set(), "records": set(),
        "ifc_classes": set(), "values": set(), "by_model": collections.Counter()})
    for model_name, record, ifc_classes, value, outcomes in observations:
        for prop, hit in outcomes.items():
            c = candidates[prop]
            if hit:
                c["match"] += 1
                c["kinds"][hit] += 1
                c["models"].add(model_name)
                c["records"].add((model_name, record))
                c["ifc_classes"].update(ifc_classes)
                c["values"].add(json.dumps(value, sort_keys=True))
                c["by_model"][(model_name, "match")] += 1
            else:
                c["contra"] += 1
                c["by_model"][(model_name, "contra")] += 1
    # Where Revit's export holds the element (or type) but not the property:
    # by IFC class, the records that held a value, and those that showed it.
    for prop, c in candidates.items():
        c["held"] = collections.Counter()
        c["shown"] = collections.Counter()
    for model_name, record, ifc_classes, value, outcomes in observations:
        for prop, c in candidates.items():
            for ifc_class in ifc_classes:
                c["held"][ifc_class] += 1
                if prop in outcomes:
                    c["shown"][ifc_class] += 1
    for c in candidates.values():
        c["ifc_classes"] = {
            k for k in c["ifc_classes"] if c["shown"][k] >= MIN_SHOWN * c["held"][k]
        }
    return sorted(
        ((prop, c) for prop, c in candidates.items() if c["match"]),
        key=lambda item: (item[1]["match"] - item[1]["contra"], item[1]["match"]),
        reverse=True,
    )


def verdict(ranked):
    """Why the best candidate of `ranked` does not name its id, or None."""
    if not ranked:
        return "no property holds its value"
    best = ranked[0][1]
    share = best["contra"] / (best["match"] + best["contra"])
    if best["match"] < MIN_MATCHES:
        return "too few matches"
    text = set(best["kinds"]) <= {"text", "element"}
    if not text and len(best["values"]) < MIN_DISTINCT:
        return "one value only"
    if share > MAX_CONTRADICTED:
        return "contradicted"
    if len(ranked) > 1:
        runner = ranked[1][1]
        if (runner["match"] - runner["contra"], runner["match"]) == (
                best["match"] - best["contra"], best["match"]):
            return "tied"
        if not (best["records"] - runner["records"]):
            return "not told apart from the runner-up"
    return None


def main():
    flags = {a for a in sys.argv[1:] if a in ("--rust", "--table")}
    args = [a for a in sys.argv[1:] if a not in flags]
    if len(args) < 3 or len(args) % 2 != 1:
        sys.exit(__doc__)
    rust, table = "--rust" in flags, "--table" in flags
    out_path, pairs = args[0], args[1:]
    # id -> [(model, record, element class, {(set, name): matched kind or None})]
    observations = collections.defaultdict(list)
    reader_named = collections.defaultdict(list)
    reader_name_of = collections.defaultdict(collections.Counter)
    seen = collections.Counter()
    storage_of = collections.defaultdict(collections.Counter)
    classes_of = collections.defaultdict(collections.Counter)
    for jsonl, ifc in zip(pairs[0::2], pairs[1::2]):
        model_name = os.path.basename(ifc)
        sets = revit_sets(ifc)
        done = set()
        with open(jsonl) as lines:
            for line in lines:
                entry = json.loads(line)
                record = str(entry["source_element_id"])
                # A family slot's field (`--slots`) is paired on its own.
                pid = entry["parameter_id"]
                if entry.get("slot"):
                    pid = f"{pid}/{entry['slot']}"
                key = (record, pid)
                # A type's value is listed once for each of its elements.
                if key in done:
                    continue
                done.add(key)
                seen[pid] += 1
                storage_of[pid][entry["storage_type"]] += 1
                classes_of[pid][entry["class"] or entry["source_class"]] += 1
                found = sets.get(record)
                props = {}
                if found:
                    props = dict(found["own"])
                if entry["level"] == "type" and not (found and found["own"]):
                    element = sets.get(str(entry["id"]))
                    if element:
                        props = dict(element["type_suffixed"])
                if not props:
                    continue
                outcomes = {
                    prop: matches(entry, value, kind)
                    for prop, (value, kind) in props.items()
                    if comparable(entry, kind)
                }
                # The IFC class of the element the value is listed for (a
                # type's value: the class of its element).
                element = sets.get(str(entry["id"]))
                ifc_classes = frozenset(element["classes"]) if element else frozenset()
                observations[pid].append(
                    (model_name, record, entry["class"] or entry["source_class"], ifc_classes,
                     entry["value"], outcomes))
                # Whether the reader names the value (RE-515 §3 leaves some
                # unnamed by the element's other fields); a line with no
                # "name" counts as named.
                reader_named[pid].append(entry.get("name", True) is not None)
                if entry.get("name"):
                    reader_name_of[pid][entry["name"]] += 1

    named = {}
    winners = {}
    report = {}
    reasons = collections.Counter()
    for pid in sorted(seen, key=str):
        observed = observations[pid]
        ranked = rank((m, r, k, v, o) for m, r, _, k, v, o in observed)
        rows = [
            {"set": prop[0], "name": prop[1], "matches": c["match"], "contradicted": c["contra"],
             "kinds": dict(c["kinds"]), "models": sorted(c["models"])}
            for prop, c in ranked[:5]
        ]
        reason = "no record of it in Revit's export" if not observed else verdict(ranked)
        # Revit can name one id differently by category (a level is "Level"
        # on most elements and "Base Level" on some): each element class that
        # names it on its own must name it alike.
        by_class = {}
        if reason is None:
            for cls in sorted({c for _, _, c, _, _, _ in observed}):
                ranked_class = rank((m, r, k, v, o) for m, r, c, k, v, o in observed if c == cls)
                if verdict(ranked_class) is None:
                    by_class[cls] = ranked_class[0][0]
            if len(set(by_class.values()) | {ranked[0][0]}) > 1:
                reason = "named differently by element class"
        if reason is None:
            prop, best = ranked[0]
            winners[pid] = (prop, frozenset(best["records"]))
            named[pid] = {
                "name": prop[1],
                "group": prop[0],
                "kind": best["kinds"].most_common(1)[0][0],
                "matches": best["match"],
                "contradicted": best["contra"],
                "models": sorted(best["models"]),
                "ifc_classes": sorted(best["ifc_classes"]),
                "by_group": {
                    group: {
                        "matches": sum(n for (m, k), n in best["by_model"].items()
                                       if k == "match" and group_of(m) == group),
                        "contradicted": sum(n for (m, k), n in best["by_model"].items()
                                            if k == "contra" and group_of(m) == group),
                    }
                    for group in ("r2025", "snowdon")
                },
            }
        reasons[reason or "named"] += 1
        report[str(pid)] = {
            "records": seen[pid],
            "records_in_export": len(observed),
            "storage_types": dict(storage_of[pid]),
            "classes": dict(classes_of[pid].most_common(8)),
            "outcome": reason or "named",
            "candidates": rows,
            "by_class": {cls: list(prop) for cls, prop in by_class.items()},
        }

    # Two ids named alike from the same records hold the same value on each
    # of them: which of the two Revit shows under that name is not told by
    # the export, so neither is named.
    by_evidence = collections.defaultdict(list)
    for pid, (prop, records) in winners.items():
        by_evidence[(prop, records)].append(pid)
    for pids in by_evidence.values():
        if len(pids) < 2:
            continue
        for pid in pids:
            del named[pid]
            others = sorted(p for p in pids if p != pid)
            report[str(pid)]["outcome"] = f"same values as {others} on every record"
            reasons["named"] -= 1
            reasons["same values as another id"] += 1

    # A family slot holds its value in one field: where two fields of one
    # slot are named, the slot is not.
    by_slot = collections.defaultdict(list)
    for pid in named:
        if isinstance(pid, str):
            by_slot[pid.split("/")[0]].append(pid)
    for pids in by_slot.values():
        if len(pids) < 2:
            continue
        for pid in pids:
            del named[pid]
            report[str(pid)]["outcome"] = f"another field of the slot named too: {sorted(pids)}"
            reasons["named"] -= 1
            reasons["another field of the slot named too"] += 1

    for pid in list(named):
        reason = LEFT_OUT.get(int(str(pid).partition("/")[0]))
        if reason:
            del named[pid]
            report[str(pid)]["outcome"] = f"left out: {reason}"
            reasons["named"] -= 1
            reasons["left out"] += 1

    with open(out_path, "w") as out:
        json.dump({"named": {str(k): v for k, v in named.items()}, "ids": report}, out, indent=1,
                  sort_keys=True)
    print(f"built-in ids read: {len(seen)}")
    for reason, n in reasons.most_common():
        print(f"  {reason}: {n}")
    names = collections.defaultdict(list)
    for pid, row in named.items():
        names[(row["group"], row["name"])].append(pid)
    shared = {k: v for k, v in names.items() if len(v) > 1}
    print(f"names given to more than one id: {len(shared)}")
    for (group, name), pids in sorted(shared.items()):
        print(f"  {group} / {name}: {sorted(pids, key=str)}")
    if table:
        # Per id, as one row of `NAMES` merges a value and a slot field: the
        # records matched and contradicted on the R2025 models and on Snowdon.
        # Every id the reader names (the probe's "name", from `NAMES`),
        # counted against the property of that name it matched most, on the
        # values the reader names only: the export writes no other. A value
        # and a slot field of one id are counted together.
        merged = collections.defaultdict(lambda: {"r2025": [0, 0], "snowdon": [0, 0], "names": set()})
        for pid, names in reader_name_of.items():
            number = int(str(pid).partition("/")[0])
            name = names.most_common(1)[0][0]
            props = collections.Counter()
            for (_, _, _, _, _, outcomes), is_named in zip(observations[pid], reader_named[pid]):
                for prop, hit in outcomes.items():
                    if is_named and prop[1] == name and hit:
                        props[prop] += 1
            if not props:
                continue
            prop = props.most_common(1)[0][0]
            m = merged[number]
            m["names"].add(name)
            for (model_name, _, _, _, _, outcomes), is_named in zip(observations[pid],
                                                                    reader_named[pid]):
                if not is_named or prop not in outcomes:
                    continue
                m[group_of(model_name)][0 if outcomes[prop] else 1] += 1
        print("| id | name | R2025 matched | R2025 contradicted | Snowdon matched | Snowdon contradicted |")
        print("|---|---|---:|---:|---:|---:|")
        for number in sorted(merged, reverse=True):
            m = merged[number]
            print(f"| −{-number} | {' / '.join(sorted(m['names']))} | {m['r2025'][0]:,} | "
                  f"{m['r2025'][1]:,} | {m['snowdon'][0]:,} | {m['snowdon'][1]:,} |")
    if rust:
        # One row per id: a value read and a slot field of one id must agree
        # on the name; the slot field, where one was named, is kept.
        rows = collections.defaultdict(list)
        for pid, row in named.items():
            number, _, field = str(pid).partition("/")
            rows[int(number)].append((field or None, row))
        for pid in sorted(rows, reverse=True):
            found = rows[pid]
            if len({(row["name"], row["group"], row["kind"]) for _, row in found}) > 1:
                print(f"    // {pid}: named differently as a value and as a slot field: "
                      f"{[(field, row['name']) for field, row in found]}")
                continue
            row = found[0][1]
            field = next((field for field, _ in found if field), None)
            models = {m for _, r in found for m in r["models"]}
            local = all(m.startswith("Snowdon") for m in models)
            classes = sorted({c for _, r in found for c in r["ifc_classes"]})
            classes = ", ".join(json.dumps(c) for c in classes)
            field = f'Some("{field}")' if field else "None"
            print(f"    ({pid}, {json.dumps(row['name'])}, {json.dumps(row['group'])}, "
                  f"Kind::{row['kind'].capitalize()}, {field}, {'true' if local else 'false'}, "
                  f"&[{classes}]),")


if __name__ == "__main__":
    main()
