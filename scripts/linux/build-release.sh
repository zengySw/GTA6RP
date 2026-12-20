#!/usr/bin/env bash
# Build the Linux x86_64 release bundle and the update package.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

host="$(rustc -vV | sed -n 's/^host: //p')"
if [[ "$host" != x86_64-*linux* ]]; then
    echo "build-release.sh needs an x86_64 Linux host, got: ${host:-unknown}" >&2
    exit 1
fi

if ! command -v python3 >/dev/null 2>&1; then
    echo "python3 is required to build the update package" >&2
    exit 1
fi

target_dir="${CARGO_TARGET_DIR:-$root/target}"
version="$(sed -n 's/^version = "\([^"]*\)"/\1/p' Cargo.toml | head -n1)"
bundle="$root/dist/gta6rp-linux-x86_64"

cargo build --locked --release -p gta6rp-launcher -p gta6rp-updater

rm -rf "$bundle"
install -d "$bundle"
install -m 0755 "$target_dir/release/gta6rp-launcher" "$bundle/gta6rp-launcher"
install -m 0755 "$target_dir/release/gta6rp-updater" "$bundle/gta6rp-updater"
install -m 0644 packaging/linux/dreamrp.desktop "$bundle/dreamrp.desktop"
install -m 0644 apps/launcher/ui/assets/icons/app-icon.svg "$bundle/gta6rp.svg"

tar -C "$root/dist" -czf "$root/dist/gta6rp-linux-x86_64-$version.tar.gz" gta6rp-linux-x86_64

python3 scripts/linux/package-update.py \
    --output "$root/dist/gta6rp-linux-x86_64-update.zip" \
    "$bundle/gta6rp-launcher" \
    "$bundle/gta6rp-updater"

echo "release bundle: $bundle"
echo "archive: $root/dist/gta6rp-linux-x86_64-$version.tar.gz"
