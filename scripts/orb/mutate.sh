#!/bin/bash
# Usage: mutate.sh COMMIT MUTATIONS TESTS...  Each line of MUTATIONS: file<TAB>old<TAB>new.
# KIND=--lib tests the library instead of the program.
# Runs the tests on a copy of COMMIT with one rule removed; every line must end in FAILED.
set -u
repo=$PWD copy=/tmp/mutants; commit=$1; list=$(realpath "$2"); shift 2
run() { (cd "$copy" && SELA_REQUIRE_GPU=1 CARGO_TARGET_DIR=/tmp/mutants-target nice -n 19 cargo test --locked ${KIND:---bin sela} -- "$@" >/tmp/mutant.log 2>&1)
  echo "$name => $(rg -o '^test .* FAILED|^error.*' /tmp/mutant.log | head -3 | tr '\n' ' ' || true) [$(rg -o 'test result: \w+' /tmp/mutant.log)]"; }
fresh() { rm -rf "$copy"; mkdir -p "$copy"; git archive "$commit" | tar -C "$copy" -xf -
  # Cargo compares times: a file put back must look newer than the last mutant's build.
  find "$copy/src" -name '*.rs' -exec touch {} +
  mkdir -p "$copy/.amp/in"; ln -sfn "$repo/.amp/in/ffmpeg" "$copy/.amp/in/ffmpeg"; }
fresh; name="unchanged (must be ok)"; run "$@"
while IFS=$'\t' read -r file old new; do
  fresh
  OLD=$old NEW=$new python3 -I - "$copy/$file" <<'PY' || { echo "NO MATCH $file: $old"; continue; }
import os, sys, pathlib
p = pathlib.Path(sys.argv[1]); s = p.read_text(); o = os.environ["OLD"]
assert s.count(o) == 1, s.count(o)
p.write_text(s.replace(o, os.environ["NEW"]))
PY
  name="$file: $old"; run "$@"
done < "$list"
echo DONE
