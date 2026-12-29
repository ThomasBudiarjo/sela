#!/bin/bash
# calm.sh TREE LOG CARGO-ARGS...: cargo on one processor at the lowest priority, so timed native scripts can run beside it. LOG ends with CALMDONE.
cd "$1" || exit; log=$2; shift 2
exec > "$log" 2>&1
taskset -c 3 nice -n 19 cargo "$@"
echo CALMDONE
