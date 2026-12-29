#!/bin/bash
# restack.sh TREE NEW MESSAGE-FILE: moves the uncommitted work of TREE from its HEAD onto commit NEW. Lists conflicts.
set -u
B=$(cd "$(dirname "$0")" && pwd); MSG=$(realpath "$3"); cd "$1" || exit; NEW=$2; OLD=$(git rev-parse HEAD)
V=$("$B/snapall.sh" "$MSG"); echo "$(date -u +%T) $1 OLD=$OLD V=$V NEW=$NEW" | tee -a /tmp/restack.log
T=$(git merge-tree --write-tree --merge-base="$OLD" "$NEW" "$V"); echo "$T" | grep CONFLICT
git update-ref --no-deref HEAD "$NEW"; git read-tree --reset -u "$(echo "$T" | head -1)"; git read-tree "$NEW"
for f in $(rg -l '^<<<<<<<' src docs scripts); do echo "=== $f"; awk '/^<<<<<<</{p=1} p{print FNR": "$0} /^>>>>>>>/{p=0}' "$f"; done
