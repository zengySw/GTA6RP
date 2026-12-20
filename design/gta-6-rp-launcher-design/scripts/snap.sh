#!/usr/bin/env bash
# Build the prototype and take headless Firefox screenshots.
# Only the rendered prototype is captured, never the real desktop.
#
# Usage:
#   scripts/snap.sh <out-dir> [WIDTHxHEIGHT] [shot...]
#
# A shot is either a bare page name (e.g. `servers`) or `name=<query>`, e.g.
#   home-downloading='page=home&phase=downloading'
# Every shot gets `still` added automatically. Output: <out-dir>/<name>-<WxH>.png
# With no shots, all pages are captured. Set NO_BUILD=1 to reuse dist/. Set JOBS=n
# for parallel captures (default 4).
#
# Snapshot URL params (parsed in src/snapshot.ts):
#   still                    freeze animations, timers and live data (always added here)
#   dev                      show «Демо-состояния» in the account menu (never shipped)
#   page=<id>                home | servers | news | downloads | profile | settings | diagnostics |
#                            about | rules | support   (`updates` is an alias of downloads)
#   section=<id>             settings section: game | downloads | launcher | notifications
#   phase=<state>            play state: notInstalled | detecting | notFound | verifying | update |
#                            downloading | paused | installing | moving | ready | launching | queue |
#                            running | repair | error
#   interrupt=<why>          with phase=downloading: net | cdn | disk | signature | restart
#                            (restart = partial download found on start-up, Paused visual)
#   update=optional          with phase=update: optional update (Играть stays primary)
#   retries=<n>              with phase=error: n failed retries (2 → primary becomes «Проверить»)
#   progress=<0..1>          override task progress for the phase
#   task=<kind>              what a download is: install | update | repair
#   modal=<id>               article | close | error | install | move (alias folder) | cache | logout |
#                            whitelist | repair | stopGame | cancelDownload | uninstall | twofaOff | support
#   pick=<result>            install/move modal: folder returned by the system dialog is
#                            ok | nospace | readonly
#   menu=<id>                open a popover: server | account | notifications | status | launch | demo
#   auth=<view>              signed out: welcome | saved | signin | register | twofa | discord |
#                            confirm | forgot | forgotSent
#   autherr=<err>            auth error: password | locked | offline | register | code
#   toast=<tone>             show one sample toast: info | success | warn | error
#   server=<id>              selected server, e.g. ember (maintenance) or harbor (queue)
#   focus=<id>               server shown in the Servers detail panel (default: selected)
#   wl=pending               Mangrove whitelist application under review
#   selfupdate               launcher update downloaded, banner shown
#   packages=open            Downloads: client packages disclosure expanded
#   read=all                 all news and notifications read
#   net=offline              offline banner + offline states
#   loading                  skeleton states (home strip, servers list + detail, news)
#   q=<text>                 servers search query (q=zzz shows the empty state)
#   filter=<id>              servers filter: all | fav | chars | open
set -euo pipefail
cd "$(dirname "$0")/.."
out="${1:?usage: scripts/snap.sh <out-dir> [WxH] [shot...]}"
size="${2:-1440x900}"
shift $(( $# >= 2 ? 2 : 1 ))
shots=("$@")
[ ${#shots[@]} -eq 0 ] && shots=(home servers news downloads profile settings diagnostics about)
mkdir -p "$out"
[ "${NO_BUILD:-0}" = "1" ] || npm run build --silent >/dev/null
w="${size%x*}"; h="${size#*x}"
root="$PWD"

snap_one() {
  local spec="$1" name query profile
  if [[ "$spec" == *=* && "$spec" != page=* ]]; then name="${spec%%=*}"; query="${spec#*=}"; else name="$spec"; query="page=$spec"; fi
  profile="$(mktemp -d)"
  timeout 60 firefox --headless --no-remote --profile "$profile" \
    --window-size "$w,$h" --screenshot "$out/$name-${size}.png" \
    "file://$root/dist/index.html?still&$query" >/dev/null 2>&1 || echo "failed: $name" >&2
  rm -rf "$profile"
}
export -f snap_one
export out size w h root
printf '%s\0' "${shots[@]}" | xargs -0 -n1 -P "${JOBS:-4}" bash -c 'snap_one "$0"'
ls "$out"
