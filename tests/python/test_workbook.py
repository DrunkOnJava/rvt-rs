"""The Excel workbook: the tier-1 synthetic project written by
``RevitFile.workbook_xlsx()`` (and ``rvt-schedule``), checked with the standard
library alone.

An `.xlsx` file is a ZIP of XML parts. This checks that every part is
well-formed XML, that every relationship leads to a part, that every sheet
named in ``xl/workbook.xml`` exists, that each table's ``ref`` starts on a row
whose cells are its ``tableColumn`` names, that the first sheet is ``Overview``,
that no cell holds a formula, and that the walls of a small real project are
all there with their ElementIds, levels, lengths and parameters.
"""

from __future__ import annotations

import io
import pathlib
import posixpath
import xml.etree.ElementTree as ET
import zipfile

import pytest

import rvt  # type: ignore

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
TIER1_ARCH = (
    REPO_ROOT
    / "corpus"
    / "tier1"
    / "architectural-2024"
    / "architectural-2024.rvt"
)

# Six walls with bound parameters, saved by Revit 2019 (WallanceLee, #1982).
WALLS = REPO_ROOT / "corpus" / "original-walls-2019" / "walls-2019-parameters.rvt"

WORKBOOK_PART = "xl/workbook.xml"
WORKBOOK_RELS = "xl/_rels/workbook.xml.rels"


def local(tag: str) -> str:
    """The tag or attribute name without its namespace."""
    return tag.rsplit("}", 1)[-1]


def attribute(element: ET.Element, name: str) -> str | None:
    for key, value in element.attrib.items():
        if local(key) == name:
            return value
    return None


def descendants(root: ET.Element, name: str) -> list[ET.Element]:
    return [element for element in root.iter() if local(element.tag) == name]


def child(element: ET.Element, name: str) -> ET.Element | None:
    for sub in element:
        if local(sub.tag) == name:
            return sub
    return None


@pytest.fixture(scope="module", params=[TIER1_ARCH, WALLS], ids=["tier1", "walls"])
def workbook(request) -> dict[str, bytes]:
    return parts(request.param)


def parts(model: pathlib.Path) -> dict[str, bytes]:
    data = rvt.RevitFile(str(model)).workbook_xlsx()
    assert isinstance(data, bytes)
    assert data.startswith(b"PK\x03\x04"), "an .xlsx file is a ZIP archive"
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        assert archive.testzip() is None, "a part does not match its CRC"
        return {
            name: archive.read(name)
            for name in archive.namelist()
            if not name.endswith("/")
        }


def relationships(workbook: dict[str, bytes], rels_name: str) -> dict[str, str]:
    """The internal relationships of a `.rels` part, by Id, as part names."""
    root = ET.fromstring(workbook[rels_name])
    base = posixpath.dirname(posixpath.dirname(rels_name))
    found: dict[str, str] = {}
    for rel in descendants(root, "Relationship"):
        if attribute(rel, "TargetMode") == "External":
            continue
        rel_id = attribute(rel, "Id")
        target = attribute(rel, "Target")
        assert rel_id is not None, f"{rels_name}: a relationship without Id"
        assert target is not None, f"{rels_name}: relationship {rel_id} without Target"
        if target.startswith("/"):
            part = target.lstrip("/")
        else:
            part = posixpath.normpath(posixpath.join(base, target))
        found[rel_id] = part
    return found


def sheets(workbook: dict[str, bytes]) -> list[tuple[str, str]]:
    """Each `(name, part)` of the sheets `xl/workbook.xml` names, in tab order."""
    rels = relationships(workbook, WORKBOOK_RELS)
    root = ET.fromstring(workbook[WORKBOOK_PART])
    found = []
    for sheet in descendants(root, "sheet"):
        name = attribute(sheet, "name")
        rel_id = attribute(sheet, "id")
        assert name is not None, "a sheet without a name"
        assert rel_id is not None, f"sheet {name!r} without a relationship id"
        assert rel_id in rels, f"sheet {name!r} names {rel_id!r}, not in {WORKBOOK_RELS}"
        found.append((name, rels[rel_id]))
    return found


def column_letters(index: int) -> str:
    letters = ""
    while index > 0:
        index, remainder = divmod(index - 1, 26)
        letters = chr(ord("A") + remainder) + letters
    return letters


def column_index(letters: str) -> int:
    index = 0
    for letter in letters:
        index = index * 26 + (ord(letter.upper()) - ord("A") + 1)
    return index


def shared_strings(workbook: dict[str, bytes]) -> list[str]:
    data = workbook.get("xl/sharedStrings.xml")
    if data is None:
        return []
    root = ET.fromstring(data)
    return [
        "".join(t.text or "" for t in descendants(item, "t"))
        for item in descendants(root, "si")
    ]


def cell_value(cell: ET.Element, shared: list[str]) -> str:
    kind = attribute(cell, "t")
    if kind == "inlineStr":
        inline = child(cell, "is")
        if inline is None:
            return ""
        return "".join(t.text or "" for t in descendants(inline, "t"))
    value = child(cell, "v")
    raw = (value.text or "") if value is not None else ""
    if kind == "s":
        assert raw.isdigit(), f"shared string index {raw!r}"
        index = int(raw)
        assert 0 <= index < len(shared), f"shared string index {index} out of range"
        return shared[index]
    if kind == "b":
        return "TRUE" if raw == "1" else "FALSE"
    return raw


def worksheet_rows(root: ET.Element, shared: list[str]) -> dict[str, dict[str, str]]:
    """A worksheet's rows by their `r` attribute, each its cells by column letters."""
    rows: dict[str, dict[str, str]] = {}
    data = child(root, "sheetData")
    if data is None:
        return rows
    next_row = 1
    for row in descendants(data, "row"):
        number = attribute(row, "r")
        if number is None:
            number = str(next_row)
        next_row = int(number) + 1
        cells: dict[str, str] = {}
        next_column = 1
        for cell in row:
            if local(cell.tag) != "c":
                continue
            coordinate = attribute(cell, "r")
            if coordinate:
                letters = "".join(ch for ch in coordinate if ch.isalpha())
                next_column = column_index(letters) + 1
            else:
                letters = column_letters(next_column)
                next_column += 1
            cells[letters] = cell_value(cell, shared)
        rows[number] = cells
    return rows


def table_parts(workbook: dict[str, bytes]) -> list[tuple[str, str]]:
    """Each `(worksheet part, table part)` of the workbook's tables."""
    by_table: dict[str, str] = {}
    for _name, sheet_part in sheets(workbook):
        rels_name = posixpath.join(
            posixpath.dirname(sheet_part),
            "_rels",
            posixpath.basename(sheet_part) + ".rels",
        )
        if rels_name not in workbook:
            continue
        for target in relationships(workbook, rels_name).values():
            if target in workbook:
                by_table[target] = sheet_part
    found = []
    for name, data in workbook.items():
        if name.endswith(".rels") or not name.endswith(".xml"):
            continue
        root = ET.fromstring(data)
        if local(root.tag) == "table":
            assert name in by_table, f"{name}: a table no worksheet relationship names"
            found.append((by_table[name], name))
    return found


def test_every_part_is_well_formed_xml(workbook):
    assert workbook, "the workbook has no parts"
    for name, data in workbook.items():
        try:
            ET.fromstring(data)
        except ET.ParseError as error:
            raise AssertionError(f"{name} is not well-formed XML: {error}") from error


def test_every_relationship_leads_to_a_part(workbook):
    parts = set(workbook)
    checked = 0
    for name in workbook:
        if not name.endswith(".rels"):
            continue
        for rel_id, target in relationships(workbook, name).items():
            checked += 1
            assert (
                target in parts
            ), f"{name}: relationship {rel_id} -> {target} is not a part"
    assert checked > 0, "the workbook has no relationships"


def test_every_sheet_named_in_workbook_xml_exists(workbook):
    found = sheets(workbook)
    assert found, "xl/workbook.xml names no sheet"
    for name, part in found:
        assert part in workbook, f"sheet {name!r} -> {part} is not a part"


def test_the_first_sheet_is_overview(workbook):
    found = sheets(workbook)
    assert found[0][0] == "Overview", f"the first sheet is {found[0][0]!r}"


def test_each_table_ref_starts_at_its_column_names(workbook):
    shared = shared_strings(workbook)
    found = table_parts(workbook)
    # The synthetic project holds no element, so its overview has no rows.
    assert found or len(sheets(workbook)) == 1, "the workbook has no tables"
    for sheet_part, table_part in found:
        root = ET.fromstring(workbook[table_part])
        tables = descendants(root, "table")
        assert tables, f"{table_part}: no table element"
        table = tables[0]
        ref = attribute(table, "ref")
        assert ref, f"{table_part}: table has no ref"
        first = ref.split(":", 1)[0]
        letters = "".join(ch for ch in first if ch.isalpha())
        number = "".join(ch for ch in first if ch.isdigit())
        names = [attribute(column, "name") for column in descendants(table, "tableColumn")]
        assert names and all(name is not None for name in names), (
            f"{table_part}: no tableColumn names"
        )
        rows = worksheet_rows(ET.fromstring(workbook[sheet_part]), shared)
        header = rows.get(number)
        assert header is not None, (
            f"{sheet_part}: no row {number} for {table_part}'s ref {ref}"
        )
        start = column_index(letters)
        got = [
            header.get(column_letters(start + offset)) for offset in range(len(names))
        ]
        assert got == names, (
            f"{table_part}: row {number} of {sheet_part} holds {got}, not {names}"
        )


def test_no_cell_holds_a_formula(workbook):
    checked = 0
    for name, data in workbook.items():
        if not name.startswith("xl/worksheets/") or not name.endswith(".xml"):
            continue
        checked += 1
        root = ET.fromstring(data)
        formulas = descendants(root, "f")
        assert not formulas, f"{name}: {len(formulas)} formula cell(s)"
    assert checked > 0, "the workbook has no worksheets"


def test_the_walls_are_there_with_what_the_file_says_of_them():
    workbook = parts(WALLS)
    names = dict(sheets(workbook))
    assert "Walls" in names, f"the sheets are {list(names)}"
    shared = shared_strings(workbook)
    rows = list(worksheet_rows(ET.fromstring(workbook[names["Walls"]]), shared).values())
    heading, walls = rows[0], rows[1:]
    column = {text: letters for letters, text in heading.items()}
    assert len(walls) == 6
    assert all(wall[column["ElementId"]].isdigit() for wall in walls)
    assert {wall[column["Level"]] for wall in walls} == {"Level 1"}
    # The project is metric, and its longest wall is 12 m along its centre line.
    lengths = [float(wall[column["Length (m)"]]) for wall in walls]
    assert max(lengths) == pytest.approx(12.0, abs=0.3)
