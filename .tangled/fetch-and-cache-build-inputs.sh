#!/usr/bin/env bash
set -euo pipefail

nix build --quiet --no-link --print-build-logs "$@"

if [ -z "${CACHIX_AUTH_TOKEN:-}${CACHIX_SIGNING_KEY:-}" ]; then
  echo "This run has no Cachix credentials, so nothing is uploaded."
  exit 0
fi

nix build --no-link --print-out-paths "$@" |
  nix shell --inputs-from . nixpkgs#cachix --command cachix push sottomano-tangled
