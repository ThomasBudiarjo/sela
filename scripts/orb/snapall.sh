#!/bin/bash
# Prints a commit of the whole working tree on top of HEAD, message from $1. Index and HEAD stay.
set -eu
export GIT_INDEX_FILE=$(mktemp -u /tmp/snapidx.XXXX)
git read-tree HEAD; git add -A
git -c user.name=thomasbudiarjo -c user.email=thomasbudiarjo@gmail.com commit-tree "$(git write-tree)" -p HEAD -F "$1"
rm -f "$GIT_INDEX_FILE"
