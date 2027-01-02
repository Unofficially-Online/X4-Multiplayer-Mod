# Privacy Policy — Silver's Multiplayer Mod (until January 2027: X4 Online)

*Last updated: January 2, 2027*

Silver's Multiplayer Mod (`Unofficially-Online/Silvers-Multiplayer-Mod`) is an unofficial, community-developed multiplayer modification for *X4: Foundations*. We collect as little data as possible — strictly what is required to connect players and display optional presence status.

## 1. Discord Rich Presence
- When enabled, the mod's launcher communicates **locally** with the Discord desktop client on your PC over local IPC (`discord-ipc`) to display non-sensitive activity status (such as lobby/in-game state, player count, and elapsed session time).
- Silver's Multiplayer Mod **never** reads, stores, or transmits your Discord account credentials, messages, servers, or friends list.
- Private IP addresses, passwords, and private lobby join codes are **never** published to Discord Rich Presence.
- You can disable Discord Rich Presence at any time via the launcher setting or `X4LS_DISCORD_RPC=0`.

### Our Discord server
- The project's own Discord server has a bot. It uses the same app name, but it is separate from the mod: everything above still holds for the mod, and the bot works only in that server.
- The bot posts charts and short films there, made from the reports players send (section 4): how much is played and at what hours, how fast games run, how often they go out of sync, how many reports and different computers they come from, and which game versions, starts, game sizes, processors and memory sizes are used. These are totals without names, except for the list below. A group with fewer than five games or computers is not shown on its own.
- **List of the fifteen who have sent the most reports since 22 December 2026:** it shows a name and the number of reports and games. Films show how the numbers of these fifteen grew day by day, and how many of each one's games went out of sync, in all and for the hours they played. The bot compares the multiplayer or Steam names in the reports with the names of the server's members. If a member has the same name, the list shows the member's Discord name, and the first three may be thanked by name. If nobody fits, it shows the name from the report. This is a guess by name and can be wrong.
- **Do not want to be on it?** Turn **Send logs and problem reports** off in X4's settings under Multiplayer (in versions before 0.29.9.8: **Include username in reports**): new reports then carry no name. Reports already sent keep counting; to be taken off the list and out of the films, write `!me off` or `!me off YourSteamName` in the channel #cool-charts, or open an issue (section 5). The films with names are then made again without yours. For these charts and films we keep a short record of every report, also after the server has deleted the report itself: the name in it, if it carries one, the time, the game, the version, how long and how fast the game ran, and whether it stayed in step. Whoever asks to be off is taken out of this record too. `!me YourSteamName` puts your Discord name on the list. To make these commands work we keep the Steam name and Discord number of whoever used them, for this purpose only.
- In that channel the bot looks for these commands (`!me ...`) and keeps nothing else that is written there. It does not read other channels.

## 2. Steam Rich Presence
- On Steam builds, the mod may optionally update your local Steam client's `status` and anonymous `steam_player_group` Rich Presence fields through X4's loaded `steam_api64.dll` so friends can see that you are in a multiplayer session. No private connection details or personal data are transmitted to third-party servers.

## 3. Multiplayer Relays & Matchmaking
- When hosting or joining an online session, the relay and optional lobby directory temporarily handle your network endpoint (IP address and UDP port), chosen in-game display name, session mode, and lockstep gameplay packets in memory to connect peers, perform NAT traversal, and keep simulations synchronized. Of a game that runs over the lobby server, the server also keeps its own record (the relay's log, which can hold the players' network addresses, and sync data), for up to 30 days.
- Peer-to-peer direct connections (when enabled) exchange endpoints directly between players in the same session to reduce latency.
- **Join with code:** When you open **Join with code**, the app looks at your clipboard and takes a join code from it if there is one. It keeps, logs and sends nothing else of what is there.
- **The way back into a game:** When you have joined a game by a code, your PC keeps that code and the game's name. The way back is offered for up to twelve hours; after that it is deleted the next time you open the Multiplayer page. While the page lists the games, it asks the lobby server, at most once a minute, whether that game still runs, so that it can offer you the way back. It sends the code and nothing else, as joining by it does. Your PC forgets the code when the server does not know the game any more.
- **How fast your upload is:** while a game with Dynamic Sector Loading loads, your PC sends about 1 MB of empty data to the game's relay (on our lobby server, or on the host's PC) and measures how fast it goes out. The other players' PCs in the same game get one number from this, your upload speed in kbit a second, and nothing else. It is used to give a player with a slow line fewer sectors to work out. The number also stands in the logs of everybody in that game, which are sent as section 4 says.
- **Asking for a new version:** when the launcher starts, when you open the list of games and when you press **Check for updates**, it asks GitHub (`api.github.com`) which release of Silver's Multiplayer Mod is the newest. The request carries the fixed name `X4-Online-Launcher` and no name, version, code or other data of yours; its address shows whether you use a stable or an experimental version, and GitHub sees your IP address, as every website does. To turn it off, set the environment variable `X4MP_UPDATE_CHECK` to `0` in Windows before you start the mod.
- **The list of mods with known problems:** at most once a day, when the launcher starts, it fetches this list from our release page on GitHub (`github.com`, which hands the file over from `githubusercontent.com`). It is one small text file, the same for everybody, and your PC itself compares it with your mods: the request says nothing about you or about the mods you have. `X4MP_UPDATE_CHECK` set to `0` turns this off, too.
- We do **not** run third-party advertising trackers, sell user data, or build behavioral profiles.

## 4. Local Files & Diagnostic Logs
- The disposable multiplayer profile stays on your PC. During a game after an autosave, after each game, at a fault and at a desync, the app sends data about that game to the developers so that they can find faults. This is **on by default**. From version 0.29.9.8 on, **one switch** turns all of it on or off: **Send logs and problem reports**. It is in X4's own settings under Multiplayer and, during a game, on the page **Send report**.

**While the switch is on, your PC sends by itself:**
  - **Your logs:** the game's logs and a description of the PC (processor, memory, graphics card, X4 build and its shop (Steam or GOG), DLCs). The description also says which version of Windows, Linux or macOS runs, its language and the time zone (hours from UTC), the size and refresh rate of the screens, which X4 extensions are installed (name, version and Workshop number), and X4's language, settings and key map. If your game starts and nothing of the host ever reaches it, the log also says how many rules of Windows Firewall allow or block X4, whether Windows blocks what goes out, and how many network adapters of which kind your PC has (cable, wireless, VPN, virtual), but none of their names or addresses. Your Windows user name, PC name, Steam ID, e-mail and IP addresses, join codes and the chat are taken out of the logs first. While you play, at most once in ten minutes, 30 to 90 seconds after an autosave: only the part of the log that is new since the last time.
  - **The names in them:** your multiplayer and Steam name, and the names of the other players in the logs. The list of the fifteen who sent the most reports, and the films about them, in our Discord server, use these names too (section 1).
  - **The save and the inputs:** the save the game started from and every player's inputs, sent as they are, so that we can play a fault again. A save holds the in-game character's name and every name typed in the game. The inputs hold the players' names and **the chat lines**.
  - **Your logs to the host of the game:** at a fault and at the end of a game, with names, addresses and chat taken out, never a save. A report the host sends by hand takes them along.

**When the switch is off:**
  - None of these four leaves your PC by itself, neither to us nor to the host. Your PC still writes its logs and keeps them, so that you can send a report when you want to. A report that was already waiting to be sent stays on your PC, and the app deletes it after a week, the next time it runs. If you turn the switch on again within that week, it is sent.
  - **Send report** and `/report` still work, because you ask for them. They send your logs only, never a save and never the chat, and names are replaced by numbers in them. What you type into the report's note goes as you typed it.
  - If you turn it off while a game runs, one thing holds only from the next game on. When the games go out of sync, every PC tells the others what it had in that step, so that one report can name the ship: numbers and values of the game, no names. Your PC still takes part in that until this game ends.

**What the switch does not change:**
  - **The other players' PCs.** Everybody has a switch of their own. While a friend's is on, the friend's logs can hold your in-game name, and the inputs hold your chat lines.
  - **The save and the inputs of a game over our lobby server.** The server keeps them itself, for all players of that game, unless the **host** had turned the switch off before making the game. Your own switch does not change that.
  - **What the lobby server needs to run a game,** and its own record of it (section 3).
  - **Asking for a new version** and the list of mods with known problems (section 3); `X4MP_UPDATE_CHECK` turns those off. **Discord and Steam Rich Presence** have settings of their own (sections 1 and 2).

**If you chose something in an older version:** nothing is turned on again by the update. One exception: if you come straight from a version before 0.27.0, the switch starts as on; look at it once.
  - You had **Send logs automatically** off: now everything is off, your logs to the host too.
  - You had only one of the other three off: that part stays off and the rest goes on as before. The switch then says **Partly on**, and its mouse-over names the part that is off.
  - The first press on **Partly on** turns everything off. From then on the switch holds for all of it.

**Older versions** (0.29.8 and its updates, and the test versions up to 0.29.9.7) keep their four switches on the Multiplayer page, and a report sent by hand from them holds the chat if its button says **Chat names: included**:
  - **Send logs automatically:** the logs and the description of the PC. Off: nothing is sent by itself to the developers, the save and the inputs neither.
  - **Include username in reports:** the names. Off: names are replaced by numbers in the logs.
  - **Send save & inputs for replay tests:** the save and the inputs. The lobby server keeps them itself unless the host had turned this switch or the first one off before making the game.
  - **Send problem data to the host:** your logs to the host.
  - Reports from versions up to 0.29.5.2 could still contain player names, chat messages, the Steam account number, the join code and the host's IP addresses, even with **Include username in reports** off. This is corrected in 0.29.5.3.

- From 0.29.8.1 on, when the games go out of sync, every PC also tells the other players' PCs what it had in that step, so that one report can name the ship: numbers and values of the game, no names, at most 64 KB. If you turn **Send logs and problem reports** (in older versions **Send logs automatically**) off before a game, your PC tells nothing of its own.
- The lobby server deletes automatic reports after 30 days at the latest. Reports sent by hand are kept longer, and the developers keep copies of reports they work on.

## 5. Contact & Removal
- For privacy questions or data inquiries, open an issue at:
  https://github.com/Unofficially-Online/Silvers-Multiplayer-Mod/issues
