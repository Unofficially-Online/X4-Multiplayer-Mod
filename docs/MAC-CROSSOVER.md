# Silver's Multiplayer Mod on a Mac (CrossOver) — EXPERIMENTAL, tried on one Mac so far

Until January 2027 the mod was called X4 Online; its folder, commands and file names still carry that name.

X4: Foundations has no macOS version. Some Mac players run the Windows X4 from Steam inside **CrossOver**
(CodeWeavers' Wine for macOS). This package installs the normal Windows version of the mod into the same CrossOver
*bottle* as that Steam and X4. The mod, its own Python and X4 then all run under one Wine. It uses the same
installer as Windows players, so a Mac player and Windows players are on the same release.

**State (December 2026, version 0.29.5.4):** we build and check the package on Windows and Linux only; we have no
Mac ourselves. One player has played on one, with CrossOver (Wine 11), and their reports show:

- **Joining works.** The Mac joined four-player games of Windows hosts, with the host's mods. X4 took about four
  minutes to load.
- **It kept in step in two rounds, not in a third.** Two rounds were the same on the Mac and on the other PCs to their
  end (5,454 and 5,600 steps, four to five minutes each at 20 steps a second). In a third one, a single small drone
  stood in another place on the Mac from step 6,670 on; everything else stayed the same. We do not know the cause yet,
  nor whether it can happen on Windows, too.
- **Hosting did not work.** The X4 that makes the first save of a new game with mods ended by itself after about a
  minute; we do not know why yet. Until then, let a Windows player host.
- **Keyboard and game controllers are not good yet.** The player reports stutter. A controller steered the ship in two
  games and did not show up in another. We are looking into both.

One Mac and three rounds is little. If you try it, please send the report described in
[Reporting](#reporting-what-to-send-after-a-first-try).

This is an unofficial fan project. It is not affiliated with, endorsed or supported by Egosoft. Use at your own
risk.

## Before you start: X4 itself must run in CrossOver

1. **CrossOver 26 or newer**, on an Apple Silicon Mac. Silver's Multiplayer Mod needs Wine's support for folder links, which
   arrived with CrossOver 26 (Wine 11).
2. In CrossOver: *Install a Windows Application* → **Steam**. This makes a bottle, usually called "Steam". Sign
   in to Steam there and install **X4: Foundations** (with your DLCs).
3. **Start X4 once from that Steam and wait until its main menu shows.** If you cannot get there, the mod
   cannot help.
   - Known problem: CodeWeavers rates X4 "Installs, Will Not Run" on Mac. X4 stops with *"Couldn't select a
     compatible vulkan device"*, because X4 needs a Vulkan feature (`logicOp`) that the MoltenVK shipped with
     CrossOver does not report.
   - Players report that a community fix works. It replaces MoltenVK in a *copy* of CrossOver at
     `~/Applications/CrossOver.app`, using a MoltenVK build that reports `logicOp`.
   - The mod neither ships nor supports that fix. If you use it, the install script below finds the copy in
     `~/Applications` first.
4. X4 must be up to date: the mod plays the present Steam version of X4 9.00 (and GOG's), no older one. Let Steam
   keep X4 up to date.

## Install

1. Unpack `X4-Online-<version>-mac-crossover.zip`. Keep the four files together.
2. Open **Terminal**. Type `bash ` (with a space), drag `install-crossover.command` into the window and press
   Return. Double-clicking also works, but macOS first blocks scripts from the internet: System Settings →
   Privacy & Security → *Open Anyway*.
3. The script then:
   - prints which CrossOver, which bottle, which Steam and which X4 it found;
   - checks the installer file;
   - installs Silver's Multiplayer Mod into the bottle (a minute or two, no window);
   - runs the mod's own Wine check. Each line starts with `OK` or `FAIL`; a FAIL is what we need to hear about;
   - puts **"Silver's Multiplayer Mod"** on your Desktop.

   If several bottles have X4, it lists them. Run it again with `--bottle "NAME"`.

What is changed: the bottle gets `C:\users\<you>\AppData\Local\X4 Online` (the same as on Windows) and
`C:\x4online-setup` (a copy of the installer, needed for the removal). Your Desktop gets `Silver's Multiplayer Mod.command`;
one that an earlier version called `X4 Online.command` goes.
Logs go to `~/Library/Logs/X4 Online`. CrossOver, Steam's files and X4's files are not touched.

## Play

Double-click **"Silver's Multiplayer Mod"** on the Desktop. A Terminal window opens and stays open while you play.

- If Steam is not running in the bottle, the launcher starts it and waits 30 seconds. Sign in if Steam asks.
- Then X4 opens in the mod's own profile, on the **Multiplayer page**. Host or join there, the same way as on
  Windows. Your own X4 profile and saves are not used.
- X4's first start can take minutes on a Mac (3 to 5 minutes have been reported for plain X4).

Windows players need the **same version of the mod**. The lobby refuses other versions.

## What is different from Windows, and what is untested

- **Seen on one Mac only:** Silver's Multiplayer Mod installs and starts in CrossOver's Wine, X4 starts from the mod's game folder
  (a folder of links to the real X4), and it plays together with Windows and Linux PCs.
- **Untested on any Mac:** a long game, two Macs in one game, and a Mac as the host of a game without mods.
- **Mixed Mac + Windows games:** X4 runs as x86-64 code translated by Rosetta 2. The mod already replaces the
  CPU-dependent maths in X4 so that Intel and AMD PCs compute the same, and the Mac goes through the same
  replacements. In the rounds measured so far we have seen no result of that maths come out differently on the Mac.
  A desync between a Mac and a Windows PC is still the most important thing to report.
- **"Play in Steam" + Multiplayer menu:** may work, because Steam, X4 and the helper share one bottle. It is
  untested. Use the Desktop "Silver's Multiplayer Mod" instead.
- **The whole screen in one colour:** with MoltenVK 1.4.1 the screen can turn into one colour, with only the mouse cursor on
  top, after you leave X4 in full screen. Quit X4 completely and start it again, and set its display mode to a borderless
  window. MoltenVK 1.4.2 has the mend (untested by us). The community fix above puts 1.4.1 in by itself; its version setting
  takes v1.4.2.
- **Only one X4 per Mac.** "Silver's Multiplayer Mod (second window)" is not for Macs.
- **Direct hosting / firewall:** there is no Windows Firewall in a bottle. macOS may ask once whether "wine" may
  accept connections; allow it for direct hosting. Otherwise the game falls back to the relay by itself.
- **Speed:** expect X4 to be slower than on a Windows PC of similar class (translation plus Wine). The slowest
  player sets the pace of a lockstep game.

## Reporting: what to send after a first try

Please answer each point (yes / no / what you saw):

1. CrossOver version (CrossOver → About), Mac model and chip, macOS version, and whether you use the MoltenVK fix.
2. Did plain X4 reach its main menu from Steam in the bottle?
3. Did `install-crossover.command` end with "Done."? Copy its whole Terminal output, including the `OK` / `FAIL`
   lines of the Wine check.
4. Did "Silver's Multiplayer Mod" on the Desktop open X4 on the **Multiplayer page**?
5. **Host** a 2-player game with a Windows PC joining, and the other way round: **join** a Windows PC's game. Did
   both work?
6. **Play 5 minutes together:**
   - Did the game stay in sync, with no "desync" message and no resync?
   - Do ships and stations sit in the same places on both screens?
7. Did quitting X4 end the Terminal window cleanly? Does plain X4 from Steam still work afterwards?

Files to send (zip them):

- `~/Library/Logs/X4 Online/` (the launcher logs and `selftest.txt`)
- In the bottle, `drive_c/users/<you>/AppData/Local/X4 Online/repo/.local/` (the mod's run logs; the files ending in
  `.log` and `.txt` are enough)
- From the Windows player: the same game's report (its `repo\.local` logs)

The bottle folder is `~/Library/Application Support/CrossOver/Bottles/<bottle>/`. In Finder: Go → Go to Folder.

Leave out saves of your own unless asked.

## Remove

Run `uninstall-crossover.command` the same way. It stops Silver's Multiplayer Mod, runs the installer's removal in the bottle,
and deletes the Desktop launcher (one with the mod's old name too) and `C:\x4online-setup`. `--purge` also deletes the
logs. CrossOver, the bottle, Steam and X4 stay.

## A server on a Mac: not tried yet

The server package has `server-mac.command`: it copies the server into the bottle that holds X4 and starts it there with a
stand-in for the graphics driver, for programs it starts and no others. MoltenVK is then not needed. Nobody has run it on a Mac.

## For developers

- **Package:** `python tools/make_mac_package.py --msi X4-Online-<version>-windows.msi --out dist`. It writes the zip
  above, with the installer byte for byte and the scripts filled with its SHA-256 and the X4 builds
  (`x4_builds.py`).
- **Launcher under Wine:** `src/lockstep/launcher/wineplat.py`. Under Wine (`ntdll.wine_get_version`), it
  replaces the launcher calls of Windows programs Wine lacks with Windows API versions:
  - PowerShell's Win32_Process queries and tasklist → Toolhelp32 plus each process's command line;
  - netsh → no firewall rule.

  It also adds a second guard to the removal of game views: a folder that *is* one of X4's folders is never
  entered, whatever Wine reports. On Windows, nothing changes.
- **Check without a Mac:** `tests/test_wineplat.py` (Windows) and `tests/test_mac_package.py` (bash, with a fake
  CrossOver tree and a fake `wine`).
- **`wineplat selftest`:** the install script runs it in the bottle.
- **The first real test on a Mac:**
  1. the Reporting list above;
  2. then the mod's census between the Mac and a Windows PC (a two-client session, 5 minutes, census at the
     start and the end). This answers the Rosetta question.
