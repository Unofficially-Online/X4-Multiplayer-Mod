# x4ls launcher

`python tools/x4ls.py <command>` runs lockstep clients on one Windows PC. Every
client is a separate, windowed X4 process with its own game view and its own
disposable profile. A player's start (the Multiplayer page) makes that profile
anew too, but what he saved there by X4's own save menu, in a game of his own,
stays in its `save` folder (`Documents/Egosoft/X4/45xxx/save`), and the mod's
X4 lists it again. X4 started by Steam has the player's own profile and does not.

## Commands

| Command | What it does |
|---|---|
| `doctor [--overlay DIR]` | Finds X4 (the chosen folder, Steam's library folders, GOG's list of installed games), verifies that `X4.exe` is a build the gate accepts (supported: the current X4 version from Steam, build 634655; [X4-BUILDS.md](X4-BUILDS.md)), and checks that directly started clients can reach Steam |
| `snapshot --out FILE [--gamestart custom_creative]` | One client starts a new game, spawns the 12-ship gate fixture and saves it; FILE is the starting snapshot. X4 may refuse the save for a while (a story start's first lines): the capture waits up to 180 s of game time and says X4's reason (`capture: SAVE_WAIT ... reason=...`; live 4 Dec at the Terran cadet start: `cutscene`, the wingmate's call, 8.5 s); a capture X4 refused that long is made again with a fresh X4, up to 3 captures (`session.capture_snapshot`, also for `new-session` and `resume`; 4 Dec). Test only: `X4LS_TEST_CAPTURE_SAVE_WAIT=S` ends the wait after S game seconds |
| `session --clients N --overlay DIR [--snapshot FILE] [--ticks T] [--observe] [--lookahead 1] [--fast] [--steam-fix]` | Starts the relay and N clients, tiles their windows, waits for the relay to finish, collects logs into `.local/runs/<time>/` and cleans up |
| `play --overlay DIR --snapshot FILE [--stall-drop 15] [--timeout 0]` | A session for people (docs/PLAYTEST.md): desyncs are silent (relay `--observe --keep-going`), error rows go to `errors.log` instead of ending the session, a client that stops or exits is dropped after `--stall-drop` seconds and the others play on; lookahead, tick rate and length come from the overlay (`tools/build_play_overlay.py`) |
| `play ... --remote-slots K --bind IP --allow-from IP --port P` | The same with slot K on another PC: the relay listens on this PC's address, and the launcher prints the `join` line for the other PC (docs/PLAYTEST.md "Two PCs"); `--close-when-over` ends an unattended run with its session |
| `play ... --background` | The windows open behind the other windows and stay there, muted, below normal priority; the keyboard and the mouse go back to the person's window at once. A click, the taskbar or Alt+Tab shows a window until the person goes to another one. For benchmarks: `docs/BENCHMARK.md`. |
| `play --solo K --overlay DIR --snapshot FILE [--clients N]` | One X4 only, for player K of the overlay's N-player session: the relay stands in for every other slot from the start, so what player K sees and hears can be tested without more X4 windows (see "One X4 for one player" below) |
| `join --relay HOST:PORT --token T --slot K --clients N --arm-at UTC --overlay DIR --snapshot FILE` | One client on this PC for slot K of that session (the same overlay and snapshot as the host), logged as `play` does |
| `lobby --overlay DIR --snapshot FILE [--port 47000] [--bind IP] [--lane 1]` | This PC's X4 opens in its main menu with a **Multiplayer** entry (Host a game, Join a game). The same command on every PC; see "Lobby" below |
| `lobby ... --server-file server.json` | The same with a kit's server: the page has **Join** only, the relay runs on the server, and the run folder is sent there when the game is over |
| `lobby [--kit DIR] [--master URL \| --no-master] [--request TEXT]` | Netplay (every kit without a server; docs/NETPLAY.md): Host a game, Join with a code or an address, the public and LAN lists; a release kit needs no `--overlay`/`--snapshot` |
| `lobby --page-preview STATES.json [--shots DIR] [--display N]` | Test: X4 shows the Multiplayer page alone with each state of the file in turn (no flow, no network; `tools/dev/page_preview_states.json` has every phase but `session`), below normal priority and without taking the focus, a picture of the window per state into DIR, then closes. `--preview-pipe`: the page reads the states through named pipes of its own (prefix `x4mp-preview`) as a Steam-started page does from its helper, and its requests are logged; `tools/dev/page_preview_steam.json` has the Steam path's states and the in-session page. `--display N` also puts a normal lobby's window on that monitor |
| `lobby ... --auto-start` | Test: a game hosted from this lobby (its `--request`, or what its page chose) starts by itself once every player has joined, as `x4ls host` does; without it the host's **Start** starts it (`tools/dev/netplay_live_check.py game` passes it) |
| `host --players N [--name NAME] [--public]` | `lobby` with Host already chosen: the game at the master server (else on the LAN), its code on the clipboard |
| `server --slots N [--draw K] [--ping-target MS]` | A headless server: `host` unattended, this X4 is slot 1 and parked, every other slot drops in (docs/NETPLAY.md "Headless server") |
| `join --code CODE \| --address HOST[:PORT] \| --game-id ID` | `lobby` with that join already chosen (a join code, a long invite code, an address of the LAN, a VLAN or a VPN, a game of the public list) |
| `games [--lan] [--json]` | The master server's public games (and with `--lan` the games announced on the LAN); no X4 |
| `serve --overlay DIR --server-file server.json [--bind 0.0.0.0] [--runs DIR]` | The server of such a kit (Linux or Windows, Python only): admits the launchers that prove the kit's key, starts the relay when the overlay's player count has joined, stores the players' logs, then takes the next players |
| `join --server-file server.json --overlay DIR --slot K \| --start GAMESTART` | Join the game that runs on a kit's server in an open slot (a drop-in game: `serve` with an overlay that has open slots); the server admits this PC and hands out the saver's join files |
| `session ... --checkpoint-at T` | Every client saves the world right after tick T (`clientK/save_001.xml.gz`); the session ends there (outcome `checkpointed`) |
| `play ... [--keep-saves 3]` | With an overlay that saves periodically (`tools/build_play_overlay.py --save-every MINUTES`, default 15), every client's saves are collected in `RUN/saves/c<K>-t<TICK>.xml.gz` (see Periodic saves below) |
| `resume --save RUN/saves/c1-t<TICK>.xml.gz --spec SESSION/spec.json --overlay PLAY_OVERLAY --gate-dll DLL --out NEW [--minutes M] [--display N] [--no-focus]` | A new session from the world of a periodic save: prepares the save (one client), registers it and builds its play overlay in `NEW`; then `play --overlay NEW/overlay --snapshot NEW/session-save.xml.gz` |
| `continue --save SAVE --gate-dll DLL --out NEW [--overlay FIRST] [--minutes M]` | A new session from any save of a session, every player as saved (see "Milestones" below): a periodic save `RUN/saves/c<K>-t<T>.xml.gz`, a person's save `RUN/saves/player/<name>-t<T>.xml.gz` or a milestone save `RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz` (`--milestone` is the same), with its `.json` beside it; no X4 runs, the save is used as it is; then `play --overlay NEW/overlay --snapshot NEW/session-save.xml.gz`. `resume --continue --save FILE` is the same |
| `continue --save SAVE --session SESSION.json --overlay FIRST ...` | The same for a save without a sidecar (a periodic save of a build before 25 Nov): the session.json and a folder with the play recipe stand in for it; slots 2..N from their saved player objects, the stories claimed again by their scripts' names |
| `host --milestone SAVE [--name NAME] [--public]` | Netplay: host the game continued from that save (any kind with its sidecar; `continue` makes the session once, kept in the kit's `sessions/continue-r-<save>-<gate>`); joiners download it as any hosted session. A save without a sidecar: `--session SESSION.json --overlay-recipe DIR` as for `continue`. Every player's ship starts at rest; `--keep-flight` keeps the saved travel, speed and autopilot (also for `continue`) |
| `host --continue SAVE_ID [--name NAME] [--public]` | Netplay: host a saved game of this PC from that save (the page's **Continue a game** and the save chosen there, request `CONTINUE\|<public>\|<save id>\|<name>`; "Saved games" below): any save's id (`saved-games --all`), or a game's id for its newest save; every player as saved, each returning player in the slot of its chat name |
| `saved-games [--runs DIR] [--json]` | This PC's saved multiplayer games, one line per game (its newest save): the id `host --continue` takes, date, name, save, players and their names, mode, start, time played |
| `saved-games --all \| --game ID` | Every save of every game (`--game`: of that game; its id or any of its saves' ids) under its game's line: id, date, kind (autosave, saved, milestone), time played, name, players; `--json` carries each game's saves as `list` |
| `lobby/host/join ... --chat-name NAME` | This player's chat name for the session (`native_gate_chat_name`; default: the name the multiplayer profile kept from `/name`); a continued game gives a returning player the slot of its name |
| `triage RUN [--steam-fix]` | Reruns a diverged session with diagnostic windows over the 300 ticks before its first mismatch and writes `RUN-triage.txt`; `--report-only RERUN` only reports |
| `clean` | Stops processes and removes views left behind by a crashed session |
| `steam-fix [--restore]` | See "Steam" below |

## Emulated internet delay in test runs (`--net-delay`, `X4LS_NET_DELAY_MS`)

Every multi-client test session `x4ls play` and `x4ls session` start on one PC plays as over the internet: the relay
holds every datagram for half of an emulated round trip in each direction (relay `--latency-ms`). The default is
**150 ms** (`session.NET_DELAY_DEFAULT_MS`, user decision 1 Dec 2026).

- `x4ls play ... --net-delay MS` (or `x4ls session ... --net-delay MS`) sets it for one run; `--net-delay 0` turns it off.
- `X4LS_NET_DELAY_MS=MS` in the environment sets it for every run that does not pass `--net-delay` (tools that start
  `x4ls play` for you, such as `tools/dev/release_check.py`, `tools/dev/action_tests.py` and `tools/dev/mission_matrix.py`,
  pass the environment on): `X4LS_NET_DELAY_MS=0` for a run without delay.
- Without either: 150 ms when every played client is on this PC; 0 for `--solo` and for sessions with players on
  other PCs (`--remote-slots`, a bind address other than 127.0.0.1: they have a real network).
- The launcher log says `relay: emulated round trip 150 ms`; the relay log `NATIVE_GATE RELAY LATENCY round_trip_ms=150`.
- The netplay paths (`x4ls host`, `x4ls join`, `x4ls lobby`, `x4ls serve`, the master's relays) never add delay.
- Jitter and loss on top (relay arguments after `--`): `-- --latency-jitter-ms 80 --latency-loss 2` (round trip
  150..230 ms, every datagram lost with 2% in each direction). `X4LS_NET_LOSS_SLOTS=3=10` in the environment (relay
  `--latency-loss-slot`): player 3's line alone loses 10%, with an emulated delay only.

With the adaptive window (the default for play sessions without drop-in slots, docs/NETPLAY.md "Input delay") a
150 ms session runs at full speed (k=5, pilot delay 8 ticks); a session that needs a fixed window (drop-in slots,
`--solo`, an overlay with its own `native_gate_lookahead`) runs at about 0.36x at 150 ms with k=1. Measured 1 Dec on
this PC, 2 clients, 30 Hz: fixed k=1 0.98x / 0.81x / 0.50x / 0.36x / 0.24x at 0 / 50 / 100 / 150 / 250 ms; adaptive
1.00x / 0.99x / 1.00x / 0.99x / 1.00x (k=1/2/4/5/8). `X4LS_FIXED_WINDOW=1` keeps the fixed window for a comparison.

## Lobby

`x4ls lobby` is `play --remote-slots` and `join` without the command lines: who plays and when the snapshot loads
is chosen in X4's main menu.

- Every PC runs the same command with the same play overlay (one without open slots) and snapshot. X4 starts in
  its start menu; the overlay is installed, but only `tools/dev/native_gate_lobby.lua` runs. It adds **Multiplayer**
  above Settings.
- **Host a game:** the launcher makes a token, listens on TCP `port + 1` and puts the invite code
  `X4MP-<address>-<port>-<token>` on the clipboard (the page shows it too). `--bind` names the address the other PCs
  reach; the default is this PC's primary IPv4 address.
- **Join a game:** the launcher takes the invite code from the clipboard, connects to the host and proves the token
  and that it holds the same overlay and snapshot. The host refuses another kit, a wrong code and a full game, and
  the page says why.
- When every slot is taken the host starts the relay for the joiners' addresses, picks the load second
  (`--load-wait`, 30 s) and tells every launcher. Each one writes the session into its `config.lua` and its game runs
  the overlay's files. From here on it is the session `play` and `join` make: the same relay, gate and overlay.
- The session's end closes X4 (there is no way back into the lobby yet). A second X4 on the same PC takes `--lane 2`.
- X4's UI Lua has no `io` library and refuses the Win32 calls of LuaJIT's `ffi` ("Access to FFI function ... is
  restricted"), and `require` does not find extension files. `loadfile` works and reads a changed file again. So the
  game sends its choice as a log row (`[X4LAN] LOBBY REQUEST HOST`), which the launcher follows, and reads the
  launcher's answer from `extensions/x4_lan_lab/lobby/state.lua`. The launcher reads and writes the clipboard.
- X4 has to be started by this command (`PLAY.cmd` in a playtest kit). A start from Steam has no overlay and no
  launcher, so no Multiplayer entry.
- **Netplay** (`src/lockstep/launcher/netlobby.py`, docs/NETPLAY.md "Launcher notes"): a kit without a server gets the
  netplay page. Hosting uses the kit's own session or one `x4ls new-session` makes once (X4 closes for its capture
  client and comes back with the session); the game goes to the master server (its ports mapped, the relay on this PC
  when the master reaches it, else the master's), or to the LAN lobby without one. Joining downloads the host's
  session, checks it against this release and builds the overlay here with this kit's own gate DLL; X4 starts again
  with it before the player counts as ready.

## One X4 for one player (`play --solo K`)

`x4ls play --solo 2 --overlay SESSION/overlay --snapshot SESSION/session-save.xml.gz` starts the relay and client 2
only. Use it for what one player sees and hears: player 2's sound, call video, HUD, gun gimbals, the stand-up. The
overlay and snapshot are the session's own (`x4ls new-session` or `tools/build_play_overlay.py`); nothing is rebuilt.
`--clients` defaults to the overlay's player count. K may be any slot, 1 included.

- **What the relay does.** It runs with `--stand-in` for every other slot (`DropBarrier` in
  `tools/dev/native_gate_relay.py`). From tick 0 each of those slots gets a stand-in row: client K's game time, real
  time and digest, and an empty input blob. From the first permit that carries proposals (tick k+1, proposal tick 0)
  every permit names those slots in its drop mask, `k/<mask>`. This is the protocol 4 drop. In live sessions it is
  used for a player whose X4 stopped. Here it starts at proposal tick 0, before anyone has played.
- **What client K's gate does.** It treats the drop as it treats any drop (`core/net/lookahead.h`,
  `players/input/pilot_inputs.h` `pilot_drop_note`). Each stood-in slot counts as dropped from proposal tick 0. From tick
  `pilot_delay` on it needs no record, which is long before the pilot window starts at 40. The seat stays and is
  neutral: no input, no view, no trigger, its hits native, its ship still watched for death. Slot 1 is X4's own player
  (MD's player). It sits idle in its ship, and the stock path replays nothing for it. Slots 2..N other than K are
  built and seated at the take as in every session, and then idle.
- **Navigation octrees.** X4 shows a station's or ship's navigation octree once every slot that plays has built it
  (`native_gate_nav_octree` 'agreed', `determinism/navigation/nav_octree.h`); a stood-in slot reports nothing and is not waited for.
  Until 25 Nov the stood-in slots held every octree of a solo run hidden to its end (`NAV_OCTREE_STOP ... shown=0
  agreed=0 waiting=15`): X4's autopilot to a station's dock then ended 230 to 470 m in front of the dock, for player 1
  and player 2 alike, and the ship never came within the docking computer's reach of its pad (runs of 25 Nov at the
  trade station IDJ-703 of the terran1 start). The same held for every game with an open slot or a dropped player.
  The status's `silent=` names the slots not waited for at the last admission, `unheard=` counts the octrees agreed
  without them.
- **No gate or probe change.** The slot is per client (`@X4LANE_SLOT@`). The overlay does not say who else plays.
  Client K's pilot window, presentation scope (`players/slots/pilot_present.h`, client local) and per-player missions are
  the same as in an N-client session. The other slots' players exist in the world, so other players' ships and figures
  can be seen too.
- **Why not the hot join's absent slots.** An absent slot's player is built and seated at its handover. Slot 1's
  player is the save's own, so an absent slot 1 is refused by the overlay builder (`--join-absent`: 2..8), the probe
  (`native_gate_join.absent`) and the gate (`pilot_absent_arm2` refuses bit 0). The drop path covers slot 1. It was run
  live mid-session on 4 Nov (d3drop1, protocol 5), not yet from tick 0.
- **Refused** (before anything starts):
  - A protocol 3 or 5 overlay: the drop mask is protocol 4's, and the defaults' lookahead 1 is protocol 4.
  - An overlay with open slots (`--open`): its absent slots belong to the hot join's relay, which never stands in for
    slot 1.
  - `--remote-slots`.
  - `--clients` other than the overlay's players.
  - A slot outside 1..N.
- **What it cannot show:**
  - Desyncs. The stand-ins copy client K's digest, so the relay compares K with itself.
  - Anything that needs another person: a trade between players, player 1 hailing player 2, two players at one
    console.
  - Client 1's own fixes (`pres_plan_canon` runs on client 1 only).
- **Look for** these rows in `client<K>/x4ls-c<K>.log` (here for `--solo 2` of 3). At the end:
  `LOOKAHEAD_STOP ... dropped=05`. In the `PILOT_INPUTS` and `PILOT_INPUTS_STOP` rows:
  `dropped=5 drop_skips=<n> drop1=0 drop3=0`. Both mean the gate took slots 1 and 3 as dropped at proposal tick 0.
  `relay.log` starts with `NATIVE_GATE RELAY STAND_IN slots=1,3 from=0 played=2`. `summary.json` has `solo` and
  `stand_in`.

## How a client is isolated

- **Game view:** `<game drive>:\x4ls-lanes\cK` holds hard links to the
  installation's top-level files and junctions to its folders, so nothing is
  copied. `extensions\` is a real folder with junctions to the official DLCs and
  this client's own `x4_lan_lab`. Third-party mods in the installation are not
  linked. The probe finds the gate DLL relative to the working directory, so it
  has to run from the view. Removing a view unlinks; it never enters a junction.
  Links are found by their reparse attribute (`game.is_link_or_reparse`), not by
  `Path.is_junction`, which Python 3.10 and 3.11 lack. Before 24 Nov 2026 a view
  removed under those versions deleted the game's files through its junctions.
- **Profile:** `-personalfolderid` uses 45850, 45851, 45853 to 45858 for clients,
  and 45841 for snapshot capture only. The profile is wiped before each run,
  then gets a windowed `config.xml` (autosave off, protected UI off) and the
  snapshot in `save_009`. Any other profile id, including your own, is refused.
  A player's start (x4ls lobby, the netplay page the Steam helper runs) then
  copies in the player's own settings ("Own settings" below); test clients never.
- **Extension:** `src/lockstep/base` plus the overlay, with
  `@X4LANE_PORT@ / TOKEN / SLOT / CLIENTS@` filled in per client. The overlay's
  manifest is checked first.

## Test universes with fewer sectors (`--universe tiny|small`, `X4LS_UNIVERSE`; test only)

A test session can run in X4's own galaxy with most clusters taken out, so each X4 needs less memory and less work per
step. `tests/fixtures/universes/x4mp_universe_tiny` (10 of the 127 clusters) and `x4mp_universe_small` (28) are
extensions of our own XML: a diff of X4's galaxy macro that removes the other clusters and every jump gate or accelerator
link with an end outside the kept ones (`tools/dev/small_universe.py` makes them from the installed game and lists the
clusters and what needs each; `--check` compares). The galaxy keeps its name, so every stock start is unchanged and the
404 god.xml stations and 1093 jobs that place themselves in `xu_ep2_universe_macro` come for the kept clusters.

- `x4ls snapshot` / `new-session ... --universe small` captures in it; the save names the extension in its `<patches>`
  header (`save="1"`), and `x4ls play`, `session`, `join`, `resume` and `continue` run a save's universe by themselves
  (a contradicting `--universe` is refused). `X4LS_UNIVERSE=small` in the environment does the same for tools that start
  x4ls (the release check keeps its sessions per universe, `.local/release-check/sessions-small`).
- Far-apart players (the standing rule: every live test has a phase with the players in different clusters): tiny keeps
  Sol and Argon Prime, which no gate joins in it. `x4ls new-session --base-start x4ep1_gamestart_terran1 --start
  2=custom_creative --omit 2=world --universe tiny` puts player 1 in Mars and player 2 in Argon Prime;
  `--start 2=x4ep1_gamestart_discover` puts player 2 in Sacred Relic.
- new-session refuses a start or a hull outside the universe. A view links the extension from the checkout and the
  profile enables it, as `X4LS_EXTRA_EXTENSIONS` does for a mod (which now also takes an absolute folder path).
- Never in a kit: `tests/` is left out of every release kit, so a kit has the full galaxy only.
- What it cannot stand in for (the release check keeps one full-galaxy pass): the economy at full scale, anything a story
  or plot needs outside the kept clusters, flights across the map, the map's full extent and cost, the memory and step
  time of the whole universe, and earlier sessions' saves (a full-galaxy save loads only in the full galaxy).

## Own settings (1 Dec)

The map remembers how you want new orders to affect the queue. Your own `orderqueue` answer carries over.
If you have never chosen an answer, the launcher uses `keep`. You can change it in the game.

At startup, `chatkeys.py` checks the multiplayer profile's copy of `inputmap.xml`. It skips chat keys already
bound to a game control either alone or with Shift (X4's debug actions, `INPUT_ACTION_DEBUG_*`, do not count:
every default map binds F11 to one). The defaults are `slash`, `backslash` and `f11`; in a game `slash` and
`backslash` are the keys that type `/` and `\` on the player's layout. If all of them conflict, it tries the first
free key in `/ \ ] [ ; ' = -`. The session records the resulting keys in `native_gate_chat_keys` and any conflicts in
`native_gate_chat_switched`. Chat announces a change once when the session starts.

On Linux, `framegen.py` reads the `fsr3g` setting in the multiplayer profile's `config.xml`. If X4's AMD FSR Frame
Generation is on, the session gets `native_gate_chat_told` and that player's own chat shows one line about it, once per
launcher start: X4 has crashed inside it for some players, and the line says where the switch is. Other players do not see
the line, and FSR's upscaling alone does not cause it. If X4 ends inside frame generation (`exitwhy.in_frame_generation`),
the Multiplayer page says so and names the same switch. Nobody has shown yet that turning it off prevents the crash.
On Windows with an AMD card the same call ends in a fault of the card's driver; what follows such an end is the same there.

After such an end the next start of the multiplayer X4 has `fsr3g` off. The note is `framegen.json` beside `player.json`, and
`profile.prepare` writes the setting over the import into the multiplayer profile only; the player's own profile is not
changed. The player is told on the Multiplayer page and once in the chat. Turning the setting on in X4's own display settings,
in multiplayer, puts it back. The page has no switch for it; the request of older pages, `FRAMEGEN|0/1`, is still understood.

A player's X4 runs in a launcher profile, so it used to start with X4's default window, graphics, sound and key
bindings. `ownsettings.py` copies the player's own ones in at every start of a player path: `x4ls lobby` and the netplay
page (`netlobby.py`, what the Steam helper and the "Silver's Multiplayer Mod" shortcuts run). Not for test windows (`--display`,
`--page-preview`, unless `X4LS_OWN_PROFILE` names the source), not for `x4ls play`/`join` lanes and not for the
capture X4.

- **Which profile.** `X4LS_OWN_PROFILE=DIR` if set; else the logged-on Steam user's folder (Steam's `ActiveUser` is
  X4's personal folder id); else the numeric folder under `Egosoft\X4` with the newest `config.xml`/`inputmap*.xml`,
  searched in the shell's Documents, `%USERPROFILE%\Documents` and `%USERPROFILE%\OneDrive\Documents`. Folders
  45800..45899 are ours and never taken. `X4LS_OWN_SETTINGS=0` turns the import off.
- **Read only.** The own profile's files are opened for reading and copied; nothing there is written, moved or locked
  (test `test_own_profile_is_only_read`). The launcher log names the files and their source, never a path or id (the
  lobby log reaches the server).
- **What comes over.** `config.xml`: every element except `ownsettings.SESSION_CONFIG`: resolution, window mode
  (fullscreen/borderless), vsync, present mode, frame limit, graphics quality and every graphics option, upscalers,
  gamma, FOV, HUD (UI) scale, cockpit camera scale, volumes, subtitles, mouse steering style, confine mouse, radar and
  HUD display options, rumble, Tobii. `inputmap*.xml` (byte for byte but SESSION_PARAMS): key, mouse and
  joystick bindings, inverted yaw/pitch/throttle/strafe/on-foot axes, sensitivities, dead zone.
  X4's frame limit comes over raised to 120 when it is on and lower: X4 waits for it inside the step, so one player's
  limit of 30 held everybody at some 20 steps/s (`lift_frame_limit`; the launcher log says it; the own X4 keeps its
  number). `X4LS_KEEP_FRAME_LIMIT=1` takes the player's own number over. With frame generation on, X4 divides the limit by
  the pictures it makes of one, so there the least is 240 (FSR) or 480 (NVIDIA).
  Language follows Steam. Players may use different languages. At each start, the launcher writes
  `x4ls-speech-lengths.bin` into the disposable profile. It counts the English text in the game's own
  catalogs locally and stores only numbers. With `native_gate_speech_language`, every client uses those
  lengths to determine when a spoken line ends.
  Not copied: `userdata.xml` (unlocks and progress), saves, construction plans. `uidata.xml` (menu state) comes over once,
  when the multiplayer profile is made; the options of a mod that is used in multiplayer for the first time come over then
  (`modoptions.py`, [MODS.md](MODS.md)).
- **Timelines progress (5 Dec, `timelines.py`).** Of the own `userdata.xml` only the keys of X4's main-game Timelines
  rewards are read: `<scenario>_best_rating` of the eleven scenarios whose rewards the main game gives (Signal Strength,
  Dragonfyre, the three races, Impeded Extraction, Antigone, The Fade, Omicron Lyrae, President's End, Brennan's
  Trial) and `hub_a6s4_complete` (the epilogue). The file is opened for reading only (at most 4 MiB, no DTD or entity
  expansion; test `test_own_profile_is_only_read`), nothing is copied into the multiplayer profile, and the ratings go
  into this player's own client config only (`native_gate_timelines_own`, its line in `config.lua`). The game tells
  them to the session (docs/PLAYTEST.md "Timelines rewards per player"). The log names the keys, never a path or id:
  `timelines: own Timelines progress race_1=3, ...`. Player paths: `x4ls lobby` (its session, the netplay page's
  session and a drop-in join in place) and a player's own hot join. `X4LS_TIMELINES=0` turns it off. Test lanes never
  read an own profile: `X4LS_TEST_TIMELINES='1=race_1:3,escort_1:1;2=dragonfyre:2'` gives a test client ratings (the
  short names), or `X4LS_TEST_OWN_PROFILE` names a test folder whose `userdata.xml` is read.
- **The window as in the player's own X4 (4 Dec).** A player's import leaves the launcher base's window settings out
  (`ownsettings.BASE_WINDOW`: `fullscreen`, `borderless`, `res_width`, `res_height`, `antialiasing`, `vsync`,
  `confinemouse`; `profile.config_xml` writes a test client's windowed 1280x720): a setting the own `config.xml` lacks
  has X4's default, as in the own X4 (X4 writes no `res_width`/`res_height` until the player picks a resolution, so a
  fullscreen or borderless X4 takes its display's size); `adapter`, `gpu` and `autogpu` (the display and the graphics
  card) come over with the rest. A base value an earlier start wrote and the multiplayer config still holds unchanged
  is not carried as the player's (the STAMP's `carried` names what came from the multiplayer config); a window the
  player set in a game stays (an override, or carried). The launcher never moves a player's own X4 window
  (`session.Options.own_window`: `window_move` put it at the primary display's corner 20 s after its start, wherever
  it was), and a drop-in join's own X4 imports the settings too (`JoinOptions.own_settings`). Test clients (`--display`,
  lanes) keep the launcher's fixed window. Live 3 Dec (0.25.2): a player with three displays (2560x1440 main) whose own
  config said fullscreen without a resolution got a fullscreen 1280x720 X4; he switched it to borderless in the game
  and the cursor no longer met what it clicked. The gate keeps no window size, client rect or DPI of its own (the only
  cursor reader, `players/input/pilot_device.h`, is off by default and asks `GetClientRect` at every sample); whether X4
  itself mismaps the cursor after a fullscreen to borderless switch at a resolution below the display's in single
  player has not been checked.
- **Without own settings (15 Dec).** A player's start that finds no own profile, or whose own `config.xml` cannot be
  read or parsed, got the test window (windowed 1280x720) and lost every option set in the last multiplayer game at
  the next start (a player's report: "keeps going to a windowed screen; any change to borderless reverts"). Now it
  leaves the test window out (X4's defaults) and keeps the multiplayer profile's own settings from its last start
  (`ownsettings.keep_without_own`, `without_own_config`; never the session's), so a window mode picked in the game
  stays. Log: `own settings: none (no own X4 profile found); kept from the last multiplayer game: ...` or
  `config.xml (..., own config.xml not used (<why>), multiplayer profile)`. X4 keeps its display mode in two elements
  (`fullscreen`, `borderless`; neither = windowed): a newer single-player mode ends both halves of a multiplayer
  override (`ownsettings.WINDOW_MODE`). A multiplayer profile inside a OneDrive folder is said in the same log line
  (two PCs of one account share the folder, and each start rewrites it).
- **What stays the session's** (dropped from the import, so X4's default holds on every PC as before; `autosave` and
  `uisafemode` are then forced false): autosave and its interval, protected UI mode; `effectdistance`,
  `chardensity`, `trafficdensity`, `gamespeed` (what the simulation does); `nosound`, `speaktargetname` (speech
  timing); the flight and combat options the replayed control path or the death path reads:
  `emergencyeject`, `fpusecameraforward`; `configversion`.
  Each player's own since 9 Dec: `togglemouselook`, `gamepadmode`, `improvedcontrollermode`, `orderqueue`; since
  17 Dec `aimassist` and `forceshootatcursor`: each player's guns follow their own aim assist and "shoot at the
  cursor" options (`native_gate_pilot_aim_own_options`: the gun aim is decided on the player's own PC and replayed
  from the record's bits, so the options are neither held nor in the per-step check); since 25 Dec `autoroll`,
  `collisionassist`, `toggleboost2` and `stopshipinmenu`: the player's choice goes with their record, and every PC flies
  that player's ship by it. `stopshipinmenu` counts only as set in a multiplayer game (`ownsettings.MULTIPLAYER_ONLY`):
  X4 writes its default, a menu stops the ship, into every config, and sessions have flown on under menus since 0.24.
  The launcher removes `yaw_into_roll`, `invert_mouse_roll` and `invert_mouse_yaw` from the multiplayer copy of
  `inputmap*.xml`. These are the steering settings held by `ownsettings.SESSION_PARAMS`.
  In a running game the session script puts Character density, Traffic density and the Reduced speed mode factor
  back at the next tick when a player changes them in X4's options menu (as Emergency eject and the Autosave interval;
  `ticklog.settings_held`, row `SETTINGS_HELD`, one notice line). FOV stays each player's own; the report's
  side-by-side shows it (`fetch_reports.py machine`, row `config fov`).
- **Throttle levers (9 Dec).** Each player keeps their own `bidirectionalthrottle` setting. A one-way lever at rest
  previously requested full reverse. The capturing client now converts its one-way range with `(v+1)/2`. Every client
  replays the recorded value in two-way mode and restores its local setting after the handlers return. This also covers
  scripted axes and releases on death. A change in the options menu applies on the next lever move. The launcher
  ignores defaults from older multiplayer profiles that had the setting removed.
- **Adaptive mouse steering is each player's own (6 Dec).** Until then `mouse_steering_adaptive` was taken out too, so X4's
  default (on) held whatever the player had set: the sideways mouse rolled the ship instead of turning it whenever X4's
  adaptive rule said so (whole hand-test games of 6 Dec). X4 reads the switch (`input+0x912a`) only where the mouse becomes
  yaw or roll: in `d88a10`, and for two axes (`0x2f4b744`, `0x2f4b74c`) that only `d88a10` reads. `d88a10` runs for the record
  on the player's own PC and the others replay its three results, so their own switch has no part in it. Live 6 Dec: player
  2 switched it off in the options menu while player 1 had it on; the record changed from roll to yaw and the game stayed
  in sync over the 3,600 steering steps after it. It is not in the settings fingerprint (the 1 Dec probe below turned it
  over together with yaw into roll, which is).
- **Detail settings (read from X4 9.00, 1 Dec; a player 2 saw less detail than in single player).** `lodfactor` comes
  over since 1 Dec: higher is more detail. `Lua::SetLODOption` stores it at `[0x6cf1910]+0x18` and derives
  `+0x1c = x^2 - 2.5x + 2` (0.25: 1.44, X4's 0.5: 1.0, 1.0: 0.5), and the only readers of either are the draw: the
  render queue's level-of-detail pick `0x74ff70` (called from `Positional::vfunc693`, the draw entry; an object's
  projected size divided by `+0x1c` and by its distance to the camera of the view being drawn, so each client's own
  camera) and `VideoBase::RenderTarget_Render` (`+0x18` alone: only `X4::SetMovieCaptureMode`). `effectdistance` stays
  the session's: `SpawnEffect`'s placement `0xd71340` makes an effect's visible distance from it
  (`(100 + 4900 * effectdistance)` times the effect's own), and EffectObject creation `0xd717a0` skips an effect
  farther from the camera than that: effect objects are the simulation's (component IDs, RNG draws;
  `determinism/attention/region_camera.h` 'effects'), so a different value is a desync (on 3 Dec a player at 0.30
  against the host's 0.50 split at tick 30600). The options menu writes it at any time (the slider, a graphics
  preset, restoring the defaults), so since 3 Dec the gate's effects group gives the simulation's cull 0.5 whatever
  the setting, from its arm before the session's save loads (X4's field holds 0.5 until the install, then the
  player's value again; 0.25.2 held it from tick 1 only) (`determinism/attention/region_camera.h` 'Effect distance'; status
  `effect_distance=simulation/own`); the player's
  value stays in X4's settings and reaches nothing of the simulation. A player whose own `lodfactor` is below
  0.5 saw more detail in multiplayer until 1 Dec, not less; what thins out on player 2..N's screen far from player 1
  in one sector is the simulation's camera-centred content, which the session anchors at a view point
  (`determinism/attention/region_camera.h`): asteroid and debris fields around view point 1 only (one region holder), short-lived
  effects near player 2 but not from player 2's own ship culled for view point 1 until 2 Dec (since then an effect is
  judged from the view point of its sector nearest to it, on every client alike: the shots, impacts and explosions of
  a fight beside player 2 are made, and heard), mass traffic and highways answered for view point 1 when both players
  share a sector.
- **Changes made in multiplayer (3 Dec; per setting since 4 Dec).** An option changed in X4's options menu inside a
  multiplayer game stays for the next games: the newest change of each setting wins, from either profile. The profile
  is wiped at each start, so the launcher keeps its own record in the multiplayer profile, never in the player's:
  `x4ls-own-settings.json` holds what this start wrote (each `config.xml` setting; per inputmap file each `<param>`
  value and a digest of the rest, its bindings) and what the own profile held then; `x4ls-mp-settings.json` holds the
  overrides (`config`, `params` per inputmap file, `bindings` with `x4ls-mp-inputmap.xml` for a file whose keys
  changed). At the next start, before the wipe, a setting the multiplayer files hold with another value than the one
  written was changed in that game (X4 itself writes the same values back: compared as numbers where they are numbers,
  and a setting X4 fills in that the start did not write is X4's default, not a change); an inputmap file's bindings
  likewise. Such a change becomes an override and wins over the import at every start, until the player changes the
  same setting (an inputmap param, that file's bindings) in single player: then the own profile's value no longer
  matches the one the override was made against, the newer single-player change wins and the override ends. A change
  of another setting leaves it alone (until 4 Dec an inputmap file was one setting: a key bound in single player ended
  a sensitivity changed in a game). File times cannot tell which is newer (X4 rewrites `config.xml` at every start).
  The rest comes from the own profile as before; a setting only the multiplayer files have stays. Overrides belong to
  one own profile (another player's or source's start ignores them); 0.25.2's whole-file inputmap override is read
  as bindings plus params.
  In the game itself the options the simulation reads (6 Dec: stop ship in menus, collision avoidance, toggle boost,
  inverted steering, yaw into roll, emergency eject; until 17 and 25 Dec aim assist, shoot at the cursor, auto roll;
  speak target name) go back to the session's value before the next step, with a notice on that player's screen
  (`players/input/pilot_stock.h` `pstk_settings_hold`, the probe's `settings_held`; rows `SETTINGS_HELD`).
  The session's settings stay enforced whatever was changed in a game (`SESSION_CONFIG`, `FORCED`, `SESSION_PARAMS`);
  a change to one of them is logged ("kept the same for every player (not changed): ...") and the multiplayer page says
  so under its first lines, with X4's names for them (`ownsettings.held_notice`), also when the start had not written
  it (X4 adds a `SESSION_PARAMS` line when the player turns it over, `X4_FILLS` apart: the session settings X4's own
  config upgrade `0x121d130` writes). A per-player value for these needs
  the gate to replay each player's input with that player's values (`pstk_settings_using`); until then they are the
  session's.
  Until 3 Dec the own profile's value always won, so a change made in a game was gone at the next start (a player's
  0.25.1 report: "editing settings doesn't save"); until 1 Dec the newer file won as a whole, so after the first game
  nothing of the own config came over (volume 0.24 against the own 0.13, 3840x2160 against 2560x1440). X4 saves
  `config.xml` at each option change (each `Set...Option` calls the config writer `0x1264c50`; only `-dontsaveconfig`
  stops it), so how a restart closes X4 loses nothing of it.
- **Test hook.** `X4LS_TEST_OWN_PROFILE=DIR` (or `K=DIR;K2=DIR2`) gives `x4ls play` test clients an own profile, to
  check that imported settings keep a session in sync.
- **Probe (1 Dec).** The stock control path fingerprints the user options it reads into the per-tick receipt
  (`pstk_settings_using`; differing values are a desync). A solo client with an own profile whose every imported
  control and display option was off X4's default (all inputmap params inverted, sensitivities, dead zone; FOV, HUD
  scale, radar mode, mouse steering style ...) had fingerprint 35d801a2... instead of X4's default 8b30ae0d...
  (`PILOT_INPUTS ... settings=`). Halving: the config.xml part, the 11 yaw/pitch/throttle/strafe/on-foot inversions
  (turned on) and the sensitivities with the dead zone each left it at the default; the two adaptive steering switches
  with yaw into roll changed it, and so did the three roll inversions turned off (X4's default is on; probe B, every
  switch off). With those six taken out, the same own profiles (A every switch on, B every switch off) give the default
  fingerprint (solo runs on the 0.23.0 kit's discover session, `X4LS_TEST_OWN_PROFILE`). The fingerprint only covers
  what the stock control path reads; a two-PC flight with one player's axes inverted has not been run.
- **Live check (1 Dec).** `x4ls lobby` (the netplay page) on lane 1 with `X4LS_OWN_PROFILE` naming a synthetic own
  profile (1600x900 windowed, gamma 1.3, HUD scale 1.2, music 0.25, subtitles on, toggle mouse steering rebound to F9,
  pitch inverted; autoroll off, lodfactor 0.2, autosave on): `lobby: own settings: config.xml (8 settings, own
  profile), inputmap.xml (own profile)`; X4 reached its start menu, rewrote config.xml with 1600x900, gamma, HUD scale,
  volume and subtitles kept, autosave and protected UI false, lodfactor X4's 0.50, no autoroll; inputmap.xml held F9
  and the inverted pitch; the own profile's files were unchanged (same SHA-256 and times).

## Steam

X4's `steam_api64.dll` finds the running Steam client through
`HKCU\Software\Valve\Steam\ActiveProcess\pid`. Current Steam clients can leave
that at 0, and then every directly started X4 stops with "Steam client is
required". Steam's own launch works but allows only one instance, and it asks
you to confirm the extra arguments.

`x4ls steam-fix` writes the running Steam's process id into that value and
records the old one. `x4ls steam-fix --restore` puts it back. The session
command never changes it by itself; `doctor` tells you when it is needed. Steam
still checks ownership as usual. Only `SteamAppId`/`SteamGameId` are added to a
client's environment. Copying a Steam-launched game's whole environment
crashed the Steam client once in testing.

Use `session --steam-fix` to register Steam's process id before each client and
restore the old value when the session ends.

### X4 does not reach a Steam that runs (`steam.reach`, `steamwhy.py`, 28 Dec 2026)

X4 asks `SteamAPI_IsSteamRunning` first: `steam_api64.dll` reads the pid named above and opens that process with
`PROCESS_QUERY_INFORMATION`. When that fails, X4 shows a box of its own, "X4 - Startup error: Steam client is required ...",
whose last line, "Steam error message:", is then empty (text there is Steam's own reason from its later `Init`). Windows
refuses that access to a process that runs as administrator when the asker does not. An X4 that Steam itself starts has
Steam's level, so it works from there.

- **Before the start** `steam.status()` makes the same try. Refused: the launcher starts no X4 and says that Steam has more
  rights than Silver's Multiplayer Mod, how that comes about without the player's doing, and what to do (`steamwhy.refused`). Windows' own
  list of programs it always starts as administrator is read (`steam.always_admin`, the tick in a program's Properties), so
  the window can name that tick. Both at the same level and still refused: another program may guard Steam. No entry for this
  Windows user at all: it says that too. What cannot be found out stops nobody. The reason and the row below are in
  `helper.log`, which a report takes along ("no X4 started: ...").
- **Before the X4 that Steam started closes** (Host, Continue, a join or "Restart in the multiplayer profile" on its
  Multiplayer page) the helper asks the same without a list of programs (`steam.closed_to_us`). Refused: nothing is made or
  downloaded, that X4 stays open and its page says why.
- **At every start** the log has one row: `before X4 starts: Steam level=user user=same desktop=same registered=yes
  answers=yes always admin=no up=4000s; X4 Online level=user`. `level`: `administrator`, `user`, or `closed` (Windows does
  not say, so it is above ours or another user's). `answers`: `yes`, `refused` or `gone`. `always admin`: `no`, `user` or
  `all` (whose tick). No name and no Steam ID is in it.
- **At X4's box** (looked for twice a second) the window says at once what to do, with "Start X4 again" where that helps. The
  box's text and the same row, read anew, are in the log. After OK in X4's box the launcher ends with those words, not with
  "X4 closed before its main menu came up"; an X4 that goes on behind its box takes them back after 5 s.
- **The X4 that makes a new game** (`session.capture_once`) is looked at the same way. At Steam's box it ends at once with the
  reason, and no second try closes the player's own X4 (`netkit.retry_alone`): it would stand at the same box.
- `cannot open process N: 5 (denied: ...)` in the log is Windows' refusal at an X4 that Steam started: it has Steam's rights.

Steam's `ActiveUser` beside that pid is not used: it was 0 on a PC whose Steam plays X4 every day.

### X4 late at its start menu (`menuwait.py`, 28 Dec 2026)

An X4 that is not at its start menu after 240 s is no longer closed there with nothing but "failed" in the log. The wait
goes on, the launcher's log says what X4 does (no log yet, no row for N s, its log still grows), and the progress window
says the same in plain words with one button, "Start X4 again". The start ends by itself when X4 wrote nothing for 10
minutes, or never came in 30; the reason is then in the log, in `summary.json` (`ended`) and in the window.

One such start is known by two signs together: X4 began before Steam had confirmed the expansions (its log says "DLC '...' is
not owned, ignoring installed Egosoft extension '...'" for each), and it tries the same figure without a body
(`native_gate_figure_macros.py`) again and again. What holds it is not known: an X4 without its expansions, with such figures
too, came to its menu in a test game after four tries of each. The launcher ends that X4 at the second sign, waits 10 s and starts it once more; the second time the player reads what Steam has to
confirm. The log of an X4 that was started again is kept in the run's folder, `client<K>-before<pid>`.

## X4 from Steam or from GOG

Both shops sell the same X4 build with the same game data, but another `X4.exe`:
GOG's links no `steam_api64.dll` and needs no running Steam. One launcher and one
installer serve both (`shop.py`, `game.locate`; on Linux `gogplat.py`, below):

- **Which shop:** by `X4.exe` itself, at every start. Each row of the build table
  (`x4_builds.py`) names its file by SHA-256 and its shop. An `X4.exe` no row names is
  not started and nothing is hooked: the launcher says what it found (shop by the
  folder, date, size) and what it supports.
- **Which folder:** the one the player chose, then Steam's libraries, then GOG's
  registry entry (`GOG.com\Games\<id>`, `path`); the first X4 that can be played. With
  both shops' X4 on one PC the Multiplayer page has a row for it (`X4COPY|steam`,
  `X4COPY|gog`), which counts from the mod's next start.
- **With GOG's X4** nothing asks for Steam (`steam.status`), no Steam app id goes into
  the environment, nothing is written into Steam's files, and the sentences that name
  Steam name GOG Galaxy (`shop.words`). For Steam's X4 all of this is as it was.
- **The player's own settings** come from the X4 folder that is not the Steam user's:
  GOG's X4 without a sign-in writes straight into `Documents\Egosoft\X4`. X4 makes
  `config.xml` only when a setting is changed, so `userdata.xml` (written at every
  start) counts too; such a player starts with X4's defaults.
- **The player's name** is the one typed on the Multiplayer page, else a `/name`, else
  the Steam name when this PC has a Steam account; else the others see "Player" and the
  number.
- **Playing together:** the version handshake carries X4's build number
  (`x4-634655`), so players with Steam's and GOG's X4 join each other. GOG's X4 cannot
  download mods of the Steam Workshop: the launcher sends the player to the mod's author
  (for example on Nexus Mods), for the same version as the host's.
- **On Linux** GOG's Windows X4 runs under the Proton or Wine that Heroic or Lutris has
  set for it, in their prefix; `gogplat.py` reads their files (never writes them), and
  `linuxplat.discover` takes Steam's X4 first, then theirs. `x4-online folder` and
  `X4ONLINE_GAME` name another; one nobody knows runs in `<data>/gog-prefix`. X4's app id
  goes to the Proton as `STEAM_COMPAT_APP_ID` alone: a `SteamGameId` makes Proton's
  `steam.exe` look for the Steam client, and without one X4 never starts. GOG's
  Linux X4, which both programs offer first, is answered with the steps to the Windows
  one (`linuxplat.GOG_NATIVE`). For players see docs/LINUX-PROTON.md.

## X4 on a drive without links (`fardrive.py`, `src/native/far_drive`, 1 Jan 2027)

A game view is made of links beside the installation: junctions for X4's folders, a second name for each of its 67 files.
exFAT, which most external drives have, knows neither. Since row 404 its player hears so; with this part they play.

Windows wants the drive that HOLDS a junction to be NTFS, not the one it leads to (MEASURED on a Windows 10: from C: onto a disc
with UDF, root and folder, files read through it with the same sums; a hard link is refused there). So for such a player, and
for nobody else:

- **The view lies on the launcher's own drive** (`<drive>\x4ls-lanes`, as for everybody whose X4 is on that drive). The folders
  and the packs are junctions across.
- **X4.exe, its libraries and the files up to 1 MiB are copied once** to `.local/x4-copies/<key>` (129 MB of 19.9 GB, MEASURED by
  their sizes) and compared with X4's own, size and time, at each start; the view has second names of the copies. An update
  is copied anew. A copy gets its name when it is whole and on the disk.
- **The 38 catalogue files are read where they lie.** READING (9.00): X4 opens `01.cat`, `01.dat` and so on from its working folder
  and from nowhere else, at its very start (GameClient::Init 0x1223ce0), long before the extension's Lua loads the gate. So
  something of ours has to be there first: X4.exe imports two functions of `XINPUT1_3.dll` by number, and Windows takes the one
  beside X4.exe. Ours reads `x4mp-files.txt` in the view (a name, a tab, the real path), points X4.exe's own imports of
  CreateFileW, GetFileAttributesW and GetFileAttributesExW at itself, and opens a listed file where it lies, for reading.
  Every other name goes on as it came, and what is written goes into the view. The pads are handed on to Windows' own library.
- **X4's folder is never written to.** Steam's and GOG's checks and updates see it as it is.

The library says one line before X4's first instruction (`x4mp-files.log` in the view), and the launcher reads it right after
it has started X4 (`fardrive.check`): `files 38, calls 3 of 3`. Anything else, or nothing, would be an X4 that ends without its
catalogues in a box of its own: it is closed, the log has the row `NOT READ`, and the player reads that X4's files could not be
read from there. Our quick answers to X4's questions about extension files (`perf_engine/src/load_fast`, `X4MP_LOAD_FAST`) take the
same three imports later on and want Windows' own address in them, so in this version they stay off for these players, and the
launcher's log says so. The next version's loader knows
the library by the mark it exports (`x4mp_far_drive`) and calls on through it.

**The drive pulled out while X4 runs**: X4 cannot read on, as without us; its program itself lies on C:. When it has ended, the
player hears that the drive is gone. Saves are on the launcher's drive. NOT TRIED.

**Not carried**: a network drive (a junction does not lead to another PC), a launcher that itself lies on a drive without links, a
kit without the library (`make_release_kit.py --far-drive`, built by `src/native/far_drive/build.py --zig`). Those players hear
row 404's sentence. Linux and Mac have links on every drive and are not touched.

`X4LS_TEST_NO_LINKS=1` treats every drive as one without links, for a trial on any Windows PC. `X4LS_FAR_DLL` names the library for a
checkout. The library's own test: `far_drive_check.exe XINPUT1_3.dll` (Windows or Wine).

## Several X4 processes

X4 creates the named mutex `EGOSOFT_X4_INSTANCE`. A second process shows "Game is
already running!" and exits with code 50 when that box is closed. The launcher
starts clients one after another. Once client k logs `Entering startmenu`, the
launcher closes client k's handle to that mutex (`DuplicateHandle` with
`DUPLICATE_CLOSE_SOURCE`, `instance.py`), and then starts client k+1. Only
processes the launcher started are touched.

All snapshot clients must arm and load together: after the load X4 runs its UI on a new
thread, and the gate adopts that thread only once the first tick is issued, which needs
every client. x4ls therefore writes one absolute time, `native_gate_arm_at` (UTC seconds,
read in the probe through `GetCurrentUTCDataTime`), into every client: start time +
`--startup` (70 s) per client + 20 s. It fails fast if a client reaches the start menu
too late. `native_gate_relay_timeout_ms = 120000` gives the gates slack for different
load times.

Check an overlay offline before a launch: `python tools/dev/gate_preflight.py <overlay>`
runs the probe's arming under LuaJIT with a permissive fake gate and reports the first
refused option.

## A parked host (`X4LS_PARKED`, `native_gate_parked`)

A PC that only hosts keeps an X4 nobody looks at: it must simulate every step like the players' clients, but its
pictures are for no one. `X4LS_PARKED=K` (or `K:N`) in the launcher's environment marks client K as such a host:

- every client of the session gets the line `X4LAN_CONFIG.native_gate_parked = {slot = K, every = N}` and only
  client K acts on it (an overlay may carry the same line: `tools/build_play_overlay.py --set
  'native_gate_parked={slot=1,every=30}'`);
- client K draws one step of every N (30 without N: one frame a second, so the window shows that the session
  lives; 0: no picture at all). The gate makes FrameTick skip the draw and the present of the other steps, X4's own
  path for a frame without a picture (`presentation/render/parked.h`; stop reason 245 when the branch is not X4's or not the
  module's any more);
- the gate's extra frames (the render-only frames between the steps, the midstep frame, the UI in them, the
  display transforms) are left out on client K. They are display only, and they leave its configuration after the
  stack's digest was taken, so the session's stack is the same with or without a parked host (`DEFAULTS_PARKED`
  lists the keys);
- in the steps without a picture X4's menus rest as well (`X4MP_SERVER_REST=N`, 16 when unset, 0 off): X4's own UI
  move is left out, no camera walks its scene and neither menus nor HUD are drawn, but for one step of N
  (`presentation/render/parked/rest.rs`). `PERF_ENGINE` counts them: `rest_every= rest_menus= rest_walks=`;
- the simulation is untouched: what rests is each PC's own on every client, and the census and the per-tick digests
  compare a parked host like any client.

The log says `PARKED_ARMED every=N` at the start, `PARKED tick= stage=active stride= patched= skipped= drawn=` on
the status ticks and `PARKED_STOP` at the stop. At the gate's stop X4's byte is back and the client draws every
frame again. Measured: docs/OVERHEAD.md.

## Test clients on other Windows PCs (`tools/dev/laptop_run.py`, test only)

`tools/dev/laptop_run.py` runs `x4ls` and the release check on another Windows PC over ssh: it pushes a tree (a git
archive of a commit), a gate DLL and a session, starts the job in that PC's desktop session through a one-off scheduled
task, waits, and fetches the run folders back (its head comment lists every command). The laptop is built in
(`--machine laptop`, its ssh target from `X4MP_LAPTOP_HOST` or `~/.x4mp/laptop_host.txt`). Any other PC is an entry of
`~/.x4mp/machines.json` on this PC, which stays out of the repository (machine and account names):

```json
{"rig": {"host": "user@host", "game": "C:\\x4-900-pinned", "python": "C:\\Users\\<user>\\AppData\\Local\\Programs\\Python\\Python313\\python.exe",
         "shared": true, "onedrive": "leave", "memory_floor_gb": 5,
         "gpu_memory_mb": 2048, "vram_limit_gb": 28, "vram_per_x4_gb": 2.1, "vram_full_gb": 3.5,
         "client_config": "texturequality=low,gfxquality=0,shaderquality=0,shadows=0,softshadows=false,ssao=0,glow=0,uiglow=0,distortion=false,ssr=false,chromaticaberration=false,volumetric=0,pom=off,envmapprobes=low",
         "slots": {"rig-a": {"profiles": "45850,45851"}, "rig-b": {"profiles": "45853,45854"},
                   "rig-c": {"profiles": "45855,45856"}, "rig-d": {"profiles": "45857,45858"},
                   "rig-e": {"profiles": "45859,45860"}, "rig-f": {"profiles": "45861,45862"}}}}
```

- **`game`** is the X4 folder there: `--game` for every x4ls command that takes one, `X4LS_RELCHECK_GAME` for the
  release check; the runner's own `--game DIR` picks another folder there for one command (another build's copy).
  **`python`** is the interpreter the runner's venv (`<root>\venv-bench`, with psutil) is made from, for a
  PC where `python` is only the Microsoft Store's alias. **`onedrive`** and **`memory_floor_gb`** are that PC's defaults of
  `--onedrive` (stop OneDrive for a job and start it again after: only where the profiles' Documents folder is in
  OneDrive) and of `--memory-floor-gb` (the watchdog stops the job's X4 when available memory stays below it).
- **Slots** (`shared: true`): one job per slot at the same time. A slot is a lock folder `C:/x4ls-locks/<slot>` on
  this PC (mkdir + owner.txt, removed after the job), two of the launcher's disposable profiles and its own lanes there
  (`C:\x4ls-lanes-<slot>`). `--slot a,b` takes both locks for a run of three or four clients; the slots' profiles must
  follow each other in the launcher's list, and the clients take them in that order. Every `x4ls play` picks a free relay
  port by itself, so sessions beside each other never share one. On a shared PC the X4 of other slots' jobs (under an
  `x4ls-lanes` folder) are no reason to wait, any other X4 is; each job checks `--min-free-gb-per-x4` (12 GB) per X4 it
  starts, and `stop --slot S` stops only that slot's lanes and jobs.
- **One running job per pushed tree.** x4ls keeps one session record per checkout (`.local\x4ls\session.json`), so a
  second session from the same tree while one runs is refused ("a previous session is still recorded"). The runner
  refuses such a job at once; two slots at the same time push the commit under two `--name`s. `x4ls join` refuses any
  running X4 on its PC; on a shared PC the runner adds `--same-pc` (its own state file, and the instance mutex of X4
  beside it released, as `play` does).
- **Video memory (twelve clients on one PC).** X4 keeps its video memory within a budget that is, by default, the
  card's local heap less a reserve (X4 9.00 0x141013f4b..0x141013f94), so on a 32 GB card each test client held 3.4 to
  4.4 GB whatever its texture settings (render settings turned down alone saved 15%), and about nine fitted.
  `gpu_memory_mb` gives every client X4's own `-gpumemorybudget` (MB; its parser at 0x14122263b multiplies by 1024
  twice) through `X4LS_GPU_MEMORY_MB` (test only, `MB` or `K:MB,...`); a client then holds about that: 2048 MB held
  2.04 GB, 1536 MB 1.37 GB (and once stalled past the relay's 15 s bound at its first tick). `client_config` turns the
  render settings down for every client (`X4LS_CLIENT_CONFIG`); a setting of `ownsettings.SESSION_CONFIG` (what the
  simulation reads: effect distance, densities, sound, flight options, ...) is refused. `vram_limit_gb` makes a job
  wait, as free memory does, until the video memory in use plus its own X4 stays within the limit. `--full-render`
  leaves a job's clients as on any other PC. Render only: a client with both against one without kept every census
  record equal (below).
- **Slots past the eight first profiles** take the launcher's profiles 45859..45862 (indexes 8..11, 3 Dec). The driver
  rechecks a job's first profile against the pushed tree's own list and refuses a tree that lacks them; the gate's probe
  in a session overlay built before lists only the eight older ones, so the driver adds the slot's ids to the pushed
  copy's probe list (and renews that file's manifest sum: the launcher compares each file with it, no client compares
  it with another's). `stop` also runs `x4ls clean` in the tree.
- **Muted.** The job's driver runs a watcher beside it in the desktop session that mutes the Windows mixer sessions of
  every X4 under the job's lanes (`--sound` leaves them audible). X4's own sound option stays as it is (it changes speech
  timing, which the gate checks).
- **Setting a PC up** (3 Dec, a second test PC: Ryzen 9 7950X with 16 cores, 128 GB, Radeon AI PRO R9700, Windows 11 Home):
  1. OpenSSH server with key login, the account logged on at the desktop (jobs run there), no sleep or hibernation,
     no power saving on the network adapter.
  2. The X4 files, copied from this PC: `tar -cf - . | ssh <host> "tar -xf - -C C:/x4-900-pinned"` from inside the folder
     (Windows tar follows the pinned folder's junctions into the Steam install, so the copy holds real folders: 5,984
     files, 37.7 GiB, about 100 MB/s on 1 Gbit Ethernet); X4.exe's size and SHA-256 and every file's size compared with
     this PC's. The DLCs come along in `extensions` (boron, mini_01, mini_02, pirate, split, terran, timelines). No Steam
     install of X4 is needed there. One folder per build: the pinned 9.00 folder (the machine's `game`) and a copy of
     the Steam folder of the 2 Dec hotfix (X4 build 634655), chosen per job with `--game <folder>`.
  3. Steam running in the desktop session, logged on to an account that owns X4 and the DLCs, in **offline mode**:
     with Steam closed (`steam.exe -shutdown`), `"WantsOfflineMode" "1"` (and `"SkipOfflineModeWarning" "1"`) for the
     account in `C:\Program Files (x86)\Steam\config\loginusers.vdf`, then Steam started again (`-silent`, through a
     one-off scheduled task in the desktop session). An account online on two PCs has one game session: an X4 started on
     one would take it from the other's game.
  4. `laptop_run.py push --machine NAME --name TREE --commit C [--save SESSION_FOLDER] [--dll DLL]` makes the venv, then
     `laptop_run.py doctor --machine NAME --name TREE` runs `x4ls doctor --game <game>` there.
- **A session across this PC and that one.** The host on this PC runs the relay and slot 1:
  `x4ls play --overlay O --snapshot S --clients 2 --remote-slots 2 --bind <this PC's address> --allow-from <the other
  PC's> --port P --net-delay 150` (with remote slots the emulated delay is off unless named). The other PC joins with the
  line it prints: `laptop_run.py x4ls --machine NAME --slot S --name TREE --clients 1 -- join --relay ... --token ...
  --slot 2 --clients 2 --arm-at ... --overlay <its copy> --snapshot <its copy> --close-when-over` (the runner adds
  `--game` and the slot's `--lanes`; slot 2 takes the slot's second profile). Both trees at the session's commit. Both
  PCs load at the agreed UTC second, so their clocks must agree within a few seconds.
- **Proven on the second test PC (3 Dec, tiny universe, players in Mars and Argon Prime, X4 9.00, 150 ms round trip).**
  Two clients there in one slot: 21,640 ticks (12 game minutes) at 0.99x real time, no desync tick, error or drop, and
  all 16 world census records the clients kept (ticks 12,600 to 21,600, about 76,000 objects) byte-equal. One client
  here and one there: the same length and result, at 0.87x (this PC was running other sessions), every census record
  equal across the two PCs. One X4 of the tiny universe takes about 5 GB working set (10.5 GB private) there; from
  108 GB available with none, six X4 of three jobs at once left 79 GB, and the CPU stays mostly idle (about 1.8 cores
  per X4 of 16), so all four slots (eight clients, the launcher's eight profiles) fit at once.
- **Twelve clients (3 Dec, the same session).** Video memory was the limit at about nine uncapped X4 (32 GB card). One
  client turned down (render settings, 960x540) beside one on defaults: 9,000 ticks in sync, all 15 census records
  equal, 3.70 against 4.37 GB. With `-gpumemorybudget` as well, 2048 and 1536 MB, beside an uncapped client while
  eleven X4 ran on the PC: 9,000 ticks each in sync, all 15 records equal, at 0.82x and 0.79x. The slots on the new
  profiles with the runner's defaults (every client at 2048 MB and turned down), two sessions at once beside other
  jobs: 21,640 ticks each at 0.95x, no desync tick, error or drop, all 16 records equal; each X4 held 2.03 to 2.04 GB
  throughout, against 2.7 to 3.4 GB for uncapped ones beside them. Eleven X4 at once (seven uncapped): 28.5 to 30.2 GB
  of video memory, 47 to 51 GB of memory free, the processor 51 to 68% (88% for a moment while one loaded). Eight X4
  with seven capped: 18.5 GB. Twelve capped come to about 25.5 GB of 32, about 60 GB of 127 in working sets, and the
  processor near 70%: all six slots fit at once, and sessions there ran at 0.8x to 0.96x real time while others ran.
  The window size is left as the job names it: under a budget it changes little, and click tests depend on it.

## Overlays

Build one with the existing builders, for example the two-human sandbox:

```
python tools/dev/build_native_gate_overlay.py --mode battle --gate-dll .local/native-lockstep/build/x4lan_gate_64.dll --snapshot <save> --session-clients ... --out .local/overlays/base
python tools/dev/native_gate_sandbox.py overlay --base .local/overlays/base --gate-dll ... --probe tools/dev/native_gate_probe.lua --out .local/overlays/sandbox
```

Overlays are frozen: a builder refuses to write into an existing directory, and
`x4ls` refuses an overlay whose files no longer match its manifest.

## Outputs

`.local/runs/<time>/`: `relay.log`, `native-barrier.json` (relay report),
`native-inputs.jsonl` (input journal), `desync-status.json` (observe mode),
`clientK/x4ls-cK.log` (each X4 log), and `summary.json` (passed, failed,
relay-failed, or timeout; `played` for `x4ls play`). `x4ls play` adds `errors.log`
(every row a test session fails on, with its client), `desyncs.log` (the relay's
DESYNC, RESYNC, CLOCK_SPLIT, STALL and DROP notices) and `clientK/x4lan-crash.txt`
after a crash. When a client's X4 exits, the launcher's log has one row
`client K: why: ...`, and `summary.json` has the same text in its `exit_why` field
(`launcher/exitwhy.py`, built from the exit code and the crash note). The row says
whether X4 ended itself (the gate's `EXIT_NOTE what=process_exit` row), crashed
(a `CRASH` row or an exception code), or was ended from outside. Ended from outside
means TerminateProcess, with no crash row and no exit row. Code 1 is what Task
Manager's End task, the taskbar's End task and `taskkill /F` give; code 9 is what
this launcher's own end gives. A game whose X4 was ended from outside with code 1
is not a crash (`report.ended_outside`): its automatic report has kind `ended` and
the why line in `exit_why`, and the page's idle lines say in plain words that X4 was
closed from outside and the saves are kept, until the next session runs. Every session client also keeps the census record of its last eight
world captures, `clientK/x4lan-census-<k>.txt` (`native_gate_world_record`): after a
world split, `python tools/dev/census_record_diff.py RUN/client1 RUN/client2 --x4 X4.exe`
names the objects that differ at the first differing capture and in which domains. A problem report made while the
game runs takes them from the profile, and at a desync every player's launcher sends the records around it at once
(docs/NETPLAY.md "Problem reports", "The desync report").

While a game runs, every player's PC tells the others every 20 steps how many random
words its scripts have drawn (`native_gate_script_draws`, on by default). A script that
runs differently on one PC shows there long before anything has moved because of it. The
first difference is a `SCRIPT_DRAWS_UNLIKE` row in every player's log, with the step and
the slots. A desync's record says the row again (`DESYNC_SCRIPT_DRAWS`). As many words drawn by
other scripts is a `SCRIPT_DRAWS_WOKEN` row: mostly a menu that was open on one PC. Nobody
is told in the game and nothing else happens: one PC may run a script once more and stay
in sync. A test game with `native_gate_script_draws='rings'` also saves the event and
script records of that moment as `clientK/x4lan-draws-event-ring.txt` and
`clientK/x4lan-draws-script-ring.txt`; they are written inside a step, so no player's game does.
With sector loading the comparison ends when the players part.

Behind the first unlike step the players' PCs also tell each other what they had in it
(`native_gate_split_sides`, on by default): first the sums of the step's check parts and of
every ship looked at in it, then the raw words of the ships that are unlike (16 at most) in
that step, the one before and their look 64 steps before. Each log then holds both sides:
`SPLIT_SIDES` (which part, how many ships), `SPLIT_SIDES_SHIP` (a ship's sum on each PC),
`SPLIT_SIDES_ROW` (its place, speed and words on each PC), `SPLIT_SIDES_WORD` (which word is
unlike first, both values) and `SPLIT_SIDES_END`. Where the gate keeps marks of the ships' last
updates (`marks_hold`), `SPLIT_SIDES_MARK` has those of the unlike ships on each PC and
`SPLIT_SIDES_MARK_UNLIKE` the first unlike update. So one player's report names the ship. It
travels in the chat's section of the inputs, at most 160 bytes a step and 64 KB a PC, and only
behind a split; nobody waits for it, and who says nothing is named (`missing=`). It holds
object numbers and values of the game, no names. A PC whose player has turned "Send logs
automatically" off sends nothing of its own (`off=`), it writes what it hears beside its own.
In a game of two such a player's log names the ship with both sums, but the words are only its
own: the other PC has nobody to compare with, and sends no second round.
With sector sharing the ships of a sector that has an owner are not in it: each PC flies them its own
way until the sector is handed over. `left_out=` says how many sectors that were.

On Windows, the first desync also saves the latest 4,096 outer AI script
executions that used randomness in `clientK/x4lan-script-ring.txt`. The up to
28,672 before those go into `clientK/x4lan-script-old-ring.txt`, one short row each:
step, owner, entry instruction, turn in that step, random words drawn, script. The
gate keeps these records in memory until a split. This uses the existing
`native_gate_desync_rings` setting. An explicit script trace takes priority
and writes its usual rows to the log instead.

Compare the same `tick`, `owner`, `name`, `detail` (entry instruction) and
`ord` on each client. A matching `seed` with a different `draws` count can
explain why a randomized wait ended on different steps. Look at the
script's inputs before the wait. A missing record can mean the execution
used no randomness or fell outside the retained window. Check the first
and last ticks on each client before drawing conclusions.

## Soak profile and determinism findings (1 November 2026)

Soak overlays (`tools/build_soak_overlay.py`) are bare: `native_gate_defaults = false`, so a soak runs
exactly `src/lockstep/profiles/soak.lua` and the builder's flags. `--defaults` puts the session default
stack (`tools/dev/native_gate_defaults.lua`: piloting, prediction, on foot, wire crypto, Silver's UI
guard) on top, for a soak of the full session.

`python tools/build_soak_overlay.py --snapshot SAVE --gate-dll DLL --out DIR` builds the
validated soak overlay (`src/lockstep/profiles/soak.lua` plus base flags and scripted
pilots). Switches: `--window`, `--play-mode`, `--no-pace`, `--long`, `--world-schema`,
`--drop KEY`, `--set KEY=VALUE`.

- **Session seed:** every client needs the same `-seed:` (x4ls passes 276944566).
  Without it, X4 seeds each job's generator from a per-process seed and the clients
  spawn different job ships from tick 0.
- **Pathing bank:** without real-time pacing the clients may run with the pathing
  bank offset by one. Schema `WORLD_IMPORTED_1` hashes the raw bank index and
  reports ~10,000 ships at tick 1. It is equivalent state (census finding 9); use
  `WORLD_IMPORTED_2`, which the builder defaults to.
- **Camera anchor:** with `native_gate_camera_anchor = 'own'` client 2 allocated two
  more runtime IDs at tick 4693, reproducibly; without it the same run held. Own
  cameras are not yet simulation-neutral.
- **No pacing:** unpaced runs diverged once at a timing-dependent tick (3919, not
  reproduced); paced runs have held. Pacing costs little (0.85-0.92x vs 0.99x).
- **Open: a wall-clock dependency around minute 2-3.** On the seed-276944566
  snapshot, paced, shared camera: plain runs diverge at tick 4953 (twice, with
  native and with device controls); runs with diagnostic rows diverge at 4073;
  moving the row window off 4073 makes the same run pass it. The diverging
  allocations are on the MoveWorker in X4's AI script engine
  (AIDirector::Move -> ExecState_Run -> AI::RunOrderScriptAction /
  AI::RunScriptAction -> new script instance): one NPC starts an order script
  three times on one client and once on the other. Script keysets (SCRIPT_RNG)
  agree until 4260 in that run. Because per-frame cost changes the outcome, an
  engine worker the gate does not join (asset/collision loading is the census's
  known case) still decides what the AI sees. Next: find that worker (census_jobs,
  job_rng 'observe', loader joins) rather than adding more per-tick logging.
- **Lazy station updates (2 November 2026).** X4 brings a station's cargo/production
  (`0x41a910`), trade offers (`0x4079e0`) and units (`0x4d8110`) up to date when
  something asks, and those updates draw from the *calling* thread's RNG word. The
  first actor to ask decided the station's stream: a TradeCompletedEvent at tick
  4658 and an UpdateTradeOffersEvent due 9 s apart at tick 5424 split the clients.
  `native_gate_ui_lazy = 'key'` (the soak default) blocks UI queries as `'block'`
  does and seeds each simulation call by the station's portable key (cargo: plus
  the target game time; trade/units: plus tick and the state that decides the
  work), restoring the caller's word afterwards. With it plus the nav_player fix the
  seed snapshot held 16,000 ticks (8.9 min) with no digest mismatch and no
  EVENT_RNG/UI_LAZY status difference; before: digest mismatch at 4906, 6230, 7500.
  Remaining tick-1 status differences (gravidar sectors, region word, script cache
  hits, schedule `moved`, pathing bank) are local bookkeeping and also appear in
  passing runs. A UIElement KillEvent (no draws) can land one frame apart; it only
  changes the EVENT_RNG keyset.
  On 11 December 2026 the drone capacity query changed. The refit menu used to show
  zero capacity when the simulation had yet to populate the cache. The Drones block
  then turned red and refused additions. A UI query now reads a valid total or
  calculates capacity from the ship and its storage modules. It leaves the simulation
  cache unchanged.
- **First 2-hour soak with 'key' (2 November 2026):** digest mismatch at 17,700
  (9.8 min). Every drawing event row agreed to the end; the first simulation
  difference was one extra formation transform (GetTargetPositionForWingMan, a
  pathing pass job, `not_ancestor`) on client 2 between 17,400 and 17,460. A rerun
  of the same overlay with the formation row window
  (`native_gate_path_transforms_rows = {from, to}`) passed 17,800 ticks with no
  PATH_TRANSFORMS difference: this split is timing-dependent, not reproducible.
- **Cause: a race between pathing batch jobs.** Five more runs to 17,800 showed two
  outcomes at 17,700 (world hash 7504… or 3827…), picked per client roughly 50/50.
  Per-tick status (`native_gate_trace_window`) and formation rows with return chains
  put the difference at tick 17,441: a ship just built at a Xenon shipyard
  (dock 2c023) gets one extra GetTargetPositionForWingMan call from 0xeb27c0's
  own-target branch (0xeb2f07, taken when the agent's +0xf20 formation link is
  set) on one client. Script RNG, build, created and event rows all agree; the batch
  lists agree. The jobs of one pass run in parallel, so which batch writes before
  another reads depends on thread timing. `travel_snapshot` only covers the leader's
  +0xf7b. `native_gate_travel_determinism = true` (now the soak default) runs the
  batches inline on the pathing thread in RunPass order with a job-thread TLS
  context: the next run passed 17,800 ticks with no PATH_TRANSFORMS or ACTOR
  difference. Cost: about 8 ms per pass, 0.78x real time paced (was 0.92x).
  Making the pass deterministic and parallel again is open speed work. At tick 27,360 of a
  soak the inline pass averages 9.7 ms (22 batches, 10,252 agents) out of about 43 ms per
  tick. AssignAgentToBatch 0xeaf2b0 deals agents round-robin (cursor +0x1b8 over the
  batches at +0x180; agents whose flight model reports type 3 go to +0x198 with cursor
  +0x1c0), so a leader and its wingmen usually sit in different batches: that is the race.
  Keeping each formation in one batch (moving an agent when it joins or leaves a formation)
  would let the batches run in parallel again if formation reads are the only cross-batch
  reads in the pass; the census found no others so far.
- **Unkeyed engine draws (tick 35,601).** With travel determinism the seed snapshot held
  35,700 ticks. Then a police ship launched three drones and each pilot's character macro
  (an engine draw on the MoveWorker's own, process-local word) differed. `seed_rng` (the
  soak default now) seeds that word per admitted frame; a draw watch
  (`native_gate_draw_watch_frame`) over 3,600 ticks found all 7,244 frame-level draws
  identical on both clients. The next 2-hour soak (seed_rng, ui_lazy 'key', travel
  determinism) stayed in sync to tick 54,489 (30.3 game minutes), past 35,700, and then
  stopped on both clients at the same tick: strict physics read the body of a fixture
  wreck that X4 had just cleaned up (a probe assert, not a desync; fixed).
- **Soak E (seed_rng, wreck fix): 94,800 ticks (52.7 game minutes)** before the world hash
  parted, with no status or event-row difference before it. Its triage rerun parted
  earlier, at 39,060, and so did the next soak (F) at the same tick: reproducible with the
  later overlays. Both show NAV_OCTREE `snap_waits` differing at 35,520 (the octree builder
  thread's 50 ms waits: timing, local) and the first simulation lead inside 39,001-39,060:
  one more agent draw (ACTOR_RNG_ALL `agent_drawn`). UI_LAZY_CALLERS (simulation lazy
  updates per call site, always on) agreed to the end in F, so the earlier extra
  UpdateTradeOffers call of E's rerun (26,820) did not recur. Two triage reruns of F: the
  first parted at 39,066 (just past its row window, which then ended at the mismatch; all
  rows equal inside it, PATH_TRANSFORMS `spaces`/walk and agent draws differ by 39,120), the
  second, with the window running 60 ticks past the mismatch, passed 39,360 ticks. So 39,060
  is timing-dependent too, and the soak profile now keeps every drawing actor scope as a row
  (`native_gate_actor_rng_rows`, about 3.5 per tick, written every tick) so that a soak's own
  logs name the actor.
- **Seed 1111111: speech clock.** The campaign's first new seed parted at tick 3,749 (relay
  mismatches at 3,749 and 3,750, equal again afterwards), and its triage rerun parted at the
  same tick. The lead was MD_TIMED_RNG `raise_calls` at 3,748. The script rows named the scopes:
  `NPC_UseCases.OnSpeakFinished` and its listeners (`Setup.LastSpeak_Update`, the mentor's
  `Mentor_Speak_Helper`) ran at 3,748 on client 1 and at 3,750 on client 2. Both clients had
  started the line at 3,636. The speak timer already ends every line at start + duration on
  the unpaused clock (0x6b60e48, a double advanced by the fixed step each frame). That clock's
  value at the first gated frame is each client's boot time, though: 134 s and 108 s here. A
  deadline on a frame boundary then compares differently. `native_gate_speech_clock`
  (`presentation/ui/speech_clock.h`, now in the soak profile) sets the clock to 65536.0 on every
  client at the first gated frame. Its status shows the clock bit-identical on both clients
  from tick 0. The rerun passed 3,749 in sync. (26 Nov: the set moved to right before tick 1's
  frame. The boot's loading frames after the first gated frame also add their dt, and their
  number is each client's: the last client of rk17's runs held the clock one step behind from
  tick 1 on.) Only the speech code reads the clock (6 call
  sites of its getter, 5 in EntitySpeakData). The same frame update advances two more
  clocks: 0x6b60e38 (scaled) and 0x6b60e40 (running while paused too). Each has more than 20
  readers and still starts at each client's boot time. A later split with a timer lead
  should check those first.
  A client that joins a running session needs the session's clock value, not 65536.0: the
  same per-frame double additions of the fixed step, replayed from tick 0 (see the header).
  The hot join carries it: the saver's value at T rides the package's GATE record, and the
  joiner's admission writes it and marks the clock set (status `unpaused=session:before`).
- **Base seed with the speech clock: 43,052 ticks (23.9 game minutes).** The soak passed 39,060
  and parted at 43,052. The always-on actor rows name the split: three Argon fighters
  (73e9c, 73ead, 73ee3, queued to dock at carrier 73dce) drew their agent updates at 43,051 on
  client 2, one tick before client 1 (equal before that). Event rows were equal. The triage
  rerun passed its window with every row family equal, so this split depends on timing too.
  The only earlier status difference was NAV_OCTREE `hides`/`rerequests` at 35,640, from
  lookups of a station under construction (33e98) whose octree is rebuilt as it grows. A
  hidden lookup behaves as a miss by design, and an extra aggregated row (miss and hidden in
  one frame) fits that count. Lookup rows had only been written on stride ticks; soaks now
  write every one, and triage compares them.
- **Seed 2222222: 100,200 ticks (55.7 game minutes),** the longest soak so far (speech clock
  on). Actor rows were equal to the end. In the stride 100,080..100,140, client 1 made two more
  script draws (SCRIPT_RNG `draws`) and client 2 more pathing work (PATH_TRANSFORMS `spaces`
  +9, `walk_end` +20, `objects` +11). At the 100,200 capture only the fourth world hash part
  differed: the agents' navigation state (`session/world_nav.h`), with positions equal. Soak
  F's split also showed PATH_TRANSFORMS `spaces` differing. The pathing budget is a count
  (`native_gate_path_budget`), not the clock, so the extra work comes from somewhere else.
  The triage rerun parted earlier, at 92,400 (world hash only), so this split depends on
  timing as well. Its row windows came after that split and show only the aftermath. Both
  ticks are world capture ticks (multiples of 300): the navigation part is hashed at the
  captures, so the split lies in the 300 ticks before. When a rerun parts before its window,
  triage now reruns once more, windowed at the rerun's split, and appends that report.
- **Seed 3333333: 86,100 ticks (47.8 game minutes).** Like seed 2222222: no status line or actor row differed
  before the split, and only the world hash differed, at a capture tick (a multiple of 300). The navigation part
  is hashed at the captures only, so these splits sit somewhere in the 300 ticks before; a shorter capture
  stride for that part would narrow them. Triage was stopped to free the clients for the merge checks.
- **Seed 1111111, merged build: 49,038 ticks (27.2 game minutes).** Past its old 3,749 split. One Argon S fighter's
  agent (a6432) drew at 49,037 on client 1 and at 49,038 on client 2, the same class as the base seed's split.
  Every octree lookup row agreed except hidden versus miss, by design. The first triage rerun parted earlier, at
  37,891, and the second rerun, windowed there, passed: timing again. All three runs read the octree of an Antigone
  container transport (8939b) as hidden on one client and missing on the other at 37,896..37,900, from the creation
  site 75b0db; the first rerun parted five ticks before that. A lead to follow, not a cause yet.
- **Nav-only hash (`native_gate_world_nav_stride`, soak profile: 30).** Between the 300-tick census captures the
  navigation parts the last capture read (about 10,000 on the seed snapshots) are hashed again every 30 ticks and
  the last hash joins every tick's digest, so a navigation split stops the relay within 30 ticks. One hash takes
  about 24 ms (a hitch once a second; the soak ran at 0.84x real time). Seed 1111111, 12,003 ticks: 360 hashes,
  equal on both clients.
- **Base seed with the nav hash: 90,630 ticks (50.4 game minutes),** its best since the speech clock. The nav hash
  stopped it: equal at 90,600, different at 90,630, while actor rows, octree lookup rows and every status line
  agreed and the census would have seen it only at 90,900. So a navigation state parts within one 30-tick stride,
  with no other trace. Next: name the object. Page hashes of the nav index every nav tick, and a short in-memory
  history of per-object hashes written at the stop, would give the first differing page and then its objects.
- **Seed 2222222 with the nav hash: 109,050 ticks (60.6 game minutes),** the first soak past an hour. The nav hash
  stopped it (a 30-tick multiple). Actor rows were equal; in the next stride PATH_TRANSFORMS on client 2 composed
  `spaces` +9 and `diverted`/`objects` +11, the same counts as this seed's split at 100,200 in the earlier soak. So
  one recurring event, at different game times: most likely one group of 11 objects (a formation) whose path
  transforms run once more on one client. A per-tick digest of the diverted objects would name the tick, and
  their keys the group.
- **Memory.** A loaded seed snapshot holds about 9 GB committed per client from the first minutes on (two
  clients about 18 GB), steady over a session; earlier figures near 3.4 GB were read before the load. On
  3 November at 19:00 another program's parallel Rust build exhausted the machine's commit limit (128 GB
  physical + 8 GB page file): its rustc processes crashed, the desktop compositor exited, and the campaign's
  next process start failed, ending seed 2222222's triage rerun and seed 3333333's overlay build. Run soaks
  when nothing else large is running, or raise the page file.
- **Periodic saves.** A play overlay sets `native_gate_save_every` (`build_play_overlay.py --save-every MINUTES`,
  default 15, `0` for none). Every client's gate saves the world after each step T that is a multiple of the
  interval, with the join save's routine at the frame boundary (`session/periodic_save.h`), into
  `<profile>/save/mpsave/s<T>.xml.gz`, and the session runs on. Each client stands still while it writes (2.8-3.0 s
  for a 30 MB save, two clients on one PC, 16 Nov); all clients save at the same step, so nobody waits for
  long. `x4ls play` moves its clients' saves to `RUN/saves`, checks each against the SHA-256 the gate announced,
  lists them in `RUN/saves/saves.jsonl` and keeps the newest `--keep-saves` ticks (3); once the relay names a
  first desync tick, the newest ones before it and the first one after it stay for good, and of the later ones the
  newest `--keep-saves`, as before the desync. A client keeps
  `--save-keep` (3) files in its own profile (a remote PC's are not collected). X4 refuses a save while a talk, a call or a
  cutscene of the simulation runs (`is_saving_possible_6`, `7`, `9`; seen 30 s into a cadet start on both clients alike): in a
  talk or a full-screen scene that autosave is left out (`PERIODIC_SAVE left_out`), and the next one comes at its time; behind
  a video call or a spoken line it is tried again every 300 ticks, twelve times at most (`calls=` counts them). Refused for another reason, the
  save is tried again 300 ticks later, five times, by every client or by none: refusals travel in the `save` input
  section, and a save that any client made is not tried again (`PERIODIC_SAVE_RETRY`). A save has effects on the world that made it; a save only some
  clients made is therefore named (`PERIODIC SAVE UNEVEN` on the console, `PERIODIC_SAVE_FAILED` rows in
  `errors.log`). Off by default with `--mixed-platform` (the Linux gate has no such save; its fork save
  `native_gate_fork_save` does not stop the client but is Linux only). With `--open` they are on too since 27 Dec (off
  there before: a late joiner parted from the session at the first save behind its join). The join package carries the
  interval of now, a retry and the saves made; a save due from two steps before the join's own save to 30 behind it is
  made 32 steps behind it on every PC (`PERIODIC_SAVE moved ... for=join`), so that the joiner makes it as well.
  Live, two clients, a save every 30 s: 16 saves, 15,880 ticks, no desync; `tools/dev/checkpoint_diff.py` on the
  two clients' saves of one tick shows view-local differences only (animation times near each player, listeners).
- **Raw saves (4 Dec, `native_gate_save_raw`, opt-in since rc3).** X4 compresses a save while it writes it, inside
  the step: `GameClass::Save` reads one compress byte (9.00 `0x2f4b9bd`, found from its reader `0x9f0f3a`). In the
  3 Dec playtest that held every client for 2.9-3.5 s per save (a 360 MB save, 32 MB gzipped; `relay_hitches.py`).
  The gate sets the byte to 0 just around its periodic, milestone and player saves and puts it back right after, so
  X4 writes `mpsave/s<T>.xml` and the announced SHA-256 is that file's. `gate.save_file()` names the file that was
  written. `x4ls play` gzips each collected save on a low-priority thread (`saves.Gzipper`: `.gz.part`, then a
  rename, then the `.xml` is removed). The sidecar and `saves.jsonl` name the `.gz`, with the XML's hash as
  `xml_sha256`, so `RUN/saves` holds `.xml.gz` files as before and `continue`/`resume` take them unchanged. A
  pruned save still being gzipped is dropped quietly. At the end of the game, `x4ls play` waits for the gzips
  (`Gzipper.finish`, up to 600 s). The hot-join save (`mpjoin/j<T>.xml.gz`) has its own routine and stays
  compressed. Without the byte (another build) the save is written compressed as before; the save's row then names
  a `.xml.gz` file. The file's SHA-256 is BCrypt's (`join_file_sha`: SHA-NI where the CPU has it, 343 MB in
  0.19 s on a desktop test PC; the portable routine only when BCrypt does not open). Live (4 Dec, the second test
  PC, two clients, periodic saves of a 340 MB world): compressed saves held the clients 3.6-3.9 s each; raw saves
  hashed by the portable routine held them 6.5-8.4 s (the hash alone 4.2-5.3 s), which is why the hash is BCrypt's.
  With BCrypt's hash on the step they still held 6.1-6.5 s against X4's own 2.3-2.7 s: the first read of a freshly
  written 336 MB file is when the antivirus scans it (4.3 s for a new 328 MB file on this PC, 0.25 s read again;
  0.03 s for the 28 MB `.xml.gz`). So the hash runs on a job thread of its own (`session/periodic_save.h`):
  `gate.save_result()` says `saved` at T+1 on every client that saved, and the probe arms the next save and orders
  the milestone and player saves from that, the same tick everywhere; `gate.save_result(T)` is `hashing` until the
  hash is done, and only then does the probe write the save's `saved` row (bytes, SHA-256), which is what `x4ls play`
  collects, writes the sidecar from and offers to `continue`. A hash not done 3600 ticks on is an ERROR row.
- **Save level (rc3, `native_gate_save_level`, 1 by default).** On a friend's busy save (8.00, ~700k objects, 136 MB
  gzipped) each periodic save held both clients 13.4-13.9 s. X4 compresses a save on one job thread while the main
  thread writes the XML. In that hold the compressor thread was 99% busy and the main thread waited for it 45% of the
  time; process kernel time was 0.1 cores, so file I/O was not the cost (xsamp/xcpu, read only). X4's zlib (1.2.11)
  picks the level in `deflateInit2_` (`0x12d52b6`: X4 asks for the default, 6). The gate makes that choice level 1
  for the save's call alone and puts the bytes back right after it, as with the compress byte. The file stays a
  standard `.xml.gz`, somewhat larger. Raw wins over a level. Other bytes there (another build): X4's own level,
  counted. Measured on the second test PC (5 Dec, 2 clients, the same save, one run whose saves cycled the modes):
  level 1 held both clients 7.8 s (185 MB), raw 7.7-7.9 s (1.08 GB of XML), level 6 13.9 s (136 MB). Raw is no faster
  than level 1 because at level 1 the compressor keeps up with X4's writer. The remaining ~7.5 s is X4's own XML
  writer on the main thread, so compressing in parallel blocks would gain nothing more.
- **Hot-join save level (rc3, `native_gate_join_save_level`, 1 by default).** A saver's hot-join save uses the same
  level-1 bytes for its call (`gate.join_save_level`, `save_level_begin` in `session/join/join.h`). The present players'
  freeze is X4's save, which shrinks the same way. The joiner reads the `.xml.gz` as before (inflate reads every
  level); the file is about 36% larger, which costs the joiner some download time only. The capture's status shows
  `save_level=L:saves:missing`.
- **Save interval (rc3, `native_gate_save_adapt`, on by default).** On a big world each periodic save still holds
  every client for X4's writer (7.8 s above). The periodic saves therefore keep their holds under 2% of the play
  time. After the save of tick T, the next one is the first multiple of the interval N (the session's or a player's
  choice, on the session's clock) from T + hold/0.02 on. It is never later than 6 x N, and a hold/0.02 of N or less
  leaves none out. `hold` is the longest X4 save
  call among the clients for that save.
  - **Transport.** Each client sends its own save time once, in the input section `save` (kind 0x56, 9 bytes:
    version, T, ms; `native_gate_inputs_core.lua`, `determinism/physics/hit_claims.h`, `tools/dev/native_gate_inputs.py`). So
    every client applies the same reports at the same tick and arms the same saves.
  - **Rows.** `PERIODIC_SAVE_HOLD` (each report), `PERIODIC_SAVE_NEXT` (when the next allowed tick moves),
    `PERIODIC_SAVE deferred` (a multiple left out).
  - **Hot join.** A joiner gets the state in its package (the `periodic_save` provider).
  - **Not touched.** The player's own X4 autosave settings (X4's autosave stays off in a session, as before).
  - **Examples.** At 10-minute saves, a 3 s save changes nothing (3 s / 0.02 is 2.5 minutes), and neither do the
    friend's world's 7.8 s level-1 saves (6.5 minutes, 1.3% of the play time). Its 13.9 s level-6 saves would have
    become one every 20 minutes. At 5-minute saves, the 7.8 s saves become one every 10 minutes.
  - **Options.** `{share=0.05, most=4}` sets the share and the ceiling.
  - **Tests.** All synthetic: the probe with a stand-in gate, the codecs in Lua, Python and C.
  The raw saves with BCrypt's hash have not been run live yet.
- **Resume from a periodic save.** `x4ls resume` (`src/lockstep/launcher/resume.py`) makes a new session whose world
  is such a save, so a split an hour into a session can be looked for from minutes before it. A periodic save is
  not a session start as it is: (1) it holds a player object per slot and X4 without the gate refuses it
  (`UniverseClass::Import(): Invalid number of players`), so the other slots' player objects are taken out of a
  copy; (2) the twelve fixture ships have fought by then, so one client loads the copy, the MD cue `Respawn` puts
  fresh ones beside the player's ship, and the per-player hulls are created again
  (`native_gate_snapshot_from_save`); (3) the result is registered with the first session's spec, without its
  stories, and the play overlay is built from the first overlay's recipe. It is the saved world on every client,
  not the session continued: the gate's own state is not in a plain save, slots 2..N fly new hulls from their
  start places with their kits applied again, and the prepare step runs the world a few seconds without the
  gate. Live, 16 Nov: a save of minute 8.5 of a two-player session, prepared in about three minutes, then a
  two-client session from it: 9,500 ticks in sync, no error row, its own periodic saves written (then stopped by hand).
- **Milestones.** A play session from a session with a story (`x4ls new-session`, `--session`) saves the world at every
  completed mission chapter of it, so a playthrough goes on from its last chapter instead of from its start (user
  request, 24 Nov). The catalogue is `tools/dev/native_gate_milestones.py` (`list`, `check --gamedata`): per story its
  chapters in order, each the stock chapter cue and its own clean-up, which only the chapter's success path signals
  (there X4 completes the chapter's mission, begins the next chapter and cancels this one); the Terran cadet start's
  story is `terran_cadet`, M1 and M2 the cadet's own two chapters (`GS_Terran1`
  `Ch1_Maintenance`: Ch2_Distress begins; `Ch2_Distress`: the cadet mission complete), M3..M25 `Story_Yaki` Ch1_Escort
  .. Ch23_Yaki_Trade (`check` reads every one in the game data: 25 milestones, 0 wrong on 9.00; every signal of each
  clean-up comes from inside its chapter, none through a failure parameter, and Ch5's abort and Ch23's failure are
  branches on another event, which no signal takes). A player 2..N plays it
  in its own copies (`GS_Terran1_P<k>`, `Story_Yaki_P<k>`) or a stock script it claims; player 1 in the stock scripts.
  - **In the game.** The overlay's `md/x4lan_milestones.xml` has a root cue per (slot, milestone): `event_cue_signalled`
    of that slot's clean-up cue (25 Nov: the chapter's success; Ch22, whose clean-up has no signal and completes the
    mission for each of its outcomes: `event_cue_cancelled` of the chapter). Its frame runs at the same tick on every
    client; it records the milestone in
    `md.$X4LAN_Milestones` and raises `X4LAN_Milestones.Reached<i>` with `player.age`. The probe (native_gate_milestones)
    turns that game time into one save tick T on every client (the first tick 5 s later, counted from the client's
    first tick and its game time, plus 60 ticks) and saves through the periodic save's gate routine
    (`session/periodic_save.h`, no C change). At T-25 a player on foot postpones T by 300 ticks (player 1 until it sits:
    a session starts it in its ship; players 2..N at most 20 times); then one `SAVE_SLOT` row per slot (player and
    ship IDs, on foot, and for 2..N their inventory and research), then the gate's mission owner table into the MD (see
    below). X4's refusals (a call of the simulation) retry 300 ticks on, 90 times, unless another client made the save
    (`SAVE_AGAIN`): the first refusal is one ERROR row
    (`MILESTONE_SAVE_FAILED`), each retry after it a `WARN MILESTONE_SAVE_RETRY` row, and running out of retries one
    more ERROR row (`MILESTONE_SAVE_GAVE_UP ... tries=90`); the same for a person's save (`PLAYER_SAVE_...`). A
    periodic save within 90 ticks of a
    milestone save is left out. Not with `--mixed-platform` (`--milestone-saves off`: logged only), as the periodic
    saves; on otherwise, also with `--save-every 0`.
  - **Collected** by `x4ls play` (`saves.py`): `RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz` (the lowest local
    client's file; the others are hashed and deleted) and `<name>.json`: the milestone and its tick, every local
    client's SHA-256, the slots' rows, the session.json, spec.json and play recipe of the session. Never pruned. A
    remote PC's clients are not seen.
  - **Mission owners in the save.** The gate's owner table (players/missions/mission_owners.h) is keyed by cue runtime IDs,
    which a load gives anew (a save writes a cue's ordinal). So at T-25 the probe signals `x4lan_owners_reset` and one
    `x4lan_owner_<k>` per claimed cue on the galaxy (X4's own SignalObject, the cue as its Lua ID); the MD keeps them as
    cue values in `md.$X4LAN_Owners` / `$X4LAN_OwnerSlots`, which X4 saves and loads like any script's cue reference.
    Chosen over an MD table updated at each claim: the gate claims in C (a story's first frame, every root instance a
    slot's frame makes), where no MD runs, and only a save needs the table. The same owners also lie on player 1's entity
    (`$X4LAN_OwnersBack`, `$X4LAN_OwnersBackSlots`): X4's call for an entity's variable gives Lua each cue with its ID, so
    every one is claimed again in the first step (`SAVE_OWNERS back=N`, 27 Dec; the first players' static cues as
    that, `once=`; ` over=N`: parts whose script this game does not have, as of a start its player gave up at a join),
    and until its player sits a part's due checks wait (`MPP_SCHED ... hold=48`, ` hold=` in the MPP row).
    A save without that list goes the way below. X4's event to Lua hands a cue over as nil and
    formats one as its bare name (live continue of a periodic save, 24 Nov: `first=2:string:Avatar:nil:0,...`), so the
    probe cannot name a saved cue to the gate (`SAVE_OWNERS restored ... unreadable=N`). Lua can name a cue to the MD,
    so every accepted mission and every offer is asked of it by its ID (`x4lan_owners_match`) and claimed for the saved
    owner of it or of its nearest ancestor; the stories do not depend on it (below). What stays nobody's: other cues a
    player's frames had made (a scene with an NPC). Most entries are cues that had ended, which X4 saves as no object
    (`ended=`; 167 of 174 in a save of 6 Dec); a save leaves them out since.
  - **The missions are checked at the load** (6 Dec). `x4ls continue` reads from the save whose each accepted mission is
    (the saved table, else its script; `continue.missions`, 0 nobody's). At tick 32 every one must be in the list and
    that player's: one that is nobody's is claimed, anything else is `ERROR CONTINUE_MISSIONS_FAILED saved=N found=N
    right=N given=N wrong=<place>:<slot>:<owner now>`, said on screen. The rows before it were in the log only.
  - **The stories are their slots' by name.** A continued session's overlay names each script of slot k's own (its plot
    copies `GS_Terran1_P<k>`/`Story_Yaki_P<k>`, a stock script it claimed) for slot k before the first tick
    (`native_gate_plot_owned = {{'<Script>',k},...}`, `gate.mpp_first(script, k)`, players/missions/mission_owners.h
    `mpp_first_add_slot`): every cue of it is slot k's, as the claim of its root cue at the story's begin made them.
    The script's name is the same in every save, so this needs no snapshot. Row `PLOT_OWNED_ARMED slot=<own>
    scripts=GS_Terran1_P2=2,Story_Yaki_P2=2 first=N/... owned=N`. A gate without this (`owned=` missing from
    `gate.mpp_first()`) is refused at load: an older one would make the copies player 1's.
  - **Continue** (`x4ls continue`, `src/lockstep/launcher/milestone.py`). X4 loads a save with one player object only,
    so the copy keeps X4's own (player 1, everything as saved) and takes the others out, reading their inventory,
    blueprints and research first. session.json: the first session's with this save, no fixture, player 1's ship from
    the save, slot k's ship from its `SAVE_SLOT` row (else the ship its saved player object sat in), no kits
    (money, standing and the shared library are in the save) and a `continue` block (their inventory; in factions
    mode their research and blueprints). The overlay is the first session's recipe; the story files and copies are
    there as before, but no story begins again (no `native_gate_story`). The probe (`native_gate_continue`): at tick 2
    the MD dumps its saved owner table (`x4lan_owners_dump`; the story roots' state as debug rows), at tick 32 every
    client claims them (`gate.mpp_claim`), at the window's tick 8 slots 2..N get their inventory back, at tick 10
    (factions) their research and blueprints. Rows: `SAVE_OWNERS restored ... heard=N of=N claimed=N refused=0`,
    `CONTINUE_INVENTORY ... applied=1`.
  - **Every save of a session can be continued** (25 Nov). The periodic save is prepared the same way when it arms
    (`SAVE_SLOT name=periodic-t<T>` rows, the owner snapshot), and `x4ls play` writes `RUN/saves/c<K>-t<T>.json` beside
    each kept file (pruned with it). A save of an older build has no sidecar and no snapshot: `--session` and `--overlay`
    stand in; slot k's ship and inventory come from its saved player object (one per slot 2..N that sat in a ship), and
    the stories are their slots' by name (above); missions of other scripts a player had taken stay nobody's.
  - **A player at a control post continues there** (5 Dec). Player 1 at the gunner's or another console's post of its
    ship is X4's own player and the save has it there (the gate starts at the post, players/on_foot/pilot_foot.h PFOOT_POST). For
    slot k, the save's `SAVE_SLOT` row names the post (`post=gunnercontrol`), the sidecar and the `continue` block keep it
    (`post`), and the probe hands it to the gate before the first seat (`gate.pilot_slot_start_post`, row `CONTINUE_POST`):
    slot k's first seat is at that post with no PlayerController, as when it sat down there, and its own client opens its
    docked menu (the UI replay's post watch). A hot joiner gets every slot's post at T in the join package (R5 `m5`
    version 2: slot 1 at its post, each slot k's post or pending first seat at one), not refused as on foot.
  - **A continued game with an open slot** (5 Dec): the slot's saved inventory (and in factions mode its research and
    blueprints) goes to it twelve (fourteen) ticks after its handover, on every client, instead of a refusal at the
    window's tick 8 (it has no player of its own yet). A joiner past tick 8 gives nothing again at its first tick, and
    past ticks 2 and 32 sends no owner dump and claims nothing: its package and save hold what the session did.
  - **What the copy leaves out besides players 2..N** (found in the first live continue, rk8, 24 Nov): the identity
    setup's MD state (`X4LAN_PlayerIdentity`: its step counter was the first session's, the continued session's step 1 was
    refused and both probes stopped at tick 20), and the player movement (`<movement ... class="player">`, X4's
    PlayerController) of every ship but player 1's: the gate makes slot k's controller at the take and refuses a ship that
    has one (stop 161 `ship_controlled` at tick 35). Those ships start at rest at their saved place.
  - **Every player's ship starts at rest** (24 Nov, default; `continue --keep-flight` and `host --milestone ...
    --keep-flight` keep the saved flight). Found in release rk9, continued from rk8's c3-t18000: player 2's ship was saved
    in travel mode at full speed on the way to a sector border, the continued game went on with it at once, and the ship
    flew far into the void before the player saw it. In the copy, for the ship every player object sits in and the ship
    of every slot's row (player 1's too): the movement's velocity and acceleration are emptied, and in the player
    movement the autopilot's path (`<targetpoints>`, the ship computer flying to a target). The engine's
    `<travel active="1" .../>` and the travel drive's two effect objects (exhaust, bubble) are left out, `<boost start=.../>`
    becomes `<boost/>` and `<sound travel="1"/>` goes. X4's own player's `<autopilot target=.../>` (the autopilot
    engaged: a save with it on had the target and the path, one with it off has neither) loses the target. The
    destination stays: the missions, the active mission and the map's course (the Guidance script) are in the save
    as they were. Throttle is
    not saved (X4 takes it from the speed). Orders in a ship's queue stay (X4's AI scripts refer to them by ID): a player's
    ship runs them only on the autopilot, which is off. It is the same file on every client, so the same world at the load.
    The console says `flight: N player ship(s) at rest (...)`, and `continued-from.json` keeps the counts (`flight`). A kit
    keeps a hosted session per form (`sessions/continue-r-...` at rest, `continue-f-...` flying), so one made before this
    is not taken again.
  - **A player out in the spacesuit sits in the ship again** (4 Dec; live 3 Dec, 0.25.2: Continue a game refused the
    cadet milestone saved while players 2 and 3 repaired the satellites, "slot 2: ship 00000000001968fd is not a ship
    of the save (spacesuit)"). Slot k's row names the ship the player was in, and there it was the suit (X4's
    `class="spacesuit"`, the player object inside). X4 writes the ship the suit left on the player object
    (`lastcontrolled="[0x...]"`; the suit's movement is relative to it): slot k is seated there again, as X4 does with
    its own player who comes home; else in its ship of the session's start, when that is in the save, the players' and
    no other slot's; neither is refused with that reason. That ship starts at rest with the others. The suit stays in the
    copy (the players' groups, the story's `$suit` and MD keys name it) at its place, without its player movement like
    every vessel but player 1's. The console says `slot k: ... was out in its spacesuit <id>: seated in the ship again`,
    `continued-from.json` keeps `suit` per slot.
  - **Player 1 on foot outside any ship starts where it stood** (10 Dec; the owner's desync save of 9 Dec: player 1 in a
    station's corridor, its corvette docked there; the continue refused it, `X4's own player is not in a ship there`).
    X4 loads its own player in the room it stood in; slot 1's ship is the one the player object names as
    `lastcontrolled` (`native_gate_scenarios.snapshot_header`: `aboard` false, `room`), and the gate starts walking
    (`pfoot_walking_start` needs a room only). The console says `slot 1 walks where it stood (room <id>), its ship ...`.
    A station's dock pad counts as such a place too (`WALKABLE`: X4's player walking under a `dockingbay`'s player
    connection, a save of 10 Dec after a view bug; the console then says `(dockingbay <id> (<macro>))`), and without a
    `lastcontrolled` ship the save's sidecar names slot 1's ship (`slots.1.ship`). A player with no such place, or with
    no ship at all, is refused (`X4's own player has no ship there`).
  - **Every player's active mission comes back** (25 Nov; live rk15: player 2 had no course and Shift+A did nothing
    until the player chose the mission again). The save holds the mission manager's active mission, which is slot 1's;
    slot k's (2..N) is the gate's (players/missions/mission_owners.h 'active': client k's HUD course and Shift+A's target). Each
    save's `SAVE_SLOT` row names it by its place in the mission list and its type (`active=<index>:<type>`; a mission's
    ID is new after a load), the sidecar and the `continue` block keep it, and at the continue's claim tick (32, right
    after the saved claims) every client gives it back (`gate.mpp_active_set`): the saved one when the list still has
    it there and it is slot k's or nobody's (a course), else the slot's one plot mission, else its one mission. Row
    `CONTINUE_ACTIVE name=... tick=32 missions=N slots=2:saved:<id>:<type>,... restored=N` (`own_plot` for a save from
    before this; `ERROR CONTINUE_ACTIVE_FAILED` when the gate refuses one, or the list is empty). Its first form gave
    them back before the first tick (`gate.mpp_restore`, as for a joiner), where X4's mission list is still empty: in
    rk21's three-player continue (27 Nov) the row said `missions=0 slots=2:saved_gone:-:-,3:saved_gone:-:-` and players
    2 and 3 had no active mission, no course and no Shift+A target all game.
    That tells X4's UI nothing, and the HUD's mission panel reads the active mission when it is first drawn and at
    X4's own update only, so it kept player 1's, the save's one, on player 2's screen (pictures, 6 Dec). So 20 ticks into the pilot
    window (a late player: 20 ticks after its handover) each slot's is set once more by X4's SetActiveMission in that
    slot's scope (`CONTINUE_ACTIVE_SHOWN ... slots=2:<id>:set`). Not covered: a player 2..N without an active mission.
  - **A person's save** (25 Nov, on in every session overlay). The menu's Save game (`SaveGame`, held by the Lua guard) and
    the quick save key (refused by the gate's input layer) become a save of the session by every client: the asking
    client raises the UI event `X4LAN_Saves`/`Request` {slot, file, name} as a click (the UI replay's events family runs
    it on every client at its apply tick; a call outside a click is refused, never run on one client alone); the MD
    (`SaveRequest`) answers with `X4LAN_Saves.Request` and `X4LAN_Saves.RequestTime` (player.age), and the probe makes
    the save as a milestone's (2 s after that time plus 60 ticks; waits while player 1 walks; one person's save at a
    time). Rows `PLAYER_SAVE asked / reached / armed / saved / postponed / dropped`, `ERROR PLAYER_SAVE_FAILED`; the asking
    player sees "saving the game for every player..." and then "Saved for everyone: <name> (Multiplayer page, Continue a
    game)"; every other player sees "<chat name or Player K> saved the game for everyone: <name> (...)" (saves-1, 11 Dec:
    the owner's friends' "when they save the game it doesn't show up": X4's own save list in a session stays empty, the
    gate writes `mpsave/s<T>` and the launcher moves it out, so the lines say where the save is; since 28 Dec X4's save
    page in a session shows this session's newest eight saves above its places, each with who made it and how long ago,
    as text that no click can select, and says where they are continued; row `MP_MENU_SAVES page= rows=`). A player whose save was
    dropped because another was on its way is told that one is theirs ("... (your save is this one)"). The game's own
    saves (`desync`, `hostleft`, `long`) keep their own lines. Collected on EVERY PC of the game (host and joiners alike,
    each its own client's copy) as `RUN/saves/player/<name>-t<T>.xml.gz` and `.json` (`asked_by`, `save_name`,
    `save_file`); each PC's Continue a game lists it with who saved it ("Saved by Ana: <name>", savedgames `by`), and any
    player can host a Continue of it as its own slot. The save menu key opens the
    menu's save page. Load stays off in a session: `LoadGame` is held by the Lua guard too (play overlays since 25 Nov)
    and the load keys are refused, each said once ("loading a saved game is off during a multiplayer game: its saves are
    on the Multiplayer page (Continue a game)"). With `save=false`
    (Linux clients) a person who asks is told that saving is off in this game.
  - **What is not kept** (the gate's own state): players 2..N's player objects (new ones at the take, in their saved
    ships; a player on foot sits again; their encyclopedia and map knowledge are not carried; what scripts keep on their
    person, X4's and a mod's, is since 27 Dec 2026: rows `PLAYER_MEMORY`, `native_gate_player_refs.py`), the active mission each player 2..N chose, owned frames
    before tick 32 (they run as no one's), factions' relations between the players' factions (set again), and every
    per-tick gate state (a new session from tick 0). Refused: a save whose player 1 walks or flies the suit, a ship of
    another faction, two players in one ship, a sidecar whose hash is not the save's. A session with open slots continues with those who
    played (10 Dec: the open slots nobody joined at the top are left out).
  - **Story steps that watched a player** (3 Dec, 0.25.2 three-player cadet game continued from a save: player 3's
    story stayed at "fly to the wreck", the log said `ApproachObject_Failed: ... Component 0x0 does not exist any
    more` at the load and `Property lookup failed: $ApproachObject.sector` every 2 s). A story waits in md.LIB_Generic
    libraries (ApproachObject_Handler, ApproachLocation_Handler, ReachedSector, LeftSector, ReachedSameSector) whose
    watched object defaults to `player.entity` and is kept, in the save too; players 2..N's objects are taken out
    above, so a step of their story copy that was running at the save watches nothing. Each copy
    (`native_gate_plot_copies.py`, entries with `watch`) has a cue `X4LAN_StepWatch` under its root cue: every 3 s, in
    the slot's own frame and once the probe has named the slot's new player object (`global.$X4LAN_Players`, about
    tick 130), a running step whose object is gone gets `player.entity` (the approach check reads it every 2 s); a
    step that waits for a sector change of the object is reset as well (the stock scripts' own way to renew a running
    library), row `PLAYER_REPOINT slot= script= cue= param= was= now=`. The same cue looks after the steps' other
    objects (a target, a station of the world): one gone for 3 checks in a row without the library noticing makes the
    step take the library's own failure path (its failure cue signalled, the step cancelled; the story's failure
    handling follows, as for player 1 when the object is destroyed; a step without one is only named), row
    `STEP_LOST slot= script= cue= param= object= failure=`. The same cue also re-arms the copy's own cues that listen on the player's
    objects (an event on `player.entity`, `player.ship`, ...): X4 makes a waiting cue's listeners again at every load,
    outside every player's scope, so in a continued game they heard player 1 (10 Dec: player 2's Terran wingmate left
    when player 1 flew into a non-Terran sector). Once per player object (a load makes slot k's new), every such cue that
    is still waiting is reset in the slot's frame, row `PLAYER_RELISTEN slot= script= cues= was= now=`; instantiating
    cues are left out (a reset would end their instances; the tests keep the known list). The repoint below leaves the
    copy's `$X4LAN_Listening` alone: until 31 Dec it wrote the new object there before the copy's watch looked, and this
    re-arm never came behind a Resync. What the copies hold of objects they did not make, and
    which of them the watch looks after: `python tools/dev/native_gate_plot_copies.py held <overlay> --gamedata <dir>`
    (`!`: nothing does; the tests keep the cadet story's list, so a new one fails). Sessions made before have
    copies without it: the continue makes their entries again from this PC's game data when that makes the session's
    own copies (`story copies: ... made again ...`; else `... kept as made`), and a hosted continue made before is made
    again (`netkit.CONTINUE_COPIES` in its folder name). Every PC of the game needs a launcher with this (the copies'
    hashes say so: "another launcher version").
  - **Every reference to a player** (4 Dec, the user asked that every mission point at the right player;
    `tools/dev/native_gate_player_refs.py`). The user's continued game of 3 Dec held 73 references in MD cues that were
    not their mission's own player: 62 generic offers and missions whose `$X4LAN_Owner` was a removed player (after the
    load every player 2..N's offers counted against player 1's sector limit), player 2's story holding player 1's ship
    and object, a shared prelude step holding player 3's removed object. Outside MD, player 3's wingmate held the
    removed player as its leader pilot and escorted player. The continue now checks the whole save: every MD cue
    variable (lists, tables and groups followed), every AI script's variables and every mission's targets, for each
    slot's player object and ship. A cue's player is its mission owner (the saved owner table, the cue or its nearest
    owned ancestor), else its script's (a slot's story copy), else nobody's. One row per finding goes to
    `OUT/player-refs.txt` with the count in the log (`PLAYER_REF why=removed|other|unowned_other fix=...`); the same
    check runs on any save with `python tools/dev/native_gate_player_refs.py check SAVE [--live]`. Then it repoints:
    - a ship, or player 1's object: written anew in the copy;
    - a player 2..N's object: the copy carries the cues in md-level lists (`md.$X4LAN_RefCues` and its companions, cue
      references as X4 saves them), and the session's generated MD `md/x4lan_player_refs.xml` (made from the session's
      `continue.refs`, so a joiner has the same) sets each one to the slot's new object once the probe has named that
      slot. It checks every entry, one row each (`PLAYER_REF n= slot= cue= var= was= now= result=`), then the count
      (`PLAYER_REFS checked= repointed= right= wrong= gone= changed= ships= listeners_lost= later=`; later: the players
      who are still away). Nobody waits for a player who is away: `md.$X4LAN_RefDone` names the slots that are done, the
      lists stay in the world and its saves until all are, and the next continue takes over what still waits (its lists
      are then named `md.$X4LAN_RefCues_1` and so on). A listener that a waiting
      step of md.LIB_Generic made at the load on the object the continue took out (ApproachObject_Handler's
      `event_object_destroyed`, the sector checks of ReachedSector, LeftSector, ApproachLocation_Handler, ...) is on nothing
      and the repoint does not make it again: the continue names it per entry and the MD says it in a row of its own
      (`PLAYER_REF_LISTENER n= slot= cue= var= lost=<sub-cue>:<event>`); the session's MD then resets each such waiting
      sub-cue once the repoint is done (`PLAYER_REF_RESET n= cue= result=reset`), so it listens on the slot's new object.
      This covers a story copy's steps and a generic mission's own (an instance's step reaches the library through its
      static cue), and a script's own cues whose conditions name the variable (read from the scripts' definitions: the
      unpacked game data, our own MD in `tools/dev`);
    - the wingmate's protect order is started over by a signal to the ship it protects (`x4lan_player_repoint`,
      `native_gate_player_escort.xml`), so it takes its leader pilot and escort list from the player groups again.
    Upkeep cues nobody owns that hold a player's ship are named but kept (the ship is their subject). A player 2..N's
    object in a list (`$l.{n}`, nested), a group or a table's value under a name (`$t.{'$key'}`) is put back by the same
    MD; a table's key, a value under another key, or a reference in another AI script is named only. A hot joiner needs none of this: it loads
    the gate's join save, which keeps every player object.
  - **A story whose talk was never spoken goes on** (31 Dec, `tools/dev/native_gate_story_heal.py`). In 0.29.8 a story's
    actor who died with a ship was nobody to the scripts (`docs/native/history/dead_objects.md`), so in chapter 8 of
    `Story_Yaki` ("Wartime Economics") the wingmate's speech behind the gate failed and the story stood still, whoever left
    and came back. The continue looks for that place in X4's own story and in every slot's copy, and sets the one speaking
    step active again in the copy everybody loads: the wingmate speaks 480 s (8 minutes) of game time behind the save, and the
    story goes on from there. So long, because an attack follows the talk and who of the players is not in the game is not
    known yet when the copy is made; a time set before is never shortened (60 s at least, for everybody loads first). Only
    where the speaking step is complete, the two behind it still wait and the actor is whole in the story's own list. With
    the fast way of joining (off) a story of a place that is open waits for its player. An error in this ends no Continue:
    the row says it. Row in the continue's log: `STORY_HEAL slot= script= cue= actor=
    was= now= result=speaks_again|waits_for_player|no_actor|no_time|error`. Other scenes: one line each in its table `SCENES`.
- **Saved games (0.24, 1 Dec): save together, continue later** (`src/lockstep/launcher/savedgames.py`).
  - **Saving.** X4's own save menu and quick save (any player; the person's save above: every PC saves at one tick through the
    input stream), and the **Autosave**, which the host sets in the Host menu before the game begins or goes on (off, every 5,
    10, 15, 20, 30 or 60 minutes; 20 without a choice; `autosavechoice.py`, the recipe's `save_every`, the overlay's
    `native_gate_save_every`). Until 1 Jan 2027 the page during a game had Save game and Autosave itself; the session still takes
    a changed interval the same way (file `autosave`, name `off` or `m<minutes>`; every client hears it in the same frame and
    changes the interval at one tick from its game time: `AUTOSAVE asked / reached`, `PERIODIC_SAVE every=<ticks>|off`).
    Milestone saves stay as above. Test ops `mp_save NAME`,
    `mp_autosave off|m<N>`, `mp_save_look`. Saving stays off with a Linux PC (the section says so).
  - **On foot at a station.** If the crosshair misses someone, stand within four metres and type `/talk` in chat.
    This starts a conversation with the nearest available person in your room. On a station transporter pad,
    type `/transporter` to open the usual destination menu. Wait for the pad to finish moving before using it again.
    These commands use your own position and take no arguments.
  - **Names.** A chosen chat name (`native_gate_chat_name`, `--chat-name`, `/name`) is told to the others at the session's
    start (`CHAT_NAME_TOLD`; the others read "Ana is player 2."), so every client knows it; every save's `SAVE_SLOT` rows
    carry each slot's name (`chat=<percent-encoded>`, `-` for none or "Player K") and its sidecar `names` and `game`
    (`{id, name, played_ticks, tick_hz}`: a new id per new game; a continued session's session.json has `saved_game`
    `{id, name, played_ticks}` from its save, so its saves stay that game's; no player names in session.json, which every
    joiner and the master get).
  - **The list.** `savedgames.games(runs)` reads every sidecar under the runs folder (`*/saves/c*-t*.json`, `player/`,
    `milestones/`), one game per `game.id` (older saves: one per run), newest first by its newest save; a save whose
    file is gone is left out. The page's state `saved_games` (sticky; read at the
    start, after every session, at every BROWSE, and in the Steam helper when a game in the multiplayer profile ends)
    has per game its newest save's fields `{id (16 hex of the save's SHA-256), save, kind, players, names, date, when,
    played, note}` and the game's `{game (its id), name, start, mode, saves (how many)}`, and `list`: its saves to
    choose from, newest first (at most `SAVES_MAX` 16 in the state), each `{id, kind, save, players, names, date, when,
    played, note}` (`when`: "Today 12:08", "Yesterday 19:33", "1 Dec 19:33"). Each game keeps its newest 3 autosaves
    across its runs (`tidy`); named saves and milestones stay.
  - **Choosing the save (3 Dec).** The page shows "Continue a game" under the Host form, newest game first: per game its
    name with the time of its newest save on the right and **Continue**, a dropdown of its saves (kind and name with the
    players on the left: "Autosave · Ana, Tobi", "Saved: Before the gate · 2 players", "Milestone: ..."; the game time
    played and when it was saved on the right; the whole save as each option's mouse-over; greyed when the game has one
    save), and one line for the chosen save: "start · Shared company/Own companies · Ana, Tobi · played 3:05 · saved
    <date> (<save>)". The newest is chosen until the player picks another; the choice stays while that save is listed.
    **Continue** sends the chosen save's id (the Host form's Visibility and Game name; an empty name keeps the saved
    one): an earlier autosave from before a desync, a named save or a milestone continues as the newest would, its own
    players back in their slots by their names. Two games of one name (two "X4 game"s) stand apart by that time, their
    start, company and players. Until 3 Dec the Steam helper read the list only when it started: after a game played
    through it the page did not list that game, and its Continue went to an older game of the same name (the user's
    3 Dec evening: the 1 Dec "X4 game" continued instead of that evening's); the helper now reads it again when the
    game ends.
  - **Hosting it.** `CONTINUE|<public>|<id>|<name>`: `nethost.HostJob.prepare_continue` -> the backend's
    `continue_session` -> `netkit.milestone_session` (x4ls continue, kept in the kit's sessions); the Steam helper makes it
    the same way beside the page (`ContinueHandOver`), then X4 restarts once into `x4ls lobby --request CONTINUE|...`.
  - **Whoever continues plays its own player** (7 Dec; the playtest found that saves did not work for players other than the host).
    The PC that continues a save hosts it as the player it was in that game, in its own ship, where it was
    (`savedgames.own_slot`: the slot its sidecar records, `game.slot` from `saves.game_of`; for a save of before that, the
    one slot of its chat name; else player 1; `x4ls host --continue ID --slot K` asks for K, request field `|slot=K`). The
    session is the same whoever hosts it (X4's own player is slot 1's on every PC, as in every session); only the host's
    slot changes: its relay (`--host-slot K`: the session ends with K, kick never removes K), the master's game
    (`host_slot` in `POST /games`, answered back), the LAN lobby, the session config (`native_gate_host_slot`: the
    probe's host-left watch, the host's desync save and Remove buttons follow it). Slot 1 is then a joiner's slot like
    any other. A master before this answers no `host_slot`: the launcher deletes that game and hosts as player 1, as
    before, and the page says so. The Continue page says before the start whom this PC plays and what becomes of a
    player missing at the start (`savedgames.match_note`); the host's lobby says the same (`nethost.continued_lines`).
  - **Players back in their slots.** The host registers a key per named slot but its own (`slot_keys`: the first 32 hex
    of SHA-256 of `x4online-slot-name|<name, case folded>`; never the name; slot 1 too when another player hosts) at the
    master (`POST /games`) and in its LAN lobby; a joiner sends its own name's key (`name_key` in
    `POST /games/{id}/join` and in the LAN hello) and gets that slot when it is free, else the first free one (a newcomer
    takes the slot of a player who did not come). A save without names, and a master before 1 Dec, give the slots in
    join order.
  - **A player who does not come.** A continued game may start without some saved players once everyone who joined is
    ready (the host's Start; a host alone: Start plays it alone, on its own relay on this PC, and the master's game is
    deleted): the master is told (`POST /games/{id}/start` with `stand_in: [slots]`), and the game's relay stands in for
    those slots from tick 0 (`--stand-in`, as `play --solo`; under the adaptive window too since 7 Dec, which the relay
    refused before, so such a game never started; the master's relay too since 7 Dec, `409 stand_in` before): their
    players sit idle in their parked ships, slot 1's too. They cannot join that session once it runs (a hot join of a
    saved player's slot is not built yet); they get their place back in a later session. On the LAN the same without a
    master.
  - **A parked player's ship is kept whole** (7 Dec). At the pilot window's tick 12 every client of a continued session
    names the slots the relay stands in for from tick 0 (the gate's drop mask: `drop<k>=0`) to the MD (`x4lan_parked`,
    MD `X4LAN_UiReplay.Parked`): the ships an earlier session parked are the game's again (`global.$X4LAN_Parked`, kept
    in the save), and each parked ship keeps its whole hull (`set_object_min_hull` 100) for this session. It has no pilot
    input and no orders, so it stays where it was; the next save has it there, its player with it. Rows `PARKED name=
    tick= reset= slots=<k>:<signalled>`, `PARKED_RESET`, `PARKED_SHIP`.
- **Checkpoints.** `--checkpoint-at T` makes every client save after tick T; 150 ticks before,
  the MD cue `Respawn` creates a fresh 12-ship fixture beside the player (the battle leaves
  wrecks, and a snapshot needs twelve live ships). X4 pauses while saving, so the gate stops
  (reason 3, `UNOWNED *(double*)(image+SPEED_RVA)!=1.0`); continuing through a save needs
  pause-aware gating. `tools/dev/checkpoint_diff.py A B` compares the world part of two saves
  (everything above `<script>`; the script pools below use process-local allocation ids),
  listener runs as sets, animation index parts left out. Two clients' saves at tick 1,200
  were identical except the local player's target listener (client-local UI state). A
  checkpoint holds more saved objects than a fresh start (525,870 at tick 1,200): the world
  identity table now has 4M slots.
- **Open: sessions from a busy checkpoint split within 15-50 ticks.** From the tick-1,200
  checkpoint the clients part at ticks 14-19 (an extra MD cue raise, weapon fire, AI
  scripts of the old fixture's survivors receiving StopBoost/ArrivedAtWaypoint one tick
  earlier on one client) or at 49. Script, event and UI-triggered events agree before it.
  Not the loading frames: both clients release the same number of pathing passes before
  tick 1 (`PATH ... boot_passes_menu=3 boot_passes_load=0`), and a run whose read banks
  differed at tick 1 passed. `x4ls triage` on a split run: at tick 2 one client alone posts
  and delivers a StopBoostEvent (due = tick 2's game time) for 6c448, a survivor of the
  old fixture (after the respawn no longer a fixture actor, so outside the fixture-only
  flight modules); at tick 3 the survivors' attack scripts react on that client only. The
  event comes from Agent_UpdatePathing 0xe8f250's travel/boost decision (inputs: the
  agent's waypoint flag +0xf7b, the formation leader's flags, the flight model, the +0xf40
  throttle). The world census finds every object equal at tick 1, so the difference is in
  agent state the world hash does not cover. Loading a busy save deterministically is also
  what join and resync need.
- **Triage.** `x4ls triage RUN` does the manual loop: rebuild the run's overlay with per-tick
  status, world pages, row windows (script RNG, event deliveries, formation transforms with
  return chains, UI lazy calls) and created rows over the 300 ticks before the first
  mismatch, rerun, and report the first differing tick of each row family. On the 35,700 run
  it names the drone pilots' character macros directly.
- **Journal replay of a live game (test only).** A played game cannot be rerun by triage (its inputs are people's).
  Only a desync inside the journal's first file can be replayed: `native-inputs.jsonl` is one unbroken record from step 0 for
  its first 1.6 GB (about 27 hours of two players at 30 Hz, fewer with more players or a higher rate; 80 MB, under an hour
  and a half, on the master, which deletes the journal with its game). Past that the journal keeps only the newest steps
  and the part around the first desync (`-late1`, `-late2`, `-desync`), and the steps between are gone, so **a desync later
  than that cannot be replayed from the start**. What it
  still leaves: the step and the slots that parted (the relay), each client's per-object rows of its last eight world
  captures (`census_record_diff.py` names the objects), the module statuses around it in the logs, everyone's inputs near
  it, and the last saves before it.
  Within that part the journal (`RUN/native-inputs.jsonl`) holds every proposal of every slot, so a two-client session from
  the game's own start save can take them instead: `x4ls play --overlay COPY --snapshot START --clients 2 --net-delay 0
  --ticks T -- --replay-journal RUN/native-inputs.jsonl --replay-plan K:PILOT` with `X4LAN_REPLAY_INPUTS=1` in the
  environment (X4 inherits it; the gate then takes its own slot's blob from the permit instead of stopping 56). The relay
  (`JournalReplayBarrier`) serves the recorded plan (the relay log's `PLAN k=.. pilot_delay=..`) and every permit with the
  journal's proposals, and compares each step's digest with the recorded one: `REPLAY_DIFFERS tick=.. slot=..` names the
  first step a client leaves the live game, `REPLAY_STATUS` every 1800 ticks. The overlay copy is the game's kit overlay
  (the session folder of the kit) with diagnostic rows appended to `ui/config.lua.append` and its `x4lane-manifest.json`
  written again; a game whose step rate changed (automatic) also needs `--replay-log RUN/relay.log`, which names each change
  of its rate and input delay; `tools/dev/journal_replay.py prepare RUN SESSION OUT [--dll DLL] [--set LINE]` makes that copy (the
  originals are only read) and prints the play line with the recorded plan. One slot alone: `-- ... --replay-absent 1`
  serves slot 1's proposals from the journal without a client for it (no report of its awaited) and x4ls play starts
  only the other clients, so one X4 replays slot 2 (`X4LS_FIRST_PROFILE` picks its profile). What the people saw (an open
  map, their camera) is not replayed: a split that comes from a local view may not come back. A client's own pilot and
  stock records are taken from the journal too (no echo check while replaying). Its own nav octree reports come from the
  journal as well, so an index can be agreed before this client's build of it is done (live, a client reports only what
  it built): while replaying, the agreed join first builds such a record inline (NAV_OCTREE status
  `replay_inline=builds:unbuilt:us`). Before that (3 Dec), a slow builder left the octree hidden for good and the replay
  parted on its own in one session at tick 81 (the next lookup and its index were missing on client 2) and in another at
  3392 in two of three runs with two X4s on one PC. A person's local action can be put back by the overlay's probe (the
  5314 replay set player 1's course with SetGuidance at the tick of the live game's interact menu click,
  `X4LAN_REPLAY_LOCAL`). Known gap (7 Dec, the playtest game 131001, in sync live to 23,581): its replay's client 2
  leaves the recording at tick 341 for good: two more shared runtime IDs at 340 from a weapon's launch (Weapon::Move ->
  Fire -> ComponentFactory::Create), WEAPON_FIRE_RNG keyed 2 on client 2 only, PILOT_FIRE receipts apart by 620; the
  live game had no such launch then (its first one about 1,850), so slot 2's own launch input is replayed differently
  from the live game. Also: a client that waits longer than the stall drop (15 s by default; on the second PC a nav mesh
  build's join took 18-23 s at 415-524 of game 134224) is dropped by the replay's relay, its blobs are empty from then,
  and the other client stops one pilot delay later (reason 155 early_ledger): replays that compare gates want a longer
  `--stall-drop` (x4ls play), else the comparison measures the PC.
- **Earliest divergence is far before the digest.** `tools/dev/census_first_status.py`
  compares every module's status line between the clients. On the seed snapshot
  with the full profile (ui_lazy 'block', UI made no queries in the soak), real
  simulation differences start early: ACTOR_RNG_ALL at tick 45 (one ship's keyed
  Move draws once on one client, twice on the other), EVENT_RNG at 600 (one more
  due-event delivery with draws), WARP_RNG at 1140; the digest (fixture rows,
  world hash every 300 ticks, runtime-ID word) only catches the consequences near
  4900. Counters named moved/reordered and the pathing bank differ by design.
