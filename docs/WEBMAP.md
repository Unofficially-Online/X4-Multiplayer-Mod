# Local universe map

**Use this view only in games where everyone agrees to share the whole map.** The session save can reveal unexplored stations and ships belonging to other companies. A local pilot report can show another player's ship, sector and coordinates even if that player has never opened the map. This includes neutral and hostile companies. The loopback address limits who can open the web page on the network. The page has no in-game visibility or consent filter.

Add `--webmap` to an existing `x4ls lobby`, `host`, `join` or `play` command on each computer that wants a map. For a launcher started by a shortcut, set `X4LS_WEBMAP=1` in its environment before starting the game. Leave it unset to skip the local map. Use the launcher and the game overlay from the same build. Rebuild older overlays to include the Lua exporter.

The launcher prints a loopback URL when it starts watching the local X4 clients. On Windows the loading window also offers **Open map** while it is visible. You can reopen the same page during play from the same checkout or kit. These examples use a source checkout.

| Platform | Open the running session's map |
| --- | --- |
| Linux | `python3 tools/x4ls.py webmap --current` |
| Windows | `py -3 tools\x4ls.py webmap --current` |

If several launchers are active, select one of the printed URLs. The address uses a port selected by the OS on 127.0.0.1. No host port, internet service or external browser assets are needed. Keep the page on the computer running the launcher. Save files may reveal stations and ships outside a player's explored area.

## What changes during play

- Opening the page starts reading the session's local save, including a save staged for a late join. Without a local save the page waits for map data. Galaxy geometry, stations and ships without live observations come from the save.
- After X4 assigns the pilot, the game can emit a local report every 60 simulation ticks. The launcher uses its existing X4 log reader. The map samples the latest reports every two seconds and the page polls for pilot changes every 2.5 seconds. The page switches automatically without navigation. A pilot report alone cannot verify agreement between game worlds.
- The player marker follows the ship. On foot the card distinguishes the ship interior, a station and an unknown location when that information is available. The map only uses a pilot's own client for speed and walking state. A remote ship can appear with an unknown speed.
- If simulation pauses or the feed is silent for over 15 seconds, the next update returns to the saved positions. A fresh report restores live data. The page checks for a changed save every 15 seconds.
- **Stop map** shuts down this session's local HTTP listener and watcher for all its tabs. X4 and the relay keep running. Closing a tab alone leaves the service available. The launcher also shuts down the map when it stops monitoring the session. A stopped service is available again on the next opted-in launch. The Lua logging option remains set for the current game.

## Standalone and hosted use

To inspect one save manually, run `python3 tools/x4ls.py webmap --save session-save.xml.gz --port 0 --open --local-stop` with the appropriate Python command for the platform. This view has no connection to a running game unless you also specify telemetry inputs. For existing file exports use `--live-file` and optionally `--peer-live-file` with files from the same game. Matching reports must be fresh, identify different pilots and agree on mode and ship identities within a 60-tick window.

The existing shared server command accepts `--lanes`, `--runs` and `--base-path`. Remote shutdown is disabled. Local stop requires a direct 127.0.0.1 listener without a path prefix.
