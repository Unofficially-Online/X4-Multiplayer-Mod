#!/bin/bash
# X4 Online for a Mac: takes X4 Online out of the CrossOver bottle again (install-crossover.command put it there).
#
#   uninstall-crossover.command [--purge]
#
# Stops X4 Online in the bottle, runs the installer's removal there (msiexec /x: it also takes out what X4 Online put
# into the bottle's Steam and its game views), deletes "X4 Online.command" from the Desktop and the installer copy in
# the bottle (C:\x4online-setup). Kept: ~/Library/Logs/X4 Online (for a report); --purge deletes it too.
# CrossOver, the bottle, Steam and X4 stay as they are. Exit codes: 0 done; 2 usage; 20 nothing installed (no record);
# 21 the removal failed.

APP_NAME='X4 Online'
record="$HOME/Library/Application Support/$APP_NAME/installed.txt"
purge=0
while [ $# -gt 0 ]; do
    case "$1" in
        --purge) purge=1; shift ;;
        -h|--help) sed -n '2,11p' "$0"; exit 0 ;;
        *) printf 'unknown option: %s\n' "$1"; exit 2 ;;
    esac
done

if [ ! -f "$record" ]; then
    printf 'X4 Online is not installed by install-crossover.command here (no %s).\n' "$record"
    exit 20
fi
value() { sed -n "s/^$1=//p" "$record" | head -n 1; }
wine=$(value wine); bottle=$(value bottle); bottle_dir=$(value bottle_dir); kit=$(value kit)
msi=$(value msi); target=$(value launcher)
export WINEDEBUG="${WINEDEBUG:--all}"

win_path() { printf 'C:%s\n' "${1#"$bottle_dir/drive_c"}" | tr '/' '\\'; }

printf 'Removing X4 Online from the CrossOver bottle "%s" ...\n' "$bottle"
if [ -x "$wine" ] && [ -d "$bottle_dir/drive_c" ]; then
    if [ -f "$kit/helper.pyw" ]; then
        "$wine" --bottle "$bottle" "$(win_path "$kit")\\python\\pythonw.exe" "$(win_path "$kit")\\helper.pyw" --stop &
        pid=$!
        seconds=60
        while [ "$seconds" -gt 0 ] && kill -0 "$pid" 2>/dev/null; do sleep 1; seconds=$((seconds - 1)); done
        kill "$pid" 2>/dev/null
        wait "$pid" 2>/dev/null
    fi
    setup="$bottle_dir/drive_c/x4online-setup"
    if [ -f "$setup/$(basename "$(printf '%s' "$msi" | tr '\\' '/')")" ]; then
        "$wine" --bottle "$bottle" msiexec /x "$msi" /qn "/l*v" 'C:\x4online-setup\uninstall.log'
        result=$?
    else
        printf 'The installer copy in the bottle is gone: use CrossOver -> the bottle -> "Remove X4 Online".\n'
        result=1
    fi
    if [ "$result" -ne 0 ] || [ -f "$kit/helper.pyw" ]; then
        printf 'The removal in the bottle did not finish (code %s); its log: %s/uninstall.log\n' "$result" "$setup"
        exit 21
    fi
    rm -rf "$setup"
else
    printf 'CrossOver or the bottle is gone: only the Mac side is cleaned.\n'
fi
if [ -n "$target" ] && [ -f "$target" ] && grep -q 'install-crossover.command' "$target"; then rm -f "$target"; fi
rm -f "$record"
rmdir "$HOME/Library/Application Support/$APP_NAME" 2>/dev/null
if [ "$purge" -eq 1 ]; then
    printf 'Removing logs (--purge): %s\n' "$HOME/Library/Logs/$APP_NAME"
    rm -rf "$HOME/Library/Logs/$APP_NAME"
    printf 'X4 Online is removed (including logs in ~/Library/Logs/X4 Online). Multiplayer saves and settings in the bottle (repo/.local) were kept.\n'
else
    printf 'X4 Online is removed. Logs kept in ~/Library/Logs/X4 Online; multiplayer saves and settings kept in the bottle (repo/.local).\n'
fi
exit 0
