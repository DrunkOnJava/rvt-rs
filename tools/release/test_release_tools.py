#!/usr/bin/env python3
"""Failure-first tests of the release tooling: what bump_version.py and changelog.py must not let through (#1886).

The pure parts are tested as functions (a date, the citation rewrite, which local actions a workflow names, which
items a changelog has released). `--release-workflows-from` is tested end to end in tests/tools/test_release_bump.py.
"""
import importlib.util
import pathlib
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sys.path.insert(0, str(ROOT / "tools" / "ci"))
import release_preflight as preflight  # noqa: E402
import test_release_preflight as fixtures  # noqa: E402

bump = load("bump_version", "tools/release/bump_version.py")
changelog = load("changelog_tool", "tools/release/changelog.py")

V = fixtures.V
NEW = "0.16.1"


class Date(unittest.TestCase):
    def test_a_date_is_a_calendar_date_not_only_the_shape_of_one(self):
        for text in ("2026-13-45", "2026-02-30", "2026-00-10", "2026-11-00", "2026-04-31", "2025-02-29", "0000-01-01"):
            self.assertFalse(bump.valid_date(text), text)

    def test_a_date_of_another_shape_is_refused(self):
        for text in ("2026-2-3", "26-11-13", "2026/11/13", "2026-11-13\n", " 2026-11-13", "20261113", "2026-W46-5",
                     "", "today", "٢٠٢٦-١١-١٣"):
            self.assertFalse(bump.valid_date(text), repr(text))

    def test_a_real_date_passes(self):
        for text in ("2026-11-13", "2024-02-29", "2026-12-31", "2026-01-01"):
            self.assertTrue(bump.valid_date(text), text)


class Citation(unittest.TestCase):
    def moved(self, text):
        return bump.bump_citation(text, preflight, V, NEW, "2026-11-13")

    def test_every_form_the_preflight_reads_is_one_the_bump_rewrites(self):
        for line in (f"version: {V}", f'version: "{V}"', f"version: {V}  # the release", f"version:\t{V}",
                     f'version: "{V}" # quoted and commented'):
            text = f'cff-version: 1.2.0\n{line}\ndate-released: "2026-11-05"\n'
            self.assertEqual(preflight.check_versions({**fixtures.tree(), "CITATION.cff": text}, V)[1], [], line)
            moved = self.moved(text)
            self.assertEqual(preflight.CITATION_VERSION.findall(moved), [NEW], line)
            self.assertIn('date-released: "2026-11-13"', moved, line)

    def test_a_date_written_in_the_forms_yaml_allows_is_moved_too(self):
        for line in ("date-released: 2026-11-05", 'date-released: "2026-11-05"', "date-released: 2026-11-05  # when"):
            moved = self.moved(f"version: {V}\n{line}\n")
            self.assertEqual(moved, f'version: {NEW}\ndate-released: "2026-11-13"\n', line)

    def test_a_citation_the_bump_cannot_follow_stops_it_and_never_writes_half(self):
        for text in (f"version: 0.15.0\ndate-released: \"2026-11-05\"\n",  # not the version being moved
                     f'version: {V}\nversion: {V}\ndate-released: "2026-11-05"\n',  # two top-level lines
                     f"references:\n  - version: {V}\ndate-released: \"2026-11-05\"\n",  # only a nested one
                     f"version: {V}\n"):  # no date line
            with self.assertRaises(SystemExit, msg=text):
                self.moved(text)

    def test_a_nested_version_is_left_alone(self):
        moved = self.moved(f'version: {V}\nreferences:\n  - version: 9.9.9\ndate-released: "2026-11-05"\n')
        self.assertIn("  - version: 9.9.9\n", moved)
        self.assertTrue(moved.startswith(f"version: {NEW}\n"))


class Workflows(unittest.TestCase):
    def test_a_local_action_is_found_in_either_form_and_once(self):
        text = """\
jobs:
  a:
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
      - name: Rust
        uses: $/.github/actions/setup-rust
      - uses: ./.github/actions/wait-for-check # waits
      - name: Again
        uses: $/.github/actions/setup-rust
        with:
          x: 1
      # uses: $/.github/actions/commented-out
      - run: echo "uses: ./.github/actions/in-a-string"
      - uses: $/.github/actions/fetch-corpus
"""
        self.assertEqual(
            bump.local_actions(text),
            [".github/actions/setup-rust", ".github/actions/wait-for-check", ".github/actions/fetch-corpus"],
        )

    def test_a_remote_action_or_none_is_not_a_local_one(self):
        self.assertEqual(bump.local_actions("steps:\n  - uses: actions/cache@abc\n  - run: ls\n"), [])
        self.assertEqual(bump.local_actions(""), [])


class Changelog(unittest.TestCase):
    ITEM = "- **A fix (#1).** Said once."
    OTHER = "- **Another fix (#2).** Said once."

    def released(self, text):
        return changelog.released_items_of(text)

    def test_unreleased_first_gives_the_sections_below_it(self):
        text = f"# Changelog\n\n## [Unreleased]\n\n### Fixed\n\n{self.OTHER}\n\n## [0.2.0] - x\n\n### Fixed\n\n{self.ITEM}\n"
        self.assertEqual(self.released(text), {self.ITEM})

    def test_unreleased_last_still_gives_the_released_sections_above_it(self):
        # It was read as "the section above the released ones": last, it checked nothing and every item passed.
        text = f"# Changelog\n\n## [0.2.0] - x\n\n### Fixed\n\n{self.ITEM}\n\n## [Unreleased]\n\n### Fixed\n\n{self.OTHER}\n"
        self.assertEqual(self.released(text), {self.ITEM})

    def test_unreleased_in_the_middle_gives_both_sides(self):
        text = f"## [0.3.0] - x\n\n{self.ITEM}\n\n## [Unreleased]\n\n{self.OTHER}\n\n## [0.2.0] - y\n\n- **Old (#0).** Old.\n"
        self.assertEqual(self.released(text), {self.ITEM, "- **Old (#0).** Old."})

    def test_no_unreleased_section_means_every_section_is_released(self):
        self.assertEqual(self.released(f"# Changelog\n\n## [0.2.0] - x\n\n{self.ITEM}\n"), {self.ITEM})

    def test_only_unreleased_releases_nothing(self):
        self.assertEqual(self.released(f"# Changelog\n\n## [Unreleased]\n\n{self.ITEM}\n"), set())
        self.assertEqual(self.released(""), set())
        self.assertEqual(self.released(f"{self.ITEM}\n"), set())

if __name__ == "__main__":
    unittest.main()
