#!/bin/bash
# Silver's Multiplayer Mod for a Mac: installs the Windows version into the CrossOver bottle that holds Steam and X4.
#
# Open Terminal, drag this file into it, press Return (or: bash install-crossover.command). Double-clicking it works
# too once macOS allows it (System Settings, Privacy & Security, "Open Anyway"). docs/MAC-CROSSOVER.md says it all.
#
#   install-crossover.command [--bottle NAME] [--crossover /path/CrossOver.app] [--bottles-dir DIR] [--msi FILE]
#                             [--no-selftest] [--no-launcher]
#
# What it does, and nothing else:
#   1. finds CrossOver (~/Applications/CrossOver.app first, then /Applications/CrossOver.app) and its wine
#   2. finds the bottle whose Steam has X4: Foundations (steamapps/common/X4 Foundations/X4.exe)
#   3. checks the installer beside this script against the SHA-256 below
#   4. runs the installer in that bottle (msiexec, for this bottle's user, no administrator rights)
#   5. runs the mod's own Wine check in the bottle (wineplat selftest) and shows its lines
#   6. puts "Silver's Multiplayer Mod.command" on the Desktop: it starts the mod in the bottle
# It changes nothing in CrossOver itself, in Steam's files or in X4's. uninstall-crossover.command takes it out again.
# Exit codes: 0 done; 2 usage; 10 no CrossOver; 11 no bottles; 12 no bottle with X4; 13 several (choose one);
# 14 installer missing or not the expected file; 15 the installer failed; 17 installed, but the Wine check failed.

VERSION='@VERSION@'
MSI_NAME='@MSI_NAME@'
MSI_SHA256='@MSI_SHA256@'
X4_SHA256S='@X4_SHA256S@'   # the X4.exe builds this release plays (space separated)

MOD_NAME="Silver's Multiplayer Mod"   # what the player reads, and the launcher on the Desktop
FOLDER='X4 Online'   # the kit's folder in the bottle and the folders in ~/Library: what an earlier install left is found there
SETUP_DIR='x4online-setup'   # C:\x4online-setup in the bottle: the installer copy (needed for the removal) and its log

say() { printf '%s\n' "$*"; }
fail() { code=$1; shift; say ''; say "$MOD_NAME was NOT installed: $*"; exit "$code"; }

here=$(cd "$(dirname "$0")" && pwd -P)
bottle_name=''
app=${X4ONLINE_CROSSOVER:-}
bottles=${X4ONLINE_BOTTLES:-"$HOME/Library/Application Support/CrossOver/Bottles"}
msi=''
selftest=1
launcher=1
while [ $# -gt 0 ]; do
    case "$1" in
        --bottle) bottle_name=$2; shift 2 ;;
        --crossover) app=$2; shift 2 ;;
        --bottles-dir) bottles=$2; shift 2 ;;
        --msi) msi=$2; shift 2 ;;
        --no-selftest) selftest=0; shift ;;
        --no-launcher) launcher=0; shift ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) say "unknown option: $1 (--help lists them)"; exit 2 ;;
    esac
done

say "$MOD_NAME $VERSION for CrossOver on a Mac"
say ''

# --- 1. CrossOver ---
if [ -z "$app" ]; then
    for candidate in "$HOME/Applications/CrossOver.app" "/Applications/CrossOver.app"; do
        if [ -x "$candidate/Contents/SharedSupport/CrossOver/bin/wine" ]; then app=$candidate; break; fi
    done
fi
wine="$app/Contents/SharedSupport/CrossOver/bin/wine"
if [ -z "$app" ] || [ ! -x "$wine" ]; then
    fail 10 "CrossOver was not found (looked for ~/Applications/CrossOver.app and /Applications/CrossOver.app).
Install CrossOver from codeweavers.com, or name it: --crossover /path/to/CrossOver.app"
fi
say "CrossOver:  $app"

# --- 2. the bottle with X4 ---
if [ ! -d "$bottles" ]; then
    fail 11 "CrossOver has no bottles at $bottles (name another folder with --bottles-dir)"
fi

# The Unix folder of a Windows path in a bottle (C:\Games\X4 -> <bottle>/drive_c/Games/X4), through the bottle's
# drive links (dosdevices/c: -> ../drive_c, z: -> /). Empty when the drive is not there.
unix_path() {
    bottle=$1; win=$2
    letter=$(printf '%s' "$win" | cut -c1 | tr 'A-Z' 'a-z')
    rest=$(printf '%s' "$win" | cut -c3- | sed 's/\\\\*/\//g')
    drive=$(cd "$bottle/dosdevices/$letter:" 2>/dev/null && pwd -P) || return 0
    printf '%s%s\n' "${drive%/}" "$rest"
}

# The Windows path of a Unix path inside a bottle's drive_c (<bottle>/drive_c/a/b -> C:\a\b).
win_path() {
    bottle=$1; path=$2
    printf 'C:%s\n' "${path#"$bottle/drive_c"}" | tr '/' '\\'
}

# Every Steam root in a bottle, one per line.
steam_roots() {
    for root in "$1/drive_c/Program Files (x86)/Steam" "$1/drive_c/Program Files/Steam"; do
        if [ -d "$root/steamapps" ]; then printf '%s\n' "$root"; fi
    done
}

# X4's folder in a bottle (the first Steam library that has X4.exe), or nothing.
x4_in_bottle() {
    bottle=$1
    steam_roots "$bottle" | while IFS= read -r root; do
        {
            printf '%s\n' "$root"
            if [ -f "$root/steamapps/libraryfolders.vdf" ]; then
                grep -o '"path"[[:space:]]*"[^"]*"' "$root/steamapps/libraryfolders.vdf" \
                    | sed 's/^"path"[[:space:]]*"//; s/"$//' | while IFS= read -r lib; do unix_path "$bottle" "$lib"; done
            fi
        } | while IFS= read -r library; do
            game="$library/steamapps/common/X4 Foundations"
            if [ -f "$game/X4.exe" ]; then printf '%s|%s\n' "$root" "$game"; fi
        done
    done | head -n 1
}

found=''
count=0
names=''
for bottle in "$bottles"/*/; do
    bottle=${bottle%/}
    [ -d "$bottle/drive_c" ] || continue
    name=$(basename "$bottle")
    if [ -n "$bottle_name" ] && [ "$name" != "$bottle_name" ]; then continue; fi
    hit=$(x4_in_bottle "$bottle")
    if [ -n "$hit" ]; then
        count=$((count + 1))
        names="$names
    $name"
        found="$bottle|$hit"
    fi
done
if [ "$count" -eq 0 ]; then
    if [ -n "$bottle_name" ]; then
        fail 12 "the bottle \"$bottle_name\" has no X4: Foundations in its Steam (in $bottles)"
    fi
    fail 12 "no CrossOver bottle has X4: Foundations in its Steam.
First: CrossOver -> Install a Windows Application -> Steam; in that Steam install X4: Foundations and start it once
until its main menu shows (docs/MAC-CROSSOVER.md, 'Before you start'). Then run this again."
fi
if [ "$count" -gt 1 ]; then
    fail 13 "several bottles have X4:$names
Choose one: $0 --bottle \"NAME\""
fi
bottle=${found%%|*}
rest=${found#*|}
steam=${rest%%|*}
game=${rest#*|}
name=$(basename "$bottle")
say "Bottle:     $name"
say "Steam:      $(win_path "$bottle" "$steam")"
say "X4:         $game"

if command -v shasum >/dev/null 2>&1; then
    sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
else
    sha() { sha256sum "$1" | cut -d' ' -f1; }
fi
x4_sha=$(sha "$game/X4.exe")
case " $X4_SHA256S " in
    *" $x4_sha "*) say "X4.exe:     a build the mod plays" ;;
    *) say "X4.exe:     NOT a build this version of the mod plays (sha256 $x4_sha). Let Steam update X4 (or wait for the
            version of the mod for this X4 build); the mod will refuse to start until then." ;;
esac

# --- 3. the installer ---
if [ -z "$msi" ]; then msi="$here/$MSI_NAME"; fi
if [ ! -f "$msi" ]; then
    fail 14 "the installer $MSI_NAME is not beside this script ($here). Unpack the whole download."
fi
got=$(sha "$msi")
if [ "$got" != "$MSI_SHA256" ]; then
    fail 14 "$msi is not the installer this script was made for (sha256 $got, expected $MSI_SHA256)"
fi
say "Installer:  $MSI_NAME (checked)"

export WINEDEBUG="${WINEDEBUG:--all}"
in_bottle() { "$wine" --bottle "$name" "$@"; }

# A command with a time limit (macOS has no `timeout`).
limited() {
    seconds=$1; shift
    "$@" &
    pid=$!
    while [ "$seconds" -gt 0 ] && kill -0 "$pid" 2>/dev/null; do sleep 1; seconds=$((seconds - 1)); done
    if kill -0 "$pid" 2>/dev/null; then kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null; return 124; fi
    wait "$pid"
}

# The installed kit: <bottle>/drive_c/users/<user>/AppData/Local/X4 Online (the bottle's user, never Public).
installed_kit() {
    for kit in "$bottle"/drive_c/users/*/AppData/Local/"$FOLDER"; do
        case "$kit" in */users/Public/*) continue ;; esac
        if [ -f "$kit/helper.pyw" ]; then printf '%s\n' "$kit"; return 0; fi
    done
    return 0
}

# --- 4. install ---
old=$(installed_kit)
if [ -n "$old" ]; then
    say ''
    say "The mod is installed in this bottle already: stopping it before the update ..."
    limited 60 in_bottle "$(win_path "$bottle" "$old")\\python\\pythonw.exe" "$(win_path "$bottle" "$old")\\helper.pyw" --stop
fi
mkdir -p "$bottle/drive_c/$SETUP_DIR" || fail 15 "cannot write into the bottle ($bottle/drive_c)"
rm -f "$bottle/drive_c/$SETUP_DIR"/*.msi
cp "$msi" "$bottle/drive_c/$SETUP_DIR/$MSI_NAME" || fail 15 "cannot copy the installer into the bottle"
say ''
say "Installing into the bottle \"$name\" (a minute or two; no window) ..."
in_bottle msiexec /i "C:\\$SETUP_DIR\\$MSI_NAME" /qn "/l*v" "C:\\$SETUP_DIR\\install.log"
result=$?
kit=''
waited=0
while [ -z "$kit" ] && [ "$waited" -lt 180 ]; do
    kit=$(installed_kit)
    if [ -n "$kit" ] && [ "$result" -eq 0 ]; then break; fi
    if [ "$result" -ne 0 ]; then break; fi
    sleep 2; waited=$((waited + 2))
done
if [ "$result" -ne 0 ] || [ -z "$kit" ]; then
    log="$bottle/drive_c/$SETUP_DIR/install.log"
    if [ -f "$log" ]; then
        say "The installer's log ($log), its last lines:"
        tail -n 25 "$log" | tr -d '\000'
    fi
    fail 15 "the installer ended with code $result$([ -z "$kit" ] && printf ' and the mod is not in the bottle')"
fi
kit_win=$(win_path "$bottle" "$kit")
say "Installed:  $kit_win"

# --- 5. the mod's own Wine check ---
status=0
if [ "$selftest" -eq 1 ]; then
    say ''
    say "Checking what the mod needs from this Wine ..."
    logs="$HOME/Library/Logs/$FOLDER"
    mkdir -p "$logs"
    in_bottle "$kit_win\\python\\python.exe" -c 'from lockstep.launcher import wineplat; raise SystemExit(wineplat.main())' \
        selftest 2>&1 | tr -d '\r' | tee "$logs/selftest.txt"
    status=${PIPESTATUS[0]}
    if [ "$status" -ne 0 ] || grep -q '^FAIL ' "$logs/selftest.txt" || ! grep -q '^OK view:' "$logs/selftest.txt"; then
        status=17
    fi
fi

# --- 6. the launcher on the Desktop ---
record="$HOME/Library/Application Support/$FOLDER/installed.txt"
mkdir -p "$HOME/Library/Application Support/$FOLDER" "$HOME/Library/Logs/$FOLDER"
# The launcher an earlier version put there under another name: the new one takes its place, never two. Only the one in our
# record, and only when it is ours (the same test as uninstall-crossover.command's); one the player took away stays away.
old_launcher=''
if [ -f "$record" ]; then old_launcher=$(sed -n 's/^launcher=//p' "$record" | head -n 1); fi
target=''
if [ "$launcher" -eq 1 ]; then
    mkdir -p "$HOME/Desktop"
    target="$HOME/Desktop/$MOD_NAME.command"
    steam_exe="$(win_path "$bottle" "$steam")\\steam.exe"
    {
        printf '#!/bin/bash\n'
        printf '# %s in the CrossOver bottle "%s" (made by install-crossover.command, version %s)\n' "$MOD_NAME" "$name" "$VERSION"
        printf 'WINE=%q\nBOTTLE=%q\nKIT=%q\nKIT_WIN=%q\nSTEAM_EXE=%q\n' "$wine" "$name" "$kit" "$kit_win" "$steam_exe"
        cat <<'LAUNCHER'
LOGS="$HOME/Library/Logs/X4 Online"
mkdir -p "$LOGS"
LOG="$LOGS/x4-online-$(date +%Y%m%d-%H%M%S).log"
export WINEDEBUG="${WINEDEBUG:-fixme-all}"
if [ ! -x "$WINE" ] || [ ! -f "$KIT/helper.pyw" ]; then
    echo "The mod or CrossOver is gone (run install-crossover.command again)."; exit 1
fi
if ! pgrep -f -i 'steam\.exe' >/dev/null 2>&1; then
    echo "Starting Steam in the bottle \"$BOTTLE\": sign in if it asks, then wait for the mod ..."
    "$WINE" --bottle "$BOTTLE" "$STEAM_EXE" >>"$LOG" 2>&1 &
    sleep "${X4ONLINE_STEAM_WAIT:-30}"
fi
echo "Silver's Multiplayer Mod is starting X4 on its Multiplayer page (the first start of X4 can take minutes)."
echo "Keep this window open while you play. Log: $LOG"
cd "$KIT" || exit 1
"$WINE" --bottle "$BOTTLE" "$KIT_WIN\\python\\pythonw.exe" "$KIT_WIN\\helper.pyw" --play >>"$LOG" 2>&1
status=$?
echo "Silver's Multiplayer Mod ended (code $status). Log: $LOG"
exit $status
LAUNCHER
    } >"$target"
    chmod +x "$target"
    if [ -n "$old_launcher" ] && [ "$old_launcher" != "$target" ] && [ -f "$old_launcher" ] \
            && grep -q 'install-crossover.command' "$old_launcher"; then
        rm -f "$old_launcher"
        say "The launcher on your Desktop is now called \"$MOD_NAME\" (before: \"$(basename "$old_launcher" .command)\")."
    fi
fi

{
    printf 'version=%s\nbottle=%s\nbottle_dir=%s\nwine=%s\nkit=%s\nmsi=%s\nlauncher=%s\n' \
        "$VERSION" "$name" "$bottle" "$wine" "$kit" "C:\\$SETUP_DIR\\$MSI_NAME" "$target"
} >"$record"

say ''
if [ -n "$target" ]; then say "Start the mod with \"$MOD_NAME\" on your Desktop (Steam in the bottle signed in)."; fi
say "Logs for a report: ~/Library/Logs/$FOLDER (and repo/.local in the mod's folder in the bottle)."
if [ "$status" -eq 17 ]; then
    say ''
    say "WARNING: the Wine check above has FAIL lines: the mod may not work in this CrossOver."
    say "Please send ~/Library/Logs/$FOLDER/selftest.txt with your report (docs/MAC-CROSSOVER.md, 'Reporting')."
    exit 17
fi
say "Done."
exit 0
