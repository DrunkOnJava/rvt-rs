# RE-632: bit 12 of a pipe's, duct's, conduit's, cable tray's or wire's flag word against its own connectors

**Date:** 2026-12-27
**Issue:** #223 (the flag word at `+0x46`). Follows RE-261 (bit 12 on connected pipes, not checked: RE1's exports carry no connection to pair), RE-630 (the word read behind the modification-history blocks) and RE-631 (bit 12 on walls).
**Files:** the 25 pinned 2024 to 2027 saves of `research/autodesk-sample-projects.tsv`, fetched with `tools/fetch-autodesk-samples.sh`, and Core Interior (Revit 2024). None is committed.
**Probe:** `probes/examples/probe_re632_mep_curve_joins_bit12.rs`
**Result:** positive. On every pipe, duct, flex duct, conduit, cable tray and wire of these files, bit 12 is set exactly when one of its connectors names another element: 24,200 set, 299 clear, no exception. A reference to the curve's own system alone does not set it; that case is only in files that cannot be shared. A wall's bit 12 is narrower (RE-261, RE-631): it is a join at one of the wall's own ends, or another wall embedded in it, and a wall that another one only meets along its length has it clear. Nothing ships: no reader uses the word.

## 1. What the probe reads

- **The word:** as RE-630 reads it, behind the record's modification-history blocks, from each partition's leading record chain (RE-35).
- **The connectors:** each `RbsPipeCurve`, `RbsFlexPipeCurve`, `RbsDuctCurve`, `RbsFlexDuctCurve`, `RbsConduitCurve`, `CableTray` and `RbsWireCurve` record's graph, read with `native_document::extract_graphs`.
  - The curve holds a `Connector` per end. Its `m_arrRefs` lists the elements at that end, each with a connection type (`m_connType`). A curve can name itself there; the probe leaves those references out.
  - Type 1 is a join (RE-171): a fitting, a piece of equipment, a terminal or another curve. Type 4 names the curve's system (`RbsPipingSystem`, `RbsHvacSystem`). Type 16 is on conduits and names electrical equipment (`OST_ElectricalEquipment`): 113 references on these files (the probe prints the references by type).
- **Two readings:** a connector names another element at all, and it names one that is not the curve's system (a type other than 4).

## 2. Bit 12 against the connectors

Over the 26 pinned files, 24,499 curves:

| reading | true, set | true, clear | false, set | false, clear |
|---|---:|---:|---:|---:|
| names another element | 24,200 | 0 | 0 | 299 |
| names another element, not its system | 24,200 | 0 | 0 | 299 |

| class | set | clear |
|---|---:|---:|
| `RbsPipeCurve` | 6,972 | 0 |
| `RbsDuctCurve` | 6,986 | 56 |
| `RbsFlexDuctCurve` | 935 | 0 |
| `RbsConduitCurve` | 571 | 115 |
| `CableTray` | 68 | 0 |
| `RbsWireCurve` | 8,668 | 128 |

- **Exact on every file.** The clear curves are 7 ducts and 16 wires on each `rme_basic` and `rme_advanced` save, and 115 conduits on Snowdon Towers Electrical 2024.
- **The same in every release:** each `rme_basic` save has 2,370 set and 23 clear in 2024, 2025, 2026 and 2027, and each `rme_advanced` save 2,387 and 23, with 17 cable trays among the set. Snowdon Towers Electrical, HVAC and Plumbing 2024: 851 and 115, 1,084 and 0, 3,237 and 0. The `rac`, `rst`, Architectural, Structural and Core Interior files have no MEP curve.
- **What the set curves name:** a join alone (24,042), a join and the system (53), a join and electrical equipment (85), electrical equipment alone (20 conduits). So a type-16 reference sets the bit as a join does.
- **The two readings agree here:** no curve of the pinned files names its system and nothing else, and every pipe and cable tray is joined.

## 3. The wider local corpus

On the 103 2024 to 2027 saves of puzzbobb's local corpus (some of them saves of the pinned projects, the rest their own models and the Snowdon Towers 2025 models; not shareable), 20,097 curves:

| reading | true, set | true, clear | false, set | false, clear |
|---|---:|---:|---:|---:|
| names another element | 19,778 | 21 | 0 | 298 |
| names another element, not its system | 19,778 | 0 | 0 | 319 |

- **The system alone does not set it.** 21 pipe records name their piping system and nothing else, and all 21 are clear. They are 7 pipes on 4 models; the rest are the same pipe in other saves of one model.
- **Unjoined pipes are only here:** those 21 are the only clear pipes in either corpus.
- **Cable trays:** 69 set and 17 clear, all as read. The clear ones are only here.
- Type 8 references, on 412 set curves, are always beside a join.

## 4. Not done

- A cable tray with no join is only in the files that can't be shared.
- The other classes that carry bit 12 (`FamilyInstance`, `CurveElem` and others, RE-630's census).
- What types 8 and 16 mean beyond what they point at.
- Revit 2023 and earlier, as RE-630.

## 5. Reproduce

```bash
tools/fetch-autodesk-samples.sh samples 2024 2027
for f in samples/*.rvt; do
  cargo run --profile ci -p rvt-probes --example probe_re632_mep_curve_joins_bit12 -- "$f"
done
```

Core Interior isn't one of the fetched samples; give its path the same way.

Each run prints `curves N`, the set and clear curves per class, a `claim` line per reading with its four counts and the first ten curves that break it, the set curves by the connection types they name, the references by connection type, and the curves that name only their system. It prints counts, ElementIds and words, no coordinate.
