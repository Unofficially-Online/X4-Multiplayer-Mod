# Privacy Policy — X4 Online (X4 Multiplayer Mod)

*Last updated: December 30, 2026*

X4 Online (`Unofficially-Online/X4-Multiplayer-Mod`) is an unofficial, community-developed multiplayer modification for *X4: Foundations*. We collect as little data as possible — strictly what is required to connect players and display optional presence status.

## 1. Discord Rich Presence
- When enabled, the X4 Online launcher communicates **locally** with the Discord desktop client on your PC over local IPC (`discord-ipc`) to display non-sensitive activity status (such as lobby/in-game state, player count, and elapsed session time).
- X4 Online **never** reads, stores, or transmits your Discord account credentials, messages, servers, or friends list.
- Private IP addresses, passwords, and private lobby join codes are **never** published to Discord Rich Presence.
- You can disable Discord Rich Presence at any time via the launcher setting or `X4LS_DISCORD_RPC=0`.

### Our Discord server
- The project's own Discord server has a bot. It uses the same app name, but it is separate from the mod: everything above still holds for the mod, and the bot works only in that server.
- The bot posts charts and short films there, made from the reports players send (section 4): how much is played and at what hours, how fast games run, how often they go out of sync, how many reports and different computers they come from, and which game versions, starts, game sizes, processors and memory sizes are used. These are totals without names, except for the list below. A group with fewer than five games or computers is not shown on its own.
- **List of the fifteen who have sent the most reports since 22 December 2026:** it shows a name and the number of reports and games. Films show how the numbers of these fifteen grew day by day, and how many of each one's games went out of sync, in all and for the hours they played. The bot compares the multiplayer or Steam names in the reports with the names of the server's members. If a member has the same name, the list shows the member's Discord name, and the first three may be thanked by name. If nobody fits, it shows the name from the report. This is a guess by name and can be wrong.
- **Do not want to be on it?** Turn **Include username in reports** off on the Multiplayer page: new reports then carry no name. Reports already sent keep counting; to be taken off the list and out of the films, write `!me off` or `!me off YourSteamName` in the channel #cool-charts, or open an issue (section 5). The films with names are then made again without yours. For these charts and films we keep a short record of every report, also after the server has deleted the report itself: the name in it, if it carries one, the time, the game, the version, how long and how fast the game ran, and whether it stayed in step. Whoever asks to be off is taken out of this record too. `!me YourSteamName` puts your Discord name on the list. To make these commands work we keep the Steam name and Discord number of whoever used them, for this purpose only.
- In that channel the bot looks for these commands (`!me ...`) and keeps nothing else that is written there. It does not read other channels.

## 2. Steam Rich Presence
- On Steam builds, the mod may optionally update your local Steam client's `status` and anonymous `steam_player_group` Rich Presence fields through X4's loaded `steam_api64.dll` so friends can see that you are in a multiplayer session. No private connection details or personal data are transmitted to third-party servers.

## 3. Multiplayer Relays & Matchmaking
- When hosting or joining an online session, the relay and optional lobby directory temporarily handle your network endpoint (IP address and UDP port), chosen in-game display name, session mode, and lockstep gameplay packets in memory to connect peers, perform NAT traversal, and keep simulations synchronized. Of a game that runs over the lobby server, the server also keeps its own record (the relay's log, which can hold the players' network addresses, and sync data), for up to 30 days.
- Peer-to-peer direct connections (when enabled) exchange endpoints directly between players in the same session to reduce latency.
- **Asking for a new version:** when the launcher starts, when you open the list of games and when you press **Check for updates**, it asks GitHub (`api.github.com`) which release of X4 Online is the newest. The request carries the fixed name `X4-Online-Launcher` and no name, version, code or other data of yours; its address shows whether you use a stable or an experimental version, and GitHub sees your IP address, as every website does. To turn it off, set the environment variable `X4MP_UPDATE_CHECK` to `0` in Windows before you start X4 Online.
- **The list of mods with known problems:** at most once a day, when the launcher starts, it fetches this list from our release page on GitHub (`github.com`, which hands the file over from `githubusercontent.com`). It is one small text file, the same for everybody, and your PC itself compares it with your mods: the request says nothing about you or about the mods you have. `X4MP_UPDATE_CHECK` set to `0` turns this off, too.
- We do **not** run third-party advertising trackers, sell user data, or build behavioral profiles.

## 4. Local Files & Diagnostic Logs
- The disposable multiplayer profile stays on your PC. During a game after an autosave, after each game and at a desync, the app sends data about that game to the developers so that they can find faults. This is **on by default**; the Multiplayer page has a switch for each part:
  - **Send logs automatically:** the game's logs and a description of the PC (processor, memory, graphics card, X4 build and its shop (Steam or GOG), DLCs). The description also says which version of Windows, Linux or macOS runs, its language and the time zone (hours from UTC), the size and refresh rate of the screens, which X4 extensions are installed (name, version and Workshop number), and X4's language, settings and key map. Your Windows user name, PC name, Steam ID, e-mail and IP addresses, join codes and the chat are taken out first. While you play, at most once in ten minutes, 30 to 90 seconds after an autosave: only the part of the log that is new since the last time, never the save (from 0.29.6). Off: nothing is sent unless you press **Send report**, which sends logs only, never a save.
  - **Include username in reports:** your multiplayer and Steam name, and the names of the other players in the logs. Off: names are replaced by numbers in the logs. The list of the fifteen who sent the most reports, and the films about them, in our Discord server, use these names too (section 1).
  - **Send save & inputs for replay tests:** the save the game started from and every player's inputs, sent as they are. A save holds the in-game character's name and every name typed in the game; the inputs hold the players' names and the chat lines. When a game runs over the lobby server, the server keeps the save and the inputs itself, unless the host had turned this switch or the first one off before making the game.
  - Reports from versions up to 0.29.5.2 could still contain player names, chat messages, the Steam account number, the join code and the host's IP addresses, even with **Include username in reports** off. This is corrected in 0.29.5.3.
- At a fault and at the end of a game, your logs of it also go to the host of that game (names, addresses and chat taken out, never a save), unless you turn that off on the same page. A report the host sends by hand takes them along.
- The lobby server deletes automatic reports after 30 days at the latest. Reports sent by hand are kept longer, and the developers keep copies of reports they work on.

## 5. Contact & Removal
- For privacy questions or data inquiries, open an issue at:
  https://github.com/Unofficially-Online/X4-Multiplayer-Mod/issues
