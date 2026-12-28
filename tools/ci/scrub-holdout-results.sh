#!/usr/bin/env bash
# Reduce the Measure results of each model fetched without a licence to
# redistribute it, the held-out models (research/holdout-models.tsv, RE-252),
# BIMcollab's example model (research/bimcollab-models.tsv, RE-198) and
# Autodesk's rac_advanced sample scored against an IFC2X3 export that carries
# no licence (research/rac-advanced-export.tsv, #1354; the main session,
# 2026-11-04, after Griffin's precedent for BIMcollab), to summary counts
# before they are uploaded.
#
# Usage:
#   tools/ci/scrub-holdout-results.sh RESULTS_DIR
#
# A public repository's artifacts can be downloaded by anyone, so nothing taken
# from those models per element may be uploaded (Griffin, 2026-10-26). For
# each RESULTS_DIR/holdout-*/, RESULTS_DIR/bimcollab-*/ and RESULTS_DIR/racadv-*/
# this keeps
# counts.txt, made of the summary lines of its probe scores (the wall length
# rule, with the walls it is wrong on as a count and the walls whose Length only
# Revit's Axis checks as three counts, the export's version, the
# census of its wall representations, the hours between its save and its
# export and the railing rules' counts), the count lines a probe prints for
# such a model (`type refs:` and `type copies:`, RE-253), the `native framing:`
# lines of probe_re280_native_framing_pre2023 (RE-280: counts, schema class and
# field names and normalised error text, in a restricted alphabet; its JSON
# example lines, which carry ElementIds, are dropped), the `saved graphics
# pre2023:` count lines of probe_re342_saved_graphics_pre2023 (RE-342: counts,
# schema class and field names and normalised error text, in the same
# alphabet; it prints no ElementId), the `native readers:`
# count lines of the RE-283 to RE-285 probes and scorers (the same alphabet;
# their `native readers example:` lines name ElementIds and are dropped), the
# `previous lines:` count line of probe_re360_wall_location_curve (RE-360: how
# many wall records hold a previous location line, how many of those it is offset
# from the location curve and how many walls the previous-line rule reads, numbers
# beside fixed words; the probe's JSON lines, which carry ElementIds, are dropped), the
# `void rule:` count line of probe_re355_void_loop_directions (RE-355: how many
# floor voids' first lines run against or along their loop's walk and how many
# tags that gives, as numbers beside fixed words, never an id), the
# `census stages:` count lines of probe_re350_category_stages and the
# `category census` lines of tools/re/category_census_vs_ifc.py (RE-350: for
# each built-in category the counts of ids by stage and reason, the export
# classes they land on and the export's counts by class, beside the category's
# built-in name and id and an IFC class name, never an ElementId or a name
# from the model; the scorer's table rows, which carry the export's category
# name, and its `not in the export` lines are dropped), the `re363` count
# lines of tools/re/tank_rules_vs_ifc.py (RE-363: for each candidate rule the
# counts of plumbing fixtures it would drop, in and not in Revit's export,
# beside the rule's name and the export's schema, never an ElementId or a name
# from the model; its listing lines are dropped), the
# `door flips:` count lines of tools/re/door_flips_vs_ifc.py (RE-343: counts of
# doors and windows by flag state and by how their placements compare; its
# `field ... values` lines only with values true, false, null or under 100; its
# `row` and `sample` lines name ElementIds and are dropped) and
# of its quantity census (the totals and each quantity's counts, the walls it
# counts apart for their two lengths (RE-252), for each value that
# differs only the quantity and rvt-rs's value over Revit's, and for the
# quantities rvt-rs writes that Revit's export does not only each quantity's
# name and count), of
# its names census (counts by category, entity and agreement) and of its layer
# set census (its counts, not its worst elements), of its identity censuses
# (Griffin, 2026-10-29: counts only, never an ElementId or a name): the
# class-set totals and each class's revit / same / other / absent counts and
# the extra elements' count by class, the GlobalId agreement counts, and the
# storey verdict counts by kind, the `bodies by class:` lines of
# tools/re/bodies_by_class_vs_ifc.py (for each IFC class how many of Revit's
# bodies rvt-rs's are, and how far apart the rest are as a share of their volume,
# never the lines under its table, which name a Tag each), and
# the `mcp answers:` count lines of tools/re/mcp_answers_vs_ifc.py (#1327: the
# MCP server's answers against the export and Revit's, as counts and verdicts
# beside an IFC entity name, never an element), the `native levels:` lines of
# tools/re/native_levels_vs_ifc.py (RE-281:
# counts, the same restricted alphabet), the totals and per property counts of
# its property set census (standard Pset_ and Qto_ names only; RE-281),
# the `history base:` count lines of tools/re/history_base_vs_ifc.py (RE-459: how
# many of Revit's project, building, site and storey GlobalIds are the GUID in the
# header of Global/History with an id XORed in, as numbers beside fixed words and an
# IFC entity name, never a GlobalId or a name),
# the `door axes:` count lines of tools/re/door_axes_vs_ifc.py (RE-347: how many
# doors and windows have rvt-rs's local axes the same as Revit's, a half turn or
# a quarter turn from them, and how many placed by the rule differ, as numbers
# beside fixed words), the `space kinds:` count lines of tools/re/space_kinds_vs_ifc.py (#1437: how
# many `IfcSpace`s hold each `SpaceKind`, how many hold none, and how many
# disagree with their `SpaceOutlineSource`, as numbers beside fixed words, never
# a GlobalId; its `exit N` line stays as `space kinds: exit N`, so the run's
# total tells a crash from a model that was not checked),
# the `space profiles:` count lines of tools/re/space_profiles_vs_ifc.py
# (RE-313: how many spaces pair, and their area and outline within a tolerance,
# never a GlobalId), the `space overlaps:` count lines of
# tools/re/space_overlaps_vs_ifc.py (RE-316: how many rooms of each source have
# the area of Revit's upward faces, floor or every face, never a GlobalId), the
# totals and per-class rows of mesh_bodies_vs_ifc.py, box_bodies_vs_ifc.py and
# saved_meshes_vs_ifc.py (RE-329: numbers beside an IFC class name, never a
# family, type or element), with the `fine` rows the two body scorers print under
# RVT_SCORER_FINE_MESH (RE-331: the same), the last column those two print when the
# fine tessellation decides some bodies and the line that counts them (RE-331
# section 8, #1365: the same), the one `shell readings:` line mesh_bodies_vs_ifc.py
# prints (#1658: how many volume outliers it read and how they come out, as numbers
# beside fixed words, never a Tag or a type), the counts of the IFC4 schema's findings on
# the export (`schema validate:` and `schema rules:` lines, #1430: a number, and
# for a rule finding the entity and rule that name it, never its message), the
# `projected graphs:` count lines of probe_1335_projected_graphs (#1335: counts
# of records decoded and of differences, a verdict word for the catalog, schema
# class names and the field names of the readers' lists, never a file name or an
# ElementId) with its `probe: exit N` line, the `wall rules:` count lines of
# tools/re/wall_rule_counts.py (RE-348, RE-349: how many walls take the wall base
# and end rules and why the others do not, as numbers beside fixed words and
# reason names, never an ElementId), the `wall heights:` count lines of
# tools/re/wall_heights_vs_ifc.py (RE-257, RE-351: how many walls stand at
# Revit's base and top, and how many floors, roofs and footings cut them, as
# numbers beside the scorer's fixed words, never a Tag, a height or the files'
# offset), and
# the `opening boxes:` lines of tools/re/opening_boxes_vs_ifc.py (#227: how many
# openings are within each fixed distance of Revit's, by IFC class), the
# `export parameters pre2024:` count lines of probe_1695_export_parameters_pre2024
# (#1695: entries by IFC export key and a listed value, never an id, a byte or a
# name), the `beam lines:` count lines of probe_1719_beam_line_copies (#1719:
# how many structural-framing elements read a location line, and how many of the
# rest fall under each of the four reasons the reader gives none, never an id, a
# length or a partition), the `beam lines:` count lines of
# tools/re/beam_lines_vs_ifc.py (RE-428, RE-506: beams by group, how many of
# Revit's `Length`, `Span`, `Slope` and `Roll` equal the line's or a cut beam's
# run, each distance as a power of ten, and the IFC classes of the Axis items
# (a trimmed curve's with its basis class and its trims' kinds),
# never an id or a length) and the `native readers: beam lines:` count line of
# probe_2044_cut_beam_lines (RE-506: how many beams a column cuts and how many of
# those hold a line, never an id), the `site` lines of tools/re/site_vs_ifc.py (#2218:
# whether each side writes the site's latitude, longitude, turn and north and
# whether they agree, never an angle of the site), the lines of
# tools/re/grids_vs_ifc.py and tools/re/systems_vs_ifc.py (RE-539, RE-538: how many
# grids, axes and MEP systems pair and how many of those are Revit's, as numbers
# beside fixed words, never a name or a GlobalId), those of
# tools/re/door_operations_vs_ifc.py (RE-542: how many doors have which value of IFC's own
# list of operations, never a Tag), those of tools/re/groups_vs_ifc.py and
# tools/re/assemblies_vs_ifc.py (RE-599, RE-600: how many model groups and assemblies pair and how
# many of those hold what Revit's do, as numbers beside fixed words), the count lines of
# tools/re/wall_axes_vs_ifc.py (RE-606: how many walls have an `Axis` on each side and how many
# of those are Revit's, as numbers beside fixed words, never a Tag or a length), the language
# the file was last saved in, as a three-letter code (RE-622), and
# ifc.sha256, the hash of rvt-rs's own export; every other file is deleted.
set -euo pipefail

RESULTS="${1:?usage: scrub-holdout-results.sh RESULTS_DIR}"
for dir in "$RESULTS"/holdout-*/ "$RESULTS"/bimcollab-*/ "$RESULTS"/racadv-*/; do
  [ -d "$dir" ] || continue
  {
    # Says which census lines this scrub keeps: tools/re/counted_apart.py reads a count file without it as one made
    # before the counted-apart lines were kept, and shows those counts as not kept, not as zero.
    echo "counted apart: lines kept 1"
    for f in "$dir"probe_score*.txt; do
      [ -f "$f" ] || continue
      grep -E "^(rule [a-z ,=]+: [0-9]+ walls, span is Revit's Length on [0-9]+, not on \[[0-9, ]*\]|walls with Revit's Length and a GLine: [0-9]+|a choice at each end gives the Length: [0-9]+|walls by their number of Qto_WallBaseQuantities sets: [][0-9(), ]+|walls Revit gives a Width the partition reader gives no centreline: [0-9]+; with layers [0-9]+, Width = their total on [0-9]+|export time vs save: (export less save in hours: -?[0-9]+\.[0-9]|not read \((no save time|no export time)\))|export wall types not in the file: [0-9]+ of [0-9]+; walls of them: [0-9]+|wall (boxes|faces) vs Revit Width: walls [0-9]+; box side equal [0-9]+; thinner [0-9]+( \(ratios( [0-9]+\.[0-9]+)+\))?; thicker [0-9]+|railings with Revit's Length: [0-9]+(; [a-z ]+ [0-9]+)*|railings a stair holds: [0-9]+; the (stair|run count) rule gives Revit's Length on [0-9]+|railings a stair holds whose path is one line along its runs: [0-9]+; the one line rule gives Revit's Length on [0-9]+|exit [0-9]+)$" "$f" \
        | awk '{ if (match($0, /not on \[[0-9, ]*\]$/)) { ids = substr($0, RSTART + 8, RLENGTH - 9); n = ids == "" ? 0 : split(ids, a, ","); $0 = substr($0, 1, RSTART - 1) "not on " n " walls" } print }' || true
    done
    for f in "$dir"probe_score*.txt; do
      [ -f "$f" ] || continue
      grep -E '^native levels: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      # tools/re/window_door_type_maps_vs_ifc.py (#1603, RE-478): per IFC class
      # of door and window, how many Revit gives materials and how many a
      # symbol's map names exactly, as numbers beside fixed words and an IFC
      # entity name, never a Tag or a material name.
      grep -E '^window door type maps: class Ifc[A-Za-z0-9]+( grouped)? elements [0-9]+ revit materials [0-9]+ drawn read [0-9]+ drawn equal [0-9]+ master read [0-9]+ master equal [0-9]+ either equal [0-9]+ both equal [0-9]+$' "$f" || true
      grep -E '^window door type maps: class Ifc[A-Za-z0-9]+( grouped)? drawn symbol: equal [0-9]+, equal with the unset material spelled apart [0-9]+, unset material only [0-9]+, Revit more found in the drawn symbol'"'"'s record [0-9]+, Revit more found in the master symbol'"'"'s record [0-9]+, Revit more found in the family'"'"'s record [0-9]+, Revit more found in the instance'"'"'s record [0-9]+, Revit more not found [0-9]+, drawn more [0-9]+, apart [0-9]+; Revit spells the unset material apart on [0-9]+$' "$f" || true
      # tools/re/window_door_unnamed_vs_ifc.py (#1603, RE-482): per IFC class, how many
      # doors and windows whose map holds geometry mapped to no material have Revit's
      # `<Unnamed>`, by what the family's forms show: numbers beside fixed words and an
      # IFC entity name, never a Tag or a material name; its `--list` lines are dropped.
      grep -E '^unnamed before 2024: class Ifc[A-Za-z0-9]+( grouped)? map unset [0-9]+; unset form shown: written [0-9]+, not written [0-9]+; unset form hidden: written [0-9]+, not written [0-9]+; unset voids only: written [0-9]+, not written [0-9]+; no unset form, nested instance: written [0-9]+, not written [0-9]+; no unset form: written [0-9]+, not written [0-9]+; family not read: written [0-9]+, not written [0-9]+$' "$f" || true
      # tools/re/window_door_unnamed_bound_vs_ifc.py (#1603, RE-483): the same counts
      # by what the family's forms with no material show once a Visible bound to a
      # parameter is read from the parameter's value, and the reference export's IFC
      # schema and Revit release: numbers and fixed words, never a Tag, a material
      # name or an author; its `--list` lines are dropped.
      grep -E '^unnamed bound before 2024: class Ifc[A-Za-z0-9]+( grouped)? map unset [0-9]+; unset form effectively shown: written [0-9]+, not written [0-9]+; unset form unresolved, none shown: written [0-9]+, not written [0-9]+; unset forms effectively hidden: written [0-9]+, not written [0-9]+; unset voids only: written [0-9]+, not written [0-9]+; no unset form, nested instance: written [0-9]+, not written [0-9]+; no unset form: written [0-9]+, not written [0-9]+; family not read: written [0-9]+, not written [0-9]+$' "$f" || true
      grep -E '^reference export: schema [A-Za-z0-9_]+, Revit (20[0-9]{2}|unknown)$' "$f" || true
      # tools/re/window_door_unnamed_by_type_vs_ifc.py (#1603, RE-485): the same doors and
      # windows grouped by drawn symbol, family and the number of unset tags of the
      # symbol's map: numbers beside fixed words and an IFC entity name, never an id, a Tag
      # or a name; its `--list` lines are dropped.
      grep -E '^unnamed by type before 2024: class Ifc[A-Za-z0-9]+ elements [0-9]+ symbols [0-9]+: all written [0-9]+, none written [0-9]+, mixed [0-9]+; elements of mixed symbols: written [0-9]+, not written [0-9]+; families [0-9]+: all written [0-9]+, none written [0-9]+, mixed [0-9]+; elements of mixed families: written [0-9]+, not written [0-9]+$' "$f" || true
      grep -E '^unnamed by facts before 2024: class Ifc[A-Za-z0-9]+ fact groups [0-9]+ with both outcomes [0-9]+: constant within a symbol [0-9]+, within a family [0-9]+, within an unset tag count [0-9]+$' "$f" || true
      grep -E '^unnamed by unset tags before 2024: class Ifc[A-Za-z0-9]+ unset tags 1: written [0-9]+, not written [0-9]+; unset tags 2: written [0-9]+, not written [0-9]+; unset tags 3 or more: written [0-9]+, not written [0-9]+$' "$f" || true
      grep -E '^unnamed by nested before 2024: class Ifc[A-Za-z0-9]+ no nested instance: written [0-9]+, not written [0-9]+; nested instances all shown, none bound: written [0-9]+, not written [0-9]+; a nested instance hidden: written [0-9]+, not written [0-9]+; a nested instance bound to a parameter: written [0-9]+, not written [0-9]+$' "$f" || true
      # tools/re/window_door_unnamed_nested_types_vs_ifc.py (#1603, RE-487): the same doors
      # and windows by the symbol's total geometry tags and by what the types of the
      # family's nested instances hold: numbers beside fixed words and an IFC entity name,
      # never an id, a Tag or a name; its `--list` lines are dropped.
      grep -E '^unnamed by total tags before 2024: class Ifc[A-Za-z0-9]+ total tags [0-9]+: written [0-9]+, not written [0-9]+(; total tags [0-9]+: written [0-9]+, not written [0-9]+)*$' "$f" || true
      grep -E '^unnamed by nested types before 2024: class Ifc[A-Za-z0-9]+ no nested instance: written [0-9]+, not written [0-9]+; nested types read, none holds an unset tag: written [0-9]+, not written [0-9]+; a nested type holds an unset tag: written [0-9]+, not written [0-9]+; a nested type not read: written [0-9]+, not written [0-9]+$' "$f" || true
      # tools/re/window_door_family_rules_vs_ifc.py (#1603, RE-481): the same counts
      # before and after the family rules, as numbers beside fixed words and an IFC
      # entity name, never a Tag or a material name; its `--list` lines are dropped.
      grep -E '^family rules: class Ifc[A-Za-z0-9]+( grouped)? elements [0-9]+ map read [0-9]+ forms found [0-9]+ shows unset true [0-9]+ false [0-9]+ unknown [0-9]+$' "$f" || true
      grep -E '^family rules: class Ifc[A-Za-z0-9]+( grouped)? (before|after) the rules: equal [0-9]+, equal with the unset material spelled apart [0-9]+, unset material only [0-9]+, Revit more [0-9]+, drawn more [0-9]+, apart [0-9]+$' "$f" || true
      grep -E '^family rules: class Ifc[A-Za-z0-9]+( grouped)? moves: (none|[A-Za-z ]+ to [A-Za-z ]+ [0-9]+(, [A-Za-z ]+ to [A-Za-z ]+ [0-9]+)*)$' "$f" || true
      # tools/re/beam_lines_vs_ifc.py (#1697): counts beside fixed words and the
      # export's units, never an ElementId; its `--list` lines are dropped.
      grep -E "^beam lines: [A-Za-z0-9 _:.,;()=#<>/+'-]+$" "$f" || true
      grep -E '^native readers: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      # tools/re/history_base_vs_ifc.py (RE-459, #878): how many project, building,
      # site and storey GlobalIds are the header GUID of Global/History with an id
      # XORed in, as counts beside fixed words and IFC entity names, never a
      # GlobalId or a name; its `list` lines are dropped.
      grep -E "^history base: [A-Za-z0-9 _:.,;()=#<>/+'-]+$" "$f" || true
      grep -E '^category census[A-Za-z ]*: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^re363 [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^door flips: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" | grep -v -E '^door flips: field ' || true
      grep -E '^door flips: field [A-Za-z0-9_]+ values ((true|false|null|[0-9]{1,2})=[0-9]+(, )?)+$' "$f" || true
      # tools/re/panel_material_sources_vs_ifc.py (RE-377, #1593): counts beside
      # fixed words, schema class and field names and a digest of an entry's other
      # fields, never a material name or an ElementId. Its `detail` lines show the
      # bytes behind a digest and are dropped.
      grep -E "^panel material sources: (plates in Revit's export [0-9]+, with a material [0-9]+, panels the probe lists [0-9]+, plates scored [0-9]+|records selected [0-9?]+, read [0-9?]+, holding a material [0-9?]+|plates with a source giving exactly Revit's material [0-9]+ of [0-9]+)$" "$f" || true
      grep -E "^panel material references: (Revit's plate materials [0-9]+, named in the file [0-9]+|of those named, [0-9]+ held by no record's body|class [A-Za-z0-9_]+ holds one in [0-9]+ records|Curtain Panels category styles holding a material [0-9]+, naming [0-9]+ materials; Revit's plate material is one of them on [0-9]+ of [0-9]+ plates)$" "$f" || true
      grep -E '^panel material source: (instance|type|ref) [A-Za-z0-9_]+ [][A-Za-z0-9_.]+ ([0-9a-f]{8}|-) present [0-9]+, equal [0-9]+, contains [0-9]+, different [0-9]+$' "$f" || true
    done
    # tools/re/bodies_by_class_vs_ifc.py: each class's counts and the total's, as
    # numbers beside an IFC class name, and how many of a class's bodies that aren't
    # the same are how far apart. The lines between name a Tag each and are dropped.
    for f in "$dir"bodies_by_class_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(Ifc[A-Za-z0-9]+|total) +[0-9]+ +[0-9]+ +([0-9]+\.[0-9]%|-)( +[0-9]+){6} +([0-9]+\.[0-9]{2}%|-)$" "$f" | sed -E 's/ +/ /g; s/^/bodies by class: /' || true
      grep -E "^surfaces apart: (Ifc[A-Za-z0-9]+|total) [0-9]+: 1 mm [0-9]+, 5 mm [0-9]+, 50 mm [0-9]+, further [0-9]+$" "$f" || true
    done
    # What Revit's material for each element is against rvt-rs's (RE-82): counts
    # and IFC entity names only.
    for f in "$dir"element_materials_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(elements Revit gives materials: [0-9]+|of those, rvt-rs gives materials: [0-9]+, the same set: [0-9]+)$" "$f" | sed 's/^/materials: /' || true
      grep -E "^(different sets by|no materials from rvt-rs, by) Revit entity: \{((')?Ifc[A-Za-z0-9]+(')?: [0-9]+(, )?)*\}$" "$f" | sed 's/^/materials: /' || true
      # #1805: how a set differs, and the elements a shared Tag hides, as counts.
      grep -E "^different sets, how: (none|([a-zA-Z' -]+ [0-9]+(, )?)+)$" "$f" | sed 's/^/materials: /' || true
      grep -E "^elements sharing an earlier element's Tag, not compared, (rvt-rs|Revit) by entity: \{((')?Ifc[A-Za-z0-9]+(')?: [0-9]+(, )?)*\}$" "$f" | sed 's/^/materials: /' || true
    done
    # tools/re/body_styles_vs_ifc.py (RE-589): how many bodies carry Revit's surface
    # styles, as counts beside an IFC class name, and the view the export's header
    # names. It prints no style's name, and an
    # element's Tag only when it's given a class, which Measure doesn't do.
    for f in "$dir"body_styles_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(surface styles in both files, by name|with another colour or transparency in Revit's export): [0-9]+$" "$f" | sed 's/^/body styles: /' || true
      grep -E "^view of Revit's export: [A-Za-z0-9_., ]{1,60}$" "$f" | sed 's/^/body styles: /' || true
      grep -E "^(Ifc[A-Za-z0-9]+|total)( +[0-9]+){8}$" "$f" | sed -E 's/ +/ /g; s/^/body styles: /' || true
    done
    # tools/re/unfilled_openings_vs_ifc.py (#1165): how many openings nothing
    # fills each side writes, by the class of the cutter and the host, and the
    # per-class counts; never a Tag (the lines naming one carry a comma).
    for f in "$dir"unfilled_openings_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(unfilled openings in Revit's export: [0-9]+; in rvt-rs's: [0-9]+; both: [0-9]+|written that Revit's export does not[A-Za-z0-9 ,()']*: [0-9]+|(Ifc[A-Za-z0-9]+|none) in Ifc[A-Za-z0-9]+:|  [A-Za-z0-9_. %']+: [0-9]+)$" "$f" | sed 's/^/unfilled: /' || true
    done
    # tools/re/site_vs_ifc.py (#2218): whether each side writes the site's
    # latitude, longitude, turn and north and whether they agree, in words and
    # the size of a latitude or longitude difference; the scorer never prints
    # the site's angles.
    for f in "$dir"site_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(site (latitude|longitude): (EQUAL|DIFFERENT by [0-9]+ millionths of a second|rvt-rs writes none|Revit writes none|neither writes it)|site (north|turn): (EQUAL within 1e-6 deg|rvt-rs writes none|NOT MEASURED \(a TrueNorth that is not an IfcDirection\))|site position: (EQUAL within 1e-6 m|NOT MEASURED \(a length unit not read\))|site: [0-5] of 5 EQUAL|site: NOT MEASURED \(no IFCSITE in (the rvt-rs file|the export)\)|site: NOT MEASURED \(a file could not be parsed: [A-Za-z]+\))$" "$f" || true
      # A north, turn or position that differs keeps only the word: the size of
      # the gap would follow the held-out model's own turn or offset.
      grep -E '^site (north|turn): DIFFERENT by [0-9]+\.[0-9]+ deg$' "$f" | sed -E 's/ by [0-9.]+ deg$//' || true
      grep -E '^site position: DIFFERENT by [0-9]+\.[0-9]+ m$' "$f" | sed -E 's/ by [0-9.]+ m$//' || true
    done
    for f in "$dir"psets_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(Revit values on objects rvt-rs writes: [0-9]+; equal: [0-9]+; different: [0-9]+; missing: [0-9]+; rvt-rs values Revit does not write: [0-9]+|  (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+: [0-9]+, equal [0-9]+, different [0-9]+, missing [0-9]+|  (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+: [0-9]+, [0-9]+|  (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+: [0-9]+|IFC4 properties IFC2X3's definitions do not have, which Revit's IFC2X3 export cannot write, not scored: [0-9]+|rvt-rs values Revit does not write, on objects Revit writes and on others:|values on a key that more than one object of Revit's export holds, scored against the object held, in the totals above \(#1576\): [0-9]+ on [0-9]+ such keys; equal [0-9]+, different [0-9]+, missing [0-9]+|values on a key that more than one object of Revit's export holds, whose objects hold different values, counted apart \(#1576\): [0-9]+ on [0-9]+ such keys|  on a repeated key, (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+: [0-9]+ counted apart|IFC2X3 (lengths IFC4 holds as quantities|values also in an IFC4 set and scored there), not scored here: [0-9]+|IFC2X3 values no IFC4 set Revit's export writes holds, in rvt-rs's own set, not scored here: [0-9]+|Revit values known to be wrong, left out \(RE-235 §5\): (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+ [0-9]+|Revit values the saved file does not decide, counted apart \(RE-277, #1193\): (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+ [0-9]+|Revit values known to be wrong, left out \(RE-235 §5, RE-269\): (Pset|Qto)_[A-Za-z0-9]+\.[A-Za-z0-9]+ on [a-z ]+ [0-9]+|Revit values the project's own property set file places, out of scope \(RE-239\), not scored: [0-9]+|Revit values on openings rvt-rs does not write \(a door or wall cut in a further host, a curtain wall's or cabinet's cut\), not scored: [0-9]+|Revit's export writes no standard property set \(its setup, RE-239 §5\); rvt-rs values not scored: [0-9]+|elements that Revit 2021's export gives an opening's common set instead of their own \(RE-602\), not scored: [0-9]+ Revit values, [0-9]+ rvt-rs values, on [0-9]+ elements|rvt-rs values on openings Revit's export of this file lacks but its export of a sibling file holds, counted apart \(a pair inconsistency, RE-338\): [0-9]+ on [0-9]+ openings)$" "$f" | sed 's/^/psets: /' || true
    done
    for f in "$dir"probe.txt "$dir"probe-*.txt; do
      [ -f "$f" ] || continue
      grep -E '^type (refs|copies): [A-Za-z ,;:()-]+[0-9][0-9A-Za-z ,;:()-]*$' "$f" || true
      grep -E '^native framing: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^native readers: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^saved graphics pre2023: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^census stages: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^previous lines: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      # probe_1695_export_parameters_pre2024 (#1695): the counts of a release's
      # IFC export parameter entries by key and by value (a value only from the
      # probe's fixed lists of IFC entity names and predefined type words, else
      # other-text) and of their owners, each line in its own fixed wording. The
      # lines of raw bytes before a furniture word (`export parameters pre2024
      # bytes:`) are not kept: those bytes can be an id, a length or an offset.
      grep -E '^export parameters pre2024: (release [0-9]+|element data layout (u64-id|u32-id|none-measured)|data objects the 2024 reader finds [0-9]+|entries (export-as|type-export-as|predefined-type|type-predefined-type) (i64|i32) (Ifc[A-Za-z]+|[A-Z]+|other-text) [0-9]+|entries with a value in either form [0-9]+|owners: pairs [0-9]+ over [0-9]+ declared owners, set to two values [0-9]+, no element data header in range [0-9]+, undeclared owner [0-9]+|strings equal to an IfcFurnitureTypeEnum word [0-9]+ in [0-9]+ distinct 8-byte prefixes)$' "$f" || true
      # probe_1719_beam_line_copies (#1719): the release, how many beams read a
      # line, and the four reasons' counts for the rest; its `beam` and `copy`
      # lines, which carry ElementIds, lengths and partitions, are dropped.
      grep -E '^release [0-9]+: [0-9]+ structural-framing elements, [0-9]+ with a line$' "$f" | sed 's/^/beam lines: /' || true
      grep -E '^summary no_data [0-9]+ data_without_line [0-9]+ arc_first [0-9]+ copies_disagree [0-9]+ other [0-9]+$' "$f" | sed 's/^/beam lines: /' || true
      # probe_1842_level_storeys (#1842): the release and Level counts, no names.
      grep -E '^levels release=[0-9]+ recovered=[0-9]+ building_story_true=[0-9]+ false=[0-9]+ unread=[0-9]+ false_below_first_storey=[0-9]+ false_above=[0-9]+ false_at_a_storey_elevation=[0-9]+$' "$f" || true
      # probe_1335_projected_graphs (#1335): counts, verdict words, schema class
      # names (a class name is the schema's, never the model's) and the field
      # names of the readers' lists, as numbers beside fixed words. Its `file`
      # line names the model's file and its `native:` line may carry an error
      # with an ElementId; both are dropped, and `exit N` stays.
      grep -E '^(global-catalog [a-z-]+|compared records [0-9]+ decodes [0-9]+ full-ok [0-9]+ full-refused [0-9]+ mismatches [0-9]+ budget-stopped (true|false)|keep [A-Za-z0-9_,]* compared [0-9]+ mismatches [0-9]+|refused [A-Za-z0-9_]* [0-9]+|binding-context family-categories [0-9]+ symbol-families [0-9]+ same (true|false) ingest-refusals [0-9]+ same-refusals (true|false)|wall-facts compared [0-9]+ same (true|false)|plan-cache compared [0-9]+ mismatches [0-9]+|plan-cache limited compared [0-9]+ mismatches [0-9]+|plan-cache threads compared [0-9]+ mismatches [0-9]+|plan-cache size entries [0-9]+ cost [0-9]+|mismatch [a-z-]+ [A-Za-z0-9_]*)$' "$f" | sed 's/^/projected graphs: /' || true
      # probe_1854_global_id_census (#1854): per class, counts of GlobalIds, and
      # the number a file writes twice; never a GlobalId or a name.
      grep -E '^file (left|right) entities=[0-9]+ duplicates=[0-9]+$' "$f" || true
      grep -E '^class IFC[A-Z0-9]+ both=[0-9]+ left_only=[0-9]+ right_only=[0-9]+$' "$f" || true
      grep -E '^projects shared=[0-9]+( IFC[A-Z0-9]+=[0-9]+)*$' "$f" || true
      # probe_1603_type_maps_pre2024 (#1603): per release and class of family
      # instance, the counts of types a geometry-material map or the scan names
      # a material for, beside a schema class name; each line in its own fixed
      # wording, never an id or a name. The `type map:` lines name ElementIds
      # and are not kept.
      grep -E '^type maps pre2024: (release [0-9]+ native read failed|release [0-9]+ types [0-9]+ records [0-9]+ read [0-9]+ entries in the 2024 shape [0-9]+ in the 2015 to 2023 shape [0-9]+|class [A-Za-z0-9_]+ types [0-9]+ read [0-9]+ named by the map [0-9]+ named by the scan [0-9]+ only by the map [0-9]+ only by the scan [0-9]+ unset only [0-9]+|instances class [A-Za-z0-9_]+ total [0-9]+ naming a type [0-9]+)$' "$f" || true
      # probe_1603_unnamed_before_2024 (#1603, RE-482): a family's forms by stored
      # Visible value, as counts beside fixed words.
      grep -E '^family visible values: release [0-9]+ forms [0-9]+ stored zero [0-9]+ stored one [0-9]+ stored other [0-9]+ stored none [0-9]+$' "$f" || true
      # probe_1603_unnamed_bound_before_2024 (#1603, RE-483): the unset forms of the
      # doors and windows whose map holds a -1, how many have a Visible bound to a
      # family parameter and how many of those the parameter's value resolves, as
      # counts beside fixed words.
      grep -E '^bound visible values: release [0-9]+ unset forms [0-9]+ bound [0-9]+ resolved [0-9]+ unresolved [0-9]+ ambiguous [0-9]+$' "$f" || true
      grep -E '^family record copies: release [0-9]+ records [0-9]+ held more than once [0-9]+ copies differing [0-9]+$' "$f" || true
      # probe_1603_unnamed_nested_types_before_2024 (#1603, RE-487): the nested family
      # instances of the doors' and windows' families and how many of their types' maps
      # were read, as counts beside fixed words.
      grep -E '^nested types read: release [0-9]+ families [0-9]+ nested instances [0-9]+ map read [0-9]+ map with an unset tag [0-9]+$' "$f" || true
      # probe_1603_family_forms_pre2024 (#1603, RE-479): per release, how many
      # families of doors and windows have a document and how many forms of each
      # class (a schema class name) hold a material or a stored Visible, as
      # numbers beside fixed words, never an id or a name.
      grep -E '^family forms pre2024: (release [0-9]+ read failed|release [0-9]+ families [0-9]+ with a document [0-9]+ forms [0-9]+ nested instances [0-9]+|class [A-Za-z0-9_]+ forms [0-9]+ material in the 2015 to 2023 shape [0-9]+ in the 2024 shape [0-9]+ unset [0-9]+ none [0-9]+ cutting [0-9]+ visible stored [0-9]+ visible bound [0-9]+)$' "$f" || true
      # probe_1603_instance_types_pre2024 (#1603): per category of family
      # instance, how many instances stop at each stage of the type join, as
      # numbers beside fixed words, a category's Revit id and a placement
      # kind's flag word, never an ElementId or a name.
      grep -E '^type join pre2024: release [0-9]+ category -?[0-9]+ instances [0-9]+ symbol types [0-9]+ named types [0-9]+ no candidate [0-9]+ of which unnamed symbol [0-9]+ of which other category symbol [0-9]+ several [0-9]+ no family [0-9]+ joined [0-9]+$' "$f" || true
      grep -E '^type join pre2024: release [0-9]+ category -?[0-9]+ unjoined instances [0-9]+ refer to (a record of kind 0x[0-9a-f]+|a named id with no record) in [0-9]+$' "$f" || true
      # probe_1603_unjoined_lists_pre2024 (#1603): per category, how many
      # instances with and without a symbol record hold how many ids that no
      # scanned record carries and only this category's records hold, as
      # numbers beside fixed words and a category's Revit id.
      grep -E '^unjoined lists pre2024: release [0-9]+ category -?[0-9]+ (instances [0-9]+ with a symbol record [0-9]+ without [0-9]+|(unjoined|joined) instances hold (named ids with no record|ids only this category holds): 0 [0-9]+ 1 [0-9]+ 2 [0-9]+ 3 or more [0-9]+|ids only this category holds, held by unjoined instances [0-9]+ held by 1 instance [0-9]+ by 2 to 9 [0-9]+ by 10 or more [0-9]+ most held by one id [0-9]+|unjoined instances hold an id an instance with a symbol record holds [0-9]+ hold the family of a symbol record [0-9]+|unjoined instances hold one id only this category holds [0-9]+ of them held by 2 or more instances [0-9]+)$' "$f" || true
      grep -E '^exit [0-9]+$' "$f" | sed 's/^/probe: /' || true
      grep -E '^void rule: [A-Za-z0-9 ,]+$' "$f" || true
    done
    for f in "$dir"wall_rules.txt; do
      [ -f "$f" ] || continue
      grep -E '^wall rules: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
    done
    for f in "$dir"qtos_vs_ifc*.txt; do
      [ -f "$f" ] || continue
      grep -E "^(Revit quantities on objects rvt-rs writes: [0-9]+; equal: [0-9]+; different: [0-9]+; missing: [0-9]+; rvt-rs quantities Revit does not write: [0-9]+|  Qto_[A-Za-z]+\.[A-Za-z]+: [0-9]+, equal [0-9]+, different [0-9]+, missing [0-9]+|walls whose curve and its cut-back curve differ, either of which Revit's export may write as their Length, counted apart \(RE-252\): [0-9]+|walls whose Length is rvt-rs's curve's: [0-9]+; Revit's Axis's: [0-9]+; neither: [0-9]+( \(none counted apart\))?|walls rvt-rs gives a Length and Revit's export does not, against the length of Revit's Axis \(within 1e-4 ft\): equal [0-9]+; differ [0-9]+; no Axis [0-9]+|quantities Revit's export writes twice with two values, counted apart \(RE-596\): Qto_[A-Za-z0-9]+\.[A-Za-z0-9]+ [0-9]+|gross quantities Revit's export writes without the holes in the profile, counted apart \(RE-620\): Qto_[A-Za-z0-9]+\.[A-Za-z0-9]+ [0-9]+|walls of several layers whose Length in Revit's export isn't that of their Axis there, which rvt-rs's is, counted apart \(RE-621\): [0-9]+|footprints of walls of several layers, which Revit's Reference View leaves out, counted apart \(RE-621\): [0-9]+; the Axis times the Width there: [0-9]+; less, as of a mitred wall: [0-9]+; more, or neither there, scored: [0-9]+|walls the two exports give different types, their differing Width counted apart \(RE-253\): [0-9]+|walls the two exports give different types, their other differing wall quantities counted apart \(RE-253, RE-388\): [0-9]+|walls the two exports give different types whose record does not confirm rvt-rs's, their Width scored \(RE-253\): [0-9]+|values on a key that more than one object of Revit's export holds, counted apart \(#1576\): [0-9]+ of Revit's on [0-9]+ such keys, and [0-9]+ of rvt-rs's with none in the object held|  on a repeated key, Qto_[A-Za-z]+\.[A-Za-z]+: [0-9]+; against the object held: equal [0-9]+, different [0-9]+, missing [0-9]+|Revit's export writes no base quantities \(its setup's Export base quantities off, RE-242\): rvt-rs writes [0-9]+, which rvt-ifc --no-base-quantities leaves out|Revit values known to be wrong, left out \(RE-235 §5\): Qto_[A-Za-z]+\.[A-Za-z]+ [0-9]+|Revit quantities on openings rvt-rs does not write \(a door or wall cut in a further host, a curtain wall's or cabinet's cut, #1165\), not scored: [0-9]+|quantities with their own unit, not scored: rvt-rs [0-9]+, Revit [0-9]+|exit [0-9]+)$" "$f" || true
      awk '/^largest differences/ { on = 1; next }
           on && $2 ~ /^Qto_[A-Za-z]+\.[A-Za-z]+:$/ && $6 + 0 != 0 {
             q = $2; sub(/:$/, "", q); a = $4; sub(/,$/, "", a)
             printf "different %s: rvt-rs over Revit %.6f\n", q, a / $6
           }' "$f"
      # How many values of each quantity rvt-rs writes that Revit's export does
      # not: a count per quantity name, never the objects the scorer lists under it.
      awk '/^rvt-rs quantities Revit does not write:/ { on = 1; next }
           on && /^  Qto_[A-Za-z]+\.[A-Za-z]+: [0-9]+$/ { sub(/^  /, ""); print "extra " $0; next }
           on && !/^ / { on = 0 }' "$f"
    done
    # tools/re/predefined_types_vs_ifc.py (RE-419, #1692): each class's summary line, counts and
    # enumerator names beside an IFC class name, never a Tag; the lines under it that name
    # a Tag are dropped.
    for f in "$dir"predefined_types_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^Ifc[A-Za-z0-9]+: [0-9]+ in both; same [0-9]+, differs [0-9]+, unset in rvt-rs [0-9]+, NOTDEFINED where Revit writes none [0-9]+; Revit's: \{(('[A-Z_0-9-]+': [0-9]+)(, )?)*\}$" "$f" | sed 's/^/predefined types: /' || true
      # And the tally of each type class's PredefinedType, counts beside enumerator names.
      grep -E "^Ifc[A-Za-z0-9]+Type PredefinedType: rvt-rs \{(('[A-Z_0-9-]+': [0-9]+)(, )?)*\}, Revit \{(('[A-Z_0-9-]+': [0-9]+)(, )?)*\}$" "$f" | sed 's/^/predefined types: /' || true
      # The same tally over every product that is no element, spaces (rooms and areas among them) and
      # ports, which carry no Tag to pair by.
      grep -E "^Ifc[A-Za-z0-9]+ PredefinedType, all: rvt-rs \{(('[A-Z_0-9-]+': [0-9]+)(, )?)*\}, Revit \{(('[A-Z_0-9-]+': [0-9]+)(, )?)*\}$" "$f" | sed 's/^/predefined types: /' || true
      # How many elements of each class one file holds that the other does not (#1692): counts beside IFC class names.
      grep -E "^  not paired by Tag: in Revit's only \{(('Ifc[A-Za-z0-9]+': [0-9]+)(, )?)*\}, in rvt-rs's only \{(('Ifc[A-Za-z0-9]+': [0-9]+)(, )?)*\}$" "$f" | sed -E 's/^ +/predefined types: /' || true
    done
    for f in "$dir"grids_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^grids: Revit [0-9]+, rvt-rs [0-9]+; same storey and axes [0-9]+, same GlobalId [0-9]+$|^grid axes: Revit [0-9]+, rvt-rs [0-9]+; same line [0-9]+, another line [0-9]+, only Revit's [0-9]+, only rvt-rs's [0-9]+; arcs among them: Revit [0-9]+, rvt-rs [0-9]+; another curve, not compared: Revit [0-9]+, rvt-rs [0-9]+$" "$f" || true
    done
    for f in "$dir"systems_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^systems: Revit [0-9]+, rvt-rs [0-9]+; same GlobalId [0-9]+$|^systems the same by: ((name|ObjectType|class|PredefinedType|Reference|elements|ports) [0-9]+(, )?)+$|^system (elements|ports): Revit [0-9]+, only Revit's [0-9]+, only rvt-rs's [0-9]+$" "$f" || true
    done
    for f in "$dir"assemblies_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^assemblies: Revit [0-9]+, rvt-rs [0-9]+; same GlobalId [0-9]+$|^assemblies ([A-Z_]+|none) [0-9]+, the same by: ((name|ObjectType|PredefinedType|type|storey|parts) [0-9]+(, )?)+$|^assembly parts: Revit [0-9]+, only Revit's [0-9]+, of these in rvt-rs's file [0-9]+; only rvt-rs's [0-9]+, of these in Revit's file [0-9]+$" "$f" || true
    done
    for f in "$dir"wall_axes_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^wall axes: (of [0-9]+ walls in both files, Revit gives [0-9]+ an Axis and rvt-rs [0-9]+; only Revit [0-9]+, only rvt-rs [0-9]+|(line|arc|other), (the same|within 0\.001 ft|the same in plan, at another height|on the same line, longer or shorter|another line|of another kind): [0-9]+)$" "$f" || true
      grep -E "^wall axes at (another height: Revit's is at (its body's foot|its storey|its body's foot and its storey|neither), (higher|lower) than here|another end: Revit's is further (in|out), and at the end of its body is (both|Revit's|rvt-rs's|neither)): [0-9]+$" "$f" || true
    done
    for f in "$dir"groups_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^model groups: Revit [0-9]+, rvt-rs [0-9]+; same GlobalId [0-9]+$|^model groups the same by: ((name|ObjectType|elements|openings|groups) [0-9]+(, )?)+$|^model group elements: Revit [0-9]+, only Revit's [0-9]+, of these in rvt-rs's file [0-9]+; only rvt-rs's [0-9]+, of these in Revit's file [0-9]+$|^model group openings: Revit [0-9]+, rvt-rs [0-9]+$" "$f" || true
    done
    for f in "$dir"door_operations_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^doors: Revit [0-9]+, rvt-rs [0-9]+; both [0-9]+$|^door operations: the same [0-9]+, another [0-9]+, only Revit's [0-9]+, only rvt-rs's [0-9]+, neither [0-9]+$|^door operations, (Revit|rvt-rs): \{(('[A-Z_]+': [0-9]+)(, )?)*\}$" "$f" || true
    done
    for f in "$dir"names_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E '^ +[0-9]+  (system family|family instance|[a-z ]+) \| Ifc[A-Za-z]+ \| Name (equal|differs) \| ObjectType (equal|differs)$' "$f" | sed 's/^/names: /' || true
      # The project, its site and its building: which of their texts are Revit's (RE-646).
      grep -E '^ +[0-9]+  top of the tree \| Ifc(Project|Site|Building) \| (Name|Description|ObjectType|LongName|Phase) (equal|differs)$' "$f" | sed 's/^/names: /' || true
      # How an ObjectType that differs relates to Revit's (#1472), in fixed words and Revit's
      # codes of languages (RE-622).
      grep -E "^ +[0-9]+  (system family|family instance|[a-z ]+) \\| Ifc[A-Za-z]+ \\| ObjectType pattern: (rvt-rs writes none|Revit writes none|case only|spacing or punctuation only|Revit's is the type part of rvt-rs's|rvt-rs's is the type part of Revit's|Revit's extends rvt-rs's|rvt-rs's extends Revit's|same family, other type|other family, same type|same built-in family, in [A-Z/]{3,51} here and [A-Z/]{3,51} there|other)$" "$f" | sed 's/^/names: /' || true
    done
    for f in "$dir"ground_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^ground in all: (Revit's export has none|only (Revit|rvt-rs)'s|every corner (within (0\.01 mm|1 mm|5 cm)|further than 5 cm) of the other's surface, the area (within (a millionth|0\.01%|1%)|off by more than 1%))$" "$f" || true
    done
    for f in "$dir"layer_sets_vs_ifc.txt; do
      [ -f "$f" ] || continue
      # Counts beside fixed words. The layer-count lines are named one by one:
      # the general form allows no capital before a colon, and dropped
      # "layer sets whose count differs from Revit's" until #1805.
      grep -E "^( +[0-9]+  [a-z][a-z ]*(: [A-Za-z',: ]+| = Revit's Family:Type)?| +[0-9]+  (layer sets whose count differs from Revit's|layer count: (Revit's export names no layers|rvt-rs fewer than Revit's|rvt-rs more than Revit's|every name rvt-rs writes is one of Revit's|Revit's names in order once its 0 thick layers are left out))|  [a-z ]+ within [0-9.]+ ft of Revit's: [0-9]+ of [0-9]+)$" "$f" | sed 's/^/layer sets: /' || true
    done
    # How close each door's and window's opening is to Revit's (#227, RE-93), as counts
    # beside the scorer's fixed titles, an IFC class and a fixed distance band, never a
    # Tag or a distance (its `--list` lines are not kept).
    for f in "$dir"opening_boxes_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^((unfilled )?openings in Revit's export: [0-9]+; in rvt-rs's: [0-9]+; both: [0-9]+|  Ifc[A-Za-z]+ (within [0-9.]+ ft|over 1 ft): [0-9]+)$" "$f" | sed 's/^/opening boxes: /' || true
    done
    for f in "$dir"class_sets_vs_ifc.txt; do
      [ -f "$f" ] || continue
      awk '/^extra in rvt-rs.s export, by class:$/ { extra = 1; next }
           /^(Revit.s|rvt-rs.s) export: [0-9]+ paired elements and spaces, [0-9]+ untagged and [0-9]+ repeated Tags left out$/ { print "class sets: " $0; next }
           !extra && /^Ifc[A-Za-z0-9]+ +[0-9]+ +[0-9]+ +[0-9]+ +[0-9]+  (Ifc[A-Za-z0-9]+ [0-9]+(, Ifc[A-Za-z0-9]+ [0-9]+)*)?$/ { print "class sets: " $0; next }
           extra && /^Ifc[A-Za-z0-9]+ +[0-9]+$/ { print "class sets extra: " $0; next }
           { extra = 0 }' "$f"
    done
    for f in "$dir"global_ids_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(elements: \{((\"not in Revit's export\"|\"GlobalId = Revit's\"|'differs'): [0-9]+(, )?)*\}|storeys: [0-9]+ of [0-9]+ equal Revit's|storeys whose GlobalId is one of Revit's: [0-9]+ of [0-9]+|(IfcProject|IfcSite|IfcBuilding): [0-9]+ of [0-9]+ equal Revit's|spaces: [0-9]+ of [0-9]+ equal one of Revit's)$" "$f" | sed 's/^/global ids: /' || true
    done
    # The local axes of the doors and windows against Revit's (RE-347,
    # tools/re/door_axes_vs_ifc.py): counts beside fixed words. Its `exit N`
    # line stays, as a `door axes:` line, so a crash is told from a model
    # that was not checked, and a rule-placed element that differs (exit 1).
    for f in "$dir"door_axes_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E '^door axes: [A-Za-z0-9 _:.,;()=#<>/+-]+$' "$f" || true
      grep -E '^exit [0-9]+$' "$f" | sed -E 's/^exit ([0-9]+)$/door axes: exit \1/' || true
    done
    for f in "$dir"space_profiles_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E '^space profiles: [A-Za-z0-9 %.,:()-]+$' "$f" || true
    done
    for f in "$dir"space_kinds_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E '^space kinds: [A-Za-z0-9 _:.,;()=%/+-]+$' "$f" || true
      grep -E '^exit [0-9]+$' "$f" | sed -E 's/^exit ([0-9]+)$/space kinds: exit \1/' || true
    done
    for f in "$dir"space_overlaps_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^space overlaps: (upward|downward|every) faces?, [a-z ]+: [0-9]+ paired rooms, area within 0\.1% of Revit's on [0-9]+$" "$f" || true
    done
    # The saved-mesh bodies (mesh_bodies_vs_ifc), the record boxes left
    # (box_bodies_vs_ifc) and the per-class world-box agreement
    # (saved_meshes_vs_ifc): their totals and class rows, which are numbers
    # beside an IFC class name. The rows under a class, which name a family and
    # type, are dropped (RE-329).
    for f in "$dir"mesh_bodies_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(saved_graphics_mesh bodies scored: [0-9]+; in Revit's export [0-9]+|Ifc[A-Za-z0-9]+: [0-9]+ bodies, [0-9]+ scored by the smallest CRC-32 of their Tag|Ifc[A-Za-z0-9]+ +[0-9]+( +[0-9]+){5} +([0-9]+\.[0-9]+|nan|-)( +[0-9]+)?|decided by the fine tessellation \(both files write true curves\): [0-9]+ of [0-9]+ bodies)$" "$f" | sed 's/^/mesh bodies: /' || true
      grep -E "^(fine tessellation: IfcOpenShell mesher-linear-deflection [0-9.e-]+ m \(1e-5 ft\) and mesher-angular-deflection [0-9.]+ rad, both files; [0-9]+ of [0-9]+ bodies meshed in both, [0-9]+ of them meshed differently|fine (Ifc[A-Za-z0-9]+|total) +[0-9]+( +[0-9]+){8}  ([0-9]+\.[0-9]+|nan|inf) [0-9]+\.[0-9]+|fine change (Ifc[A-Za-z0-9]+|total) +[0-9]+( +[0-9]+){9}|fine bodies that miss 'ref on ours': [0-9]+)$" "$f" | sed 's/^/mesh bodies: /' || true
      grep -E "^shell readings: [0-9]+ volume outliers read shell by shell: [0-9]+ explained by inscribed end faces, [0-9]+ explained by faces Revit's export holds twice, [0-9]+ another reason, [0-9]+ unread$" "$f" | sed 's/^/mesh bodies: /' || true
    done
    for f in "$dir"box_bodies_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^(record-box bodies: [0-9]+; fill = Revit's body volume / its bounding box|Ifc[A-Za-z0-9]+ +[0-9]+( +[0-9]+){6} +([0-9]+\.[0-9]+|nan|-)|total +[0-9]+( +[0-9]+){6})$" "$f" | sed 's/^/box bodies: /' || true
      # Why each stayed a box: an IFC class, a count and the words of rvt-rs's own
      # `SavedMeshRefusal`, never a type or a Tag.
      grep -E "^left a (record|turned) box: Ifc[A-Za-z0-9]+ [0-9]+: [A-Za-z0-9_ ;:,()'-]+$" "$f" | sed 's/^/box bodies: /' || true
    done
    for f in "$dir"saved_meshes_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^((Ifc[A-Za-z0-9]+|total) +[0-9]+( +[0-9]+){5,6}|decided by the fine tessellation \(both files write true curves\): [0-9]+ of [0-9]+ elements)$" "$f" | sed 's/^/saved meshes: /' || true
      grep -E "^(fine tessellation: IfcOpenShell mesher-linear-deflection [0-9.e-]+ m \(1e-5 ft\) and mesher-angular-deflection [0-9.]+ rad, both files; [0-9]+ of [0-9]+ sampled elements meshed|fine (Ifc[A-Za-z0-9]+|total) +[0-9]+( +[0-9]+){7})$" "$f" | sed 's/^/saved meshes: /' || true
    done
    # What the MCP server answered about the model (#1327): the lines starting
    # `mcp answers:` are made of fixed words, numbers and IFC entity names (the
    # scorer's docstring); the lines under them with an element's id, name or
    # value start with spaces and are dropped. The `exit N` line stays, as an
    # `mcp answers:` line, so a crash (no verdict line) is told from a model
    # that was not scored.
    if [ -f "${dir}mcp_answers_vs_ifc.txt" ]; then
      grep -E '^(mcp answers: [A-Za-z0-9 _:.,;()=%/+-]+|exit [0-9]+)$' "${dir}mcp_answers_vs_ifc.txt" \
        | sed -E 's/^exit ([0-9]+)$/mcp answers: exit \1/' || true
    fi
    for f in "$dir"storeys_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^([0-9]+ elements, [0-9]+ not on a storey|against Revit's export:| +[0-9]+  Ifc[A-Za-z0-9]+| +[0-9]+  (same storey as Revit's|the storey of another of Revit's elements with its Tag|on no storey; Revit's is (a storey|another container)|on a storey; Revit contains it in <Ifc[A-Za-z0-9]+>|a different storey from Revit's)|  different, by type: Ifc[A-Za-z0-9]+ [0-9]+(, Ifc[A-Za-z0-9]+ [0-9]+)*|  different, by type, LevelBindSource and storeys from Revit's:| +[0-9]+  Ifc[A-Za-z0-9]+ [|] [a-z0-9_-]+ [|] ([+-]?[0-9]+|not in Revit's))$" "$f" | sed 's/^/storeys: /' || true
    done
    for f in "$dir"rooms_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E "^([0-9]+ elements in both files, [0-9]+ spaces| +[0-9]+  (in none, as in Revit's|(in Revit's space|in another space than Revit's|in a space, where Revit has none|in no space, where Revit has one): Ifc[A-Za-z0-9]+ [0-9]+(, Ifc[A-Za-z0-9]+ [0-9]+)*))$" "$f" | sed 's/^/rooms: /' || true
    done
    # The IFC4 schema's findings on the export (#1430), as counts: the number
    # of findings of the default validation and of the EXPRESS rules check,
    # and for each kind of rule finding its count beside the entity and rule
    # that name it (`IfcShapeRepresentation.CorrectItemsForType`), never the
    # message, which holds the instances. Only the lines of the validation and
    # rules sections are read, up to the property sets. A check skipped for
    # the file's size keeps its line, and a rules check that left no count (it
    # timed out, or did not read the file) says `not read`, so a model it did
    # not cover is told from one it passed.
    for f in "$dir"schema.txt; do
      [ -f "$f" ] || continue
      awk '/^validate: skipped, over [0-9]+ MB$/ { print "schema: " $0; section = ""; next }
           $0 == "validate:" { section = "validate"; next }
           $0 == "rules:" { section = "rules"; rules_seen = 1; next }
           $0 == "arity:" { section = ""; next }
           $0 == "property sets:" { exit }
           section == "validate" && /^findings [0-9]+$/ { print "schema validate: " $0; next }
           section == "rules" && /^findings [0-9]+$/ { print "schema rules: " $0; rules_counted = 1; next }
           section == "rules" && /^[0-9]+ Ifc[A-Za-z0-9]+ Ifc[A-Za-z0-9]+\.[A-Za-z0-9]+:/ {
             split($0, parts, ":"); print "schema rules: " parts[1]; next }
           section != "" && /^unreadable:/ {
             if (section == "rules") rules_counted = 1
             print "schema " section ": not read" }
           END { if (rules_seen && !rules_counted) print "schema rules: not read" }' "$f"
    done
    # How many walls stand at Revit's base and top (tools/re/wall_heights_vs_ifc.py,
    # RE-257, RE-351): counts beside the scorer's fixed group words. The offset
    # between the two files' heights, and the `tag:`, `wall`, `cutter`,
    # `crossed`, `over` and `slab` lines, which carry a Tag or a height, are
    # dropped. Its `exit N` line stays, as a `wall heights:` line.
    for f in "$dir"wall_heights_vs_ifc.txt; do
      [ -f "$f" ] || continue
      sed -nE 's/^walls in both files: ([0-9]+) \(rvt-rs ([0-9]+), Revit ([0-9]+)\); offset -?[0-9.]+ ft$/wall heights: walls in both files \1 (rvt-rs \2, Revit \3)/p' "$f"
      grep -E "^(no wall in both files|cut by the [0-9]+ floors, roofs and footings whose plan box overlaps the wall:|exit [0-9]+)$" "$f" | sed 's/^/wall heights: /' || true
      grep -E "^  (base and top Revit's|base Revit's, top not|top Revit's, base not|neither Revit's|misses in the (same|other) storey|floors, roofs and footings with base (Revit|not Revit)'s and top (Revit|not Revit)'s|(base|top): (cut and Revit's|cut, not Revit's|uncut, Revit cuts|uncut and Revit's)): [0-9]+$" "$f" | sed 's/^  /wall heights: /' || true
    done
    # The wall bodies against Revit's export, per class of wall (#1534): the
    # scorer's summary rows, which are counts and distances.
    for f in "$dir"wall_bodies_vs_ifc.txt; do
      [ -f "$f" ] || continue
      grep -E '^(faces \(across\)|ends \(along\)), (axis-parallel|angled|curved): [0-9]+ walls; within [0-9. ft:]+; max [0-9.]+ ft$' "$f" | sed 's/^/wall bodies: /' || true
    done
    # The language the file was last saved in (RE-622), as Revit's three-letter code: the names
    # of built-in families follow it, and are English where it isn't read.
    if [ -f "${dir}info.json" ]; then
      python3 -I -c 'import json, re, sys
locale = json.load(open(sys.argv[1])).get("locale")
known = isinstance(locale, str) and re.fullmatch("[A-Z]{3}", locale)
print("names: language last saved in: " + (locale if known else "not read" if not locale else "another form"))' \
        "${dir}info.json" 2> /dev/null || echo "names: language last saved in: no info"
    fi
    # Which source drew each body (#1534), as counts: a source name in a
    # restricted alphabet and a number, so a moved export can be attributed.
    if [ -f "${dir}diagnostics.json" ]; then
      python3 -I -c 'import json, re, sys
for name, count in sorted(((json.load(open(sys.argv[1])).get("exported") or {}).get("body_sources") or {}).items()):
    if re.fullmatch(r"[a-z0-9_]+", name) and isinstance(count, int):
        print(f"body sources: {name} {count}")' "${dir}diagnostics.json" 2> /dev/null \
        || echo "body sources: not read"
    fi
  } > "$RUNNER_TEMP/counts.txt"
  find "$dir" -mindepth 1 ! -name ifc.sha256 -delete
  mv "$RUNNER_TEMP/counts.txt" "${dir}counts.txt"
  echo "$(basename "$dir"): $(wc -l < "${dir}counts.txt" | tr -d ' ') count lines kept"
done
