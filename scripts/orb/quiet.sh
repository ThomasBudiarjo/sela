#!/bin/bash
# quiet.sh TREE OUT SCRIPT...: runs X11 scripts of a built TREE once no build or review test has run for 8 s.
tree=$1 out=$2; shift 2; mkdir -p "$out"; : > "$out/results.txt"
cd "$tree" || exit 1
for name in "$@"; do
  calm=0
  while ((calm < 8)); do
    if pgrep -f '/rustc |target[^ ]*/debug/deps/' >/dev/null; then calm=0; else calm=$((calm + 1)); fi
    sleep 1
  done
  code=0; timeout 900 python3 "scripts/$name-x11.py" --out "$out/$name" >"$out/$name.log" 2>&1 || code=$?
  echo "$name exit $code load $(cut -d' ' -f1 /proc/loadavg)" >> "$out/results.txt"
done
echo DONE >> "$out/results.txt"
