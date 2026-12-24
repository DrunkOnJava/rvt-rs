"""Fail when an evidence page cites a workflow run that no row of research/kept-runs lists (#2124).

The README and the evidence pages (docs/supported-profile.md, docs/reference-models.md,
docs/evidence.md, docs/status.md) cite workflow runs by id, and GitHub deletes a run's artifacts
90 days after it ran. research/kept-runs.tsv lists every cited run: its outputs kept under
refs/evidence/<run> by .github/workflows/keep-run-outputs.yml, or `-` and why where nothing was
left to keep. A run kept since 24 December 2026 has its rows in a file of its own,
research/kept-runs/<run>.tsv, so that two pull requests don't add theirs at the same place. A row named `<run>-probes`, `<run>-holdout` or `<run>-summaries` is a commit kept beside the run's
first; the run itself still needs its own row. A page that cites a new run without a row lets
that run's outputs expire unkept, so this fails until the workflow has kept it and its row is in.
"""

import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parents[2]
PAGES = (
    "README.md",
    "docs/supported-profile.md",
    "docs/reference-models.md",
    "docs/evidence.md",
    "docs/status.md",
)
RUN = re.compile(r"github\.com/DrunkOnJava/rvt-rs/actions/runs/(\d+)")


def main():
    listed, misplaced = set(), []
    for path in [root / "research/kept-runs.tsv", *sorted((root / "research/kept-runs").glob("*.tsv"))]:
        for line in path.read_text(encoding="utf-8").splitlines():
            if line and not line.startswith("#") and not line.startswith("run\t"):
                name = line.split("\t", 1)[0]
                if path.stem != "kept-runs" and name.split("-", 1)[0] != path.stem:
                    misplaced.append((path.relative_to(root), name))
                if re.fullmatch(r"\d+", name):
                    listed.add(name)
    for path, name in misplaced:
        print(f"::error file={path}::the row of run {name} belongs in research/kept-runs/{name.split('-', 1)[0]}.tsv")
    missing = []
    for page in PAGES:
        text = (root / page).read_text(encoding="utf-8")
        for number, line in enumerate(text.splitlines(), 1):
            for run in RUN.findall(line):
                if run not in listed:
                    missing.append((page, number, run))
    for page, number, run in missing:
        print(
            f"::error file={page},line={number}::run {run} is cited but has no row: keep it with the Keep run outputs "
            f"workflow and add its row as research/kept-runs/{run}.tsv, or, for a run the workflow cannot keep "
            "(not a Measure run, or its artifacts gone), a row with `-` and why"
        )
    cited = {run for page in PAGES for run in RUN.findall((root / page).read_text(encoding="utf-8"))}
    print(f"Cited runs: {len(cited)}, every one with a row in research/kept-runs" if not missing else f"{len(missing)} citations of runs the index lacks")
    return 1 if missing or misplaced else 0


if __name__ == "__main__":
    sys.exit(main())
