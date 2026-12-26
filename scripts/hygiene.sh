#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Refuses a Rust file or script with no licence line, and record and tracker ids, sprint
# numbers, dates and two history phrases anywhere. It matches words, not meaning.
#
# A letter in brackets keeps a pattern from matching its own line here.
set -euo pipefail
cd "$(dirname "$0")/.."

mapfile -d '' -t files < <(git ls-files -z --cached --others --exclude-standard \
    -- ':!LICENSE' ':!Cargo.lock')
if [ "${#files[@]}" -eq 0 ]; then
    echo "hygiene: no files to read" >&2
    exit 1
fi

failed=0

for file in "${files[@]}"; do
    case "$file" in
        *.rs | *.sh)
            if ! head -n 2 "$file" | grep -qF 'SPDX-License-Identifier: AGPL-3.0-or-later'; then
                echo "hygiene: $file has no licence line" >&2
                failed=1
            fi
            ;;
    esac
done

# refuse <what> <pattern>
refuse() {
    local what="$1" pattern="$2" status=0
    grep -nHIiE -e "$pattern" -- "${files[@]}" || status=$?
    case "$status" in
        0) echo "hygiene: $what" >&2; failed=1 ;;
        1) ;;
        *) echo "hygiene: could not search for: $what" >&2; exit "$status" ;;
    esac
}

# Six digits are a colour, and no tracker here has counted that far.
refuse "a record or tracker id" \
    '\b([D]EC|[T]ASK|[I]DEA|[R]FC)-[a-z0-9]|(^|[^&[:alnum:]])#[0-9]{1,5}\b|\b[R]FC[ -]?[0-9]{4}'
refuse "a sprint number" '\b[s]print [0-9]'
refuse "a date or a history note" '\b20[0-9]{2}[-/][0-9]{1,2}\b|\b[u]sed to\b|\b[p]reviously\b'

if [ "$failed" -eq 0 ]; then
    echo "hygiene: ${#files[@]} files clean"
fi
exit "$failed"
