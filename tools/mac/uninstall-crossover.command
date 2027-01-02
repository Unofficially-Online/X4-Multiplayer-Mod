#!/bin/bash
# Silver's Multiplayer Mod for a Mac: takes it out of the CrossOver bottle again (install-crossover.command put it there).
#
#   uninstall-crossover.command [--purge]
#
# Stops the mod in the bottle, runs the installer's removal there (msiexec /x: it also takes out what the mod put
# into the bottle's Steam and its game views), deletes its launcher from the Desktop (under either name the mod has had,
# also when nothing else of it is left) and the installer copy in the bottle (C:\x4online-setup). Kept:
# ~/Library/Logs/X4 Online (for a report); --purge deletes it too.
# CrossOver, the bottle, Steam and X4 stay as they are. Exit codes: 0 done; 2 usage; 20 nothing installed (no record);
# 21 the removal failed.

MOD_NAME="Silver's Multiplayer Mod"   # what the player reads
OLD_NAME='X4 Online'   # ... and read until January 2027
FOLDER='X4 Online'   # the folders in ~/Library, where the record of every version's install lies
record="$HOME/Library/Application Support/$FOLDER/installed.txt"
purge=0
while [ $# -gt 0 ]; do
    case "$1" in
        --purge) purge=1; shift ;;
        -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
        *) printf 'unknown option: %s\n' "$1"; exit 2 ;;
    esac
done

# Our launchers on the Desktop: the one in the record ($1), and one under either name. Who goes back to an older version
# keeps the newer one's, which that version's own removal does not know. Only ours: our installer writes its name into them.
remove_launchers() {
    for launcher in "$1" "$HOME/Desktop/$MOD_NAME.command" "$HOME/Desktop/$OLD_NAME.command"; do
        if [ -f "$launcher" ] && grep -q 'install-crossover.command' "$launcher"; then
            rm -f "$launcher"
            printf 'Removed from the Desktop: %s\n' "$(basename "$launcher")"
        fi
    done
}

if [ ! -f "$record" ]; then
    remove_launchers ''
    printf '%s is not installed by install-crossover.command here (no %s).\n' "$MOD_NAME" "$record"
    exit 20
fi
value() { sed -n "s/^$1=//p" "$record" | head -n 1; }
wine=$(value wine); bottle=$(value bottle); bottle_dir=$(value bottle_dir); kit=$(value kit)
msi=$(value msi); target=$(value launcher)
export WINEDEBUG="${WINEDEBUG:--all}"

win_path() { printf 'C:%s\n' "${1#"$bottle_dir/drive_c"}" | tr '/' '\\'; }

printf 'Removing %s from the CrossOver bottle "%s" ...\n' "$MOD_NAME" "$bottle"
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
        printf 'The installer copy in the bottle is gone: use CrossOver -> the bottle -> "Remove %s" (or "Remove X4 Online").\n' "$MOD_NAME"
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
remove_launchers "$target"
rm -f "$record"
rmdir "$HOME/Library/Application Support/$FOLDER" 2>/dev/null
if [ "$purge" -eq 1 ]; then
    printf 'Removing logs (--purge): %s\n' "$HOME/Library/Logs/$FOLDER"
    rm -rf "$HOME/Library/Logs/$FOLDER"
    printf '%s is removed (including logs in ~/Library/Logs/%s). Multiplayer saves and settings in the bottle (repo/.local) were kept.\n' "$MOD_NAME" "$FOLDER"
else
    printf '%s is removed. Logs kept in ~/Library/Logs/%s; multiplayer saves and settings kept in the bottle (repo/.local).\n' "$MOD_NAME" "$FOLDER"
fi
exit 0
