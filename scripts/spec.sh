#!/usr/bin/env bash
# Writes or checks the contract interface snapshot, spec/treasury.json.
#
#   ./scripts/spec.sh            # regenerate it from the built Wasm
#   ./scripts/spec.sh --check    # fail, with a diff, if it is out of date
#
# Build the contract first (`stellar contract build`). `make spec` and
# `make spec-check` do both. Entries are sorted by kind and name, because
# their order in the Wasm has no meaning and can change between builds.
set -euo pipefail
cd "$(dirname "$0")/.."

WASM=target/wasm32v1-none/release/stellarsafe_treasury.wasm
SPEC=spec/treasury.json

generate() {
  stellar contract info interface --wasm "$WASM" --output json-formatted |
    jq 'sort_by(keys[0], .[keys[0]].name)'
}

case "${1:-}" in
  "")
    NEW=$(generate)
    mkdir -p "$(dirname "$SPEC")"
    printf '%s\n' "$NEW" > "$SPEC"
    echo "wrote $SPEC"
    ;;
  --check)
    NEW=$(generate)
    if ! printf '%s\n' "$NEW" | diff -u --label "$SPEC (committed)" --label "built Wasm" "$SPEC" -; then
      echo >&2
      echo "The contract interface differs from $SPEC." >&2
      echo "If the change is intended, run 'make spec', commit the result and follow" >&2
      echo "\"Changing the interface\" in CONTRIBUTING.md." >&2
      exit 1
    fi
    echo "$SPEC matches the built Wasm"
    ;;
  *)
    echo "usage: spec.sh [--check]" >&2
    exit 2
    ;;
esac
