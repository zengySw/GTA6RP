#!/usr/bin/env bash
# Run the launcher from the workspace during development.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
exec cargo run --manifest-path "$root/Cargo.toml" -p gta6rp-launcher -- "$@"
