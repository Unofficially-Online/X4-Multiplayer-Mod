# Silver's Multiplayer Mod on Linux (Proton)

Until January 2027 the mod was called X4 Online; its folder, commands and file names still carry that name.

The mod on Linux plays the **Windows version of X4: Foundations through Proton**, with the same files as the
Windows installer. X4 may be from Steam, or from GOG with the Heroic Games Launcher or Lutris. Linux and Windows
players of the same version of the mod play in one game, whichever shop their X4 is from.

This is an unofficial fan project. It is not affiliated with, endorsed, or supported by Egosoft. You use it at your
own risk.

**Status: early.** The Windows X4 and the mod's game code have been tested under Proton 11 and match Windows
exactly. This installer and its launcher have not yet been tested on a player's Linux PC. Tell us what happened,
and include the logs (see "Where things are").

## What you need

With X4 from **GOG**, read "X4 from GOG" below instead of the first two points.

- Steam (the native package, the Flatpak or the snap) with X4: Foundations, the same X4 version as the other players.
- **X4 set to Proton.** In Steam, right-click X4: Foundations and open Properties..., then Compatibility. Tick
  "Force the use of a specific Steam Play compatibility tool" and choose **Proton 11.0** (or newer). Steam then
  downloads the Windows version of X4. Start X4 once from Steam, go to the main menu, then quit. This creates X4's
  Proton prefix.
- `python3`, version 3.10 or newer. Nearly every desktop Linux has it. If yours does not, install it with your
  system's package manager.
- Nothing else. The installer needs no root, installs no system packages and downloads nothing.

### X4 from GOG

GOG's own launcher, GOG Galaxy, does not exist for Linux. Silver's Multiplayer Mod finds X4 where the **Heroic Games Launcher** or
**Lutris** installed it (native package or Flatpak), and starts it in the same Wine prefix with the same Proton or Wine
that is set for it there. Steam is not needed.

1. Install the **Windows** version of X4: Foundations. GOG also has a Linux version, and both programs offer that one
   first:
   - Heroic: Install, then pick **Windows** under "Select Platform Version to Install".
   - Lutris: pick the **Wine** version in the list of installers.
   - Is the Linux version installed already? Uninstall it there and install the Windows one. Your saves from the Linux
     version stay in `~/.config/EgoSoft/X4`; the Windows version starts with its own, empty list. To go on with one of
     them, copy its file from the folder `save` there into the folder `save` of the Windows version
     (`Documents/Egosoft/X4` in its Wine prefix).
2. Choose a Proton for it (Heroic: Wine Manager, then the settings of X4; Proton 11 or a GE-Proton 10 or newer). A plain
   Wine works too (tested with Wine 11.23; Wine-GE has not been tested).
3. Start X4 once there, go to the main menu, then quit.

X4 in a folder that neither program knows: `./install.sh --x4 /path/to/X4`, or later `x4-online folder /path/to/X4` (the
folder that holds `X4.exe`; `x4-online folder -` forgets it again). The mod then runs it in a Wine prefix of its own
(`~/.local/share/x4-online/gog-prefix`), with the newest Proton it finds. Your own keys, settings and custom starts are
not known there.

The mod only reads the files of Heroic and Lutris. In their prefix it writes nothing but its own numbered
multiplayer profiles.

With X4 from both shops on one PC, the mod plays Steam's unless you choose GOG's (`x4-online folder`, or the choice on
the Multiplayer page).

## Install

Download `X4-Online-<version>-linux-proton.tar.gz` from the release page, next to the Windows `.msi`. Then run:

```sh
tar -xzf X4-Online-<version>-linux-proton.tar.gz
cd X4-Online-<version>-linux-proton
./install.sh
```

If you downloaded the `.run` file instead, run `sh X4-Online-<version>-linux-proton.run`. It does the same.

The installer first looks for X4 (the Windows version; in Steam, Heroic and Lutris), X4's Proton prefix, the Proton and
the Steam Linux Runtime that Proton needs. Then it checks the package's files. When something is missing, it says what to
do and stops without installing anything. If the native Linux X4 is installed, the installer prints the steps above.

It installs Silver's Multiplayer Mod for your user only:

| What | Where |
|---|---|
| The mod | `~/.local/share/x4-online/` (for Flatpak Steam: `~/.var/app/com.valvesoftware.Steam/.local/share/x4-online/`; for snap Steam: `~/snap/steam/common/.local/share/x4-online/`) |
| the command `x4-online` | `~/.local/bin/x4-online` |
| the menu entry "Silver's Multiplayer Mod" | `~/.local/share/applications/x4-online.desktop` |

**Flatpak or snap Steam, and the Steam Deck in Game Mode:** run `./install.sh --steam-entry` while Steam is closed (with
the `.run` file: `sh X4-Online-<version>-linux-proton.run --steam-entry`).
This adds "Silver's Multiplayer Mod" to your Steam library. Always start it from there, so that the mod runs inside Steam's own
sandbox. This works for the native Steam too.

To update, install the new version the same way. Your run folders and settings move to the new version. An entry in your
Steam library stays; close Steam before the update, and one with the mod's old name gets the new one.

## Play

1. X4 from Steam: start Steam and sign in. X4 from GOG needs neither Steam nor Heroic nor Lutris to run.
2. Start "Silver's Multiplayer Mod" from your applications menu, from your Steam library, or with the command `x4-online`.

X4 opens on its Multiplayer page in the mod's own multiplayer profile. Host and join from there, as on Windows. Your
own X4 profile and your saves are not used.

## Uninstall

```sh
~/.local/share/x4-online/uninstall.sh          # or: x4-online uninstall
```

If you added the Steam entry, close Steam first. The uninstaller removes exactly what the installer installed: the
command, the menu entry, the Steam entry, the mod's folder, and the game views it made for X4. The views are links,
and the uninstaller never changes X4 itself. The `logs/` folder stays unless you add `--purge`. The mod's
multiplayer profiles stay in X4's Proton prefix, as they do on Windows. A prefix of the mod's own (`gog-prefix`) stays
too, unless you add `--purge`.

## Where things are

- The mod's log, when started from the menu: `<install folder>/logs/x4-online.log`.
- Run folders of each game (the launcher's and the relay's logs): `<install folder>/current/kit/repo/.local/`.
- X4's profiles under Proton:
  `<Steam library>/steamapps/compatdata/392160/pfx/drive_c/users/steamuser/Documents/Egosoft/X4/`. The multiplayer
  profiles are the numbered folders that Silver's Multiplayer Mod made. Each has X4's own log of the session. With X4 from GOG they lie
  in the same place of the prefix Heroic or Lutris uses for X4 (`x4-online check` names it).
- Proton's own log: start with `X4ONLINE_PROTON_LOG=1 x4-online`. The log goes to `<install folder>/logs/`.
- `x4-online check` shows what the mod found: X4 and where it is from, the Proton and runtime it uses, and the prefix.
  `X4ONLINE_PROTON=/path/to/Proton x4-online` picks another Proton.

## Known limits

- X4 from Steam: Steam must be running. X4 under Proton reaches Steam through it.
- X4 from GOG: a Proton runs inside Valve's Steam Linux Runtime when umu (part of Heroic and Lutris) or Steam has put it on
  the PC and the system lets it start; else without it, as Heroic does. Workshop mods cannot be downloaded with X4 from
  GOG.
- Only one X4 per Linux PC. There is no "second window". When you host a new game, X4 closes while Silver's Multiplayer Mod prepares
  the game (on Windows a second X4 does that beside yours) and opens again on the Multiplayer page when it is ready.
- Join codes: the host's code goes to your clipboard, and "Use the code on my clipboard" reads it, through `wl-copy` /
  `wl-paste` (Wayland), `xclip` or `xsel` when your desktop has them, else through the X display that X4 itself runs on.
  When neither works, the page says so: paste the code into its text box (Ctrl+V) instead.
- X4's own Play button in Steam starts plain X4, without a Multiplayer entry in its main menu. Start "Silver's Multiplayer Mod"
  instead. On Windows, the main-menu entry talks to the mod's app through Windows named pipes, which only exist
  inside Proton.
- Close your own X4 before starting the mod. Proton runs one X4 prefix at a time.
- Hosting uses UDP and TCP port 47000 and TCP port 47001. If another program holds them, hosting says so; start
  the mod with other ports instead, for example `x4-online play --port 47500` (then UDP/TCP 47500 and TCP 47501).
  Players join with the invite code as usual; the code carries the port.
- The Firewall check of the Windows app is not on Linux. If direct hosting does not work, games run through the relay,
  which happens on its own.
- The progress window of the Windows app is not on Linux. You see the progress on X4's Multiplayer page and, from a
  terminal, in the terminal.
- Proton versions other than 11 have not been tested. The mod uses the Proton that Steam uses for X4 and the Steam
  Linux Runtime that this Proton asks for (Proton 11.0 asks for a newer runtime than Proton 10's "sniper"; Steam
  installs it when you start X4 once from Steam).
- **Not supported:** the native Linux version of X4 (the mod for it is being built separately; until then, X4 must
  run through Proton), Bottles and other Wine programs than Heroic and Lutris (`x4-online folder` may do), and other mods
  beside this one.
- The Steam Deck has not been tested. Use `./install.sh --steam-entry` and start the mod from the Steam library in
  Game Mode; typing a join code needs the Deck's on-screen keyboard (Steam + X).
- X4 has no anti-cheat, so Proton needs no anti-cheat support for it.
- Proton costs some CPU: about a quarter more per game step than Windows on the same PC, measured on a laptop.
