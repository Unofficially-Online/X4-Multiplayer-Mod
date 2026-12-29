# X4 Online: deterministic lockstep multiplayer for X4: Foundations

Every player runs the whole X4 universe from the same starting snapshot. Only
player inputs travel over the network. An opt-in native gate makes the
simulation deterministic (fixed tick, keyed random streams, fixed engine
ordering), and a relay compares a SHA-256 digest of every client's state each
tick, so any divergence is caught on the tick it happens.

Free for noncommercial use under the [PolyForm Noncommercial License 1.0.0](LICENSE.md);
see [licensing](LICENSING.md) and [notices](NOTICE.txt). This is source-available
software with a noncommercial restriction, not an OSI open-source project.

## Status

- **Works on one PC:** 2 to 4 clients have held 13 to 20 minutes with zero differing
  objects across about 543,000 compared objects ([census](reports/LOCKSTEP-CENSUS-20261028.txt)).
  Both players fly their own ships and see each other. The 2-hour soak profile
  (`src/lockstep/profiles/soak.lua`) has held up to 55.7 game minutes (100,200 ticks, seed
  2222222). On three seeds the remaining splits come from the agents' pathing
  ([findings](docs/LAUNCHER.md)). Two player identities with their own factions and
  relayed orders held 20 minutes.
- **Player actions:** a guard counts, blocks or relays every game write the UI makes,
  so one client's click happens on every client at the same tick
  ([players](docs/PLAYERS.md)).
- **Joining a running game:** a third client loads the session's save at tick T and
  replays to the session. In native tests on one PC with the join defaults it stays
  census-equal to the end of each test: 58 s after a join made before the pilot window
  starts ([hot join](reports/LOCKSTEP-HOTJOIN-20261101.txt)), and 25 s after a join
  inside the pilot window, which still needs the opt-in `native_gate_join_in_window`
  ([in window](reports/LOCKSTEP-JOIN-IN-WINDOW-20261104.txt)). Not yet tested across PCs.
- **X4 version:** X4 Online needs the current X4 version from Steam (X4 9.00, build 634655,
  Steam build 27093066); older versions are no longer supported. The gate verifies the exact
  `X4.exe` (size, PE timestamp, SHA-256, per-site hashes) and refuses builds it does not know;
  an older X4 is not started, the launcher asks to update it in Steam. The sources name
  9.00 addresses and a generated per-build table maps them ([builds](docs/X4-BUILDS.md)). Two
  builds do not play together. It patches only process memory at runtime, never files on disk
  ([engine instrumentation](docs/ENGINE-INSTRUMENTATION.txt)).

The earlier "replica" design (host-authoritative NPC copies, packages 7.0 to 7.5)
was retired in November 2026. It is preserved at the Git tag `legacy/replica-7.5`.

**Chat:** type `/` or `\` (any keyboard layout) or press **F11**; with the mouse, **Esc** menu > **Multiplayer
session** > **Open chat**. **Enter** sends, **Esc** closes; `/chatkey` changes the keys ([chat](docs/PLAYTEST.md)).

**Problem reports are sent automatically.** From 0.27.0 the launcher sends each game's text logs and report to the
developers after the game, on by default and also after an update: the mod is pre-alpha and these reports are how
problems are found. From 0.29.6 it also sends the log while you play, 30 to 90 seconds after an autosave: only the rows
that are new since the last time, at most once in ten minutes and slowly, never the save. To opt out, turn **Send logs automatically** off on the Multiplayer page (it stays off across
updates); a test rig sets `X4MP_AUTO_REPORTS=0`. **Send report** sends a report now and gives you a code to quote.
Three things go along, each with its own switch on the Multiplayer page and on by default: the game's logs (**Send logs
automatically**); your multiplayer and Steam name, and the other players' names in the logs (**Include username in
reports**); the save the game started from and every player's inputs (**Send save & inputs for replay tests**). Your
Windows user name, PC name, Steam ID, e-mail and IP addresses, join codes and the chat are taken out of the logs first.
The save and the inputs are sent as they are: the inputs hold the players' names and the chat lines of the game.
See [problem reports](docs/NETPLAY.md#problem-reports-1-dec).

## Quick start (developers, Windows)

```
python tools/dev/bootstrap.py                    # .venv with the LuaJIT test runtime
.venv\Scripts\python tools/dev/check.py          # Python/Lua suite (full suite targets Linux/WSL)
python tools/dev/build_native_gate.py --zig <zig 0.15.2> --test --native-image <X4.exe>
python tools/x4ls.py doctor                      # installation, pinned exe, Steam
python tools/x4ls.py snapshot --out .local/snapshots/start.xml.gz
python tools/x4ls.py session --clients 2 --overlay <built overlay> --snapshot <save>
```

`x4ls` starts every client windowed, each from its own game view and its own
disposable profile, so your normal saves and settings are never touched. See
the [launcher guide](docs/LAUNCHER.md) for overlays, Steam, and cleanup.

Linux developers can run isolated simulation comparisons with the
[local Linux validation workflow](docs/LINUX-VALIDATION.md). This is a separate
test harness; the Windows player and UI feature set has not been ported by that workflow.

## Layout

| Path | What |
|---|---|
| `src/native/engine/` | The native gate (`core/gate.c` plus headers), its C tests, and the Linux gate port in `linux/` |
| `src/native/portable_math/` | Bit-exact math shared by the Windows and Linux gates |
| `src/lockstep/launcher/` | `x4ls`: sessions, snapshots, game views, profiles |
| `src/lockstep/base/` | What every client extension carries: SHA-256 helper, player-faction data, transport DLL |
| `src/rust/x4mp-agent/` | Linux fixed-tick agent used by the Linux gate work |
| `tools/dev/native_gate_*` | In-game probe (Lua), MD fixtures, overlay builders, relay, desync watcher |
| `tools/dev/census_*`, `compare_native_world*` | Desync analysis of session logs |
| `tools/build_soak_overlay.py`, `tools/soak_campaign.py` | Soak overlays (profile, players, UI guard) and unattended multi-seed soaks |
| `tools/dev/checkpoint_diff.py`, `save_diff.py`, `ui_export_census.py`, `probe_globals_check.py` | Checkpoint diffs (world part), element-by-element save diffs (join), the UI write census, the probe's static globals check |
| `tests/` | Python/LuaJIT tests (the in-game Lua runs under LuaJIT with a mocked engine) |
| `docs/` | Architecture, launcher, wire protocol, sandbox, scenarios |
| `reports/` | Lockstep evidence: census, piloting, UI replay, cross-platform |

## Architecture in one paragraph

The gate DLL is loaded by the probe Lua inside X4. Before each simulation frame
it asks the relay for a permit. The relay releases tick *t* only when every
client has reported tick *t − 1* with the same state digest. Player inputs
sampled at tick *t* are applied at *t + 3* on every client ("pilot by wire"), and
menu actions such as autopilot, docking and orders are replayed as inputs ("UI
replay"). More in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
