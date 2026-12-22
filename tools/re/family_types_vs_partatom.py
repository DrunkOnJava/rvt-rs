#!/usr/bin/env python3
"""Compare a family's types read from its records with its PartAtom table (#1189, RE-508).

Reads the JSON lines of `probe_1189_family_types FAMILY.rfa` (one file per
family) and, for each type the PartAtom stream lists, finds the type the
family's `FamilyTypeTable` holds under the same name (the lone unnamed type
for a family PartAtom lists one type of), then compares each parameter
PartAtom prints with the record's value of the parameter of the same name:

  - a length in mm or in feet and inches, an angle in degrees, a number:
    the record's value printed at PartAtom's precision;
  - a material or family type: the name the ElementId names;
  - a text: equal; a Yes/No: Yes for true.

Each parameter is counted as equal, different, not read (no record value
of that name: a built-in, whose slot no definition resolves) or not
compared (a unit this does not convert: electrical, thermal).

Usage: family_types_vs_partatom.py OUT.jsonl [OUT.jsonl ...]
"""
import json
import math
import re
import sys
from collections import Counter
from fractions import Fraction


def decimals(text):
    m = re.search(r"\.(\d+)", text)
    return len(m.group(1)) if m else 0


def feet_inches(text):
    m = re.fullmatch(r"(-?\d+)' - (\d+)(?: (\d+)/(\d+))?\"", text.strip())
    if not m:
        return None
    feet, inches = int(m.group(1)), Fraction(int(m.group(2)))
    if m.group(3):
        inches += Fraction(int(m.group(3)), int(m.group(4)))
    sign = -1 if text.strip().startswith("-") else 1
    return sign * (abs(feet) + inches / 12)


def type_label(text, family_and_type):
    """PartAtom writes a nested type `Family : Type`, and a type named as its
    family by the name alone."""
    family, sep, name = (family_and_type or "").partition(" : ")
    return family if sep and family == name else family_and_type


def compare(atom, rec):
    """'equal', 'different' or 'not compared', and why."""
    kind, units, text = atom["type_of_parameter"], atom["units"], atom["value"]
    value = rec["value"]
    if kind == "Length" and rec["si_value"] is not None:
        if units == "mm":
            got = rec["si_value"] * 1000
            want = float(text)
            ok = abs(got - want) <= 0.5 * 10 ** -decimals(text) + 1e-9
            return ("equal" if ok else "different"), f"{got:.4f} mm vs {text}"
        feet = feet_inches(text)
        if feet is not None:
            # Revit prints to the nearest 1/256 inch at most.
            ok = abs(float(value) - float(feet)) * 12 <= 1 / 512 + 1e-9
            return ("equal" if ok else "different"), f"{float(value):.5f} ft vs {text}"
    if kind == "Angle" and units == "°" and isinstance(value, (int, float)):
        got = math.degrees(value)
        want = float(text.rstrip("°"))
        ok = abs(got - want) <= 0.5 * 10 ** -decimals(text) + 1e-9
        return ("equal" if ok else "different"), f"{got:.4f} vs {text}"
    if kind == "Number" and isinstance(value, (int, float)) and not isinstance(value, bool):
        ok = abs(value - float(text)) <= 0.5 * 10 ** -decimals(text) + 1e-9
        return ("equal" if ok else "different"), f"{value} vs {text}"
    if kind == "Material" or (kind or "").startswith("Family type"):
        got = type_label(text, rec["target_name"])
        return ("equal" if got == text else "different"), f"{got!r} vs {text!r}"
    if kind == "Text":
        return ("equal" if value == text else "different"), f"{value!r} vs {text!r}"
    if kind == "Yes/No":
        got = "Yes" if value in (True, 1) else "No"
        return ("equal" if got == text else "different"), f"{value!r} vs {text!r}"
    return "not compared", f"{kind} {units}: {value!r} vs {text!r}"


def main(paths):
    total = Counter()
    for path in paths:
        records, atoms = [], []
        for line in open(path, encoding="utf-8"):
            d = json.loads(line)
            if d["kind"] == "table_type":
                records.append(d["type"])
            elif d["kind"] == "partatom":
                atoms.append(d["type"])
        if not atoms:
            continue
        tally = Counter()
        by_name = {t["name"]: t for t in records}
        lone = records[0] if len(records) == 1 and records[0]["name"] is None else None
        for atom in atoms:
            rec = by_name.get(atom["name"]) or (lone if len(atoms) == 1 else None)
            if rec is None:
                tally["type not read"] += 1
                print(f"{path}: type {atom['name']!r} not read")
                continue
            tally["types"] += 1
            values = {}
            for p in rec["parameters"]:
                values.setdefault(p["name"], p)
            for parameter in atom["parameters"]:
                name = parameter["display_name"] or parameter["name"]
                got = values.get(name) or values.get(parameter["name"])
                if got is None:
                    outcome, why = "not read", f"{parameter['kind']} {parameter['type_of_parameter']}"
                else:
                    outcome, why = compare(parameter, got)
                tally[outcome] += 1
                if outcome == "different":
                    print(f"{path}: {atom['name']!r} {name}: {why}")
        print(path, dict(tally))
        total += tally
    print("total", dict(total))


if __name__ == "__main__":
    main(sys.argv[1:])
