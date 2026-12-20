# Privacy Policy — X4 Online (X4 Multiplayer Mod)

*Last updated: December 19, 2026*

X4 Online (`Unofficially-Online/X4-Multiplayer-Mod`) is an unofficial, community-developed multiplayer modification for *X4: Foundations*. We collect as little data as possible — strictly what is required to connect players and display optional presence status.

## 1. Discord Rich Presence
- When enabled, the X4 Online launcher communicates **locally** with the Discord desktop client on your PC over local IPC (`discord-ipc`) to display non-sensitive activity status (such as lobby/in-game state, player count, and elapsed session time).
- X4 Online **never** reads, stores, or transmits your Discord account credentials, messages, servers, or friends list.
- Private IP addresses, passwords, and private lobby join codes are **never** published to Discord Rich Presence.
- You can disable Discord Rich Presence at any time via the launcher setting or `X4LS_DISCORD_RPC=0`.

## 2. Steam Rich Presence
- On Steam builds, the mod may optionally update your local Steam client's `status` and anonymous `steam_player_group` Rich Presence fields through X4's loaded `steam_api64.dll` so friends can see that you are in a multiplayer session. No private connection details or personal data are transmitted to third-party servers.

## 3. Multiplayer Relays & Matchmaking
- When hosting or joining an online session, the relay and optional lobby directory temporarily handle your network endpoint (IP address and UDP port), chosen in-game display name, session mode, and lockstep gameplay packets strictly in memory to connect peers, perform NAT traversal, and keep simulations synchronized.
- Peer-to-peer direct connections (when enabled) exchange endpoints directly between players in the same session to reduce latency.
- We do **not** run third-party advertising trackers, sell user data, or build behavioral profiles.

## 4. Local Files & Diagnostic Logs
- Disposable multiplayer profiles, save files, and diagnostic logs remain strictly on your local machine unless you voluntarily attach them to a GitHub issue or support report.

## 5. Contact & Removal
- For privacy questions or data inquiries, open an issue at:
  https://github.com/Unofficially-Online/X4-Multiplayer-Mod/issues
