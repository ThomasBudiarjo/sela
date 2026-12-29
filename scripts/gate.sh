#!/usr/bin/env bash
# The whole gate on Linux, in place of CI: format, clippy, all tests, the Windows
# cross-check, then the native scripts one after another on private X displays.
#
#   scripts/gate.sh               everything (about 30 minutes)
#   scripts/gate.sh video alerts  the checks, then only these scripts/*-x11.py
#   GATE_OUT=DIR scripts/gate.sh  logs and captures go to DIR (/tmp/sela-gate)
#
# Every step runs even when one before it failed. DIR/results.txt has one line a
# step and ends with PASS or FAIL. Do not edit sources before the first native
# script starts, nor build or edit those scripts before the end.
set -uo pipefail
cd "$(dirname "$0")/.." || exit
out=${GATE_OUT:-/tmp/sela-gate}
mkdir -p "$out"
results=$out/results.txt
: >"$results"
failed=0

step() {
  local name=$1 start=$SECONDS code=0
  shift
  "$@" >"$out/$name.log" 2>&1 || code=$?
  echo "$name exit $code $((SECONDS - start))s" | tee -a "$results"
  ((code == 0)) || failed=1
}

step fmt cargo fmt --all -- --check
step clippy cargo clippy --locked --all-targets -- -D warnings
step tests cargo test --locked --all-targets --no-fail-fast
step windows cargo check --locked --all-targets --target x86_64-pc-windows-gnu
step build cargo build --locked --bin sela --example seed_library

if (($# == 0)); then
  for script in scripts/*-x11.py; do
    script=${script#scripts/}
    set -- "$@" "${script%-x11.py}"
  done
fi
for name in "$@"; do
  step "$name" timeout 900 python3 "scripts/$name-x11.py" --out "$out/$name"
done

if ((failed)); then echo FAIL; else echo PASS; fi | tee -a "$results"
exit "$failed"
