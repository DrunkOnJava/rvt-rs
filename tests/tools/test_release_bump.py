#!/usr/bin/env python3
"""End to end: `tools/release/bump_version.py --release-workflows-from` and its refusals, run as a script (#1886).

The real script runs on a scratch git repository whose version files are the preflight tests' tree, with a branch
no one has put on main, a workflow that names the actions in either form, and a hotfix worktree to copy them into.
Moved from tools/release/test_release_tools.py on 2026-12-01: these run a process on files, so they are end-to-end
checks, not unit tests, and the unit-test freeze does not count them. Run: python3 tests/tools/test_release_bump.py
"""
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "ci"))
import test_release_preflight as fixtures  # noqa: E402

V = fixtures.V
NEW = "0.16.1"


def run(args, cwd, check=True):
    done = subprocess.run(args, cwd=cwd, capture_output=True, text=True)
    if check and done.returncode != 0:
        raise AssertionError(f"{args} failed: {done.stdout}{done.stderr}")
    return done


def git(repo, *args, check=True):
    return run(["git", "-c", "user.name=release-test", "-c", "user.email=release-test@example.invalid",
                "-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", *args], repo, check)


WORKFLOW = """\
name: {name}
on: workflow_dispatch
jobs:
  job:
    runs-on: ubuntu-24.04
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
{uses}
"""


class CopyWorkflows(unittest.TestCase):
    """`bump_version.py --release-workflows-from`, run as a script on a scratch repository."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.repo = pathlib.Path(self.tmp.name) / "repo"
        self.repo.mkdir()
        files = dict(fixtures.at_version(V))
        # The viewer's package.json as npm writes it: indented, the version not the last key.
        files["viewer/package.json"] = json.dumps({"name": "viewer", "version": V, "private": True}, indent=2) + "\n"
        files[".github/workflows/publish.yml"] = WORKFLOW.format(
            name="publish",
            uses="      - uses: $/.github/actions/wait-for-check\n      - uses: $/.github/actions/fetch-corpus\n"
            "      - uses: $/.github/actions/setup-rust\n",
        )
        files[".github/workflows/release-binaries.yml"] = WORKFLOW.format(
            name="binaries", uses="      - uses: ./.github/actions/setup-rust\n      - uses: $/.github/actions/wasm-tools\n"
        )
        for action, names in {"wait-for-check": ("action.yml", "wait.sh"), "fetch-corpus": ("action.yml",),
                              "setup-rust": ("action.yml",), "wasm-tools": ("action.yml",),
                              "fetch-re1": ("action.yml",)}.items():
            for name in names:
                files[f".github/actions/{action}/{name}"] = f"# main's {action}/{name}\n"
        files["tools/ci/release_preflight.py"] = (ROOT / "tools/ci/release_preflight.py").read_text()
        for path, text in files.items():
            target = self.repo / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)
        git(self.repo, "init", "-q", "-b", "main")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "main")
        self.main = git(self.repo, "rev-parse", "HEAD").stdout.strip()
        git(self.repo, "update-ref", "refs/remotes/origin/main", self.main)
        # A branch no one put on main, whose publish.yml is another file.
        git(self.repo, "checkout", "-q", "-b", "feature")
        (self.repo / ".github/workflows/publish.yml").write_text("name: not main's\n")
        git(self.repo, "commit", "-q", "-am", "feature")
        self.feature = git(self.repo, "rev-parse", "HEAD").stdout.strip()
        # The hotfix checkout: main's tree, the workflows older than main's.
        git(self.repo, "checkout", "-q", "-b", "hotfix/v0.16.1", self.main)
        for path in (".github/workflows/publish.yml", ".github/workflows/release-binaries.yml",
                     ".github/actions/wait-for-check/action.yml", ".github/actions/wait-for-check/wait.sh"):
            (self.repo / path).write_text("# the old one\n")
        for path in (".github/actions/fetch-corpus", ".github/actions/setup-rust", ".github/actions/wasm-tools",
                     ".github/actions/fetch-re1"):
            for file in (self.repo / path).glob("*"):
                file.unlink()
            (self.repo / path).rmdir()
        (self.repo / "tools/ci/release_preflight.py").write_text("# the old preflight\n")
        git(self.repo, "commit", "-q", "-am", "the hotfix branch, cut from an old tag")

    def bump(self, *extra, check=False):
        return run([sys.executable, str(ROOT / "tools/release/bump_version.py"), NEW, "--root", str(self.repo), *extra],
                   self.repo, check)

    def test_a_ref_that_main_does_not_hold_is_refused_and_nothing_is_copied(self):
        for ref in ("feature", self.feature, "hotfix/v0.16.1", "no-such-ref"):
            done = self.bump("--release-workflows-from", ref)
            self.assertNotEqual(done.returncode, 0, ref)
            self.assertTrue("is not on origin/main" in done.stderr or "is not a commit" in done.stderr, done.stderr)
            # Refused before the version files were touched, too.
            self.assertEqual((self.repo / ".github/workflows/publish.yml").read_text(), "# the old one\n", ref)
            self.assertIn(f"version: {V}", (self.repo / "CITATION.cff").read_text(), ref)

    def test_a_main_that_lacks_a_file_to_copy_is_refused_with_nothing_written(self):
        # Each lack is met after the files read before it (the two workflows, for the action), which a script that
        # wrote as it read had already replaced, along with the version files.
        for lacking in (".github/actions/wasm-tools", ".github/workflows/release-binaries.yml"):
            git(self.repo, "checkout", "-q", "-f", "-B", "lacking", self.main)
            git(self.repo, "rm", "-q", "-r", lacking)
            git(self.repo, "commit", "-q", "-m", f"main without {lacking}")
            main = git(self.repo, "rev-parse", "HEAD").stdout.strip()
            git(self.repo, "update-ref", "refs/remotes/origin/main", main)
            git(self.repo, "checkout", "-q", "-f", "hotfix/v0.16.1")
            done = self.bump("--release-workflows-from", main)
            self.assertNotEqual(done.returncode, 0, lacking)
            self.assertIn(f"has no {lacking}", done.stderr)
            self.assertEqual(git(self.repo, "status", "--porcelain").stdout, "", lacking)

    def test_main_copies_the_workflows_and_every_local_action_they_use(self):
        for ref in ("origin/main", self.main):
            git(self.repo, "checkout", "-q", "-f", "hotfix/v0.16.1")
            git(self.repo, "reset", "-q", "--hard", "hotfix/v0.16.1")
            git(self.repo, "clean", "-fdq")
            done = self.bump("--release-workflows-from", ref, check=True)
            for path in (".github/actions/fetch-corpus/action.yml", ".github/actions/setup-rust/action.yml",
                         ".github/actions/wasm-tools/action.yml", ".github/actions/wait-for-check/action.yml",
                         ".github/actions/wait-for-check/wait.sh"):
                self.assertEqual((self.repo / path).read_text(), f"# main's {path.split('/')[2]}/{path.split('/')[3]}\n",
                                 f"{ref}: {path}")
            self.assertNotEqual((self.repo / ".github/workflows/publish.yml").read_text(), "# the old one\n")
            # Only what the workflows use: main's fetch-re1 is not theirs.
            self.assertFalse((self.repo / ".github/actions/fetch-re1").exists(), ref)
            self.assertIn("replaces a file that differs", done.stdout)
            self.assertRegex(done.stdout, r"fetch-corpus/action\.yml from \S+ \(\w+\): new")
            self.assertEqual((self.repo / "tools/ci/release_preflight.py").read_text(),
                             (ROOT / "tools/ci/release_preflight.py").read_text(), ref)

    def test_a_calendar_date_is_required_before_anything_is_written(self):
        done = self.bump("--date", "2026-13-45")
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("calendar date", done.stderr)
        self.assertIn(f"version: {V}", (self.repo / "CITATION.cff").read_text())

    def test_a_version_file_the_bump_cannot_follow_stops_it_before_any_file_moves(self):
        # viewer/package.json as a minifier writes it: the preflight reads it as JSON, but no line starts with
        # "version", so the bump meets it after the manifests and locks it had already moved.
        (self.repo / "viewer/package.json").write_text(json.dumps({"name": "viewer", "version": V, "private": True}) + "\n")
        git(self.repo, "commit", "-q", "-am", "a minified package.json")
        done = self.bump()
        self.assertNotEqual(done.returncode, 0)
        self.assertIn("viewer/package.json: the version text was not found", done.stderr)
        self.assertEqual(git(self.repo, "status", "--porcelain").stdout, "")

    def test_a_citation_the_preflight_reads_is_bumped(self):
        text = f'cff-version: 1.2.0\ntitle: "x"\nversion: "{V}"  # the release\ndate-released: 2026-11-05\n'
        (self.repo / "CITATION.cff").write_text(text)
        done = self.bump("--date", "2026-11-13", check=True)
        moved = (self.repo / "CITATION.cff").read_text()
        self.assertIn(f'version: "{NEW}"  # the release', moved, done.stdout)
        self.assertIn('date-released: "2026-11-13"', moved)


if __name__ == "__main__":
    unittest.main()
