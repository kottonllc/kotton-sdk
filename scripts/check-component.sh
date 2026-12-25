#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Fails unless the file is a WebAssembly component. A core module differs in the last
# four of these eight bytes.
set -euo pipefail

file="${1:?usage: check-component.sh <file.wasm>}"
want="0061736d0d000100"
got="$(head -c 8 -- "$file" | od -An -v -tx1 | tr -d ' \n')"

if [ "$got" != "$want" ]; then
    echo "check-component: $file starts with '$got', not '$want'" >&2
    exit 1
fi
echo "check-component: $file is a component ($(wc -c < "$file") bytes)"
