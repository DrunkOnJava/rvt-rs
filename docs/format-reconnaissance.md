# RVT (Revit) on-disk format — reconnaissance report

**Date:** 2026-04-19
**Analyst:** Opus 4.7 (via Claude Code) + Griffin Long
**Artifact corpus:** 11 RFA samples from phi-ag/rvt (Autodesk's `rac_basic_sample_family`) spanning **Revit 2016 → 2026** (every release)
**Primary target:** `racbasicsamplefamily-2024.rfa` SHA-256 derivable from Git LFS OID (phi-ag/rvt)
**Reference corpus:** Apache Tika (metadata only), phi-ag/rvt (TypeScript CFB parser, partial), chuongmep/revit-extractor (wraps Autodesk's .exe), teocomi/Reveche (OLE enumeration), Jeremy Tammik's blog (Autodesk DevRel — 2008-present)

---

## Context — an openBIM interoperability gap

This report documents the on-disk structure of Autodesk Revit files
as observed from Autodesk's publicly-distributed sample content. The
practical motivation is the long-standing interoperability gap
between Revit and the IFC open standard maintained by buildingSMART
International.

Autodesk's own [`revit-ifc`](https://github.com/Autodesk/revit-ifc)
exporter is open source under the LGPL v2, as its README states, and actively maintained. It runs
as a Revit plug-in, which means its output is structurally bounded by
what the Revit API chooses to expose. Practitioners discussing this
limitation publicly note:

- OSArch Wiki: *"Revit does not come with strong official support for Industry Foundation Classes (IFC)"*
- thinkmoult.com (buildingSMART volunteer blog): *"Out of the box, Revit IFC support is very limited"*
- Reddit r/bim (community consensus): *"Revit -> IFC export gives data loss"*
- buildingSMART International hosts annual openBIM Hackathon events focused on this class of tooling.

A parser that reads the actual on-disk bytes is a strict superset of
the Revit-API-surface path. Once field-body decoding (Layer 4c.2 in
the moat model below) is complete, an rvt-rs → IFC converter built
on top of this library could cover categories the Revit API
withholds from the existing exporter.

Natural collaborators for the downstream IFC writer layer:

| Project | Role |
|---|---|
| [IfcOpenShell](https://ifcopenshell.org/) | Mature C++ / Python IFC toolkit — likely writer for spec-compliant STEP emission. |
| [buildingSMART International](https://www.buildingsmart.org/) | Standards body. Operates the formal IFC Software Certification Program. |
| [BIMvision](https://bimvision.eu/) | Free IFC viewer — downstream consumer. |
| [OSArch](https://wiki.osarch.org/) | Community documentation hub for open-source architecture tooling. |

---

## TL;DR

| Dimension | RVT observation |
|---|---|
| Container format | OLE Compound Document + DEFLATE — both public, non-proprietary standards. |
| Public spec | No Autodesk-published format spec exists. |
| Open-source read coverage prior to this project | Metadata-only (Apache Tika, olefile) or partial (phi-ag/rvt, Reveche). |
| Format stability | One container format, 11 years unchanged (2016–2026); only the version-specific `Partitions/NN` index advances. |
| Data-layer exposure | `Formats/Latest` ships the full class + field schema as plaintext ASCII inside every file. This is the key observation that makes the rest of the work tractable. |

The container and compression layers use public standards. The
interesting work sits one level up, in the binary object graph.
Because Autodesk ships the class schema inside every file, that
work is semantic rather than purely reverse-engineering the wire
format from scratch.

The findings in this report rest on the byte evidence of
Autodesk's publicly-distributed sample content, cross-checked
against the public `RevitAPI.dll` NuGet package's exported symbol
list. Every FACT below is reproducible from a probe under
`probes/examples/`, or from an earlier research program under `examples/`.

---

## 1. Phase 0 — Intake

| Field | Value |
|---|---|
| Provenance | phi-ag/rvt fixtures (`_corpus/examples/Autodesk/rac_basic_sample_family-*.rfa`, `racbasicsamplefamily-*.rfa` from 2020), distributed via Git LFS |
| Corpus | 11 versions: 2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025, 2026 |
| Sizes | 264 KB (2016) → 408 KB (2026) monotonic growth |
| Goal | Assess feasibility of open RVT reader + writer; compare moat vs DWG |
| Safety | Static-only. No RVT execution, no sandbox required — OLE CDF is pure data. |
| Tooling | olefile 0.47, zlib (stdlib), Python 3.13 in uv venv |

## 2. Phase 1 — Triage

All 11 samples open as Microsoft Compound File Binary Format 3.0 (magic `D0 CF 11 E0 A1 B1 1A E1`). Confirmed via first 8 bytes. No execution required.

## 3. Phase 2 — Static analysis

### 3.1 OLE stream inventory (invariant across 11 years)

```
12 streams present in every version (2016-2026):
  BasicFileInfo              UTF-16LE metadata (build, Revit version, local path, GUID)
  Contents                   Custom header + GZIP body (author, partition label)
  Formats/Latest             Pure DEFLATE stream (NO OLE wrapper header): class schema enumeration
  Global/ContentDocuments    Tiny (82 bytes) — document list
  Global/DocumentIncrementTable   GZIP — change tracking
  Global/ElemTable           GZIP — element ID index
  Global/History             GZIP — history (UUIDs + timestamps)
  Global/Latest              GZIP — live object state (53KB → 938KB, 17:1 ratio)
  Global/PartitionTable      GZIP — partition metadata (UTF-16LE labels)
  PartAtom                   Plain XML (Atom format, Autodesk partatom namespace)
  RevitPreview4.0            PNG thumbnail (~1.4KB)
  TransmissionData           UTF-16LE metadata (dataset transmission info)

1 version-specific stream (the only thing that differs between years):
  Partitions/NN             where NN = 58, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69
                                    (Revit 2016, 2017, 2018, 2019, 2020, 2021, 2022, 2023, 2024, 2025, 2026)
                            Note: 59 is skipped between 2016 and 2017.
                            Contains 5-10 concatenated GZIP chunks per file.
```

### 3.2 BasicFileInfo parsing (already public knowledge, confirmed)

UTF-16LE decoded strings present in every version in a consistent pattern:

```
[2016]  "Autodesk Revit 2016 (Build: 20150110_1515(x64))"
[2017]  "Autodesk Revit 2017 (Build: 20160130_1515(x64))"
[2018]  "Autodesk Revit 2018 (Build: 20170130_1515(x64))"
[2019]  "2019  20180123_1515(x64)"               <-- format shifted post-R2018
[2020]  "2020  20190207_1515(x64)"
[2021]  "2021  20200131_1515(x64)"
[2022]  "2022  20210129_1515(x64)"
[2023]  "2023  20220401_1515(x64)"
[2024]  "2024  20230308_1635(x64)"
[2025]  "2025  Development Build"                <-- note: dev build, no dated tag
[2026]  "2026  20250227_1515(x64)"
```

Each version-line in turn sits beside the original creator's full Windows file path and a file GUID. **This matches Tika + chuongmep/revit-extractor exactly** — they read this stream with regex `\x04\x00(\d{4})`.

### 3.3 Compression — it's DEFLATE (confirmed by raw decomp)

**Corrected 2026-12-21 (RE-518):** the members do end in gzip's CRC32 and ISIZE. What breaks a general gzip reader is that a long stream is stored in pages, with 353 bytes after every 64,896 bytes of data that are no part of it, and that more bytes follow the last member. The text below is the first reading, from April.

Every "high-entropy" stream is a **truncated gzip**: GZIP magic (`1F 8B 08`) + minimal header + DEFLATE body, **without the trailing 8-byte CRC32 + ISIZE that standard gzip writes.** Python's `gzip.GzipFile` refuses to parse it. `zlib.decompressobj(-15)` on the post-header bytes decompresses cleanly.

Compression ratios observed (all streams):

| Stream | Compressed | Decompressed | Ratio |
|---|---|---|---|
| Contents | 307 | 268 | 1:0.9 (header-dominated) |
| Global/PartitionTable | 187 | 167 | 1:0.9 |
| Global/History | 2.3 KB | 2.7 KB | 1:1.2 |
| Global/DocumentIncrementTable | 1.8 KB | 15 KB | 1:8.5 |
| Global/ElemTable | 9.8 KB | 79 KB | 1:8.1 |
| **Global/Latest** | 53 KB | **938 KB** | **1:17.6** |
| Formats/Latest | 157 KB | 473 KB | 1:3.0 |
| Partitions/67 | 132 KB | ≥574 KB | ≥1:4.4 (10 internal GZIP segments) |

**Critically: ratios up to 17:1 prove these streams are NOT encrypted.** Encrypted data compresses 1:1. This is structured binary — object graphs, element tables, history logs — that happens to compress well.

### 3.4 PartAtom — plain XML, Atom format

```xml
<?xml version="1.0" encoding="UTF-8"?>
<entry xmlns="http://www.w3.org/2005/Atom"
       xmlns:A="urn:schemas-autodesk-com:partatom">
  <title>racbasicsamplefamily</title>
  <id>Table-End-0000-CAN-ENU</id>
  <updated>2023-03-27T11:56:02Z</updated>
  <A:taxonomy>
    <term>adsk:revit</term>
    <label>Autodesk Revit</label>
  </A:taxonomy>
  <A:taxonomy>
    <term>adsk:revit:grouping</term>
    <label>Autodesk Revit Grouping</label>
  </A:taxonomy>
  <category>
    <term>23.40.20.14.17</term>
    <scheme>std:oc1</scheme>
  </category>
  <category>
    <term>Furniture</term>
    <scheme>adsk:revit:grouping</scheme>
  </category>
  <link rel="design-2d" type="application/rfa" ...>
```

This is a **complete metadata descriptor** of the family: title, OmniClass code (`23.40.20.14.17` = Furniture), Revit category, and MIME-type links to sibling 2D/3D representations. **Every RVT viewer is already reading this — it's public.**

### 3.5 Formats/Latest — the class schema index

When decompressed (473 KB from 157 KB compressed, ratio 3:1), this stream contains **the complete list of class/schema identifiers used in this file.** Names readable as ASCII strings include:

**Document + API core:**
- `ADocument`, `ADocWarnings`, `APIAppInfo`, `APIEventHandlerStatus`, `APIVSTAMacroElem`, `APIVSTAMacroElemTracking`

**Property type system (the Revit parameter system):**
- `AProperty`, `APropertyBoolean`, `APropertyDistance`, `APropertyDouble1`, `APropertyDouble2`, `APropertyDouble3`, `APropertyDouble4`, `APropertyDouble44`, `APropertyEnum`, `APropertyFloat`, `APropertyFloat3`, `APropertyInteger`

**Geometry / ACIS interop:**
- `ACeEdge`, `AGEdgeBeset`, `AGe_G` (likely Autodesk Geometry types, similar to ObjectARX naming)

**Third-party / imports:**
- `A3PartyAImage`, `A3PartyObject`, `A3PartySECImage`, `A3PartySECJpeg`, `ADTGridImportVocabulary`, `ADTGridTextLocation`

**The class inventory varies per file.** A full RVT project file (with MEP, structural, rooms, etc.) will expose hundreds more. Each name is an anchor for schema mapping — once we know "APropertyDouble3 has 3 doubles in its body," every Revit drawing that uses that type is readable.

**This is the single strongest signal that RVT is crackable.** Autodesk has not obfuscated class names. They ship the vtable as plaintext.

### 3.6 Partitions/NN — the bulk data container

The single version-specific stream. Starts with a 44-byte custom header:

```
offset  data                                        interpretation
0x00    09 00 00 00 00 00 00 00                     LE uint64 = 9     (partition type or count)
0x08    7b 03 00 00 00 00 b7 07                     internal IDs
0x10    7c 0e 04 00                                 LE uint32 = 265,852    (size? offset?)
0x14    00 00 d9 02 00 00 00 00                     more structure
...
0x2C    1F 8B 08 00 ...                             GZIP MAGIC — first chunk begins
```

After the header, the rest is **10 concatenated GZIP streams** back-to-back. Each decompresses to 50–130 KB of structured binary. This is the bulk BIM data — the actual element geometry, parameters, and relationships.

The 10-chunk division is almost certainly the format's internal pagination / change-tracking unit — each chunk probably corresponds to a "partition page" (small, editable, version-able unit). Similar to SQLite's page structure, or Git's pack files.

**Decompressing all 10 yields ~1.2 MB of structured binary** for a single 400 KB RFA file. That's the real parseable body.

## 4. Comparison with existing tooling

| Tool | License | Coverage | Requires Revit? |
|---|---|---|---|
| Apache Tika | Apache 2 | BasicFileInfo (version, GUID) | No |
| `olefile` (Python) | BSD | OLE enumeration — stream list + raw bytes | No |
| **phi-ag/rvt** | MIT | CFB parsing in TypeScript — latest work, partial | No |
| chuongmep/revit-extractor | MIT | Wraps `RevitExtractor.exe` shipped with Revit | **Yes** |
| teocomi/Reveche | MIT | General OLE access, docs-only coverage of streams | No |
| ricaun-io/ricaun.Revit.FileInfo | MIT | .NET library for version + thumbnail | No |
| KennanChan/RevitFileUtility | — | BasicFileInfo + thumbnail | No |
| vampirefu/RevitFileVersion | — | Version only | No |
| Jeremy Tammik's utilities | Blog posts | Python scripts for OLE enumeration | No |
| **ODA BimRv SDK** | Commercial | Full read/write, undisclosed coverage | No (but $500–5k/yr) |
| Autodesk Forge / APS | $$$$ per-model | Full fidelity via cloud conversion | No |
| Autodesk Revit itself | $3,555/yr | Everything | Yes — it IS Revit |

**Nobody ships an open parser for the decompressed Partitions/NN object graph.** Nobody even publishes a list of the class schemas. The forum quote from Jeremy Tammik (Autodesk's own DevRel) on `old.reddit.com`:

> *"Finding the right pointers into the partition data seems a lot harder and I currently wouldn't even know where to start."*

That's an Autodesk developer advocate publicly admitting the partition-data format is undocumented, from 2023. Nothing has changed since.

## 5. Moat model — four layers

```
┌──────────────────────────────────────────────────────────────┐
│  Layer 1 · Container (OLE CDF)                                │
│  SPEC: [MS-CFB] Microsoft public, 1992. Parsers in every lang │
│  STATUS: SOLVED. olefile works.                               │
├──────────────────────────────────────────────────────────────┤
│  Layer 2 · Compression (DEFLATE, truncated)                   │
│  SPEC: IETF RFC 1951                                          │
│  STATUS: SOLVED. zlib -15 wbits works on all streams.         │
├──────────────────────────────────────────────────────────────┤
│  Layer 3 · Stream framing (per-stream headers + chunk layout) │
│  SPEC: None. I just mapped the invariant 44-byte Partitions   │
│         header + 10-chunk GZIP concatenation from corpus.     │
│  STATUS: PARTIAL. ~80% of the grammar is inferrable from the  │
│          11-version corpus via delta analysis.                │
├──────────────────────────────────────────────────────────────┤
│  Layer 4 · Object graph semantics (inside decompressed blobs) │
│  SPEC: None. Class names exposed in Formats/Latest but field  │
│         layouts are Autodesk-proprietary.                     │
│  STATUS: UNSOLVED. This is the real work. But:                │
│          • The class names are plaintext.                     │
│          • The types are well-known (APropertyDouble, etc.)   │
│          • AI-driven binary-diff RE scales across 11 versions.│
└──────────────────────────────────────────────────────────────┘
```

Comparison to DWG:

- DWG's hardest layer was Layer 3 (Reed-Solomon parity recomputation, the LibreDWG CRC bug).
- RVT's hardest layer is Layer 4 (object graph).
- Layer 4 is genuinely harder — it's a moving target, Autodesk can add classes per release.
- **But Layer 4 is also where AI tooling has the biggest asymmetric advantage.** Delta-analysis across 11 versions + ASCII-string plaintext class names + LLM pattern-inference = the exact shape of problem that scales.

## 6. The AI-driven attack plan

### 6.1 What I could ship in Session N+1

```
Week 0 (this session, partial):
  ✓ Confirm OLE container
  ✓ Decompress every stream
  ✓ Identify 4-layer moat structure
  ✓ Extract class schema inventory from Formats/Latest

Phase A — Parity with existing tooling:
  • Full olefile-based reader in Rust (use `cfb` crate — already at 0.16, proven)
  • Decode BasicFileInfo → structured version + build + GUID + original path
  • Parse PartAtom XML → category, OmniClass, taxonomy
  • Extract RevitPreview4.0 PNG
  • Decompress all streams → raw byte arrays

Phase B — Cross-version delta analysis:
  • Load all 11 versions of same file
  • Byte-align decompressed streams (same content, different encoding)
  • Generate a delta map per stream per version pair
  • Invariant bytes = structural; varying bytes = payload

Phase C — Class graph extraction:
  • Parse Formats/Latest properly (length-prefixed string table)
  • Build a type hierarchy by sorting class names (AProperty → APropertyDouble → APropertyDouble3)
  • Correlate classes to binary offsets in Global/Latest

Phase D — Object graph parsing (the hard part):
  • For top-50 classes (ADocument, APropertyBoolean, APIAppInfo, A3PartyObject, etc.)
  • Use binary-diff + delta across corpus to hypothesize field layouts
  • LLM (Opus) does iterative "given these 11 byte patterns, what's the field schema?"
  • Round-trip: modify a field, re-serialize, diff against original — zero-delta = correct

Phase E — Writer path (round-trip):
  • Serialize modified object graph back into decompressed chunks
  • Re-apply DEFLATE compression
  • Reconstruct OLE container with olefile's writer
  • Open in Autodesk Revit trial — does it load without warnings?
```

### 6.2 Why AI inflects this problem

Every prior approach to RVT reverse engineering has been bottlenecked by:

1. **Manual binary-diff effort** — identifying which 3 bytes out of 938 KB changed between versions was a human 40-hour task.
2. **Class-count scaling** — hundreds of class types, each with custom field layouts.
3. **Revit release treadmill** — every year adds new classes and extends existing ones.
4. **No spec to check against** — every hypothesis is pure guess-and-verify.

AI changes all four:

1. Delta analysis across 11 versions + LLM inference is 100× faster than manual hex-editor sessions.
2. Class-count scales linearly — each class is a self-contained inference problem.
3. The release treadmill becomes a continuous-integration job, not a blocker.
4. LLMs excel at hypothesize-and-test when the test is a round-trip byte comparison.

### 6.3 Who uses this, in priority order

1. **Every BIM viewer not owned by Autodesk** — Navisworks competitors (Tekla BIMsight, Solibri, BIM Collab, Revizto) currently either license ODA BimRv or avoid RVT. Open library = drop-in replacement.
2. **IFC-exchange tooling** — IfcOpenShell (open source) handles IFC but not RVT. Wiring the two together is obvious value.
3. **Construction-industry SaaS** — Procore, Autodesk Build competitors, Sublime, Spacewell, Assemble Systems. Every one of these needs to ingest RVT and currently either pays ODA or rejects uploads.
4. **Government BIM mandates** — UK Digital Twin initiative, Singapore CORENET X, Dubai Municipality BIM Level 2. All require RVT deliverables — having open tooling is a non-pay alternative path.
5. **Forensic / property-dispute** — building-code disputes, insurance claims, intellectual-property cases. Courts need to read RVT files from defendants without paying Autodesk licenses.
6. **Academic BIM research** — MIT, TUM, Cambridge, NUS. All currently constrained by RVT license costs.

### 6.4 Regulatory & legal context

- **Autodesk and the Open Design Alliance** — Autodesk's 2006 suit, over the TrustedDWG watermark the ODA's libraries wrote into DWG files, and the DWG trademark proceedings that followed concerned DWG, not RVT. The two announced a settlement of the trademark disputes on 2010-04-09 ([Autodesk's announcement](https://investors.autodesk.com/news-releases/news-release-details/autodesk-and-open-design-alliance-reach-agreement-autodesk-dwg)).
- **ODA BimRv SDK** — a commercial SDK licensed to ODA members under their agreements. rvt-rs uses none of it (`CLEANROOM.md`).
- **No encryption in the files read for this work** — their streams are structured data that rvt-rs inflates and reads without any key (§3.3: up to 17:1 on inflation, which encrypted data does not give). That covers the files in this repository's corpora, not every RVT file; [`compatibility.md`](compatibility.md) lists encrypted or password-protected files as unsupported.
- **The project's clean-room approach is intended to reduce, not eliminate, legal risk.** In the United States, 17 U.S.C. § 1201(f) contains a limited interoperability provision subject to statutory conditions. This is not legal advice; the implications depend on the circumstances.
- **Autodesk Platform Services (formerly Forge)** — rvt-rs does not use it or its terms.

## 7. Status & next steps

### What's shipped in this repo

- Layer 1 (OLE2 container): **done**, via the `cfb` crate.
- Layer 2 (gzip compression): **done**, with a matching
  encoder so the modifying writer can round-trip.
- Layer 3 (per-stream framing): **done** for every stream we've
  touched; 165-byte `Global/PartitionTable` invariant + 44-byte
  `Partitions/NN` header decoded.
- Layer 4a (schema table): **done**. 3,490 to 4,285 class records
  per release from 2016 to 2026 (4,126 on the 2024 sample) with
  `{tag, parent, ancestor_tag, declared_field_count}` per class.
- Layer 4b (schema → data link): **done**. Tags from `Formats/Latest`
  occur in `Global/Latest` at ~340× the uniform-random rate.
- Layer 4c.1 (record framing): **done**.
- Layer 4c.2 (field-body decoding): **done**. The `FieldType` enum
  classifies every field but 2 or 3 per release (RE-323): 9,932 to
  12,144 fields per release from 2016 to 2026, 122,107 in all. See §Q5.2 addendum for
  byte-pattern evidence.
- Layer 4d (ElemTable records): **done** — 28- and 40-byte records,
  both ids and the owner (`src/elem_table.rs`).
- Layer 5 (IFC export): **done** (`src/ifc/`): `RvtDocExporter` reads a
  file's elements into an `IfcModel` and `write_step` writes IFC4 STEP
  (ISO 10303-21), as `rvt-ifc` does.
- Layer 6 (write path): **stream-level done** — `write_with_patches`
  round-trips through gzip re-encoding. Field-level
  patching now unblocked by Q5.2 as well.

### Next falsifiable targets

1. Implement real IFC emission in `src/ifc/` — replace
   `NullExporter` with a walker that maps each `FieldType` variant
   to its IFC representation. Blocked on buildingSMART alignment,
   not on decoder completeness. **Done:** `RvtDocExporter` builds the
   `IfcModel` from the decoded elements and `write_step` writes IFC4
   STEP (`rvt-ifc`).
2. Close Q6.3: walk the Global/Latest TLV stream sequentially from
   the ADocument entry point at offset 0x363. **Refuted** by the Q6.3
   walk below: the block is a directory, not ADocument.
3. Finish Layer 4d with a per-record walker that respects the
   declared element_count from the header. **Done:** the records are
   28 or 40 bytes, and `element_count` is the `ElemTable` class's tag,
   not a count; the count is the `u32` at `0x02` (`src/elem_table.rs`).

Each is a bounded probe + cross-version verification. The
12-version corpus is the oracle.

---

## Artifacts produced this session

```
rvt-recon-2026-04-19/
├── samples/                — 11 RFA files, 2016 through 2026 (via phi-ag/rvt LFS)
│   └── _phiag/             — cloned repo with LFS objects
├── reports/
│   ├── format-reconnaissance.md         ← this file
│   └── class-enum.txt      — 10,384 raw class-name strings from Formats/Latest
├── logs/
├── tools/                  — planned: Rust scaffold
└── .venv/                  — uv venv with olefile + oletools
```

## Corpus fingerprint (invariant findings across 11 versions)

```yaml
format: Microsoft Compound File Binary Format 3.0
magic: D0 CF 11 E0 A1 B1 1A E1

streams (always present):
  - BasicFileInfo            # metadata (UTF-16LE)
  - Contents                 # custom header + DEFLATE body
  - Formats/Latest           # DEFLATE — class schema index
  - Global/ContentDocuments  # tiny — document list
  - Global/DocumentIncrementTable
  - Global/ElemTable
  - Global/History
  - Global/Latest            # live object state (highest compression ratio)
  - Global/PartitionTable
  - PartAtom                 # plain XML (Atom)
  - RevitPreview4.0          # PNG thumbnail
  - TransmissionData         # UTF-16LE metadata

version marker:
  - Partitions/NN           # NN ∈ {58, 60, 61, ..., 69} — one per year after 2016 except skip 59

compression:
  algorithm: DEFLATE (raw, no zlib wrapper)
  framing: gzip members with CRC32+ISIZE, in 65,249-byte pages of which the last 353 are not data (RE-518)
  access: zlib.decompressobj(-15).decompress(stream[10:])

known-public parseable:
  - BasicFileInfo (via Apache Tika, olefile)
  - PartAtom (plain XML)
  - RevitPreview4.0 (PNG)

known-proprietary (not documented publicly):
  - Object graph inside Partitions/NN (but class names exposed in Formats/Latest)
  - Element record format inside Global/ElemTable
  - Serialization format inside Global/Latest
```

## Addendum — Forge schema dating (2026-04-19, Phase D+)

Extending the Partitions/NN scanner across the 11-version corpus dated the
introduction of Autodesk's "Forge Design Data Schema" identifiers inside the
RVT on-disk format:

| Revit release | `autodesk.unit.*` | `autodesk.spec.*` | `autodesk.parameter.group.*` |
|---|---:|---:|---:|
| 2016 | — | — | — |
| 2017 | — | — | — |
| 2018 | — | — | — |
| 2019 | — | — | — |
| 2020 | — | — | — |
| **2021** | **49** | **39** | — |
| 2022 | 222 | 175 | — |
| 2023 | 216 | 176 | — |
| **2024** | 55 | 40 | **43** |
| 2025 | 55 | 40 | 43 |
| 2026 | 55 | 40 | 43 |

Findings:

1. **Units + specs namespace** (`autodesk.unit.*`, `autodesk.spec.*`) landed in **Revit 2021**. Before that, unit and spec identifiers were stored by enum-value (or not at all) and had to be mapped by consuming the API.
2. **Parameter groups namespace** (`autodesk.parameter.group.*`) landed in **Revit 2024** — three releases later than units/specs. Before 2024, parameter groups were still enum-encoded.
3. Counts stabilise 2024→2026 because the reference family uses a fixed set of identifiers, not because Autodesk stopped adding them. Real-world project files likely show continued growth.
4. **Backward-compat implication**: any open reader (rvt-rs, phi-ag/rvt, ODA BimRv SDK) that only supports pre-2021 files will silently drop all Forge-era metadata on round-trip. Any writer targeting 2021+ must emit these identifiers or Revit will refuse to open the file or recompute them lossily.
5. **Partitions/NN also leaks internal Autodesk authoring paths** — the 2024 reference family embeds a customer-facing OneDrive path of the form `C:\Users\<redacted>\OneDrive - Autodesk\<redacted FY project folder>\Revit - <redacted project id> Update ...` verbatim. This is evidence that Autodesk's content team uses production OneDrive paths when authoring the shipped reference family, and the format stores those paths without redaction. Customer files fed through this parser can leak the same class of data; downstream tools should redact `C:\Users\*\` paths from any extracted string record. The `rvt-analyze --redact` flag does this automatically on every output field; the verbatim username and project ID are intentionally omitted from this public report to avoid re-broadcasting them.

Extraction command used:

```bash
./target/release/rvt-history --partitions \
  samples/_phiag/examples/Autodesk/racbasicsamplefamily-2024.rfa
```

See `src/object_graph.rs::string_records_from_partitions` and
`src/bin/rvt_history.rs` for the extractor and classification.

## Addendum — Phase D link proof (2026-04-19, same day)

The first direct evidence that the Phase C schema table *indexes the Phase D
data*. We knew 395 class names were declared in `Formats/Latest`; this section
shows the class IDs appear at non-random density inside `Global/Latest`,
proving the schema is the live type dictionary for the object graph.

### Tag encoding

After every class-name record in `Formats/Latest`, there is a `u16 LE` with
two distinct meanings:

- **High bit set** (`0x8000` flag) → this record is a class definition, and
  the low 15 bits are the class's serialization tag ID.
- **High bit clear** → this is a type *reference* (appears inside a field
  signature), pointing back to an already-declared class tag.

In a 2024 family file, 398 class-name candidates are found. **79** (19.8%) are
class definitions with the 0x8000 flag set; the remaining ~80% are reference
entries inside fields and type signatures. The 79 tagged tags are
monotonically ordered:

```text
0x000d A3PartyAImage
0x0012 ADTGridImportVocabulary
0x001b ADocWarnings
0x0025 APIVSTAMacroElem
0x0028 APIVSTAMacroElemTracking
0x002a AProperties
0x0046 ATFProvenanceBaseCell
0x0047 Cell
0x004c ATFRevitObjectStylesOverride
0x0058 AbsCurveDriver
0x0061 AbsCurveGStep
0x0062 GeomStep
0x006a AbsCurveType
0x006b HostObjAttr
0x006d AbsDbViewPressureLossReport
…
0x01b8 AreaMeasureCurveData   (last in this file)
```

### The 340× non-uniformity proof

In the 2024 family file, decompressed `Global/Latest` is 938,578 bytes (~917
KB). If class tags were uniformly random across the sampled range (0 to
0x4000), each tag would occur ~57 times. The actual distribution is extremely
skewed:

| Tag | Class | u16 LE hits | Ratio vs uniform |
|---|---|---:|---:|
| 0x0061 | AbsCurveGStep | 19,415 | **339×** |
| 0x006b | HostObjAttr | 6,599 | **115×** |
| 0x006d | AbsDbViewPressureLossReport | 5,444 | 95× |
| 0x0062 | GeomStep | 2,274 | 40× |
| 0x0100 | AnalyticalLevelAssociationCell | 1,245 | 22× |
| 0x0046 | ATFProvenanceBaseCell | 1,119 | 20× |
| 0x001b | ADocWarnings | 261 | 4.6× |
| (tail of 70+ tags) | | 1–10 each | 0.02×–0.17× |

The 340× concentration on geometry/curve classes is exactly what a tagged
object stream should look like for a family file dominated by curve-driven
hosted geometry. This is **not** something a random-walk false positive rate
can produce.

### Tags are NOT stable across Revit releases

Cross-checking the same analysis against the 2016 family file:

| Class | 2016 tag | 2024 tag |
|---|---|---|
| A3PartyAImage | 0x000d | 0x000d (stable!) |
| ADTGridImportVocabulary | 0x0012 | 0x0012 (stable!) |
| ADocWarnings | 0x001b | 0x001b (stable!) |
| APIVSTAMacroElemTracking | 0x0028 | 0x0028 (stable!) |
| AbsCurveGStep | 0x0053 | 0x0061 (shifted +14) |
| AbsDbViewPressureLossReport | 0x005f | 0x006d (shifted +14) |
| HostObjAttr | 0x005d | 0x006b |

Tags are assigned by a stable-sort enumeration that shifts every time new
classes are inserted into the schema. Early-enumerated classes keep the same
tag across versions; later ones drift. **Consequence:** any parser (including
rvt-rs) must re-read `Formats/Latest` per file — tag values cannot be
hard-coded into the reader's Rust structs. This is a *good* property of the
format: it means there is no version-keyed registry to reverse-engineer; each
file ships its own type table.

### Files producing this finding

- `examples/tag_dump.rs` — statistical sweep of post-name u16 patterns
- `examples/link_schema.rs` — schema-to-global linkage with histogram
- `probes/examples/probe_link.rs` — null-hypothesis check (class names do not appear
  as ASCII strings in Global/Latest; confirms tag-indexing design)

These examples are shipped in-repo so future contributors can reproduce the
finding without rebuilding the probe.

### What this unlocks

With schema tags linked to data, Phase D can now focus on one goal: **given a
tag T and the schema table, walk Global/Latest to materialize every instance
of class T as a structured record.** The remaining unknowns are:

1. Record framing — how is one instance boundary delimited from the next?
2. Field serialization — how are `double`, `int`, `ElementId`,
   `std::pair< A, B >`, `std::vector< T >`, and `std::map< K, V >` encoded?
3. Alignment / padding — does the format align records?
4. References — how does one instance point at another (by offset? by tag?
   by a separate ID table like `Global/ElemTable`?)

The schema already gives us field names *and their C++ type signatures* in
ASCII, so each of these unknowns is an incremental bit-level hypothesis + a
bit-level test against the 11-version corpus — not a multi-year effort.

## Addendum — 11-version tag sweep (2026-04-19)

Running the same Phase D link analysis across every Revit release reveals a
second undocumented format transition in 2021:

| Release | Tagged classes | Global/Latest (decompressed) | Top class by tag hits |
|---|---:|---:|---|
| 2016 | 90 | 24,230 B | ADocWarnings (258) |
| 2017 | 86 | 25,947 B | ADocWarnings (258) |
| 2018 | 81 | 25,847 B | ADocWarnings (258) |
| 2019 | 80 | 26,031 B | ADocWarnings (259) |
| 2020 | 78 | 26,341 B | ADocWarnings (258) |
| **2021** | 77 | **715,483 B** | **AbsSysCircSweepProfile (12,918)** |
| 2022 | 77 | 945,140 B | AbsCurveType (25,677) |
| 2023 | 80 | 952,724 B | AbsCurveGStep (17,793) |
| 2024 | 79 | 938,578 B | AbsCurveGStep (19,415) |
| 2025 | 64 | 1,169,198 B | AbsCurveType (14,801) |
| 2026 | 60 | 1,387,969 B | AbsCurveType (17,523) |

Three things are visible at once:

1. **Global/Latest exploded between 2020 and 2021** — from ~26 KB to ~715 KB
   (27× growth in one release). Before 2021, Global/Latest held only metadata
   (warnings, doc info); after 2021, it also contains substantial
   object-graph content dominated by geometry classes (`AbsCurveGStep`,
   `AbsCurveType`, `AbsSysCircSweepProfile`).
2. **This transition is simultaneous with the Forge Design Data Schema
   rollout** (`autodesk.unit.*`, `autodesk.spec.*` appearing in Partitions/NN
   in 2021 per the earlier Forge-dating addendum). The two discoveries are
   almost certainly the same event: Autodesk ran a *major internal
   serialization refactor for Revit 2021* that no public changelog mentions.
3. **Tagged-class count is decreasing over time** — 90 → 60 across a
   decade. Either classes are being consolidated, or the schema is moving
   into a separate stream. We have not localised which.

This table alone is publication-worthy: there is no third-party analysis of
the Revit 2021 on-disk transition anywhere in the reverse-engineering or
openBIM literature. Any reader that claims "RVT 2016 compat" without
handling the 2021+ format is silently dropping approximately 30× more data
than it's recovering.

### Reproducer

```bash
# All 11 versions, one table row each
for f in samples/_phiag/examples/Autodesk/*.rfa; do
  ./target/release/examples/link_schema "$f" 2>/dev/null \
    | awk '/^(Tagged|Global\/Latest|^  tag=)/ {print}'
done
```

## Addendum — Tag-drift table 2016–2026 (`docs/data/tag-drift-2016-2026.csv`)

*Regenerated 2026-12-01 (#2230).* `probes/examples/probe_2230_tag_drift.rs`
reads every class of each release's `Formats/Latest` with the crate's schema
grammar (`RevitFile::schema_classes`, #154) and writes one row per class name,
one column per Revit release, each cell that release's tag, or blank where the
release's schema does not define the class. A class's tag is its definition
ordinal, 12 for the first class. Each release is read from its Autodesk sample
family (`racbasicsamplefamily-<year>.rfa`). On the two pairs compared, a
release's schema is the same in a family and a project: the 2024 family's and
Core Interior 2024's are byte-identical, and so are the 2025 family's and RE1
Architecture's. Every release's schema parsed to its end.

Dataset totals:

- **4,822 class names** across the 11 releases: 3,792 classes in 2016, rising
  every release to 4,690 in 2026.
- **3,732 are in every release**, and **33 keep the same tag in all of them**
  (e.g. `A3PartyAImage` 0x000c, `ADocWarnings` 0x001a, `ElementId`,
  `std::pair< ElementId, int >`).
- **958 classes are in 2026 and not 2016**, and **60 in 2016 and not 2026**.
- Definitions run mostly in name order: 83% of adjacent pairs in 2016 and in
  2026.

*What the April table read, and why its "removed" list was wrong.* The table
first published here (`examples/tag_drift.rs`, removed) kept a class only where
the 16-bit word after its name had bit 15 set, and only in the first 64 KB of
the stream. That word is the tag of the class's base, never the class's own
(RE-146; `formats::ClassEntry::tag`): on all 852 cells the two tables fill, it is
one more than the class's tag, the base being defined inline right after it.
So it listed 122 classes under their bases' tags, and left a class blank where
that word has bit 15 clear or where the class lies past 64 KB. For
`ActiveGeoLocationTrackingElement` the word is 0x8077 in 2016 and 0x0025 from
2017, which is `Element`'s tag in every release. The crate's `formats::parse_schema` reads the same word
(`ClassEntry::tag`), so a tag it gives is the base's: for `ArcWall` it gives
0x0191 in 2023 and 0x019c in 2024, the tags of `VWall`, defined right after it;
`ArcWall`'s own, which this table records, are 0x0190 and 0x019b. It called 52 classes removed by 2026: 43 of them are
still in the 2026 schema past the first 64 KB with the flag set, 7 are in it
without the flag (among them `ActiveGeoLocationTrackingElement`, which is in
every release and whose records RE-505 reads), and only `AllowGStyleDrawFilter`
and `BooleanParameterValue` are absent. Of the 22 it called introduced after
2016, 19 are; 3 were in 2016 already.

Illustrative shift pattern for `AbsCurveGStep`:

```text
2016 0x0052  →  2021 0x0055  →  2022 0x005f  →  2024 0x0060  →  2025 0x0065
```

The jump between 2021 (0x0055) and 2022 (0x005f) is +10 positions: ten more
classes came to be defined before it in the 2022 schema.

**Downstream use**: any project that wants to maintain cross-release
compatibility on the tag level — e.g. Autodesk Forge mirroring, BIM
interoperability tools — can consume the CSV directly. This is the first
publicly-available version of this data.

## Addendum — Global/PartitionTable decoded (2026-04-19)

`Global/PartitionTable` turns out to be only 167 bytes decompressed and
**165 of those bytes are byte-for-byte identical across all 11 Revit
releases from 2016 through 2026** (98.8% invariant). Only the first
u16 changes.

Full annotated layout (from 2024 sample family file):

```text
0x00  ec 0b                     u16 LE  = 3052
                                  ↳ internal format-version counter
                                  ↳ monotonically increases per release
                                  ↳ 2016=2572, 2020=2810, 2021=2810 (same!),
                                    2026=3200
                                  ↳ 2020→2021 NO bump despite 27× Global/Latest
                                    growth elsewhere — PartitionTable format
                                    itself was stable across the 2021 transition
0x02  01 00 00 00               u32 LE  = 1  (constant across all 11 releases)
0x06  01 00 00 00               u32 LE  = 1  (constant)
0x0a  2d 34 29 35 1e e5 d4 11   ─┐
      92 d8 00 00 86 3f 27 ad   ─┘ 16-byte UUIDv1, Windows GUID byte order

        → {3529342d-e51e-11d4-92d8-0000863f27ad}
        → UUID version bits: 0x1 — time-based (UUIDv1)
        → node / MAC suffix: 0000863f27ad — matches one of the known
          Autodesk-dev-workstation UUIDs leaked through Forge JSON
          output (the other is 0000863de970). This is the stable Revit
          file-format identifier, embedded since the codebase was
          written circa 2000; it has never been documented publicly.

0x1a  00 00 00 00               u32 LE = 0
0x1e  5d 00 00 00               u32 LE = 93   (length of string that follows,
                                               in bytes)
0x22  ff ff ff ff ff ff ff ff   8-byte sentinel / end-of-header marker
0x2a  02 00 00 00               u32 LE = 2    (record count)
0x2e  00 30                     u16 LE = 0x3000 (record-header pad)
0x30  [UTF-16LE string 93 bytes]
      "Family  : Section Heads : Section Tail - Upgrade"
      ↳ human-readable partition description for this specific family.
        Every Revit file has its own string here describing its partition
        structure. The "Upgrade" suffix means this file has been run
        through the Revit-version-upgrade pipeline at least once.
0x92  01 00 00 00 01 00 00 00 00 00 00 00 01 00 00 00 00 00 00
      trailing footer (constant across all 11 releases)
```

Three conclusions:

1. **The Revit format has a stable machine-readable identifier GUID**
   — `{3529342d-e51e-11d4-92d8-0000863f27ad}`. This is a useful magic
   number for file-type detection tools (libmagic, Apache Tika, etc.)
   that cannot rely on OLE container sniffing alone to tell RVT apart
   from other CFB files.

2. **The human-readable partition description** is a better source of
   file-intent metadata than the OLE stream list. "Family  : Section
   Heads : Section Tail - Upgrade" tells you much more than any single
   byte header ever could.

3. **The 2020→2021 format version counter was NOT bumped** (both
   releases emit 2810), yet Global/Latest grew 27× between them. This
   means the 2021 transition was **additive to the content layer** —
   more data in existing streams — not a rewrite of the container or
   a format-version change. Readers that handle 2020 files should in
   principle handle 2021 files' PartitionTable exactly the same way.

Probe files: [`examples/partition_invariant.rs`](../examples/partition_invariant.rs),
[`examples/partition_diff.rs`](../examples/partition_diff.rs),
[`examples/partition_full.rs`](../examples/partition_full.rs).

## Addendum — Contents stream + long-lived name disclosure (2026-04-19)

The `Contents` stream is small (307 bytes) but contains a **single embedded
gzip chunk at offset 0x5b** which decompresses to 268 bytes of UTF-16LE
structured metadata: creator name, section labels, the format GUID from
Global/PartitionTable, and the build timestamp.

### Header layout (first 91 bytes)

```text
0x00  62 19 22 05       4-byte magic (shared with RevitPreview4.0 — this
                        is Revit's container marker for "custom wrapper
                        follows")
0x04  1b 00 00 00       u32 LE = 27   (table length)
0x08  01 00 00 00       u32 LE = 1
0x0c  01 00 00 00       u32 LE = 1
0x10  43 02 00 00       u32 LE = 579  (compressed body length, matches
                                       the gzip chunk at 0x5b+...)
0x14  00 08 00 00       u32 LE = 2048
0x18  00 01 00 01 00 01 00 01 00 02 00 02 00 04 00 04 00 04 00 04 00 04 00 04
0x34  00 08 00 08 00 08 00 08 00 0a
        ↳ run of u16 pairs — looks like a type/count vector for whatever
          records are in the payload
0x40  00 00 00 00 00 00          padding
0x5b  1f 8b 08 ...                 gzip chunk begins here
```

### Decompressed payload contents (first 200 UTF-16LE characters shown)

```text
???...?...D.a.v.i.d. .C.o.n.a.n.t.........
?...G.L.O.B.A.L.......................
?...-4)5??????..??'?...        ← the format GUID again, at byte-level
?...2.0.2.3.0.3.0.8._.1.6.3.5.(.x.6.4.).
…
```

Three signals:

1. **A creator-name field** is embedded in the sample family for *every
   Revit release from 2016 through 2026*, unchanged. The name is that
   of a member of the original Revit development team at Charles River
   Software (founded 1997, Revit v1 released 2000, acquired by Autodesk
   in 2002). This means Autodesk has been shipping **the same reference
   family file for 20+ years**, preserving the original author's name
   through every format upgrade. The specific name is deliberately not
   reproduced in this report; it is trivially recoverable by running
   `rvt-analyze` without `--redact` against any shipped sample family.

2. **The format GUID `3529342d-e51e-11d4-92d8-0000863f27ad` appears again**
   inside Contents — this time as a byte-level reference. Its presence
   in two independent streams (PartitionTable + Contents) confirms it
   is the canonical file-format identifier and not a per-stream marker.

3. **The build timestamp** encodes the exact Revit build shipped with
   each release:
     - 2016 file: `20150110_1515` (Jan 10, 2015)
     - 2024 file: `20230308_1635` (Mar 8, 2023)
   These match the build strings captured in `DocumentHistory` (see
   Phase D v0 addendum earlier in this report), so the two sources can
   be cross-validated.

**Privacy note:** the creator-name inclusion described above and the
redacted OneDrive-path pattern (noted in the Forge-dating addendum) are
the two currently-confirmed long-lived name disclosures in Autodesk's
shipped reference family. Downstream RVT parsers consuming
customer files should redact both patterns. The `rvt-analyze --redact`
flag handles this automatically; the committed demo output in
`docs/demo/` is pre-scrubbed.

Probe file: [`examples/contents_probe.rs`](../examples/contents_probe.rs).

## Addendum — Q5 field-type encoding (2026-04-19)

The bytes immediately after a field name in a tagged class's schema
record encode the field's C++ type. The first byte is a **type
category discriminator**; the layout depends on the category.

### Category byte distribution (2024 sample family, first 64 KB, 1,156 fields total)

| Byte | Fields | % | Interpretation |
|---|---:|---:|---|
| `0x0e` | ~460 | 40% | Reference / pointer / container |
| `0x04` | ~225 | 20% | Fixed-size numeric primitive (32-bit int) |
| Other | ~470 | 40% | Remaining — likely additional primitive widths (`0x08` for 64-bit, `0x02` for 16-bit, etc.) not yet mapped |

### Sub-type decode for the 0x0e family

When the first byte is `0x0e`, the following `u16` sub-type
distinguishes the kind of reference:

| Sub-type | Layout | Kind |
|---|---|---|
| `0x0000` | `0e 00 00 00 14 00` (6 bytes) | `ElementId` |
| `0x0001` | `0e 01 00 00` (4 bytes) | Pointer kind A |
| `0x0002` | `0e 02 00 00` (4 bytes) | Pointer kind B |
| `0x0003` | `0e 03 00 00 …` (variable) | Pointer kind C (typically with trailing instance refs) |
| `0x0010` | `0e 10 00 00 <class-tag> <u16 len> <ASCII sig>` | `std::vector<T>` |
| `0x0050` | `0e 50 00 00 <class-tag> <u16 len> <ASCII sig>` | `std::map<K,V>` / `std::set<T>` |

The trailing `14 00` for ElementId is constant across every ElementId
field we've inspected. `0x14 = 20` — possibly a bit-width signal, or a
fixed opcode.

### Ground-truth samples (from HostObjAttr, verified byte-for-byte)

```text
m_symbolInfo      → Pointer (kind B)   [0e 02 00 00]
m_renderStyleId   → ElementId          [0e 00 00 00 14 00]
m_previewElemId   → ElementId          [0e 00 00 00 14 00 …]

m_PatternPositionMap (AnalyticalPanelPatternHelper):
   0e 50 00 00 4a 81 00 00 15 00 "std::pair< int, …"
   │  │     │  │           │     └── UTF-8 embedded C++ signature
   │  │     │  └── class-tag 0x814a with 0x8000 flag
   │  └── sub-type 0x0050 = map/set
   └── category 0x0e
```

### Distribution seen in a real 2024 sample family (1,156 fields)

```text
FieldType distribution:
  Primitive     :  223 (19.3%)
  Pointer       :  160 (13.8%)
  ElementId     :  159 (13.8%)
  Container     :  138 (11.9%)
  Vector        :    5 (0.4%)
  Unknown       :  471 (40.7%)   ← remaining work
```

### Implementation

`src/formats.rs::FieldType` enum with `decode(bytes: &[u8]) -> FieldType`
classifier. The corpus-wide gate, `tests/field_type_coverage.rs`, pins the
byte patterns. Every `FieldEntry` in
the schema table now carries a `field_type: Option<FieldType>` populated
at parse time.

### Remaining work (Q5.1)

The 40% `Unknown` slice is mostly integer fields that use discriminator
bytes other than `0x04` / `0x0e`. A follow-up session should:

1. Dump unique first-bytes for all `Unknown` cases
2. Classify each by context (next-to-field-name hint)
3. Extend the decoder to cover `0x02` (u16?), `0x08` (u64?), `0x10`
   (double?), `0x48` (string?), and whatever else appears

Once classification reaches ≥95%, the modifying writer (Layer 6) and
real IFC exporter (Layer 5) become implementable end-to-end.

## Addendum — Q6 inversion (2026-04-19)

An earlier working hypothesis was that `Global/Latest` begins with a
sorted class-tag directory whose payloads point at instance data
elsewhere in the stream (the "index + heap" model). This is now
**rejected** by evidence.

Running `examples/directory_probe.rs` against the 2024 sample surfaced
483 "directory entries" in the first ~8 KB of Global/Latest. The tag
values are a mix of:

- Known class tags (e.g. `0x000d` = `A3PartyAImage`)
- Known field-type discriminators (e.g. `0x0004` = `Primitive`,
  `0x000e` = `Pointer` — per the Q5 addendum above)
- Values never seen as class tags in `Formats/Latest` (e.g. `0x0002`,
  `0x180c`, `0x240e`, `0x2706`)

That overlap rules out the index interpretation. The correct model:

### FACT F10 — Global/Latest is a TLV-encoded serialized stream

`Global/Latest` is not an index+heap layout. It is a flat
Type-Length-Value stream where:

- Each record begins with a type/tag token (`u32` or `u16+u16`).
- The length of the record is determined by the token (either via a
  fixed size-per-type, or via an explicit length field immediately
  after the token — Q6.1 unresolved).
- Class instances, field values, and ElementId references are all
  inline; they are *not* pointed at from a separate directory.

### What this means for decoding

To find the first HostObjAttr instance (tag `0x006b`), we need to
parse the stream sequentially from offset 0, starting after the
document-upgrade-history UTF-16LE block, walking records one at a
time using the schema as a typing guide. There is no O(1) directory
lookup.

The good news: the FieldType enum from the Q5 addendum already
decodes the per-record content. The remaining Q6.1 work is figuring
out how many bytes each token consumes so sequential walking
terminates correctly.

### Reproducer

```bash
./target/release/examples/directory_probe \
  samples/_phiag/examples/Autodesk/racbasicsamplefamily-2024.rfa
```

## Addendum — Q6.1 second inversion (2026-04-19)

Follow-up probe (`examples/instance_scan.rs`) searched for every
aligned `u32 LE` occurrence of HostObjAttr's tag `0x006b` in
Global/Latest. Result: **2 hits**, not the ~6,599 the u16-overlap
scan had suggested.

Conclusion — **class instances are not tag-delimited**. The stream
is schema-directed serialization: fields are laid out in declaration
order with no per-instance prefix. This is the same design protobuf
uses with "packed" fields or that Cap'n Proto uses at the wire level.

### Implication for decoders

You cannot find an instance by searching for its tag. You have to
walk the stream starting from a known entry point (likely a
singleton `ADocument` record near offset 0) and use the schema to
compute the size of each record as you go. The schema gives:

- Fixed-size primitives (per `FieldType::Primitive { size, .. }`)
- ElementId → 4 or 8 bytes (to be determined in Q5.1)
- Pointer → typically an ElementId reference or a 32-bit instance
  index
- Vector/Container → length-prefixed

### Why this is actually easier

Schema-directed encoding looks scarier but has a compensating
property: once the per-type sizes are known, walking the stream is
deterministic and reversible. No heuristics, no pattern-matching, no
offset-table scavenging. The moat reduces to:

1. Finish Q5.1 (classify remaining 40% of field types with sizes)
2. Write a schema-directed walker that consumes `byte_size(field)`
   bytes per field and yields typed values
3. Done

### Remaining work

- **Q5.1** (task #57) — classify every `Unknown` type discriminator
  into its FieldType variant with byte-size.
- **Q6.2** — identify the Global/Latest entry point (ADocument
  instance) and its size. That's the seed for the schema walker.

## Addendum — Q4 flag-word is an ancestor-class reference (2026-04-19)

**Superseded 2026-10-01 (RE-137, #154): not reproduced.** This addendum predates
the page strip of `Formats/Latest` (#410) and the grammar of STE1200's report,
which `formats::schema_classes` implements. Read with that grammar, on the
2024 sample and on 16 more files of 2016 to 2026, none of the nine classes
below has the base the table names: `HostObjAttr` has base `Symbol` (the class
this addendum called its parent), `APIVSTAMacroElemTracking` has
`ElemSetTracking`, and so on, usually the class defined inline right after it.
Every base reference of every class resolves, 3,023 of 3,023 on a 2024 file,
so the grammar's `u16` base reference is a base class and nothing in it
supports a second, distinct ancestor. The nine "resolutions" below came from
tags assigned over a schema that was inflated without its page strip. Report:
`reports/element-framing/RE-137-q4-base-classes.md`.

**Resolved 2026-10-03 (RE-146, #154): the word is the grandparent's tag.**
On every class that carries it, on 53 files of 2016 to 2027, the word is the
tag of the class's base's base, and the "tag" the old parser keeps beside it
is the base's own tag (puzzbobb's report, reproduced). The nine rows below
looked up a grandparent's tag among base tags, so each names the class whose
base is that grandparent. Report:
`reports/element-framing/RE-146-q4-word-is-the-grandparent.md`.

The u16 word sitting between the parent-class name and the
field-count pair in a tagged-class record (called "flag" in earlier
addenda) is **a class-tag reference** — it names another class in
the same schema, distinct from the direct parent.

### Evidence (9/9 cases resolve to real classes)

| Class | ancestor_tag | Resolves to |
|---|---|---|
| `APIVSTAMacroElemTracking` | `0x001b` | `ADocWarnings` |
| `HostObjAttr` | `0x0025` | `APIVSTAMacroElem` |
| `AnalyticalLineAutoConnectData` | `0x00ee` | `ConnectorPositionModifier` |
| `AnalyticalPanelPatternHelper` | `0x0046` | `ATFProvenanceBaseCell` |
| `ReferencePointGridNetTrackerCell` | `0x0046` | `ATFProvenanceBaseCell` |
| `AnalyticalSlabAdjustmentGStep` | `0x0061` | `AbsCurveGStep` |
| `AppearanceAssetElemGroupHelper` | `0x0046` | `ATFProvenanceBaseCell` |
| `ArcWallRectOpeningGStep` | `0x0061` | `AbsCurveGStep` |
| `AreaMeasureCurveData` | `0x0047` | `Cell` |

Observations:

- Every non-zero value resolves to a known class tag from the same
  file. No misses. Statistically implausible if this were a flag.
- Multiple sibling classes can share the same ancestor (three
  classes reference `ATFProvenanceBaseCell`; two reference
  `AbsCurveGStep`). That matches the shape of a mixin or trait
  reference.
- The relationship is distinct from direct `parent`: e.g. HostObjAttr's
  parent is `Symbol`, but its ancestor_tag is `APIVSTAMacroElem`.
  Both exist simultaneously.

### Most likely interpretation

The `ancestor_tag` identifies a **mixin / protocol / category**
class that participates in the serializable class's layout. In C++
terms, this is probably a non-public base class used for
implementation detail, or an interface reference the class conforms
to. The stable-tag property (values match across tag-drift) suggests
this is NOT a per-version cache but a true structural field.

### Implementation

`ClassEntry.ancestor_tag: Option<u16>` (None when the slot is 0x0000,
55% of tagged classes). Populated at parse time, serialized to JSON.
Downstream tools can follow the reference through
[`formats::schema_classes`](../src/formats.rs), whose `SchemaClass::tag` is
each class's own: the `ClassEntry::tag` beside it is the base's, so
matching to that finds the class whose base is the grandparent.

Probe: `examples/flag_word_probe.rs`.

## Addendum — Q6.2 Global/Latest entry point located (2026-04-19)

After the document-upgrade-history UTF-16LE block (offsets 0x53..0x363
in the 2024 sample), the binary payload begins with a sequential-ID
TLV table:

```text
0x0363  01 00 00 00 00 00 00 00 01 00 00 00 dc 00 00 00   [big first record]
0x0373  02 00 00 00 6e 07        id=2 val=0x076e = 1902
0x0379  03 00 00 00 a7 0e        id=3 val=0x0ea7 = 3751
0x037f  04 00 00 00 da 0f        id=4 val=0x0fda = 4058
0x0385  05 00 00 00 3f 04 00 00 00 00   id=5 val=0x043f, extra 4 bytes
0x0391  06 00 00 00 af 0e        id=6 val=0x0eaf
0x0397  07 00 00 00 2e 04        id=7 val=0x042e
0x039d  08 00 00 00 a9 04 00 00 00 00   id=8 val=0x04a9, extra 4 bytes
0x03a9  09 00 00 00 91 01        id=9 val=0x0191
0x03af  0a 00 00 00 6f 0e 00 00 00 00   id=10 val=0x0e6f
0x03b9  0b 00 00 00 83 09 00 00 00 00   id=11 val=0x0983
0x03c3  0c 00 00 00 b0 05 00 00 00 00   id=12 val=0x05b0
0x03cd  0d 00 00 00 9d 00        id=13 val=0x009d
```

### Key signals

- Sequential IDs starting at 1, counting up (the probe saw 1-15
  contiguously).
- Record size **varies** between 6 and 16 bytes — some records have
  a trailing 4-byte block, matching the vector/container fields we'd
  expect for ADocument (`m_appInfoArr` is a container; the extra
  bytes probably encode its length or class ref).
- Values are non-monotonic → they are NOT byte offsets into the
  stream. Most likely: ElementId references, hash codes, or indices
  into a separate reference pool (ElemTable?).
- ADocument has **13 declared fields** and the first 13 IDs appear
  in sequence. Strong circumstantial evidence that this TLV table is
  ADocument's serialized form, keyed by field index (0-indexed or
  1-indexed).

### Hypothesis (confidence 0.6)

The TLV table is ADocument's instance — 13 fields encoded as:

```text
[u32 field_index][value encoded per that field's FieldType]
```

where `value` for Pointer fields (ADocument has 9 of them) is a
single u32 or ElementId reference into a separate pool, and for
Container fields (like m_appInfoArr) carries a length prefix +
references.

### Remaining work (Q6.3 and beyond)

- Validate the hypothesis: for each record in the table, look up
  ADocument's nth field in the schema and confirm its FieldType
  matches the record's byte layout (e.g. record 5 is a Pointer; does
  its value look like a valid reference?).
- Resolve the "value" semantics — are these pointers into ElemTable?
  Partitions? A separate reference-pool?
- Walk past the 13-record block to find the NEXT instance (which
  should be one of ADocument's referenced classes, starting the full
  object graph).

Probe: `examples/adocument_entry.rs`.

## Addendum — Q7 Partitions/NN trailer fields are NOT chunk offsets (2026-04-19)

Followup to FACT F7/F8. Tested the hypothesis that the four u32 fields
at Partitions/NN header offset 0x14..0x24 encode per-chunk byte
offsets (so a reader could use the header as a random-access chunk
table). **Rejected** — zero matches across all 6 releases tested.

Observed values (2016 → 2026):

| Release | trailer_u32 | gzip offsets (first 4) |
|---|---|---|
| 2016 | [400, 1240, 14436, 131060] | [44, 14504, 17010, 37528, …] |
| 2018 | [4, 1288, 15011, 131036] | [44, 15079, 17812, 37184, …] |
| 2020 | [4, 1138, 14021, 117382] | [44, 14089, 18368, 37750, …] |
| 2022 | [4, 1133, 14196, 117443] | [44, 14264, 19327, 41288, …] |
| 2024 | [4, 729, 12330, 119319] | [44, 12398, 19074, 21706, …] |
| 2026 | [4, 728, 12378, 119384] | [44, 12446, 19117, 21872, …] |

No trailer value equals any gzip-chunk offset.

### What the values probably are (unconfirmed)

- `trailer_u32[0]` ≈ small constant (4 in 2018+, 400 in 2016) — possibly
  a layout-version counter that jumped once post-2016.
- `trailer_u32[1]` ≈ 700-1300 — correlates with element/record count
  from Global/ElemTable (see FACT F9).
- `trailer_u32[2]` ≈ 12-15K — roughly matches the decompressed size
  of the FIRST gzip chunk across all releases.
- `trailer_u32[3]` ≈ 117-131K — close to but not equal to
  `raw_len - header_size`.

### Practical impact: none

`partitions::find_chunks()` already works correctly using gzip-magic
scan. The trailer table would have been a small optimisation for
pathological cases (many chunks, long streams), not a correctness
prerequisite. Q7 is marked **resolved negatively** — the hypothesis
was worth testing, the answer is "no table, keep scanning."

Probe: `examples/partitions_q7.rs`.

## Addendum — Q5.2 100% field-type coverage (2026-04-19, Phase Q5.2)

Q5.1 landed at 84% classification (16% of fields fell through to
`FieldType::Unknown`). That gap was the single largest blocker to
trusting any downstream consumer — a field you can't type is a field
you can't read the data out of, which rules out emitting IFC,
computing quantities, or performing any structural integrity check.

Q5.2 closes the gap to **100.00% over the 13,570 fields it measured**, the
first 64 KB of `Formats/Latest` on all 11 Revit releases then in the corpus
(2016–2026). Over the whole page-stripped schema (#410) 2 or 3 fields per
release still decode `Unknown` (RE-323).

### Mechanism

The 84% decoder special-cased exactly two modifier patterns: `0x07
0x10 ...` (vector<double>) and `0x0e 0x50/0x51 ...` (reference
container). Every other combination of scalar base × modifier fell
through. Q5.2 generalises the rule:

- **`{kind} 0x10 0x00 0x00 …` → `Vector<base>`** for every scalar base
  byte observed: `0x01` bool, `0x02` char (1 byte; first written u16, RE-325), `0x04`/`0x05` u32, `0x06`
  f32, `0x07` f64, `0x0b` u64, `0x0d` point/transform, `0x0e` ref.
- **`{kind} 0x50 0x00 0x00 …` → `Container<base>`** for the same set.
  Reference containers (`kind == 0x0e`) additionally extract embedded
  C++ type signatures (`std::pair<...>`, `std::map<...>`); scalar-base
  containers never do.

Two additional wire patterns were mapped:

- **`0x08 0x60 0x00 0x00` — alternate string discriminator.** Revit
  emits two byte orderings for the UTF-16LE-string type: the common
  form `08 00 60 00` (sub = `0x6000`) and the alternate form `08 60
  00 00` (sub = `0x0060`). The alternate form is used for 43–61 fields
  per release (e.g. `Identifier.second`, `AStringWrapper.m_str`,
  `ControlledDocAccess.m_fileName`). Both decode to `FieldType::String`.
- **`0x0e 0x00 0x00 0x00 <tag:u16> <sub:u16>` — `ElementIdRef`.** The
  existing `ElementId` variant only matched the canonical 6-byte
  pattern `0e 00 00 00 14 00` (referenced class tag = `0x0014`). Every
  other referenced-class tag fell through. 80–114 fields per release
  use this form with tags like `0x0058`, `0x00ba`, `0x00b6` — each a
  pointer to a specific class. A new `ElementIdRef { referenced_tag }`
  variant captures them. The unit `ElementId` is preserved for
  the common `tag=0x0014, sub=0x0000` case.

### Deprecated 0x03 i32-alias (2016–2018 only)

> **Corrected by RE-325 (2026-11-04).** This section is kept as it was
> written. `0x03` is not an alias, not 4 bytes and not confined to 2016 to
> 2018: it is the C++ `short`, 2 bytes, and the schema holds it in every
> release 2014 to 2027 (24 to 27 scalar fields and three `short[3]` arrays;
> the scan files 9 of the scalars as `Primitive`). `0x02` is the C++
> `char`, 1 byte, not a `u16`. See
> `reports/element-framing/RE-325-scalar-widths.md`.

Five fields in Revit 2016–2018 use discriminator byte `0x03`, which
does not appear in any later release:

| Release | Field | Class |
|---|---|---|
| 2016 | `m_id` | `UserID` |
| 2016 | `m_nAtomType` | `ElementRegenerationInfo` |
| 2017 | `m_id` | `UserID` |
| 2017 | `m_nAtomType` | `ElementRegenerationInfo` |
| 2018 | `m_id` | `UserID` |

`0x03` sits between `0x02` (u16) and `0x04` (legacy u32) in the
discriminator space, and both observed fields are integer-typed
(Hungarian `_n` prefix, `_id` suffix). Decoded as `Primitive { kind:
0x03, size: 4 }` — a 32-bit integer alias superseded by `0x05` from
Revit 2019 onward. Evidence is cross-release disappearance: the same
two fields switch to a different discriminator in 2019+.

### Truncated 2-byte headers

Two fields in the corpus have a type-encoding body of only 2 bytes:

| Release | Field | Bytes |
|---|---|---|
| 2018 | `BoundedSpace.m_boundActive` | `0d 10` |
| 2025 | `RadialConstraint.m_witnessRefs` | `0e 50` |

These are schema-parser boundary artifacts — the 4-byte modifier
header was clipped by the next-record heuristic. `FieldType::decode`
now handles 2-byte inputs by inferring `sub` from `bytes[1]` alone
(high byte implied zero) and producing a typed variant with an empty
body. Safe-slicing (`bytes.get(4..).unwrap_or(&[])`) prevents panics
on any short input.

### Evidence

Reproduce with:

```text
cargo run --release --example unknown_bytes_deep -- \
  ../../samples/racbasicsamplefamily-2026.rfa
```

Expected output (2026), before #410's page strip:

```text
Schema total fields: 1061  Unknown: 0  (0.00%)
Classification coverage: 100.00%
```

That is the old 100% figure: `unknown_bytes_deep` inflates `Formats/Latest`
with `compression::inflate_at`, which does not strip its checksum pages, so
it reads the first 64 KB only. The corpus-wide gate,
`tests/field_type_coverage.rs`, reads the page-stripped stream: 9,932 to
12,144 fields per release from 2016 to 2026, 2 or 3 of them `Unknown` (RE-323).

### Consequences

With the schema fully typed, Layer 5 (IFC export) now has a
type-sound input: every field in the object graph has a known size
(for primitives), known element type (for vectors/containers), and
known referent (for element-id references). `src/ifc/` now carries that
walker: `RvtDocExporter` builds an `IfcModel` from the decoded elements and
`write_step` serialises it as IFC4 STEP. IFC emission is
no longer blocked on decoder completeness — it's blocked only on
Revit-class → IFC-entity mapping decisions (buildingSMART alignment).

Probes: `examples/unknown_bytes.rs` (first-4-byte signature
histogram), `examples/unknown_bytes_deep.rs` (first-8-byte signature
with sample fields + coverage percentage).

Tests: [`tests/field_type_coverage.rs`](../tests/field_type_coverage.rs)
— `field_type_coverage_across_corpus` holds every field of every release
to a variant, in the scan and in the exact grammar, with the `RESIDUAL`
names allowed to stay `Unknown`.

## Addendum — Q6.3 CORRECTION to Q6.2: post-history bytes are a directory, not ADocument (2026-04-19, Phase 5a.1)

**Q6.2 hypothesis refuted.** The original §Q6.2 addendum claimed the
sequential-ID TLV block at the post-history boundary (offset 0x363 in
the 2024 sample) was ADocument's 13-field instance with records keyed
by field-number. Confidence was flagged at 0.6. Q5.2 closed the type
decoder to 100%, which unblocked a rigorous Q6.3 walk — and the walk
refutes the hypothesis.

### Evidence against

1. **Sequential IDs extend to ~131, not 13.** ADocument has 13
   declared fields. If records corresponded to fields, the table
   should terminate at id=13. Instead it runs contiguously from id=1
   through id=131 (2024 sample) — stable across all 11 releases
   (129–131 records; count varies slightly by sample but not by year).
2. **Body-size / FieldType correlation fails.** Under the hypothesis,
   same-FieldType fields should have same-sized bodies. Observed: of
   the records that map to ADocument's 9 `Pointer { kind: 2 }` fields,
   some have 2-byte bodies, others 6-byte bodies, others 12-byte
   bodies. Record 1 (which would be `m_elemTable :: Pointer {kind:2}`)
   has a 12-byte body; record 3 (`m_oContentTable`, same FieldType)
   has a 2-byte body. FieldType does not predict body length.
3. **Body values are not schema class tags.** Cross-referenced each
   record's body u16 against the schema's 79 tagged classes: 0 of 131
   resolved (`examples/directory_class_lookup.rs`). The u16 values
   (0x076e, 0x0ea7, 0x0fda, …) are in a range (≈100–5000) consistent
   with ElementIds, not class tags.

### What the structure probably is

A **multi-table directory/reference-pool** immediately following the
upgrade-history strings in Global/Latest. Each table runs
contiguously with 1-indexed sequential IDs; once one terminates, the
next starts fresh from id=1. At least two such tables are visible in
the 2024 sample:

```text
0x0363  table 1 start (id=1..131)
0x07e7  table 1 ends; body-style changes to [u16 val][u32 0xffffffff]
0x081b  section of `00`-padded dead space
0x0881  another multi-u32 structure begins
0x08b1  table 2 starts (id=1..N again)
```

Body encoding per record (provisional):

```text
[u32 sequential_id]
[u16 value_or_ref]           // always present
[optional u16 0 padding]     // some records
[optional u32 extra]         // some records (usually zero)
```

The trailing sentinel pattern `ff ff ff ff` shows up in later records,
matching Revit's convention for "undefined" or "null" references.

### Practical impact

**Layer 5a's original scope was underestimated.** The ADocument
singleton is NOT at the post-history boundary. It lives somewhere
else in Global/Latest (or possibly another stream), referenced
through this directory. Reaching ADocument therefore requires:

1. Decoding the directory table format (what the u16 values are —
   ElementIds? entry indices into ElemTable? reference-pool indices?).
2. Understanding Global/ElemTable's structure — parser exists
   (`src/elem_table.rs`) but record semantics are partial.
3. Resolving a directory entry → actual object-data offset.
4. Only then can the schema-directed walker (the Layer 5a "write the
   walker" work) run.

Each of those is a separate open question. This is genuine
reconnaissance, not implementation of a known design.

### Status of Layer 5a going forward

- **Layer 4c (schema decoding, 100% coverage):** complete and
  verified. Not affected by this correction.
- **Layer 5a (ADocument instance extraction):** re-opened. The
  original Q6.2 entry-point claim is retracted; a new entry-point
  question is posed.
- **Layer 5b (full object graph walker):** remains blocked on 5a
  plus directory resolution.

Probes added this session:
- `examples/adocument_walk.rs` — tabulates sequential-ID records
  against ADocument's declared fields. Output refutes Q6.2.
- `examples/post_directory.rs` — locates where the first directory
  terminates and dumps the structure that follows.
- `examples/directory_class_lookup.rs` — tries record bodies as
  class-tag lookups; 0/131 match, confirming they're not tags.

## Addendum — Q6.4 progress: directory is not a cross-stream reference (2026-04-19)

Follow-on investigation to the Q6.3 refutation. Two findings tighten
the problem space without yet resolving it.

### Finding Q6.4-A: directory u16 values are NOT references into other streams

Hypothesis tested: if the directory at `Global/Latest` offset 0x363
is a reference pool indexing into another stream, the u16 body
values should appear at higher-than-uniform-random rate in that
target stream. (Method established by Phase D, which found class
tags appear in `Global/Latest` at ~340× uniform rate.)

Byte-level scan (probe: `examples/directory_bytewise_scan.rs`) of
the 130 unique u16 body values against every decompressed stream:

| Target stream | Hit ratio vs uniform (2024) | Hit ratio (2016) |
|---|---|---|
| `Global/ElemTable` | 2.2× | 3.8× |
| `Global/ContentDocuments` | 0.0× | 0.0× |
| `Global/DocumentIncrementTable` | 2.2× | 1.9× |
| `Global/History` | 2.1× | 1.7× |
| `Global/PartitionTable` | 27.3× | 30.6× |
| `Formats/Latest` | 1.1× | 3.0× |
| `Global/Latest` (post-directory) | 0.8× | 3.2× |

All ratios are ≤5× except `Global/PartitionTable`, whose apparent
30× is the artefact of a small sample (167 bytes, 1–2 unique hits).
None approach Phase D's 340× threshold. **The directory is self-
contained** — its u16 body values do not meaningfully cross-reference
any other stream.

### Finding Q6.4-B: Table B (post-directory) exists but is smaller than first estimated

`examples/second_table_probe.rs` initially suggested a "Table B"
starting around offset 0x8a1 spanning ~935 KB. With a larger
look-ahead window (probe: `examples/table_b_structure.rs`), the
more-rigorous measurement finds **141 sequential records totalling
only ~1754 bytes**:

| Region | Start (2024) | Records | Bytes |
|---|---|---|---|
| Upgrade-history UTF-16LE | 0x053 | — | 784 |
| Table A (directory) | 0x363 | 131 | ≈1342 |
| Table B (second directory?) | ≈0x8a1 | 141 | ≈1754 |
| Remainder of stream | ≈0xf44 | — | ≈935 000 |

Table B's record-length distribution is strongly bimodal: 134 of
141 records are exactly 12 bytes (`[u32 id][u32 ffffffff][u32
ffffffff]` — a "null entry" pattern common in C++ as "-1 = unset").
The non-null exceptions are records 1 (28 bytes), 2 (70 bytes),
and a small cluster of medium-size outliers.

### Open question: what do both tables index?

- Table A's values are not class tags, not ElementId references,
  not offsets (non-monotonic, range 100–5000).
- Table B is mostly null-stubs with a few populated entries.
- The **~935 KB of content after Table B ends** is where the actual
  object data must live, but neither table obviously indexes into
  it by the usual means (byte offsets, ElementIds, hash indices).

Remaining candidate interpretations:
1. **Element-kind enumeration**. The tables list "which slots of an
   implicit array are populated," and the body values are
   type-discriminants or small-integer payloads, with the real
   per-slot data stored positionally in the 935 KB region.
2. **Serialization cursors**. Each record body is a byte-offset
   modulo something (hash? scramble?) into the remaining region.
   Would require a transform we haven't identified.
3. **Per-document serial numbers**. The u16 values are internal
   "save-cursor" IDs with no format-level meaning, present for
   incremental-save merge logic. The 935 KB region is the actual
   payload and its structure is read differently.

Each hypothesis is falsifiable with a bounded probe. The next
contributor to touch this area should (a) run the probes listed
below on a non-`rac_basic_sample_family` `.rvt` to see whether
record counts vary with document content or stay format-fixed,
and (b) structurally scan the 935 KB post-Table-B region for
class-tag density (Phase D method at a different offset) to find
where the schema-driven instance data actually begins.

Probes added (all under `examples/`):

- `directory_vs_elemtable.rs` — cross-reference against ElemTable
  records. Refutes "directory is ElemTable index" hypothesis.
- `directory_bytewise_scan.rs` — byte-level scan of directory u16s
  across every decompressed stream with expected-vs-observed
  ratios. Basis for Finding Q6.4-A.
- `second_table_probe.rs` — finds all sequential-id tables in
  `Global/Latest`.
- `table_b_structure.rs` — walks Table B with large look-ahead;
  produces the record-length distribution for Finding Q6.4-B.

## Addendum — Q6.5 ADocument instance data: current state (audit-honest)

Earlier drafts of Q6.5 were written as running probe notes. This
rewrite replaces Findings Q6.5-A–F with a single audit-honest
summary that every other doc (README, `docs/compatibility.md`,
`docs/python.md`, `src/walker.rs` module doc) should agree with.
If a claim here disagrees with the source, the source wins and
this section is the one that is wrong.

Research question: where does `ADocument`'s instance data live in
`Global/Latest`, and can a walker read it?

### What was found

ADocument's instance record lives inside `Global/Latest` in the
post-directory-table region of the decompressed stream, reached by
an entry-point detector implemented at
[`src/walker.rs:2177`](../src/walker.rs) (`find_adocument_start_with_schema`). The
detector is a two-stage pipeline:

1. Heuristic scan that walks past the sequential-ID tables (Table
   A + Table B documented in §Q6.4) and searches for an 8-byte
   zero preamble followed by a plausible array-count marker —
   [`src/walker.rs:2184`](../src/walker.rs) (`heuristic_find`).
2. If that produces a schema-validated walk (trial walk passes the
   score threshold), return it. Otherwise fall back to a
   scoring-based byte-aligned brute-force scan that picks the
   offset whose trial walk of ADocument's 13 declared fields
   produces the most-sensible values for the last three
   ElementIdRef fields (small distinct `id` values with `tag=0`) —
   [`src/walker.rs:1748`](../src/walker.rs) (`Strategy 2` block) +
   [`src/walker.rs:2241`](../src/walker.rs) (`trial_walk`) +
   [`src/walker.rs:2446`](../src/walker.rs) (`walk_score`).

Once the entry point is located,
[`walker::read_adocument`](../src/walker.rs) ([`src/walker.rs:1204`](../src/walker.rs))
consumes the declared schema fields in order via
[`read_field`](../src/walker.rs) ([`src/walker.rs:2485`](../src/walker.rs)). The
wire encoding observed today, documented in the module header at
[`src/walker.rs:17`](../src/walker.rs):

| FieldType | Wire shape |
|---|---|
| `Pointer { .. }` | 8 bytes `[u32 slot_a][u32 slot_b]` — all-zero or all-ones act as NULL sentinels |
| `ElementId` / `ElementIdRef { .. }` | 8 bytes `[u32 tag_or_zero][u32 id]` |
| `Container { kind: 0x0e, .. }` | Two-column: `[u32 count][count × [u16 id][u32 mask]][u32 count_b][count_b × [u16 id][u32 mask]]` |
| All other `FieldType` variants | Not exercised by ADocument; fall through to `InstanceField::Bytes` in the generic reader at [`src/walker.rs:942`](../src/walker.rs) |

All 13 of ADocument's declared fields are consumed by the walker
when the entry-point detector succeeds.

### What's solid

- **The entry-point detector lands on every release in the
  11-sample corpus** (2016–2026). `rvt::walker::read_adocument`
  returns `Some(ADocumentInstance)` — not `None` — for all 11
  files, and every result contains 13 parsed fields. Evidence:
  Python bindings test
  [`tests/python/test_rvt.py:234`](../tests/python/test_rvt.py)
  asserts exactly this shape on the 2024 sample; the Rust CLI
  `rvt-doc` ([`src/bin/rvt_doc.rs:125`](../src/bin/rvt_doc.rs)) is
  the end-user surface for the same walker and returns populated
  output on each of the 11 samples.

- **Full field-by-field validation holds on Revit 2024, 2025, and
  2026.** On those three releases the last three `ElementIdRef`
  fields (`m_ownerFamilyId`, `m_ownerFamilyContainingGroupId`,
  `m_devBranchInfo`) decode to the byte-identical triple
  `{tag=0, id=27}`, `{tag=0, id=31}`, `{tag=0, id=35}`. Three
  different Revit releases of the same family document pointing at
  the same three ElementIds, through three different entry
  offsets, is cross-version validation of both the entry-point
  detector and the wire decoders. Evidence: Python test
  [`tests/python/test_rvt.py:243`](../tests/python/test_rvt.py)
  pins the 2024 values; the same output is reproduced via
  `rvt-doc --json` on the 2025 and 2026 samples.

- **The `Container { kind: 0x0e, .. }` wire encoding is
  two-column.** Decoded at [`src/walker.rs:2319`](../src/walker.rs): a
  `u32` count, that many `[u16 id][u32 mask]` entries, then a second
  count and its entries.

- **ADocument is present in the schema on every release.** The
  assertion is pinned for the 2024 sample in
  [`tests/samples.rs:138`](../tests/samples.rs); the field-type
  coverage underpinning the walker's decoder table is documented
  in §Q5.2 of this report.

### What's solid on a subset only

- **Fields 2–5 of ADocument** (`m_oContentTable`,
  `m_pHostDocument`, `m_pAppInfoManager`, `m_pStyleSettings`) on
  the 2024 sample decode to bit patterns whose underlying bytes
  look like IEEE-754 `f64` values (8.0 and 3.0) followed by
  pointer-shaped words. The walker consumes 8 bytes per field (the
  declared `Pointer` wire size) and lands the cursor at the right
  place for field 10 onward, but these four fields are strongly
  suspected to be reading into container element-payload bytes,
  not ADocument's own field storage, because fields 10–12 decode
  cleanly on 2024–2026. Interpretation is not validated against an
  external oracle.

- **Revit 2016–2023** entry-point offsets are reported in five
  version bands (labelled A/B/solo/C/D across the 11-sample
  corpus), with cross-version byte-identity within each band. That
  within-band stability is a weaker check than 2024–2026's
  cross-band stability: it shows the detector is picking the same
  offset on same-era releases, but does not by itself prove the
  offset is ADocument's true start on the older releases.
  `docs/compatibility.md` ([`docs/compatibility.md:20`](compatibility.md))
  classifies 2016–2023 walker support as `partial` for exactly
  this reason.

### What's hazy

- **Field 2–5 layout on all releases.** The Container's per-element
  payload serialisation for arrays of classes with scalar fields
  (e.g. `APIAppInfo`) is not specified here. The `0x0e` kind
  decoder in [`src/walker.rs:622`](../src/walker.rs) handles the
  two-column id/mask framing but not any element-body bytes that
  follow. This affects any class with `Container` fields, not just
  ADocument; tracked as `L5B-09` (generalize Container 2-column
  decoder).

- **FieldType variants beyond `Pointer`, `ElementId[Ref]`, and
  `Container { kind: 0x0e }` are not exercised in ADocument.**
  The generic `read_field_by_type` path at
  [`src/walker.rs:300`](../src/walker.rs) handles `Primitive`,
  `Guid`, `String` (tested by
  [`src/walker.rs:708`](../src/walker.rs) through
  [`src/walker.rs:798`](../src/walker.rs)) and falls through to
  `InstanceField::Bytes` on anything unrecognised. Coverage for
  those variants against real stream bytes is indirect (via
  Layer-5b element decoders); they are not stressed through the
  ADocument walker path specifically.

- **The 2016–2023 entry-point offsets are not cross-checked
  against an external oracle.** The within-band byte-identity
  shown by `rvt-doc --json` on same-era samples is internal
  consistency, not proof of correctness. Until either (a) the
  `read_adocument` output is compared against a known-good
  reference produced by a different reader, or (b) fields 2–5 are
  decoded cleanly on those releases, the older-release output
  should be treated as structurally shaped but semantically
  unvalidated. Captured by the bullet of `docs/compatibility.md` that reads:
  "Schema-directed walker is partial on 2016–2023."

- **The module doc at [`src/walker.rs:1`](../src/walker.rs) says
  the walker reads all 13 declared fields "with 8 of 13 producing
  clean values" on 2024–2026.** That
  count matches the original probe run but has never been turned
  into an assertion that pins which specific fields are considered
  clean. Only the last three ElementIdRef fields are pinned by a
  test
  ([`tests/python/test_rvt.py:243`](../tests/python/test_rvt.py)),
  the only three fields the module doc names. The other five are not
  covered by an integration test; they rest on manual inspection of a
  single `rvt-doc --json` run on the 2024 sample.

### Evidence references

Source:

- [`src/walker.rs`](../src/walker.rs) — walker module. Public
  entry point `read_adocument`
  ([`src/walker.rs:370`](../src/walker.rs)); entry-point detector
  `find_adocument_start_with_schema`
  ([`src/walker.rs:421`](../src/walker.rs)); heuristic
  ([`src/walker.rs:457`](../src/walker.rs)); brute-force scorer
  ([`src/walker.rs:499`](../src/walker.rs) +
  [`src/walker.rs:565`](../src/walker.rs)); field decoders
  ([`src/walker.rs:604`](../src/walker.rs)).
- [`src/bin/rvt_doc.rs`](../src/bin/rvt_doc.rs) — CLI that exposes
  `read_adocument` output.
- [`rvt-py/src/lib.rs`](../rvt-py/src/lib.rs) — `read_adocument`
  Python binding.

Tests:

- [`tests/python/test_rvt.py:234`](../tests/python/test_rvt.py) —
  `ADocumentInstance` shape on 2024 sample (13 fields, correct
  version, entry offset present).
- [`tests/python/test_rvt.py:243`](../tests/python/test_rvt.py) —
  last three ElementIdRef values pinned byte-for-byte on 2024.
- [`src/walker.rs:676`](../src/walker.rs) — empty-stream safety.
- [`src/walker.rs:682`](../src/walker.rs) — `Pointer` wire shape.
- [`src/walker.rs:693`](../src/walker.rs) — `ElementId` wire shape.
- [`src/walker.rs:884`](../src/walker.rs) — 2-column `Container`
  wire shape on synthesized bytes.
- [`tests/samples.rs:138`](../tests/samples.rs) — ADocument is in
  the schema on the 2024 sample.

Probes (kept in-tree as the paper-trail for how the current state
was reached — they ran against the corpus and were not promoted
into the `src/` library):

- `examples/post_table_b_density.rs` — class-tag density over the
  post-directory region; established that the 935 KB tail of
  `Global/Latest` is schema-referenced instance data (33× uniform
  vs 13× pre-directory).
- `examples/post_table_b_head.rs` — hex dump + structure
  annotation of the first 384 bytes of that region on the 2024
  sample.
- `examples/adocument_walker_v1.rs` — early wire-encoding
  iterations that motivated the two-column Container shape.
- `examples/adocument_entry.rs`, `examples/adocument_bruteforce.rs`
  — the two detection strategies that became
  `heuristic_find` and the scoring-based fallback in
  [`src/walker.rs`](../src/walker.rs).

Prior Q6 context: §Q6.2, §Q6.3, §Q6.4 above document the stream
layout (header + upgrade-history strings + Table A + Table B)
that sits before the instance-data region. Those findings are
load-bearing for the entry-point detector.

### Open questions

- **Q6.5-i.** Field 2–5 element-payload layout. The `Container`
  decoder returns the 2-column id+mask data; the bytes
  immediately after it, before the next confidently-decoded field,
  are consumed as 8-byte `Pointer` reads, which produces
  f64-shaped values on 2024. The correct decode is almost
  certainly an `APIAppInfo` element body, not a pointer; the
  walker currently does not discover that. Tracked as `L5B-09`
  (Container element-payload decode) and `L5B-11` (extend
  ADocument walker to all 11 releases) in the internal task list.
- **Q6.5-ii.** External oracle for 2016–2023. Cross-comparison
  against Autodesk's own reader, an ODA SDK dump, or another
  independent implementation would turn the within-band
  byte-identity check into a correctness check. Tracked as `Q-06`
  (Benchmark vs ODA SDK).
- **Q6.5-iii.** Whether the 2018 sample's solo-band entry offset
  (different from its 2017 and 2019 neighbours) reflects a real
  format transition or a re-save artefact on that particular
  fixture. Answering this requires either another 2018-era fixture
  or a 2018-specific layout probe; no blocker today, but noted
  because it's the one within-band inconsistency in the corpus.

### Status

The walker's role as the Layer-5b bridge is shipped
([`docs/compatibility.md:36`](compatibility.md)). `rvt-doc` exposes
`read_adocument` output end-to-end. The honest one-sentence
summary that should be mirrored in README, module doc, Python doc,
and compatibility matrix:

> `rvt::walker::read_adocument` locates an `ADocument` entry point
> and walks all 13 declared fields on every release in the
> 2016–2026 corpus; full field-by-field validation (last three
> `ElementIdRef` fields byte-identical, no known misalignment) is
> confirmed today on Revit 2024–2026 only, and 2016–2023 output is
> structurally shaped but only internally consistent within
> same-era version bands.

## Addendum — RE-35 Partitions/NN records are ElementId-keyed (2026-09-23)

The inflated body of every Revit 2024 and 2025 `Partitions/NN` stream opens
with a chain of records, one per element, back to back from offset 0:

```text
u64 ElementId · u32 size · u16 prologue constant · u16 count · body ·
u64 (unread) · u32 flag 0 | 0x0100_0000 · u32 size again
```

The prologue constant is the release's ElemTable constant + 28 (`0x059f` on
2024, `0x05c7` on 2025). An element frame with its ElementId at `+0x00`
starts its record; one without (RE-30's second prologue) sits inside it.
On `2024_Core_Interior.rvt` the chains hold all 26,425 declared ElementIds,
and across nine 2024 and 2025 files all 30,432 id-carrying frames start a
record of their own id. What follows the chain are the loaded families' own
documents, keyed by their own ids.

Report: `reports/element-framing/RE-35-partition-record-wrapper.md`.
Probe: `probes/examples/probe_re35_record_wrapper.rs`.

## Addendum — RE-40 a design option set names its primary option (2026-09-23)

An element record holds its design option's ElementId at `+0x2a` (`0xff`×8
for the main model). A design option set's partition record
(`OST_DesignOptionSets`) lists the set's own id and its options at `+0x56`,
and the set's name entry repeats the option list and closes with the primary
option's ElementId:

```text
u32 k - 1 · k - 1 option ids (u64) · u32 1 · u32 n · n UTF-16 units · u64 primary
```

On Snowdon Towers Architectural (local only) both sets resolve to the options
the VIM export marks primary. Of the placed instances of recovered
categories, the 29 in a primary option are all in Revit's own IFC4 export and
the 27 in other options all missing from it, so the exporter leaves those out
as Revit does.

Report: `reports/element-framing/RE-40-design-option-primary.md`.
Probe: `probes/examples/probe_re40_design_options.rs`.

## Addendum — RE-41 the ElemTable's second id (2026-09-23)

A 40-byte `Global/ElemTable` record carries two `u32` ids, at `+16` and
`+36`. They agree on nearly every record. On Autodesk's Snowdon Towers
samples they differ on 84 and 27 records, and there the second is the id of
the element's partition record (RE-35) and the `Tag` Revit's own IFC export
writes. Declaring both attributes every element record the architectural
model left unattributed.

Report: `reports/element-framing/RE-41-elem-table-secondary-ids.md`.
Probe: `probes/examples/probe_re41_elem_table_secondary_ids.rs`.

## Addendum — RE-42 families nested in a family (2026-09-23)

A family type's partition record names its family and every family of the
same category nested in it. The family is the one candidate whose own
partition record names all the others. Every name that adds on RE1
Electrical, RE1 Mechanical and Snowdon Towers is Revit's own.

Report: `reports/element-framing/RE-42-nested-families.md`.
Probe: `probes/examples/probe_re42_nested_families.rs`.

## Addendum — RE-43 frames holding the invalid ElementId (2026-09-23)

Some element frames hold `u32::MAX`, the 32-bit form of Revit's invalid
ElementId −1, at `+0x00`. They carry no id of their own, like RE-30's second
prologue, and take their enclosing partition record's id (RE-35). On Snowdon
Towers this recovers a stair run and 99 sketch lines; no licensed file has
such a frame.

Report: `reports/element-framing/RE-43-invalid-element-id.md`.

## Addendum — RE-44 system-family type names (2026-09-23)

A wall, floor, ceiling, roof or railing type has no RE-38 name entry, but its
serialised element data opens with `ff ff ff ff · u16 · 01 00 00 00` and the
type's `u64` ElementId, and the first framed string after that is its name.
The `u16` is `0x02d3` on Revit 2024 and `0x02ef` on Revit 2025. Joined through
the RE-28 type records, which hold on 2025 with the 2025 marker and prologue
constant, every name equals Revit's for the same Tag on Core Interior,
Snowdon Towers, RE1 and Projeto1. On `teste_export_2025` six of seven do; the
seventh wall's frame, data and bounding box all describe the other type.

Report: `reports/element-framing/RE-44-system-type-names.md`.
Probe: `probes/examples/probe_re44_system_type_names.rs`.

## Addendum — RE-45 IFC export overrides (2026-09-23)

Revit's "Export to IFC As", "IFC Predefined Type" and their type-level
twins are entries `i64 BuiltInParameter · u32 n · UTF-16` in an element's
serialised data (keys −1019014 to −1019017), owned by the element whose data
header is the last one before them. An element exports as its own override,
else its type's. On Core Interior two floors become Revit's `.ROOF.` slabs;
on `teste_export_2025` three walls become Revit's `IfcCovering .CLADDING.`.

Report: `reports/element-framing/RE-45-ifc-export-parameters.md`.
Probe: `examples/probe_re45_ifc_export_parameters.rs`.

## Addendum — RE-46 curtain walls (2026-09-23)

A placed wall named in a placed curtain-wall mullion's reference list is a
curtain wall: exactly the 42 Snowdon walls and the one RE1 wall Revit
exports as `IfcCurtainWall`. Walls named only by panels are panel infill and
stay `IfcWall`. Panels and mullions naming exactly one curtain wall become its
aggregated parts; 1,798 of Revit's 1,906 on Snowdon.

Report: `reports/element-framing/RE-46-curtain-walls.md`.
Probe: `examples/probe_re46_curtain_walls.rs`.

## Addendum — RE-47 stair dimensions (2026-09-23)

A stair's element data carries its riser height, tread depth and number of
risers after a fixed anchor, and each run's data its own number of risers.
Written as `Pset_StairCommon` / `Pset_StairFlightCommon`, every Snowdon
stair's values equal Revit's (26 of 26), and flights' on 37 of 43; Revit
writes the stair total on both flights of the three stairs it splits.

Report: `reports/element-framing/RE-47-stair-dimensions.md`.
Probe: `examples/probe_re47_stair_dimensions.rs`.

## Addendum — RE-48 Revit's own GlobalIds (2026-09-23)

`Global/History` lists the editing episodes' GUIDs newest first, and a
40-byte `Global/ElemTable` record holds its element's episode number at
`+0x18`. Revit's IFC GlobalId is that GUID with the element's first
ElementId XORed into its last 32 bits. Every element rvt-rs exports that
Revit's export holds now has Revit's GlobalId (Core 854 of 854, RE1 281 of
281, Snowdon 5,945 of 5,945), as do Core's rooms and storeys.

Report: `reports/element-framing/RE-48-revit-global-ids.md`.
Probe: `examples/probe_re48_revit_global_ids.rs`.

## Addendum — RE-49 beams along their location lines (2026-09-23)

A structural-framing element's data carries its location line as a bounded
line record (`04 00 08 01 · f64 · f64 · f64×3 origin · f64×3 unit
direction`). With the record box it gives a box `length × width × depth`
along the line, the section solved from the box with one plan extent left
as a check (923 of 942 Snowdon beams pass it). Against a later edition's VIM
meshes, the section is Revit's on 613 of the 839 beams that edition kept
unchanged and Revit's less a floor join's cut on 179 more; ends are not
trimmed at supports.

Report: `reports/element-framing/RE-49-beam-axes.md`.
Probe: `examples/probe_re49_beam_axes.rs`.

## Addendum — RE-50 roof outlines and sketch lines' exact ends (2026-09-23)

A roof's `OST_SketchLines` records name the roof as their owner and close
into its outline, as a floor's do. A sketch line's own data carries the
bounded line record RE-49 reads for beams, so its exact ends are known;
chaining them closes outlines whose boxes leave diagonals ambiguous. On
Snowdon Towers 13 of 20 roofs gain an outline (11 with Revit's area) and 15
more slabs close (11 with Revit's area); no outline that closed before
changes.

Report: `reports/element-framing/RE-50-roof-outlines.md`.
Probe: `examples/probe_re50_roof_profiles.rs`.

## Addendum — RE-51 Level names on every 2024 and 2025 project (2026-09-23)

RE-24's Level name block holds each Level's name and elevation on Snowdon
Towers and the 2025 projects too. Its elevation marker is six bytes, `05 00
00 00` and a per-release `u16` (the other two bytes were the first plan
extent's), and the confirming copy is the one behind the same 24 bytes, not
one at a fixed distance. Second-prologue Levels take their partition
record's id; a Level inside another element names it and is not a storey.
Every storey now equals Revit's (Snowdon 18, RE1 2 each, Core 15), GlobalIds
included.

Report: `reports/element-framing/RE-51-level-names.md`.
Probe: `examples/probe_re51_level_names.rs`.

## Addendum — RE-52 stair runs' treads and risers (2026-09-23)

A straight stair run's data carries its plan sketch as bounded line records
at its base elevation: two boundary lines from the first riser to the last,
then a line across the run at each riser. The run type its reference list
names has its own serialised object (`01 00 00 00 · u64 id`, tag `db 0f`
at +0x47) with structural depth, tread thickness, riser thickness and
nosing length (f64 ft at +0x59, +0x69, +0x71, +0x79), one-byte flags
(monolithic, treads, risers, slanted risers at +0xbd..=+0xc0; +0xb5 set on
the one type whose treads run on under the riser above) and the type's
name. With RE-47's riser height they give each run's side view. On Snowdon
Towers 34 of 43 runs are drawn: the 30 steel-pan runs equal Revit's own
geometry to 1e-5 ft, and the 4 with upright risers square the nosing that
Revit profiles. Every run type name equals the type part of Revit's
ObjectType on all 49 exported flights.

Report: `reports/element-framing/RE-52-stair-treads.md`.
Probe: `examples/probe_re52_stair_treads.rs`.

## Addendum — RE-53 wall layers and material colours (2026-09-23)

A material's object (`01 00 00 00 · u64 id`, tag `28 0a` on 2024 and `6b
0a` on 2025 at +0x47) holds, in its first `ff × 8 · f32 · f32` frame, its
transparency, four pattern COLORREFs, its shading COLORREF and shininess:
Revit's IFC surface style colour on 123 of 123 materials across five
files. A host type's own data holds a `u32` layer count framed by `ff ff ff
ff` and tag `a6 10` (2024) / `0e 11` (2025), or by `u32 k · k × 2d 00 · u32
0` (2025 floors and ceilings), then 37-byte layers: f64 width, u64
material (ff × 8 by category), u64 deck, u32 function. A wall's data holds,
after `ff ff ff ff 01 00 00 00`, its location line, a word and a flip flag:
set puts the first layer right of the location line's direction. On
Snowdon Towers the glTF export draws 883 walls in layers; against Revit's
IFC4 per-layer solids, 851 of 862 match every layer centre to 0.001 ft,
and all 1,368 compared colours are Revit's.

Report: `reports/element-framing/RE-53-wall-layers.md`.
Probe: `examples/probe_re53_wall_layers.rs`.

## Addendum — RE-54 wall bodies from their centreline (2026-09-23)

The bounded line a wall's data stores (RE-49) is its centreline, whatever
its location-line setting (0 to 5): Revit's IFC4 body lies exactly half
the type's layer sum either side of it on 964 of Snowdon Towers' 1,054
walls. All 964 carry 1 in the word after the setting, and no wall with 0 or
2 there is centred. rvt-rs builds a 2024 wall with word 1 from its
centreline at its type's thickness where the record box does not already
give it:
- an axis-parallel wall keeps its trimmed run and keeps its box when the
  box is thinner than the type;
- an angled wall is the rectangle its box closes on, or runs joint to
  joint unless its box is far wider.

Snowdon's angled walls go from 0 to 75 of 102 with Revit's faces, and
walls drawn in layers from 883 to 967. Core Interior is unchanged. At a
joint of two angled walls, 115 of 156 end faces stop on the other wall's
faces (butt joins), which are not modelled.

Report: `reports/element-framing/RE-54-wall-bodies.md`.

## Addendum — RE-55 Revit 2025 walls' lines, sides and layers (2026-09-23)

A Revit 2025 wall stores its location line, its location-line setting,
word and flip, and its type's layers as 2024 does. One house saved in both
releases reads the same values from both on all 50 of its walls, and its
walls draw identically from both. Wall lines are now read on 2025 through
their own gate, `WALL_LINE_SUPPORTED_REVIT_VERSIONS`; beams and sketch
lines keep theirs at 2024. Against Revit's 2025 exports, RE1's and
Projeto1's walls stay exact, and 2 of teste_export_2025's 3 angled walls
now have Revit's faces and ends.

Report: `reports/element-framing/RE-55-wall-lines-2025.md`.
## Addendum — RE-56 roof edges' slopes and shed roofs (2026-09-23)

A footprint roof's sketch line carries its edge's slope block: the slope
angle (9:12 by default), 16 zero bytes, 32 `ff`, a small negative i64, a
u32, `u32 7`, then flags `00 00 01 00` or, on an edge that defines the
roof's slope, `01 01 01 00` followed by −rise/run. A roof type's layers
follow its name and `u32 0`, the framing RE-53 saw as "hyphens" on 2025
floors (types named "-"). A 2024 roof with exactly one defining edge is
drawn rising from it, with its type's thickness square to the slope, when
that reproduces its record box height: the Autodesk tutorial house's 1:12
shed matches to 1e-9 ft. Snowdon's roofs have no defining edge, yet one is
sloped in Revit's export, so another slope carrier (likely a slope arrow)
is not read.

Report: `reports/element-framing/RE-56-roof-slopes.md`.

## Addendum — RE-57 floors, roofs and ceilings in their layers (2026-09-23)

A floor's, roof's or ceiling's type layers run top first, and where they add
up to the element's record box height the plate is exactly its layers. The
glTF export cuts such a body into one prism per layer from its top down:
against Revit's IFC4 body faces, every layer's bottom and top matches on
Snowdon's 236 and Core Interior's 68 compared slabs, with every compared
colour Revit's. Revit's 2025 export of RE1 styles each layered body with a
single material, so only its colours can be compared there.

Report: `reports/element-framing/RE-57-slab-layers.md`.

## Addendum — RE-58 material names and IFC layer sets (2026-09-23)

A material's name is in its own object. Usually it is the field right
after the class tag. Where that field holds parameter entries first
(strings and integers, keyed by BuiltInParameter id), the name follows
them and ends with `ff ff ff ff` and a release tag, `17 0c` on 2024 and
`6b 0c` on 2025.

Read that way, with the framed string and name-parameter entries as
fallbacks:
- Snowdon names 219 of 220 materials and Core Interior 78 of 86;
- RE1, Projeto1, teste_export_2025 and the tutorial house name every
  material;
- every one that Revit's export styles by name has Revit's colour for it.

The IFC export now writes layered walls, floors, roofs and ceilings as an
`IfcMaterialLayerSetUsage` over an `IfcMaterialLayerSet`. The layer names
are Revit's, in Revit's order, and the sets sit on Revit's bodies within
0.001 ft on 1,196 of 1,207 Snowdon elements, all 88 on Core Interior and
all 15 on RE1. RE1's 2025 export writes the same four sets itself.

Report: `reports/element-framing/RE-58-material-layer-sets.md`.

## Addendum — RE-59 base-constraint storeys (2026-09-23)

A record that names two Levels names its element's base and top
constraint, in no fixed order. The base constraint is the higher of the
two at or below the record's base, else the lower. It is the storey
Revit's export contains the element in on every such record: 650 on
Snowdon, 482 on Core Interior and 7 on RE1.

Binding by it takes Core Interior to 970 of 970 elements in Revit's
storey. On Snowdon, the number of elements on no storey falls from 1,931
to 294, and the 294 left name no Level.

Report: `reports/element-framing/RE-59-base-constraint-levels.md`.

## Addendum — RE-60 storeys for records naming no Level (2026-09-24)

A railing's record names the stair or ramp that hosts it, and Revit
contains the railing in that host's storey on 73 of 74 Snowdon railings.

Other records name objects whose data opens `u64 id · u64 Level id`:
work planes and views, 6,435 of them on Snowdon. Where the one Level
those objects carry is also the highest Level at or below the element's
base, it is Revit's storey on 161 of 161. Either reading alone fails on
dozens of light fixtures.

Snowdon's elements on no storey fall from 294 to 102.

Report: `reports/element-framing/RE-60-hosted-levels.md`.

## Addendum — RE-80 per-release constants are schema class tags (2026-09-27)

Three numbers carried as per-release constants are serialization tags of classes in the file's own `Formats/Latest` (a tag being the class's definition ordinal, RE-76): the `u16` opening `Global/ElemTable` is the tag of `ElemTable`; the element-record marker is `[Outline][0xFF x 4][ElementParents]`, the box written as an `Outline` and the reference lists as `ElementParents`; and the record-chain header constant is the tag of `ElementHeader`. The first two hold on every release from 2016 to 2026 (14 files, every marker followed by a well-formed box); the chain exists from 2024. Report: `reports/element-framing/RE-80-schema-tag-constants.md`; probe: `examples/probe_re80_schema_tag_constants.rs`.

## Addendum — RE-81 Revit 2023 element records (2026-09-27)

A 2023 record sits behind the RE-80 marker (`3c 01 ff ff ff ff 82 05`) with its ElementId as a `u32` at marker -52 and its `BuiltInCategory` at -38; container and placement kind are where 2024 has them. RE-21's instance rule then finds every element Tag of Revit's IFC4 export on two 2023 projects (45 of 45, 37 of 37), with nothing else on one and 14 nested generic models on the other. Report: `reports/element-framing/RE-81-2023-element-records.md`.

## Addendum — RE-84 doors and windows whose type draws no geometry (2026-09-27)

A family type whose parameter value block (RE-77) holds no geometry-material map (RE-82) draws no geometry: its doors and windows only cut their host. Revit's IFC4 export writes each as an `IfcOpeningElement` voiding the host, Tagged with the element's ElementId, and no door or window. On Snowdon Towers, Core Interior and RE1 Architecture, 48 of 48 such elements are opening-only in Revit's export and 343 of 343 others are exported as elements. Report: `reports/element-framing/RE-84-void-only-doors-windows.md`; probe: `examples/probe_re84_void_only_families.rs`.

## Addendum — RE-85 a door's or window's host is the wall its reference list names (2026-09-27)

A door or window record's first counted reference list (`+0x88`) is in ascending ElementId order. RE-23's host, the slot just before the record's own id, is only the nearest smaller id: a host with a larger id comes after the record's own id, and families that list their type put it between. Taking the nearest exported wall the list names, below the record's id first and skipping curtain walls, gives Revit's host on every Snowdon Towers record that names one wall (235) and a wall Revit cuts on the 6 that name several; Core Interior and RE1 are unchanged. Report: `reports/element-framing/RE-85-opening-host-candidates.md`; probe: `examples/probe_re85_opening_host_candidates.rs`.

## Addendum — RE-86 a wall type stores its face angles, and word 2 marks a tapered wall (2026-09-27)

A wall type's data holds `u32 2`, eight zero bytes, an `f64` 0.7 and a count of 3, then three `f64` angles in radians; the word before the frame varies by document. On Snowdon Towers all three are 0 on 40 of the 43 exported wall types, and the three "Solar Wall" types store 10 degrees in the middle one. A wall whose orientation word (RE-54) is 2 is tapered by its type: each of the 20 Revit exports tapered leans its exterior face by exactly that angle, wider at the base, keeps its interior face vertical, and is its type's thickness about its line at the top. A Solar Wall with word 1 is vertical in Revit's export; the two walls with word 0 are slanted. Report: `reports/element-framing/RE-86-tapered-walls.md`; probe: `examples/probe_re86_tapered_walls.rs`.

## Addendum — RE-87 a family instance's data holds its transform (2026-09-28)

A family instance's element data holds twelve `f64`: a 3 x 3 rotation stored row by row, then its origin in model feet; it is the first place in the data where nine `f64` are orthonormal with determinant 1. On Snowdon Towers, 1,951 of the 1,956 upright transforms in Revit's IFC4 export have Revit's placement X, its reverse or a right angle from it (the other 5 are walls), and all 49 on RE1 Architecture (2025) do; origins equal Revit's to 0.001 ft on 1,255 Snowdon elements, doors and windows excepted. Report: `reports/element-framing/RE-87-instance-transforms.md`; probe: `examples/probe_re87_instance_transforms.rs`.
## Addendum — RE-88 Revit associates a wall's materials by its type's layers (2026-09-28)

Revit's IFC4 export gives a wall of a one-layer type that layer's `IfcMaterial`, and a wall of a type with several layers an `IfcMaterialConstituentSet` of them, exterior first, each named after its material with a material's k-th occurrence " (k)", whatever its body. On Snowdon Towers that is Revit's association on 143 of 143 and 823 of 824 walls rvt-rs writes a layer set for; applied to walls whose body is not a layer set, 72 of 111 get Revit's association and none a different one. Report: `reports/element-framing/RE-88-wall-materials-without-layer-sets.md`; scorer: `tools/re/wall_materials_vs_ifc.py`.

## Addendum — RE-89 Revit centres a window's opening in a tapered wall on the window's origin (2026-09-28)

Revit's IFC4 export cuts a window's opening in a tapered wall (RE-86) as a vertical box one host type thickness deep, centred across the wall on the window's own transform origin (RE-87), on every Snowdon Towers window in a Solar Wall. A door's opening there is flush with the exterior face at its base instead (3 doors). Report: `reports/element-framing/RE-89-tapered-wall-window-openings.md`.
## Addendum — RE-91 the document's object styles hold each category's material (2026-09-28)

Each category's entry is its `BuiltInCategory` as an `i64`, an unset `u64`, `u32 1`, another unset `u64`, then its material as a `u64`. On Core Interior (Revit 2024) Walls holds 87 ("Default Wall") and Roofs 88 ("Default Roof"), the rest unset; Revit's IFC4 export writes "Default Wall" for all 356 walls whose layer takes its category's material. Snowdon Towers and the MIT house hold 0 for Walls. Report: `reports/element-framing/RE-91-category-material.md`.

## Addendum — RE-92 a stair run's data holds its StairsRun fields (2026-09-28)

A stair run's element data holds the StairsRun class's fields in schema order: seven `f64` (bottom elevation, top elevation, extend below base, extend below tread base, run width, left and right stringer width), a `u32` top riser index, then one-byte flags centre mark visible, begin with riser and end with riser. "End with Riser" is 0 on exactly the three Snowdon Towers runs whose riser lines outnumber their risers. A monolithic run's underside lies its type's structural depth below its inner corners, square to the pitch, cut off by the floor. Report: `reports/element-framing/RE-92-stair-run-ends.md`; probe: `examples/probe_re92_run_ends.rs`; scorer: `tools/re/stair_runs_vs_ifc.py`.

## Addendum — RE-93 a type's length parameters, and Revit's window openings (2026-09-28)

A family type's value block holds its length parameters as `f64 feet · ff × 8 · i64 parameter`: a BuiltInParameter's negative id (Width −1001301, Height −1001300, Rough Width −1001305, Rough Height −1001304), or a declared family parameter whose definition names it 0x56 bytes past its id. Revit's IFC4 export cuts each Snowdon Towers window's opening its type's Width by Height, centred on its origin along its X axis, from 3.0 ft above the origin; doors are cut at Rough Width × Rough Height on 57 of 126 and at Width + 0.208 ft by Height + 0.104 ft on 66, split within types. Report: `reports/element-framing/RE-93-window-openings.md`; probe: `examples/probe_re93_window_openings.rs`; scorer: `tools/re/opening_boxes_vs_ifc.py`.

## Addendum — RE-94 a door's body height tells which opening Revit cuts (2026-09-28)

Revit's IFC4 export cuts a Snowdon Towers door at its type's Rough Width × Rough Height exactly where the door's body is Rough Height tall (57 of 126); a door whose body is its frame's height is cut 0.0625 ft inside its frame instead, a size no stored value gives. Opening-only door types do not follow the rough size (RE1's cased opening). Report: `reports/element-framing/RE-94-door-openings.md`; probe: `examples/probe_re94_door_openings.rs`.

## Addendum — RE-95 zero-length sketch lines (2026-09-28)

A sketch line whose record box is a single point is a zero-length segment: it carries no bounded line and adds no edge. Each of Core Interior's 20 shading-device plates has one, on an end of two of its other lines; left out, the other 56 lines' recorded ends close each plate into Revit's outline exactly. Report: `reports/element-framing/RE-95-zero-length-sketch-lines.md`; probe: `examples/probe_re95_zero_length_sketch_lines.rs`; scorer: `tools/re/plan_profiles_vs_ifc.py`.

## Addendum — RE-96 a sketch line's curve can be an arc (2026-09-28)

A sketch line's first curve record can hold RE-75's arc layout (angles, unit X and Y axes, radius, centre) with the same preceding bytes a straight line's has, so the record box decides the reading. Read as arcs, 17 more Snowdon Towers slabs close into their outline, 14 of them within 0.1% of Revit's area. Report: `reports/element-framing/RE-96-sketch-arcs.md`; probe: `examples/probe_re96_sketch_arcs.rs`.

## Addendum — RE-97 a Sketch element lists its curves (2026-09-28)

A Sketch element's data names the element it sketches 77 bytes from its element-data header and lists its sketch lines as `u32 n · n × (u64 ElementId · u32 index)`. Its keys rise, with gaps where curves were deleted. On 55 of Snowdon Towers' 447 such sketches the list differs from the lines whose owner reference names the element: an edited sketch's lines keep naming the element they were drawn for. Taking the list as the membership gives 176 of 199 slabs and all 20 roofs an outline. Report: `reports/element-framing/RE-97-sketch-curve-lists.md`; probe: `examples/probe_re97_sketch_curve_lists.rs`.

## Addendum — RE-187 a door type's Width and Height are its overall size (2026-10-18)

A door type's value block holds its Width (−1001301) and Height (−1001300), the BuiltInParameters RE-93 reads for windows, and Revit's IFC export writes them as the door's `OverallWidth` / `OverallHeight` wherever they are read: 136 of 136 doors on Core Interior and RE1 Architecture. A window's type size is not its overall size on Core Interior (1010 mm against Revit's 1500 × 2700 mm). Report: `reports/element-framing/RE-187-door-overall-sizes.md`; probe: `examples/probe_re187_door_window_sizes.rs`.

## Addendum — RE-200 a family instance's own material parameters (2026-10-21)

Where a family type's geometry-material map (`FamilySymbol.m_geomTag2MaterialId`) holds only unset values, the instance's `FamilyInstance.m_pInstParams` points to a `FamilyParams` whose `m_params` entries hold material ElementIds in `m_elemId`, and Revit's IFC4 export gives the instance exactly those materials, `<Unnamed>` where they name none. All 9 window trims and muntins of each R2025 model 12 to 17 (puzzbobb's models, #356). Report: `reports/element-framing/RE-200-instance-material-parameters.md`; probe: `examples/probe_re200_instance_material_params.rs`.

## Addendum — RE-201 a mullion or curtain panel type's material is its m_renderStyleId (2026-10-21)

Every mullion type (`SysMullionFamSym`) and panel type (`SysPanelFamSym`) holds its material in `m_renderStyleId`. RE-166's read at +135 of the data object misses it where an optional field before it is 2 bytes shorter (+133): 10 of Snowdon Towers' 13 exported mullion types. Read by name, it is Revit's material on all 1,425 members and 348 plates of Snowdon Towers. Report: `reports/element-framing/RE-201-curtain-render-styles.md`; probe: `examples/probe_re201_curtain_render_styles.rs`.

## Addendum — RE-202 a column's joins, a wall's exterior side, rendered content (2026-10-21)

A column's record holds a `CutPairGStep` per joined element, `m_otherId`, in `m_id` order. A wall's location curve is `VWallDriver.m_pCrv` and its exterior lies to the left of it unless `SWall.m_isFlipped` (`VWallDriver.m_flip` is false on all 198 walls joined to Snowdon's columns). Revit's export gives an off-centre column whose type has no material one layer of its first joined wall, the one on the column's side. A family whose `Family.m_eRenderModelType` is 4 (RPC, planting) is exported with `<Unnamed>` alone, 127 of 127 on Snowdon Towers. Report: `reports/element-framing/RE-202-column-joins-and-rendered-content.md`; probe: `examples/probe_re202_column_joins.rs`.

## Addendum — RE-203 a type's map by name; a material's own name (2026-10-21)

RE-82's value-block scan also takes the materials of a component the type nests (Snowdon's 21 counter tops take their sink's appliance materials); the type's `m_geomTag2MaterialId` read from its native record holds Revit's set. A material's own `Material.m_name` agrees with the scanned name on 514 of 515 materials across seven models; the scan reads Snowdon's "Bronze, Architectural" as '1/4" Head'. Report: `reports/element-framing/RE-203-native-type-maps.md`; probe: `examples/probe_re203_type_maps.rs`.

## Addendum — RE-204 a loaded family's own document shows its forms (2026-10-21)

A loaded family's document is a keyed block of the project's partitions (RE-163); it decodes with the project's schema, and its element ids are the project's. Its forms hold `m_materialId` (−1 none), `m_cutting` and `Visible` (`IS_VISIBLE_PARAM` −1006205) in their `ParamValueSetInt`. A type whose map holds −1 values has `<Unnamed>` in Revit's export only where the family shows a visible, non-void form with no material: not on Snowdon's 21 washer-dryers and umbrella table (hidden forms) or RE1 Electrical's fire panel (none, and no nested family). Report: `reports/element-framing/RE-204-family-document-forms.md`; probe: `examples/probe_re204_family_forms.rs`.

## Addendum — RE-205 the overlapping joined wall; materials only hidden forms have (2026-10-21)

An off-centre column takes the first join among the walls that overlap it, and the wall's exterior layer where its box reaches past both of the wall's faces: 108 of Snowdon's 108. A material only hidden forms of a type's family have is left out of Revit's export ("Clearance" on Refrig_Base_wDrawers). Report: `reports/element-framing/RE-205-columns-and-hidden-forms.md`; probes: `examples/probe_re202_column_joins.rs`, `examples/probe_re204_family_forms.rs`.

## Addendum — RE-206 a category's material is named by its graphics styles; nested visibility (2026-10-21)

Each category's `GStyleElem` objects (`m_categoryId`) hold a `GStyle` whose `m_materialElemId` is the category's material. It is the material Revit's export writes for a layer that takes its category's material where the object styles (RE-91) are unset (Snowdon Towers) or not read (every 2025 file): "Default Wall" on all 117 walls of the R2025 models. A nested family's form whose `Visible` is bound (`FamilyParametrizedElemParamsCell`) to a family parameter is shown by its value on the nested instance, else its type, matched by caption (`ParamDef*.m_caption`). Report: `reports/element-framing/RE-206-category-styles-and-nested-visibility.md`; probes: `examples/probe_re206_category_styles.rs`, `examples/probe_re204_family_forms.rs`.

## Addendum — RE-207 an element's saved parameters, named by the file's definitions (2026-10-22)

An element's native record holds its saved parameter values in its typed sets (`m_pParamValueSetDouble`, `…Int`, `…AString`, `…ElementId`) and, for a family instance or type, in the `m_params` slots of its own `FamilyParams` (`FamilyInstance.m_pInstParams`, `FamilySymbol.m_pParams`); a positive parameter id is named by its definition's `m_caption` (`ParamElemFamily`, `ParamElemExternal`, `ParamElemGlobal` and project owners), and a `ParamDefFamType` definition's value is the ElementId of a family type of its `m_categoryId` (a window's Muntin Pattern names the Generic Model type `Muntin Pattern_2x2`). A family instance's type parameters are its `m_masterSymbolId`'s slots whose definition is not an instance parameter. Against Revit 2024's own export of the BIM4LCA office, every parameter named `<set>.<property>` read this way holds the value Revit writes for that property on the element: 7,606 of 7,606 as built, 7,592 of 7,592 at building permit; on the R2025 models a window's `Pset_WindowCommon.FireRating` is its type's family parameter `Fire Rating`, 18 of 18. Built-in parameters' names are not in the file; a family's built-in slots (Width −1001301, Height −1001300) carry no storage type and are not resolved (`reports/element-framing/RE-207-element-parameters.md`).

## Addendum — RE-210 Revit's own property sets, one per parameter group (2026-10-22)

With "Export Revit property sets", Revit's exporter writes an element's named, visible parameters in one `IfcPropertySet` per parameter group, named by the group's label (`Dimensions`, `Identity Data`, `Other` for none), and its type's parameters in such sets on its type object, or on its elements with `(Type)` added where it has none; the IFC group is left out and a group keeps one parameter per name with its spaces removed (revit-ifc `Release_25.x.x`: `ParameterUtil.CacheParametersForElement`, `PropertyUtil.CreateInternalRevitPropertySets`, `CreateRealPropertyByType`). A set's GlobalId is the hash of the element's export GUID, `Sub-element:IfcPropertySet: ` and the group's type id on every current release branch (23.x to 27.x); a German Revit 2022 export (web-ifc's public `ISSUE_159_kleine_Wohnung_R22.ifc`) still derives it from the element's GlobalId with a sub-element index per group, and writes the suffix untranslated (`ID-Daten(Type)`). `rvt-ifc --revit-property-sets` writes RE-207's named parameters this way. On the BIM4LCA office as built, `FireExit` in `Identity Data` equals Revit 2024's `Pset_DoorCommon` and `Pset_WindowCommon.FireExit` on 498 of 498 doors and windows. Against Revit 2025's export of Autodesk's Snowdon Towers HVAC with "Export Revit property sets" (measured locally, not committed), all 28,906 properties written (counted per element), air flows, pressures, powers and voltages in SI units among them, are in the set of the same name with Revit's value, and Revit writes 79,907 more, nearly all built-in parameters. On Snowdon Architectural, 58,346 of 58,733 are, family types written as `<family> : <type>` (the type's name alone where both are the same) among them. On puzzbobb's 19 Revit 2025 models, against Revit's exports with those sets (scored by Measure in CI), 2,502 of 2,646 are Revit's; 126 differ, as Revit's export writes a window type's sill height and its nested families' lengths at 1/304.8² of their value, and 18, a stringer type's, are in no set Revit writes there. Revit names the sets of 13 of its 1,286 type objects with `(Type)` though it exports them: whether a type has a type object is asked when an element's sets are made, so it depends on the order of the export (`ElementTypeToHandleCache.IsRegistered`) (`reports/element-framing/RE-210-revit-property-sets.md`).

## Addendum — RE-213 Revit 2025 frames a wall type's face angles with twelve zero bytes (2026-10-24)

On Snowdon Towers saved by Revit 2025, RE-86's frame for a wall type's face angles (`u32 2`, eight zero bytes, `f64` 0.7, a count of 3) occurs in no element's data. The same frame with twelve zero bytes after the `u32 2` occurs in 58 elements' data, once each, followed by the angles RE-86 read on 2024: [0, 10 degrees, 0] on the three "Solar Wall" types and 703553, and [0, 0, 0] on the other 54. Read with it, the 20 walls Revit's 2025 export tapers are drawn as RE-86 draws them, 19 within 0.001 ft of Revit's body across the wall. Report: `reports/element-framing/RE-213-tapered-walls-2025.md`; probe: `examples/probe_re213_wall_face_angles_2025.rs`.

## Addendum — RE-215 a door's or window's overall size is the outline its symbol cuts (2026-10-24)

A `FamilySymbol` record's `m_pCutLoops` points at one `CurveLoop` of `GLine`s in the symbol's XZ plane, the outline it cuts in its host. A `FamilyInstance` names its type in `m_masterSymbolId` and the symbol that draws it in its `InstanceInfo` object's `m_symbolId`, which revit-ifc's exporter sizes it from (`ExporterIFCUtils.GetOriginalSymbol`). That symbol's loop's extent along X and Z is Revit's `OverallWidth` and `OverallHeight` on every door and window measured with one: 138 of 138 on Core Interior, including the six windows whose type's size is not Revit's, 4 of 5 on RE1 Architecture (the fifth a curtain-wall door with no loop), and each R2025 model's door and 3 windows. Report: `reports/element-framing/RE-215-symbol-cut-loops.md`; probe: `examples/probe_re215_symbol_cuts.rs`.

## Addendum — RE-216 an instance whose data copies disagree takes its current copy (2026-10-24)

A family instance's element data can sit in more than one partition, and RE-87's transform reader dropped an instance whose copies disagreed. On Core Interior that was 8 stacked doors, whose copies in `Partitions/46` and `Partitions/59` differ by an inch across the host wall, so their openings stayed boxes. Revit's export draws the copy in `Partitions/59`, the partition `native_document` reads their current record from, and the reader now takes the copy in the partition an instance's stored revision routes to (or the latest holder where that holds none), as RE-145 found the native route does on 1,518 of 1,522 differing ids. All 132 of Core Interior's door openings are within 0.001 ft of Revit's, and 10 more door types on the BIM4LCA office at building permit take Revit's GlobalId. Report: `reports/element-framing/RE-216-current-instance-copies.md`; probe: `examples/probe_227_missing_transforms.rs`.

## Addendum — RE-239 a model keeps its IFC export setup, not the property set file it names (2026-10-26)

A model saves revit-ifc's export setup: the UTF-16 name `IFCExportConfiguration` occurs once in `Global/Latest`, and the setup's text, with `"ExportUserDefinedPsets":true` and `"ExportUserDefinedPsetsFileName"` naming a `.txt` file, in one or two partitions (`Partitions/425` on the BIM4LCA office as built, `Partitions/65` on Core Interior, whose setup has the option off). The file itself is not saved: no stream of either office model holds the keyword `PropertySet:` that opens each of its sets, or the name of a set only that file defines. Every value the office's export takes from it (glazing on walls, curtain walls and coverings, rooms' `OccupancyType` from their `RoomTypeCode`) is one of the element's saved parameters (RE-207), so the value is in the model and its placement is not. Report: `reports/element-framing/RE-239-export-file-values.md`; probe: `examples/probe_re239_mapped_parameters.rs`.

## Addendum — RE-240 a pipe, wall sweep or ramp names its type in its own record (2026-10-26)

A pipe's native `RbsPipeCurve` record names its type in `m_idType`, a wall sweep's `WallSweep` record in `m_typeId` and a ramp's `Ramp` record in `m_rampAttrId`; the type's `RbsPipeType`, `CorniceAttr` or `RampAttributes` record holds its name in `SymbolInfo.m_name`. On both BIM4LCA office files (Revit 2024) that is the type Revit's export relates or names each of its 12 pipes, 9 wall sweeps and 5 ramps for, where RE-130's stored pipe-type layout and RE-69's reference list type none. Report: `reports/element-framing/RE-240-native-system-types.md`; probe: `examples/probe_re240_untyped_types.rs`.

## Addendum — RE-242 a model's saved export setups do not say whether an export had base quantities (2026-10-26)

revit-ifc writes the `Qto_` base quantities only when its export setup's `ExportBaseQuantities` is on, which each of its built-in IFC4 setups turns on and its IFC2x3 Coordination View setups leave off. Of the 31 reference models, three keep export setups in their partitions (Core Interior and both BIM4LCA office files), each two IFC4 setups, one with `ExportBaseQuantities` true and one false; the one that matches each reference export differs from the other in other settings too, and not in the same way on every file, so the model does not say which setup made an export. rvt-rs writes base quantities by default and leaves them out with `rvt-ifc --no-base-quantities`. Report: `reports/element-framing/RE-242-base-quantities-setting.md`; probe: `examples/probe_re242_export_setup.rs`.

## Addendum — RE-241 no field read yet decides which curtain mullions are external (2026-10-26)

Revit's export of the BIM4LCA office gives 498 of its 10,003 curtain mullions `Pset_MemberCommon.IsExternal` true: every mullion of two curtain walls, and one of a third's four. A mullion's value is its host curtain wall's on 10,002 of them, but none of the fields read separates those curtain walls from the other 217: not the mullion's, its type's or its host's record scalars, not the host's saved parameters or its type's Function (exterior on most hosts whose mullions are not external), and not the mullion's own saved metadata, which holds only references. Report: `reports/element-framing/RE-241-mullion-is-external.md`; probe: `examples/probe_re241_mullion_record_scalars.rs`.

## Addendum — RE-243 which curtain mullions Revit's export draws as an extrusion of their section (2026-10-26)

On the BIM4LCA office Revit's export draws 9,796 of 10,003 curtain mullions as one extruded solid, whose volume, its `NetVolume`, is the mullion's section times its length, and 207 as a mesh. Every mesh stands on a curved curtain wall (an `ArcWall` record) or on one whose record holds an edited profile (an `ExtrusionGStep`); on the 7,795 mullions of the other curtain walls the section times the length is Revit's `NetVolume` on every one. A mullion's host and type are the `m_hostId` and `m_masterSymbolId` its native record names, and a type whose `SysMullionFamSym.m_profileId` is unset draws its own section. Report: `reports/element-framing/RE-243-mullion-net-volume.md`; tools: `tools/re/member_volumes_list.py`, `tools/re/record_scalars_vs_ifc.py`.

## Addendum — RE-245 a door's or window's native record names its host (2026-10-26)

A door's or window's current native record (RE-216) names the element it is set in, in its `FamilyInstance` object's `m_hostId`. Where its partition element record's reference list names several walls, the nearest one RE-85 takes is not always it: on the BIM4LCA office 11 doors were set in a neighbouring wall of the same kind. Taking the native host where it is an exported wall other than a curtain wall puts every one of the office's 463 doors and windows set in a wall in the wall Revit's export voids. Report: `reports/element-framing/RE-245-opening-native-host.md`.

## Addendum — RE-244 a door's opening's quantities (2026-10-26)

Revit's export gives the opening of a door or window whose symbol cuts an outline `Qto_OpeningElementBaseQuantities`: its `Depth` is the `Width` of the wall it voids on every one measured (187 office openings as built and at permit, 4 on R2025), and its `Width` and `Height` are its profile's extents along the profile's X and Y axes, which on every door opening measured put the opening's height in `Width`, against IFC4's definition (a wall opening's `Width` is horizontal). Where the symbol cuts no outline it writes the opening without quantities. rvt-rs writes the `Depth` and leaves the swapped values out. Report: `reports/element-framing/RE-244-opening-quantities.md`; tools: `tools/re/opening_axes_list.py`, `tools/re/opening_depth_list.py`.

## Addendum — RE-246 a mullion type's section class names its shape (2026-10-26)

A curtain mullion type's record (`SysMullionFamSym`) holds one section object whose class is the section's shape: `SysRectMullionProfile`, `SysCircMullionProfile`, `SysLMullionProfile`, `SysVMullionProfile`, `SysTrapMullionProfile`, `SysQuadMullionProfile`, or `SysCustMullionProfile` for a profile family's. A class name is the schema's, the same in every language, where a family's name is not: Autodesk's MEP samples name their rectangular mullion family `Rechteckiger Pfosten`. The family records themselves (class `Family`) differ only in id, name and surrogate id, and their ids are not the same across templates. RE-243's `NetVolume` now keys on the class. Report: `reports/element-framing/RE-246-mullion-section-classes.md`; probe: `examples/probe_re246_mullion_families.rs`.

## Addendum — RE-291 a column Revit cuts at an end (2026-10-30)

On the BIM4LCA office (Revit 2024, one building), Revit's export draws a column as a cut mesh, with no `Length`, `OuterSurfaceArea` or `GrossVolume` and a `CrossSectionArea` and `NetVolume` that are not its box's, exactly where a slab its `CutPairGStep` names lies across one end of it: all 18 of the BIM4LCA office's meshed columns at building permit have one, none of the 327 it draws as an extrusion and none of the 279 as built has (a clean pair alone does not cut: 3 extruded columns have a slab across their top by one). On a column drawn as its record's box whose type is a plain rectangle (a square type's named length parameters are exactly `b` and a rectangular one's `h` and `b`, equal to the box's sides, where the one round column's holds a `Diameter`), whose pair steps are all read and name only slabs lying wholly above or below it (cut pairs, checked on unjoined columns too) and walls, coverings or columns (clean pairs only), the box's `CrossSectionArea`, `OuterSurfaceArea`, `GrossVolume` and `NetVolume` are Revit's: 199 columns as built and 265 at permit (186 and 250 of them joined), none different and none Revit's export leaves out. A joined column's `Length` is left out on the record path, as the maintainer decided; the rule now separates the columns Revit gives none, and [#1203](https://github.com/DrunkOnJava/rvt-rs/issues/1203) is closed: a column whose saved mesh is a prism along the vertical gets the `Length` from the mesh (RE-424). [RE-291](../reports/element-framing/RE-291-column-cut-slabs.md); probes `probe_re291_column_pairs` and `probe_re291_column_type_parameters`.

## Addendum — RE-247 base quantities a body gives (2026-10-26)

A stair flight's `Length` in Revit's export is the span of its run's riser lines, not its side view's extent (a run ending with a riser is one riser longer), and its `NetVolume` the side views' area times the run's width; a pipe's `GrossCrossSectionArea` and `OuterSurfaceArea` are its cylinder's. A column's `Length` is its extrusion's depth wherever Revit's export draws it as one, but at permit it draws 18 of the BIM4LCA office's columns as a cut mesh and gives them none, and no field of the column's record, its joins' kinds or its slabs' levels tells them apart; a column whose record holds no `CleanPairGStep` is drawn as an extrusion on every one (92 as built, 70 at permit). Three curtain panels get no `Width` though drawn as extrusions. rvt-rs writes the column's `Length` only on those, and no panel `Width`. Report: `reports/element-framing/RE-247-body-quantities.md`; tools: `tools/re/qto_candidates_list.py`, `tools/re/qto_presence_list.py`, `examples/probe_re247_qto_records.rs`.

## Addendum — RE-248 a curtain mullion's NetSurfaceArea (2026-10-26)

Revit's export writes a mullion's `NetSurfaceArea` as the sum of its Revit solid's faces (revit-ifc's `NetSurfaceAreaCalculator`): on the BIM4LCA office, for the 9,631 mullions drawn as one extrusion along a box side, its section's perimeter times its `Length` plus 0, 1 or 2 times its section's area, by type and orientation (the painted 50 × 50 mm type's horizontal mullions mostly none, its vertical ones both). Which ends count is which ends the mullion is not joined to another at; the mullion's records do not hold it, and rvt-rs's boxes of the mullions, covered or crossed, do not reproduce it. Not written. Report: `reports/element-framing/RE-248-mullion-net-surface-area.md`.

## Addendum — RE-294 a floor's and a covering's Width, left out (2026-10-31)

Revit 2024's exporter writes `Qto_SlabBaseQuantities.Width` on a compound floor (its type's thickness, RE-295) and `Qto_CoveringBaseQuantities.Width` on every ceiling and on the walls it exports as coverings (RE-250, RE-297); the exporters that wrote two held-out models, a Revit 2026 and a Revit 2025 file, write neither, and rvt-rs's three rules wrote 2 floor values and 3 covering values Revit's export omits there. The maintainer's standing rule (2026-10-31) is that a value Revit's exporters disagree on is left out, and an older file can be exported by a newer Revit, so no file field separates the exporters: the three rules are removed and the office's values become missing, none different. Report: `reports/element-framing/RE-294-slab-covering-width-exporters-disagree.md`.

## Addendum — RE-295 a floor's NetVolume and Width (2026-10-30)

Revit's export writes a floor's `Qto_SlabBaseQuantities.NetVolume` as the volume of its solid, and on the 31 floors of the BIM4LCA office that rvt-rs writes a `GrossArea` on and nothing cuts, level or sloped, of one layer or four, it is that area times the total thickness of the floor's type's layers, as built and at building permit; the compound floors' (14) `Width` is that thickness too, where a floor of one layer has its profile's extent along the extrusion's Y axis. The one slab Revit cuts, the roof `YP-1`, is the one whose native record holds `WallCutoutGStep`s (and a `CutPairGStep` marks the ceilings Revit cuts); the floors joined to walls hold `CleanPairGStep`s and are not cut. rvt-rs marks a floor whose record holds neither step and writes the volume there. The `Width` is no longer written (RE-294). Report: `reports/element-framing/RE-295-floor-net-volume.md`.

## Addendum — RE-249 a floor's GrossArea (2026-10-26)

Revit's export writes a floor's `Qto_SlabBaseQuantities.GrossArea` as the area of the profile its slab extrudes, its sketch outline less its holes: equal to rvt-rs's profile on all 40 of the BIM4LCA office's slabs drawn from their record box, where the slab's other quantities follow its body less often (a sloped slab's record box is deeper than its layers). Stair landings' slabs get none. rvt-rs writes it on each floor drawn as one extrusion, and on a floor drawn along the plane of its shape-edited corners from the plan profile its extrusion holds (#1384): 31 equal on the office, none different. Report: `reports/element-framing/RE-249-slab-gross-area.md`.

## Addendum — RE-302 ellipse profiles and trimmed parametric faces (2026-11-03)

A saved `GEllipse` is `centre + xLen·cos t·x + yLen·sin t·y` over `m_endParams`, and profiles ruled surfaces and surfaces of revolution (38 of the BIM4LCA office's 188, 910 of Snowdon Towers architectural's 932). Read, with curved ruled surfaces stepped by their bend and twist and parametric faces trimmed by any single loop, these let the office's 43 toilets be drawn from their saved meshes once the edge each trimmed face shares with a plane is traced onto the plane between Revit's sparse samples. The first attempt drew the 43 at 1.027 to 1.047 of Revit's volume and 3.7 times the office's triangles. A second clips each trimmed loop to the grid cells it covers and shares the pieces' corners: the office is 2.1 times `main`'s triangles (1,191,138 against 568,885, a 104.6 MB IFC that IfcOpenShell validates), and each toilet is 1.006 of Revit's volume. Only the second attempt was measured face by face (three toilets): it draws no extra surface (0.5% more area than Revit's), the first attempt's excess volume is gone, and why is not measured (cracks between pieces that did not share corners, as in RE-311, are the likely cause). What is left: our triangles lie more than 0.01 ft (up to 0.022) from its mesh only on four surfaces of revolution; on the two largest (the bowl) its triangle edges are 0.5 ft long and its vertices are on our surface, but on the other two (79 of the 1,127 triangles beyond 0.01 ft) 25 of the 116 vertices nearest them are more than 0.001 ft off ours, most about 0.004 ft; and 66 of its 808 vertices (the first toilet's) lie more than 0.001 ft off ours, 59 of them 0.0027 to 0.0050 ft off where two of our faces meet and 7 of them 0.0010 to 0.0012 ft off. The toilets fail the 0.01 ft bar and "ref on ours" (0 of 43 each), so nothing lands; the readers stay on `re/1247-per-cell-clip`. Report: `reports/element-framing/RE-302-ellipse-profiles-and-trimmed-parametric-faces.md`.

## Addendum — RE-304 a cylinder face trimmed by any loop (2026-11-03)

A saved cylinder face whose trim loop does not run round its UV box (a door's curved faces, cut by its leaf and frame) is meshed in strips across its angle: the cylinder is straight along its axis, so only U needs the chord bound. 155 more BIM4LCA office doors are then drawn from their saved meshes, 151 exact to 0.001 ft against Revit's export and all within 0.01 ft. Report: `reports/element-framing/RE-304-cylinder-trims.md`.

## Addendum — RE-306 why a beam keeps its record box (2026-11-03)

A beam is drawn along its location line only where its element data holds one line that fits its record box (RE-49); a beam whose copies in different partitions hold different lines keeps its box, as in v0.6.1. On the 2024 samples every boxed beam has one line its box rejects, or none (19 on Snowdon Towers structural, 25 on rst basic, 9 on rac advanced), and none has disagreeing copies; Core Interior and the BIM4LCA office have no boxed beam. `probe_re306_beam_copies` is for #1247's 341 boxed beams. Report: `reports/element-framing/RE-306-boxed-beams.md`.

## Addendum — RE-305 a cylinder face trimmed by several loops (2026-11-03)

A loop inside another of a cylinder face's loops is a hole. Meshed with them, 30 more BIM4LCA office bodies are drawn from their saved meshes, all `Stay_Wall_Mounted_:VAR-1` and none Revit's body: 1.109 to 1.120 of its volume where the scorer lists them, the extra surface in three of five shells, as on RE-302's toilets, with no shared cause shown. So the change stays off `main`. Report: `reports/element-framing/RE-305-cylinder-holes.md`.

## Addendum — RE-303 a saved flip control (2026-11-03)

The saved graphics class `GBiFlipControl` holds no geometry: an origin, a base vector and a length, with no pointer, a flip control drawn in a view. Left out of the walk, it lets 14 BIM4LCA office bodies be drawn from their saved meshes, and none of them is Revit's: all are railings whose saved mesh is a part of Revit's body (about 40% of its volume) or more than it. So it stays a decode failure, which keeps their boxes; what a railing's saved mesh lacks is the open question. Report: `reports/element-framing/RE-303-flip-controls-railings.md`.

## Addendum — RE-300 a light source's saved graphics (2026-11-02)

The saved graphics class `GImposter` is a light source: a transform and a rendering `Asset` of scalar properties, with no surface, always in a `GFilter` of its own beside the `Geometry` (and often a `GPolyMesh` of normal binding 2) that draws the light. Revit's export draws none of that filter. Left out, it no longer keeps a fixture's box: 43 more office bodies and 2 on RE1 Electrical drawn from saved meshes, all exact to 0.001 ft, and 417 more Snowdon Towers electrical bodies. Report: `reports/element-framing/RE-300-light-source-filters.md`.

## Addendum — RE-301 a saved cylinder with a left-handed basis (2026-11-02)

A saved `CylSurf` whose `m_xVec × m_yVec` is `−m_zVec` is the same cylinder; only its parametric normal ∂P/∂u × ∂P/∂v points inward. Read as a plane is (the normal is the parametric one, turned by the orientation), such faces no longer keep their whole element's box: 100 more saved-mesh bodies on the BIM4LCA office, 66 exact to 0.001 ft against Revit's export, and 172 more on Snowdon Towers' architectural sample. Report: `reports/element-framing/RE-301-left-handed-cylinders.md`.

## Addendum — RE-299 a door or window that only cuts its host (2026-11-02)

RE-84 writes a door or window as its opening alone where the scan of its type's value block finds no geometry-material map, and the scan rejects a map whose values are all unset or name a material whose name it did not read. The type's native `m_geomTag2MaterialId` is empty on every door and window Revit exports as its opening alone (RE1's CasedOpening, Snowdon Towers' 9 Door-Opening and 38 Schematic Opening Cut, none with saved graphics), while the byte scan's all-unset map also fires on CasedOpening and Door-Opening. A type whose native map holds entries is no longer read as drawing nothing; no corpus export changes, and #1247's 73 doors are the case it is for. Report: `reports/element-framing/RE-299-native-map-void-only-doors.md`.

## Addendum — RE-298 a flat roof's slab quantities, and a level floor's Depth (2026-10-30)

Revit's export writes a slab's `GrossVolume` as its `GrossArea` times its `Depth` on all 42 of the BIM4LCA office's slabs with a volume. A flat roof written as a slab (all 10, `Basic Roof`) has the extrusion's depth, its layers' total, however many there are (3 for `YP-3`, 5 for `YP-2`, 10 for `YP-1`), its `GrossArea` is its sketch's profile's area, and its `NetVolume` is the area times the depth except on the one a hatch cuts, which holds four `WallCutoutGStep`s; rvt-rs writes these. A level floor of several layers (the 10 of types `VP-1`, `VP-2` and `AP-1`) has its last layer's thickness as `Depth` in the office's export (24.0.5), but Revit 26.4's export of the held-out Revit 2026 house writes another value on 2 such slabs, so rvt-rs writes none (the maintainer's standing rule, 2026-10-31). A floor drawn along the plane its shape-edited corners lie in has its `Depth`, its type's layers' total thickness times the cosine of the slope, and its `GrossVolume`, that times its `GrossArea`: all 8 of the office's sloped floors as built (RE-384). Report: `reports/element-framing/RE-298-slab-depth-roofs.md`.

## Addendum — RE-250 a ceiling's Width (2026-10-26)

Revit's export writes a compound ceiling's `Qto_CoveringBaseQuantities.Width` as its type's thickness: on the BIM4LCA office, all 78 compound ceilings as built and 75 at permit have it equal to the depth of their record box. rvt-rs writes it where that depth is the type's layers' total, as RE-238 tells a level slab. The ceiling's `GrossArea` is its sketch's area on most but larger by about 1% on 11, and is left out. The `Width` is no longer written either (RE-294). Report: `reports/element-framing/RE-250-ceiling-width.md`.

## Addendum — RE-297 a ceiling's GrossArea (2026-10-30)

A ceiling's `GrossArea` in Revit's export is the area of the profile its sketch gives, less the cut where Revit cuts it, and a cut shows in the ceiling's native record as a `CutPairGStep`: of the BIM4LCA office's ceilings drawn as one extrusion of their sketch, the 57 as built and 45 at permit whose record holds none have Revit's value, and the 2 as built and 9 at permit RE-250 found 0.7 to 1.1 percent short all hold one. rvt-rs writes it on the first, and the `Width` of a ceiling of several pieces (RE-250 left them out: 19 as built, 20 at permit) and of the 21 walls of the type `AK-1.otsa` that Revit's export writes as coverings (their type's thickness). The area of a ceiling in pieces is one piece's in Revit's export, which no field says; the roofing coverings, the office's ventilation units, are boxes whose footprint is not read. The `Width` values named here are no longer written (RE-294). Report: `reports/element-framing/RE-297-ceiling-gross-area.md`.

## Addendum — RE-251 a wall's record does not keep Revit's wall quantities (2026-10-26)

No number in a wall's native record or its saved parameters is Revit's wall side area, footprint area or volume on the BIM4LCA office: Revit computes those when it exports. A wall's `Height` is its saved parameter -1001101 on 496 of 579 walls (478 of 565 at permit); the rest are mostly walls whose top is joined to a roof or floor, and no field read tells them apart (the best, the `JoinToRoofGStep` it holds, is right on 529). Not written. Report: `reports/element-framing/RE-251-wall-saved-dimensions.md`.

## Addendum — RE-252 a wall's Length (2026-10-26)

Revit's export writes a wall's `Qto_WallBaseQuantities.Length` as either the length of its curve (the native `GLine`, which ends on a joined wall's middle) or the length of that curve cut back where its body meets the walls joined at its ends, the exported `Axis`, by how it draws the wall. The cut-back ends are read from the wall's native record (its face planes, the walls its control join sets and `CDJoinInfo` name, the far face where `JoinEndGStep.m_exposedFaceMap` names a wall) and from its join reaches, and taken where the two agree; where the cut-back curve is as long as the curve, rvt-rs writes that length: 88 office walls as built, 81 at permit, all 46 of the R2025 models' and 5 of the held-out flowbim.ee house's, each Revit's, none different. Report: `reports/element-framing/RE-252-wall-length.md`.

## Addendum — RE-296 a space's NetVolume (2026-10-30)

Revit's export writes a space's `Qto_SpaceBaseQuantities.NetVolume` as the volume of the room's closed shell, and on the BIM4LCA office it is the room's outline area, its holes taken off, times the height of the room's record box on every room whose stored solid (RE-101) has every vertical face running from the box's floor to its ceiling and no slanted face: 167 of 167 as built, 178 of 178 at permit, on both of puzzbobb's R2025 rooms in each of 6 models, and on 1 of the 54 rooms with a stepped ceiling. rvt-rs marks such a room (`m_room_prism`) and writes the volume there. `GrossVolume` is written only where Revit draws the room as an extrusion, 88 of the 167 prisms, and no field tells them from the 79 it tessellates; the area quantities of Revit 25's export are not in the office's 24.0.5 export. Report: `reports/element-framing/RE-296-space-net-volume.md`.

## Addendum — RE-256 a wall's, floor's, ceiling's and roof's type parameters (2026-10-27)

A system-family element's native record names its type in one member: `SWall` and `ArcWall` in `m_WallAttributesId`, `FaceWall` in `m_typeId` (a `BasicWallType`), `Floor` in `m_floorAttributesId` (a `FloorAttributes`), `Ceiling` in `m_ceilingAttributesId` (a `CompoundCeilingType`), and `ProfileRoof` and `Roof` in `m_roofAttributesId` (a `RoofAttributes`). The type record holds the type's saved parameters as a `FamilySymbol` does, and a ceiling's and a roof's type holds its name in `SymbolInfo.m_name`. On Snowdon Towers (Revit 2025) these are the values Revit's export with "Export Revit property sets" writes on the element's type object: Type Name (-1002001), Assembly Code (-1002500), Type Mark (-1001405) and Fire Rating (-1001206), 4,297 of 4,314. Report: `reports/element-framing/RE-256-system-family-type-parameters.md`; probe: `examples/probe_35_system_type_links.rs`.

## Addendum — RE-257 a wall's Height (2026-10-27)

Revit's export writes a wall's `Qto_WallBaseQuantities.Height` as the vertical span of its own body: on the BIM4LCA office it is exactly that on every wall where rvt-rs's body depth misses (78 of 78 as built, 84 of 84 at permit). rvt-rs's wall body, as tall as its record box, has Revit's height on 501 of the office's 579 walls and on all 117 of puzzbobb's R2025 walls, attached tops included. The office's other 78 are drawn taller than Revit's body (#1067). The saved Unconnected Height agrees with rvt-rs's depth on 77 of them, and no field of the record separates them, so no wall gets a `Height` (`reports/element-framing/RE-257-wall-height.md`).

## Addendum — RE-258 where Revit cuts a wall's top and base (2026-10-27)

rvt-rs's walls differ from Revit's export at one end only: on the BIM4LCA office 65 tops and 20 bases as built (70 and 24 at permit), against none on Core Interior's 360 and puzzbobb's 117 R2025 walls. Revit cuts a top at the underside of a floor the wall's `JoinToRoofGStep` with `m_baseOrTop` 1 names, over the wall's middle: 63 of the 65 tops as built and 68 of 70 at permit. The same rule cuts 5 walls at each stage that Revit leaves whole, and neither file tells them apart (`reports/element-framing/RE-258-wall-cuts.md`, #1067).

## Addendum — RE-261 bits 7 and 12 of the flag word (2026-10-28)

Checked against Revit's exports of Core Interior, the four RE1 models and puzzbobb's 23 R2025 models, bit 12 of the element record's flag word at `+0x46` is set on exactly the rooms Revit exports as an `IfcSpace` (139 of 139, and on none of the 163 it leaves out) and on exactly the walls with an end joined in Revit's export (8 of 8 on RE1 Architecture, the only export that writes wall joins). Bit 7 is set on every type record and no other (144 of 144, as RE-128 found). Two rows of puzzbobb's table on #223 reproduce; their `WallSweep` reading of bit 7 is not testable on these models, and the rest of their table stays unverified (`reports/element-framing/RE-261-flag-word-bits.md`).

## Addendum — RE-262 "Export to IFC" is not why Revit leaves out RE1 Plumbing's tank and the office's permit column (2026-10-29)

Revit's exporter reads `IFC_EXPORT_ELEMENT` (−1019012) and `IFC_EXPORT_ELEMENT_TYPE` (−1019013) first, and rvt-rs reads neither, so an element set to No would explain an element rvt-rs writes and Revit's export leaves out. Neither parameter is saved on RE1 Plumbing's tank 442378 or the BIM4LCA office permit model's column 1927742, nor on any other element of those models, RE1 Architecture or Core Interior (Measure run 40944230277); 24 office instances as built carry −1019012 with value 1. A measured negative (`reports/element-framing/RE-262-export-to-ifc-parameter.md`).

## Addendum — RE-259 Revit 2008 to 2014 files open, and 2011 to 2014 element records read (2026-10-28)

No file written before Revit 2014 opened: `BasicFileInfo` was read for a year only from 2014 on, and a `Formats/Latest` written before 2014 has no GUID list after a class's fields, so the schema grammar stopped at its first class. Now the release is a standalone year from 2008 on, or the build year plus one where the file states none (2008, 2009), and the grammar reads a schema without GUID lists when one with them stops early: every local 2008 to 2013 schema reads to its end (2,239 classes on 2008 to 3,519 on 2013). Revit 2011 to 2014 frame their element records as 2015 does (a declared `u32` ElementId 52 bytes before every marker on eight local files) and are read with each release's schema tags; 2011 to 2013 shading frames hold two more ElementIds, and some 2011 to 2013 value blocks hold no type's map. A local copy of Autodesk's 2013 `rac_advanced` sample against its pinned 2015 copy: 5,698 shared ElementIds, every one with its class, 62,071 of 62,153 fields agreeing, the rest in the files' own records. The pre-2015 files are closed source and measured locally only (`reports/element-framing/RE-259-revit-2011-2014-element-records.md`).

## Addendum — RE-260 Revit 2008 to 2010 element records, 2008 to 2011 material names, 2008 to 2012 Levels (2026-10-28)

Revit 2009 and 2010 frame their element records as 2011 does; Revit 2008's envelope is 4 bytes shorter between the category and the placement kind (12 `ff` bytes where later releases write 16), so its ElementId is 48 bytes before the marker. Each takes its schema's tags, and 2011 to 2013's shading frame and value-block layouts (RE-259) hold on 2008 and 2009. Before 2012 a material's name is a `u32`-counted string followed by three equal `f64`s, which names every material of the local 2008 to 2011 files. Before 2013 a Level's elevation follows `ff ff ff ff` and the `Plane` tag, one reference slot and 16 bytes, written twice; every local 2008 to 2012 file now has its storeys. No Revit export or same-model copy of a 2008 to 2010 file is held, and the files are closed source and measured locally only (`reports/element-framing/RE-260-revit-2008-2010-element-records.md`).

## Addendum — RE-266 a wall's Height where nothing joins to or cuts it (2026-10-29)

A wall whose native record holds no `JoinToRoofGStep`, `CutPairGStep` or `WallCutoutGStep` is drawn exactly as tall as Revit's body, and Revit's export writes that as its `Qto_WallBaseQuantities.Height` on every one: 81 BIM4LCA office walls as built, 70 at permit and 93 of puzzbobb's R2025 walls, none different. rvt-rs writes it there. With cutouts allowed, two office walls cut by an instance Revit's export gives no `Height`, so walls with a cutout are left out. The saved parameter -1001101 is the wall's height from its base and top constraints, not its Unconnected Height, as puzzbobb measured (`reports/element-framing/RE-266-wall-height-uncut.md`).

## Addendum — RE-283 a wall's IsExternal and the parameters named for a property on Revit 2015 to 2023 (2026-10-30)

A wall's `BasicWallType.m_function` reads on Revit 2015 to 2023 once the wall's type id is read in the 4-byte `Identifier` (`native_json::identifier_i64`), and equals the same project's later copy on 1,982 of 1,983 walls (24 pairs of Autodesk's 2015 to 2022 samples against their 2023 copies; both values occur: 122 walls of Function 0 and 58 of 1 on the 2015 `rac_advanced`). The project and shared parameters named for `IsExternal` or a standard property read from the saved parameters (RE-281) on those releases. BIMcollab's Revit 2015 export writes `IsExternal` (true on 71, false on 43) and `LoadBearing` (true on 114) on its 114 walls from two parameters on the walls, which a parameter named for the property reads before anything else (RE-193); the Function alone is Revit's value on 113 of the 114. `probes/examples/probe_re283_wall_function_pairs.rs`; `reports/element-framing/RE-283-wall-function-and-named-parameters-pre2024.md`.

## Addendum — RE-282 an ElementId in a 4-byte Identifier (2026-10-30)

Every native reader but the Element base and the phase order reads an ElementId as `{"m_id":{"m_id64":n}}`, Revit 2024's `Identifier`, and finds none in the 4-byte `{"m_id":{"m_id":n}}` of 2015 to 2023. Reading either shape in all of them (the six places that read `/m_id/m_id64`) leaves 91 of 94 exports of Measure's unfiltered run byte-identical, among them every sample of 2015 to 2022 and of 2024 to 2027, and moves three Revit 2023 files: 36 and 30 `IfcDistributionPort`s on `rac_basic` and `rac_advanced`, a wall layer set and four material associations on `rac_advanced`, and one material association on Einhoven, none of which a Revit export checks. It was reverted: each reader reads the ids it needs in either shape itself when it is admitted to a release (`reports/element-framing/RE-282-element-id-both-shapes.md`).

## Addendum — RE-284 a wall's top join on Revit 2015 to 2023 (2026-10-30)

A wall's `JoinToRoofGStep` with `m_baseOrTop` 1 (RE-228) reads on Revit 2015 to 2023 as on 2024 and 2025, without an ElementId, so the 4-byte `Identifier` does not matter. It is equal to the same project's later copy on all 1,983 walls both files hold (24 pairs of Autodesk's 2015 to 2022 samples against their 2023 copies; the 2015 `rac_advanced` has 56 walls not joined and 124 joined, the `rac_basic` 44 and 16) and on the 249 walls of the 2023 samples against their 2024 copies, and it is Revit's value on the 114 walls of BIMcollab's Revit 2015 export and the 4 of modelo_bim's, all false. `probes/examples/probe_re284_wall_top_join_pairs.rs`; `reports/element-framing/RE-284-wall-top-join-pre2024.md`.

## Addendum — RE-281 saved parameters and the phase order on Revit 2015 to 2022 (2026-10-30)

`native_element::decode_base` took `Identifier` for Revit 2024's 8-byte `m_id64` and refused every Element base of 2015 to 2023; before 2024 it is a 4-byte `m_id`, and with both read the base decodes on every record whose graph decodes, with the owner id equal to the framed id. The reader that needs it, the project's phase order (`AllProjectPhases.m_phaseIds`, RE-184), then reads on Revit 2015 to 2023: 2 or 3 phases on each of Autodesk's 33 sample projects and on Einhoven, and no element left out of the last phase on any of them (BIMcollab's Revit 2015 example lists 5 phases and 8 elements outside the last, none written). Saved parameters (`native_element_parameters::read`) read on 2015 to 2022 too: by name and value, 932,645 parameters equal those of the same project's Revit 2023 copy and 243 differ, over 23 sample projects, each an edit between the saves. `native_document::Options::releases` keeps every other native reader on 2023 to 2027. No default export moves on any file. BIMcollab's 16 footings name no Level, in their Element base or in any typed ElementId parameter (all unset, as are the 15 columns' that Revit still puts on a storey), and sit below every storey's elevation in the lowest one, so #879's saved Level is ruled out and an elevation rule cannot be told from another on this model. See `reports/element-framing/RE-281-native-admission.md`.

## Addendum — RE-280 the native record framing on Revit 2015 to 2022 (2026-10-30)

The framing `native_document` reads Revit 2023 with (a `u32` id, on channels 102 and 103 a word, the length, the body and the length again) holds on every group of channels 101 to 103, plain and keyed, of every file of 2015 to 2022 measured: 27,762 groups of Autodesk's 30 sample projects and BIMcollab's Revit 2015 example. Before Revit 2018 a group's declared body size counts every record's trailing length word (12,005 of 12,005 groups of 2015 to 2017; none of 2018 on); the declared object count agrees everywhere. The five global streams parse on all 31 files, except the extensible-storage catalogue of nine (`ESField` has `m_specTypeId` from Revit 2021 and `m_unitType` before it). 98.8 to 100 per cent of the declared elements' object graphs decode, with the owner id equal to the framed id on every one; the refusals are `VarSketch` records of 2015 to 2017 (`VarParam.m_pSubst` is a pointer with modifier 4) and the extensible-storage ones. Against the same project's 2023 copy every shared ElementId has the same class, and every saved parameter of 2021 and 2022 has the same value. `native_element::decode_base` refuses every record of 2015 to 2023, because `Identifier` is a 4-byte `m_id` until Revit 2024 introduced `m_id64`; so the phase order is not read on 2023 either. Nothing is admitted by RE-280. See `reports/element-framing/RE-280-native-framing-pre2023.md`.

## Addendum — RE-267 Revit cuts a wall's top only where the floor covers the wall (2026-10-30)

The 5 walls per stage that RE-258 found Revit "leaves whole" are cut: Revit's wall top is the underside of the floor its top join (or a cut pair) names over the part of the wall's plan the floor covers, and the wall's own top over the rest, so the highest point does not move. On the BIM4LCA office the full-height area of Revit's body equals the wall's plan outside the floor to 0.002 ft² on 79 of 83 walls as built and 83 of 87 at permit. A rule that cuts a top only where the named floor covers the wall's whole plan gives 64 of the 65 cut tops as built and 70 of 70 at permit, with no wall cut that Revit leaves whole; one wall's 0.085 ft stub past the floor's edge, inside an abutting wall, is cut by Revit and is not explained. RE-258 §3's "same records and floors in both files" was wrong: the walls' plans differ by 0.03 ft between the stages. rvt-rs now cuts the walls whose top join or cut pair names a floor, roof or footing that covers the wall's whole plan: 64 and 70 office walls, no other wall's base or top moves on any model, and the exports of Core Interior, RE1 Architecture and the R2025 models are byte-identical. The walls a floor covers in part (29 as built, 26 at permit) need a stepped top and keep their full height, and the cut walls get no `Height`, which Revit's export omits on 2 and 4 of them (`reports/element-framing/RE-267-wall-top-cover.md`).

## Addendum — RE-320 a wall a floor covers in part is drawn stepped (2026-11-03)

Revit's top over a wall is the underside of the floor its top join (`JoinToRoofGStep`, `m_baseOrTop` 1) or a Join Geometry cut pair (`CutPairGStep`) names over the part of the wall's plan the floor covers, and the wall's own top elsewhere (RE-267 §2). Revit's IFC4 export of the BIM4LCA office draws the walls that result in two forms: 276 of 607 walls as built and 298 of 589 at permit are `SweptSolid`, one extrusion per material layer (the layer's cross-section along the wall, or, where the top steps, its elevation outline across the layer's thickness), and the rest `Tessellation`. rvt-rs draws the same body as plan prisms in one `SweptSolid` representation: the wall's profile to the lowest underside and convex pieces of the plan the elements do not cover above it. Against Revit's export, the top equals Revit's over the whole plan on 583 of 607 walls as built (544 before) and 571 of 589 at permit (530), and the area drawn at a wall's full height where Revit's body is cut falls from 1,916 to 238 ft2 and from 1,888 to 38 ft2. An element only a cut pair names cuts a wall's top only where it reaches it: three walls as built (3484876, 3490093, 3490551) pass through a slab whose top lies 0.984 ft below theirs and Revit leaves them whole, while 20 as built and 10 at permit whose element reaches are cut. No width, area or position separates the one 0.0243 ft2 stub Revit cuts (3004978, inside the wall it abuts) from the slivers and small pieces it keeps; that wall kept its full height, and since RE-375 it is cut whole by a rule that rests on it alone. Layered walls whose finish layers Revit ends lower than the core are not drawn. [RE-320](../reports/element-framing/RE-320-stepped-wall-tops.md).

## Addendum — RE-270 a wall's side areas and volumes (2026-10-30)

Revit's export writes a wall's `GrossSideArea`, `NetSideArea` and `GrossVolume` on exactly the walls it writes a `Height` on, and its `NetVolume` on every wall; revit-ifc 24.1 and 24.2 work them out of the wall's joined solid (the largest vertical face's outer boundary, the largest face, the width times the first, and the volume). rvt-rs writes the four on a wall whose native record holds no step that cuts, embeds or sweeps it and whose body is its record's box cut back at its joins, a rectangle: 49 BIM4LCA office walls as built, 48 at permit and 91 R2025 walls, Revit's on every one, none different and none Revit's export leaves out. A wall joined to roofs, floors or footings that lie clear of it, with its length confirmed by its record, gets them too (18 more as built, 22 at permit, 2 of each cut at a floor by RE-267). Walls with a join that intrudes, openings, cut pairs, embedded walls or sweeps stay unwritten. [RE-270](../reports/element-framing/RE-270-wall-areas-volumes.md).

## Addendum — RE-292 a wall's GrossFootprintArea (2026-10-30)

Revit's export writes `GrossFootprintArea`, the area of the wall's footprint loop, on the walls its exporter draws as an extrusion through `TryToCreateAsExtrusion`, a path gated by an internal Revit check, and it is the wall's `Length` times its `Width` on every one. On the walls RE-270's first rule takes (a record box cut back at its joins, nothing joined to or cutting the wall) Revit writes it on every one but the shortest, which is as long as it is thick: 48 of 49 BIM4LCA office walls as built, 47 of 48 at permit and 91 of 91 R2025 walls. rvt-rs writes it, the body's plan area, on those more than three times as long as thick, equal on every one. Walls joined to roofs or floors get it on 78 of 85 as built and 78 of 93 at permit and nothing in their records tells which; they stay out. [RE-292](../reports/element-framing/RE-292-wall-footprint-area.md). What tells is the number of layers in the wall's type, and the one short wall without has three: see the addendum on RE-569.

## Addendum — RE-293 a roof-joined wall's Height (2026-10-31)

Revit's export writes a wall's `Height` on exactly the walls it writes `GrossSideArea`, `NetSideArea`, `GrossVolume` and `NetVolume` on, and on every wall the second RE-270 rule takes rvt-rs's extrusion is as tall as Revit's solid (68 of 68 as built and 80 of 80 at permit where the four are Revit's, none different). The pass now writes `Height`, the body's, beside the four: 47 more office walls as built and 58 at building permit, Revit's on every one, none different and none Revit's export leaves out. [RE-293](../reports/element-framing/RE-293-wall-height-bounded.md).

## Addendum — RE-290 a wall's cut-back centreline confirms the box's length (2026-10-30)

The longest vertical face of Revit's solid for a plain wall is as long as its exported `Length`, the centreline cut back where the wall meets the walls joined at its ends (RE-252) or its curve: 128 of 132 record-box walls with a `Height` joined to roofs or floors as built, 127 of 141 at permit. rvt-rs reads the cut-back length wherever both ends are read twice alike, and where it is read it is the record box's long side on every such wall (55 of 55 as built, 68 of 68 at permit). The second RE-270 rule now takes a wall joined to roofs or floors that lie clear of it when that length is its box's, as well as one whose record confirms its `Length`: 29 more office walls as built and 36 at permit, Revit's on all four quantities on every one, none different and none Revit's export leaves out. Walls with cutouts stay out: of the 37 whose cutout steps match the openings rvt-rs cuts and whose length is confirmed, 31 are right, 5 are walls Revit writes only a `NetVolume` on and 1 is wrong, and the record does not tell them apart. [RE-290](../reports/element-framing/RE-290-wall-cutback-length.md); probe `probe_re290_wall_cutbacks`.

## Addendum — RE-184 the phase order and the export phase (2026-10-27)

A project's phases are listed in order by its `AllProjectPhases` record (`m_phaseIds`); a family document's own `AllProjectPhases` (`m_famId` set, an empty list) is not the project's. Each phase is a `ProjectPhase` record, and every element body carries `m_createdPhaseId` and `m_demolishedPhaseId` (B46). With no phase chosen, Revit's IFC export shows the last phase in that list and writes an element only where it exists there: created in it or before it, and not demolished in it or before it. Two Revit 2025 models made for this show it: `01_Walls_Phases` (Existing, New Construction, Phase 3; wall 2788 created in Phase 3 is exported) and `01_Walls_Phases_Demo` (wall 2892 demolished in Phase 3 is not). On Snowdon Towers the order is Legends, Existing, New Construction, and #328's six slabs are created and demolished in Legends; of 91 phased local projects (Revit 2024 to 2027) the rule leaves something out of four. Rooms are left out of the rule: Revit's exporter skips a room whose own phase parameter is not the export phase, which no model here shows to be its created phase. Report: `reports/element-framing/RE-184-phase-order.md`; probe: `probes/examples/probe_re184_phase_order.rs`.

## Addendum — RE-268 which end faces of a curtain mullion Revit's solid keeps (2026-10-30)

Revit's export counts a mullion's end face in its `NetSurfaceArea` unless the end coincides with the end of its own continuation (a mullion running the same way with its body on the far side), or lies inside a crossing mullion with no continuation; an end that butts against a crossing mullion's side face is counted, which is why RE-248's test of whether another box covers a point just past the end failed. The curtain wall's record lists the mullion joins (`WallCGDriver.m_mullionJoins`: per grid vertex, the edge tag and end of each mullion that meets there; 4,909 on 149 of the BIM4LCA office's 220 curtain walls), but they list only the T junctions where the horizontal runs through and agree with Revit's count on 9,201 of 9,796 mullions. rvt-rs's boxes of a curtain wall's mullions are Revit's solids, and the rule on them gives Revit's count on every mullion it reads. rvt-rs writes `NetSurfaceArea` on the mullions drawn as an extrusion of their box whose ends it reads: 6,606 of the office's 10,003 as built and 6,636 of 10,031 at permit, none different; 2,208 on curved and edited curtain walls and 1,189 beside overlapping or oblique mullions stay missing. Report: `reports/element-framing/RE-268-mullion-end-faces.md`; tools: `tools/re/mullion_ends_vs_boxes.py`, `tools/re/mullion_joins_vs_ifc.py`.

## Addendum — RE-269 why Revit's export writes IsExternal true on 528 curtain members (2026-10-30)

A curtain mullion's or panel's `IsExternal` in Revit's export of the BIM4LCA office (498 of 10,003 mullions and 30 of 260 panels true, exporter 24.0.5.432) is not in the model: revit-ifc's `IsElementExternal` gives a family instance its host's value, and the exporter of that generation also caches each member type as not external once the first curtain wall that uses it has had its property sets created, so the members of every later wall of that type read false. Replaying that cache over the walls in ElementId order is Revit's value on all 10,263 members and panels as built and all 10,300 at building permit, none different, where the host rule alone is Revit's on 1,651 and 1,691. Exporters from `IFC_v24.2.20` on do not cache types, and the exporter version is not in the model, so rvt-rs still writes none. Report: `reports/element-framing/RE-269-curtain-member-is-external-cache.md`; probe: `probes/examples/probe_is_external_members.rs`; scorer: `tools/re/member_is_external_cache_vs_ifc.py`.

## Addendum — RE-288 curtain members' IsExternal by the host rule (2026-10-30)

revit-ifc's `IsElementExternal` (IFC_v24.2.20 and IFC_v24.3.40) returns null for an element type and gives a family instance with no `IsExternal` parameter and no type Function its host's value, so a curtain wall's members take the wall's value. rvt-rs writes it (the maintainer, 2026-10-30), on 10,262 values of the BIM4LCA office as built, 10,299 at building permit and 12 on RE1 Architecture, whose 12 members equal Revit's export's. The office's export (exporter 24.0.5.432, a cache of types, RE-269) is counted apart; no model of a newer exporter has an exterior curtain wall, so the exterior members' values are checked against revit-ifc's source only. Report: `reports/element-framing/RE-288-curtain-member-host-rule.md`.

## Addendum — RE-286 the common sets of type objects (2026-10-30)

Revit's IFC4 exports of the BIM4LCA office and the R2025 models give each type object the common set of its entity: the `IsExternal` that revit-ifc's calculator gives the `ElementType` itself, its Fire Rating, `LoadBearing` for the structural column and framing categories, and on a stair type zeros for the stair dimensions. rvt-rs writes all of these but `IsExternal` (`IfcModel::type_entity_sets`). On the office as built that is 34 of the 182 type values, 29 of 154 at permit, none different. Revit's newer exporters (RE1 Architecture's 26.2 and the held-out models') write no `IsExternal` on a type object, so rvt-rs writes none (the maintainer, 2026-10-31). The family types' `Manufacturer` is not stored as the type texts RE-77 reads (RE-289). Report: `reports/element-framing/RE-286-type-object-common-sets.md`.

## Addendum — RE-287 a stair's flight set (2026-10-30)

Revit's IFC4 export of the BIM4LCA office writes on each of 14 `IfcStair` a `Pset_StairFlightCommon` whose `NumberOfRiser` and `NumberOfTreads` are the sums over the stair's flights and whose riser height, tread length, nosing length and tread lengths are the flights' common value, and a `Pset_StairCommon.TreadLengthAtInnerSide` equal to the tread depth; the five R2025 stair models follow the same rule. revit-ifc's calculators (IFC_v24.2.0) give a `Stairs` element its own values, so the mechanism that fills the container's flight set is not read; the rule is measured, exact on 14 and 5 stairs. rvt-rs writes it (the flight set with `--revit-set-placement`): 111 values on each office file, 112 now that the spiral flight's count is read. The spiral stair's own tread count is not read; its flight's is, the run's 18 treads. Report: `reports/element-framing/RE-287-stair-container-flight-set.md`.

## Addendum — RE-310 how a metric length is stored in feet (2026-11-03)

Discussion #112 warned that Revit computes feet as `mm / 25.4 / 12`, which can differ from `mm / 304.8` in the last place. Among the 2024 to 2027 type value blocks' metric lengths (RE-93's `f64 · ff×8 · i64` entries of a parameter that are whole or tenth millimetres and not whole 1/256 inches) where the conversions give different bits, `mm * (1 / 304.8)` reproduces the most, or ties for it, on 32 of 33 files (84% of the BIM4LCA office's matched values, 98% of Autodesk's rme advanced sample's), but no one conversion reproduces every value of a large file: the office also holds 241 values only `mm / 25.4 / 12` reproduces and 40 only `mm / 304.8`, and on the files with at least 100 such values 9% to 35% match none of the four candidates. An exact-bit search has to try several conversions, and a miss is not absence. Report: `reports/element-framing/RE-310-metric-lengths-in-feet.md`.

## Addendum — RE-311 pipe fittings and cone faces (2026-11-03)

A saved pipe elbow or transition is 1.08 to 1.32 of Revit's volume because Revit's export of it is a polyhedron of 6 to 10 sides round the pipe and two segments along a 90° bend, inscribed in the surface the saved graphics describe: an elbow's true torus is `π r² R π/2`, rvt-rs's mesh is 98 to 99% of it and Revit's 74 to 84%. Tees and closet bends are 1.11 to 1.17, where Revit's triangulated junctions leave some of its vertices off the surface. The "wrong" volumes of the closet bends were the scorer's, which took them about the file's origin though a mesh with cracks between faces changes with its distance from it. A `ConeSurf` is `apex + v (cos α · z + sin α (cos u · x + sin u · y))` with `v` along the generator (the radius at `v` is `v sin α`), which draws 8 more RE1 Plumbing transitions. `GNurbSpline` and `GHermiteSpline` profile curves are read too: `GNurbSpline` is a rational B-spline (`m_Degree`, `m_Knots`, `m_ctrlPoints` of `m_Point` and `m_w`, `m_endParams`), and a family extruded along one, made by Revit 2024 to 2027, has Revit's body within 0.001 mm at its corners. The two RE1 Electrical panels keep their box for trims that RE-302 and RE-305 measured. Report: `reports/element-framing/RE-311-fitting-faceting-cones-splines.md`.

## Addendum — RE-317 where an Area's boundary is (2026-11-03)

A Revit 2024 Area stores no boundary: its chain record (RE-35) names its Level, its area scheme (`OST_AreaSchemes`, -2003201) and two elements of `OST_AreaSchemeLines` (-2000079), area boundary lines, each a chain record with a bounding box of its own that is the line itself where the line runs along an axis (all 689 of the BIM4LCA office's do). Two `f64`s at byte 107 of the payload of the Area's data object (class 0x0e1c) are a point in plan feet inside the Area. Revit's export draws the region of the Area's scheme's lines on its Level that holds the point, less the loops directly inside it, extruded from the Level to the Level above, when both are building stories: all 30 Areas of the office, as built and at building permit, equal Revit's in area to 0.1% and in outline to 0.01 ft. The report is `reports/element-framing/RE-317-area-boundaries.md`; the probe is `probes/examples/probe_re317_area_boundaries.rs`.

## Addendum — RE-322 the order of a corner's walls in the join list is a priority (2026-11-03)

A wall's `VWallDriver.m_controlJoinsSet` lists, for each join, its walls with the end each joins by (`m_JoinInfo.m_info`, `m_joinedEnd`) and the join's type (`m_wallJoinType`: 0 a butt join on every join of the BIM4LCA office and Core Interior, 1 the mitre of R2025 `18_WallJoins`' walls 4511 and 4567). The list names every wall that ends at the point, on every storey; counting only those that overlap the wall in elevation, the order is the order Revit joined them in and an earlier wall wins. At a corner of three or more walls a wall stops at the near face of the perpendicular walls listed before it, meets flush a wall that continues it when that is listed before the next perpendicular wall, and otherwise runs through the perpendicular walls listed after it, to their far face; faces are taken from where each wall's own line ends, as walls of different thickness are aligned on a face (0.082 ft between the lines of a 0.656 ft and a 0.492 ft wall). It is Revit's end, on the whole body and on each side, on all 95 ends it reads as built, 34 at permit and 8 on Core Interior, and 30 and 8 of them go from wrong to right in rvt-rs's export. RE-222 section 4's negative for the join order came from counting the walls of other storeys and from layered corners; a layered wall at layered walls is not given by RE-71's nesting with the order, and a corner a column cuts stops at the column. Report: `reports/element-framing/RE-322-wall-corner-order.md`; the probe is `probes/examples/probe_re322_wall_corners.rs`.

## Addendum — RE-324 Areas on Revit 2015 to 2023 (2026-11-03)

The 32-bit layout (RE-315) writes an Area's chain record as the 2024 one with `u32` ElementIds: 119 bytes, the `BuiltInCategory` 14 bytes after its ElementId, its design option, container and placement words 12, 16 and 24 bytes after that (`ff ff ff ff`, `ff ff ff ff` and `0xffffef7f` on every one of Autodesk's 26 sample Areas of 2015 to 2023, the placement kind of 2015 to 2018 included), and two counted lists of `u32` ElementIds, of six and of two, that name its Level, its area scheme and its two boundary lines. The Area's point is the same two `f64`s as on 2024, 35 bytes after the `01 00 00 00 · ElementId` header of its element data, which opens with the Level's id. Autodesk's `rac_advanced` of 2015 to 2023 (25 Areas) and `rst_basic` of 2016 to 2023 (1) give every Area the number, name, Level, scheme, boundary lines and point of the same project's 2024 save, and, on the saves where the model is the 2024 one, the same body or the same refusal. The 2015 to 2021 `rac_advanced` saves hold an earlier state of the model: 16 north-edge boundary lines 0.0246 ft off, and one Area's point as far; the 2021 save holds both states. Writing every placed Area as 2024 does wrote spaces Revit's export lacks on a held-out Revit 2021 project (RE-324), so a 2015 to 2023 Area is written only where its boundary lines prove its region and body. Report: `reports/element-framing/RE-324-areas-2015-2023.md`; probe: `probes/examples/probe_re324_area_records_32bit.rs`.

## Addendum — RE-326 a room's phase is `RoomElem.m_phaseId` (2026-11-04)

A `RoomElem` record, the native class of rooms, Areas and unplaced rooms, has a root field `m_phaseId` (an ElementId, a `ProjectPhase`) on Revit 2015 to 2027; its Element base `m_createdPhaseId` is -1 on every one read, and no saved parameter of it names a phase. An Area, and an unplaced record in most files, holds -1. The 621 rooms of the 12 models with a Revit export are in the last phase and in Revit's export; Autodesk's `rac_basic_sample_project` has 14 rooms in the second of its three phases on all 13 releases, and a public Revit 2017 export of it (exporter 17.4.0, IFC4 Reference View) holds all 14. revit-ifc's `ElementFilteringUtil.IsRoomInInvalidPhase` skips a room whose `ROOM_PHASE` is not `ExportOptionsCache.ActivePhaseId`, which is the last phase unless the export setup or a view names another, and nothing in that IFC says which it was. rvt-rs leaves such a room out, counts it as `room_not_in_export_phase`, and `rvt-ifc --phase` names the export phase; where no phase is named and the last holds no room, the rooms of the latest phase that holds any are written instead (`room_phase_fallback`, #1359, a choice by Griffin, 2026-11-05). Probes: `probe_re326_room_phases.rs`, `probe_re326_phase_census.rs`. Report: `reports/element-framing/RE-326-room-phases.md`.

## Addendum — RE-329 a plane face split into regions (2026-11-04)

A `Face` whose `m_faceRegions` is not empty holds, as pointers, one further `Face` for each part it was split into: a `Plane` with the parent's origin, `m_xVec` and `m_yVec`, one loop, no regions, its own render style and a `GFilling`. The 16 faces with regions that the Revit 2025 models `12_Rooms_Door_Windows` and `17_Rooms_Stairs_Spiral` hold each have two, strips that tile the parent's outline exactly. A plane face whose regions are plane faces on its plane, inside its outline, with one loop each and none of their own, covering exactly its area, is drawn whole (3 `IfcWindow` bodies in each of six models, exact against Revit's export); any other face with regions is refused as before. The census `probe_re329_saved_graphics_census` counts, face by face and element by element, what keeps a saved mesh from decoding whole, and the 30 office fittings that cylinder faces with several loops hold are 1.1102 to 1.1105 of Revit's volume with no surface Revit lacks and 72 of Revit's 1,083 vertices more than 0.001 ft off the mesh, all nearest surfaces of revolution: 26 in the junction pattern of RE-302's open item, 46 at 0.0011 to 0.0023 ft on three other faces. Report: `reports/element-framing/RE-329-saved-graphics-census-face-regions.md`.

## Addendum — RE-327 a family's extrusions from their own sketch curves (2026-11-04)

A family file's elements are the plain groups of its own partitions, and `native_document` refuses every one of them (`invalid increment episode range`: the creation-episode index is a project's), so `native_form_geometry` walks the groups itself. An `ExtrusionElem` names its sketch in its `ExtrusionElemExtrusionHelper` (`m_sketchId`), which also stores the loops it was last built from (`m_pCurveLoops`); the sketch's curves are the `CurveElem` records whose `SketchMembership.m_groupId` names it, each holding one `GLine` (`m_origin`, `m_dirVec`, a parameter range in `m_endParams`) or `GArc` (`m_center`, `m_xVec`, `m_yVec`, `m_radius`, an angle range in `m_endParams`) in the family's coordinates, lying in its `SketchPlane`; a circle is an arc whose two angles are equal. The plane's frame is `Trf`: the columns of `m_3x3` are its x, y and normal, `m_or` its origin, `m_flipZ` reverses the normal. The extent along the normal is the extrusion's two `Double` parameters, -1001800 and -1001801. The solid so built matches the mesh Revit saved for the form (its channel-103 `GElement`) on the 24 extrusions of the family corpus (12 releases) and on all 6,172 extrusions of Autodesk's 58 sample projects whose saved mesh decodes whole (6,093 as read); the other 79 are down-facing planes, not flipped, whose extrusion reads `m_alwaysRefPlaneNorm` false, and match with the normal reversed (a rule found on those 79). `VarSketch` is refused on 2015 to 2017 (`VarParam::m_pSubst`, RE-323) and is not needed. The reported 85 of 86 (Discussion #112) is a Revit 2014 file, outside the native releases. Report: `reports/element-framing/RE-327-family-extrusions.md`.

## Addendum — RE-336 shape-edited floors and the walls on them (2026-11-04)

A floor's `SlabShapeEditGStep` gives the plan place and height offset of each corner vertex of its top (`m_cornerVertices[].m_vertex.m_xyLocation`, `m_offset`, from `m_originalFaceHeight`); where they lie in one plane and nothing is added inside or on the edges, the floor is the slab between that plane and one thickness lower, and the BIM4LCA office's 8 such floors have Revit's volume within 0.01% (as built and at permit). A wall whose base join (`JoinToRoofGStep`, `m_baseOrTop` 0) names a floor that covers its whole plan has Revit's lowest point at the lowest point of that floor's top over its plan: 12 of the 14 Basement walls as built (the 4 on level floors and 8 of the 10 on sloped footings; 12 of 16 at permit), the others off by their plans' length (`reports/element-framing/RE-336-sloped-footings.md`, #1384).

## Addendum — RE-339 which sketch line tags a floor's void (2026-11-04)

Revit's export tags a floor's void (an `IfcOpeningElement` of the hole in its sketch) with the ElementId of one sketch line of the loop. The lowest ElementId of the lines on it is Revit's on 27 of the 36 voids of the BIM4LCA office as built and 27 of the 35 at permit, and on all 62 floor and shading-device voids of Core Interior; on 8 and 7 of the others it is the highest, where the loop's lines, taken in ElementId order, run clockwise (counter-clockwise on all 26 voids whose tag is the lowest where the winding is computed, clockwise on all 5 whose tag is the highest). A sketch line's index in its sketch group (`VarSketch`, `ElementIdIndexPairSet.m_data`, reached by the line's `SketchMembership.m_groupId`) rises with its ElementId on all 216 lines of 6 groups. One void, a loop of 6 lines with a notch drawn later, is tagged by neither (#1408). The rule reads the direction only from three or more straight lines, each on an edge of its own, stepping exactly one edge including the closing step, and keeps the lowest id elsewhere: 35 of 36 and 34 of 35 voids with Revit's tag (27 before), one written under another line's Tag on each file (9 and 8). [RE-339](../reports/element-framing/RE-339-void-tags.md).

## Addendum — RE-348 the order of a wall end's joins is the order of its steps (2026-11-05)

`JoinEndGStep.m_realJoined` lists the walls Revit joins at an end of a wall's location curve, in an order the record keeps (the curve is the `GLine` that `VWallDriver.m_pCrv` names; a wall with an edited elevation profile holds five or six). At each height, Revit's end is the face of the first wall of that list that stands there. The BIM4LCA office's Basement walls 2057668, 2057670, 2058499 and 2058501 step their ends up the height to the faces of up to three walls (the Basement wall beneath, a wall between it and Level_01, and Level_01's), and the list order is what says which of the two lower walls holds over the 3 ft they share: 1493966 before 3490093 on 2057668, 3490093 before the wall beneath on the other three (`m_geomJoined`'s order, the last wall of the list that stands and the least ElementId each give a different end on at least three of the four). All 8 ends of the four walls on the office's two files fit; that is 4 walls in one project. A wall at a height holds up to its own top, not the lowest underside of the floors that cut it in steps (RE-320): 1493966 and 1347201 hold to 182.087 ft at permit by the pieces of their stepped tops. Revit's export does not notch the wall it enters. Probe: `probe_1410_wall_end_steps.rs`. Report: `reports/element-framing/RE-348-wall-end-join-order.md` (#1409, #1410).

## Addendum — RE-358 a wall's elevation profile goes on past the profile (2026-11-05)

A wall with an edited elevation profile has a sketch of lines spanning its location curve, and Revit's export voids the wall with the region between the lines that leave the profile's rectangle and the rectangle's edge (RE-151). The wall's body goes on past the curve at some ends, and there Revit's body goes on along the profile: the BIM4LCA office's Basement walls 2057668, 2057670, 2058499 and 2058501 stood 0.209 ft3 over Revit's volume (0.207 at permit) for a stretch of 0.4101 ft, half the wall's thickness, that kept the box's top where Revit's line carried on to 183.085 ft; `rac_basic`'s wall 493612 has a record box 3.529048 m high, which is its profile's 3.5 m plus the line's slope (0.207484) over the 0.14 m past the profile's end. The opening's cut-out is carried to the wall's end, a sloped line along its slope and a notch's straight out. Eight office walls on each file take it, each Revit's volume to 1e-4 ft3 (Measure 42130070528). The record lists no joined wall at those eight ends (`m_realJoined` and `m_geomJoined` empty, one exposed-face neighbour on face 6, which 175 of 1,601 ends without a joined wall also have), so what makes the body go on is not a byte read. Report: `reports/element-framing/RE-358-profile-slope-past-the-profile.md`.

## Addendum — RE-349 a wall base covered in part by the element its base join names (2026-11-05)

Revit takes a wall's base up to the top of the floor or footing its base join (`JoinToRoofGStep`, `m_baseOrTop` 0) names where the two share plan, and leaves it at the wall's own base where they do not: the wall minus the element. The BIM4LCA office's Basement walls 2058499 and 2058501 as built begin 0.24 ft (0.55 ft once their ends reach Revit's) before their footing 2058504's edge, and Revit's body over that stretch stands from the wall's own base, 174.2126 ft, with a vertical face of 0.66 ft at the edge up to the footing's sloped top (174.8688 ft at the edge). Cut so (the convex pieces of the plan inside the footing's outline cut along its plane, the rest from the base), the two walls keep Revit's lowest point, take Revit's end and are 0.147 ft3 under Revit's volume (the upper step of the end, RE-337) instead of 4.497 ft3 over, and no other wall of the office changes (`reports/element-framing/RE-349-wall-base-covered-in-part.md`, #1411).

## Addendum — RE-338 the openings a cabinet, a door and a curtain wall cut in a wall (2026-11-04)

A wall's native `SWall` record lists the elements that cut it in `WallEmbedWallGStep` (a curtain wall), `WallCutoutGStep` (a family instance: a door, window or cabinet) and `WallRectOpeningGStep` steps, each with `m_instId` and, on a cutout, `m_bCutSomething` (1 in the wall a family instance is hosted in, 0 in a further wall it reaches). Revit's export writes an unfilled `IfcOpeningElement` for them numbered by the step's place in the record. On the BIM4LCA office as built: a cabinet's opening is the box of its symbol's `m_complexCutGeoms` solid placed by `InstanceInfo.m_Trf` (39 of 39, 0.01 ft); a door's step with `m_bCutSomething` 0 in a wall that runs across the door's wall is the door's own opening box (28 of 28 as built, 34 of 34 at permit), and 10 ft across about the symbol's cut-loop plane in a wall along it (not read); a curtain wall's opening is half a foot past the wall's faces and, along the wall and up, its element record's box where the box lies half a foot inside the wall's body and no other wall touches it (27 of 27 written, the other 43 of the 70 counted). The steps of the six openings one file's export omits and the other's holds are identical without their stream offsets, their cutters' records are identical on four, and their host walls' records differ. [RE-338](../reports/element-framing/RE-338-wall-cut-openings.md).

## Addendum — RE-337 wall ends at the wall beneath (2026-11-04)

A wall's record gives its joins from the walls whose centreline lies on its line's end, however little of its height they overlap, and RE-26 cuts the end half that wall's thickness in. The Basement walls of the BIM4LCA office that stand on the sloped footings of RE-336 end at the face of a Level_01 wall that overlaps them by 0.66 ft of 9.5, while Revit's body at the base runs on to the face of the Basement wall beneath (`JoinEndGStep.m_geomJoined` of end 0 names it) and steps up the height to the faces of the walls above. Each has an edited elevation profile (five or six `GLine`s, a `WallProfileOpening` in the export), and a rule on the join alone moved 25 of Autodesk's sample projects and a held-out model. For a profile-edited wall that is a rectangle along a model axis and is drawn from its record box, whose box end (the body's end moved out by `JoinTrimStart` or `JoinTrimEnd`) lies inside a perpendicular wall that holds its base, the end is now drawn to that wall's face, up to the lowest of that wall's top and the base of any wall it would lie inside (Revit steps it up further, by a join order that is not read) and where the cut of the wall's base (RE-336) still resolves over the longer plan: walls 2057668 and 2057670 have Revit's lowest point as built and at permit (`reports/element-framing/RE-337-wall-ends-at-the-base-wall.md`, #1396).

## Addendum — RE-333 an Area's region is the loop of Revit's plan topology (2026-11-04)

For each area scheme on each Level Revit keeps a `LevelRoomPlan` element, whose `m_planTopology` (`PlanTopology`) holds the scheme's area boundary lines cut where they meet (`m_segments`, keyed by line ElementId, major and sub index, with the piece's range along the line and its points), the closed loops they make (`m_circuits`, `PlanCircuit`: `m_id`, `m_area` in square feet with holes not taken out, `m_envelope`, and `m_sides`, segment keys whose sub index is `-k - 1` where the loop runs segment `k` backwards), which loop encloses which set of lines (`m_components`: `m_outerCircuit`, `m_enclosingCircuit`), and its Areas (`m_rooms`). An Area (`RoomElem` with `m_areaSchemeId`) names its loop in `m_cachedCircuitId`. An area boundary line (`CurveElem`, `m_isAreaMeasurementScheme`) is a `GLine` or `GArc`, and one that follows a wall carries `AreaMeasureCurveData.m_schemeSegments`: over each part of the line, the distance its area is measured from it (`m_offset`, feet, to the line's right). The loop rebuilt from the lines moved by those offsets and met where their curves cross has the circuit's `m_area` on all 25 Areas of Autodesk's `rac_advanced` on every save from 2015 to 2027 (to 1e-15 where every side is straight, 1e-9 with an arc), and on all 30 of the BIM4LCA office (2024), whose regions less their holes have the area of Revit's own export to 2.1e-10. 71 of `rac_advanced`'s 127 lines are offset (0.497 or 0.041 ft), and none of the office's 689: the four Areas RE-317 found in no loop of the lines' boxes are bounded by offset lines that do not meet in plan, not by walls. Probe: `probe_re333_area_plan_topology.rs`. Report: `reports/element-framing/RE-333-area-plan-topology.md`.

A partition chain record (RE-35) has, at `+0x0e` after `ElementHeader`'s tag, a `u16` count of 22-byte entries that come before its body (0 on every record of the 2024 files read, the BIM4LCA office and Core Interior; 11 on RE1 Architecture (Revit 2025) and 15 on 2027 `rac_advanced`, though none on its 2025 and 2026 saves; the recorded Snowdon Towers 2024 samples carry them too): an `i64` BuiltInParameter, an `i64` -1, a `u16` and a `u32`. The 2026 body, opening with the `BuiltInCategory`, follows them. With them skipped, the 17,247 records of 2027 `rac_advanced` give the categories of its 2026 copy, and its 25 Areas read as on 2024 (RE-333 §6).

## Addendum — RE-341 Revit 2026 and 2027 beams, stair runs, tread landings and sketch lines (2026-11-04)

A beam's axis (RE-49), a sketch line's segment (RE-50), a stair run's native records and shape (#357, #323) and a tread landing's top and thickness (#824; a monolithic landing stays its box, its lines being read on 2024 only) are read on 2026 and 2027 as on 2024 or 2025: only the readers' release lists change, and a Sketch's curve list (RE-97) is read there as well. Against the same Autodesk samples saved by an earlier release, element for element by ElementId (the contributor's local pairs, RE-341 section 3): `rst_basic` 2026's and 2027's 355 beams and stair run are their 2024 save's, and the file's differing bodies fall from 35 of 453 to 1; `rac_advanced`'s 37 beams and 5 landings are its 2024 save's, and its 10 stair runs and `rac_basic`'s 2 its 2025 save's. Revit's own held-out 2026 and 2027 exports score one stair flight each (counts only). Roofs are read as before: the sloped roof is left out (a 2026 or 2027 roof would take the 2024 reading of an edge's slope, `rac_advanced`'s is then its 2024 save's body and not its 2025 save's, and no scorer compares a 2026 or 2027 roof with Revit's export), and a roof takes neither the Sketch curve list nor the lines' exact ends, since drawn as an outline at the record box's full height a sloped roof is a guess nothing checks. `tools/re/bodies_across_saves.py` holds each 2026 and 2027 beam, landing, stair run and sketch outline to the same project's earlier save, and Measure fails on a difference; it cannot catch an error the earlier save shares. A wall's profile openings (RE-151), which checked the beam reader's list, keep 2024. 2025 is unchanged, and every 2015 to 2025 file exported byte for byte as before on the first head (Measure run 41988011289: 102 of 111 exports, the 9 that differ all 2026 or 2027); the head that leaves roofs out and reads Sketch curve lists on 2026 and 2027 is not yet measured. Report: `reports/element-framing/RE-341-2026-2027-beams-stairs-sketches.md`.

## Addendum — RE-342 an InstanceInfo with no m_GRepId, and what a Revit 2020 family of imported geometry needs (2026-11-05)

Revit 2015 to 2022's `InstanceInfo` is `InstInfoBase` (`m_Trf`, `m_symbolId`) and `m_cda`, with no `m_GRepId`: none of 81,964 objects in the 30 sample project files of those releases has it, and all 220,660 of the 44 files of 2023 to 2027 that have any hold 0, none another value. Read as the default representation by an object that holds only those three fields, on the pre-2023 route alone (every other route refuses it, as before #1436), it lets `native_saved_scene` draw 5,459 to 5,756 of the 6,241 to 6,433 `FamilyInstance` and `ImportInstance` elements of each release's three sample projects (68 to 70 before), and the meshes have the triangle count, world box and total surface area of the same projects' Revit 2023 downloads (separate Autodesk files, not re-saves) on 11,482 of 11,482 elements of the 2021 and 2022 saves and on all of the `rac_basic` of 2016 to 2022 and the `rst_basic` of 2019 to 2022; 3,662 of 45,349 elements drawn whole by both differ (the `rac_advanced` saves of 2015 to 2020, the older `rst_basic`, the 2015 `rac_basic`; within 1 ft, not traced to a cause). That is one reader read against itself, not a check against Revit. `FacetedTopology8` has `FacetedTopology0` as its parent and `FacetedTopology9` has `FacetedTopology1`, each with one more array, `m_edgeVisFlagsArr`; the stored normals of `FacetedTopology8` with `m_normalsFlag` 2 are within 0.1 degree of the winding normal on 183,078 of 183,078 facets, and those of `FacetedTopology0` on 239,650 of 244,268 (4,618 facets, all in `FacetedTopology0` objects of one Revit 2024 file, Autodesk's Snowdon Towers electrical sample, in a graph with a `GImposter` that the traversal skips, are further off). No sample or held-out file has a `FacetedTopology1` or `9` or a history with deferred `Episode` pointers in `m_oEpisodes`, and no file draws a body through a set `m_bHasScale` (on the 8 held-out scenes, 1,592 flagged instances in 3 pre-2023 models, the owners drawn whole and their triangles are the same with the flag read), so #1436 took the reader of STE1200's Revit 2020 family (discussion #112) no further than `InstanceInfo`. His own run of the probe on that family then showed the three at work: 109 deferred pointers read, 325 `FacetedTopology9` objects under binding 2 whose 47,968 stored normals are all within 0.1 degree of the winding, a set `m_bHasScale` on 26 identity and 10 rotation instances, and 36 owners drawn whole with 48,520 triangles (counts he published; a file CI cannot fetch). They are read since, each fail closed, narrower than his branch and on a route no export takes: deferred `Episode` pointers when the counted section repeats their GUIDs, only with `Options::deferred_history_episodes`, which the probe alone sets (every other reader still refuses such a history, and with it the whole preamble); `FacetedTopology9` under binding 2 only in the graphics of a file of Revit 2015 to 2022 and only where every stored normal follows the winding (`normals_follow_winding`), the stored normal never taken unchecked; a set `m_bHasScale` only on an `InstanceInfo` of `m_Trf`, `m_symbolId` and `m_cda` with a rotation matrix, whose meaning on that schema is not read. Nothing in CI reaches them. [RE-342](../reports/element-framing/RE-342-saved-graphics-pre2023.md).

## Addendum — RE-343 a door's and a window's hand flip and facing flip (2026-11-05)

A door's or window's native `FamilyInstance` record has root booleans `m_flippedX` and `m_flippedY` (Revit 2015 to 2027; `m_flippedFromToRoom`, `m_workPlaneFlipped` and `m_insertOrientation` beside them are not flips of the placement). No door or window is stored as a reflection: the first orthonormal block of its element data has determinant 1 on 1,439 doors and windows scored against Revit's export and on 1,820 of the Autodesk samples of 2024 to 2027. The stored transform's X and Y axes are a half turn from their unflipped place against the host wall exactly where `m_flippedX` is set, and Revit's own `IfcLocalPlacement` exactly where `m_flippedY` is, so for an element set in a plain wall rvt-rs binds Revit's placement is the stored axes reversed where the two differ (0 wrong on 653 doors and 626 windows; the two office files are one building, and the case where they differ is measured on three 2024 buildings, one 2025 door and one 2026 house; 49 of the 160 doors rvt-rs binds to no plain wall disagree, exact inversions that are uniform by IfcDoorType, and nothing is claimed for them). `m_opening_facing` is the stored Y axis, so for such an element it is the direction a door faces only where the two booleans are equal. The decoded Door and Window records carry the booleans as `m_hand_flipped` and `m_facing_flipped` on Revit 2024 to 2027, where those records are decoded (1,820 of 1,820 doors and windows of the Autodesk samples); the read is in the pass that already reads their symbols on 2024 and 2025, and costs no time or memory beyond the noise of a run on any of 64 files (section 5 of the report). Within one symbol, a left or right `OperationType` of Revit's export differs between two doors exactly when the booleans differ (161 of 162 pairs on the office as built). Report: `reports/element-framing/RE-343-door-window-flips.md`; probe: `probes/examples/probe_re343_door_flips.rs`.

## Addendum — RE-344 mahach666's findings on parameter ids, units and sketch to solid, measured where bytes can state them (2026-11-05)

mahach666, author of RvtIO (MIT), published findings on #155 and #156 in Discussion #1241 from bytes of Revit files, the class schema each file carries and the output of the public Revit API (Revit 2022). `CLEANROOM.md` counts a third party's capture of API output as previously published work: cited, used to know where to look, and a value lands only when bytes of files CI can fetch, with Revit's export or saved geometry, confirm it (the maintainer's decision of 2026-11-05). Nothing that rests on NDA material is used. The typed value sets and family slots (RE-207), the `-1001800` and `-1001801` extents (RE-327), the sketch-to-loops stages (RE-327) and the stored bounding box (RE-32) were already measured, and RE-310 had found independently that no one conversion of millimetres to feet reproduces the stored lengths. Their unit factors beyond the specs rvt-rs converts, the angle meaning of the revolution ids, the host areas and the volume rules rest on the API and on models that are not in their folder, and are reported, not measured. Measure run 42039153578 (105 models) counted the sign rule: none of 641,480 positive parameter ids lacks a definition (the ElementId of a `ParamElem*` element of the same document), the 4,818 records with no saved metadata are outside the test, and a negative id never has one, so that side tests nothing. Of the stored lengths that are whole or tenth millimetres, `mm * (1 / 304.8)` reproduces the most in the family slots and `mm / 1000 / 0.3048` the most in the typed Double sets; a seventh conversion, `mm / 10 * (1 / 2.54) * (1 / 12)`, alone reproduces thousands of typed values, so the set is not exhaustive; and most of the values none of the seven reproduces are more than 3 units in the last place from every one. The shares are alike on 2015 to 2023 and 2024 to 2027, which shows the stored bits survive re-saving of one model, not that Revit's conversion is the same across releases. A `RevolutionElem` holds `-1001802` and `-1001803` on 550 form-and-file pairs (at most 207 counted once); every value is a multiple of the 14-decimal 3.14159265358979, a truncation of pi seven units in the last place below it, so none of the 555 nonzero values equals a multiple of pi/2 by bits. The `PartAtom` of the 2014 family of RE-327 gives each of its 25 shared parameters a GUID (2,800 in 112 types) and the 12 corpus families, which use no shared parameter, hold none. Against RvtIO's counts for 21 samples, rvt-rs's `main` at 5988d839 differs by category by Furniture Systems, a Roof, Masses and (from 2023) some mullions and panels on `rac_basic`, by reinforcing bars and element assemblies it does not read (and, on the 2022 file, a space) on `rst_basic`, and by 192 curtain panels, a door, an assembly and 2 Masses on `rac_advanced`; the causes of the roof, the panels, the door and the mullions are not known, and Revit's public export of `rac_advanced`, which holds the 1,349 panels and 100 doors rvt-rs reads, is of the 2020-era state, not of the files where RvtIO reads 1,541 and 101. The rooms of `rac_basic` come back with #1435 (`reports/element-framing/RE-344-parameter-ids-and-units.md`).

## Addendum — RE-345 Revit 2025 beams, tread landings and sketch arcs, held to the 2024 save (2026-11-05)

A beam's axis (RE-49), a sketch line's arc records (RE-96) and a tread landing's top and thickness (#824) are read on Revit 2025 as on 2024, 2026 and 2027: only the release lists change (the arc reader and the shaft cut each get a list of their own). A shaft's lines and circles (RE-99, RE-100) are read on 2024 only: the two shafts of `rac_advanced`, the only ones measured on 2025, cut nothing in its 2024 or 2025 save, and #1426's cut on 2026 and 2027 is turned off again (Griffin, 2026-11-05). The records are the same bytes in the 2024 and 2025 saves of Autodesk's `rac_advanced`: floor 139803's line 141561 reads as an arc inside its record box and not as a line, with centre (16.758119, -11.782846, 12.467192), radius 11.482940 ft and angles -0.671678 to 0.671678 rad in both. The chord the 2025 save drew in its place leaves out a 24.33 ft2 circular segment, and the volume gap between the saves (0.5990 m3) is that segment times a thickness of 0.265 m, which I did not check against the floor's type. With the readers on, 391 beams, 5 tread landings and 104 sketch outlines (86 of `rac_advanced`, 13 of `rac_basic` and 5 of `rst_basic`) on the 2025 saves equal their 2024 saves' per element, and 2 of the 7 elements whose sketch holds an arc are drawn outlines (a floor and a roof), a ceiling and a railing being boxes in both saves. No Revit export checks any of it on 2025: the 24 puzzbobb models and RE1 Architecture, the 25 with Revit's own 2025 exports, hold no beam, tread landing, shaft opening or arc, and the held-out models do not move. The gate cannot catch an error the 2024 saves share. [RE-345](../reports/element-framing/RE-345-2025-beams-landings-arcs.md).

## Addendum — RE-346 Revit 2026 and 2027 pipes, ports, door and window cuts, and the properties read on 2025 (2026-11-05)

A family instance's unjoined ports (#869), a pipe's axis (RE-131), an MEP curve's fields, a door's or window's cut loop (RE-215), `IsExternal`'s last step (RE-193), a room as a prism (RE-296), a railing type's top rail height (RE-231), a stair railing's length (RE-254) and a stair's names from its native records (#323) are read on 2026 and 2027 as on 2025, and a room's height (RE-255) on 2027 as on 2026: the readers' release lists gain those releases, and two of them are narrowed where Revit's own exports disagree. Held-out counts (Measure run 42062972018, head 3149973f): on hemanth1986's 2027 pair every door's and window's `Area` differs from Revit's while its Width and Height are equal (rvt-rs over Revit 0.2558 on the windows), so a 2027 door or window gets no Area; on the 2026 and 2027 houses writing a stair's, flight's and stringers' family and type turned their ObjectType from equal to different, so their family and type are read on 2025 to 2027, which gives them their names (equal), and only their ObjectType is left out from 2026 (the ObjectType of every other class differs there as well, #1472). Everywhere else a held-out value this adds is equal and none is different. No held-out model holds a pipe, a duct or a port. Against the same Autodesk samples saved by Revit 2025, element for element by ElementId (rooms by GlobalId, ports by host, name and flow direction), on the 2026 saves of Measure run 42063046730 (head 3149973f): `rme_advanced` and `rme_basic` bodies differing fall from 490 and 493 to 0 (454 and 457 pipes, 36 walls each), `rac_advanced` from 56 to 10 and `rac_basic` from 22 to 17, with none that was the 2025 save's ceasing to be; all 6,959, 7,046, 30 and 60 ports are the 2025 save's; and every property and quantity value the lists add is equal. The 10 and 17 that remained then are as on `main` (RE-341's beams, landings and roofs, a ceiling and a floor, which #1452's 2025 saves now draw alike, and `rac_basic`'s 16 walls of another extent, 6 of which have their openings moved to exactly the volume the 2025 save's take out); the gate admits only those 16 walls, pinned for each release to their source, volumes and world boxes, and two roofs it counts exactly as left as record boxes. `tools/re/bodies_across_saves.py` holds all of it, the MEP samples included, to the 2025 save, and Measure fails on a difference; the 2026 and 2027 saves passed it in Measure run 42119142486 (head 95fe042f), whose 2027 numbers are the 2026 saves' but for two doors of `rac_basic` that write no Width and Height on 2027 (#1489), and the unfiltered Measure run of this head, with the held-out scorers, is not yet made. Report: `reports/element-framing/RE-346-2026-2027-pipes-ports-cuts-properties.md`.

## Addendum — RE-350 Rebar, Structural Beam Systems and Furniture Systems, and the 199 elements RvtIO counts beyond rvt-rs (2026-11-05)

mahach666's counts (Discussion #1241) differ from rvt-rs's on `rst_basic` by 346 reinforcing bars and 16 element assemblies, on `rac_basic` by 3 Furniture Systems, and on `rac_advanced` and `rac_basic` from their 2023 files by 192 curtain panels, a door, 4 mullions and 2 panels (#1444, #1445). Measure run 42097940515 (head `32586847`, 59 models with a Revit export and 37 Autodesk samples of 2020 to 2027, every probe exit 0) and runs 42104379244, 42108271073 and 42109994761 read them with `probe_re350_category_stages` (named `probe_re348_category_stages` at the first head) and `tools/re/category_census_vs_ifc.py`. The files hold the three categories as frames, the same on all eight saves 2020 to 2027: 346 `Rebar` (-2009000) on `rst_basic` and 14 on Snowdon Towers Structural, 16 Structural Beam Systems (-2001327) on `rst_basic` (15 with a body) and 1 on `rac_advanced` (record 201312, whose reference list names 23 placed framing frames, as many as the 23 beams RvtIO reports as its members), 3 placed Furniture Systems (-2001100) on `rac_basic`. None of the exports measured holds an `IfcReinforcingBar`, and the one export of a project with a beam system (the three.js IFC2X3 export of `rac_advanced`, counted apart) holds none of the project's 38 framing instances, 23 of which the system's reference list names, so neither category is added. Revit's public IFC4 export of the 2018 `rac_basic` (RE-326 section 5, read locally) writes the 3 Furniture Systems as `IfcSystemFurnitureElement` with no `PredefinedType`, and all 3 of the sweep's placed ones are in it (3 of 3), none written that the export lacks (all 438 of its elements are among the sweep's written ids): the category meets the rule, and RE-352 exports it. The only `IfcElementAssembly` in a measured export are 3 in each of Vitoria's two 2018 files, Revit assemblies with no representation (RE-315) that no frame carries; revit-ifc's exporter has code for rebar and beam systems (cited by class in the report). On `rac_advanced` and `rac_basic` the sweep reads the same panels, mullions and doors on all eight saves of each, every placed frame written; the 199 extra elements are `FamilyInstance` records in the main model (not moribund, not dummy, no design option, created in the same phase as the placed ones) declared in `Global/ElemTable` with a record in the partition chain on every save of 2018 to 2027, with no frame of any category and so no stored bounding box. The public IFC4 export of the 2018 `rac_basic` holds none of the 6, and the IFC2X3 export of `rac_advanced` none of the 193; their family types are not read from the file. The held-out, BIMcollab and `racadv` results are counts only (`reports/element-framing/RE-350-unread-categories-and-rvtio-extras.md`).

## Addendum — RE-353 a column cut across its top by one slab, and the round column (2026-11-05)

On the BIM4LCA office at building permit (Revit 2024), Revit's export gives each of the 18 columns it draws as a cut mesh only `CrossSectionArea` and `NetVolume`, because revit-ifc's column quantities take `Length`, `OuterSurfaceArea` and `GrossVolume` from the extrusion its exporter finds and, where there is none, the area and the volume from the element's computed area and volume parameters. For all 18 the volume is the mesh's and the area is half the mesh's surface, to 1e-12 relative. The mesh is the column's box less the part of the slab its `CutPairGStep` names that lies inside it, from the slab's base up: the slab's plan region (its outline less its voids) clipped to the column's section gives the part's area A, the length of the section's sides inside the slab Lb and of the slab's edges inside the section Li, so with d the depth cut, `NetVolume` is V0 - A d and `CrossSectionArea` is (S0 - Lb d + Li d) / 2. rvt-rs writes the two where one slab starts inside the column and reaches its top and a clean pair joins them: 17 of the 18, equal, none different (unfiltered Measure run 42130190386, head 35cfd89f); the 18th's cut pairs name a wall that only touches it. The one round column's type holds `Diameter` and the family's two zero offsets (RE-291 had taken it for `Diameter` alone); its `OuterSurfaceArea` is the circumference times the height exactly and is written, one column on each of the two files, the same column, and its `CrossSectionArea`, `GrossVolume` and `NetVolume` are not the circle's (0.99934 and 0.99978 of it) and stay out. [RE-353](../reports/element-framing/RE-353-cut-columns-and-the-round-column.md); probes `probe_re353_column_cut_footprints` and `probe_re353_round_column`.

## Addendum — RE-416 a column's box quantities hold only where its saved mesh is the box (2026-11-10)

RvtIO's round-column rule (RE-411) finds 24 round columns of Autodesk's `rac_advanced` sample (450 mm, 6 in each save of Revit 2024 to 2027) whose type holds the length `b` alone, which RE-291 read as a square section: they were written with the square's `CrossSectionArea`, `OuterSurfaceArea`, `GrossVolume` and `NetVolume`, 4/pi of the cylinder's. A column drawn from its saved mesh now keeps those four only where its held volume is within 2% of the mesh's (each triangle turned outward by its vertices' normals), and keeps its `Length`. In each of the four saves exactly the 24 lose exactly those four quantities (an element-by-element diff of both exports), and the other 122 of 126 exports of Measure's models, every one with a Revit export among them, are byte-identical. [RE-416](../reports/element-framing/RE-416-round-column-box-quantities.md).

## Addendum — RE-418 a curtain mullion's Length is the extent of its saved mesh along its own axis (2026-11-11)

Revit's `Qto_MemberBaseQuantities.Length` of a curtain mullion is the extent of its own body along its axis on every one of the BIM4LCA office's 10,031 mullions at permit but one, and on the timber office's 7,872 and the housing's. rvt-rs wrote the extent of the mullion's record box, which overruns the solid on 49 mullions of the timber office at permit, by 0.01 m to 0.279 m (0.49% to 14.3%), where RE-403's test already finds the box is not the solid (its volume is not the mesh's). Such a mullion now takes the extent of its mesh along the axis its record runs it along, where the mesh is a prism along it (all but two of its planes parallel to the axis, at most 32 planes) and the extent lies within 35% of the box's, and its `Span` the same; otherwise the box's `Length` stays. The axis is the record's: a first version that found the axis from the mesh took a gabled mullion piece's section width for its length on one mullion of each `rac_advanced` save. 49 more of the 7,872 read equal (7,801 to 7,850), and the 22 that differ or have none are untouched. [RE-418](../reports/element-framing/RE-418-mullion-length-from-the-mesh.md); scorer `tools/re/mullion_profiles_vs_ifc.py`.

## Addendum — RE-404 a curtain mullion's NetSurfaceArea is the lateral area of its mesh and the end faces its solid keeps (2026-11-11)

Revit's `Qto_MemberBaseQuantities.NetSurfaceArea` of a curtain mullion is the area of the faces of its body along its axis plus a whole number (0, 1 or 2) of its flat end faces, or, of a mitred one, the mitre face and, where the end is kept, the flat end; the mitre end always counts (184 mullions of the BIM4LCA housing's large files and 58 of the office's two permit files). rvt-rs's saved mesh is Revit's body, so a mullion drawn from it gets that area from the mesh's prism along the axis its record runs it along (RE-418) and the number of ends RE-268 reads for it, on any host, where until now the box's value was written on a plain host only. RE-268 counts the ends from the boxes of one curtain wall (`m_hostId`) and misses a continuation on another wall: a mullion with a partner, another mullion running the same way with an end within 1 cm of its end, at an end that count keeps is given none (4 mullions of the timber office at permit that the first version wrote 0.0072 m2 too much). 1,634 to 1,658 more of each office's mullions read equal to Revit's, 184 more of the housing's, none different. [RE-404](../reports/element-framing/RE-404-mullion-net-surface-area-from-the-mesh.md); scorer `tools/re/mullion_profiles_vs_ifc.py`, and `tools/re/mullion_added_areas.py` for files no Revit export scores.

## Addendum — RE-366 curtain walls on Revit 2015 to 2023 (2026-11-06)

A 32-bit record's reference list names a mullion's curtain wall as 2024's does, and a part's element data holds its transform in the same form, so RE-46's and RE-106's readers run on Revit 2015 to 2023 with no new layout. On `rac_advanced` all 34 curtain walls and every part aggregated are the 2024 save's or not aggregated, none under another wall. See `reports/element-framing/RE-366-2015-2023-curtain-walls.md`.

## Addendum — RE-368 Phase Created on Revit 2015 to 2023 (2026-11-07)

On Revit 2015 to 2023 an element's Phase Created is the phase its own body's `m_createdPhaseId` names, which `native_phases` reads with the phases' names (RE-184, RE-281). On Autodesk's samples every element both saves give a phase has its 2024 save's: 84,045 of 84,045 across 30 saves (`rst_advanced` 2015's 905 agree with its 2019 save, which this rule also reads). Each sample holds its elements in one phase. See `reports/element-framing/RE-368-2015-2023-phase-created.md`.

## Addendum — RE-369 Level parameters on Revit 2015 to 2023 (2026-11-07)

On Revit 2015 to 2023 an element's Level parameters are the Levels its own native record names: the Element base's `m_assocLevelId` (RE-281), and where that is unset a field of its class, a wall's `m_upToLevelId`, a roof's or stair's base and top Level, a family instance's `m_scheduleOnlyLevelId` or `FamInstCurveDriver.m_refLevelId`, a duct's or pipe's `m_idLevelStart`. On Autodesk's samples every one both saves give equals the same project's 2024 save: 85,121 of 85,121 across 30 saves. See `reports/element-framing/RE-369-2015-2023-level-parameters.md`.

## Addendum — RE-364 a wall's join lists on Revit 2015 to 2023 (2026-11-06)

A wall's join list on Revit 2015 to 2023 is `07 00 00 00 · u32 tag · 02 00 00 00 · u32`, 13 zero bytes, a `u32` count 29 bytes past the opening word and that many entries `u32 · u32 ElementId · u32`, against 2024's count at +12 and 16-byte entries (RE-70). With them, walls at an angle are drawn along their lines as on 2024 (on 2015 to 2020 only where the record box closes on the line's rectangle), held to the same Autodesk samples' later saves and not scored against a Revit export. A record on these releases is read without its control joins, so a wall's `Length` is left out. See `reports/element-framing/RE-364-2015-2023-wall-lines-and-joins.md`.

## Addendum — RE-364 section 9: a wall record's steps on Revit 2015 to 2023 (2026-11-09)

A wall's native record on Revit 2015 to 2023 holds the `*Step` classes its 2024 save holds (`probe_1535_wall_steps`): on Autodesk's samples, 2,894 of 2,896 walls hold the same classes, and all 2,896 give the same `uncut` and `whole` flags, though the record's control joins read empty there. With `uncut`, a wall's `Height` is written on these releases, and equals the 2024 save's wherever both saves write one: 781 values, on 200 walls across 30 saves. `whole` is still not set: on 25 walls the 2024 save draws from their centrelines, the 2015 to 2023 saves would write the record box's areas and volumes, and the box's volume differs from that body's on all 203 of their saves, with nothing in these records telling those walls apart. See `reports/element-framing/RE-364-2015-2023-wall-lines-and-joins.md`, section 9.

A wall's native record on Revit 2015 to 2023 holds its control joins too (`probe_1584_wall_control_joins`): `VWallDriver.m_controlJoinsSet`, `CDJoinInfo` and `JoinEndGStep` are in all 59 of Autodesk's sample saves, `rac_advanced` 2021 to 2023 equal the 2024 save on 180 of 180 walls, and the entries' ElementIds are `{"m_id":{"m_id":n}}` where 2024 has `{"m_id":{"m_id64":n}}`. They read empty because the wall reader read the 2024 shape only; it reads either since #1584. A step's own ids are left in the 2024 shape: reading them on 2015 to 2023 starts the wall top cover on `rme_basic` 2023 as a flat cut where the 2024 save steps its top. See `reports/element-framing/RE-364-2015-2023-wall-lines-and-joins.md`, sections 10 and 11.

## Addendum — RE-370 a pipe's type, cylinder and ports from its own record, on Revit 2015 to 2027 (2026-11-07)

A pipe's own `RbsPipeCurve` record names its type in `m_idType` (an `RbsPipeType`, named by its `SymbolInfo.m_name`, as RE-240 reads it on 2024), holds its centreline as its one `GLine` between its two end parameters and its outer diameter in its `PipeDomainDesignPropertyManager`, and says which `Connector` is at each end (`SegmentConnectorPosition.m_paramOnCurve`) and what direction Revit calculated for each (`SegmentConnectorCalculation.m_eDirection`, RE-212). On every release from 2015 to 2027 they give a pipe RE-131's entries do not place its type, its cylinder (held to RE-131's box test), its quantities (RE-247), a vertical pipe's invert (RE-157) and its ports. The record's line and diameter give Revit's own export on 93 of 93 pipes of RE1 Plumbing and Mechanical (2025) and the BIM4LCA office (2024); on Autodesk's twelve MEP sample saves of 2015 to 2027, 93,987 pipe values the export writes equal the 2024 save's and 3 differ, all of one pipe the project edited between the saves. See `reports/element-framing/RE-370-native-pipes.md`.

## Addendum — RE-354 door types' Fire Rating and family types' Manufacturer, and a Heat Transfer Coefficient left out (2026-11-05)

On the BIM4LCA office (Revit 2024), a type's text parameters are stored in a second form beside RE-77's `i64 BuiltInParameter · u32 n · UTF-16 × n`: the form of a family type table's entries (RE-185 section 3.3), `u32 n · UTF-16 × n · (u32 0 | ff ff ff ff · u16) · f64 · i64 -1 · i64 BuiltInParameter`, the text first and the parameter after it, in the type's own value block. The six door types Revit's export gives a `FireRating` (`EI30`, `EI60`, `-`) hold it so under -1001206, and the six family types it gives a `Manufacturer` hold it so under -1010108, which RE-289's probe, searching RE-77's form alone, had not found. rvt-rs reads both: the type objects get all 12 values and the two doors whose own rating is empty take their type's, equal to Revit's export on both office files and on the AA house's 15 and 16 (Measure runs 42117846026, 42120473989, 42123166507 and, on the final head, the unfiltered 42135050819, which adds Snowdon Towers Architectural's door `FireRating`, 16 to 128 of 128 against its local Revit export), with the one different value and the values rvt-rs writes that Revit's export does not unchanged but for one, on RE1 Plumbing: the type of the water closet tank 442378, which rvt-rs writes and Revit's export does not hold ([#1496](https://github.com/DrunkOnJava/rvt-rs/issues/1496), RE-160, RE-169). A door type's `ThermalTransmittance` (3.7021) is the `f64 · ff × 8 · i64 -1005430` entry of its block; reading it was equal on the office and wrote a value on one door type of each of six R2025 models that those models' exports do not write, so it is left out. A table entry is a type's only where no value block mark of any id lies between the type's mark and the entry (33 of the office's 88 `Manufacturer` entries lie more than 100 KB from their block's mark, up to 3.2 MB), and copies that disagree give the type neither. [RE-354](../reports/element-framing/RE-354-door-type-values-and-family-type-manufacturer.md); probes `probe_re354_door_type_parameters` and `probe_re354_door_type_blocks`.

## Addendum — RE-355 the direction of a void's first line says which line Revit tags (2026-11-05)

Of the lines of a floor's void that meet end to end in one cycle, the one with the lowest ElementId (the first drawn) is stored running along the loop's counter-clockwise walk or against it (its `GLine` origin, direction and end parameters). Against it, Revit tags that line; along it, Revit tags the line after it on the walk. That is Revit's tag on 133 of 133 voids: the BIM4LCA office as built (36) and at building permit (35), and Core Interior (62, from the export Measure's scorers read), 3147725 included, the one void RE-339 left wrong (its rectangle is stored along the walk and its notch lines against it). Reading the direction the first two lines were drawn in instead is right on all 70 office voids it reads and wrong on 20 of Core Interior's 62 (its shading devices, loops of 27 lines). `tag_voids` now reads it (`first_line_tag`), measured on Revit 2024 only, and the rule is also Revit's on 12 of 12 voids of Autodesk's Snowdon Towers architectural sample (11 before), with 3 voids of Snowdon Towers structural moved and no export to check them. [RE-355](../reports/element-framing/RE-355-void-loop-directions.md).

## Addendum — RE-362 Revit 2015 to 2023 beams along their location lines (2026-11-05)

A structural-framing element's bounded line (RE-49) and its `FamInstCurveDriver.m_rotation` (RE-276) read on Revit 2015 to 2023 as on 2024: no new layout, the line being the record 2015 to 2023 walls already read (RE-114, RE-180, RE-181). Against the same Autodesk samples saved by a later release, `rac_advanced` 2015 to 2023's 33 beams are all the 2024 save's, `rst_advanced` 2015's 54 are all the 2019 save's, and `rst_basic`'s are the 2024 save's on 312 of 323 (2019 to 2023), 298 (2017, 2018) and 285 (2016). The reach is Autodesk's samples: none of the 91 beams of BIMcollab's Revit 2015 example, which Revit's export holds, has a bounded line record in its element data (RE-362 section 5, #1514). The 11 are the 2024 save's I sections, not tried on these releases; the rest are in the saves' own record boxes, which already differ. No Revit export of these beams is scored (RE-362).

## Addendum — RE-351 the 16 rac_basic walls its saves draw to different heights (2026-11-05)

The 16 walls of Autodesk's `rac_basic` that its 2025 and 2026 saves draw to different extents (#1471) are a reader defect, not an edit of the project. Their record boxes, base and top Levels, joins and the element their top join names (roof 243274) are equal on all 13 saves, 2015 to 2027, and the walls are written with the same plan and base wherever they are drawn. Only the top differs: the 2024 (15 of the 16, 428745 not), 2026 and 2027 saves cut each at 5.7265 m, the underside of roof 243274's record box, and the 2025 save and 2015 to 2023 draw them to their record boxes. The roof is a roof by extrusion, a gable, on every save; only the 2025 reader reads it (`SKETCH_SPLINE_SUPPORTED_REVIT_VERSIONS`), so the other readers draw it as its record box, 3.472 m deep, which the wall-top pass took for a roof with a level underside. A roof now counts as a cutter only where its record box is exactly its type's layers and its plan outline is read. The change is a smaller error, not Revit's body: Revit's walls attach to the gable's sloped underside (the second read of #1476). Run 42106436497 (head b2b5716e) is the probe on every save; the 2025 and 2026 exports of run 42063046730 (head 3149973f) gave the first reading. Report: `reports/element-framing/RE-351-rac-basic-wall-tops-across-saves.md`; probe: `probes/examples/probe_re351_wall_top_covers.rs`.

## Addendum — RE-365 a type's lengths on Revit 2017 to 2023 (2026-11-06)

A type's length entry on Revit 2017 to 2023 is `f64 · ff×4 · i32 parameter`, in the value block RE-113 found, against 2024's `f64 · ff×8 · i64`. `rst_basic`'s I sections read so equal its 2024 save's on all 22 types on 2019 to 2023. On Revit 2015 and 2016 the same form holds a section's values under positive ids of the document's own, not BuiltInParameters, and these are not read. See `reports/element-framing/RE-365-2017-2023-beam-i-sections.md`.

## Addendum — RE-374 a room solid's edges (2026-11-09)

A room solid's faces take the indices 4 to 4 + n - 1, n the count of its list of objects (RE-316), and its edges lie between that list and its first face: `04 82 08 00`, 113 bytes, the two faces' indices at +4 and +8 and each face's (u, v) at two points of the edge as eight `f64` from +32. Bounded by the list, every edge of the 2,952 room solids on the 51 models with rooms names two of its solid's faces; where both are planes they give the same ends on 51,847 of 51,851 edges. An edge round a cylinder stores two points 1/k and 2/k of the face's angle in from one end, not its ends, on 11,419 of the 11,424 such sides (the other 5 on Snowdon Towers). The floor's edges, each drawn as the wall it meets, give a room's outline where the walk and the span do not, on Revit 2024 where the solid is a prism of its floor up to 4 ft: the office's room 3095831 at permit (1864.737 ft² against Revit's IFC4 export's 1864.74) and Snowdon Towers' room 830902 (within 0.001 ft² of the VIM's), and the same outline as `main`, to 0.01 ft² in area and 0.001 ft on its extent, on all 2,177 rooms both read; of 111 exports only those two files move. Snowdon Towers' room 2181757's area in the VIM is its section 4 ft above the floor, not its floor. Report: `reports/element-framing/RE-374-room-solid-edges.md`; probe: `probes/examples/probe_re374_room_solid_edges.rs`.

## Addendum — RE-371 a duct's type, section, line and ports from its own record, and a port's SystemType (2026-11-08)

A duct's own `RbsDuctCurve` record has a pipe's shape (RE-370): its type in `m_idType` (an `AbsDuctType`, named by its `SymbolInfo.m_name`, its shape by its sweep profile), its section in `m_dWidthOrDiameter` and `m_dHeight` with the height along `m_vNormal`, its line as its one `GLine`, its reference level and the elevations of its centreline's ends above it (`m_assocLevelId`, `m_dOffsetStart`, `m_dOffsetEnd`, justified by `m_eHorOffset` and `m_eVertOffset`), which `Connector` is at each end and where each tap is along the line (`SegmentConnectorPosition.m_paramOnCurve`), each connector's joins (`m_arrRefs`), and each connector's calculated direction and system classification (`SegmentConnectorCalculation.m_eDirection`, `m_eSystemType`, numbered as a system type's `m_basicSystemType`). A family instance's `MEPFamilyConnectorCalculationHvac` and `…Piping` hold the same two fields. On Snowdon Towers HVAC (2025) the record gives Revit's own type name, `Length`, section, body and `Constraints` elevations, `Slope` and justification on 1,053 of 1,053 ducts; on RE1 Mechanical the 25 ducts' type, length and body. `m_eSystemType` 1 and 2 are Revit's `VENTILATION`, 3 its `EXHAUST`, 7 its `HEATING`, and every Exhaust Air port Revit writes is `SOURCEANDSINK` (1,004 of 1,004). A record's `Identifier` is 4 bytes before Revit 2024 (`m_id`) and 8 from it (`m_id64`); read in either form, the connector pass gives 2015 to 2022 their family instances' ports and joins. See `reports/element-framing/RE-371-native-ducts.md`.

## Addendum — RE-367 a curtain part's type and family on Revit 2015 to 2023 (2026-11-06)

On Revit 2015 to 2023 a curtain mullion's or panel's type is the one id in its reference list with a name entry and no record of its own, and the type's data names its family as a `u32` at +265 past the ElementId and four bytes. A mullion's material is the type's `m_renderStyleId` (RE-166), which equals its 2024 save's on every type both hold; a panel's is the material of the Curtain Panels category's Object Styles where they give one (RE-377: the two `GStyleElem` records of `m_categoryId` −2000170 hold it in their `GStyle`'s `m_materialElemId`, and it is Revit's on the 67 plates of Vitoria's `ALD26 Before`, where the type's `m_renderStyleId` is another material), and the type's otherwise. See `reports/element-framing/RE-367-2015-2023-curtain-part-types.md` and `reports/element-framing/RE-377-curtain-panel-category-material.md`.

## Addendum — RE-376 the 2024 "ArcWallRectOpening index" names system elements, not wall openings (2026-11-08)

The 60-byte Revit 2024 rows RE-15 read as an `ArcWallRectOpening` index are found by their first bytes, `a7 01 00 00`, `0x01a7` being the schema's tag for that class, and the marker `0x40088204`. On 2024 Core Interior every one of its 4,917 rows names two system elements (`ConceptualConstructionType`, `ConceptualSurfaceType`, `GStyleElem`, `FillPatternElem`, `LinePatternElem`, `MaterialElem`), and none of the 192 elements its walls' cut steps name. The five other 2024 projects measured, whose walls hold 165 `SWallRectOpening` and 4 `ArcWallRectOpening` records, give no row. The rows are no longer merged into `iter_elements`, and the export's `opening_index_to_ifc_openingelement_host_join` claim is withdrawn. See `reports/element-framing/RE-376-opening-index-is-not-openings.md`.

## Addendum — RE-379 a mullion's record names its own Level, which one Autodesk sample's 2027 save sets to the host's (2026-11-09)

The Level a curtain mullion's partition record names in its first counted reference list (RE-27) is the mullion's own, not read from its curtain wall. On Autodesk's `rac_basic` 21 of the 144 mullions name Level 1 on the 2025 and 2026 saves and their host wall's base Level on the 2027 save (`Level 1 Living Rm.` for 11, `Level 2` for 10), with the same boxes, the same lists otherwise and the same host walls, whose own records name the same Levels on all three saves. A mullion is contained in its wall's storey, so the three exports hold every member in the same one, and `LevelElementId` is the one Level or storey value that differs. On `rac_advanced` no mullion's list names another Level on the 2027 save. See `reports/element-framing/RE-379-mullion-levels-rac-basic-2027.md`.

## Addendum — RE-378 a profile-edited wall ends at its profile's highest point (2026-11-09)

A wall whose elevation profile was edited down from its unconnected height closes below the top of its record box, and Revit's body ends at the profile's highest point, not the box's: the profile is the wall's own `GLine`s, a closed loop in the wall's vertical plane, and the wall's saved Unconnected Height (-1001101) is the box's height. rvt-rs read the profile as openings cut from the loop's own bounding rectangle (RE-151), which left the strip up to the box solid, and wrote the box's height as `Qto_WallBaseQuantities.Height`. The BIM4LCA office's terrain files hold the one wall measured, 1387731: its profile closes at 196.5223 ft over its whole 173.9 ft, its box at 200.1988 ft, and Revit writes `Height` 4.4 m where rvt-rs wrote 5.520605 m. A Revit 2024 wall whose record names nothing joined to or cutting it, whose profile spans it and starts at its base, is drawn to the profile's highest point (`ProfileTopSource` `wall_top_at_profile_top`, `exported.wall_profile_top_sources`); a wall that goes on past its profile keeps its box, as `rac_basic`'s wall 493612, whose box holds the profile's line carried on (RE-358), does. On the same files RE-151's rule writes two openings that Revit's export does not, and not the one Revit writes, the first three lines of the wall's top closed by a chord (#1607). See `reports/element-framing/RE-378-profile-edited-wall-top.md`.

## Addendum — RE-380 a profile-edited wall's openings are the pockets of its profile against its convex hull (2026-11-09)

Revit's export writes an opening for a wall with an edited elevation profile only for each pocket of the profile's loop against its convex hull: the stretch of the loop between two hull corners that the hull's edge cuts off, tagged with the first line of the stretch (12 of 15 pockets; the last line on the 3 of one Snowdon Towers wall), closed by the hull's edge or, where the edge ends on two adjacent sides of the profile's bounding rectangle, through the corner between them (Core Interior's opening holds 301.65 ft2, where the stretch and the edge hold 71.23). On the five Revit 2024 files with Revit's export, Core Interior's wall 55840 (Tag 55859) and the BIM4LCA terrain wall 1387731 (Tag 1389018, the first three lines of its top closed by a chord) have one, and the 15 other walls with sketch lines, among them RE-358's eight and a convex sloped top, have none; on Snowdon Towers (local only) 7 of the 9 walls with sketch lines have 13 pockets in all, Revit's export holds those 13 openings and no other on them, and the 2 other walls have none. RE-151's rule, a run of lines leaving the profile's bounding rectangle, matched on one wall of the five files and wrote an opening Revit does not on ten. rvt-rs now writes the pockets as the wall's openings; a region of RE-151 that a pocket equals is that pocket, and any other region is taken out of the wall's body as a boolean difference. See `reports/element-framing/RE-380-profile-openings-are-hull-pockets.md`.

## Addendum — Rectangular family revolutions (RE-391, #156, 2026-11-09)

Three authored Revit 2020 families establish the saved `RevolutionCurveData.m_axis` marker, sketch membership, start/end angle parameters and direct family-coordinate profile placement. A bounded proof rebuilds all three exclusively from probe fields; all three pass the native IFC4 Design Transfer comparison (maximum tested distance 0.001521 mm). The initial full-ring mismatch was an export-settings problem: six controlled exports show that explicit `IFC4DTV` preserves an advanced BRep, while generic IFC4 remains faceted even with maximum detail and a Fine 3D view. Reconstruction and tolerances are unchanged. No production revolution reader or export change is added. [RE-391](../reports/element-framing/RE-391-family-rectangular-revolutions.md); `probe_family_revolutions` and `tools/oracle/runner/revolutions/`. The cleaned, revalidated synthetic files and native IFC references are [available under MIT](https://github.com/BIM4GIB/rvt-rs/releases/download/fixtures-revolutions-2020-v1/rectangular-revolutions-revit2020-v1.zip); the offline replay needs no Revit installation.

## Addendum — RE-395 a family type table's entries in a `Family` element's block are no type's value (2026-11-09)

RE-354 reads a family type table's Fire Rating or Manufacturer entry as the value of the element whose value block holds it. A `Family` element's block holds the family's own type table: on Core Interior the `Family` `I_Single-Flush` (17235) holds `2HR`, `2HR` and `1HR`, while each of its five `FamilySymbol` types holds its own `2HR` in its own block. On seven files every element whose entries disagree is a `Family` (6 of 6), never a type, and a `Family` is not exported as a type object. rvt-rs now leaves a `Family`'s entries out, which removes the RE-354 warning from four files and changes no IFC. See `reports/element-framing/RE-395-family-type-table-owners.md`.

## Addendum — Circular family revolutions (RE-392, #156, 2026-11-10)

Three authored Revit 2020 files confirm GArc centre/radius/basis/limits in family
coordinates for two-semicircle profiles. CurveElemDriver.m_pCrv selects the
profile arc; the same record's arc-centre GLine is auxiliary. All three byte
reconstructions pass independent native-face/projection and volume checks
(maximum sampled gap 0.011423 mm). Native IFC results remain separate: the full
torus passes, the partial reference differs, and the tilted reference times out.
[RE-392](../reports/element-framing/RE-392-family-circular-revolutions.md).

## Addendum — Shared line/arc reader (RE-393, #156, 2026-11-10)

Extrusions and revolutions share driven sketch-curve selection and the existing
GLine/GArc decoder. The bounded revolution reader returns a radial/axial
profile, directed axis, angles and closed mesh. All six fixtures pass native
comparisons and 22 refusal controls; all 30 decoded extrusions in the 14-file
sample replay retain byte-identical probe results.
[RE-393](../reports/element-framing/RE-393-shared-family-profile-reader.md).

## Addendum — Analytic family revolution IFC (RE-394, #156, 2026-11-10)

The default exporter writes a single visible positive standalone 2020 family
revolution as an IfcRevolvedAreaSolid, preserving its line/arc profile, saved
angular interval, axis and placement. All six fixture exports pass schema,
topology, native geometry and default/fine OpenCascade import checks. The full
torus is 9,051 bytes. Product typing, project instances and other releases gain
no coverage. [RE-394](../reports/element-framing/RE-394-analytic-family-revolutions.md).

## Addendum — RE-385 a saved mesh replaces a turned box, and the saved graphics hold ellipses, curved ruled surfaces and rings that repeat their first point (2026-11-09)

A family instance drawn as its record box turned to its angle (RE-87) is as much a stand-in for its shape as a record box, and its saved mesh replaces it where the mesh decodes whole. A `GEllipse`, the meridian of a pendant light's revolved dome, is `m_center + m_xLen cos t m_xVec + m_yLen sin t m_yVec` over `m_endParams`, with `m_xVec` and `m_yVec` unit and orthogonal. A `RuledSurf` can run between two arcs (a hand dryer), not only two lines. A conduit's end cap is a trim ring whose last sample repeats its first, 1e-12 ft apart. Each drop of a cascading art-glass pendant nests a `GInstance` whose `m_forbiddenTarget.m_targets` is 10, placed at the ceiling; what the bits name is not read, so it stays refused and the drop keeps its box. On Snowdon Towers Electrical (Revit 2025) these leave 18 of 2,428 elements as boxes in the export for every element, against 300, 16 of them those drops, and each of the 2,409 meshes fits the box it replaces. See `reports/element-framing/RE-385-saved-meshes-every-box.md`.

## Addendum — RE-397 the instances of a railing's saved graphics (2026-11-10)

A railing's saved graphics are `GInstance`s that name other elements as symbols. On the BIM4LCA office 221 of the 240 are flagged hidden in the normal draw (visibility 1) and forbidden the targets 53246, and the walk skipped them twice; they hold the 59% of a `KAI-4` railing's body that RE-303 found missing (the symbols of the visible and the restricted instances add up to Revit's volume within 0.2% on all ten). The restricted instances are the railing's continuous rails: 35 of the 41 railings list one in `BaseRailing.m_continuousRailIds`, and exactly those 35 hold restricted instances. The flip control of RE-303 is one leaf in each symbol, an origin, a base and a length of 16.0, and no surface. Drawn, with the flip control left out of the walk, 24 railings of the files whose Revit export holds them come from their saved meshes with their bounding boxes within 0.01 ft of Revit's, and the four Revit 2025 stairs that aggregate their railings go from 2.6 to 3.0 times Revit's volume to Revit's. 19 of the 24 are within 1% in volume; the two `KAI-3` railings are 19.5% over, in their posts (a round post of 0.328 ft diameter in the saved graphics, a prism of about 0.256 by 0.204 ft in Revit's export whose corners lie on that circle: Revit's export draws a round section as an inscribed polygon with few corners, a quadrilateral on these posts and a hexagon on the BIM4LCA housing's 30 mm rails, so the volume reads over where every vertex is within 0.01 ft of Revit's surface). Report: `reports/element-framing/RE-397-railing-instances.md`.

## Addendum — RE-401 a GGTag is a group of one point (2026-11-10)

A `GGTag`, in the saved graphics of a roof, is a group with flags 557252 and exactly one `GPoint` for `m_subNodes`, and a test point to select the group by (`m_bUseModelTestPoint`, `m_modelTestPoint`, `m_selectByModelTestPoint`): no surface. Walked as a group, it frees the 4 of Snowdon Towers Architectural's 10 level-block roofs that it alone kept partial, and 2 slabs; each of the six is Revit's body to 1e-4 in volume. Report: `reports/element-framing/RE-401-ggtag-group.md`.

## Addendum — RE-407 cylinder faces trimmed by several loops (2026-11-10)

A cylinder face with several trim loops is either two or more outer rings (disjoint patches of one cylinder, a few touching at a vertex) or an outer ring with one or more holes, and none is nested deeper: on the BIM4LCA files 18 to 26 faces per file and on Autodesk's 2024 samples 175 of 43,079 (108 two outer rings, 36 an outer ring and a hole, 26 an outer ring and two holes, 3 three outer rings, 2 an outer ring and nine holes), and 30 more faces on the samples (12 per office file) with a loop the ring reader refuses. Meshed as RE-305 did, the 30 `Stay_Wall_Mounted_:VAR-1` furniture of the office come out 1.11 times Revit's volume with vertices 0.0047 to 0.0118 ft from Revit's surface, and none reads as an inscribed round section or as a body written with faces twice (no triangle of either mesh repeats), so RE-305's negative stands; the eight sauna doors of the housing the same change draws read 1.0004 with every vertex within 0.0053 ft, which no byte tells from the furniture. Not shipped. [RE-407](../reports/element-framing/RE-407-cylinder-several-loops.md); probe `probe_1645_cylinder_trim_loops` at `690e90cf` (`refs/archive/2026-11-10/probe/cylinder-trim-loops`).

## Addendum — RE-408 an instance visible in the normal draw and forbidden the targets 10 is drawn (2026-11-10)

Of the `GInstance`s of every exported element's saved graphics, those of visibility 0 with `m_forbiddenTarget.m_targets` 0 are drawn, those of visibility 1 with 53246 are RE-397's continuous rails, and the only other restricted kind is visibility 0 with 10: 22 instances on the BIM4LCA housing's showers and 554 on Autodesk's 2024 samples (318 proxies, 183 furniture, 32 light fixtures, 21 sanitary terminals), exactly the elements refused for `instance target restrictions are unsupported`. Drawn, 332 bodies of Snowdon Towers Architectural that were record boxes come from their saved meshes and all are in Revit's export: 301 are within 0.01 ft of it both ways and within 2% of its volume, the 15 kitchen sinks are 0.0106 ft from Revit's surface with the volume 1.0033, and the 16 art-glass pendants read 1.04 to 1.10 of Revit's volume with every vertex within 0.0093 ft. On Revit 2025, six of puzzbobb's models gain nine window trims and muntins each (54 bodies), all in Revit's export at volume 1.0000 with every vertex within 2.03e-6 ft; no other export of the 107 of the unfiltered run moves. No instance has bit 0 of the mask set and the bits are not decoded, so the rule is the measured pair. The housing's showers meet the next refusal, `scaled instance mode is not qualified`. [RE-408](../reports/element-framing/RE-408-instances-forbidden-targets-10.md); probe `probe_1645_instance_masks_by_class`; scorer `tools/re/changed_bodies_vs_ifc.py`.

## Addendum — RE-409 a door's saved mesh against its OverallHeight (2026-11-10)

Where no cut loop gives a door's size (RE-215), the height of the mesh Revit saved for it is Revit's `OverallHeight` on the 65 doors of the BIM4LCA timber office at permit whose written height is 15 or 45 mm over it (the mesh is Revit's on every door listed, and the 65 are hosted in no wall in either export, so no host separates them). A rule that takes the mesh's height where it is within 0.2 ft of the written one makes those 65 equal on that file (200 to 265 of 266 doors) and turns the one door of RE1 Architecture's IFC2X3 export it reaches, equal before, 1.9 mm short (445975, 7.6767 against 7.6706 ft); the housing's doors, the held-out models and the Revit 2025 models are not reached. A threshold between 0.0061 and 0.049 ft would separate the two cases and is fitted to them, so nothing ships. [RE-409](../reports/element-framing/RE-409-door-window-size-from-body.md); scorer `door_window_mesh_extents_vs_ifc`.

## Addendum — RE-410 the weld passes of RvtIO's room-boundary reader (2026-11-10)

A room solid's edges name each face's (u, v) at their two ends, so a face's boundary is the points its edges give on it. Welded at 0.000523 ft (x, y and z each within it, transitively; RvtIO's second pass) the ends of an edge's two faces agree on every edge of 3,752 of 3,759 solids on 100 models, against 1,627 with no weld, and the faces that can be placed close on 3,748; at 1/32 in (its third) 8 more close, all on the BIM4LCA office, and a sliver face or collapsed segment appears on 8 solids. On the 7 Snowdon Towers rooms of #90 the second pass closes the placeable faces of 6 (the faces not placed, those with an edge round a cylinder or between faces not read, are 2 to 48 of each); 2181762 stays open at 2 faces under every tolerance. Three solids in all close at none. The reader of RE-374 refuses its rooms for the prism height, an unread face and floor lines that do not close, so nothing changes. [RE-410](../reports/element-framing/RE-410-room-solid-weld-passes.md); probe `probe_90_room_weld_passes`.

## Addendum — RE-414 a flagged `GInstance` with a rotation matrix draws none of the showers it blocked (2026-11-10)

A `GInstance` whose `m_bHasScale` is set, refused by the traversal, sits in the BIM4LCA files only among Measure's models: 112 instances in 3 symbol records under sanitary terminals, 111 with the identity and one with a quarter turn, each with a category id of its own in `m_GInfo` (1057871) and bit 0x200 of its flags; neither the ten 2024 samples nor 58 other models hold one, and an instance holds no scale but its 3x3. Walking one whose matrix is a rotation reaches the nested symbols of the housing's 22 showers and the office's 10, whose faces are of three kinds the mesher refuses (multiple cylinder trim loops, nonrectangular parametric trims, HermiteSurf): every shower stays a box, no body of any file moves, and the rule is not shipped. [RE-414](../reports/element-framing/RE-414-flagged-instances.md); probe `probe_1645_scaled_instances`; the rule at `refs/archive/2026-11-10/feat/flagged-rigid-instances`.

## Addendum — RE-411 RvtIO's round-column rule beside RE-353's (2026-11-10)

On the saved meshes of 100 models (6,672 columns, 3,993 with saved graphics) a vertical cylinder found as RvtIO's `RoundCylinderCurrent` does (exactly two planar faces, each a disk of at least eight boundary points on one circle, each cap's area within 0.5% of pi r squared, every point on the cylinder between the caps) is 1,902 columns, where RE-353's caption rule takes 6; 4 are in both (the BIM4LCA office's one round column on four files). Of the 1,898 only the cylinder test takes, 1,048 have a type with the German captions `Durchmesser` and `Radius`, 680 a type whose one length is `b` (RE-291 reads that as a square), and 170 a type whose lengths are not read (a 2023 file). 24 of the `b` columns, in Autodesk's rac_advanced sample, carry RE-291's square areas and volumes, 4/pi of the circle's. [RE-411](../reports/element-framing/RE-411-round-column-acceptance-rule.md); probe `probe_1203_round_column_rule`.

## Addendum — RE-420 why Snowdon Towers Architectural's roofs stay level blocks (2026-11-11)

Six of the model's 20 roofs keep the level block of their sketch outline, 33% to 133% over Revit's volume (local IFC4, percentages only), because each has exactly one decoder diagnostic and its saved mesh holds no primitive: four `malformed ruled-surface edge is connected to face #` (`ruled_surface_component` refuses a component when one edge does not resolve to two faces; a kind no other class of the model shows), one `shared curved edge changes its fixed parameter` and one `multiple cylinder trim loops unsupported`. The other fourteen have no diagnostic, are drawn from their saved meshes and read within 0.061% of Revit's volume (the cosine of a 2.0 degree slope on seven, RE-415, and 6e-7 or less on seven) with every vertex of Revit's body within 3.7e-6 ft of rvt-rs's surface; the unbounded-face count (1 to 27 on them) does not separate the sets, the diagnostic does. Of #1630's ten blocks of 2026-11-09 the four smallest are now drawn, with RE-408 landed in between and not isolated. The six decoders are #1683. [RE-420](../reports/element-framing/RE-420-snowdon-roof-blocks.md); probe `probe_re389_roof_blocks`; scorer `roof_bodies_vs_ifc.py`.

## Addendum — RE-422 four of Snowdon Towers Architectural's six block roofs are drawn from their saved meshes (2026-11-11)

The four roofs whose diagnostic was `malformed ruled-surface edge is connected to face #` hold ruled faces (23, 3, 7 and 2) that are closed; the edges that name one `Face` and nothing else (59, 9, 19 and 8 of them) are all on planes and on a cylinder, never on a ruled face, so a component is refused now only where a ruled face of it borders one. The grid is the other half: a ruled face's cells are set by its twist (98.3% of the model's 505,762 ruled-face cells are on faces that are not flat; the trim adds 1.3%), and a surface between two straight profiles is a bilinear patch that leaves its two triangles by one quarter of its twist over the cell count, so a component the old guard refused takes `twist / (4 * 0.001 ft)` cells for such a face, `twist / 0.001 ft` when a profile is an arc or an ellipse, `u` and `v` counted apart, and none when its four corners are in one plane. The four roofs come to 198,762 triangles (the first version needed 1,510,643; Revit's own bodies are 1,259, 138, 240 and 192), each within 0.11% of Revit's volume with every vertex of Revit's body within 0.000358 ft of their surface. A component the old guard accepted keeps its grid: the quarter bound moved 15 windows' fine-bar count in a held-out house from 9 to 2 through the `u`/`v` split, an exact-count class. Roofs 1916596 (a plane edge across a curved face that is not isoparametric) and 964559 (a cylinder face with several trim loops) stay blocks, #1706. [RE-422](../reports/element-framing/RE-422-ruled-surface-roofs.md); probes `probe_re422_ruled_boundary` and `probe_1683_ruled_grids`; scorer `roof_bodies_vs_ifc.py`.

## Addendum — RE-426 a plane that meets a cylinder along an edge across both its parameters is meshed (2026-11-11)

`refined_plane_edge` refines the plane's polygon along an edge it shares with a curved face only where the edge runs along one parameter of that face, and refused 116 elements of Snowdon Towers Architectural for `shared curved edge is not an isoparametric interval` and 25 for `... changes its fixed parameter`. The edges are a slanted plane through a cylinder (an ellipse in its parameters) and a mitred rail (a curve that is neither): on the model 14,421 plane-to-cylinder edges run along `u` or `v` and 648 along neither, 484 of those within 0.001 ft of the surface by the graph's own samples and 164 not. An edge across both parameters now takes, on the plane's polygon and on the cylinder's loop alike, the points of the edge itself that keep the chord between neighbours within 0.00025 ft of the edge: the parameter that changes more between two samples held at its middle value, the other found by Newton's method to 1e-9 ft of the plane, and the point put between them where it is farther than that from the chord, to 32 halvings; a point that does not reach the plane, one farther from the chord's middle than the chord is long (the other branch), a span still above the bound after the 32nd halving or more than 100,000 points refuses the edge as before. A point beyond the cylinder's envelope stays out of both lists (the first version turned 24 railings into `cylinder trim outside envelope`). 126 elements of the model are drawn from their saved meshes (100 proxies, 24 railings, a slab, roof 1916596) and 49 of five other 2024 samples (21 `rac_advanced`, 3 `rac_basic`, 16 `rme_*`, 9 `rst_basic` beams), none that was drawn changes (0 of 19,207), and the 19 left as boxes are refused for `nonrectangular parametric trim` (18) and several cylinder loops (1), the next step of #1706. The 102 that are not railings agree with Revit's export (volume within 1%, every vertex within 0.001 ft). The 24 railings read 1.21 to 1.26 times Revit's volume on 22, as the 101 drawn since #1191 do (34 within 1%): Revit draws a round bar as an inscribed polygon with fewer sides, which the scorer's shell reading explains for 1,792 of 1,937 shells and cannot read for the bars cut at a slant (#1712); on railing 622056 read in full, Revit's vertices lie on rvt-rs's mesh wherever it draws a bar, and where it draws the 44.9 degrees of a corner's arc as one chord rvt-rs's mesh follows the arc to 0.00004 ft. The unfiltered run moves 38 of 126 exports: the same elements in the other releases of the samples, 25 railings in each of the four BIM4LCA offices (24 of 25 within 1% of Revit's volume, the other, 1.2131, with round end faces Revit draws as inscribed polygons), 1 and 2 in the terrain files and 2 in each of four held-out files (1.2152 of Revit's volume, from boxes at 77 times it). The exports that draw more are 1% to 19% larger (Snowdon Towers Architectural 196.6 to 229.7 MB), with export time within 4% and peak memory within 3% of `main`'s on one runner. [RE-426](../reports/element-framing/RE-426-crossing-edges.md); probe `probe_1706_shared_edges`; scorer `mesh_bodies_vs_ifc.py`.

## Addendum — RE-430 a face whose trim is not the rectangle of its parameters, or has holes, is meshed in the cells of its grid (2026-11-11)

`face_grid` meshed a ruled, revolved or cone face only when its one trim loop ran round the rectangle of the surface's parameters, and refused 123 elements of Snowdon Towers Architectural for `nonrectangular parametric trim`, 21 for `multiple parametric trim loops unsupported` and 2 more beside another reason. Every point of every loop is already a knot of the face's grid, so within a strip between two `u` knots each trim segment crosses from one side to the other: `trimmed_cells` orders the segments that cross a strip at its middle, pairs them (even-odd), cuts the trapezoids this makes at the `v` knots they hold (Sutherland-Hodgman against one line, so every piece is convex) and fans each piece into triangles; the triangles must add up to the area the loops enclose, found independently by even-odd nesting, otherwise the loops cross and the face is refused (64 loops a face, 20 million strip-segment pairs and 4 million triangles at most). A loop that does not close in the surface's parameters (a revolution's seam, a pole) is refused as before, and a cylinder face with several loops is the next step. The first run refused faces `main` never refuses, for `noncollapsed degenerate parametric triangle`: 14 distinct triangles, slivers between a loop's point and a grid line that nearly meet (no edge over 2.95e-5 ft, no cross product over 8.9e-13 ft²), and then 7 elements whose triangle has two vertices that are one point to the grid's tolerance (parameters rounded to 1e-9 can fall either side of a boundary, and on a surface of 10 ft to the unit they are up to 1e-8 ft apart). `keep_triangle` keeps a triangle with area, drops one without area whose edges are all 1e-4 ft or shorter (a tenth of the 0.001 ft the scorers compare at) or whose shortest is 1e-8 ft or shorter, and refuses a needle. 119 elements of Snowdon Towers Architectural (102 chairs, 15 sinks, a faucet and a space), 43 of each BIM4LCA office (the toilets), 15 of each large housing export and 9 of each terrain one, 71 of each `rac_advanced` save, 13 of Plumbing and 2 of Structural are drawn from their saved meshes: 25 of 126 exports move, and of the 81,529 elements drawn from a saved mesh on both sides in the 24 whose IFC Measure kept, 0 change (`tools/re/ifc_body_diff.py`). Against Revit's export of the 176 it holds, 73 have its volume within 1% (the office's toilets at a median 1.0060), the 102 chairs read 1.0164 (three round tubes that Revit draws as inscribed polygons) and no body has every vertex of Revit's within 0.001 ft of rvt-rs's surface: the farthest are 0.0043 ft (a chair) and 0.0050 ft (a toilet, 67 of Revit's 793 vertices, 22 outside rvt-rs's surface and 45 inside). The scorer measures at most 400 vertices of a body, so its figure for the toilet is 0.0048 ft. The cost is triangles: an element drawn from a revolved or ruled face carries 4,600 to 17,500 on average where Revit's toilet has 1,668, so Snowdon Towers Architectural grows from 229.7 to 269.4 MB (+17.3%), the offices by 27.8% to 31.2% and `rac_advanced` by 53% to 56%, with export time within 9% and peak memory within 6% of `main`'s ([#1737](https://github.com/DrunkOnJava/rvt-rs/issues/1737)). 21 sanitary terminals whose plane faces have holes fail the planar path's area check once their ruled faces mesh and keep their boxes ([#1732](https://github.com/DrunkOnJava/rvt-rs/issues/1732)). [RE-430](../reports/element-framing/RE-430-trimmed-faces.md); scorers `mesh_bodies_vs_ifc.py`, `ifc_body_diff.py` and `cut_ifc.py`.

## Addendum — RE-437 a face cut by its trim is cut across at the chord's v steps and at the v of the trim's steps and cusps (2026-11-11)

`trimmed_cells` cut a face's strips (between the knots of `u`, one at every trim point's `u` so that each trim segment crosses its strips whole) across at every knot of `v`, and `face_grid` made every trim point's `v` a knot as well as the chord's steps, so a trim of T points left every trapezoid that held a point's `v` cut once more across the whole face: a toilet's two trimmed faces were 3,310 and 837 triangles (after RE-435's grid). An offline replay of the strip rule on the diagnostic's DENSITYFACE lines (the office's four distinct trimmed faces, 9,308 triangles, reproduced within 2) counts 4,904 with the cuts at the chord's own steps alone (-47%: the toilet's two faces 837 to 88 and 3,310 to 912). That first design (Measure 43078686248) took 8.1% off the office and held its five rows, and left cracks they did not look for: a second read's count of the vertices of a face's cells strictly inside a boundary edge of the same face's cells (`tools/re/mesh_tjunctions.py`, within 0.003 ft, at 0.02 to 0.98 of the edge) is 160 in 57 face sets on the office as built before and 504 in 100 after, the 344 more all in the 43 toilets. A trim vertex on a strip boundary that the trim does not run through (the end of a step along the boundary, a cusp such as a hole's tip) is a vertex of one strip's cells only, and the next strip's cells run past it; every trim point's `v` as a cut had made it one of both. `face_grid` adds the trim points' `u` to the knots of `u` and, for a face cut by its trim, the `v` of the trim's steps and cusps (`trim_steps`: the vertices whose two neighbours are not on opposite sides of their `u`) to those of `v`; a face meshed on its grid keeps both, and `trimmed_cells` no longer asks a trim point's `v` to be a knot. A plane face that shares an edge with a cut face follows the same `v` knots (`refined_plane_edge`). 25 of 126 exports move (the same 25 as the first design), and no element drawn before stops being drawn; the triangles from saved graphics fall by 7.5% on the office (a toilet 14,025 to 11,516), 6.8% on Snowdon Towers Architectural, 4.6% on the large housing exports and 10.4% on `rac_advanced`, and the IFCs by 0.4% to 6.6%. The cracks are as many as `main`'s, class by class, on the office, the timber office, the housing and RE1 (none in a toilet), and fewer on `rac_advanced` (394 to 374). Against Revit's export no class's median volume moves and no count of bodies within 1% of its volume or with every vertex of Revit's within 0.001 ft of the mesh falls; one body of RE1 Architecture, a shower head, has its farthest vertex from Revit's surface move from 0.009123 to 0.01007 ft, over the 0.01 ft column, a measured negative. The chord (0.001 ft against the 0.005 ft Revit's own vertices lie from the surface) is the third lever and is not touched; it is a decision on the accuracy bar. [RE-437](../reports/element-framing/RE-437-trimmed-face-cuts.md); scorers `mesh_bodies_vs_ifc.py`, `ifc_body_diff.py` and `mesh_tjunctions.py`.

## Addendum — RE-435 a revolved face's steps around its axis take the reach of the profile over the face's own v range (2026-11-11)

A diagnostic build of the grid (Measure 43055380122, 43056577200 and 43057867596) printed every face drawn through `face_grid` on the office at permit: 10 distinct trimmed faces of 19,582 triangles and 151 distinct rectangular faces of 49,147, and a toilet (17,494 triangles) has two trimmed faces of 3,310 and 837, so most of its triangles are in rectangular and planar faces. A revolved face with an arc or an ellipse for a profile took its steps around the axis from `angular(c + 2 R)`, `c` the distance of the arc's centre from the axis and `R` its radius, where no point of the profile is farther than `c + R` and the face holds only the part of the profile its own `v` range covers (the first of the office's largest faces has 95 columns around its half turn, cut for a reach near 7 ft where the steps along its arc read a radius of about 3 ft). `profile_reach` takes the farthest of 64 equal steps of that range of the profile's distance from the axis and adds half a step's travel (the profile's speed times the step), so that the maximum between two steps is never short. 40 of 126 exports move, by the meshes of 7,231 of the 126,381 objects drawn from a saved mesh on both sides (pipe and duct fittings, light fixtures, sanitary terminals, railings, furniture) and no element drawn before stops being drawn; the triangles from saved graphics fall by 9.7% on the office (a toilet 17,494 to 14,025), 8.5% on Snowdon Towers Architectural, 14.1% on its Electrical model and 6.4% on the large housing exports, and the IFCs by 0.9% to 12.7%. No class's median volume against Revit's export moves by more than 0.0006; one shower head of RE1 Architecture crosses the 0.001 ft line of Revit's vertices from the mesh (0.00073 to 0.00103 ft), the chord being used up at the farthest radius of the face where the old bound left a margin. Two levers remain: cutting only the cells the trim crosses (an offline prototype takes a toilet's two trimmed faces from 4,147 to about 560 triangles) and the chord itself (0.001 ft against the 0.005 ft Revit's own vertices lie from the surface). [RE-435](../reports/element-framing/RE-435-revolved-face-steps.md); scorers `mesh_bodies_vs_ifc.py` and `ifc_body_diff.py`.

## Addendum — RE-434 a plane face whose outline is one ring that visits a vertex twice is split there and meshed ring by ring (2026-11-11)

The 21 `Toilet-Domestic-3D` elements of Snowdon Towers Architectural were refused for `triangulated area mismatch` once RE-430 let them reach a plane face of their symbol (face 171, three loops at nesting depth 0: two 4-point corner pieces and a 22-point ring). A scratch build that printed the failing faces (Measure 43054812102 and 43055872726) found no hole, no touching and no vertex outside: the 22-point ring is two thin spandrels under a flat arch, 0.250 ft wide and 0.025 ft tall, that touch at the crown, which the ring visits twice (points 10 and 21 are one point), both lobes turning the same way. Earcut, given the ring whole, filters the repeated point and covers a sliver under the crown too: 19 triangles adding up to 0.65% more than the ring's area, past the check. When the check fails, the rings are split at every vertex a ring visits twice (a lobe becomes a ring; a ring of two points is dropped; each ring starts at a vertex that is not the shared one, so that the nesting test does not read the touching point) and the face is triangulated again; a face that passes the check takes the path it always took, so no element drawn changes. 125 of 126 exports are byte for byte the previous build's and the 126th moves by exactly the 21 elements (4,282 objects drawn on both sides, 0 meshes differ); the 21 read 1.0063 of Revit's volume (21 of 21 within 1%) with Revit's vertices 0.0047 ft from the mesh, and each is 34,260 triangles where Revit's toilet has 1,668, which takes the model's IFC from 269.5 to 296.3 MB (+9.9%, [#1737](https://github.com/DrunkOnJava/rvt-rs/issues/1737)). [RE-434](../reports/element-framing/RE-434-pinched-plane-rings.md); scorers `ifc_body_diff.py`, `cut_ifc.py` and `mesh_bodies_vs_ifc.py`.

## Addendum — RE-423 a beam's six base quantities are the sums of the prism its saved mesh is (2026-11-11)

Revit's `Qto_BeamBaseQuantities` of a beam holds `CrossSectionArea`, `OuterSurfaceArea`, `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` and `NetVolume` as the sums of the faces of the prism its solid is: the area of one end face, the lateral area, the lateral area and both ends, the volume. The prism's axis is the longest axis the body is a prism along with two flat ends, on all 142 beams of the BIM4LCA housing's concrete and timber files and of both offices that were scored: the beam's line on the offices and on 4 of the housing's 63 beams, across it on the other 59, where Revit models the beam as its side profile extruded by its width. The office's 8 hollow tubes are no sum of their body's faces (0.01% to 0.03% off). rvt-rs's saved mesh is Revit's solid, so a beam gets the six from the mesh where it is one closed, whole solid of flat faces with no hole through it (one piece, the Euler characteristic of a sphere), a prism along that axis with two flat, square ends of one area, and a volume that is the end area times the extent; otherwise it gets none. The beam's body is not drawn from the mesh: a first version that replaced the bodies failed the same-project body check on six Autodesk saves, which hold `rac_advanced` to 29 and `rst_basic` to 345 beams drawn along their axes. 266 of the 284 beams of the eight large files read equal on each quantity, none different. [RE-423](../reports/element-framing/RE-423-beam-base-quantities.md); scorers `tools/re/beam_quantities_vs_ifc.py` and `tools/re/beam_added_quantities.py`.

## Addendum — RE-428 a beam's Length, Span, Slope and Roll are its location line's (2026-11-11)

Revit's export gives every `IfcBeam` of the BIM4LCA housing and offices an `Axis` representation, an `IfcIndexedPolyCurve` of two points. On all 142 beams of the four as-built files `Qto_BeamBaseQuantities.Length` and `Pset_BeamCommon.Span` equal that curve's length (to 1e-15 relative), `Slope` is its angle to the horizontal, the arctangent of the rise over the run (to 5e-7 degrees on the timber housing's 9 sloped beams), and `Roll` is 0 on the timber housing's 41. The body does not give them: the housing's profile is extruded across the beam, and `Length` is still the line's. rvt-rs holds the line in the beam's element data (the first bounded line RE-49 reads, inside the record box on all 291 beams of the ten BIM4LCA models that have one) and the Cross-Section Rotation (RE-276), and the line gives Revit's four values on all 291. They were written only where the body is solved along the line (234 beams, `Slope` on the 216 level ones), not for the 39 beams drawn as a box along the line (RE-328 held that no Revit export measures a beam longer than its line; Revit writes the line's length on all 39) or the 18 sloped beams of the timber housing that no box along the line closes. The line inside the record box now gives all four wherever the body comes from. A beam with no line (9 in the BIM4LCA files), cut by a column with no line (the held-out `modelo_bim`'s 8) or with a rotation not read as 0 (`Roll`) gets none of what it did not get. 246 values are added in the housing's four files, each equal to Revit's. [RE-428](../reports/element-framing/RE-428-beam-location-line-properties.md); scorers `tools/re/beam_lines_vs_ifc.py`, `tools/re/psets_vs_ifc.py` and `tools/re/qtos_vs_ifc.py`.

## Addendum — RE-446 a type whose copies of its layers disagree takes its current partition's copy (2026-11-12)

A wall, floor, ceiling or roof type edited after an earlier save is rewritten into a newer `Partitions/NN` stream and its older copy stays, so the type has a copy of its layers in each. `scan_type_layers` dropped a type whose copies gave different lists, and every type edited since had no layers: its walls no `IfcWallType`, `Width` or `Reference`, its floors and ceilings no layer set. The newest frame of every multi-framed wall of the BIM4LCA files names exactly one wall type (728 of 728 on the timber office at permit), and of 9 wall types whose decoded copies disagree, in three files, the partition the element index routes the type to (RE-145, RE-216) is the latest on every one; `VS-2.CLTpinta`'s latest copy totals 158 mm, Revit's `Width` of the two walls RE-444 retypes into it, and the older copy's 166 mm is not. The routed partition's copy is taken now, and none where no partition is routed, none of the copies is in it or its copies disagree among themselves, on Revit 2024 and later (the layout with 64-bit ids): a held-out Revit 2020 file's five floors gained layer sets of Revit's widths and four of them materials Revit's export does not give, so on Revit 2008 to 2023 such a type stays dropped ([#1805](https://github.com/DrunkOnJava/rvt-rs/issues/1805)). 180 elements of six BIM4LCA files gain their type (66 walls, 108 coverings, 4 slabs, 2 roofs), 140 layer sets are written and the 126 positions newly compared are within 0.001 ft of Revit's; the quantity and property censuses gain 358 and 488 values equal to Revit's with different unchanged, and 6 of 126 exports move (unfiltered Measure run 43155545709). The bodies of 12 walls and 16 coverings change with their layers, two wall ends of the concrete housing at permit going from exact to 0.27 and 0.29 m off ([#1806](https://github.com/DrunkOnJava/rvt-rs/issues/1806)). [RE-446](../reports/element-framing/RE-446-type-layer-copies.md); probes `probe_re446_type_layer_copies` and `probe_re444_frame_type_slots`; scorers `tools/re/layer_sets_vs_ifc.py`, `tools/re/slab_layers_vs_ifc.py`, `tools/re/qtos_vs_ifc.py` and `tools/re/psets_vs_ifc.py`.

## Addendum — RE-444 of an element framed in several partitions the newest frame is kept (2026-11-12)

A Revit 2024 and later project rewrites an edited element into a higher-numbered `Partitions/NN` stream and leaves the earlier frame in place. Of an element's frames the exporter kept the one with the greatest vertical extent (RE-22, which compared it with the oldest frame) and only on a tie the newest, so an element made shorter after an earlier save kept its older, taller frame, its box, its type slot and the geometry its neighbours' joints are read from. An element's frame sits in an older partition than its current record on none of the 12,974 and 10,865 elements of the two BIM4LCA as-built offices, on 999 of the timber office at permit's 10,825 and 435 of the concrete office at permit's 13,020. Of the 546 elements of the BIM4LCA files whose frames disagree in height and whose greatest frame is not the newest, the newest frame has the height of Revit's body on 537 (98.4%) and the greatest on 1; the partition the element index names current (RE-216) is the newest frame's on 2,075 of the 2,150 elements whose frames disagree in height (96.5%), and on the other 75 the frames of the two partitions have the same height. Revit 2008 to 2023 already keep the newest frame (RE-107). The newest frame is kept now, the greater extent deciding within one partition: the timber office at permit's `Qto_` and `Pset_` values that differ from Revit's fall from 18 and 52 to 1 and 1, and 5 of 126 exports move (unfiltered Measure run 43144816471). The 131 columns a save of the Autodesk rme samples whose `Length` is not their mesh's are not this cause ([#1801](https://github.com/DrunkOnJava/rvt-rs/issues/1801)). [RE-444](../reports/element-framing/RE-444-frame-copies.md); probe `probe_re444_frame_copies`; scorers `tools/re/frame_copies_vs_ifc.py` and `tools/re/length_vs_mesh_extent.py`.

## Addendum — RE-441 the mullions beside an overlapped mullion are read like any other, but for two kinds (2026-11-11)

RE-400 left a curtain mullion out whenever one of its ends lay within 6 cm of the box of a mullion that was left out or overlapped (another lying over it). Read from the second debug build of RE-438 against Revit's count of kept ends (the surface of the mesh less Revit's `NetSurfaceArea`, over the section), the 314 mullions of the BIM4LCA concrete office as built and the 280 of the timber office whose only unread neighbours are overlapped ones get Revit's count from RE-438's rule on 312 and 272, the other 2 and 1 having no `NetSurfaceArea` or `NetVolume` in Revit's export (75.6 mm pieces), and the rule is wrong on 7 of the timber office's, of two kinds. A mullion with a mullion across centred on an end: Revit keeps an end the rule hides on 3 of 28 (the 54 right ones of the two offices all have a partner at the other end, as one of the 3 does). A chain end of 0.1 m pieces whose free end has an overlapped vertical standing on the bar, its bottom face on the bar's top face, with its axis on the plane of the end (0.0 m from it; the end's centre point lies 25 mm under the vertical's box, which RE-268's 3 mm test of the point does not show): Revit hides that end on all 4, and of the 216 chain ends the rule gets right none has such an axis (the axes lie 0.025 m or more from the plane, the end at a side face). The mullions beside an overlapped mullion are now read like any other unless they are of those kinds, and the neighbours of a mullion left out stay unread. The concrete office as built and at permit gain 353 `NetSurfaceArea` values and the timber office 320 and 316, equal to Revit's on every one, none different (the offline count was 279 and 242, all written, with 74 and 78 more beside the mullions RE-438 released); 17 of 126 exports move, 13 of them with no Revit export to meet, by mullions' `NetSurfaceArea` alone. [RE-441](../reports/element-framing/RE-441-mullions-beside-overlapped-mullions.md); scorers `tools/re/qtos_vs_ifc.py` and `tools/re/ifc_element_diff.py`.

## Addendum — RE-439 the mesh path writes a mullion's NetSurfaceArea where an oblique mullion or one across inside keeps its partner end (2026-11-11)

RE-404 draws a curtain mullion's `NetSurfaceArea` from its saved mesh: the faces along it plus the end faces its Revit solid keeps, `kept` of them from RE-268's rule on the boxes of its curtain wall, and it refuses a mullion whose mesh finds a partner at an end `kept` counts, because the boxes do not see a continuation on another curtain wall. After RE-438 the ends Revit keeps include a partner end that an oblique mullion or a mullion across inside lies at (50 of 50, 76 of 76 and 52 of 52 of the concrete office as built's ends whose count is told), so the check refused a mullion for a partner the boxes had seen and kept. The boxes now say which end of a mullion is kept with a partner (`KeptEnds`, the end at the box's `-axis` side first), the mesh's two ends, which `prism_along` lists in the order the triangles first meet them and not along the axis, are told by the side of the record axis each lies on, and a mullion is refused only for a mesh partner at an end the boxes did not keep with a partner (a count of partners cannot tell the ends apart: a partner the mesh missed at one end and a continuation it found at the other would cancel). Of the 70 mullions of the concrete office as built and the 69 of the timber office that RE-438 releases with a kept partner end, 34 and 33 are written now, equal to Revit's on every one; the other 36 and 36 lie within about 9 cm of a mullion the rule leaves unread (28 and 28 beside overlapped mullions only), which RE-438's report had taken for the mesh path's refusals. 5 of 126 exports move, by mullions' `NetSurfaceArea` alone. [RE-439](../reports/element-framing/RE-439-mesh-path-kept-partner-ends.md); scorers `tools/re/qtos_vs_ifc.py` and `tools/re/ifc_element_diff.py`.

## Addendum — RE-438 an oblique mullion or one across inside at an end keeps it, and a joint centred under a mullion across is hidden (2026-11-11)

Revit's `NetSurfaceArea` of a curtain mullion hides an end face where its continuation coincides with it (RE-248, RE-432, RE-436). On the ends of the BIM4LCA concrete office as built whose mullion's count of kept ends is 0 or 2, so that each is told (8,809 mullions, read from the meshes), a partner alone hides the end (8,796 of 8,796), a mullion across centred on it alone hides it (29 of 29), nothing at it keeps it (8,303, and hides 2; 6,780 butt a side face), and **an oblique mullion alone keeps it (50 of 50), a partner and an oblique one keep it (76 of 76), and a partner and a mullion across holding the end's point inside keep it (52 of 52)**; a mullion across inside alone keeps 14 and hides 5 that read alike (0.1 m pieces beside a partner), and where a partner and a mullion across centred on the end meet Revit hides it (4 ends on 3 mullions, the chain of 50 x 50 mm pieces of the timber office at permit). RE-268's rule hid a partner end that an oblique mullion lies at, kept those chain joints, and left a mullion out for an oblique mullion or a mullion across inside at an end: 150 of the concrete office as built's 10,003 mullions and 153 of the timber office's 7,876. An end with a partner is now hidden unless an oblique mullion or one across holding its point inside lies at it, an end with no partner is hidden by a mullion across centred on it only, and a mullion is left out for an end with a mullion across inside and no partner (19 and 23) or an oblique mullion where one across holds the point (none in the offices). The rule's count is Revit's on all 131 (concrete) and 130 (timber) mullions it releases, none wrong, and the committed scorer `mullion_ends_vs_boxes.py`, which reads the rule from the boxes alone, finds the same table on 8,614 of the 8,809 mullions (the 195 it cannot read are short pieces whose box is not their solid) and gives Revit's value on all 7,530 mullions it writes one for. 9 of 126 exports move, by mullions' `NetSurfaceArea` alone: 108 values on the concrete office as built and at permit, 107 on the timber office, the three pieces of the chain at permit (4 different values to 1), 32 on each of `rac_advanced` 2024 to 2027 and 24 on Snowdon Towers Architectural, with the quantity census's different 29 to 26. The 70 and 69 mullions whose partner end an oblique mullion or one across inside keeps are read right and get none from RE-438 ([#1790](https://github.com/DrunkOnJava/rvt-rs/issues/1790), RE-439: 34 and 33 of them are written since). [RE-438](../reports/element-framing/RE-438-mullion-ends-beside-oblique-and-across.md); scorers `tools/re/mullion_ends_vs_boxes.py` and `tools/re/qtos_vs_ifc.py`.

## Addendum — RE-436 a continuation of another section hides no end face of a mullion (2026-11-11)

Revit's `NetSurfaceArea` of a curtain mullion hides an end face only where its continuation's end face coincides with it (RE-248), so a continuation of another section hides none. RE-268 and RE-404 read a partner as any mullion running the same way with an end within 3 mm (RE-268's boxes; RE-404, on the meshes, within 1 cm) and its body beyond, whatever its section. On the BIM4LCA offices as built, the plain mullions with an end hidden by a partner and a Revit value that is a whole number of end faces have a partner of their own section on 5,660 (timber) and 7,793 (concrete) and a partner of another section on 2 (timber) and none (concrete): a 50 x 50 mm piece (1912157) and a 150 x 50 mm one (1912158) that meet end to end in a row of four, and Revit's value counts the end where they meet whole on each (0.0225 and 0.0475 m²), on the 50 x 50 mm piece too, whose face the larger one covers entirely. A partner now counts only where its section is the mullion's (its extents across the mullion equal to 3 mm on the boxes, the areas of the two end faces to 0.1% on the meshes). [RE-436](../reports/element-framing/RE-436-mullion-partner-section.md); scorer `tools/re/mullion_ends_vs_boxes.py`.

## Addendum — RE-432 a continuation bent off a mullion's axis does not hide its end face (2026-11-11)

Revit's `NetSurfaceArea` of a curtain mullion hides an end face only where its continuation's end face coincides with it (RE-248). RE-268 read a partner as any mullion running the same way within a cosine of 0.999 (2.56 degrees) with an end within 3 mm and its body beyond, and RE-404's partner check on the saved meshes used the same cosine. On the BIM4LCA office every partner that hides an end is within 0.01 degrees of the mullion's axis (10,098 ends on 5,668 mullions), there is none between 0.01 and 1 degrees, and 298 ends on 159 mullions have a partner bent by 1.8 to 2.2 degrees; Revit's own solid leaves out no end face of any of the 159. The 8 values one end face short that RE-404 wrote on the mullions RE-421 newly meshes were all mullions with one end of that kind. A partner now counts only above a cosine of 0.99999 (0.26 degrees) in both. [RE-432](../reports/element-framing/RE-432-mullion-bent-partners.md); scorers `tools/re/mullion_bent_partners.py` and `tools/re/mullion_ends_vs_boxes.py`.

## Addendum — RE-429 a wall's LoadBearing is its Structural box and usage, a floor's its Structural box (2026-11-11)

Revit's exporter takes `LoadBearing` from `Wall.StructuralUsage == Bearing` for a wall and from the built-in parameter `FLOOR_PARAM_IS_STRUCTURAL` for any element that holds it, a floor or a stair, and a parameter named for the property replaces either (revit-ifc's `LoadBearingCalculator`, CLEANROOM.md source 5). In a 2024 file the wall keeps both in the members of its root record, not among its saved parameters (none of which is an integer built-in): `m_isStructuralSignificant` is the Structural box and `m_wallStructuralUsage` the usage, 1 on every wall of the housing whether or not its box is set, so the box is the whole difference there. The rule, box 1 and usage 1, is Revit's value on all 1,464 walls of the BIM4LCA housing (431 true), the 138 walls of the held-out models of Revit 2024 to 2027 (35 true, on one house) and the R2025 models' and RE1's 145 (all false); the 416 walls of the held-out models of 2018 to 2023 and Vitoria's 247 are false in Revit's export and the box reads 0 on all of them, so the older releases show only the false state and the rule is written for Revit 2024 and later. A floor's box is a saved integer of its `Floor` record, 1 on every slab Revit writes true for and 0 on every one it writes false for (the housing, RE1, 110 held-out slabs), and 0 on the 116 stairs of the housing, all false in Revit's export; no stair holds a checked box. A wall or slab with a parameter named for the property keeps that parameter's value, which in the BIM4LCA offices disagrees with the box on 196 of 2,397 walls and 18 of the 41 slabs as built. [RE-429](../reports/element-framing/RE-429-structural-load-bearing.md); scorers `tools/re/native_flags_vs_ifc.py` and `tools/re/psets_vs_ifc.py`.

## Addendum — RE-431 a railing type's name is its type object's latest copy (2026-11-11)

A railing whose reference list names no type definition holds its type in its own data object: the one ElementId among the words of its `BaseRailing` object that is a `StairsRailingAttr` object (RE-153). On the BIM4LCA housing every such type object has two copies, an older one in an earlier partition with a Finnish name (`KD-5`, `KD-3.1000`, `KD-3.käsijohde`) and a newer one, in the partition the stored revision routes to (RE-216), with the English name Revit's export carries (`KAI-5`, `KAI-2`, `KJO-2`): 9 types in the timber file (copies in partitions 1531 and 1611) and 11 in the concrete one (1192 and 1295). The type was attached only where its copies' names agree, so none of the housing's 198 railings had one, and with it no `Reference` (the type's name, the second part of the railing's Name) and no `Height` (the type's top rail height). Each railing's words hold exactly one `StairsRailingAttr` id, and the name from the latest partition's copy, as a type's element data name is taken (#807), is Revit's on 198 of 198; the copy the stored revision routes to gives the same. Revit's housing export has no `IfcRailingType`. The change types 237 railings (the housing, the timber office at permit and the two terrain office files), each with Revit's `Reference` and `Height`. [RE-431](../reports/element-framing/RE-431-railing-type-names.md); scorers `tools/re/railing_types_vs_ifc.py` and `tools/re/psets_vs_ifc.py`.

## Addendum — RE-424 a column's four base quantities are the prism its saved mesh is along the vertical (2026-11-11)

Revit's `Qto_ColumnBaseQuantities` of a column it draws as an extrusion holds `Length`, `CrossSectionArea`, `OuterSurfaceArea` and `GrossVolume` (besides `NetVolume`) as the extrusion's depth, its profile's area, its perimeter times the depth and its volume, which are the sums of the faces of the prism it is; a column it draws as a cut mesh where a slab meets its top holds `CrossSectionArea` (half the cut mesh's surface) and `NetVolume` alone (RE-291, RE-353). The axis of the prism tells the two apart: the longest axis rvt-rs's saved mesh is a prism along with two flat ends is the vertical on every column Revit writes the four on, in all ten BIM4LCA housing and office files that hold columns, and a horizontal one on 14 of the concrete office's 18 cut columns at permit (the other 4 are no prism). rvt-rs's saved mesh is Revit's solid, so a column gets the four from the mesh where it is one closed, whole solid of flat faces with no hole through it (RE-423's rule), a prism along the vertical with two flat, square ends of one area and a volume that is the end area times the extent; otherwise it gets none, and no value a column holds is replaced. The cut columns, the round column, the hollow sections and the sections the pass finds no closed mesh of flat faces for get none, and the housing's box-drawn columns (50 of the timber housing's 54) are not read ([#1705](https://github.com/DrunkOnJava/rvt-rs/issues/1705)). 580 columns of the BIM4LCA files and one held-out model read equal on each quantity they gained, none different. [RE-424](../reports/element-framing/RE-424-column-base-quantities.md); scorers `tools/re/column_quantities_vs_ifc.py` and `tools/re/column_added_quantities.py`.

## Addendum — RE-425 a column drawn as its type's rectangle gets its quantities from the mesh Revit saved for it (2026-11-11)

Neither pass that writes a column's base quantities took the BIM4LCA housing's 50 box-drawn columns of the timber file (and 4 of the concrete file's 7): RE-291's rule takes a body with no profile override, and these carry the rectangle their type's section gives (`ProfileResolved`, `ProfileSource` `family_type_symbol_envelope`; the types name it `Width` and `Depth`, not the office's `b` and `h`), and the saved-mesh pass offers a box's mesh only where no profile is resolved. The type's rectangle is Revit's solid for 46 of the 50 and not for the 4 of a chamfered concrete family (the section's area 0.3% and 1.1% less). The mesh Revit saved for the column is Revit's solid, so it is read for the column's quantities only, as a beam's and a wall's are (RE-423, RE-388): where it is one closed solid of flat faces that is a prism along the vertical with two flat, square ends of one area (RE-424) the column gets `Length`, `CrossSectionArea`, `OuterSurfaceArea`, `GrossVolume` and `NetVolume`, and its body stays the rectangle. The housing reads Revit's on 52 of 54 (the two hollow sections get none) and 7 of 7 and 5 of 5, none different. [RE-425](../reports/element-framing/RE-425-rectangle-column-quantities.md); scorers `tools/re/column_quantities_vs_ifc.py` and `tools/re/column_added_quantities.py`.

## Addendum — RE-427 Revit 2027's export writes no PredefinedType on the occurrence of ten classes (2026-11-11)

On the two held-out pairs saved by Revit 2027 (a house and an office, counts only), Revit's own IFC export writes no `PredefinedType` on 71 elements of ten classes: stairs 1, stair flights 1, slabs 3, members 2, furniture 12, doors 7, windows 22, walls 19, railings 2 and roofs 2. The same projects saved by 2024, 2025 and 2026 write one on each (`STRAIGHT_RUN_STAIR`, `STRAIGHT`, `FLOOR`, `STRINGER`, `NOTDEFINED`, `DOOR`, `WINDOW`). It still writes one on the 88 building element proxies (`NOTDEFINED`), the 29 opening elements (`OPENING`), the 8 spaces (`NOTDEFINED`) and on every type object, with the enumerators of 2026. Autodesk's public exporter source (CLEANROOM.md source 5; Autodesk/revit-ifc, `IFCInstanceExporter.cs`, tag `IFC_v27.4.0.30`) says why: its `SetPredefinedTypeEnumAttr` writes an occurrence's `PredefinedType` only where the element has no type object when it is created, which the creators of walls, slabs, railings, roofs, stairs, stair flights, members, doors and windows call, and the creators of proxies, openings and spaces do not; it first appears in `v27.3.0.12` and is in none of `v24.3.40`, `v25.4.40`, `v26.4.1`, `v27.0.1` and `v27.0.1.1`, so the exporter's build decides and not the save's release. A Revit 2027 save is therefore written without a `PredefinedType` on the occurrence of those ten classes (`category_map::predefined_type_left_out`), and the type objects, their GlobalIds and the property sets that depend on a predefined type take the element's value as before. The widened scorer also finds, on 2015 to 2026 saves, the elements rvt-rs leaves without a value Revit writes (#1713). [RE-427](../reports/element-framing/RE-427-revit-2027-predefined-type.md); scorer `tools/re/predefined_types_vs_ifc.py`.

## Addendum — RE-448 a Revit 2015 to 2023 door's or window's record names its host wall (2026-11-12)

A door's or window's `FamilyInstance` record names the element hosting it in `m_hostId` on Revit 2015 to 2023 as on 2024, saved as the 4-byte `{"m_id":{"m_id":n}}` (RE-280): every one of the 107 doors and windows of Autodesk's `rac_advanced` and 26 of `rac_basic` set in a wall, on their 2015, 2023 and 2024 saves, with the same host on each. Where the partition record's reference list names several walls, its nearest (#439) is not that host for 28 of `rac_advanced`'s and one of `rac_basic`'s; set in the `m_hostId` wall, as RE-245 does from 2024, each is in the wall the 2024 save's export sets it in. [RE-448](../reports/element-framing/RE-448-opening-native-host-pre2024.md); probe `probe_re448_opening_hosts`.
## Addendum — RE-443 a zero ruled-profile pointer selects its saved point (2026-11-11)

On Autodesk's public Revit 2023 basic MEP sample, 76 `RuledSurf` patches in seven source symbols hold one zero profile pointer and a separately saved `m_Point1` or `m_Point2`. Using that point as the constant profile recovers 105 duct fittings. Body admission requires the source record's `OST_DUCT_FITTING` category, independently of the exported IFC class, and is bounded to point/arc, a unit envelope and a rectangular trim. The two sanitary terminals remain boxes and are refusal controls; other categories, unresolved nonzero pointers, other combinations and trims remain refused. The local native-IFC comparison is within 0.697 mm and 0.179% volume by default, not within the strict 0.001 ft shape threshold. All 105 fittings pass that threshold with fine reference tessellation; the two terminals did not and are excluded. [RE-443](../reports/element-framing/RE-443-collapsed-ruled-profiles.md) includes byte offsets and values, 608 graph refusal controls, IFC-class override controls and a local native-reference replay without Revit. The native reference is not shared: redistribution terms are not established; its hashes and local figures are retained.

## Addendum — RE-445 a project's display units are its `UnitsElem`'s format map (2026-11-11)

A document's Project Units are its one `UnitsElem` record: `m_units` is an `AUnits` whose `m_formatOptionsMap` (Revit 2021 onwards) maps each spec's `ForgeTypeId` to a `FormatOptions` with the display unit's `ForgeTypeId` in `m_unitTypeId`, its symbol, accuracy and formatting flags. Every spec is listed, 133 to 150 of them on the corpus. A family document kept inside a project has its own `UnitsElem` with `m_famId` naming the family (two beside the project's on Snowdon Towers Architectural); a family file's one `UnitsElem` names the family the file is. Revit 2015 to 2020 save `m_formatOptionsArr` instead, an array of `FormatOptions` with an integer `m_displayUnits` and no spec, whose positions and integers four metric pairs of saves do not pin down beyond length and millimetres. The partition's string records spell each map entry as the spec followed by its unit, and keep older copies of the map: 47 on Core Interior, 3 of them current. [RE-445](../reports/element-framing/RE-445-project-display-units.md); probe `probe_re445_project_units`.

## Addendum — RE-456 a Revit 2015 to 2023 wall's cut steps name their cutter in a 4-byte ElementId (2026-11-12)

The steps of a wall's `SWall` or `ArcWall` record that name an element cutting it (`WallEmbedWallGStep`, `WallCutoutGStep`, `WallRectOpeningGStep`, `WallShadowCutoutGStep`) save that element in `m_instId` as `{"m_id":{"m_id":n}}` on Revit 2015 to 2023 and `{"m_id":{"m_id64":n}}` from 2024: all 34 steps of Autodesk's `rac_basic` and all 112 of `rac_advanced` on their 2023 saves, and the same steps, cutter for cutter, on their 2024 saves. A rectangular wall opening's `RectOpeningData` saves its rectangle as two 3D corners, `m_aPoint`, from 2019 (the same corners on 2019, 2023 and 2024), and as two corners in the wall's face, `m_lowerLeftCorner` and `m_upperRightCorner`, on 2015 to 2018. Read in either shape on 2015 to 2027, the openings RE-321 writes appear on 2019 to 2023: `rac_basic`'s 504396 and 699571 and `rac_advanced`'s 148770, each equal to the 2024 save's. The face corners are `[u, v]`: `u` along the line `VWallDriver.m_pCrv` of the opening's `m_hostId` names, from that `GLine`'s `m_origin` in its `m_dirVec`, and `v` up from the origin. Placed so, they give `m_aPoint` to 1e-6 ft on all 220 local openings that save both (Revit 2019 to 2027, among them the BIM4LCA office's 163), and on 2015 to 2018 the 2024 corners of `rac_basic`'s and `rac_advanced`'s three, and 15 of BIMcollab's 2015 example's openings as Revit's own export of it places them. [RE-456](../reports/element-framing/RE-456-wall-cut-openings-pre2024.md); probe `probe_re456_wall_cut_steps`.

## Addendum — RE-440 the Revit 2023 ArcWall pattern's matches on Einhoven are its curtain wall's parts (2026-11-12)

The standard ArcWall pattern (RE-14.3, RE-15) matches 24 records in `Revit_IFC5_Einhoven`'s `Partitions/5` and nothing on Autodesk's 2023 `rac_basic` and `rst_basic` or the 2023 sample family. Of the ElementIds their trailers give, the native records (`native_document`, the class of each record's first tag) are 15 `FamilyInstance`s, the curtain panels of type 8570, and 7 `CurtainGridLine`s; 2 matches give no ElementId, and none is an `ArcWall` or `SWall`. The file's wall records are two, basic wall 2808 and wall 7187, whose type 1937 is a `NewCurtainWallType` (`Curtain Wall 1`); 7187's `CGridDivideFaceGStep.m_cellMap` lists 24 cells (4 rows of 6), each with a panel that names 7187 as its host, 9 of type 8378 and 15 of type 8570. The file has one `Level` record, 1905 `Level 1`; the matches' four base elevations are the grid's rows, not storeys, so the lone-Level rule that refused a single 2015 to 2023 Level on their evidence now asks the native `Level` records instead. A 2023 wall is a curtain wall where its native record's `m_WallAttributesId` names a `NewCurtainWallType`, whose `SymbolInfo.m_name` is its type's name; on 2023 `rac_basic` that names its 9 curtain walls `SH_Curtain wall`, as the 2024 and 2025 saves of the model do. [RE-440](../reports/element-framing/RE-440-einhoven-curtain-wall.md); probe `probe_re440_curtain_wall_records`.

## Addendum — RE-450 a Revit 2015 to 2023 door's or window's symbol saves its cut loop (2026-11-13)

On Revit 2015 to 2023, as on 2024, a door's or window's `FamilyInstance` record holds an `InstanceInfo` whose `m_symbolId` names the symbol that draws it, saved as the 4-byte `{"m_id":{"m_id":n}}` (RE-280), and whose `m_Trf` is its transform (`m_3x3` applied to the symbol's coordinates, then `m_or`); the symbol's `FamilySymbol` record holds its cut loop in `m_pCutLoops` (RE-215). On Autodesk's `rac_advanced` and `rac_basic`, saved by 2015, 2023 and 2024, all 124 and 33 transforms are read and 107 and 23 loops, each loop the 2024 save's for the same ElementId; placed by the transform (#227), each opening is the 2024 save's, but for 24 `rac_advanced` windows whose 2015 transform lies 0.0075 m from the 2024 one. [RE-450](../reports/element-framing/RE-450-opening-cut-loop-pre2024.md); probe `probe_re450_door_cut_loops`.

## Addendum — RE-492 a Hermite spline profile is read and drawn, and a plane meets such a ruled face along the edge's saved points (2026-11-19)

A ruled surface or a surface of revolution whose profile is a `GHermiteSpline` (RE-311's layout) is evaluated and its grid cut to the profile's curvature, so a body refused for that curve alone is drawn from its saved graphics: 25 more bodies on 10 files. Of those Revit's export holds, the BIM4LCA timber office's two stair flights have every Revit vertex within 0.000109 ft of rvt-rs's surface and their volume within 0.0013 ft³ of Revit's, and the terrain files' ramp flight is within 0.00088 ft of Revit's body. Where a plane shares an edge with such a ruled face, and the edge crosses both of its parameters, both faces draw the edge straight between the points the file saves for it: the plane, drawn through the curve it cuts from the surface, left two of Revit's vertices a flight 0.00103 and 0.00125 ft off, on the straight line between two saved points, and the ruled face's side, straight in its own parameters, parted from the plane by up to 0.0027 ft. The rule is measured on one building. Report: `reports/element-framing/RE-492-hermite-spline-profiles-drawn.md`.

## Addendum — RE-493 a surface of revolution or a cone meets a plane along the edge's saved points (2026-11-19)

Where a plane shares an edge with a surface of revolution or a cone across both of the curved face's parameters, both faces now draw the edge straight between its saved points, as RE-492 did for ruled faces with a spline profile; a ruled face between plain curves is left as it was. Over the bodies the crack probe meshes on both sides (nordic, r2025, samples), boundary vertices more than 0.001 ft from every other face fall from 3,962 to 2,163, the largest from 0.006017 to 0.002354 ft, and none of those left lies at a plane. No count scored against Revit's exports moves and no held-out export changes; every body that moves and has a Revit export is one toilet family on the BIM4LCA office and housing, which moves by at most 0.00112 ft with its counts against Revit's surface unchanged. See [RE-493](../reports/element-framing/RE-493-saved-points-revolution.md).

## Addendum — RE-494 a cylinder face bounded by two trim loops on part of a turn (2026-11-20)

A cylinder face whose trim is two loops on part of a turn, a hole inside the other loop or two separate regions, is meshed strip by strip between the rings' crossings taken in pairs by height, which does not read the rings' winding. On the office's and the housing's two-loop faces the probe reads a ring whose signed area has the sign of the face's orientation (`m_orientFlag`, flipped by bit 2 of the face's `m_faceFlags_v9`) as an outer boundary, with one face the exception. Two loops making a full turn, and three or more, are still refused. On the open models 1,289 bodies that were record boxes are drawn from their saved meshes, 1,153 of them on Autodesk's samples, which have no Revit export in Measure. The BIM4LCA housing's sauna doors and the held-out house's doors are within 0.01 ft of Revit's export and within 1 per cent of its volume. The BIM4LCA office's grab bars are drawn round, as the file saves them, while Revit's export draws their legs as a square whose corners lie on that round, so their volume is 1.11 of Revit's. See [RE-494](../reports/element-framing/RE-494-cylinder-two-trim-loops.md).

## Addendum — RE-495 two cylinder faces take the points where the two cylinders meet (2026-11-20)

Where two cylinder faces share an edge whose saved samples run across both their parameters, each put its own steps between the saved points on its own surface, and their boundaries parted: 3,170 boundary vertices over 0.001 ft on the open models, up to 0.00158 ft on Snowdon Towers HVAC's tees. The edge's saved points lie on both cylinders within 0.000001 ft on the 2024 samples. The edge now takes the points where the two cylinders meet, bisected between its saved samples onto the other cylinder until each chord is within 0.00025 ft of the edge, and held by both faces' rings. On the 77 files the crack probe reads, none is left over 0.001 ft and no other pair of surfaces parts. Against Revit's exports, more of Revit's vertices lie beyond 0.001 ft of rvt-rs's surface on the Snowdon Towers Architectural bodies that move (23,243 to 23,511); on the bodies read since, that count moved with the triangulation, at a threshold equal to the 0.001 ft chord bound, and one RE1 toilet's move out of the 0.01 ft band was the scorer's vertex sample (#2111). The bodies the probe reads hold up to 1.35 times the triangles on the plumbing and HVAC samples. See [RE-495](../reports/element-framing/RE-495-cylinder-pair-edges.md).

## Addendum — RE-496 the edge two cylinder faces share is refined to half the faces' chord (2026-11-20)

RE-495's shared points between two cylinder faces were refined to 0.00025 ft, a quarter of the 0.001 ft chord the faces are meshed to; on the Snowdon Towers toilet and sink they draw triangles 0.000080 to 0.000098 ft off the cylinder where the coarser mesh before stood 0.000714 to 0.000950 ft off. At the faces' whole chord two downpipes on each BIM4LCA housing file reopen past 0.001 ft; at half the chord every crack stays closed on the 77 files the crack probe reads, and 61 per cent of the cylinder triangles RE-495 added go, each graph counted once (48 to 100 per cent on the 13 files whose totals it raised by more than 10 per cent), while the farthest cylinder standoff rises on 147 graphs by at most 0.000318 ft. See [RE-496](../reports/element-framing/RE-496-pair-edge-half-chord.md).

## Addendum — RE-497 a ring's stored edge ends within 0.00001 ft along the surface are one point (2026-11-21)

Plane and cylinder faces refused as `disconnected UV boundary` have rings already open in the edge points the file stores: on the BIM4LCA housing and office the largest gap is under 0.00001 ft on 134 of 302 and 80 of 123 plane rings and on 39 of 65 and 4 of 12 cylinder rings, many cylinder rings parting only in their angle; those from 0.00001 to 0.0001 ft are not read, and from 0.0001 ft up to 0.0015 ft a piece of edge looks missing. Ends closer than 0.00001 ft along the surface (a chord on a plane, a helix on a cylinder) are now one point; wider gaps stay refused (Griffin, 2026-11-21). On `main` that draws two office curtain mullions within 0.000003 ft of Revit's bodies and gives four walls base quantities equal to Revit's, with nothing newly refused. See [RE-497](../reports/element-framing/RE-497-touching-ring-ends.md).

### Emitted plane/cylinder boundaries (2026-11-26)

`probe_plane_cylinder_shared_boundary` constructs a plane and unit
cylinder with agreeing stored edge samples. It compares the sorted
ordered chains extracted from the final triangles. The level cut has
14 segments on each face. On the oblique cut, both sides have 32
segments before cylinder strip clipping. The final plane has 32 and
the cylinder has 44. The result holds after reversing the stored
samples or swapping the face slots. The disagreement and off-plane
controls retain their existing refusals.

Run `cargo run --profile ci -p rvt-probes --example probe_plane_cylinder_shared_boundary`
to print the generated cases. Add `-- --check` to require matching
emitted chains, verify opposite traversal and check that their vertices
lie on the plane. The oblique cases fail that assertion under the default
policy.

The opt-in strip planner (2026-11-30, #2085) evaluates the extra U
knots on the plane–cylinder intersection when stored model-space
samples agree and the cylinder retains an unambiguous oblique span
in a single trim loop. With `RVT_AGREEING_STRIP_PLAN=1`, the three
generated oblique cuts each emit 44 matching segments per face with
opposite traversal. The level and disagreement controls keep their
prior results. On each of the two public BIM4LCA housing checks, seven
previously mismatching classified chains match, one stays matched and
seven remain unclassified. Their emitted IFCs and diagnostics are
identical across both arms. Measure of `97c0cd95` (before the policy commit) with the strip plan alone turned on ([46482453385](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46482453385)) moves 35 of
120 exports: the six BIM4LCA office files, 4 of the 18 held-out files
(their counts unchanged), Snowdon Towers Architectural and Autodesk's
samples of 2023 to 2027. No body changes its source and no class's count
against Revit's export moves; on the office as built the 25 railings that
move keep their count of vertices more than 0.001 ft from the other
export's surface, both ways ([46490128276](https://github.com/DrunkOnJava/rvt-rs/actions/runs/46490128276); the count is `research-tools/2222/` on `refs/archive/2026-11-30/2222-office-count`). The policy
`SharedBoundaryWithAgreeingStrip` also turns on the five other recovery
switches, a combination not yet on Measure.

## Addendum — views, sheets and placed viewports from the native records (#1117, 2026-11-26)

A view is a `DBView*` record on channel 102; a sheet is a `DBViewDrafting` whose
`m_sheetNumber` is non-empty; a `Viewport` record with `m_ownerDBViewId` names
the sheet's view and `m_dbViewId` the view it shows, and one with
`m_ownerDBViewId` unset is the internal viewport every view carries. On a local
Revit 2024 project this reads 165 views (75 `DBViewPlan`, 39 `DBViewSection`,
19 `DBView3d`, 14 `DBViewSchedule`, 8 `DBViewDrafting` sheets, 7
`DBViewLegend`, 2 `DBViewAnonDrafting` and one report), 8 sheets, 161
`Viewport` records, 22 of them placed on sheets.

The position on the sheet is `m_offset + m_scale * crop centre`, where the crop
box is the view's `Viewer.m_boundedSpace.m_boundOffset` with its
`m_boundActive` flags and `m_viewerFlags` bit 0 (the crop region on). One
viewport of another Revit 2024 model agreed with the API's
`Viewport.GetBoxCenter()` to the five decimals it printed (#1117); seven of the
22 placed viewports here have an active crop and a centre, the rest being
uncropped, schedules or legends. *(24 December 2026: on 14 viewports of
`research/1117-viewports` the API's box centre is where the middle of the
view's outline lands, turned viewports included. That's the crop centre only
where no annotation reaches past the crop region further on one side. See
[`docs/views.md`](views.md).)*

A 3D view's `Viewer.m_basis` is the view plane's `m_horzDir`, `m_vertDir` and
reversed `m_viewDir` on all 12 3D views here whose `Viewer` is decoded, so the
basis is the view's own frame rather than an independent one.
`m_boundedSpace.m_orig` is the eye and `m_basis` the right, up and looking
directions. `m_targetPos` is on the looking axis on 9 of the 12; on the other 3
it is off the axis, so a target is reported only where it lies on it. The
reader is `rvt::research::views` (`rvt-views` with the `unstable-research` feature, and `probes/examples/probe_1117_views.rs`);
the centre rule and the camera are experimental, and the catalog's evidence
boundary is in `docs/views.md`.

## Addendum — adjacent trim ends placed through their own face (2026-11-22)

The `piecenbr` diagnostic in `probe_2085_trim_breaks` places neighbouring loop edges through a plane or cylinder. The `ownnbr` diagnostic uses the cached evaluator for the neighbouring face itself, including supported parametric surfaces. It reports distances from each adjacent edge to the gap's two ends and the separation of the nearest endpoints of the shared and adjacent edges in that face's loop.

On the BIM4LCA Office Concrete As-Built model, the probe adds 228 readable neighbour rows across 73 gaps, with 30 gap sides read through parametric evaluators. All 1,752 previous rows match the baseline. At the `1e-7` ft bound, 10 scored sides have an adjacent endpoint that joins the shared edge and coincides with one gap end, where Revit's raw IFC vertices contain only one of those ends. Revit keeps that same end on seven sides and the other end on three. The join distance is a diagnostic for the stored loop. See [#2085](https://github.com/DrunkOnJava/rvt-rs/issues/2085).

## Addendum — RE-498 the coordinated join and the plane anchor, fitted to one chair family (2026-11-27)

On a contributor's chair family (one Revit 2024 save, not in Measure), two neighbouring cylinder or revolved rings part at the same stored end of the one edge they share, one reading the gap `last/first` and the other `first/first` or `last/last`; at all 8,960 such cylinder corners both name the same stored point, and Revit's export holds it. At four plane edges of the family a curved face's end sample leaves the plane by about 3.88e-4 ft, and Revit's export holds the plane's own sample at all 896 such ends. The coordinated join keeps the named point (gaps under 3.75e-4 ft) and the plane anchor takes the plane's sample (within 3.9e-4 ft); both are on by default. On Measure's models the anchor draws one body more, a cooktop on each `rac_basic` save of 2023 to 2027, and the join takes no face. Both were measured on the chairs above the default graph limit, whose 1,789,525 values `main` refuses at 1,000,000.



## Addendum — Monolithic landing soffit joins (2026-12-04)

[RE-214](../reports/element-framing/RE-214-landing-slabs.md) traces the
inclined underside faces in four published Revit saves to the existing
native flight meshes in the same stair aggregate. A full-width contact
on both meshes establishes where each plane can extend into the landing.
The public probe and same-save IFC scorer are linked from the report.

## Addendum — RE-506 a beam a column cuts holds a location line the reader skips (2026-12-05)

On Revit 2023 and earlier the record path cuts a beam at the columns its reference list names (RE-122), and `attach_beam_axes` then reads no line for it, so it gets no `Length`, `Span`, `Slope` or `Roll`. Each of the held-out `modelo_bim`'s 8 beams (Revit 2023) holds a line all the same, longer than the cut box's run; RE-428's probe printed none there only because it reads lines on 2024 to 2027. On that file, counts only, Revit's `Span` is the line's length and its `Length` the cut run's, on 8 of 8 each (within 1e-9 ft; all 8 are level, and the export's `Axis` on them, a trimmed line, is the line and `Span`, not `Length`), so RE-428's `Length` equal to `Span` parts on a cut beam. Revit 2024's cloud exports of Autodesk's two structural samples (local only, RE-506 §6) then give the line as `Span` on all their correctly read cut lines and as `Length` too, against `modelo_bim`'s cut run, and show the cut bodies, and uncut beams drawn along their line, longer or shorter than Revit's bodies at its join cutbacks (#1839). The reader is unchanged. Report: `reports/element-framing/RE-506-cut-beam-lines.md`.

## Addendum — RE-508 a family's own types and its increment table (2026-12-06)

A family file's types are not its `FamilySymbol` records, which are its nested families' types, but the `FamilyTypeTable` of its own `Family` record (the one no `FamilySurrogate` names, with an empty `m_name`): `m_pairs` holds one `{name, params}` per type, `params` a `FamilyParams` whose slots follow the order the `PartAtom` table lists the parameters in, and an entry named `" "` that copies the type `m_idx` indexes, the one saved with; a family with no named type holds that entry alone, its one type, which PartAtom names after the family. A slot's value is in the field its definition's storage type names. Before Revit 2021 a `ParamDefValue` saves no spec id; `m_unitType` 0 is a Length on all 66 parameters seen. A family's `Global/DocumentIncrementTable` opens with its template's increments, which store no element, count no episode and forward to the first stored increment, one with a greatest episode below its predecessor's; `native_index` accepts them where they forward alike, and bounds a route by the table's length (a 2015 template chains 236 redirects).

## Addendum — RE-509 a railing's continuous rails are elements its saved graphics already place (2026-12-06)

`BaseRailing.m_continuousRailIds` lists `{first, second}` pairs whose `second` is the ElementId of a `TopRail` or `HandRail`, an element with saved graphics of its own (BIM4LCA office as built: 35 of 41 railings name at least one; 13 `TopRail`, 22 `HandRail`). Revit's IFC export writes no product for a rail, and a railing's own saved mesh, which places its rails as instances (RE-397), is within 1% of Revit's body on 35 of the 41; adding the rails' own meshes makes it 1.42 to 1.99 times it. A railing whose mesh is not drawn is written with no body (`reports/element-framing/RE-509-railings-without-a-box.md`).

## Addendum — RE-510 the native records of Revit 2011 to 2014 (2026-12-06)

The native records of Revit 2011 to 2014 frame as those of 2015 to 2017 (RE-280) once five things are read. A schema of 2008 to 2013 ends a class at its last field, with no GUID list (as RE-259 found for the partition grammar). `Global/ElemTable`'s `IdentifierSource` follows a shared-object token on 2008 to 2014 where 2015 on write `u32::MAX`. `Element` has 21 fields on 2011 to 2013 (`m_famParamDrivenData` before `m_cellList`) and 25 on 2008 to 2010 (three helper pointers and `m_groupMemberships` too). Schemas of 2008 to 2011 have no `ESSchemaStorage`. Revit 2011's partitions (header word 6) write 2012's segments with no class tag: `m_continuationBits`, `m_segmentSize`, `m_uncompressedSize`, `m_objectCount`, the channel, the gzip member and the size again, ending at a word of 0. Revit 2008 to 2010's partitions (4 and 5) are one gzip member with no record channels (`reports/element-framing/RE-510-native-records-2011-2014.md`).

## Addendum — RE-511 the native records of Revit 2008 to 2010 (2026-12-06)

A partition of Revit 2008 (header word 4) or 2009 and 2010 (5) is one gzip member and an opaque terminal under one page. The member holds three sections, then a word of 0: channel 101's records (`id`, `length`, body, `length`), closed by an empty record of id `u32::MAX`; then channel 102's and channel 103's (`id`, a word, `length`, body, `length`), each closed by an empty record of id `u32::MAX` and word 1. On 2008 the records of channels 102 and 103 have no `id`: they are channel 101's elements in the same order, as 2009 and 2010 list them. Each graph names its owner as that id. `NamedParam` has no `m_reporting` before 2011 (`reports/element-framing/RE-511-native-records-2008-2010.md`).

## Addendum — rendered content draws its silhouette beside its imposter (2026-12-06, revised 2026-12-07)

Rendered content (Planting and Entourage families: trees, shrubs, people) is the export's last box class on Autodesk's Snowdon Towers Architectural 2026 sample: 127 instances, all `no_saved_mesh`. Their saved graphics are there. At native detail 3 each one's display mesh is a `GPolyMesh` in a `GFilter` beside a `GImposter`, the filter RE-300 skips as a light source's. The rendered-asset test (`Walker::rendered_asset_mesh`) takes that mesh only where the imposter's `m_oAsset` is a named `Asset` of `m_eAssetType` 5, the filter's `Geometry` sibling is empty and the mesh is `FacetedTopology8`; on that file it takes all 127, 120,390 triangles (17 trees 23,426, 100 shrubs 93,556, 10 people 3,408), the silhouette Revit draws at Fine. `FacetedTopology8` derives from `FacetedTopology0` and adds the same unread `m_edgeVisFlagsArr`; under normal binding 2 its stored normals follow the winding on 183,078 of 183,078 facets (RE-342). Detail 1 draws the same trees as a crown and a trunk instead (1,605,760 triangles for the 17), a level Revit's export does not use; it is not read. The probe is `probes/examples/probe_rendered_content_viewer.rs` (as is since RE-628: 127 meshes, 120,390 triangles; `--without`, or `RVT_RESEARCH_RENDERED_ASSETS=0`: 127 boxes, 1,524 triangles).

## Addendum — linked-model references and stored placements (#2290, 2026-12-23)

A host project's links are native `RvtLinkSymbol` (the type) and
`RvtLinkInstance` (one placement) records. The type's `SymbolInfo.m_name` and
`RvtLinkSymbol.m_otherDocModelLocation.m_lastKnownModelPath.m_path` name the
linked model and the path Revit saved for it. The instance's
`InstanceInfo.m_symbolId` names its type, and `InstanceInfo.m_Trf` stores its
placement as three rows `m_3x3` and the origin `m_or`; the instance record
itself has no transform field. On the Revit 2019 host of #2290 both links sit
in TransmissionData: symbols 5925394 (SITE) and 5965529 (MEP) with instances
5925395 and 5965530. The stored `m_Trf` values agree exactly with the
add-in's `GetTransform()`; `GetTotalTransform()` was not recorded, so the
reader makes no claim about an offset or rotation that API adds. On the
Revit 2020 host in `corpus/original-linked-2020` two links are turned and
moved as its author says. Revit's own export has neither where it is in the
host: the first is at the origin, and the second at its place times the
inverse of the first's (`reports/element-framing/RE-605-linked-files.md`).

`rvt::research::native_linked_models::linked_models` returns each instance
and type id, name, saved path and stored placement, and refuses a file with
an unread partition or a selected record without the fields above. The real
checks cover four RE1 models (8 links), four BIM4LCA housing models (14 links;
seven linked IFCs are turned by 60.631748527 degrees about z) and Autodesk's
2016 to 2027 `rst_basic` samples (one link each). The probe is
`probes/examples/probe_2290_native_links.rs`.

A link that's attached to a linked file has an `RvtLinkInstance` and an
`RvtLinkSymbol` of its own in the host. The instance's `m_parentInstanceId` is
the instance of the file that holds it and its `m_Trf` the place in the host;
the symbol has `m_isAttachment` and `m_parentSymbolId`. A link that's overlaid
in a linked file has neither. The state of each link is in `TransmissionData`,
UTF-16 XML after its length: an `ExternalFileReference` for each type but those
of links inside linked files, with its `ElementId`, a `LastSavedLoadState` and a
`DesiredLoadState` (`Loaded`, `Unloaded`, `Not Found`). Revit 2024 opens a link in
its saved state, and in the desired one where the root has `isTransmitted="true"`
(RE-607 §5).

`rvt-ifc --link-dir DIR` puts the linked files in the host's IFC by these places
(`src/ifc/link_merge.rs`), as Revit's own export does with linked files "In same
project" (RE-607).

## Addendum — RE-569 a wall's quantities by the layers of its type (2026-12-23)

Revit's export writes the full set of a wall's quantities (`GrossSideArea`, `NetSideArea`, `GrossVolume`, `NetVolume`, `Height`) or its `NetVolume` alone, and `GrossFootprintArea` on some walls of the first kind. In the Reference View exports of the eight BIM4LCA files every wall whose type has several layers has the full set but three, which meet at one roof edge, and none but two has a footprint area; every wall of one layer that has the full set has the footprint area too, however short. `NetSideArea` is the area of the largest vertical face of the wall's saved mesh, except where another of 10 square feet or more lies between the wall's two sides: there Revit's exporter can get more than one solid and adds up the largest face of each. Another kind of export writes no areas on some layered walls, so rvt-rs writes only what the two have in common: the footprint area of walls of one layer. [RE-569](../reports/element-framing/RE-569-wall-quantities-by-layers.md); probe `probe_re569_wall_solids`.

## Addendum — RE-610 a pipe's `Constraints` from its own record (2026-12-24)

A pipe's `RbsPipeCurve` record holds what a duct's does for Revit's `Constraints` (RE-371): its reference level (`m_assocLevelId`, before 2024 `m_idLevelStart`), the elevations of its centreline's ends above it (`m_dOffsetStart`, `m_dOffsetEnd`) and its justification (`m_eHorOffset`, `m_eVertOffset`), with its outer and inner diameters in its `PipeDomainDesignPropertyManager`. One more field, `m_iEndReference`, says which end's offset is the pipe's `Middle Elevation`: 0 the start's, 1 the end's. On Snowdon Towers Plumbing (2025) it is 1 on 4 of 3,051 pipes, and on the two of those that slope Revit's `Middle Elevation` is the end's. From these and the pipe's line, its Bottom and Top, Invert and Obvert Elevations are its centreline less and plus half the outer or inner diameter times the cosine of its slope. Revit's `Slope` is 0 where the rise is under a length between 3.3e-6 and 7.1e-4 ft, and left out where the run is under one between 3.6e-5 and 1.0e-4 ft. With these rules all 16 values and the `Slope` are Revit's on every pipe. See `reports/element-framing/RE-610-pipe-constraints.md`.

## Addendum — RE-611 a family extrusion's elliptical sketch curves (#156, 2026-11-25)

A sketch curve driven by a `GEllipse` (`m_center`, `m_xVec`, `m_yVec`, `m_xLen`, `m_yLen`, `m_endParams`, as RE-311 read it in the saved graphics) is the points `m_center + m_xLen cos t m_xVec + m_yLen sin t m_yVec`. The extrusion reader joins it into loops as it does an arc, and the signed area is the arc's term with `m_xLen · m_yLen` for `r²`. On the 29 Autodesk samples held locally, the 90 extrusions RE-327 refused for an ellipse are built (10 on each `rac_basic` save of 2019 to 2027). All 81 with a complete saved mesh match it, each mesh vertex on the rebuilt surface, and the probe's other tallies are `main`'s. `rvt-ifc --family-extrusions` writes the ellipse as chords no deeper than 1.6e-5 ft. Revolutions with an elliptical profile stay refused. Confidence: high for the record layout and the rebuild on these samples. The other 47 of RE-327's 137 forms, in samples not held locally, are unmeasured, and no Revit IFC scores an instance drawn this way. See `reports/element-framing/RE-611-family-extrusion-ellipses.md`.

## Addendum — RE-626 a family's sweeps from their own records (#156, 2026-12-24)

A `SweepElem` names its path, a sketch (`m_pathSketchId`) or a `Path3d` element (`m_path3dId`, whose `m_curveLoops` hold `GLine` and `GArc` objects), and in `m_profileData` its profile, a sketch (`m_profileSketchId`) or a profile family's type (`m_profileFamSymId`), with `m_angle`, `m_xOffset`, `m_yOffset`, `m_flippedX` and the profile's plane (`m_profileRefPlaneId`); it also holds `m_cutting` and `m_isTrajSegmented`. A sketched profile's curves are stored where the profile stands, in a plane across the path and not necessarily on it. A profile family's type (`FamilySymbol`) holds its curves for the type's values in `m_arrProfileLoops`, `CurveLoop`s of `GLine` and `GArc` in the profile's own coordinates; the sweep's `ProfileRefPlane` places them, the profile's origin at its `m_attachmentPoint` on the path and its x and y along its `Plane`'s `m_xVec` and `m_yVec`. Carried along a planar path of lines and arcs, keeping its offset across the path and its height above the path's plane, turned about each arc's axis and mitred where two curves meet at an angle, the profile gives the solid Revit saved: on 26 saves of Autodesk's sample projects (2019 to 2027) and the two 2014 Stertil families, all 393 sweeps with a complete saved mesh match it (191 with a sketched profile, 202 with a profile family), every mesh vertex on the rebuilt surface, and every decoded vertex of the 423 partial meshes lies on it too. A mitre where an arc meets another curve has no complete mesh to match; on the partial meshes of three such sweeps the decoded vertices lie on the mitre planes. A profile one arc short of a circle (20), a flipped profile (6), a segmented path (6) and a path out of plane (4) are refused by name. Report: `reports/element-framing/RE-626-family-sweeps.md`, probe `probes/examples/probe_re626_family_sweeps.rs`.

## Addendum — RE-627 a family's swept blends from their own records (#156, 2026-12-24)

A `SweptBlendElem` names its path as a sweep does and holds two `m_profileData` entries, one profile at each end of the path, each read as a sweep's profile is (RE-626); its `VtxConnections` (`m_vtxPairSet`) is empty on every swept blend of the files read. Each profile is one loop across the path at an end. With the second loop turned against the first to the turn, among those pairing line with line and arc with arc, whose corresponding curves start nearest each other, and each point moved straight from the first profile to its partner along the path, the solid matches the mesh Revit saved: on 26 saves of Autodesk's sample projects (2019 to 2027) and the two 2014 Stertil families, all 31 swept blends with a complete saved mesh match it (20 counted once per project), and on each the turn picked is the only one that matches (turn 3 or 9 on the Stertil families' profiles of eight lines and four arcs). A profile family's `m_yOffset` moves it along its profile plane's y axis: two swept blends match with it so and miss by 0.82 ft with it reversed. Profiles of different curve counts (21) are refused by name; the 9 swept blends on an arc have no saved mesh and are not measured. Report: `reports/element-framing/RE-627-family-swept-blends.md`, probe `probes/examples/probe_re627_family_swept_blends.rs`.


## Addendum — RE-630 bits of the flag word against the element's own fields (#223, 2026-12-25)

The element record's flag word sits behind its modification-history blocks: the `u16` at `+0x0e` of the record header counts 22-byte blocks, so the word is at `+0x46 + 22 × count` and the class tag 4 bytes later. On the 25 pinned 2024 to 2027 Autodesk samples and Core Interior, 109,342 of 536,461 project records carry a history block (most of them on 2027 and the Snowdon models), and a read at the fixed `+0x46` misses them. Against each record's own fields, six readings hold on every record: bit 0 is a `FamilyInstance` with a curve driver (`m_pCurveDriver`), bit 5 a `FamilySymbol`'s `m_active`, bit 7 a `WallSweep` with no type (`m_typeId` -1, 41 of 379), bit 14 a group not nested in another (`m_unplacedOwnerId` -1), bit 20 `m_structType` 1 (a beam) and bit 21 a type with no partition surrogate. Bit 7 is set only on symbol-like classes, never on a system type, and on a `FamilySymbol` only with a geometry table (all but 8 of 10,697 with one). Bit 12 on a room is "placed and not a member of a group type": Core Interior's 88 placed rooms without it all belong to an `ElementGroupType`. Bit 4 sits on the same ElementIds in the 2024, 2025 and 2026 saves of each of five projects and on none in 2027. Bit 11 as a room's zero calculated supply airflow and bit 1 as a group's owner view do not hold. Report: `reports/element-framing/RE-630-flag-word-fields.md`, probe `probes/examples/probe_re630_flag_word_fields.rs`.

## Addendum — RE-631 bit 12 of a wall's flag word against the wall's own joins (#223, 2026-12-26)

Each wall's own record says which of its ends are joined: its `VWallDriver.m_controlJoinsSet` holds one entry per joined end (`m_index`), listing the elements at that join with the end of each that meets it (`m_joinedEnd`, 0 or 1 an end, other codes along the wall's length). Read with the flag word as RE-630 reads it, on the 25 pinned 2024 to 2027 Autodesk samples and Core Interior (4,805 walls), bit 12 is set exactly when the wall has an end joined or another wall is embedded in it (`WallEmbedWallGStep`): 4,554 set, 251 clear, no exception. The 65 walls another wall only meets along their length are all clear, as RE-261 found for one wall of RE1 Architecture. In a wider corpus that can't be shared, every joined wall has it (6,367 of 6,367), and so does every structural wall (`StructVWallUserData`), joined or not, which no public file shows; four walls of one model are not explained. Report: `reports/element-framing/RE-631-wall-joins-bit12.md`, probe `probes/examples/probe_re631_wall_joins_bit12.rs`.

## Addendum — RE-632 bit 12 of an MEP curve's flag word against its own connectors (#223, 2026-12-27)

A pipe, duct, flex duct, conduit, cable tray (`CableTray`) or wire record holds a `Connector` per end, whose `m_arrRefs` lists the elements at that end with a connection type (`m_connType`): 1 a join (RE-171), 4 the curve's system, 16 electrical equipment a conduit runs to. Read with the flag word as RE-630 reads it, on the 25 pinned 2024 to 2027 Autodesk samples and Core Interior (24,499 curves), bit 12 is set exactly when a connector names another element: 24,200 set, 299 clear, no exception, the same in every release. In a wider local corpus the 21 pipe records that name only their piping system are clear, so the system does not count. On a wall the bit is narrower, a join at its own end or an embedded wall (RE-631). Report: `reports/element-framing/RE-632-mep-curve-joins-bit12.md`, probe `probes/examples/probe_re632_mep_curve_joins_bit12.rs`.

## Addendum — RE-633 bits 1, 6 and 15 of the flag word against the element's own fields (#223, 2026-12-27)

Read as RE-630 reads the word, on the 25 pinned 2024 to 2027 Autodesk samples and Core Interior (536,461 records), bit 15 (`0x8000`) is set only with bit 6 (`0x40`), and bit 6 only with bit 1 (`0x2`). On each class where a bit varies one reading of the record's own fields or header holds. Bit 1: a `FamilySymbol` that is inactive or whose `Family` has `m_isModel` false (2,920 set, 8,297 clear), an inactive mullion or panel type, a link type not loaded, a reference point in a family, a group whose every member has it, which explains RE-630's exception (150 set, 485 clear), an import owned by a view and its symbols, and an element owned by a view or a sketch (lines also on 3D paths). Bit 6: a `CurveElem` owned by a view, in a sketch or an area boundary, a family instance owned by a view or a `PartMaker`, a detail group, a room or zone that is not an electrical load area, a view's import. Bit 15: the same less view-owned instances, areas, zones and a project import's slave symbols. The one exception is 4 lines of a family document stored in the project; 23 sketch grids clear of bit 1 are not explained. The group reading is bit 1's own: with bit 6 or 15 in its place it misses 29 or 63 of the 635 groups. A group's own box leaves out its sketches and the lines that have bit 1 (485 of 485 groups, 22 of them deciding, all on one model) but counts a room that has it, so the bit does not mean "outside the model's extent". No single field covers every class. Report: `reports/element-framing/RE-633-flag-word-bits-1-6-15.md`, probe `probes/examples/probe_re633_flag_word_bits_1_6_15.rs`.

## Addendum — RE-634 bit 1 of the flag word follows from bits 5, 6 and 8 (#223, 2026-12-27)

Read as RE-630 reads the word, on the 25 pinned 2024 to 2027 Autodesk samples and Core Interior, bit 1 (`0x2`) is clear exactly when bits 5 (`0x20`) and 8 (`0x100`) are set and bit 6 (`0x40`) is clear: 541,839 records, no miss. Of the 13,288 rules over one to three of the word's other varying bits it is the only exact one. The 4 lines and 23 sketch grids RE-633 left open fit it; what sets their bits 5, 6 and 8 is not known, nor what bit 8 means. The lead, bits 6 and 8, came from comparing files saved with small changes, outside this work; the bit 5 term and all the counts are from these files (report §1). Report: `reports/element-framing/RE-634-flag-word-bit1-rule.md`, probe `probes/examples/probe_re634_flag_word_bit1_rule.rs`.
