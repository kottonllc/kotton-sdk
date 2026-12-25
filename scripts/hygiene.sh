#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Holds the text of this repository to what a reader of it alone can follow: no ids from
# another tracker, no names of the system's own programs, no history notes. Also holds
# the contract to carry nothing that takes a secret from the person.
#
# A letter in brackets keeps a pattern from matching its own line here.
set -euo pipefail
cd "$(dirname "$0")/.."

# The licence and the lockfile are not this repository's prose.
mapfile -d '' -t files < <(git ls-files -z --cached --others --exclude-standard \
    -- ':!LICENSE' ':!Cargo.lock')
if [ "${#files[@]}" -eq 0 ]; then
    echo "hygiene: no files to read" >&2
    exit 1
fi

failed=0

# refuse <what> <pattern> <file>...
refuse() {
    local what="$1" pattern="$2" status=0
    shift 2
    grep -nHIiE -e "$pattern" -- "$@" || status=$?
    case "$status" in
        0) echo "hygiene: $what" >&2; failed=1 ;;
        1) ;;
        *) echo "hygiene: could not search for: $what" >&2; exit "$status" ;;
    esac
}

refuse "a record or tracker id" \
    '\b([D]EC|[T]ASK|[I]DEA|[R]FC)-[a-z0-9]|(^|[^&[:alnum:]])#[0-9]+\b|[A]DVISORY\.md' "${files[@]}"
refuse "a sprint number" '\b[s]print [0-9]' "${files[@]}"
refuse "a history note" '\b20[0-9]{2}-[0-9]{2}\b|\b[u]sed to\b|\b[p]reviously\b' "${files[@]}"
refuse "a name of a host program or crate" \
    '\b([k]uid|[k]userd|[k]deviced|[k]vaultd|[k]inferd)\b|\b[c]ore/(app|wasm)\b|\b[k]otton-daemon\b' "${files[@]}"
refuse "a numbered article or principle" '\b([A]rticle|[P]rinciple) ([0-9]+|[ivx]+)\b' "${files[@]}"
refuse "a person's name on a device" "\b[a-z]+'s ([p]hone|[l]aptop|[d]esktop)\b" "${files[@]}"
refuse "a function or word for taking a secret, in the contract" \
    'create-identity|unlock|credential|passphrase' sdk/wit/*.wit

if [ "$failed" -eq 0 ]; then
    echo "hygiene: ${#files[@]} files clean"
fi
exit "$failed"
