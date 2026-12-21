#!/usr/bin/env bash
# Fail a pull request that breaks a stable surface without announcing it
# (S2, #873): the Rust API, the viewer's wasm bindings and the CLIs' JSON.
# For the Rust API two checks, because neither alone sees every break:
#
# - cargo-semver-checks lints the API against the base. Exit 100 is a
#   verdict (violations found), 101 a check that could not complete.
#   While the baseline is before 1.0 the release type is `patch`, so
#   anything not patch-compatible counts; from 1.0 it is `minor`, so a
#   change that only needs a minor release (adding `#[must_use]`, say)
#   does not. Additive breaks, such as a variant added to an exhaustive
#   enum, are this check's: the listing diff below sees only removals.
# - cargo-public-api lists every public item with its full signature, at
#   the base and at the head. A base line missing from the head is an item
#   removed or changed, which covers what cargo-semver-checks documents it
#   misses, such as a parameter's type. An added line is not breaking.
#   One kind of change is reported and never failed: a type's
#   `core::marker::Freeze` impl turning into another (see `freeze_impl`
#   below).
#
# A breaking change passes only when the pull request's title carries the
# Conventional Commits `!` or its body a `BREAKING CHANGE:` footer, read
# from the API so that re-running the job after a retitle sees it. A tool
# that cannot complete fails the job whatever the title says.
#
# Runs on the pull request's merge commit, as actions/checkout checks it
# out, and needs PR, REPO and GH_TOKEN, cargo-semver-checks and
# cargo-public-api, and the nightly named by PUBLIC_API_TOOLCHAIN.
#
# `semver-gate.sh --listings BASE HEAD` runs only the listing comparison on
# two listings already on disk and ends 0 (nothing removed or changed) or
# 100 (something was), writing its lists into the current directory. It is
# how tests/tools/test_semver_gate_listings.py runs the comparison itself.

set -uo pipefail

# grep, with "selected nothing" (status 1) told apart from "could not run"
# (2 and up), which ends the job: a comparison that failed must never read
# as no difference.
pick() {
    grep "$@"
    case $? in
        0) return 0 ;;
        1) return 1 ;;
        *)
            # To stderr: stdout is the list being written.
            echo "::error::grep $* could not run" >&2
            exit 1
            ;;
    esac
}

# The impl line of `core::marker::Freeze` for one type, either way round
# (`impl Freeze for T`, `impl !Freeze for T`, with or without generics). It
# is anchored on the impl's own trait, so a line that only mentions Freeze
# (a bound in another impl's `where`, an item of that name) is not one.
# Such a line is set aside only where the same type has one on each side
# of the comparison: the type is in both listings and its Freeze impl
# changed. A type the head adds or removes keeps its Freeze line with its
# other lines.
#
# Why that change is reported and never failed: Freeze is the compiler's
# own auto trait for "no interior mutability outside an indirection",
# unstable under the `freeze` feature. A caller on stable Rust cannot name
# it, bound on it or implement it, and cargo-semver-checks asked for no
# semver update on the change that first flipped it here (#2359: a private
# `OnceLock` field, which changes this auto trait and no other; a `Mutex`
# or an atomic does the same). Send, Sync, Unpin, UnwindSafe and
# RefUnwindSafe are stable traits that callers do bound on, so their lines
# stay breaking.
#
# What losing Freeze can still break, measured on rustc 1.100.0: rustc
# judges a `const fn` call's result by its type alone, so a shared borrow of
# one in a `const` or `static` initializer fails (E0492) once the result's
# type holds this type by value. The same goes for a borrow of another
# crate's `const` whose value such a call made.
# - Where the API gives a const way to make the type (a `pub const fn`
#   returning it, a `pub const` of it), a caller's `const X: &T = &T::new();`
#   stops compiling. Nothing here looks for that: read the reported lines,
#   and announce the change when the type has such a constructor or const.
# - For any other type the caller that breaks holds no value of it: its own
#   `const fn none() -> Option<T> { None }`, borrowed in a const.
# A `&None` written in place, a `static` of the type, a borrow of the
# crate's `pub static` and every run-time use compiled either way.
freeze_impl='^impl(<.*>)? !?core::marker::Freeze for '

# Compare two cargo-public-api listings, the base's and the head's: status
# 100 when the head removed or changed a public item of the base, 0 when it
# did not. Leaves removed-api.txt (what fails), added-api.txt (reported) and
# freeze-api.txt (reported) in the current directory.
compare_listings() {
    local base=$1 head=$2 verdict=0 added
    : > removed-api.txt
    : > added-api.txt
    : > freeze-api.txt
    pick -vxF -f "$head" "$base" > base-only-api.txt
    pick -vxF -f "$base" "$head" > head-only-api.txt
    # Each one-sided line goes to removed-api.txt or added-api.txt, but for a
    # Freeze impl line whose type has one on the other side too.
    awk -v pattern="$freeze_impl" -v base=base-only-api.txt -v head=head-only-api.txt '
        function self_type(line) {
            sub(pattern, "", line)
            sub(/ where .*$/, "", line)
            return line
        }
        BEGIN {
            while ((getline line < base) > 0) if (line ~ pattern) in_base[self_type(line)] = 1
            close(base)
            while ((getline line < head) > 0) if (line ~ pattern) in_head[self_type(line)] = 1
            close(head)
            while ((getline line < base) > 0) {
                if (line ~ pattern && (self_type(line) in in_head)) {
                    print line > "freeze-api.txt"
                } else {
                    print line > "removed-api.txt"
                }
            }
            close(base)
            while ((getline line < head) > 0) {
                if (line ~ pattern && (self_type(line) in in_base)) {
                    print line > "freeze-api.txt"
                } else {
                    print line > "added-api.txt"
                }
            }
        }
    ' || {
        echo "::error::the API listings' differences could not be sorted"
        exit 1
    }
    rm -f base-only-api.txt head-only-api.txt
    if [ -s removed-api.txt ]; then
        echo "Public items at the base that the head removed or changed:"
        cat removed-api.txt
        verdict=100
    fi
    # What the head adds is not breaking, but it is API kept through 1.x once it
    # ships (RELEASE.md, "What 1.0 keeps stable"): a `pub` that should have been
    # `pub(crate)` is caught here rather than by a careful read (#1813). Reported,
    # never failed.
    if [ -s added-api.txt ]; then
        added=$(grep -c '' added-api.txt)
        echo "Public items the head adds ($added):"
        cat added-api.txt
        echo "::notice::This change adds $added public item(s) to the stable rvt API; the semver checks job's log and summary list them."
        if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
            {
                echo "### Public items this change adds to the stable rvt API ($added)"
                echo
                echo "Not breaking, but kept through 1.x once released: check each is meant to be public."
                echo
                echo '```'
                head -n 200 added-api.txt
                [ "$added" -gt 200 ] && echo "... and $((added - 200)) more (the job log has them all)"
                echo '```'
            } >> "$GITHUB_STEP_SUMMARY"
        fi
    fi
    if [ -s freeze-api.txt ]; then
        echo "Freeze impl lines that changed for a type in both listings (reported, never failed):"
        cat freeze-api.txt
        echo "::notice::This change alters core::marker::Freeze for a public type (the semver checks job's log has the lines). It is not counted as breaking; tools/ci/semver-gate.sh says what it can still break."
    fi
    return "$verdict"
}

if [ "${1:-}" = --listings ]; then
    [ $# -eq 3 ] || { echo "usage: $0 --listings BASE HEAD" >&2; exit 2; }
    compare_listings "$2" "$3"
    exit $?
fi

# The base is the merge commit's first parent: main as GitHub merged the
# pull request into it. The event's base.sha can be older (7c4e87f5 on
# #912 with main at 6af75c97), and comparing with it counts changes main
# took since as the pull request's.
BASE=$(git rev-parse HEAD^1) || exit 1

# The policy follows the baseline's version, not the head's: the pull
# request that takes the crate to 1.0 is still judged by pre-1.0 rules.
version=$(git show "$BASE:Cargo.toml" \
    | python3 -c 'import sys, tomllib; print(tomllib.loads(sys.stdin.read())["package"]["version"])')
case "$version" in
    0.*) release_type=patch ;;
    *) release_type=minor ;;
esac
echo "baseline rvt $version: cargo-semver-checks at release type $release_type"

breaking=0
cargo semver-checks -p rvt --baseline-rev "$BASE" --default-features --release-type "$release_type"
case $? in
    0) ;;
    100) breaking=1 ;;
    *)
        echo "::error::cargo-semver-checks could not complete; see the log above"
        exit 1
        ;;
esac

cargo public-api --help || exit 1
listing() {
    (cd "$1" && cargo +"$PUBLIC_API_TOOLCHAIN" public-api -p rvt) > "$2" \
        || { echo "::error::cargo public-api could not list the API at $1"; exit 1; }
}
base_dir="${RUNNER_TEMP:-/tmp}/semver-base"
git worktree add --detach "$base_dir" "$BASE" > /dev/null || exit 1
listing "$base_dir" base-api.txt
listing . head-api.txt
git worktree remove --force "$base_dir"
echo "public API: $(wc -l < base-api.txt) items at the base, $(wc -l < head-api.txt) at the head"
compare_listings base-api.txt head-api.txt
case $? in
    0) ;;
    100) breaking=1 ;;
    *)
        echo "::error::the API listings could not be compared"
        exit 1
        ;;
esac

# The other stable surfaces (RELEASE.md, "What 1.0 keeps stable"), each
# against the base's: the wasm bindings the viewer calls, the Python
# package's type stubs (which CI's stubtest holds to the built wheel), and
# the JSON the CLIs and the Python package print. Exit 100 is a verdict,
# anything else a check that could not run.
surface() {
    "$@"
    case $? in
        0) ;;
        100) breaking=1 ;;
        *)
            echo "::error::$* could not run"
            exit 1
            ;;
    esac
}
work="${RUNNER_TEMP:-/tmp}/semver-surfaces"
mkdir -p "$work/base"
git show "$BASE:rvt-wasm/src/lib.rs" > "$work/base-wasm.rs" || exit 1
git show "$BASE:python/rvt/__init__.pyi" > "$work/base-stubs.pyi" || exit 1
git archive "$BASE" docs/schemas | tar -x -C "$work/base" || exit 1
surface python3 tools/ci/wasm-api.py compat "$work/base-wasm.rs" rvt-wasm/src/lib.rs
surface python3 tools/ci/python-api-compat.py "$work/base-stubs.pyi" python/rvt/__init__.pyi
surface python3 tools/ci/schema-compat.py "$work/base/docs/schemas" docs/schemas

if [ "$breaking" -eq 0 ]; then
    echo "The stable surfaces have no breaking change against the base."
    exit 0
fi
title=$(gh api "repos/$REPO/pulls/$PR" --jq .title)
body=$(gh api "repos/$REPO/pulls/$PR" --jq '.body // ""')
if printf '%s\n' "$title" | grep -qE '^[a-z]+(\([^)]*\))?!:' \
    || printf '%s\n' "$body" | grep -qE '^BREAKING[ -]CHANGE:'; then
    echo "::notice::A stable surface has a breaking change (above), and the pull request announces it."
    exit 0
fi
echo "::error::A stable surface has a breaking change (above) that the pull request does not announce. Mark the title type(scope)!: or undo the change, then re-run this job."
exit 1
