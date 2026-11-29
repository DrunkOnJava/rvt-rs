#!/usr/bin/env bash
# Run the real-file, CLI, contract and hardening targets of
# tools/ci/test-targets.txt whose declared corpora are available.
#
# Usage:
#   tools/ci/verify-real-files.sh [--check-only | --dry-run] [--include-local] [cargo test options...]
#   e.g. tools/ci/verify-real-files.sh --profile ci
#
# Options:
#   --check-only     validate tools/ci/test-targets.txt and tests/integration/main.rs, then exit.
#   --dry-run        validate the manifest, print what this environment would run, then exit.
#   --include-local  also include `local` targets and `local=` tests (or set RVT_INCLUDE_LOCAL=1).
#
# Corpus selection and no-silent-skip enforcement:
#   Each target declares the hosted corpora it reads via `corpus=...` (default
#   `none`). Targets whose declared corpora are all absent are omitted instead
#   of running only to print `skipping:` and pass green; `local` targets and
#   `local=` tests (files/env vars never fetched on GitHub Actions CI runners)
#   are omitted unless --include-local or RVT_INCLUDE_LOCAL=1 is set. Mixed
#   targets also scope per-corpus tests via `needs:<corpus>=...`, so every
#   selected test has its declared corpus available.
#
#   When RVT_REQUIRE_CORPUS=1 (or `true`) is set, test output is captured
#   (`--success-output immediate` under cargo-nextest, `--show-output` under
#   cargo test) and any unexpected skip line fails the run loudly.
#
# Every tests/*.rs file is a module of one test binary, `integration` (C6):
# 77 binaries took 118 s of build time where one takes 13 s. A target is its
# module, so its tests are named `<target>::<test>`.
#
# With cargo-nextest installed (CI installs it), every target runs in one
# `cargo nextest run`, each test in its own process as before, exclusions as a
# filterset scoped to their module, and `--profile X` passed on as
# `--cargo-profile X`. Without it, or with RVT_NO_NEXTEST=1, `cargo test`
# runs the same tests, chosen by exact name.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
manifest="$root/tools/ci/test-targets.txt"
merged="$root/tests/integration/main.rs"

check_only=0
dry_run=0
include_local=0
case "${RVT_INCLUDE_LOCAL:-}" in
  1 | true) include_local=1 ;;
esac
require_corpus=0
case "${RVT_REQUIRE_CORPUS:-}" in
  1 | true) require_corpus=1 ;;
esac

cargo_args=()
while [ $# -gt 0 ]; do
  case "$1" in
    --check-only) check_only=1; shift ;;
    --dry-run) dry_run=1; shift ;;
    --include-local) include_local=1; shift ;;
    *) cargo_args+=("$1"); shift ;;
  esac
done

listed=$(awk '!/^[[:space:]]*#/ && NF >= 2 {print $2}' "$manifest" | sort)
present=$(for f in "$root"/tests/*.rs; do basename "$f" .rs; done | sort)
modules=$(sed -n 's/^mod \([a-z0-9_]*\);$/\1/p' "$merged" | sort)
dupes=$(printf '%s\n' "$listed" | uniq -d)
missing=$(comm -13 <(printf '%s\n' "$listed") <(printf '%s\n' "$present"))
stale=$(comm -23 <(printf '%s\n' "$listed") <(printf '%s\n' "$present"))
unmerged=$(comm -13 <(printf '%s\n' "$modules") <(printf '%s\n' "$present"))
gone=$(comm -23 <(printf '%s\n' "$modules") <(printf '%s\n' "$present"))
if [ -n "$dupes$missing$stale$unmerged$gone" ]; then
  [ -n "$missing" ] && echo "not classified in tools/ci/test-targets.txt: $missing" >&2
  [ -n "$stale" ] && echo "listed but not in tests/: $stale" >&2
  [ -n "$dupes" ] && echo "listed twice: $dupes" >&2
  [ -n "$unmerged" ] && echo "not a module of tests/integration/main.rs: $unmerged" >&2
  [ -n "$gone" ] && echo "a module of tests/integration/main.rs but not in tests/: $gone" >&2
  exit 1
fi

is_valid_corpus() {
  case "$1" in
    none | samples | project | nordic | r2025 | sample-projects | family-2014 | family-blend) return 0 ;;
    *) return 1 ;;
  esac
}

corpus_in_csv() {
  local needle="$1"
  local csv="$2"
  case ",$csv," in
    *",$needle,"*) return 0 ;;
    *) return 1 ;;
  esac
}

corpus_available() {
  case "$1" in
    none) return 0 ;;
    samples)
      [ -n "${RVT_SAMPLES_DIR:-}" ] || { [ -z "${RVT_SAMPLES_DIR+x}" ] && [ -d "$root/_corpus/examples/Autodesk" ]; }
      ;;
    project)
      [ -n "${RVT_PROJECT_CORPUS_DIR:-}" ] || { [ -z "${RVT_PROJECT_CORPUS_DIR+x}" ] && [ -d "$root/_project_corpus/Revit" ]; }
      ;;
    nordic) [ -n "${RVT_NORDIC_LCA_DIR:-}" ] ;;
    r2025) [ -n "${RVT_R2025_DIR:-}" ] ;;
    sample-projects) [ -n "${RVT_SAMPLE_PROJECTS_DIR:-}" ] ;;
    family-2014) [ -n "${RVT_FAMILY_2014_DIR:-}" ] ;;
    family-blend) [ -n "${RVT_FAMILY_BLEND_DIR:-}" ] ;;
    *) return 1 ;;
  esac
}

# Validate manifest syntax and classify targets.
targets=()
skips=()
omitted_local=()
omitted_absent=()
line_no=0
manifest_err=0

while IFS= read -r raw_line || [ -n "$raw_line" ]; do
  line_no=$((line_no + 1))
  raw_line="${raw_line%$'\r'}"
  case "$raw_line" in
    "" | \#* | [[:space:]]\#*) continue ;;
  esac
  # Strip leading/trailing whitespace check for blank lines.
  trimmed=$(printf '%s' "$raw_line" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
  [ -z "$trimmed" ] && continue

  # Split whitespace-separated fields (manifest tokens hold no spaces).
  # shellcheck disable=SC2206
  fields=($trimmed)
  if [ "${#fields[@]}" -lt 2 ]; then
    echo "tools/ci/test-targets.txt:$line_no: expected '<class> <target> [options...]'" >&2
    manifest_err=1
    continue
  fi
  class="${fields[0]}"
  target="${fields[1]}"
  case "$class" in
    real | cli | contract | hardening | local) ;;
    *)
      echo "tools/ci/test-targets.txt:$line_no: unknown class '$class' for target '$target'" >&2
      manifest_err=1
      continue
      ;;
  esac

  corpus_csv=""
  target_skips=()
  target_locals=()
  target_needs=()

  idx=2
  while [ "$idx" -lt "${#fields[@]}" ]; do
    tok="${fields[$idx]}"
    idx=$((idx + 1))
    case "$tok" in
      corpus=*)
        val="${tok#corpus=}"
        if [ "$class" = "local" ]; then
          echo "tools/ci/test-targets.txt:$line_no: local target '$target' must not declare corpus=" >&2
          manifest_err=1
          continue
        fi
        if [ -z "$val" ]; then
          echo "tools/ci/test-targets.txt:$line_no: empty corpus= on '$target'" >&2
          manifest_err=1
          continue
        fi
        corpus_csv="$val"
        IFS=',' read -r -a cnames <<< "$val"
        for cname in "${cnames[@]}"; do
          if ! is_valid_corpus "$cname"; then
            echo "tools/ci/test-targets.txt:$line_no: unknown corpus '$cname' on '$target'" >&2
            manifest_err=1
          fi
        done
        ;;
      skip=*)
        val="${tok#skip=}"
        if [ -z "$val" ]; then
          echo "tools/ci/test-targets.txt:$line_no: empty skip= on '$target'" >&2
          manifest_err=1
          continue
        fi
        IFS=',' read -r -a names <<< "$val"
        for name in "${names[@]}"; do
          [ -z "$name" ] && { echo "tools/ci/test-targets.txt:$line_no: empty skip entry on '$target'" >&2; manifest_err=1; continue; }
          target_skips+=("$name")
        done
        ;;
      local=*)
        val="${tok#local=}"
        if [ "$class" = "local" ]; then
          echo "tools/ci/test-targets.txt:$line_no: local target '$target' must not declare local=" >&2
          manifest_err=1
          continue
        fi
        if [ -z "$val" ]; then
          echo "tools/ci/test-targets.txt:$line_no: empty local= on '$target'" >&2
          manifest_err=1
          continue
        fi
        IFS=',' read -r -a names <<< "$val"
        for name in "${names[@]}"; do
          [ -z "$name" ] && { echo "tools/ci/test-targets.txt:$line_no: empty local entry on '$target'" >&2; manifest_err=1; continue; }
          target_locals+=("$name")
        done
        ;;
      needs:*=*)
        if [ "$class" = "local" ]; then
          echo "tools/ci/test-targets.txt:$line_no: local target '$target' must not declare needs:" >&2
          manifest_err=1
          continue
        fi
        need_rest="${tok#needs:}"
        need_corpus="${need_rest%%=*}"
        need_val="${need_rest#*=}"
        if [ "$need_corpus" = "none" ] || ! is_valid_corpus "$need_corpus"; then
          echo "tools/ci/test-targets.txt:$line_no: invalid needs:<corpus> '$need_corpus' on '$target'" >&2
          manifest_err=1
          continue
        fi
        if [ -z "$need_val" ]; then
          echo "tools/ci/test-targets.txt:$line_no: empty needs:$need_corpus= on '$target'" >&2
          manifest_err=1
          continue
        fi
        target_needs+=("$need_corpus:$need_val")
        ;;
      *)
        echo "tools/ci/test-targets.txt:$line_no: unknown option '$tok' on '$target'" >&2
        manifest_err=1
        ;;
    esac
  done

  if [ "$class" != "local" ] && [ -z "$corpus_csv" ]; then
    corpus_csv="none"
  fi

  # Verify every needs:<corpus> is declared in corpus=.
  for entry in ${target_needs[@]+"${target_needs[@]}"}; do
    need_corpus="${entry%%:*}"
    if ! corpus_in_csv "$need_corpus" "$corpus_csv"; then
      echo "tools/ci/test-targets.txt:$line_no: '$target' uses needs:$need_corpus= without listing '$need_corpus' in corpus=$corpus_csv" >&2
      manifest_err=1
    fi
  done

  if [ "$class" = "local" ]; then
    if [ "$include_local" -eq 1 ]; then
      targets+=("$target")
      for name in ${target_skips[@]+"${target_skips[@]}"}; do
        skips+=("$target $name")
      done
    else
      omitted_local+=("$target")
    fi
    continue
  fi

  # Check whether at least one declared corpus is available.
  any_avail=0
  IFS=',' read -r -a cnames <<< "$corpus_csv"
  for cname in "${cnames[@]}"; do
    if corpus_available "$cname"; then
      any_avail=1
      break
    fi
  done

  if [ "$any_avail" -eq 0 ]; then
    omitted_absent+=("$target($corpus_csv)")
    continue
  fi

  targets+=("$target")
  for name in ${target_skips[@]+"${target_skips[@]}"}; do
    skips+=("$target $name")
  done
  if [ "$include_local" -eq 0 ]; then
    for name in ${target_locals[@]+"${target_locals[@]}"}; do
      skips+=("$target $name")
    done
  fi
  for entry in ${target_needs[@]+"${target_needs[@]}"}; do
    need_corpus="${entry%%:*}"
    need_val="${entry#*:}"
    if ! corpus_available "$need_corpus"; then
      IFS=',' read -r -a names <<< "$need_val"
      for name in "${names[@]}"; do
        [ -z "$name" ] && continue
        skips+=("$target $name")
      done
    fi
  done
done < "$manifest"

if [ "$manifest_err" -ne 0 ]; then
  exit 1
fi

if [ "$check_only" -eq 1 ]; then
  echo "every tests/*.rs target is classified and merged"
  exit 0
fi

avail_list=()
for cname in none samples project nordic r2025 sample-projects family-2014 family-blend; do
  if corpus_available "$cname"; then
    avail_list+=("$cname")
  fi
done
avail_joined=$(IFS=','; printf '%s' "${avail_list[*]}")

echo "verify-real-files: corpora=[$avail_joined] selected=${#targets[@]} omitted_local=${#omitted_local[@]} omitted_absent_corpus=${#omitted_absent[@]} require_corpus=$require_corpus"

if [ "$dry_run" -eq 1 ]; then
  echo "selected targets (${#targets[@]}): ${targets[*]}"
  if [ "${#omitted_local[@]}" -gt 0 ]; then
    echo "omitted local targets (${#omitted_local[@]}): ${omitted_local[*]}"
  fi
  if [ "${#omitted_absent[@]}" -gt 0 ]; then
    echo "omitted absent-corpus targets (${#omitted_absent[@]}): ${omitted_absent[*]}"
  fi
  if [ "${#skips[@]}" -gt 0 ]; then
    echo "excluded test filters (${#skips[@]}):"
    for skip in "${skips[@]}"; do
      echo "  ${skip%% *}::*${skip#* }*"
    done
  fi
  exit 0
fi

if [ "${#targets[@]}" -eq 0 ]; then
  echo "no targets selected from tools/ci/test-targets.txt" >&2
  exit 1
fi

check_unexpected_skips() {
  local log_file="$1"
  local found
  found=$(awk '
    {
      line = $0
      sub(/\r$/, "", line)
      gsub(/\033\[[0-9;]*[A-Za-z]/, "", line)
      if (line ~ /^[ \t]*(skipping([: \t]|$)|skip:|SKIP:|skipped family releases|no corpus directories available; skipped )/ || line ~ /^[ \t]*│[ \t]*SKIP:/) {
        print NR ": " line
      }
    }
  ' "$log_file")
  if [ -n "$found" ]; then
    echo "::error::unexpected silent skip(s) detected while RVT_REQUIRE_CORPUS is set:" >&2
    printf '%s\n' "$found" >&2
    echo "Fix the missing corpus fixture or declare the local-only test/target in tools/ci/test-targets.txt." >&2
    return 1
  fi
  return 0
}

if command -v cargo-nextest > /dev/null 2>&1 && [ -z "${RVT_NO_NEXTEST:-}" ]; then
  args=()
  i=0
  while [ "$i" -lt "${#cargo_args[@]}" ]; do
    arg="${cargo_args[$i]}"
    case "$arg" in
      --profile)
        i=$((i + 1))
        args+=(--cargo-profile "${cargo_args[$i]}")
        ;;
      --profile=*)
        args+=(--cargo-profile "${arg#--profile=}")
        ;;
      *)
        args+=("$arg")
        ;;
    esac
    i=$((i + 1))
  done
  joined=$(printf '|%s' "${targets[@]}")
  filter="test(/^(${joined:1})::/)"
  if [ "${#skips[@]}" -gt 0 ]; then
    excluded=""
    for skip in "${skips[@]}"; do
      excluded+=" | (test(/^${skip%% *}::/) & test(${skip#* }))"
    done
    filter="$filter & not (${excluded:3})"
  fi
  if [ "$require_corpus" -eq 1 ]; then
    run_log=$(mktemp "${TMPDIR:-/tmp}/rvt-verify-real-files.XXXXXX")
    trap 'rm -f "$run_log"' EXIT
    status=0
    # tee, not a redirect then cat: a job killed by its timeout would otherwise
    # leave no test output in its log at all.
    cargo nextest run ${args[@]+"${args[@]}"} --success-output immediate --test integration -E "$filter" 2>&1 | tee "$run_log" || status=${PIPESTATUS[0]}
    skip_status=0
    check_unexpected_skips "$run_log" || skip_status=$?
    if [ "$status" -ne 0 ]; then
      exit "$status"
    fi
    exit "$skip_status"
  fi
  exec cargo nextest run ${args[@]+"${args[@]}"} --test integration -E "$filter"
fi

# libtest's filters match substrings, so `type_global_ids::` would also pick
# `door_type_global_ids::`; list the binary's tests and pass exact names.
listing=$(cargo test ${cargo_args[@]+"${cargo_args[@]}"} --test integration -- --list --format terse)
chosen=()
while IFS= read -r line; do
  name="${line%: test}"
  [ "$name" = "$line" ] && continue
  module="${name%%::*}"
  rest="${name#*::}"
  keep=""
  for target in "${targets[@]}"; do [ "$target" = "$module" ] && keep=1; done
  for skip in ${skips[@]+"${skips[@]}"}; do
    [ "${skip%% *}" = "$module" ] && [[ "$rest" == *"${skip#* }"* ]] && keep=""
  done
  [ -n "$keep" ] && chosen+=("$name")
done <<< "$listing"
# With no names, libtest would run every test, unit targets included.
if [ "${#chosen[@]}" -eq 0 ]; then
  echo "no test of the manifest's targets is in the integration binary" >&2
  exit 1
fi
echo "${#chosen[@]} tests chosen from ${#targets[@]} targets"
if [ "$require_corpus" -eq 1 ]; then
  run_log=$(mktemp "${TMPDIR:-/tmp}/rvt-verify-real-files.XXXXXX")
  trap 'rm -f "$run_log"' EXIT
  status=0
  cargo test ${cargo_args[@]+"${cargo_args[@]}"} --test integration -- --exact --show-output "${chosen[@]}" 2>&1 | tee "$run_log" || status=${PIPESTATUS[0]}
  skip_status=0
  check_unexpected_skips "$run_log" || skip_status=$?
  if [ "$status" -ne 0 ]; then
    exit "$status"
  fi
  exit "$skip_status"
fi
exec cargo test ${cargo_args[@]+"${cargo_args[@]}"} --test integration -- --exact "${chosen[@]}"
