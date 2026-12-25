# Maintaining rvt-rs

How this repository is run, so contributors know what to expect and
maintainers do the same thing each time. The rules for contributors are in
[`CONTRIBUTING.md`](../CONTRIBUTING.md); the release procedure is in
[`RELEASE.md`](../RELEASE.md).

## Triage

Every issue and pull request gets a reply that says what happens next. There is
one maintainer and no response-time guarantee, but nothing is left without an
answer. New issues arrive from the issue forms with `needs-triage`.

1. Questions go to [Discussions](https://github.com/DrunkOnJava/rvt-rs/discussions),
   with a link. An issue that duplicates another is closed with a link to it.
2. Every open issue carries a `type:*` and a `priority:*` label, and an `area:*`
   label unless its type is `type:ci`, `type:docs`, `type:release` or
   `type:project-management`. `needs-triage` comes off when they are set.
3. An issue with a user-facing acceptance criterion (an element, a property, a
   geometry residual against Revit's own export) goes into the milestone it
   serves. Format research with no such criterion stays open and unscheduled, so
   it neither blocks a release nor inflates one.
4. An issue is closed when its acceptance criteria are met, with the evidence
   linked, or when it is superseded, with the superseding issue linked. It is
   never closed for being old.
5. A reporter whose file cannot leave their machine can still run a probe on
   it without a Rust toolchain. `gh workflow run probe-binaries.yml -f
   probe=<name>` (with `--ref <branch>` for a probe not yet on `main`)
   builds the probe for Windows, macOS and Linux, and the run
   keeps each binary with its SHA-256 as an artifact. Link the run: downloading
   it needs a GitHub login. The binaries are unsigned, so on macOS the reporter
   clears the download's quarantine first (`xattr -d com.apple.quarantine
   <probe>`). Ask only for probes whose output names no element or person
   (#1838).

### Labels

| Label | Meaning |
|---|---|
| `type:bug` | Something rvt-rs does wrong: a wrong value, a crash, a regression. |
| `type:feature` | A capability rvt-rs doesn't have yet. |
| `type:research` | Reverse engineering of the file format, or a measurement that has no output change yet. New on-disk findings use it too. |
| `type:docs` | Documentation and user guidance. |
| `type:test` | Tests, fixtures, corpora and validation. |
| `type:ci` | CI, workflows, repository automation and settings, and the container image. |
| `type:release` | Release packaging, provenance and checking what ships. |
| `type:security` | Security, supply chain, privacy and network safety. |
| `type:project-management` | Planning, triage and how contributions work. |
| `area:*` | The part of the code it touches: `elements`, `partitions`, `geometry`, `ifc`, `reader`, `writer`, `walker`, `python`, `cli`, `viewer`, `corpus`, `product`. |
| `priority:P0` to `priority:P3` | P0 is reserved for immediate release or security impact. P1 is work the beta path needs, P2 quality and hardening, P3 follow-up after the core milestones. Format research with no user-facing criterion stays unscheduled (rule 3). |
| `good first issue`, `help wanted` | Small, self-contained tasks for newcomers, and work where outside help is wanted. |
| `needs-triage` | Not yet triaged; the issue forms set it. |
| `community` | A pull request or issue from outside the maintainers. |
| `needs-split` | Too large to review whole; to be split into per-capability pull requests. |
| `dependencies` | Dependabot's pull requests, with `area:viewer`, `area:python` or `type:ci` where the dependency belongs to one. |
| `ready-when-green`, `land` | Workflow labels the maintainer's scripts set: a draft whose code is complete, and the go-ahead to land. |
| `fuzz-crash`, `scheduled:*` | Opened by automation: a crash the nightly fuzz run found, and a scheduled check that failed. |

An issue closed without work says why in its closing comment: GitHub's "not planned" or "duplicate" close, with a link.

### Milestones

A milestone is a release line. It is closed when its release ships, and the
issues still open move to the next milestone that serves them. The plan is the
milestones and the issues under them; [`ROADMAP.md`](../ROADMAP.md) and
[`docs/contribution-map.md`](contribution-map.md) describe them and are updated
when a release ships.

## Pull requests

- A pull request is required for everyone, and nobody can bypass the ruleset,
  the maintainer included: a bypass let an admin merge without `CI passed`
  (2026-10-05). An emergency change goes through a pull request like any other,
  or the ruleset is edited deliberately and the edit committed.
  Merges are **squash only**, commits must be **signed**, and history is linear.
  A branch need not be up to date with `main` (the maintainer, 2026-11-08):
  that rule held landings to one at a time, and its 57 forced updates on
  2026-11-05 all passed. A merge whose tree differs from the tree its pull
  request tested runs the full set on `main` (`tools/ci/change-scope.sh`),
  which is where two changes that conflict in meaning show, and a red `main`
  is fixed before anything else lands. The one required check is
  `full / CI passed`, CI's summary job as a ready pull request runs it
  (`ci-pr.yml` calls `ci.yml`), which passes only when every CI job (macOS
  and Windows, corpus tier 2, the writer corpus, IfcOpenShell validation,
  wheels, the audits and the viewer's browser tests included) passed or was
  skipped, so auto-merge waits for all of them. A draft runs only the fast
  jobs, as `fast / ...`, and never a check of the required name; marking it
  ready runs the full set (#1237). A push to `main` runs `ci.yml` directly, as
  `CI passed`. Measure and the release and deploy workflows are not part of
  it. The viewer's browser tests are: `ci.yml` calls `viewer-test.yml` as its
  `viewer` job in the full set (#1374), in three groups of spec files on a
  WASM built without LTO, and a change that touches only documentation skips
  it. That WASM, `gen-fixture` and `rvt-elements` (which `parameters-row.spec.ts` runs as its oracle, #35) are built once per run, by a `build` job of
  its own, and the three groups download them (#1457); a group fails, rather
  than skips, when the build did not succeed. Deploy viewer builds the release
  WASM once, uploads it, publishes the site built on it, and runs the suite and
  the saved-mesh measurement again on the very file it uploaded (the jobs print
  its sha256, so a run shows they match, and each checks that the site it
  builds holds that file); `CI passed` does not wait for those,
  but the deploy job does, and it waits for `CI passed` on the pushed commit.
  To check a draft's viewer, dispatch `viewer-test.yml` on its branch.
- A pull request needs one approval. The maintainer account opens and lands most
  changes, and GitHub does not let an account approve its own pull request, so a
  second reader, the `rvt-rs-review` GitHub App (an automated Claude Code
  reviewer, not a person), approves the maintainer's and a contributor's, and the
  maintainer approves only the App's own, so no pull request lands on the approval of
  the session that lands it. A push dismisses an approval, so the formal
  approval comes last, on the head with its CI green. Its findings are the review itself, and no
  separate summary comment is posted.
- One full Measure is run per code state for a change that moves an export, and
  a clean merge of `main` needs none of its own. As a maintainer's practice, not
  a scheduled job, `main` itself is measured every three landings, which catches
  changes that interact.
- The squash commit's title is the pull request's title plus its number and its
  body is the pull request's description, so the description is permanent
  history: fix it before merging.
- A first-time contributor's workflow runs wait for a maintainer to approve them
  (the repository's fork pull request policy is "require approval for
  first-time contributors"; the "Approve and run" button, or
  `gh api -X POST repos/DrunkOnJava/rvt-rs/actions/runs/<run-id>/approve`).
  Read the diff first, `.github/`, build scripts and anything that runs at build
  or test time above all. Approving a run lets the pull request's checks run with
  a read-only token and no secrets; it grants no write or merge access. Held
  runs and contributions left without a reply for more than two days are
  flagged to the maintainer, because a run nobody approves gives the
  contributor no feedback at all.
- A contributor's work is credited. The squash commit's author is the pull
  request's author. A contributor's unsigned commits cannot land, since `main`
  requires signed commits, so the maintainer replaces them on the contributor's
  branch with the same change, signed as committer, keeping the contributor as
  author, checks that the change set is identical, and says so on the pull
  request. Where the squash keeps no commit of a contributor's, end its message
  with a `Co-authored-by:` line.
- RE numbers (`reports/element-framing/RE-NN-*.md`, `probe_reNN_*`) are given out
  as findings land. When two open pull requests claim the same number, the
  later one is renumbered, and the maintainer names the new number on the pull
  request; the PII guard job fails a pull request whose new report takes an id
  that main, or an earlier open pull request, already has at another path
  (`tools/ci/check_re_id_reuse.py`; a pull request stacked on another carries
  the other's report at the same path, and that is one report, not a second
  claim). A very large pull request is reviewed against measurements, labelled
  `needs-split`, and the parts that hold up are merged as their own pull
  requests.
- Every measured claim in a pull request links the run or command that
  produced it, and what is not established is stated. `docs/status.md`, the
  support matrix, the README and a changelog fragment
  ([`changelog.d/`](../changelog.d/README.md)) change in the same pull request
  as the capability they describe.

## Numbers on the README and the evidence pages

W10 of the [1.0 criteria](release-1.0-criteria.md) asks that a reader can tell,
for every number on the [README](../README.md) and the
[supported profile](supported-profile.md), which model it was measured on and
whether they can fetch that model (#1192). The [evidence page](evidence.md),
where the README sends readers for the measured detail, is held to the same
rule. `tools/ci/measured_numbers.py` checks the three pages in CI's PII guard
job, on every pull request, draft or ready:

    python3 tools/ci/measured_numbers.py             # the three pages as they are
    python3 tools/ci/measured_numbers.py --refusals  # shows it failing on copies of them
    python3 tools/ci/test_measured_numbers.py        # the pure judgement's failure-first tests

**The rule.** Every number on any of the three pages, in a heading as in a table cell,
has a name from the [model index](reference-models.md#model-index) within 300
characters of it in its own clause: the text between semicolons and sentence
ends, never split inside parentheses, with each table cell, list item and
heading a unit of its own. A continuation after a semicolon (`; both ends on
724`) names its model again, and a number added at the far end of a long clause
is refused with a message to split it. When the model's row says `local only` or
`not shared`, those words stand beside that model's name (within 60 characters,
and nearer to it than to another model's name; `both local only` and `all local
only` reach back over the names before them) in the clause, or in an earlier
clause of the same cell, paragraph or list item
(`1,030 of Snowdon's 1,078 walls (local only)`). The index row of a model says in
one of four words who can fetch it, and the check fails on a row that does not.

**What is not a number.** The check is closed, not a list of what counts as a
measurement: every digit on the pages is a number except what its spelling alone
marks as something else. Those are:

- code spans (not one that is only a number, such as `4,321 walls`), fenced
  blocks, link targets, URLs and comments (a heading is read);
- an issue (`#1192`) or report (`RE-345`, `§8`) id, a hash, an ISO date, a
  version with two dots or a `v`, a Revit release or any other year (`2024`), a
  number of eight digits or more with no comma (a Measure run id) and a layout
  width (`32-bit`);
- the version of a named tool (`Rust 1.87`, `License 2.0`, `glTF 2.0`,
  `Revit 26.2`) and the name of the release (`the 1.0 range`);
- `2D`, `3D`, ordinals and a list's own numbering.

A count of 1,000 or more is written with its comma, as the pages do, so a year
is never read as a count. A number that is none of these and is not a
measurement of a model (a default limit, a count another check pins) carries a
marker in its clause, with its reason:

    the 13 JS-callable bindings<!-- w10: a count tools/ci/wasm-api.py holds to the source -->

A marker without a reason fails, and so does one with nothing to excuse (its
clause has no number, or every number in it is beside its model), so markers do
not outlive their numbers. There is no allowlist in the script. A marker is for a
number that is not a measurement, such as a default, a count another check pins,
`macOS 14` or `Fig. 3`; the failure message says so. It is never for a count of
anything found in a model: name the model.

**Why a closed rule and not a pattern for measurements.** A pattern for "N of M"
or "within 0.01 ft" misses the next form someone writes (`1,019 turned or tilted
mullions`, `all 24`, `250 of the 251`), and a miss is a number nobody checked.
Here a new form fails until it names a model, and the few numbers that are not
measurements say so beside themselves, with a reason a reviewer can read. The
markers on the pages today are for project release versions, the binding count
`tools/ci/wasm-api.py` pins, the resource-limit defaults, an exit status, a
value rvt-rs writes, wasm32's address space and a count buildingSMART publishes.

**Keeping a new number to the rule.** Write the model where the number is, using a
name from the index (`Core Interior`, `the BIM4LCA office`, `puzzbobb`), and
`(local only)` or `(not shared)` after the first mention in the cell when the
index says so. A new model goes in the index first, in its own row: its names
(each used by one row only; the longest name wins where one holds another), who
can fetch it (`redistributable`, `fetched by Measure`, `local only` or `not
shared`) and how. The check proves that a clause names a model, not that the
number is true, that it belongs to that model, or that it was measured on the
current head; the figures still name their run or report. A number placed near
the wrong model's name passes, and so does a measured count inside a code span
that is more than a number. Spelled-out counts ("two projects") are not read, so
name the model there too. The tables of other pages (the criteria, the status
page) are not read.

**A pull request that moves a figure edits the page.** The check cannot tell
that a figure is stale, only that it has a model. A pull request whose change
moves a figure on one of the three pages (a count, a run, a tolerance) edits that figure in
the same pull request, with the run and head it was measured on, or labels it as
not re-run on the new head. A figure measured on the models that anyone can fetch
is re-measured by the [re-run command](reference-models.md#re-run-the-numbers); one
on a local-only model is labelled as not re-run since its run.

**Other pull requests editing these pages.** The check reads the whole of
all three pages, so a pull request opened before it landed passes its own CI, and its
next run after it merges `main` fails the PII guard job if it adds a number with
no model. The fix is the model's name beside the number (or a row in the index);
a marker is only for a number that is not a measurement. `CI passed` waits on the
PII guard job, so it is the pull request that adds a bare number that is blocked,
not `main`. A pull request that changes a marked number (a count of bindings, a
version) edits the marker's clause with it.

**Re-running the numbers.** The command that re-runs them on the models anyone
can fetch is a Measure dispatch, in [reference models](reference-models.md#re-run-the-numbers),
with what it covers and what it does not. A figure on the pages that rests on a
model marked `local only` or `not shared` cannot be re-run by anyone else.

## Measure and the MCP server's answers

Measure also scores what `rvt-rs-mcp` tells an agent about each model it
exports (`tools/re/mcp_answers_vs_ifc.py`, #1327). A scripted client with no
language model (`tools/re/mcp_client.py`, JSON-RPC over the server's stdio, the
2026-07-28 lifecycle) opens the model's `.rvt` in the built server and asks a
fixed query set: the summary, the levels, every element's row, the totals per
IFC entity, Revit class and level, the rooms with their areas, `get_element`
for the five lowest ElementIds of each IFC entity, the diagnostics and an
`export_ifc`. Run it by name on any model:

    gh workflow run measure.yml --ref <branch> -f ref=<sha> -f base=none \
      -f models="core-interior einhoven" -f scorers=mcp_answers_vs_ifc

- **Consistency** is a check, not a measurement: every answer must equal the
  IFC export of the same run (the elements and spaces by GlobalId, the
  storeys, the rooms' number, name, storey and plan area, the property and
  quantity sets of the sampled elements, their types, placement (the
  translation) and host, whether a body is none or mapped, the diagnostics
  against `diagnostics.json`, the server's export against `ifc.sha256`). A
  difference ends the output with `exit 1` and is listed under its check. The
  run summary names each model's verdict, and a model with no verdict as `no
  verdict, exit N` (a crash is never read as a pass or a fail); it fails no
  job. With `ifc_flags` the server's default decode is compared with its own
  export instead, since it takes none of the flags, and the checks that need
  the run's export (the diagnostics and the export hash) are named in the
  verdict as NOT MEASURED.
  For a model kept as counts only (the held-out, BIMcollab and `racadv-*`
  models) the listed differences are dropped with the rest of the scorer's
  text, so the rooms check also prints counts of the rooms that differ: their
  space kinds, how many have an arc in their outline, and how many differ in
  each thing a room is checked on (`rooms differing in ...`). A cause is read
  from those lines, never from a room.
- **What consistency cannot catch.** The server and the IFC writer share the
  one `IfcModel` the decode builds. The check finds what either does to that
  model on the way out: a field the server projects wrongly, an element or a
  set the writer drops, adds or folds, a name or a type object the writer
  makes at write time, a run that does not repeat. It finds no decode error (a
  value read wrongly from the file, an element not read): both sides share it.
  The oracle is what measures those.
- **The oracle** scores the same answers against Revit's export with the
  pairing and tolerances of `class_sets_vs_ifc`, `storeys_vs_ifc`,
  `space_profiles_vs_ifc`, `psets_vs_ifc` and `qtos_vs_ifc`. Those lines are
  measurements, diffed by `base=main` like every scorer's.
- **Held-out models** keep the lines starting `mcp answers:` (fixed words,
  integers and IFC entity names, which `Report.line` enforces: it raises on
  any other value) and nothing else (`tools/ci/scrub-holdout-results.sh`).
  Nothing is cached: the step runs the server.
- **The dump** (`mcp-dump.json` in the artifact of the openly licensed models
  only: Core Interior, Einhoven, RE1, the BIM4LCA housing and office, the Revit
  2025 models; left out of the diff) is the same answers as one deterministic
  document: sorted, floats at six decimals, no handle, time or path.
  `python3 tools/re/mcp_client.py <rvt-rs-mcp> <model.rvt> [--all]` writes it
  alone, with `get_element` for the five lowest ElementIds of each entity or
  for every element; the semantic merge check (#1334) reads it.
- The client starts the server with `--root` set to the model's folder when
  the server has the flag (`tools/re/mcp_client.py` reads its `--help`), since
  a server reads files only inside one folder (#1883); a side from before the
  flag reads any file and is started without it.
- The server is built (`cargo build -p rvt-rs-mcp`, in the side's Build job)
  only in a run that names no scorers or names this one. It is optional: a ref
  without the crate, or whose server does not build, leaves the step NOT
  MEASURED with a warning and fails no other scorer. Autodesk's sample projects
  are not asked.

## Measure and the kinds of IfcSpace

Every model and every Autodesk sample whose export is not empty is checked by
`tools/re/space_kinds_vs_ifc.py` (#1437), which reads the export alone: each
`IfcSpace` carries `RvtElementRecordGeometry.SpaceKind`, `area` holds exactly
where `SpaceOutlineSource` is an Area value, and no other kind holds one (the
values are `AREA_SOURCES` and `ROOM_SOURCES` in the scorer, the one place they
are listed, and a value in neither fails). It writes `space_kinds_vs_ifc.txt`
(fixed words and integers, so the held-out models keep it as counts;
`tools/ci/scrub-holdout-results.sh`) and exits 1 on any space without a kind,
with another value, with an outline source it does not know, or in
disagreement. The compare job sums the head side's results
(`space_kinds_vs_ifc.py --total`), prints how many `IfcSpace`s of each kind the
run saw, and fails the job when a model has no result, when any model's counts
show a failure (whatever its verdict word says), when a model's spaces are not
the number its own export counted (`diagnostics.json`, or for a model kept as
counts only the MCP server's `rooms` count), so that a check that saw none of
a model's spaces cannot pass, and when a geometry export's spaces have no
`SpaceOutlineSource` to check (an export whose diagnostics say
`typed_no_geometry` has none by design). A run of models with no spaces, such
as a filtered one, passes when every export agrees that it has none. The step
runs in a run that names no `scorers` or names this one, and a run that names
others has not asked for it. The `IfcOpenShell validates exports` job of CI
runs it on Core Interior and RE1 Architecture, shows it failing on copies of
Core Interior's export with the property renamed, every room called an area,
and every room's outline source made an Area's, runs it on a
`typed-no-geometry` export, and shows `--total` failing on a result that says
PASS over a failure count, on spaces that have lost their `SpaceOutlineSource`
in an export with geometry, and on a result that saw none of the export's
spaces.

## Bodies, cuts, ports and properties across saves (RE-341, RE-345, RE-346)

No Revit export of a 2025, 2026 or 2027 beam, tread landing, stair run or sketch
outline of an Autodesk sample exists to score them against. `tools/re/bodies_across_saves.py` holds
each 2025, 2026 and 2027 save of `rac_advanced`, `rac_basic` and `rst_basic` to
the same project's earlier saves, matched by `Tag`: beams, landings and sketch
outlines to the 2024 save, the 2026 and 2027 stair runs to the 2025 save. A 2025
save is held to the 2024 save alone: its stair runs are the 2026 and 2027
reference, so they are not compared, though the number it draws is still
checked. A further group (RE-347) holds each door and window placed on Revit's
axes by the placement rule, whose axes nothing but the 2024 save can check on
these releases, to the 2024 save's: class, GlobalId, placement axes and body.
It prints how many it compared and how many are off the default axes, fails
below `OPENINGS_LEAST` per class and above `OPENINGS_LEFT_OUT_MOST`, the doors
and windows the 2024 save places by the rule that a later save leaves on the
default axes, which can only shrink: a count that drops moves the ceiling down in
the change that drops it. #1456 set 28 on the 2026 and 42 on the 2027 save of
`rac_advanced`: the pass that takes a door's host from its native record (RE-245)
and reads its flips ran on `CUT_LOOP_REVIT_VERSIONS`, 2024 and 2025, so on 2026
and 2027 a nearest wall that is not the door's own failed the along-the-wall
test; and on 2027, 14 more, set in 8 host walls with no native straight-line row
(#1475). That list now runs to 2027, so the ceilings are 0 on both (RE-360, #1500, reads the 14 doors' host walls whose record holds a previous location line, and on this change merged with it Measure run 42545885153 compares 83 doors and 24 windows on rac_advanced's 2027 save and leaves none out, as on 2026) and each of
`rme_advanced` and `rme_basic` (107 placed doors per file, 59 with unequal flips)
is held with a floor of 107 doors and a ceiling of 0 left out, for each year; the
Measure run of the merged head prints what each really is. It exercises four
buildings, each saved by each release; `rst_basic` holds none. Since RE-346 the
gate also holds the 2026 and 2027 saves of those and
`rme_advanced` and `rme_basic` to the 2025 save for each pipe drawn from its axis
(as a cylinder, below),
each door and window cut in its host (the opening, and the volume the openings take
out of the host), each port, the properties and quantities the release lists add,
each door's and window's size and type, and a census of every body
(`tools/re/readers_across_saves.py`, imported by the first), and prints how many of
each it compared. A new sample or check has to be added in the scorers' `MINIMUMS`,
`measure-reference-models.sh` (`saves_gate_keeps` and `bodies_across_saves`),
`check-bodies-across-saves.sh` and `same_project_verdict.py` (`PROJECTS`), which
`tools/ci/check_same_project_projects.py` checks against each other in CI, or the
verdict does not see it. Measure's script runs it beside each such sample, scoring
up to as many at once as the runner has CPUs (for the comparison with the base
side), and then again in the job `gates`, which runs no measured code (#1881):
each head-side samples shard hard-links the exports the gates score into
`gate-ifc` and uploads it, and `gates` runs the same two gates over them with
the script and scorers of the workflow's own ref and the sample list of this
run's inputs (`MEASURE_GATES_ONLY`). The job `same-project-gates` reads the
`gate-results` artifact of `gates` and no result a shard wrote, and turns the run
red on a difference, a missing file, an unknown project, fewer bodies than the
sample holds, or a check that compared nothing. That job also holds #1428's
Areas gate (rac_advanced's Areas across its 2024 to 2027 saves, and its 2021 save
against its 2022 save (#1434), `tools/ci/check-areas-across-saves.sh`), each as a
step that runs whatever the other did. It is a job of its own, so a failure of
either does not remove Compare's report. After the download `gates` deletes everything in
`gate-ifc` but each `sample-*/model.ifc`, so a file the measured job planted beside the
exports (a result file the script writes none of, for an export that is missing) is not
read. What this keeps out is a measured binary that writes `bodies_across_saves.txt`
itself; a binary that writes IFCs the scorers
accept is not caught, and the maintainers read a change to `src/` before it lands.

- **A change to a reader of Revit 2024 to 2027 is measured with
  `samples=true`** (every year, or `sample_years="2024 2027"`). Without it no
  sample is exported and the check does not run; with only some years the check
  compares what it can and reads `PARTIAL`, never `PASS`. Every such skip prints
  a notice and a line in the run summary, so a green run that did not run the
  check says so.
- **A landing reads the verdict.** The gates' job writes a check run,
  `same-project gates`, on the commit Measure measured: success only where both
  compared every save, failure on a difference or a missing result, and neutral
  (NOT MEASURED) where they compared less or a measure shard did not finish, unless
  a result that did arrive fails. Measure is not a required check, so the
  maintainer's landing script reads this across a pull request's commits and
  refuses one that changes `src/` or the gates' own files unless a commit holding
  every such change has a passing verdict, and refuses outright when that commit's
  newest verdict fails. A clean merge of `main` is not such a change; a merge that
  resolves a conflict there is.
- **A run with `ifc_flags` checks neither same-project gate.** The gates are about
  the default export, and a flag such as `--phase` makes a save refuse. Each gate
  says in a notice that it compared nothing, so the run a gate judges has no
  `ifc_flags`. A whitespace-only value is no flag. A run with `research_env`
  (#2265) is not judged either.
- **What it cannot catch**: an error the earlier save shares with the 2025,
  2026 or 2027 read, and a value Revit's exporter writes differently on 2026 or
  2027 (hemanth1986's 2027 pair gives every door and window an Area that is not
  its Width times its Height, which both saves of an Autodesk sample read alike,
  RE-346). Nothing in it is a Revit export. It compares bodies, and the property
  names `ADDED` lists, not the others. No 2026 or 2027 held-out model, and none of
  the 28 Revit 2025 models read (the R2025 models and the four RE1 models), holds an
  `IfcBeam` or a tread landing, so the beam and landing readers have run only on two
  Autodesk samples saved by earlier releases; no held-out model holds a pipe, a duct
  or a port; and the 25 with Revit's own 2025 exports (the R2025 models and RE1
  Architecture) hold no floor, ceiling or roof with an arc, so no Revit export checks
  the arc reading on 2025 either (RE-345).
  Shaft openings are cut on 2024 only, for the same reason: the only two measured on
  2025 cut nothing.
- **Products that share a Tag** (a floor Revit writes as several, a stair once for each
  storey) are paired by storey, then the volume and the centre of the body (RE-346).
  Each keeps its GlobalId between saves as a single product does: the first carries
  the element's own, and since #1840 the others are derived from it rather than from
  the document's GUID. So a further piece that takes a new GlobalId in a later save
  fails, and so does an identity swapped between two pieces. Until #1840 the gate
  compared none but the first, which was all that held.
- **Pipes are held as cylinders** (Griffin, 2026-11-05, "Compare the cylinder itself").
  A pipe that is a circular extrusion in both saves is compared by the two ends of its
  axis (in either order), its radius and its length, each to 0.001 ft, and not by the
  vertices of the polygon its circle meshes to: Revit 2027's save writes the extrusion
  of 115 of `rme_basic`'s 491 pipe segments from the other end or with the profile
  turned about its axis (110 and 5), the same cylinder, and 15 of those polygons lay
  0.0038 to 0.0063 ft from the 2025 save's. All pipes are held the same way, a pipe
  that really moved still fails, no list was added, and the 15 stay drawn. A pipe that
  is not a circular extrusion in both saves keeps the vertex check. The output counts
  how many were compared by each (`CYLINDER_LEAST` holds the least).
- **A difference** is a reader that is wrong or a project that really differs
  between saves. Narrow the reader until it is never wrong and let what it
  leaves out stay a box, counted (`left as boxes`); do not allowlist. The one
  exception (Griffin, 2026-11-05), `PINNED_WALLS` in `readers_across_saves.py`, held
  16 walls of `rac_basic` that both saves drew from the same source, of another
  extent; #1471 (RE-351) healed all 16 and the list is empty. No entry is ever
  added: `tools/ci/check_same_project_projects.py` (a CI step) holds `PINNED_MOST` at
  0 and fails on any tag beyond the 16 first pinned. A roof the 2025 save draws
  otherwise, as its record box or its saved mesh, was counted, not scored, and exactly
  (Griffin, 2026-11-05 and 2026-11-09 for the saved-mesh default of #1191):
  `ROOFS_NOT_THE_2025_BODY` is empty. `rac_advanced`'s 201262 left it when #1706 drew
  its saved mesh as the 2025 save's body; three roofs of `rac_advanced` that it held
  until #1612 (165755, 167036 and 167158: gables the 2025 save drew as a level block) are
  drawn from their saved meshes on every save; and `rac_basic`'s 243274 (a saved mesh
  against the 2025 save's roof extrusion) left it when RE-458 drew it from its sketch's
  section on 2026 and 2027. A roof added back would be one more than the list holds and
  fail. That list only shrinks too: the same CI step holds it to those five or fewer.
  A third list, `CLASS_BY_RELEASE` (Griffin, 2026-12-06, "Allow those 102"), names
  the elements a later save writes in another class than its earlier saves, as that
  release's own export does: `rst_basic`'s 102 framing members of stored usage 5,
  `IfcMember` `PURLIN` on its 2026 save where its 2024 and 2025 saves have `IfcBeam`
  (RE-507 §7). Each is still compared field by field, the count must be exact, and
  the same CI step fails on any entry, change or count it does not hold. Each entry
  names the earlier save it is held to: RE-507 §8 writes the 102 so on the 2025 and
  2027 saves too, so the 2025, 2026 and 2027 saves each move them against the 2024
  save (the beams' reference in the bodies gate) and none against the 2025 save (the
  readers gate's). Any other body that differs from the 2025 save fails; a difference on a release
  or sample not pinned is the maintainer's decision, not a new entry.
- The output carries, for rac_advanced's ceiling 147534, floor 139803 and roof
  201262 and the other elements whose sketch holds an arc (`ARC_OWNERS`), the
  class, `BodySource`, `ProfileResolved`, volume and vertex count in every save,
  counts how many of them are compared equal as outlines, and compares sketch
  outlines of a 2026 or 2027 save with the 2025 save as well, without scoring.
  The floor, roof and ceiling are required equal on 2025 (`REQUIRED`).

## The semantic merge check

Measure is the byte-level oracle: it says that an export moved. The semantic
merge check (#1334) says whether the pull request says what moved, before a
pull request that changes decoder output is armed: Jev reads the semantic diff
beside the pull request's own `## Summary` and `## Testing` and is asked whether
the export moves in a way they do not state specifically (Griffin, 2026-11-05).
A described, intended change passes; an unexplained move fails, and so does a
move that only a general description covers. The check run is `semantic diff
(advisory)` on the measured commit, and nothing is posted to the pull request.
It is not in the ruleset, so merging still waits on `full / CI passed`, but a
`fail` is a red check, and a pull request is not armed over one.

    gh workflow run measure.yml --ref main -f ref=<pull request head> -f base=main \
      -f nordic=true -f r2025=true

with no `models` filter. Adding `-f scorers=mcp_answers_vs_ifc` keeps every model
and leaves the other scorers out, which is the cheap form of the same check.
Most output changes land on the BIM4LCA office (#1388, #1400, #1401 and #1405
move nothing else), so a run without it, or with a `models` list, has no check run
to read as a pass on a change it did not look at.

**Only a run of every open model writes the check.** That is a run dispatched
in this repository with a base, no `models` filter, and the BIM4LCA files and
the Revit 2025 models on; and it compares all 42 open models
(`OPEN_MODEL_NAMES` in `tools/re/semantic_diff.py`, a list that gains a name when
a fetcher gains a model, together with the dump case of
`tools/ci/measure-reference-models.sh`: an open model with no dump reads as a gap
and the check as NOT MEASURED, #1675; `tools/ci/check_semantic_models.py`, a CI
step, fails a pull request where the fetcher's list, its dump case and the list
disagree, and `--refusals` shows it failing on mutated copies). A run with a
filter, or `base=none`, gets its diffs in
the `semantic-diff` artifact and no check run, and says so in the step summary
of both its compare job and the Semantic check run: a narrower run's pass would
stand beside a fuller run's fail on the same commit, since the check has one
name. A run whose base is not main or an ancestor of main writes no check
either (`-f base=<the pull request's own head>` scores an empty diff, and its
pass would supersede an earlier fail on the same commit); the check's step summary
names the base. A run that was asked for everything and compared less (a model
whose dump is missing on one side because the server crashed on it, a diff that
failed, a group of changes dropped for size, sampled property sets that one dump
alone holds too often (see below), a count a diff does not give, a model not
fetched) writes a
check that is **NOT MEASURED at best**, naming each model and its own reason; a
warn or a fail found in what was compared stays. The check lands on the commit
Measure measured, which the compare job takes from the plan job's resolved refs
(a shard job runs the measured code, so its `commit.txt` is not trusted), and
which is found again through the API: the same-repository pull request whose
head or merge commit it is, or else the one open pull request that holds it (or
the pull request a maintainer names with `-f pr`, below),
since a head moves on after Measure starts (the MCP contract sync alone does).
The verdict stays on the commit that was measured, and reads the pull request's
Summary as it is then. If several open pull requests hold the commit, or it is a
fork's, or none holds it, the check is NOT MEASURED and says so, **an empty diff
included**: a pass needs that pull request first. Measure the head of the pull
request, not a branch name that has moved, and write the Summary before the run.

**Where to find the verdict.** The verdict is on the measured commit, which is
not necessarily the pull request's head, and a pull request's page and its checks
list show only the head's checks, so a `fail` can sit on an older commit where
nobody looks. Look it up on the measured commit (the commit the Measure run's
summary names as its head):

    gh api "repos/<repo>/commits/<sha>/check-runs?check_name=semantic%20diff%20(advisory)"

A later commit does not clear a fail: only a new score of the same pull request
does, which is a complete Measure run of its new head, and that run writes its own
verdict on the commit it measured. A NOT MEASURED check, on that commit or a later
one, does not clear a fail either: only a new pass or a new warn does, so read the
newest verdict that is one of those three. A filtered Measure run writes no verdict
at all, so a pull request that changes output needs its final unfiltered run (no
`models` filter), made on the code it is armed with (a clean merge of `main` on
top needs no new run, and the verdict stays on the commit it measured), and the
verdict that run writes is the one to read.

**The Summary must state each change specifically.** The agent that makes a
change also writes its Summary, so "changes how walls are drawn" could cover any
wall movement, a mistake included. Name which element classes or categories
change, which property or geometry, and how many where it was measured ("the 8
shape-edited floors of each office are drawn along their sloped top; 14 and 16
Basement walls now start at it"), and put measured figures in `## Testing`: the
check counts a figure stated there. A sentence that names an area or calls the
change an improvement covers nothing, and a finding it alone covers fails like an
unstated one. A figure that counts or totals what a stated change does (the
number of entities, of property values, of bodies of a source) is stated by the
change; one that moves and that nothing stated explains is not.

**A pass means the dumps agree, not that the exports are identical.** The dump
samples five elements per entity (the five lowest ElementIds): property sets,
types and placements are compared on those elements only, and a mesh vertex or
a profile point is not in the dump. The check's summary says so every time, and
Measure's `ifc.sha256` is what says that an export is identical.

- **What is compared.** The MCP server's dump of each openly licensed model
  (Core Interior, Einhoven, RE1, the BIM4LCA housing and office in concrete and
  timber, the Revit 2025 models), on
  both sides of the run: every element's row, the rooms' numbers and areas, the
  levels, the summary and the diagnostics, and the property and quantity sets,
  type object, placement and provenance of the sampled elements (the five
  lowest ElementIds of each entity). `tools/re/semantic_diff.py` is a pure
  function of the two dumps: elements added, removed and changed with their value
  before and after; the byte offsets inside `provenance` dropped; order ignored;
  values compared to the dump's precision, which is six decimals
  (`tools/re/mcp_client.py` rounds a float there before it writes the dump), so
  0.35 and 0.350001 are different values when a dump holds both and a change
  below the sixth decimal is not in a dump; whether an importer would notice is
  Jev's question; an empty object or list the same as
  no field; identical changes collapsed by the whole (path, before, after), so a
  bulk change of 400 walls is one line and a wall that gains another value is a
  line of its own. Its totals per IFC entity, its coverage block (how many
  elements' property sets both dumps hold) and its text summary are in the
  `semantic-diff` artifact, one `.json` and `.txt` per model.
- **What it cannot see.** A model with no dump on both sides is not compared (a
  base older than the server). A change to the property sets of an element the
  dump does not sample, and a change to a mesh vertex or a profile point, is not
  in the dump: a pass says the dumps agree, not that the exports are identical
  (Measure's `ifc.sha256` says that). A change that lands only on a release the
  open models do not cover (the 2015 to 2023 Areas of #1316 have no open model)
  shows nothing here.
- **What leaves the runner.** Only the diff of the openly licensed models. The
  held-out, spent, BIMcollab and rac_advanced models and Autodesk's samples and
  families have no dump, and the compare job fails if a model on that list
  (`RESTRICTED_PREFIXES`) or on neither list holds one; `jev_check.py` checks the
  names again before it sends anything. Beside the diff go the pull
  request's Summary and Testing and nothing else of it: the title, branch,
  number and the model's name stay out of the question. Element names and
  values are in it, and they can hold an ElementId (`Wall:Basic:20796`,
  `provenance.element_id`): what protects the data is that only openly licensed
  models have a dump, not that no identifier is sent.
- **Scoring.** `tools/ci/jev_check.py` merges findings that repeat across
  models, groups them by category into chunks of at most 8 findings and 16,000
  characters, and asks Jev `jev-1.13.0` (the version the PR queue pins) about
  each chunk with the two descriptions labelled A and B, the labels assigned at
  random per chunk from a seed of the run and the head commit. Each chunk also
  carries the first 2,500 characters (as sent) of the pull request's
  `## Summary` and of its `## Testing` as quoted data, with HTML comments, HTML
  element tags (`<br>`, `<details>`, `<span>`; angle-bracket text that is not an
  element, such as `<set>.<property>` or `Option<T>`, stays) and control,
  format and invisible characters (zero-width, variation selectors, fillers, the
  Braille blank) removed first (the pull request's
  text is untrusted: the state says it is the author's claim, and each question
  says it cannot change what is asked); the check's summary shows all of the
  text Jev read, so a person sees what it saw. Per finding, Jev chooses how they
  relate to the difference:
  stated specifically (the element class or category and the kind of change, or
  the figure), a figure that follows from a specific change they state, covered
  only by a general description, unstated, or only rounding, a reordering or a
  spelling. The probability of "general" and "unstated" together is the
  finding's score. Per chunk Jev rates how much an importer would notice, on
  five levels (0 to 4). A finding at 0.85 or more is a **fail** in a chunk rated
  1.5 or more, a **warn** in a chunk rated 1.0 or more, and nothing below that;
  else **pass**. The values are `THRESHOLDS`; the wording and the values were set
  on the calibration runs in #1419, and a change to either needs those runs
  again. A fail whose top finding is under 0.90 is asked again, up to twice
  more, and stands only if every answer is a fail (#1427: the same request has
  scored 0.84 and 0.86); one that does not stand is a **warn**, whatever its last
  answer, and a fail whose asking again fails (a time-out, the credit running
  out) stands on the answers it has. The summary says how many times a chunk was
  asked, and lists the fails' reasons before the warns', so the check's title is
  a fail's. A part of the diff that counts or totals elements (the diagnostics and
  the summary) is asked with the largest differences in the elements beside it,
  so that a count that follows from them can be told from one that does not; a
  list of text lines is shown by the lines that differ; and a log line whose
  words did not change and only its figures did is listed and not asked about,
  since its figures are counters of the same diff. A diff with no finding is a
  pass without a call to Jev and needs no Summary.
- **How to treat a verdict.** A `pass` needs nothing. A `warn` is answered in
  the pull request body: one line for each warned finding, saying what moved and
  why, with the evidence. A `fail` means the diff moves the export in a way the
  Summary and Testing do not state specifically: fix it by changing the code, or
  by stating the change in the pull request's Summary (which classes, which
  property or geometry, how many where measured, in the words of the finding;
  the check's summary says so on a fail), then measure the new head. A Summary
  that only names the area ("improves rooms") covers nothing. `NOT MEASURED` is
  neither: it names its cause, and the check is run again once the cause is gone.
- **NOT MEASURED, never a pass.** No key in the context when the diff has
  findings (an empty diff needs no call, so it can pass without one), a pull request from a
  fork that no maintainer named or no same-repository pull request that holds
  the measured commit, a
  pull request with no `## Summary` or an empty one (the template's comment
  alone) when the diff has findings, HTTP 402 or a 429 for exhausted quota (the
  credit is out; not retried), a key refused, a reply from another model than the
  pinned one or an answer whose probabilities do not add up to 1, a time-out or a
  service that stays busy after three tries, an error in the scoring (named by
  its type, never a message), a measured commit that is not a 40-character SHA, a
  diff with no model compared, any open model that is not compared in full (see
  above), a group of changes dropped from a diff for its size (over 20,000 groups
  in one model), sampled property sets that one of a model's two dumps alone
  holds too often (none held by both while either holds any, or more than a tenth
  of all of them held by one: the dump samples five elements per entity, the five
  lowest ElementIds, so a change that adds or removes elements of an entity moves
  the sample and a few held by one dump only are no gap, and the check's summary
  says how many there are), a measured commit that is not the commit the check is written on (the
  keyless run of a pull request that changes the check writes on the pull
  request's head, whatever commit Measure measured), a base that is missing or could
  not be checked against main, and any chunk not scored (more than 150 chunks, a run past 7
  minutes, or a chunk that does not fit in 16,000 characters as sent, a
  character outside ASCII counting six) when no scored chunk is a warn or a fail
  already. A fork's run and a run that was not dispatched are not NOT MEASURED:
  they post nothing (see the trust bullet). Run it
  again with `gh run rerun <semantic check run>`, or score a Measure run from
  main with `gh workflow run semantic-check.yml --ref main -f run_id=<Measure run
  id>`. A pull request from a fork is never found by its commit (#2225: GitHub
  does not tie it to the commit while it is open, and the check would not take a
  fork's anyway, since anyone can open one): its verdict says to name it, and
  names it while its head is still the measured commit, and a maintainer scores
  it by adding `-f pr=<number>`. The named pull request must be into this
  repository and hold the measured commit, and the check says whose it is and who
  last edited its description, when.
- **Cost.** Jev bills $0.042 per million input tokens; a diff of a few hundred
  kilobytes costs well under a cent, so the results are not cached (the Actions
  cache is not private to the workflows that write it, and the artifact of the
  run, kept 7 days, holds the result file).
- **The key and the trust.** `TYPESAFE_API_KEY` is a secret of the Actions
  environment `jev`, whose deployment branch policy allows only `main`. The
  scoring job is a `workflow_run` workflow, which always runs from main's
  definition, and it runs no measured code: it downloads the `semantic-diff`
  artifact and reads it as JSON. It scores only a Measure run whose event is
  `workflow_dispatch` and whose head repository is this repository: a pull
  request from a fork runs its own `measure.yml` and controls everything in its
  artifact, the measured commit included, so any other run posts nothing, with a
  notice. (A fork's `measure.yml` is not read by the job; main's workflow decides
  what it scores.) The Jev call does not follow a redirect, so the key goes to
  `api.typesafe.ai` and nowhere else. A pull request that changes the check runs the
  same job without the environment, so without the key, and writes its check on
  itself (NOT MEASURED where the diff has findings, a pass where it has none).
  The text of the diff and the pull request's Summary are data from files and
  from the author, so a crafted name or Summary could try to steer Jev: both go
  in as quoted state, the questions say neither can change what is asked, and
  the check is advisory for that reason; the diff itself is in the artifact for a
  human to read.
- **The check's conclusion.** pass is `success`, warn and NOT MEASURED are
  `neutral`, fail is `failure`: a red check on the measured commit, which an agent does not arm over
  and the watcher counts as failing, as intended.

## Sealed held-out pairs (W5, #1565)

W5 of `docs/release-1.0-criteria.md` counts a held-out pair only when its first
measurement meets W4, W6 and W7, so a pair that arrives before those pass on the
reference models is sealed until the final 1.0 check, never fetched or opened
before it.

- **Before any pair is sealed**, every GitHub App installed on the maintainer
  account is limited to the repositories it needs: one installed on all
  repositories can read the private copies as well. The same holds for each
  App installed later.
- **When a pair arrives** (a contributor's `.rvt` and its release's own IFC4 or
  IFC4X3 export, of Revit 2024 to 2027, under Apache-2.0, MIT, CC BY 4.0 or
  CC0, written `CC-BY-4.0` and `CC0-1.0`, each at a link that names a fixed
  version: a file at a 40-hex commit, raw or Git LFS media, a GitHub release
  asset, or a Zenodo record's file), seal it:
  `tools/ci/seal-holdout-pair.sh RELEASE NAME RVT_URL IFC_URL LICENCE CONTRIBUTOR`.
  It downloads both files to a temporary directory, hashes and counts them,
  uploads both unopened to the private repository `DrunkOnJava/rvt-rs-sealed`
  (its `sealed` release, as `<sha256>.rvt` and `<sha256>.ifc`), deletes the
  local copies and adds a row to `research/sealed-holdout-models.tsv`. It looks
  only at the first 64 KiB of each, to refuse what is not a pair: a project that
  is not an OLE2 file, an IFC that is not ISO 10303-21 of IFC4 or IFC4X3 naming
  Autodesk Revit of that release (a share page, a zip, another release's export
  or an IFC2X3 view), and a row the check would fail, a link to a branch or a
  share page among them. The final check fetches the files again, maybe months
  on, from the row's links. Where a link no longer serves the file the row's
  hash names, it will take the private copy instead (Griffin, 2026-11-08: a
  contributor can delete the repository behind a pinned link). The copy is
  uploaded, and each asset's digest checked against the hash it is named by,
  before the row is added, so no pair is listed without one. The script
  refuses to upload unless that repository is private: a pair's licence is the
  contributor's declaration, which the check reads only as a label, and the
  files embed Autodesk's template families, which no contributor's licence
  covers, so the copies are never made public or redistributed. The script
  needs `gh` signed in as the maintainer. The release is read
  from the IFC's exporter only: that the project was last saved by the same
  release is the contributor's word, since the `.rvt` is checked only as an
  OLE2 file. The registry takes no
  model without a stated licence, which the counts-only held-out lists do: a
  pair sealed for 1.0 must be one CI may fetch at the final check. Do not
  open either file, run a probe on it or read its IFC, here or on a runner.
  Commit the row in a pull request of its own and thank the contributor without
  quoting anything from the files.
- **The guard** is the PII guard job's `tools/ci/check_sealed_holdout.py`. It
  fails on a malformed row, on any tracked file other than the registry that
  holds one of its URLs or hashes, and on any tracked file that is not Markdown
  and names the registry or the private copies' repository, other than the
  seal script, the check and the check's own test. Docs may name both; they may
  not hold the registry's URLs. It sees only what is
  committed: a path built at run time, a glob over `research/` or a Measure run
  dispatched from an unreviewed branch are for review to catch.
- **The final check** is the only reader still to come, of the registry and of
  the private copies. A hosted runner cannot read a private repository without
  a credential, so that pull request also decides which one it uses. It is added when W4, W6 and W7 pass on the reference
  models, in a pull request that adds its Measure input to the guard's
  `ALLOWED`. It measures each pair once, counts
  only, and moves the pairs it measured to `research/holdout-models.tsv`, used.

## Measure's score cache

Measure runs about 40 scorers and four schema checks on every model, and most
pull requests move the export of only a few of them. A step whose inputs are as
they were in an earlier run takes that run's output from the score cache
(`tools/ci/measure-cache.py`) instead of running; exports, `rvt-info`,
`rvt-gltf`, the witness exports, diagnostics and probes always run. A hit
writes the cached output and a `<step> cached` line to the model's
`timings.log`; every output is the one a run would have written.

- **Key.** The sha256 of the step's name and arguments; the content of every
  file argument (the rvt-rs IFC without its `FILE_NAME` and `IFCOWNERHISTORY`
  lines, which carry the export time, so a rebuild that writes the same model
  hits; Revit's export; the glTF; the validation findings); the scorer and
  every module of `tools/re` and `tools/ci` it reaches by import, importlib
  path or name, and every file of `tools/re` and `tools/ci` that is neither Python
  nor a shell script (the requirements, the schemas: a shell script, such as the
  Measure script, changes a step's output only through its arguments, its
  environment and the files it is given, which the key hashes itself, and
  hashing the scripts reset every entry on 25 of 153 commits of `main` in 72
  hours); the value of every
  environment variable the scorers read (apart from the two that size the mesh
  cache), which is `PSETS_MISSING` for `psets_vs_ifc` and `qtos_vs_ifc`; the
  files a scorer reads that its arguments do not name (`qtos_vs_ifc`'s
  `diagnostics.json`, `unfilled_openings_vs_ifc`'s sibling Revit exports); the
  Python minor version (not the patch: a runner image moves it, 3.12.15 to
  3.12.16 in run 41769277902, which cost two of six shards every hit), the
  platform, the sha256 of `tools/ci/requirements-ifc.txt`, the installed
  version of every package it pins, the versions IfcOpenShell and numpy
  report, `RVT_IFC_FLAGS`, and the sha256 of `measure-cache.py` itself, so a
  change to what is kept or looked up starts a cache. Each entry therefore
  hashes the rvt-rs IFC, Revit's reference IFC (or the glTF), the command-line
  arguments, the scorer and its transitive `tools/re` and `tools/ci` imports,
  the environment variables they read and the library versions.
- **What is never cached.** A step whose closure lists or walks a directory,
  takes a directory from an argument, opens a file by a literal path, runs a
  program, draws a number or a date, reads the IFC's export time or reads an
  environment variable by a computed name, or one given a directory as an
  argument: the cache tells the reason in `score-cache-<shard>.log` and runs
  it. A new scorer that reads anything but the files it is given is run every
  time until `EXTRA_INPUTS` in `measure-cache.py` names what it reads. The
  audit reads whole modules, not calls: `ifc_common.siblings()` splits a path
  and lists a directory, so for six days after #1400 moved it there every
  scorer that imports `ifc_common` was `reads dirname` and no body scorer was
  cached (about 8,200 s of scorer time per side ran again on a warm run in which every lookup hit, 42992706693). `measure-cache.py` now allows the split
  and the listing in `ifc_common` and refuses a closure that calls `siblings()`
  unless `EXTRA_INPUTS` hashes the files it lists (`psets_vs_ifc` and
  `unfilled_openings_vs_ifc` do). A step
  is kept only if it finished with status 0 and neither its output nor any file
  it also wrote (the validation findings, the rules summary) is over 4 MiB or
  shows a failure a rerun could mend (`unreadable:`, a traceback, a
  `MemoryError`, a dead worker); `ifc_validate_summary.py --both` exits 1 when
  a check failed, where its separate runs print the failure and exit 0. An
  entry that lacks a file the step wrote is a miss.
  The held-out models, BIMcollab's and the pairs that were held out
  (`holdout-*`, `bimcollab-*`, `spent-*`: BIM Whale's AdvancedProject was spent
  and held out again on 2026-11-03), of which only counts leave the runner
  (`tools/ci/scrub-holdout-results.sh`), and `racadv-*` (Autodesk's rac_advanced
  sample against an IFC2X3 export with no licence, #1354, which also leaves the
  runner as counts only), are never looked up or stored, because
  the Actions cache of a public repository can be restored by a workflow that a
  fork's pull request changes: nothing the scrub removes may be in it, and a
  pair's results do not become safe by being spent. Each entry names its model,
  and the end of every run removes any entry that names one of those models or
  none and prints the entries by model prefix, so the saved cache is shown to
  hold none. That gives up caching a share of the work, not a small one: in
  the unfiltered run 41748430211 the 18 held-out models took 32.8 of the 119
  task-minutes of model steps (28%); they run only with `-f holdout=true`.
- **Where it lives.** Each shard of the run, whatever it is called, restores
  the newest `measure-scores-v2-main-<shard>.<side>-*` cache of its own side,
  or failing that of the other side (a run given `models`
  is the shard `all`, with a cache of its own,
  built by earlier runs of that kind). The side comes first because head and
  base export different files wherever the measured change reaches: a pair of
  runs whose second restored whichever side had saved last read 8% of its
  lookups as misses for that reason alone (run 42990521699). No build script of the measured ref runs
  in a shard (the Build job runs them, on a runner that holds no score cache),
  but its binaries and a probe's scorers do, with the cache writable. It is
  saved only where rust-cache is saved: the
  workflow dispatched from `main` and a side whose commit is on `main`'s
  history (`main`'s tip or an ancestor of it, whether the run named it `main`,
  left `ref` empty or gave its SHA: the plan job asks the compare API), because
  code of any other ref runs on the runner and must not write what a later
  `main` run reads. (Until a run that pinned its base to a SHA saved nothing,
  the cache of runs 42980660819 and 42983301930 was cold: 0 of 4,548 lookups
  hit.) A pull request run, and a run of any other ref, only reads. Keying on
  the scorers makes an entry reachable only by a run whose scorers, files and
  libraries hash alike, but that is not safe by construction: code of the
  measured ref that runs in the shard (its binaries, a probe's scorers) could
  rewrite the installed IfcOpenShell, which the key names only by version, and
  the cache would then hold what that run produced.
  That is why only `main`'s own code saves it. A run dispatched with `-f
  score_cache=<name>` reads and saves a cache of its own,
  `measure-scores-v2-x-<name>-<shard>.*`, from any ref (GitHub scopes a
  branch's caches to that branch, and the shared cache never reads the name);
  this is how a change to the cache itself is proved. `-f score_cache=off`
  runs every step as before.
- **Bounds.** Entries not used for 21 days are removed, then the oldest past
  256 MiB; a run saves a new cache only if it kept an entry, pruned one or
  refreshed one unused for three days, and
  `tools/maintainer/clean_caches.py` deletes the generations a newer one
  supersedes. An entry is a scorer's text output (kilobytes), so the cache is
  a few MiB, not GiB. `results/score-cache-<shard>.log` in the artifact lists every
  hit, miss, kept and uncached step with the first twelve characters of its key.
- **Checking it.** The run after a change to an export is the check that the
  key follows the IFC: its changed models miss and the rest hit. To check a
  change to the cache or to a scorer, run Measure twice on one branch with
  `-f score_cache=<name>` (cold, then warm) and once with `-f
  score_cache=off`, and `diff -r` the three results apart from `*.log`,
  `commit.txt` and `runner*.txt` (`diagnostics.json` is not left out: it is
  byte-identical across runs of one commit, and `qtos_vs_ifc` reads it); to
  check that a changed input misses, run the same name at two commits whose
  exports differ for some model, and the second must miss on the models that
  moved and hit on the rest, and diff clean against a run with the cache off
  at that commit; a warm run with `-f
  psets_missing=Pset_WallCommon.Reference` must miss `psets_vs_ifc` on every
  model and hit everything else.

## Measure builds each side once

The `Build` job of each side (`Build head`, `Build base`) builds what the
side's shards run: `rvt-ifc`, `rvt-gltf` and `rvt-info`, `rvt-rs-mcp` in a run
that scores the MCP server, and each `inputs.probe` example that exists at that
ref. It uploads exactly those files, with the commit they are of, as the
artifact `measure-bin-head` or `measure-bin-base` (kept 3 days), and every shard
of the side downloads it into `measured/target/ci`, checks the commit against its
own checkout of the ref, and sets the executable bit that artifacts drop. A
shard installs no Rust and restores no rust-cache, and the script it runs
(`tools/ci/measure-reference-models.sh`) never calls cargo. Before this each
shard of a commit missed the binary cache at once and built the same binaries
(over 36 dispatched runs Build was 150 of 720 job-minutes, #1457).

- **A missing optional file is not an error.** The script tests
  `-x "$BIN/rvt-rs-mcp"` and `-x "$BIN/examples/<probe>"`: a ref with no `rvt-mcp`
  crate leaves the server's answers NOT MEASURED on that side (a warning in the
  Build job), and a probe that does not exist at the base ref is skipped there
  (a notice).
- **A failed build** fails the run. That side's shards fail at the artifact
  download and the other side's still run (its results, and the `same-project
  gates` verdict, are not lost with it); Compare, which needs every shard, is
  skipped, so the run never reads as a pass. The gates' job still runs and
  writes the verdict as NOT MEASURED (`neutral`), or a failure if a result that
  did arrive fails, never a success; with no head result at all it leaves its two
  checks out. Read the Build job, not Compare.
- **A shard waits for both Build jobs**, since a matrix job's `needs` covers every
  leg: in a run with a base, the head shards start when the slower side has built
  (run 42093529476: 0.6 minute, 82 s against 54 s). With few or short shards that
  and the artifact hand-off lengthen the wall-clock; the job-minutes fall once a
  side has more shards than builds.
- **A ref that is not a full SHA** (`refs/pull/N/head`) is checked out as given by
  the Build job and by every shard; a shard fails if the ref moved between them,
  since the binaries and its source would be two commits.
- **The artifact names** match neither `measure-head-*` nor `measure-base-*`, the
  patterns Compare and the gates download; `gh run download -n measure-head`
  still names Compare's merged artifact.
- **`timing-build`** checks out `inputs.base || 'main'` as given when it
  starts, where the shards use the commits the plan job resolved. When those
  differ (`main` moved during the run) `Timing` warns in the log and under its
  table.

Measure also keeps the binaries its Build job makes (`rvt-ifc`,
`rvt-gltf`, `rvt-info`; and `rvt-rs-mcp` in a run that scores the MCP server,
under a key ending `-mcp`) under `rvt-bin-v2-<full SHA>-<OS>-<arch>-<toolchain
hash>-ci`, so every run that measures `main`'s commit as its base builds them
once (the build is about 70 seconds). What
the cache holds is a function of its key, the code of that commit built by that
toolchain, and only a run of that commit restores it, so a run of any ref may
save it (a pull request's run does not: its caches are its own). A ref that is
not a full SHA is built each time, the probe examples always are, and
`clean_caches.py` keeps the newest sixteen.

## Measure with research switches (#2265)

A change can sit behind a research switch, an `RVT_RESEARCH_*` variable that a
reader under `unstable-research` checks. Measure's `research_env` input turns such
switches on for the head side only: NAME=VALUE pairs a space apart, each name
`RVT_RESEARCH_` followed by capitals, digits and underscores, each value letters,
digits, dots, dashes and underscores. The plan job refuses anything else, and a
value with no pair, so the input carries nothing else into a job's environment,
and refuses it beside
`timing`, whose job runs both sides in one step.

- **Build.** The head side's `rvt-ifc`, `rvt-gltf` and `rvt-info` are built with
  `--features unstable-research`, and `rvt-rs-mcp` over `rvt/unstable-research`,
  so the MCP server's answers read what the exports read. Their binary-cache key
  ends in `-research`, so they never stand in for the default build or it for
  them.
- **Shards.** Each head shard writes the pairs to its job environment before the
  `Measure` step, and its summary names them. The base side exports as always,
  and its reused results do not depend on the input. So `base=main` scores the
  switch on against `main`.
- **Gates.** The measuring script compares nothing for either same-project gate
  in such a run, as in one with `ifc_flags` (`flagged_export`, which reads
  `MEASURE_RESEARCH_ENV`), and their verdict is NOT MEASURED
  (`same_project_verdict.py --research-env`).
- **Verdict.** `verdict.md` opens with the switches.

```sh
gh workflow run measure.yml --ref main -f ref=<branch or SHA> -f base=main -f nordic=true \
  -f research_env="RVT_RESEARCH_RENDERED_ASSETS=1"
```

## Projected graphs (#1335)

A native pass that reads a few fields of a large graph can decode it projected
(`native_parameters::decode_graph_projected`, `native_document::Options::graph_fields`):
every byte is read and checked as in the full decode, so the record is refused for
the same reasons, but only the listed fields are built. Each list is a `pub const`
beside the one function that reads the projected graph
(`Registry::ingest_binding_context`, `native_walls::wall_facts`,
`native_es_catalog::from_graph`), and a field that function comes to read must be
added to its list, because a field left out reads as absent without an error.
`probes/examples/probe_1335_projected_graphs.rs` imports the constants, decodes every
record both ways and runs those functions on both graphs.

A handle keeps the class plans of its decodes in one `native_class_plans::PlanCache`,
made once for each class and shared by every pass over the file and every thread of a
pass (#1829). What a projected decode keeps of a class is worked out once for each pass
(`PlanCache::keeping`). Each table holds at most `PLAN_CACHE_COST` (a unit for each
field of a plan's chain, and 8 for each entry), and what would take it past that isn't
kept, so what a schema can make it hold is bounded, and since a decode with no plan
makes its own, what it holds cannot change a graph. The same probe decodes every record
through a shared cache and through one that holds almost nothing, and every 16th on
eight threads at once through an empty one, and compares each with the decode that
makes its own plans; it also prints what a file makes the shared cache hold. That shows
a shared cache equals a fresh one; that a decode without a cache equals the one before
the cache existed rests on the exports' byte identity in Measure.

Run the probe (`-f probe=probe_1335_projected_graphs`) after any change to a list, to a
reader or to the plan cache: it exits 1 where anything it compares differs.

## Dependencies and the MSRV

`rust-version` in `Cargo.toml` is the oldest stable Rust the crate builds on, and
the MSRV job in CI checks every target (`cargo check --all-targets`) on exactly that release. It is one of the jobs
`full / CI passed` requires, named `full / build + real files / ubuntu-24.04 / msrv` on a pull request so that
the name does not change when the release does. The MSRV is never lower than the
floor the 2024 edition sets (1.85), and it moves up when a dependency worth
taking needs a newer compiler: quick-xml 0.42 needs 1.86 and earcut 0.4.10 and
later call `is_multiple_of`, which is stable from 1.87, so the MSRV is 1.87. It
is raised in a minor release, never in a patch, and the CHANGELOG says so.

A Dependabot pull request that fails the MSRV job cannot merge as it is. Either
the MSRV is raised in the same pull request, with the reason and the crates it
unblocks in the description, or the update is held with a comment in
`Cargo.toml` naming the release it needs. earcut declares no `rust-version`, so
Cargo's MSRV-aware resolver cannot warn about it: the MSRV job is the only check.
Raising the MSRV also brings the lints that need it (at 1.87, clippy's
`manual_is_multiple_of`), which the same pull request fixes.

A dependency of a parser (quick-xml, flate2, encoding_rs, cfb) is measured, not
only built. Run Measure with `-f families=true` (see
[`CONTRIBUTING.md`](../CONTRIBUTING.md)): it diffs `rvt-info`'s output on the six
reference models and the eleven Autodesk families, which is the only place the
PartAtom reader is measured, since the IFC export never reaches it. For the
PartAtom reader, dispatch `fuzz.yml` on the branch as well
(`-f target=fuzz_part_atom -f duration_seconds=300`), and cite both runs in the
pull request.

## The workflows' Rust setup

Every job that needs Rust installs it with `.github/actions/setup-rust`
(`toolchain`, one `component`, one `target`, and `make-default: "false"` for a
toolchain a job only names with `cargo +<toolchain>`), and the three jobs that
build the viewer's WASM install wasm-pack and the wasm-bindgen CLI `Cargo.lock`
pins with `.github/actions/wasm-tools`. The release workflows use them too, so
a change there is a change to the release path. A dated nightly stays in the job
that uses it, not in the action.

The action sets `CARGO_INCREMENTAL=0` and `CARGO_TERM_COLOR=always` and makes the
toolchain rustup's default, exactly as the copies it replaced did, and that is
not tidying: Swatinem/rust-cache hashes the default toolchain's `rustc -vV` and
every `CARGO*`, `RUST*`, `CC*`, `CXX*`, `CFLAGS` and `CMAKE*` environment variable
into its key. A different default toolchain or a different variable in a job
that restores a cache starts that job from an empty cache. A change to either
action is judged by the key the job's rust-cache step logs before and after.

### The cargo tools CI installs

`ci.yml` installs `cargo-nextest`, `cargo-semver-checks`, `cargo-public-api`,
`cargo-deny` and `cargo-audit` through `.github/actions/install-cargo-tool`
(`crate` and one `version`, as `MAJOR.MINOR.PATCH`). It runs
`taiki-e/install-action` and, if that fails, builds the same version from
crates.io with `cargo install --locked --force`: on 2026-11-09 GitHub's release
host answered 504 for hours and `install-action`, whose own fallback
(`cargo-binstall`) fetches from the same host, failed `cargo-nextest` on
macos-26 with nothing tested (#1585). The source build runs only then, and a
version that does not exist, or a crate that does not build, still fails the
job. To add a cargo tool, call the action with its pinned version; a tool that
is not a crate (shellcheck) or that a workflow other than `ci.yml` installs
(`scheduled-checks.yml`, `fuzz.yml`, `release-binaries.yml`, the `wasm-tools`
action) still uses `install-action` alone, and a long outage fails those jobs:
rerun them with `gh run rerun --failed` once the host answers again.

## Releases

Tags `v*` are protected by the `release-tags` ruleset: only a maintainer can
create one, and none can be moved or deleted (the ruleset's bypass list is the
repository administrator role, which a release never uses). Pushing a tag runs
the publish workflow, whose first job refuses a tag that is lightweight, not
verified as signed, on neither `main` nor a `hotfix/*` branch, out of step with
a version file, or on a commit whose `CI passed` is red or that CI never ran on
(RELEASE.md, step 10). Then it
builds and verifies the wheels and, through the
release-binaries workflow, the CLI archives and the container image, and
publishes them with build-provenance attestations (the release page's wheels
and sdist are checksummed and attested with the archives, #1466). Pushing the tag is the
release decision, so the run asks for no approval: the `crates-io` and `pypi`
environments accept only `v*` tags, with no administrator bypass, and the PyPI
job and the release binaries wait for the crates.io job, so no channel ships
a version crates.io lacks. Each release is described in
the release notes and the CHANGELOG, its milestone is closed, and the issues
still open move on.

crates.io and PyPI accept the publish workflow through trusted publishing, so no
token is stored, and a tag release fails when crates.io refuses it (C3). Each
registry needs its trusted publisher configured on its side once (repository
DrunkOnJava/rvt-rs, workflow `publish.yml`, environments `crates-io` and
`pypi`); crates.io needs one for each of its crates, `rvt` and the MCP server's
`rvt-rs-mcp`, which is added after that crate's first version is published by
hand; the workflow publishes `rvt-rs-mcp` only once the repository variable
`PUBLISH_RVT_RS_MCP` is `true` (RELEASE.md, step 8). Confirm it before pushing a
tag; `.github/workflows/publish.yml` lists the settings.

## Security and automation settings

Configured on the repository, with the rulesets kept as code in
[`.github/rulesets/`](../.github/rulesets/):

- Private vulnerability reporting, secret scanning with push protection,
  Dependabot alerts and security updates are on. Dependabot opens weekly version
  updates for Cargo (the crate, the fuzz workspace and `tools/ci/witness-ifc-lite`),
  GitHub Actions (the workflows and the composite actions under
  `.github/actions`), the viewer's npm packages, the Python packages CI pins in
  `tools/ci/requirements-*.txt` and the Codespaces notebooks pin in
  `.devcontainer/requirements-jupyter.txt`, the base images of
  `docker/Dockerfile` and `.devcontainer/Dockerfile`, and the Dev Container
  Features `.devcontainer/devcontainer.json` installs, with minor and patch
  updates grouped; major updates arrive one at a time and are migrated by hand
  when they need it. A release
  waits three days (seven for a major Cargo or npm one) before it is proposed, and commit
  titles read `build(deps): ...`. The witness's `ifc-lite-core` is never
  proposed: it is pinned to an exact version on purpose, as a different version
  is a different witness.
- CodeQL (`.github/workflows/codeql.yml`) analyses the workflows, the
  viewer's TypeScript and JavaScript, the Python bindings and the Rust crate,
  on every push to main, weekly, and on every ready pull request that changes
  more than documentation (`**.md`, `docs/`, `reports/`, `changelog.d/`): a
  draft's jobs are skipped and its analysis starts when it is marked ready
  (#1457). Each `Analyze (<language>)` job writes its SARIF and uploads it in a
  step of its own that may fail without failing the job; a failed upload leaves
  the SARIF as the artifact `codeql-sarif-<language>` (7 days), and the job
  `Analyze upload retry` uploads what it finds once more, with the leg's
  category, analysis key and matrix, in a job of its own because codeql-action
  refuses a second upload of one category in a job (#1499). A file code
  scanning rejects fails the retry and the run, and so does a kept SARIF whose
  language the retry job has no step for: adding a language to the matrix means
  adding its upload step there. The default setup stays
  off: it cannot scan Rust, and GitHub refuses an advanced setup's results
  while it is on.
- Every action is pinned to a full commit SHA and the repository requires it.
  The default workflow token is read-only.
- Deleting or force-pushing `main` is blocked.
- PyPI publishing uses OIDC trusted publishing, so no PyPI token is stored. The
  `crates-io` and `pypi` environments accept only `v*` tags, with no
  administrator bypass, and PyPI's job follows the crates.io job. `testpypi` accepts
  `v*` tags and `main`; a dry run from another branch is refused until its
  name is added to the environment's deployment policy. The repository stores
  no Actions secrets.

To re-apply a ruleset from its file:

```bash
gh api -X PUT repos/DrunkOnJava/rvt-rs/rulesets/<id> --input .github/rulesets/main-protection.json
```

## Housekeeping

At every release, and at least monthly, run
`python3 tools/maintainer/audit.py`. It is read-only, checks most of the list
below against the repository and exits 1 if any check fails, and each failing
line names what to fix (its rulesets check needs an admin token). The list:

1. Every open issue has its labels (rule 2 of Triage) and, where it has acceptance criteria, a
   milestone; closed milestones have no open issues.
2. No stale branches remain on the remote (`delete_branch_on_merge` is on; a
   branch of a closed pull request is deleted with a note where its commits
   stay reachable from the pull request's head). A research or Measure branch
   with no pull request is kept while an open issue, an open pull request or a
   discussion names it, since someone may have been pointed at it to run a probe
   or fetch a build, and while a report names it in backticks or its reproduce
   commands dispatch from it (`--ref <branch>`; a dispatch needs a branch or
   tag). Otherwise, a week after its last commit, its tip is pushed to
   `refs/archive/<date>/` on GitHub, which keeps it off the branch list, and into
   a git bundle the maintainer keeps, with a list of its commits, and the branch
   is then deleted; a new branch from the archive ref brings it back. The audit
   lists such a branch once its last commit is more than 7 days old. Before
   archiving one by hand, search the open threads for its name as the audit does.
   Until 2026-11-27 the audit kept every branch whose name carried an open
   issue's number (#1525); on that day that covered 13 branches no open thread
   named, 10 of them `measure/*` scaffolds of runs already read. A commit a report's reproduce commands cite (`-f ref=<sha>`)
   that no branch, archive ref or pull request head reaches, such as the head
   of a branch rebuilt before it landed, is pushed by hand to
   `refs/archive/<date>/cited/<first 12 characters of the sha>` so GitHub
   keeps it. The PII guard job's `tools/ci/cited-commits.py` fails only on a
   cited commit GitHub does not have at all; whether a ref reaches it is not
   checked automatically.
3. The Actions cache is under its 10 GB limit. `python3
   tools/maintainer/clean_caches.py` (a dry run; `--delete` acts, and
   `scheduled-checks.yml` runs it with `--delete` every day) removes the
   caches of closed pull requests and deleted branches, and `main`'s superseded
   rust-cache generations, CodeQL overlay base databases (per CodeQL version) and
   the RE1 models' cache (keyed by the sha256 of `research/re1-models.tsv`):
   a new lockfile saves a new cache under a new key, each CodeQL analysis of
   `main` saves a new base database, and a changed pin list saves a new RE1 key,
   and the old ones are never read again.
   `main`'s newest two generations of each family, live branches' and open pull
   requests' caches are kept. The cache is evicted least recently used first at
   its limit, so a key read only once a night does not last: Fuzz's corpus is an
   artifact for that reason (`fuzz.yml`). A night that cannot read the corpus
   (three tries) warns, starts from the seeds and saves nothing, so the corpus it
   could not read stays the newest. With no open pull request the cleaner deletes
   nothing and exits 0 with a notice, because that list cannot be told from an
   empty reply.
4. Workflow runs on `main` are green. A red check is a defect to fix, or an
   issue to file with its cause, and a check that fails only because a service
   is down reports "not measured" rather than failing. A "not measured"
   warning that is on every run of a job for a day (three runs or more) opens
   an issue under `scheduled:not-measured-<what>`
   (`tools/ci/not_measured.py`, in `scheduled-checks.yml`, reading `main`'s runs
   of `ci.yml` and the daily runs of `scheduled-checks.yml`). That workflow also
   audits the three lockfiles (the root's, the fuzz workspace's and the
   witness's) for advisories every day and builds the docs on a floating
   nightly every Monday, and Corpus nightly and Performance Budgets report
   through the same piece: a failed job opens an issue under
   `scheduled:<job name>`, or leaves the open one alone, and never comments.
5. Open Dependabot and code scanning alerts are triaged, each fixed or
   dismissed with a reason, and Dependabot watches every lockfile (a pip
   requirements file pinned with hashes among them), Dockerfile, composite
   action and devcontainer in `.github/dependabot.yml` (the audit lists what
   is missing).
6. Discussions and community pull requests have an answer.
7. The rulesets and settings still match their files.
8. [`release-1.0-criteria.md`](release-1.0-criteria.md) agrees with the
   1.0.0 milestone: every open issue under it serves a requirement on the
   page (the audit checks this, and that no pull request sits in the
   milestone), and every status links evidence that is still current.
