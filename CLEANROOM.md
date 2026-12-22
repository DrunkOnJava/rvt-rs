# Clean-room policy

rvt-rs is a clean-room implementation of a reader for the Autodesk
Revit on-disk format. Every byte-level finding in the repo must be
derived from **public** sources and state the sources it rests on. This
document states the policy in enforceable terms so contributors and
auditors can verify.

## Accepted sources

Any of these are fine for contributors to use when adding new
findings or decoders:

1. **Public byte observations.** Opening a Revit file in a hex
   editor and documenting what the bytes look like. The file itself
   can come from anywhere — Autodesk's public sample library
   (phi-ag/rvt corpus), files the contributor created themselves,
   or files a user has explicitly authorized sharing. The
   observations are independent of any Autodesk source code.
2. **Publicly-shipped symbol tables.** `RevitAPI.dll` is distributed
   by Autodesk as part of the publicly-downloadable Revit SDK /
   NuGet package. Its **exported C++ symbol list** (names + mangled
   type signatures) is a legitimate public reference. We use it
   to cross-check that class names we extract from
   `Formats/Latest` match the names Autodesk's own library uses.
   This is the same basis researchers have used for openly-published
   RVT research since at least 2014.
3. **Previously-published reverse-engineering work.** Apache Tika's
   Revit metadata extractor, chuongmep/revit-extractor (Python),
   the phi-ag/rvt project, and academic papers on Revit forensics
   are all public sources whose findings can be referenced.
   Contributors should cite the source in the PR description. A third
   party's capture of Revit API output is such work (the maintainer's
   decision of 2026-11-05): it is cited and used to know where to look, a
   value lands only when bytes of files CI can fetch, with Revit's own export
   or saved geometry, confirm it, and a claim only the capture supports is
   recorded as reported, not measured.
4. **IFC / buildingSMART specifications.** Freely published by
   buildingSMART International. Fair to use for IFC export
   mapping decisions.
5. **Autodesk's open-source IFC exporter,
   [`revit-ifc`](https://github.com/Autodesk/revit-ifc)** (LGPL v2, as
   its README states), for **what Revit's own IFC export writes**: how
   it forms an identifier, which entity or relationship it writes for
   an element, which value it takes. It is an add-in on Revit's public
   API and documents the export, not the file format, so findings about
   the bytes of a Revit file still come from sources 1 to 3. Read it,
   never copy it: cite the file and class, describe the behaviour in
   your own words, and write the code from that description. Copying or
   translating its code would bring its licence into this Apache-2.0
   tree. Constants and short strings the exporter feeds an identifier
   (a sub-element index, a hash key's wording) may be reproduced where
   the same identifier needs them. Every such finding is checked
   against Revit's own export of a real model before it lands.

## Forbidden sources

Do not use these. Findings derived from them will be rejected at PR
review and, if merged accidentally, removed in a subsequent commit
with the originating contributor's history preserved.

1. **Autodesk SDK source code.** Revit SDK headers / samples
   beyond the publicly-documented API surface are off limits.
   Using `RevitAPI.dll`'s **symbol exports** is fine (§Accepted
   sources); reading its **disassembly** is not.
2. **Open Design Alliance (ODA) SDK source.** The ODA
   `drwBimRv` / `drwDgnDb` / equivalent internals are
   commercial-licensed. Do not copy, paraphrase, or translate
   them.
3. **Leaked internal documentation.** Format specifications
   obtained through unauthorized means (breaches, disclosures,
   internal Autodesk documents not published on public channels)
   must not be used.
4. **NDA material.** If any contributor has signed an NDA with
   Autodesk, ODA, or a related party that covers Revit internals,
   they cannot contribute findings that their NDA covers. They
   remain welcome to contribute to non-NDA-covered areas (tests,
   CI, docs, tooling that doesn't require NDA knowledge).
5. **Decompiled internals beyond public symbol exports.** IDA /
   Ghidra output from `RevitAPI.dll` is only permissible at the
   level of "what functions does it export and with what
   signatures" — the data that appears in the DLL's public export
   table. Reconstructed pseudocode of internal functions is not
   accepted.

## Contributor declaration

When opening a non-trivial PR that adds format-level findings, the
contributor confirms the following in the PR description:

> "The changes in this PR are based on [list of sources from
> §Accepted sources]. I have not used Autodesk SDK source, ODA SDK
> source, leaked internal documentation, NDA material, or
> decompiled internal Revit implementation code beyond public
> symbol exports, and I have not copied or translated code from
> revit-ifc."

A one-sentence equivalent is fine. The point is that the finding's
provenance is on record.

For routine PRs (docs, tests, refactors, tooling), this declaration
isn't required — it applies specifically to format-RE findings
(§Q-addenda in the recon report, new `FieldType` variants, walker
improvements, element decoder additions).

## Handling suspicious contributions

If a reviewer has reason to believe a PR's findings come from a
forbidden source, the reviewer:

1. Asks the contributor privately (not in the public PR) to
   confirm the source. Respects that contributors may have
   legitimate NDA constraints preventing disclosure of specific
   details.
2. If source cannot be confirmed as an §Accepted one, the PR is
   declined and the finding does not land. The contributor is not
   blocked from future work on non-RE parts of the project.
3. If a finding later turns out to have come from a forbidden
   source after merging, the commit is reverted, the affected
   code paths are re-derived clean-room by a different
   contributor, and the project posts a correction note.
   The different contributor can be an AI agent in a session of its
   own that is given neither the source nor the code it replaces and
   cannot reach them there, as long as what it was given and what it
   did are on record (the maintainer's decision of 2026-12-21).

## Correction notes

**2026-12-21: how rvt-rs knows that streams are stored in pages.** The
commit that added this rule (`5fba7ec9`, 2026-08-28) and four notes of
that week cited another project's analysis of ODA's loader, and named a
class of ODA's library. The function that cut the pages had that
project's name for it. An analysis of that library is not an accepted
source, so neither it nor code written with it at hand should have come
in. It was cited for three things:

- the size of a page, 65,249 bytes of which the last 353 are not data.
  @STE1200 had reported the same a week earlier in
  [Discussion #112](https://github.com/DrunkOnJava/rvt-rs/discussions/112),
  checked against the checksums that two Revit files hold of their own
  data. That report says the numbers also agree with that other
  project's, so nothing below rests on it;
- that a last, shorter page is kept whole;
- which streams are stored in pages.

[RE-518](reports/element-framing/RE-518-stored-pages-from-bytes.md) now
derives all three from the bytes of public files: the size by trying 5.7
million layouts blind on each of two files, the last page and the
streams by the files' own checksums.

The code is written again too. A separate AI agent, Google's Gemini
Helium, worked the layout out from the stored bytes of 15 public files
and wrote `src/stream_layout.rs`. It was given neither the August code
nor its source, the system kept it from reading this repository, and the
log of its steps shows no use of the web. The August code has been public
since 0.2.0, so it can't be shown that the model never met it in
training; it says it did not recognise the layout. Its brief was written
by the maintainer's agent, which had read the August code. RE-518 prints
the brief and links a list of the agent's steps.

The August code that held the layout is gone, with the citations. The
functions from that week that say when to apply it
(`prepare_stream_for_inflate` and the `inflate_stream_*` functions)
stay. Releases 0.2.0 to 0.29.0 hold the August code.

Two streams, `Global/History` and `Global/PartitionTable`, are shorter
than a page in every file we have, so the rule does nothing to them and
nothing tests it there. A search of the repository for that project, for
ODA and for its class names finds that analysis cited nowhere else. The
project it belongs to is also listed as a
possible second reader, from its README alone, in
`research/witness-registry.json` and `docs/verification-protocol.md`.

## Why this matters

- Trust with the Autodesk / ODA / buildingSMART ecosystem. A
  project that scrupulously respects IP boundaries is more
  credible and less likely to invite litigation threats.
- Downstream users can ship rvt-rs in commercial products. The
  Apache-2.0 license and recorded clean-room provenance are meant to
  keep viral-license and IP-contamination risk low; no process can
  rule such risk out, which is why the legal posture below asks users
  with specific constraints to take their own advice. Reading
  revit-ifc for what the export writes, and never copying its code,
  is part of that discipline.
- Contributors who want to work on the project without signing an
  NDA get a clear path.

## Legal posture

rvt-rs is intended as a clean-room interoperability implementation.
It does not use Autodesk/ODA SDK sources, leaked documentation, or
decompiled proprietary implementation code. **Users with specific
legal constraints should evaluate the project with their own
counsel.** This document describes process and discipline; it is
not legal advice.
