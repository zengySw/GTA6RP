#!/usr/bin/env bash
# Install a built Linux bundle for the current user (no root required).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bundle="${1:-$root/dist/gta6rp-linux-x86_64}"
data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
prefix="$data_home/gta6rp"
applications="$data_home/applications"
icons="$data_home/icons/hicolor/scalable/apps"

if [[ ! -x "$bundle/gta6rp-launcher" ]]; then
    echo "launcher not found in $bundle; run scripts/linux/build-release.sh first" >&2
    exit 1
fi

install -d "$prefix" "$applications" "$icons"
install -m 0755 "$bundle/gta6rp-launcher" "$prefix/gta6rp-launcher"
install -m 0755 "$bundle/gta6rp-updater" "$prefix/gta6rp-updater"
install -m 0644 "$bundle/gta6rp.svg" "$icons/gta6rp.svg"

# The desktop file id matches the Wayland app_id ("dreamrp") of the window, so
# compositors and docks associate the running window with this launcher.
launcher="$prefix/gta6rp-launcher"
# A quoted Exec argument follows the Desktop Entry spec escaping rules.
exec_arg="$(printf '%s' "$launcher" | sed -e 's/[\\"$`]/\\&/g' -e 's/%/%%/g')"
EXEC_ARG="$exec_arg" TRY_EXEC="$launcher" awk '
    /^Exec=/ { print "Exec=\"" ENVIRON["EXEC_ARG"] "\""; next }
    /^TryExec=/ { print "TryExec=" ENVIRON["TRY_EXEC"]; next }
    { print }
' "$bundle/dreamrp.desktop" > "$applications/dreamrp.desktop"
chmod 0644 "$applications/dreamrp.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$applications" >/dev/null 2>&1 || true
fi

echo "installed to $prefix"
echo "launch from the application menu or run: $launcher"
