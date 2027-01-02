#!/bin/bash
# Silver's Multiplayer Mod: a server on a Mac, in the CrossOver bottle that holds X4. NOBODY HAS RUN THIS ON A MAC YET.
#   bash server-mac.command [start|stop|fresh|settings|new] [--bottle NAME] [--crossover /path/CrossOver.app]
# It copies the server into the bottle (C:\X4-Online-Server) and starts it there. Our stand-in for the graphics driver is used by
# the server's X4 alone: MoltenVK is not needed. CrossOver, the bottle's settings and X4's files stay as they are.
set -u
here=$(cd "$(dirname "$0")" && pwd -P)
word=start; bottle_name=''; app=${X4ONLINE_CROSSOVER:-}
bottles=${X4ONLINE_BOTTLES:-"$HOME/Library/Application Support/CrossOver/Bottles"}
while [ $# -gt 0 ]; do
    case "$1" in
        start|stop|fresh|settings|new) word=$1; shift ;;
        --bottle) bottle_name=${2:-}; shift 2 ;;
        --crossover) app=${2:-}; shift 2 ;;
        *) sed -n '2,5p' "$0"; exit 2 ;;
    esac
done
stop() { code=$1; shift; printf '%s\n' "$*" >&2; exit "$code"; }

if [ -z "$app" ]; then
    for candidate in "$HOME/Applications/CrossOver.app" /Applications/CrossOver.app; do
        if [ -x "$candidate/Contents/SharedSupport/CrossOver/bin/wine" ]; then app=$candidate; break; fi
    done
fi
wine="$app/Contents/SharedSupport/CrossOver/bin/wine"
[ -n "$app" ] && [ -x "$wine" ] || stop 10 'CrossOver was not found. Name it: --crossover /path/to/CrossOver.app'

has_x4() {   # X4 of Steam or GOG in its usual place of this bottle
    for exe in "$1"/drive_c/Program\ Files*/Steam/steamapps/common/X4\ Foundations/X4.exe "$1"/drive_c/GOG\ Games/*/X4.exe \
               "$1"/drive_c/Program\ Files*/GOG\ Galaxy/Games/*/X4.exe; do
        [ -f "$exe" ] && return 0
    done
    return 1
}
if [ -z "$bottle_name" ]; then
    count=0; names=''
    for folder in "$bottles"/*/; do
        if has_x4 "${folder%/}"; then count=$((count + 1)); bottle_name=$(basename "$folder"); names="$names  $bottle_name"; fi
    done
    [ "$count" -gt 0 ] || stop 12 "No CrossOver bottle has X4 in its usual place. If X4 lies elsewhere, name its bottle: --bottle NAME"
    [ "$count" -eq 1 ] || stop 13 "Several bottles have X4:$names. Choose one: --bottle NAME"
fi
bottle="$bottles/$bottle_name"
[ -d "$bottle/drive_c" ] || stop 12 "There is no bottle $bottle_name in $bottles"

target="$bottle/drive_c/X4-Online-Server/app"
if ! cmp -s "$here/app/kit-manifest.json" "$target/kit-manifest.json"; then
    echo "Copying the server into the bottle $bottle_name ..."
    mkdir -p "$target" && cp -R "$here/app/." "$target/" || stop 15 'The server could not be copied into the bottle.'
fi
[ "$word" = start ] && word='' || word="--$word"
export WINEDEBUG="${WINEDEBUG:--all}" WINEDLLOVERRIDES="${WINEDLLOVERRIDES:+$WINEDLLOVERRIDES;}vulkan-1=n,b"
echo 'Keep this window open: on a Mac the server may end with it.'
awake=''   # a Mac that goes to sleep ends the game for everybody in it; X4MP_SERVER_AWAKE=0 leaves this out
case "$word" in ''|--fresh|--new)
    if [ "${X4MP_SERVER_AWAKE:-}" != 0 ] && command -v caffeinate >/dev/null 2>&1; then
        awake='caffeinate -i'; export X4MP_SERVER_AWAKE=outside   # the server's log says who does it
    fi ;;
esac
# shellcheck disable=SC2086
exec $awake "$wine" --bottle "$bottle_name" 'C:\X4-Online-Server\app\python\python.exe' -s \
    'C:\X4-Online-Server\app\repo\tools\x4ls.py' server-start $word
