#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

# Cargo orders workspace packages by dependency and verifies them together.
# The host needs workspace-only security patches. See vendor/README.md.
cargo publish --locked \
  -p aingle_wasmer_bytes \
  -p aingle_wasmer_common \
  -p aingle_wasmer_codec \
  -p aingle_wasmer_guest \
  "$@"
