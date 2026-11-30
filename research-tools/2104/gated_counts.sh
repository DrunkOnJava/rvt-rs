#!/bin/bash
# #2214 outcome 3: Revit's vertices beyond 0.001 ft of rvt-rs's surface, per moved body, base vs head,
# on the four BIM4LCA housing building files and Snowdon Towers Architectural, from the kept
# exports of one Measure run. Usage: gated_counts.sh <run id>
set -u
RUN=$1
S=${SCRATCH:?set SCRATCH to a working folder}
R=${RVT_RS:?set RVT_RS to the repository}
H=$S/housing-revit
OUT=$S/gated-$RUN
mkdir -p "$OUT"
count() { # <label> <base.ifc> <head.ifc> <revit.ifc>
  uv run --no-project --with ifcopenshell==0.9.0.post1 --with numpy python3 -I "$S/snowdon_count.py" "$R" "$2" "$3" "$4" > "$OUT/count-$1.out" 2>&1
  echo "count $1 rc=$? $(grep -E '^moved' "$OUT/count-$1.out")"
}
for m in concrete-as-built concrete-permit timber-as-built timber-permit; do
  for side in base head; do
    gh run download "$RUN" --repo DrunkOnJava/rvt-rs -D "$OUT/$side-$m" -n "measure-$side-housing-$m" > /dev/null 2>&1 || echo "download $side $m failed"
  done
  case $m in
    concrete-as-built) rv=ARK_NordicLCA_Housing_Concrete_As-Built_Revit.ifc ;;
    concrete-permit) rv=ARK_NordicLCA_Housing_Concrete_BuildingPermit_Revit.ifc ;;
    timber-as-built) rv=ARK_NordicLCA_Housing_Timber_As-Built_Revit.ifc ;;
    timber-permit) rv=ARK_NordicLCA_Housing_Timber_BuildingPermit_Revit.ifc ;;
  esac
  count "$m" "$OUT/base-$m/nordic-housing-$m/model.ifc" "$OUT/head-$m/nordic-housing-$m/model.ifc" "$H/ifc/$rv"
done
for side in base head; do
  gh run download "$RUN" --repo DrunkOnJava/rvt-rs -D "$OUT/$side-samples" -n "measure-$side-samples-2024-2099" > /dev/null 2>&1 || echo "download $side samples failed"
done
count snowdon "$OUT/base-samples/sample-2024-snowdon_towers_sample_architectural/model.ifc" \
  "$OUT/head-samples/sample-2024-snowdon_towers_sample_architectural/model.ifc" \
  "$R/_corpus_candidates/snowdon/Snowdon Towers Sample Architectural_IFC4.ifc"
echo done
