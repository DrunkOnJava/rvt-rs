#!/usr/bin/env python3
"""What tools/ci/semver-gate.sh's listing comparison must fail, and the one kind of line it must not.

The real script runs as a process, in its `--listings BASE HEAD` mode: the same `compare_listings` the semver
checks job runs after cargo-public-api has written the two listings, on listings written here. The first case
holds the two lines that failed pull request #2359's job on 13 December 2026: a private `OnceLock` field took
`core::marker::Freeze` from `rvt::compression::InflatedStream`, cargo-semver-checks asked for no semver update,
and the comparison counted the Freeze line as a removed item. The other cases are what it must still fail, alone
or beside a Freeze change, and a type added or removed whole, whose Freeze line stays with its other lines.
cargo-semver-checks and cargo-public-api do not run here.
"""
import os
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[2]
# SEMVER_GATE_SCRIPT runs another copy, such as one whose `freeze_impl` matches nothing, to see the Freeze cases fail on it.
SCRIPT = pathlib.Path(os.environ.get("SEMVER_GATE_SCRIPT") or ROOT / "tools" / "ci" / "semver-gate.sh")

T = "rvt::compression::InflatedStream"
# Lines both listings hold, in cargo-public-api's form. Two only mention Freeze: a bound, and an item's name.
COMMON = [
    "pub mod rvt::compression",
    f"pub struct {T}",
    f"impl {T}",
    f"pub fn {T}::concat(&self) -> &[u8]",
    f"impl core::marker::Unpin for {T}",
    "pub struct rvt::Held<T>",
    "impl<T> core::marker::Sync for rvt::Held<T> where T: core::marker::Sync + core::marker::Freeze",
    "pub fn rvt::deep::Freeze::for_each(&self)",
]
FROZEN = f"impl core::marker::Freeze for {T}"
UNFROZEN = f"impl !core::marker::Freeze for {T}"
FN = f"pub fn {T}::from_stored(stream_name: &str, stored: &[u8]) -> Self"
GENERIC_FROZEN = "impl<T> core::marker::Freeze for rvt::Held<T> where T: core::marker::Freeze"
GENERIC_UNFROZEN = "impl<T> !core::marker::Freeze for rvt::Held<T>"
NEW_TYPE = ["pub struct rvt::compression::Held", "impl core::marker::Freeze for rvt::compression::Held"]
BOUND = COMMON[6]
NAMED = COMMON[7]


def auto(trait, negative=False):
    return f"impl {'!' if negative else ''}{trait} for {T}"


# name, lines only the base holds, lines only the head holds, status, removed-api.txt, added-api.txt, freeze-api.txt
CASES = [
    ("#2359: a type loses Freeze and nothing else", [FROZEN], [UNFROZEN], 0, [], [], [FROZEN, UNFROZEN]),
    ("a type gains Freeze", [UNFROZEN], [FROZEN], 0, [], [], [UNFROZEN, FROZEN]),
    ("a generic type loses Freeze", [GENERIC_FROZEN], [GENERIC_UNFROZEN], 0, [], [], [GENERIC_FROZEN, GENERIC_UNFROZEN]),
    ("the listings are equal", [], [], 0, [], [], []),
    ("the head adds a function", [], [FN], 0, [], [FN], []),
    ("the head removes a function", [FN], [], 100, [FN], [], []),
    ("a function's signature changes", [FN], [FN.replace("&[u8]", "&str")], 100, [FN], [FN.replace("&[u8]", "&str")], []),
    ("a type loses Freeze and the head removes a function", [FROZEN, FN], [UNFROZEN], 100, [FN], [], [FROZEN, UNFROZEN]),
    (
        "a type loses Freeze and Send",
        [FROZEN, auto("core::marker::Send")],
        [UNFROZEN, auto("core::marker::Send", True)],
        100,
        [auto("core::marker::Send")],
        [auto("core::marker::Send", True)],
        [FROZEN, UNFROZEN],
    ),
    ("the head adds a type, Freeze line and all", [], NEW_TYPE, 0, [], NEW_TYPE, []),
    ("the head removes a type, Freeze line and all", NEW_TYPE, [], 100, NEW_TYPE, [], []),
    ("a type loses Freeze and the head adds another type", [FROZEN], [UNFROZEN] + NEW_TYPE, 0, [], NEW_TYPE, [FROZEN, UNFROZEN]),
    ("a type's Freeze line goes and none takes its place", [FROZEN], [], 100, [FROZEN], [], []),
    ("an impl that bounds on Freeze goes", [], None, 100, [BOUND], [], []),
    ("an item named Freeze goes", [], None, 100, [NAMED], [], []),
] + [
    (f"a type loses {trait}", [auto(trait)], [auto(trait, True)], 100, [auto(trait)], [auto(trait, True)], [])
    for trait in (
        "core::marker::Send",
        "core::marker::Sync",
        "core::marker::Unpin",
        "core::panic::unwind_safe::UnwindSafe",
        "core::panic::unwind_safe::RefUnwindSafe",
    )
]


def listing(lines):
    return "".join(line + "\n" for line in lines)


def compare(base, head, directory):
    work = pathlib.Path(directory)
    (work / "base.txt").write_text(base)
    (work / "head.txt").write_text(head)
    env = {key: value for key, value in os.environ.items() if key != "GITHUB_STEP_SUMMARY"}
    return subprocess.run(
        ["bash", str(SCRIPT), "--listings", "base.txt", "head.txt"], cwd=work, env=env, capture_output=True, text=True
    )


def main():
    failures = []
    for name, base_only, head_only, status, removed, added, freeze in CASES:
        common = COMMON
        if head_only is None:
            # The line under test is one of the common ones: the head drops it.
            common = [line for line in COMMON if line not in removed]
            base_only, head_only = removed, []
        elif any(line.startswith("impl core::marker::Unpin") for line in base_only):
            common = [line for line in COMMON if not line.startswith("impl core::marker::Unpin")]
        with tempfile.TemporaryDirectory() as directory:
            result = compare(listing(common + base_only), listing(common + head_only), directory)
            got = {
                file: (pathlib.Path(directory) / file).read_text().splitlines()
                for file in ("removed-api.txt", "added-api.txt", "freeze-api.txt")
                if (pathlib.Path(directory) / file).exists()
            }
        want = {"removed-api.txt": removed, "added-api.txt": added, "freeze-api.txt": freeze}
        problems = []
        if result.returncode != status:
            problems.append(f"status {result.returncode}, expected {status}")
        if got != want:
            problems.append(f"lists {got}, expected {want}")
        if bool(freeze) != ("core::marker::Freeze for a public type" in result.stdout):
            problems.append("the Freeze notice is " + ("missing" if freeze else "printed where no type's Freeze impl changed"))
        for line in removed:
            if line not in result.stdout:
                problems.append(f"the log does not name {line}")
        print(("FAIL" if problems else "ok  ") + f"  {name}: status {result.returncode}")
        if problems:
            failures.append(name)
            print("      " + "\n      ".join(problems))
            print("      " + (result.stdout + result.stderr).replace("\n", "\n      "))

    # A listing that cannot be read is neither verdict: the job must fail, not pass as "nothing removed".
    with tempfile.TemporaryDirectory() as directory:
        pathlib.Path(directory, "base.txt").write_text(listing(COMMON))
        result = subprocess.run(
            ["bash", str(SCRIPT), "--listings", "base.txt", "absent.txt"], cwd=directory, capture_output=True, text=True
        )
    unreadable_ok = result.returncode not in (0, 100)
    print(("ok  " if unreadable_ok else "FAIL") + f"  a listing that cannot be read: status {result.returncode}")
    if not unreadable_ok:
        failures.append("a listing that cannot be read")

    if failures:
        print(f"{len(failures)} of {len(CASES) + 1} cases failed: {', '.join(failures)}")
        return 1
    print(f"all {len(CASES) + 1} cases hold")
    return 0


if __name__ == "__main__":
    sys.exit(main())
