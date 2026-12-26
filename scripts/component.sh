#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Fails unless the file is a WebAssembly component that reaches no interface of the
# contract but two: the window it draws on, and the person's files. The first check is the
# kit's own: a core module differs in the last four of these eight bytes.
#
#   scripts/component.sh <file.wasm>
set -euo pipefail

file="${1:?usage: component.sh <file.wasm>}"
want="0061736d0d000100"
got="$(head -c 8 -- "$file" | od -An -v -tx1 | tr -d ' \n')"
if [ "$got" != "$want" ]; then
    echo "component: $file starts with '$got', not '$want'" >&2
    exit 1
fi

# The file also holds each interface's name with a function's after it.
other="$(grep -aoE 'kotton:app/[A-Za-z0-9-]+' -- "$file" | sort -u \
    | grep -vE '^kotton:app/(files|surface)(-|$)' | paste -sd' ' || true)"
if [ -n "$other" ]; then
    echo "component: $file also reaches $other" >&2
    exit 1
fi
echo "component: $file is a component ($(wc -c < "$file") bytes) and reaches the person's files and its window"
