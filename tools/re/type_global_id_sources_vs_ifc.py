#!/usr/bin/env python3
"""Which element each side's type GlobalId names, where rvt-rs's type
object for an element has another GlobalId than Revit's (#2299).

Revit derives an element's GlobalId from its UniqueId: the episode GUID with
its last four bytes XORed with the ElementId. A type object's GlobalId is its
original symbol's (RE-167), so it decodes the same way against the episode of
any element sharing its first twelve bytes: ElementId = last4(GlobalId) XOR
last4(element GlobalId) XOR element Tag.

For every element typed in both exports (by Tag) whose type GlobalId differs,
it prints the class, the element's Tag, each side's type Tag and the ElementId
each side's type GlobalId names, or `?` where no element of either export
shares its episode, and whether the two GlobalIds share an episode, with the
XOR of their last four bytes where they do (the XOR of the two ElementIds
they name). Measure passes IFC scorers no flag, so the rows always print. It counts the elements by class and by how rvt-rs's named
id relates to its own type Tag and to Revit's.

Needs IfcOpenShell.

Usage:

    python3 tools/re/type_global_id_sources_vs_ifc.py <rvt-rs.ifc> <revit.ifc>
"""

import collections
import sys

import ifcopenshell
import ifcopenshell.guid
import ifcopenshell.util.element


def raw(global_id):
    text = ifcopenshell.guid.expand(global_id).replace("-", "")
    return text[:24], int(text[24:], 16)


def instance_as_type(global_id):
    """The sub-element GlobalId Revit gives an instance that is its own type
    (index 2048, `InstanceAsType`): the element's GUID with 0x0800 XORed into
    bytes 10 and 11 (RE-167, `revit_global_ids::sub_element_global_id`)."""
    value = bytearray(bytes.fromhex(ifcopenshell.guid.expand(global_id).replace("-", "")))
    value[10] ^= 0x08
    value[11] ^= 0x00
    return ifcopenshell.guid.compress(value.hex())


def typed(model):
    out = {}
    for rel in model.by_type("IfcRelDefinesByType"):
        for element in rel.RelatedObjects:
            tag = getattr(element, "Tag", None)
            if tag:
                out[tag] = (element, rel.RelatingType)
    return out


def episodes(*models):
    """Episode prefix -> its last four bytes, from every occurrence whose Tag
    is an ElementId and whose GlobalId follows Revit's rule. Type objects are
    left out: a type whose episode no occurrence shares would seed its own
    entry and always decode to its own Tag."""
    out = {}
    for model in models:
        for element in model.by_type("IfcProduct"):
            tag = getattr(element, "Tag", None)
            if not tag or not str(tag).isdigit():
                continue
            prefix, last = raw(element.GlobalId)
            out.setdefault(prefix, last ^ int(tag))
    return out


def names(global_id, known):
    prefix, last = raw(global_id)
    if prefix not in known:
        return None
    return last ^ known[prefix]


def main():
    paths = [arg for arg in sys.argv[1:] if not arg.startswith("--")]
    if len(paths) != 2:
        sys.exit(__doc__)
    ours, revit = ifcopenshell.open(paths[0]), ifcopenshell.open(paths[1])
    known = episodes(ours, revit)
    mine, theirs = typed(ours), typed(revit)
    by_class = collections.Counter()
    by_kind = collections.Counter()
    rows = []
    agreeing = []
    for tag, (element, revit_type) in theirs.items():
        if tag not in mine:
            continue
        our_type = mine[tag][1]
        if our_type.GlobalId == revit_type.GlobalId:
            # The elements whose type GlobalId agrees, to set beside a probe's
            # per-element reading (#2299).
            agreeing.append((element.is_a(), tag, our_type.Tag))
            continue
        ours_names = names(our_type.GlobalId, known)
        revit_names = names(revit_type.GlobalId, known)
        if ours_names is None:
            kind = "rvt-rs's names no element we can decode"
        elif str(ours_names) == str(our_type.Tag):
            kind = "rvt-rs's names its own type Tag"
        elif revit_names is not None and ours_names == revit_names:
            kind = "both name one id (hash or entity differs)"
        else:
            kind = "rvt-rs's names another id than its type Tag"
        by_class[element.is_a()] += 1
        by_kind[kind] += 1
        (ours_prefix, ours_last), (revit_prefix, revit_last) = raw(our_type.GlobalId), raw(revit_type.GlobalId)
        shared = f"same episode, ids XOR {ours_last ^ revit_last}" if ours_prefix == revit_prefix else "other episodes"
        if instance_as_type(element.GlobalId) == revit_type.GlobalId:
            shared += ", Revit's is the element's own type GlobalId (InstanceAsType)"
        rows.append((element.is_a(), tag, our_type.Tag, ours_names, revit_type.Tag, revit_names, our_type.is_a(), revit_type.is_a(), shared))
    print(f"elements whose type GlobalId differs from Revit's: {sum(by_class.values())}")
    for cls, count in by_class.most_common():
        print(f"  {count:4d}  {cls}")
    print("by what rvt-rs's type GlobalId names:")
    for kind, count in by_kind.most_common():
        print(f"  {count:4d}  {kind}")
    # A type written more than once: the same type Tag on several type objects.
    def objects_by_tag(model):
        out = collections.defaultdict(set)
        for rel in model.by_type("IfcRelDefinesByType"):
            relating = rel.RelatingType
            tag = getattr(relating, "Tag", None)
            if tag:
                out[tag].add(relating.GlobalId)
        return out
    mine_objects, theirs_objects = objects_by_tag(ours), objects_by_tag(revit)
    involved = sorted({row[2] for row in rows} | {row[4] for row in rows}, key=str)
    print("type objects per type Tag among them (rvt-rs, Revit; elements whose type GlobalId differs):")
    for type_tag in involved:
        differing = sum(1 for row in rows if row[2] == type_tag)
        typed_both = sum(1 for tag, (_, t) in theirs.items() if t.Tag == type_tag and tag in mine)
        print(f"  {type_tag}: {len(mine_objects.get(type_tag, ()))}, {len(theirs_objects.get(type_tag, ()))}; {differing} of {typed_both}")
    print(f"of them, Revit's type GlobalId is the element's own InstanceAsType one: {sum(1 for row in rows if 'InstanceAsType' in row[-1])}")
    print("by whether the two GlobalIds share an episode:")
    for kind, count in collections.Counter(row[-1].split(",")[0] for row in rows).most_common():
        print(f"  {count:4d}  {kind}")
    for cls, tag, our_tag, our_id, their_tag, their_id, our_ent, their_ent, shared in sorted(rows, key=str):
        print(f"{cls} {tag}: rvt-rs {our_ent} Tag {our_tag} names {our_id if our_id is not None else '?'}"
              f" | Revit {their_ent} Tag {their_tag} names {their_id if their_id is not None else '?'} | {shared}")
    print_agreeing(agreeing)


def print_agreeing(agreeing):
    for cls, tag, type_tag in sorted(agreeing, key=str):
        print(f"agree {cls} {tag} type {type_tag}")


if __name__ == "__main__":
    main()
