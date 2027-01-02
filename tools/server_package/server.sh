#!/bin/sh
# Silver's Multiplayer Mod: a server on Linux (the Windows X4 through Proton):  ./server.sh [start|stop|fresh|settings|new]
#   start     the server, and its join code in this window (the server runs on when the window is closed)
#   stop      saves the game and ends the server          fresh   the same and starts it again: X4 gives its memory back
#   settings  asks the questions again                    new     begins another world
# X4 is found in Steam, Heroic or Lutris. Elsewhere name it: X4ONLINE_GAME=/folder/with/X4.exe X4ONLINE_PROTON=/folder/of/a/Proton
# Needs python3 (3.10 or newer) and, on a machine without a screen, Xvfb. Nothing is installed, no root.
set -eu
here=$(dirname -- "$(readlink -f -- "$0")")
PYTHON=${X4ONLINE_PYTHON:-python3}
case ${1:-start} in
  start) word= ;;
  stop|fresh|settings|new) word=--$1 ;;
  *) sed -n '2,7p' "$0"; exit 2 ;;
esac
command -v "$PYTHON" >/dev/null 2>&1 || { echo 'python3 was not found (Python 3.10 or newer is needed).' >&2; exit 2; }
export X4ONLINE_HOME="$here/home"
mkdir -p "$X4ONLINE_HOME"
screen=$X4ONLINE_HOME/screen   # "number process" of the screen in memory this server started
ours() { read -r number process <"$screen" && [ "$(cat "/proc/$process/comm")" = Xvfb ]; } 2>/dev/null
if [ -z "${DISPLAY:-}" ] && [ "$word" != --stop ]; then   # X4 opens a window even when it draws nothing: a screen in memory
  if ! ours; then
    command -v Xvfb >/dev/null 2>&1 || { echo 'This machine has no screen, and Xvfb was not found: install the package xvfb.' >&2; exit 3; }
    for number in 97 98 99 ''; do   # a screen of somebody else's keeps its number
      [ -n "$number" ] || { echo 'No free screen number from 97 to 99 for Xvfb.' >&2; exit 3; }
      [ -d "/proc/$(tr -d ' ' 2>/dev/null <"/tmp/.X$number-lock" || echo none)" ] || break
    done
    setsid nohup Xvfb ":$number" -screen 0 1280x720x24 -nolisten tcp -noreset >/dev/null 2>&1 &
    echo "$number $!" >"$screen"
    sleep 2
    ours || { echo "Xvfb did not start; try it by hand: Xvfb :$number" >&2; rm -f "$screen"; exit 3; }
  fi
  export DISPLAY=:$number
fi
export X4ONLINE_PLATFORM=linux-proton PYTHONDONTWRITEBYTECODE=1 PYTHONUTF8=1
export ALSOFT_DRIVERS="${ALSOFT_DRIVERS:-null}"            # no sound on a server
[ "$word" = --stop ] || exec "$PYTHON" -s "$here/app/repo/tools/x4ls.py" server-start $word
"$PYTHON" -s "$here/app/repo/tools/x4ls.py" server-start --stop   # the server has ended: its screen goes too
if ours; then kill "$process"; fi
rm -f "$screen"
