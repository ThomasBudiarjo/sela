#!/bin/bash
# Gate of a commit in a worktree of its own (/tmp/gatetree), so work goes on here.
# Usage: gatetree.sh COMMIT [scripts...]   Results: /tmp/sela-gate2/results.txt
set -eu
repo=$(cd "$(dirname "$0")/../.." && pwd); tree=/tmp/gatetree; commit=$1; shift
cd "$repo"
if [ -d "$tree" ]; then git -C "$tree" checkout -q --force --detach "$commit"; git -C "$tree" clean -fdq
else git worktree add -q --detach "$tree" "$commit"; fi
if [ ! -d "$tree/target/debug" ]; then
  mkdir -p "$tree/target/debug"
  cp -al target/debug/deps "$tree/target/debug/deps"
  cp -a target/debug/.fingerprint target/debug/build "$tree/target/debug/"
  mkdir -p "$tree/target/x86_64-pc-windows-gnu/debug"
  cp -al target/x86_64-pc-windows-gnu/debug/deps "$tree/target/x86_64-pc-windows-gnu/debug/deps"
  cp -a target/x86_64-pc-windows-gnu/debug/.fingerprint target/x86_64-pc-windows-gnu/debug/build "$tree/target/x86_64-pc-windows-gnu/debug/"
fi
# rustc rewrites .d files in place: shared, a build here would tell cargo there what to watch.
find "$tree/target" -name '*.d' -links +1 -exec sh -c 'cp -p "$1" "$1.own" && mv "$1.own" "$1"' _ {} \;
mkdir -p "$tree/.amp/in"; ln -sfn "$repo/.amp/in/ffmpeg" "$tree/.amp/in/ffmpeg"
rm -f /tmp/sela-gate2/results.txt
GATE_OUT=/tmp/sela-gate2 exec "$tree/scripts/gate.sh" "$@"
