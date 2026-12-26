# X4 Online on Linux (Proton)

X4 Online on Linux plays the **Windows version of X4: Foundations through Steam's Proton**, with the same files as the
Windows installer. Linux and Windows players of the same X4 Online version play in one game.

This is an unofficial fan project. It is not affiliated with, endorsed, or supported by Egosoft. You use it at your
own risk.

**Status: early.** The Windows X4 and X4 Online's game code have been tested under Proton 11 and match Windows
exactly. This installer and its launcher have not yet been tested on a player's Linux PC. Tell us what happened,
and include the logs (see "Where things are").

## What you need

- Steam (the native package, the Flatpak or the snap) with X4: Foundations, the same X4 version as the other players.
- **X4 set to Proton.** In Steam, right-click X4: Foundations and open Properties..., then Compatibility. Tick
  "Force the use of a specific Steam Play compatibility tool" and choose **Proton 11.0** (or newer). Steam then
  downloads the Windows version of X4. Start X4 once from Steam, go to the main menu, then quit. This creates X4's
  Proton prefix.
- `python3`, version 3.10 or newer. Nearly every desktop Linux has it. If yours does not, install it with your
  system's package manager.
- Nothing else. The installer needs no root, installs no system packages and downloads nothing.

## Install

Download `X4-Online-<version>-linux-proton.tar.gz` from the release page, next to the Windows `.msi`. Then run:

```sh
tar -xzf X4-Online-<version>-linux-proton.tar.gz
cd X4-Online-<version>-linux-proton
./install.sh
```

If you downloaded the `.run` file instead, run `sh X4-Online-<version>-linux-proton.run`. It does the same.

The installer first checks for Steam, X4 (the Windows version), X4's Proton prefix, the Proton and the Steam Linux
Runtime that Proton needs. Then it checks the package's files. When something is missing, it says what to do and stops
without installing anything. If Steam has the native Linux X4, the installer prints the Steam steps above.

It installs X4 Online for your user only:

| What | Where |
|---|---|
| X4 Online | `~/.local/share/x4-online/` (for Flatpak Steam: `~/.var/app/com.valvesoftware.Steam/.local/share/x4-online/`; for snap Steam: `~/snap/steam/common/.local/share/x4-online/`) |
| the command `x4-online` | `~/.local/bin/x4-online` |
| the menu entry "X4 Online" | `~/.local/share/applications/x4-online.desktop` |

**Flatpak or snap Steam, and the Steam Deck in Game Mode:** run `./install.sh --steam-entry` while Steam is closed.
This adds "X4 Online" to your Steam library. Always start it from there, so that X4 Online runs inside Steam's own
sandbox. This works for the native Steam too.

To update, install the new version the same way. Your run folders and settings move to the new version.

## Play

1. Start Steam and sign in.
2. Start "X4 Online" from your applications menu, from your Steam library, or with the command `x4-online`.

X4 opens on its Multiplayer page in X4 Online's own multiplayer profile. Host and join from there, as on Windows. Your
own X4 profile and your saves are not used.

## Uninstall

```sh
~/.local/share/x4-online/uninstall.sh          # or: x4-online uninstall
```

If you added the Steam entry, close Steam first. The uninstaller removes exactly what the installer installed: the
command, the menu entry, the Steam entry, X4 Online's folder, and the game views it made for X4. The views are links,
and the uninstaller never changes X4 itself. The `logs/` folder stays unless you add `--purge`. X4 Online's
multiplayer profiles stay in X4's Proton prefix, as they do on Windows.

## Where things are

- X4 Online's log, when started from the menu: `<X4 Online folder>/logs/x4-online.log`.
- Run folders of each game (the launcher's and the relay's logs): `<X4 Online folder>/current/kit/repo/.local/`.
- X4's profiles under Proton:
  `<Steam library>/steamapps/compatdata/392160/pfx/drive_c/users/steamuser/Documents/Egosoft/X4/`. The multiplayer
  profiles are the numbered folders that X4 Online made. Each has X4's own log of the session.
- Proton's own log: start with `X4ONLINE_PROTON_LOG=1 x4-online`. The log goes to `<X4 Online folder>/logs/`.
- `x4-online check` shows what X4 Online found: Steam, X4, the Proton and runtime it uses, and the prefix.
  `X4ONLINE_PROTON=/path/to/Proton x4-online` picks another Proton.

## Known limits

- Steam must be running. X4 under Proton reaches Steam through it.
- Only one X4 per Linux PC. There is no "second window". When you host a new game, X4 closes while X4 Online prepares
  the game (on Windows a second X4 does that beside yours) and opens again on the Multiplayer page when it is ready.
- Join codes: the host's code goes to your clipboard, and "Use the code on my clipboard" reads it, through `wl-copy` /
  `wl-paste` (Wayland), `xclip` or `xsel` when your desktop has them, else through the X display that X4 itself runs on.
  When neither works, the page says so: paste the code into its text box (Ctrl+V) instead.
- X4's own Play button in Steam starts plain X4, without a Multiplayer entry in its main menu. Start "X4 Online"
  instead. On Windows, the main-menu entry talks to the X4 Online app through Windows named pipes, which only exist
  inside Proton.
- Close your own X4 before starting X4 Online. Proton runs one X4 prefix at a time.
- Hosting uses UDP and TCP port 47000 and TCP port 47001. If another program holds them, hosting says so; start
  X4 Online with other ports instead, for example `x4-online play --port 47500` (then UDP/TCP 47500 and TCP 47501).
  Players join with the invite code as usual; the code carries the port.
- The Firewall check of the Windows app is not on Linux. If direct hosting does not work, games run through the relay,
  which happens on its own.
- The progress window of the Windows app is not on Linux. You see the progress on X4's Multiplayer page and, from a
  terminal, in the terminal.
- Proton versions other than 11 have not been tested. X4 Online uses the Proton that Steam uses for X4 and the Steam
  Linux Runtime that this Proton asks for (Proton 11.0 asks for a newer runtime than Proton 10's "sniper"; Steam
  installs it when you start X4 once from Steam).
- **Not supported:** the native Linux version of X4 (X4 Online for it is being built separately; until then, X4 must
  run through Proton), Wine outside Steam (Lutris, Bottles and similar), and mods other than X4 Online.
- The Steam Deck has not been tested. Use `./install.sh --steam-entry` and start X4 Online from the Steam library in
  Game Mode; typing a join code needs the Deck's on-screen keyboard (Steam + X).
- X4 has no anti-cheat, so Proton needs no anti-cheat support for it.
- Proton costs some CPU: about a quarter more per game step than Windows on the same PC, measured on a laptop.
