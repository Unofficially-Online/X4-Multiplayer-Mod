# Netplay: hosting, join codes, a public lobby and a release installer (design, 23 Nov 2026)

Until January 2027 the mod was called X4 Online; its folder, commands and file names still carry that name.

What a player does, once this is built:

1. Installs the release (an MSI made by GitHub Actions) and presses Play in Steam.
2. X4's main menu has **Multiplayer**. Its page offers **Host a game** (public or private, how many players, a name),
   **Join with a code** (typed into the page, or pasted from the clipboard), and **Public games** (a list from the
   central server, each with Join), plus LAN games found on the local network.
3. Hosting shows a join code (`K7QX-3FNA`) to send to friends. The game loads when the host presses Start (or when
   every slot is taken).
4. In the game, Escape, **Multiplayer session** shows the players, the join code (Copy), how the game is connected
   (direct, UPnP, or through the server's relay) and Leave.

This file is the contract between the parts. Parts are built separately (see "Work packages") and must agree on
what is written here; a change to a contract is a change to this file first.

To inspect the local universe during loading and play, see [Local universe map](WEBMAP.md).

## What exists and stays

- The lockstep relay `tools/dev/native_gate_relay.py` (UDP, one per game, `--token`, `--allow-from`/`--allow-file`,
  `--observe --keep-going` for play, the join arguments for drop-in games, opt-in `--wire-crypto`, opt-in
  `--rendezvous-port` = NGNAT/1, `tools/dev/native_gate_rendezvous.py`). Every client sends to the relay; the relay
  answers the source address. It must stay the session's hub: nothing here changes the lockstep wire.
- `x4ls lobby` (`src/lockstep/launcher/lobby.py`): the page in the launcher's X4 (disposable profile), host and join
  over TCP with the long invite code `X4MP-<ip>-<port>-<token>`; it stays as the offline/LAN path.
- `x4ls serve` (`src/lockstep/launcher/serve.py`): one kit's server (kit key, one game at a time, drop-in joins with
  join files uploaded by the saver). It stays for the playtest kits (service `x4mp-lobby` on UDP 47000/TCP 47001).
- The Steam-start path (`src/lockstep/launcher/steamplay.py`): the menu extension `x4mp_playtest_menu` in X4's own
  extensions folder, the helper behind named pipes, Host and Join = X4 restarts once, into the game in the disposable
  profile (what that X4 needs is readied first; "Restarts" below).
- The page: `tools/dev/native_gate_lobby.lua`; the in-session page: the `mp_menu` block of
  `tools/dev/native_gate_probe.lua` ("Multiplayer session").
- The NAT work of 1 Nov (report `reports/LOCKSTEP-NAT-TRAVERSAL-20261101.txt`): a C core with PCP, NAT-PMP and UPnP
  IGD codecs (`src/native/engine/lockstep_nat*.h`, not wired), the relay-side NGNAT/1 rendezvous, and loopback fakes
  `tools/dev/nat_fake_gateway.py` for tests.
- Sessions: one session save every client loads (`x4ls new-session` makes it on one PC with a capture client; X4's
  new game is not reproducible across PCs, the save is). The play overlay is built from the save
  (`tools/build_play_overlay.py --session`).

## Trust and safety rules (every part)

- **No player ever runs code from another player or from the server.** A joiner gets the session's *data* (the
  session save and `session.json`, sha-256 checked) and builds its overlay locally from its *own installed release*
  (its own gate DLL and Lua). Games of another release are shown as incompatible and cannot be joined.
- The central server never executes uploaded content. Uploads are size-capped, sha-256 checked and deleted with
  their game.
- The server must not become an amplifier, a reflector or a port scanner: replies go only to the request's source,
  are never larger than the request (UDP), reachability probes connect only to the requesting IP, rate limits per IP
  and globally, caps on games, relays, uploads and bytes.
- Nothing personal is published: no player names other than what a host types as a game name; no Steam IDs; no
  paths. The repository is public (Silvers-Multiplayer-Mod): no server addresses, keys or tokens in the source. The master's
  address reaches a release through the build (a GitHub Actions repository variable) or `master.json` beside the kit.
- UPnP/NAT-PMP/PCP mappings are made only while hosting, with a lease, renewed while the game runs, and deleted when
  it ends (and on the next start, any stale mapping of ours is deleted first).

## Releases and compatibility

`release.json` in a release kit (written by the build): `{"release": "<12 hex of the commit>-<12 hex of the gate
DLL sha-256>", "commit": "<40 hex>", "gate_dll_sha256": "<64 hex>", "built": "<ISO time>"}`. Two players are
compatible when their `release` strings are equal and their session sha-256 are equal (the joiner downloads the
host's session first). The master lists every game with its `release`; the page marks other releases as
incompatible.

### Same DLCs

Every player's X4 must run the official DLCs the host's world was made with. A client's game view links every
`ego_dlc_*` folder of its installation and its profile enables them all, so the DLCs installed on a PC are the ones
its X4 runs. A joiner with a DLC more or less would run another world from the first tick: X4 adds a DLC's content to
a save that lacks it. The joiner checks this after the session download and before X4 starts
(`netjoin.check_dlcs`). The host's set is the `<patch extension="ego_dlc_*">` rows of the session save's own
`<patches>` header (not its `<history>`). The joiner's set is each `extensions/ego_dlc_*` folder with a
`content.xml`, with that file's `version`. The page names what differs:
- a DLC the host's game uses and this PC lacks ("install them in Steam");
- a DLC this PC has and the host's X4 does not run is no refusal since 0.29.4: this PC's X4 leaves it out for the session
  (below; the log says `the host's game runs without ...`), and starts again once for it. Only where the host's X4 runs
  more DLCs than its save names is it still one ("turn them off for X4 in Steam (Properties, DLC), or the host starts a
  new game with them");
- another version of a DLC.

A folder on the disk is not yet a pack in the game: X4 leaves it out when Steam does not name the DLC as this account's. X4's own
word counts (`dlcs.not_loaded`): its rows at its start (`DLC '...' is not owned, ignoring installed Egosoft extension '...'`),
and the page's request `HASDLC|<id>,<id>-,...`, once a start: the packs in X4's own extension list, without `ego_dlc_`, `-` for
one that is switched off, `?` for one X4 lists with an error (it counts as here: nobody knows whether it runs). A pack that was linked and that X4 does not run with counts as missing: a join is refused in the
lobby, also when X4's word comes while the player waits for the Start, and the player's page and the host's page name the
packs. If X4 refuses the save all the same (`Savegame requires extension '...'`, then its start menu), its launcher tells the
others why as its step (`error`), the relay lets the slot go, and the host's load window and page say who cannot load and what
is missing (`loadguard.OwnGame`, `loadview.refuse`). Test rigs: `X4LS_TEST_DLC_NOT_LOADED=ego_dlc_mini_01,...` gives X4
folders it does not take.

A host leaves packs out of a NEW game on the Host form (`DLC packs`, `Change ...`; request `DLC|<id>|on` or `off`, kept as
`host_dlcs_off` in launcher-settings.json; `dlcs.py`), so that a friend without them can join. The X4 that makes the game
runs without them, so the session save does not name them, and from then on the save's own list counts as above: for the
joiners' check, a Continue, a Resync and a late join, whatever the Host form says then (`dlcs.for_save`: the host reads the
game data, and the starts a late joiner may take, without exactly the packs the save lacks). Saved games keep the packs they were made with. A pack stays on, and
its row says why, while another pack or a mod that is on needs it (a `<dependency>` of its content.xml that is not
optional), or while a start chosen on the form lives in it. The Start list does not offer the starts of a pack that is off.
The log says `this new game is made without ...`.

X4's own Extensions page makes the same choice in the mod's X4 (`dlcs.look`). X4 writes a press on an official pack's
On/Off into the profile's `content.xml` at once and reads it at its next start. The launcher makes that profile anew for
every start (`profile.prepare`), so it reads the presses first and keeps them as `host_dlcs_off`: the Host form's row shows
them within a second, and the newest press counts, wherever it was made. The file itself tells a press from what a launcher
wrote: packs that run stand in front of our own extension's row, packs that do not behind it, and X4 changes a row where it
stands; no file at all after X4 ran is that page's "defaults" button (every pack on). A pack that is off by the host's
choice stays in X4's list: the view has a folder of its name with nothing but `content.xml` and its signature
(`game.create_view`, `turned_off`), so it can be turned on again there and nothing of it can come into a game. One sentence
above X4's own text on that page says that it counts for new games, and that a saved game keeps its packs. Test seats
(`--display`) neither read nor change the choice; the player's own X4 profile is not looked at.

Nothing is checked when the save has no `<patches>` header or the backend cannot name its installation (the joiner's
log says `netplay: DLC check skipped: ...`; otherwise `netplay: DLC check: the host's game ..., this PC ...`).

The host's own X4 and every client x4ls starts from a save (`x4ls play`, `x4ls join`, a lobby X4 that takes a session)
run the DLCs that save was made with (`game.leave_out_for`): an installed DLC the save does not use is left out of the
view (`<save> was made without ...: this session's X4 leave them out`), and a lobby X4 that runs it starts again for
that session, as X4 fixes its DLCs at its start. A save that uses a DLC this PC does not run (not installed, or left out
by `X4LS_DLC_OFF`) is refused by `x4ls play` and `x4ls join`; a lobby X4 notes it in its log (a joiner's DLC check
above refuses it). 4 Dec 2026: a continue of a game saved with
`X4LS_DLC_OFF=ego_dlc_mini_01,ego_dlc_mini_02`, loaded where both are installed, made their sectors at the load; a
Paranid station being built there had 47, 39 or 27 of its modules' turrets and shields at the first step, so the
three clients were apart from tick 1 (only the `world` digest part).

DLC can be taken into an older game once, by one X4 (`x4ls continue --save SAVE --add-dlc ego_dlc_mini_01,ego_dlc_mini_02`;
26 Dec 2026, no page offers it yet): the session it makes has `dlc-add.json` beside its save (`game.added_dlcs`), its X4 runs
those DLC too, every place but player 1's is empty, and `x4ls play` refuses a second X4 for it and lets nobody join. Only the
Hyperion and Envoy packs: no game has shown another DLC taken into an old world. X4 makes the DLC's sectors and
stations in that load; the save made in this session names them, and everybody continues from it like from any other save. The
older save is only read. A save in which somebody was on foot, aboard another player's ship or in the spacesuit is refused:
an away player begins in their own ship's seat.

A new game has every DLC of the host's PC. The page's X4 waits with the session played last and leaves out what that one
was made without, so it does not make a new game then (`LobbyGame.dlcs_left_out`; the log says `this X4 runs without ...`):
the second X4 does, and the page's starts again for it. 25 Dec 2026: a host turned two DLCs on again for a friend who had
bought them, and every new game was still made without them.

Ventures (`ego_dlc_ventures`, X4's online seasons) is in no client's game: views leave it out, each profile's
content.xml turns it off and neither DLC set counts it (`game.NOT_IN_VIEWS`). X4 names it in a save's `<history>`
only, never in `<patches>`, so no check could see that a host ran it, and only some PCs have it. 1 Dec 2026: two
0.23.0 games between a PC whose session save names Ventures in its history and PCs without it were apart from the
first step on (either PC hosting); this PC and the laptop, neither with Ventures, agree on that session's first step.

Every play overlay logs the parts of its per-tick digest for the first 90 ticks (`DIGEST_PARTS` rows,
`build_play_overlay.DIGEST_PARTS_SET`): the relay keeps only whole digests, so a game apart from its first step is
placed by comparing two players' logs. The idea
comes from the authoritative-server fork's content comparison (`src/authority/content_compatibility.py` in
Lith7ium/X4-Online-Aut-Server); the check here is our own.

### The same prepared game (12 Dec, lobbyfix)

Before X4 loads a joined game, the joiner compares the game it prepared (the session files and the overlay, fresh or
kept from an earlier join of the same game) with the host's (`netjoin.JoinJob.prepared_check`, `prepfinger.py`). The
host makes a fingerprint of what its X4 loads once per game: the release, the overlay's gate DLL, the session save, the
overlay's config block (`ui/config.lua.append`) and the whole overlay (sorted relative paths, sizes and SHA-256s of every
file; not the launcher's own `play-recipe.json`, `session.json` and `x4lane-manifest.json`, which carry host paths and
which X4 does not read), and per slot whose player it is (a saved or a new player, and a new player's start). The
joiner first checks its copy against the host's recipe (the save and gate DLL by their SHA-256s, every overlay file by
its manifest), then against the host's fingerprint for its slot, and its log says `prepared games equal: yes` or
`prepared games equal: no: <item>` (the first differing item).

**0.26.5.6 ships this check LOG ONLY** (it had not run in a real game yet and must never stop a game): one compare, one
line, and the game loads all the same: nothing is deleted, fetched again or refused, and a fault of the check itself is
one line (`prepared games equal: not known ...`), never a stop. With `X4MP_PREPARED_CHECK=enforce` a difference deletes
the prepared copy (the overlay; the session files too when the save, release or gate DLL differ), fetches and builds it
again and compares again; still different: the page says "This PC could not prepare the same game as the host:
<item>." and nothing is loaded. The fingerprint travels in the LAN lobby's admit answer and, for a master game in
direct mode, in the check-in's answer (compared before the load; enforced, a difference there is a refusal). Each
joiner sends its own back (the LAN ready message, the check-in) and the host's log, and so its problem record, says
`player K: prepared games equal: yes` or `no: <item>`. A master game in relay mode has no host-to-joiner path before
the load and the master passes on only the fields it knows: the joiner checks against the recipe only and says
`the host's fingerprint did not reach this PC (relay mode): checked against the recipe only`. An older host sends no
fingerprint: the join works as before, with the line `the host sent no fingerprint`.

### The same switches (24 Dec, host-switches)

The `X4MP_*` environment switches turn parts of the mod on and off on one PC. A part that decides something in the
simulation has to be the same on every PC, so every PC of a game plays with the host's values, and a player's own
different value loses.

- `src/lockstep/launcher/hostswitches.py` is the one list of names. `SIMULATION`: every switch that can change a result
  or its order, with the values it allows. `OWN`: what a PC decides for itself (display, sound, logs, folders, numbers of
  helper threads, the launcher's own steps). A name in neither counts as simulation; `tests/test_host_switches.py` scans
  the source and fails until it is sorted.
- The host's list is the recipe's `switches`, made when the files for the joiners are made (a new game, a continued save,
  a resync), and is also in the running game's session record (`x4ls join`) and the LAN lobby's answer (a joiner with the
  same playtest kit downloads no recipe).
- The joiner takes it before its X4 starts or loads. `config.lua` carries it too: an X4 that runs already kept the
  environment it was started with, so the config sets the values in that process before the gate library loads (log row
  `[X4LAN] SWITCHES applied`).
- What the host sends is data: only names of `SIMULATION`, only allowed values. The rest is dropped with one log row. The
  same rule holds on the host: a value or a name it could not send counts for nobody.
- One log row on each PC: the values of the game, and which of the PC's own lost. Nothing on the screen.
- An older launcher: a host without a list leaves the joiner's own values, and the joiner's log says so. A joiner whose
  launcher does not know the list ignores it; the host cannot see that. Everybody needs the same version, as before.
- `x4ls join --arm-at` (a line copied by hand) gets no list; the log says so.

## The central server (`x4ls master`)

Module `src/lockstep/master/` (stdlib only; Python 3.10+; Linux and Windows), started by
`python3 tools/x4ls.py master --bind 0.0.0.0 --http-port 47100 --echo-port 47101 --relay-ports 47200-47263
--data DIR`. Deployed to a VPS as systemd unit `x4mp-master` by `tools/deploy_master_server.py --ssh <host>` (it
opens the ufw rules for exactly these ports; behind an HTTPS reverse proxy, `--proxy-prefix`, TCP 47100 stays closed).
It runs beside `x4mp-lobby` and shares nothing with it.

### HTTP API v1 (JSON, UTF-8; requests at most 64 KiB except file uploads)

The base URL is `http://<host>:47100` or, behind a reverse proxy with TLS, `https://<host>/<prefix>` (`--http-bind
127.0.0.1 --trust-proxy --public-prefix /<prefix>`: the client IP is taken from `X-Forwarded-For` only for requests
from loopback). The UDP echo and the relays never go through the proxy. `master.json` and `X4MP_MASTER` hold the
base URL.

Every answer is `{"ok": true, ...}` or `{"ok": false, "error": "<code>", "why": "<text for the page>"}` with an
HTTP status (400 bad request, 403 wrong secret/ticket, 404 unknown game/code, 409 wrong state/full/incompatible,
413 too large, 429 rate limited, 503 server full). A game's `secret` and a player's `ticket` are 32 hex, sent in the
JSON body or in the header `X-X4MP-Auth`.

| Method, path | Body | Answer |
|---|---|---|
| `GET /api/v1/health` | | `{version, games, relays, uptime_s, echo_port}` (the echo's host is the base URL's hostname); `file_caps` (11 Dec: `{name: bytes}` of the session files) and `game_bytes_max` (one game's files together) |
| `POST /api/v1/games` | `{name, public, release, players_max (2..8), session_sha256, open_slots: [k...], want: "auto"\|"direct"\|"relay", direct: {udp_port, tcp_port} \| null, lan: {candidates: [ip...], udp_port, tcp_port} \| null, gamestart?}` (`gamestart`, 26 Nov: the session's start, a gamestart id `[a-z0-9_]{1,64}`, for the list; a master before it ignores the field); `slot_keys?` (1 Dec: a continued game's `{"2": "<32 hex>", ...}`, the key of each saved slot's chat name, never the name); `continues?` (0.26.3: `{game_id, secret}` of the game this one restarts after a desync, "Restart after a desync (master)"); `vlan?` (16 Dec: `{candidates: [ip...], udp_port, tcp_port, kinds}`, the host's virtual-LAN addresses, "The connection path"; `kinds` one per candidate (16 Dec); an address in 10/8, 172.16/12, 192.168/16 is kept only beside a named adapter kind (never `other`), else a master drops it, and drops a malformed `vlan` without refusing the game) | `{game_id, code, secret, host_ticket, slot: 1}`; `rejoin: 1` from a master with `continues` and `resync` (0.26.3); `file_caps` and `game_bytes_max` as in the health answer (11 Dec; a launcher packs a session save over its cap for the upload, or names the exact limit) |
| `PUT /api/v1/games/{id}/files/{name}` | raw bytes; headers `X-X4MP-Auth: <secret>`, `X-X4MP-Sha256` | `{name, size, sha256}`; names and caps: `session-save.xml.gz` 512 MiB (64 MiB before 11 Dec), `session.json` 1 MiB, `play-recipe.json` 1 MiB; a game's files together at most `game_bytes_max` (4 GiB: 413 `game_full`), every game's 8 GiB (503 `server_full`) |
| `GET /api/v1/games?release=R` | | `{games: [{game_id, name, release, compatible, players, players_max, state, mode, open_slots_free, age_s, gamestart?}]}`: public games only, newest first, at most 100 (`gamestart` only for a game registered with one) |
| `GET /api/v1/codes/{CODE}` | | the same fields for one game (public or private), plus `lan` (candidates and ports) only when the asker's public IP is the host's |
| `POST /api/v1/games/{id}/join` | `{release, code?, name_key?, launcher?, beat_s?}` | `{ticket, slot, files: {name: {size, sha256}}, vlan?}` (`vlan`, 16 Dec: the host's virtual-LAN addresses and ports, to a ticket holder only, never in the code lookup or the list); 409 `incompatible`/`full`/`started`. `name_key` (1 Dec, 32 hex): the key of the joiner's chat name; a continued game registered with `slot_keys` gives the slot of that key when it is free, else the first free one (LAUNCHER.md "Saved games"). `launcher` (12 Dec, 32 hex, kept per kit and lane): a join from a launcher whose earlier join still holds a slot (before the start, or a drop-in slot the relay never took) drops that earlier join and gives its slot again (a first attempt that died half-way never locks its player out); `beat_s` (1-60): the joiner's heartbeat period before its ready: such a joiner that sends nothing for 3 periods (at least 15 s) leaves, others after `player_idle_s` |
| `GET /api/v1/games/{id}/files/{name}` | header `X-X4MP-Auth: <ticket>` | raw bytes (Range supported) |
| `GET /api/v1/games/{id}/lobby?ticket=T&since=N` | | long poll (at most 25 s): `{stamp, state, players: [{slot, ready, host}], start: {load_at, relay: {host, port, token}, mode} \| null}` |
| `POST /api/v1/games/{id}/ready` | `{ticket, ready: true, page?}` | `{}`: the player has the session files and its overlay is built; `page: true` (9 Dec): its X4 shows the Multiplayer page already (see the load second) |
| `POST /api/v1/games/{id}/start` | `{secret, stand_in?, page?, reached?}` | `{mode, load_at}`; `reached` (16 Dec): the reach keys the host's lobby took check-ins with before the start ("The connection path"): the host starts now with the ready players (the open slots stay joinable if the session has them). `stand_in` (1 Dec): slots of the common load nobody joined, which the host's relay stands in for (a continued game without some saved players; direct mode only, else 409 `stand_in`); they are not given out afterwards |
| `POST /api/v1/games/{id}/heartbeat` | `{secret or ticket, tick, state}` | `{}`; a game without a heartbeat for 90 s is gone |
| `POST /api/v1/games/{id}/leave` | `{ticket}` | `{}` |
| `POST /api/v1/games/{id}/slot` | `{ticket, slot}` (9 Dec, slot select) | `{slot}`: before the start a joiner moves to a free slot of the common load; 409 `taken` (first come), `started`, `host` (the host's slot is fixed at create); 400 for a drop-in or unknown slot. An older master answers 404 |
| `POST /api/v1/games/{id}/move` | `{secret, slot, to}` (11 Dec, slotui-1: the host's Move) | `{moved: {"2": 3, "3": 2}}`: before the start the joiner of `slot` goes to `to`, a joiner there to `slot` (swap); 403 not the host, 409 `host` / `started` / `taken`, 404 nobody in `slot`, 400 a drop-in slot. The lobby answer says `host_move: true` |
| `POST /api/v1/games/{id}/kick` | `{secret, slot}` (0.26.3: the host removes the player of slot 2..8) | `{}`; the removed player's lobby polls answer 403 `removed`; before the start the slot is free again, after it the slot is gone and a relay-mode game's relay drops it at once (`relays.kick`: its control file) |
| `POST /api/v1/games/{id}/resync` | `{secret, info?}` (0.26.3: the host restarts the game after a desync; `info` matches `[0-9a-f:,-]{0,120}`) | `{}`; a relay-mode game's relay hears `resync <info>` in its control file (`relays.resync`); 403 for anything but the host's secret |
| `DELETE /api/v1/games/{id}` | `{secret}` | `{}` |
| `POST /api/v1/probe` | `{udp_port, tcp_port, nonce}` | the server tries TCP connect and sends one UDP datagram `X4MPPROBE\|1\|<nonce>` to the **request's source IP** only; answers `{tcp: bool, ip}`; the client reports whether the UDP probe arrived; at most 6 per minute per IP |
| `GET /` | | the lobby view as an HTML page (public games, players, state, release), read-only, no scripts from elsewhere |

Join codes: 8 characters of `23456789ABCDEFGHJKLMNPQRSTUVWXYZ`, shown `XXXX-XXXX`, case and dash insensitive,
unique among live games, gone with their game.

A join asks each of its questions (`GET /health`, the code or the list, `POST .../join`) up to three times when no answer
comes, waiting 8, 10 and 14 s (`netplay.MASTER_ASKS_S`, since 0.29.5; before: once). The page says "asking again" and Cancel
ends it at once. Any answer stands, a refusal too. The join itself is repeated only for a game in its lobby and with the
`launcher` id: there the master drops this launcher's earlier join and gives its slot again (`retake`). For a slot played
before in a running game it would not, so a join into a running game is asked once.

**A host without an answer (0.29.8.1, `homecode.py`).** A first start asks as a join does; until then it asked once, and one
late answer made a game with a long code that names the host's own home address, which a friend elsewhere never reaches.
Which kinds are asked again (`homecode.ask_again`), and the longest wait between the press and the home lobby:

| Kind | Before | Now |
| --- | --- | --- |
| the name is not found, no way to the internet (by any address) | one try (at once) | two tries, 2 s apart; one when the lookup took 3 s or longer |
| no answer in time | 10 s, 14 s on a PC with IPv6 | 8, 10 and 14 s with 2 s between: 36 s, and up to 48 s on a PC with IPv6 |
| refused, broken off, 5xx of a proxy | one try | three tries, 2 s apart |
| a certificate that does not pass, a sign-in page, a firewall on this PC | one try | one try |
| too many requests (429) | about 12 s, then up to 240 s with a word on the page | the same |

These are the times of a connection that never comes about. A line that answers half-way may take each of them once more for the
handshake and for the answer, and the look-up of the name has no limit of ours. The server has an IPv4 and an IPv6 address
(`masterclient.connect`): each is tried for 4 s, then the first that stayed silent, the IPv4 one, for the rest of its time, and
the reason is the IPv4 one's. Until then the IPv4 address had 4 s in every try, and "no way there" by IPv6 hid its silence.

**A game the server does not take.** The server answers, and then the registration (or a made game's save) does not get through:
no answer, one game too many from this address, an error of its own. With a person at the page a first start then goes on
without the server as well (`HostJob.host_there`), with the reason in the row. Any other refusal is the error page, as before.

Still no answer: the code is given, and the page's first row says what it is good for and why (the state's `code_note =
{text, home, hint, copied}`: `text` above the code and the first of `lines`, `hint` under the code, `home` a warning; `false`:
nothing to say; no such field: the page looks at the address in the code). During the game the page says it, too. A code
for the home alone is not put on the clipboard: Copy does that. A port the router opened counts only where Windows Firewall lets
this launcher through. While that lobby is open the launcher asks again every 20 to 30 s (`homecode.ServerWatch`), with a friend
in it too, so that the row stays true.

When the server answers and nobody is in the lobby, a game whose session is still to be made goes over to it by itself
(`HostJob.go_over`): it is registered as any other and gets its short code, which goes on the clipboard if nothing else was
copied since the lobby opened. That takes seconds; the lobby's page stays, its row says so, and the lobby answers "ask again in a
moment" (`netlan.MOVES`). Later the home code leads to the new one (the lobby names it). If the server does not take the game
everything is undone, the home lobby goes on with its code, the row gives the server's reason, and the next tries come after 1,
3 and then every 10 minutes. No going over by itself: a game with a friend in it, one whose session is made already (a continued
game: its save would have to go out first), one whose places are all joined while it runs (`joinable`); their row says to host
again for a friend elsewhere. Behind a Resync and with a port the router opened nobody asks. A joiner who does not reach a code
with somebody's home address reads that it is for the host's home alone, and to ask for the code that is on the host's page now
(`netjoin.HOME_CODE`).

### Starting a game: where the relay runs

On start the master decides `mode`, in this order (the connection path, below):
- `direct`: the host registered `direct` ports and the master's probe reached both (UPnP, NAT-PMP/PCP, or a forwarded
  port). The host's launcher runs the relay on its PC (as `x4ls lobby` does today, `--allow-file` filled with the
  players' public addresses from the lobby answers); the others get `relay: {host: <host's public IP>, port, token}`.
- `direct` with `path: "vlan"` (16 Dec): the probe did not reach the host, but every joined player reached the host's
  lobby port over one of its virtual-LAN addresses before the start (below). The host's relay, as in `direct`.
- `relay`: the master starts `native_gate_relay.py` itself on a port of its pool, with the arguments
  `session.relay_command` makes from the uploaded `play-recipe.json` (data only: tick count, join arguments; values
  checked against ranges), a fresh token, and `--allow-from` the players' public IPs (`--allow-file` for late
  joiners). The master runs the newest release; a game of another release cannot use `relay` (the page says why).
- A server whose relay takes the bulk lane's records as bytes says `lane_bytes` in `GET /api/v1/health` and in each relay
  start's `relay` (25 Dec). Over one that does not, every PC of the game plays with Dynamic Sector Loading off, whatever the
  host's page says: the page's setting and its Connection row say so. `direct` and Cloudflare games run the host's own relay.
- `want: "auto"`: `direct` if the probe passed, else `direct` over the virtual LAN when every joiner proved it, else
  `relay`. `want: "relay"` (the host's relay-only switch, a drop-in game on the server) and `want: "direct"` (a join
  game) never take the virtual-LAN path.

#### The connection path (16 Dec, on by default)

The owner's order for a game hosted with a join code, automatic, with no setting to find: (1) direct (port forward,
UPnP, NAT-PMP, PCP); (2) else a virtual LAN the players share (Hamachi, Radmin VPN, ZeroTier, Tailscale, WireGuard): the
host runs its own relay and the joiners reach it at its virtual-LAN address; (3) else the server's relay. One relay per
game: the path is chosen once, at the start, for every player.
- **The host's virtual-LAN addresses** (`netifs.virtual_addresses`, at most 4): every address of an adapter whose name
  or driver description says ZeroTier, Hamachi, Radmin, Tailscale, WireGuard or Wintun (Linux: `zt...`, `wg0`, `ham0`,
  `tailscale0`), WHATEVER its range, so ZeroTier on its usual 10.147.x.x is offered; else, by range alone, 25.0.0.0/8
  (Hamachi), 26.0.0.0/8 (Radmin VPN) and 100.64.0.0/10 (Tailscale, also carrier-grade NAT). An ordinary adapter's
  address in a site's own range (10/8, 172.16/12, 192.168/16: Ethernet, Wi-Fi, Hyper-V / WSL / VirtualBox / VMware /
  Docker host adapters) is never offered; the host sends one kind per address and the master keeps a site-range
  address only beside a named adapter kind (16 Dec). An offered address a joiner cannot reach only means the server's
  relay (the check-in below is the proof). A host whose probe passed offers none (the direct path needs no other address).
- **Proved, never claimed:** each joiner, right after its join, checks in at the host's virtual-LAN addresses
  (`{'checkin': GAME_ID, 'slot': K, 'reach': KEY}` on the host's TCP lobby port, `netlan.Reacher`, again every 3 s and
  once more before its ready) with its reach key (the first 32 hex of its ticket's SHA-256). The host keeps the keys and
  sends them with its start (`reached`), waiting at most 8 s for a joiner whose check-in is still missing; the master
  takes the path only when the key of every joined player's own ticket is among them. The check-in's source address
  goes into the host relay's allow list as every check-in's does.
- **Older peers:** an older master ignores `vlan` and `reached` (direct or its relay, as before); an older host offers
  no `vlan`; an older joiner never checks in early, so a game with one runs on the server's relay for everyone.
- **A drop-in player** who arrives later and cannot reach the host there is told so ("This game runs on the host's PC
  over a virtual LAN ... join the host's virtual network and try again"); the running game is never moved.
- **What the players see:** the host's page before the start "Not reachable from outside: on the server's relay, or on
  this PC's own when every player reaches it over a virtual LAN (Hamachi, Radmin, ZeroTier, Tailscale)."; then
  "Virtual LAN: the relay runs on this PC." on the host, "Over a virtual LAN to the host." on a joiner, and in X4's
  Multiplayer pages "Connection: virtual LAN". No line shows an address. A Hamachi user whose friends are all in the
  same Hamachi network now plays on the host's relay over Hamachi, as with a LAN game, without the server's relay.
- **Switches:** `X4MP_VLAN_PATH=0` (launcher: no addresses offered, no early check-in) and `x4ls master --no-vlan-path`
  (the master gives no addresses and never takes the path). Test-only: `X4MP_NO_DIRECT=1` (the host maps no ports and
  is not probed: as a PC nobody reaches, still `want: auto`) and `X4MP_VLAN_ADDRESSES=a,b` (the host offers exactly
  these addresses).
Players behind one NAT share a public IP; the relay tells them apart by port as it does today.

The load second (`server.load_second`): when every player's ready said `page: true` (the host in its start; a
launcher since 9 Dec reports ready only once its X4 shows the page), `page_lead_s` (5 s) after the start, a whole
second; else, with any player of an older launcher, `now + load_wait` (30 s after the last ready player, at least 20 s
after start), as `serve` does: that margin was for a player's page, which comes 10-20 s after its X4's start menu (a
config written before the page leaves the player at X4's own menu until the load). An older master ignores `page`
(the long margin; a launcher since 9 Dec shows it as "Starting the game..." and 3, 2, 1 all the same). A LAN host
does the same (`nethost.common_load`: `netplay.LOAD_LEAD_S`, 4 s, when every joiner's `{'ready': true, 'page': true}`
and its own page say so, else `--load-wait`).
The load second by each PC's clock (`armclock.py`, `X4MP_ARM_CLOCK=1`; off by default until its live pair: unset is the release behaviour). The
probe waits for the load second by its own PC's clock, so a PC whose clock is behind the master's loaded that much
later and every load waited for it. Every master answer's `Date` header bounds the master's clock against this PC's
(`[D - received, D + 1 - sent]`, kept against the monotonic clock); the lobby's polls, heartbeats and a few timed
`/health` probes narrow it to about half a round trip, answers that contradict the majority left out. At a master start
(host and joiners alike, resync rounds too) this PC's gate arms at `load_at - round(offset)` when the interval's
half-width is at most 0.5 s and the offset at least 0.5 s; one log row `netplay: arm clock: ...` says the estimate and
the shift or why none. The gate compares whole seconds, so up to 0.5 s remains. LAN games (the host's own clock picks
the second, no clock on its lines) are unchanged.
Drop-in joins of a running game (open slots) follow `serve`'s join flow: the saver's launcher uploads the join files
to the master (`PUT .../files/j<T>.x4join`, `j<T>.xml.gz`, caps 512 MiB), the joiner fetches them. In `direct` mode
the host's launcher plays the server's part.

### UDP echo (`--echo-port`, NAT discovery and ping)

`X4MPECHO|1|<nonce 16 hex>|<pad to 64 bytes>` -> `X4MPSEEN|1|<nonce>|<ip>:<port>|<dots>` (only to the source, the
`|<dots>` field padding it to at most the request's size; per-IP token bucket). The client learns its public endpoint
and the round trip time.

### Master notes (what package 1 chose where the contract left it open)

- **Errors** (`error`): 400 `bad_request`, `bad_json`, `bad_code`, `bad_name`, `bad_sha256`, `bad_gzip`, `bad_method`, `short_body`,
  `bad_proxy`, `ipv4_only`; 403 `forbidden`; 404 `not_found`; 409 `incompatible`, `full`, `started`, `state`, `not_ready`,
  `not_asked`, `busy`, `unreachable`, `no_recipe`, `bad_recipe`; 413 `too_large`; 416 `bad_range`; 429 `rate_limited`,
  `too_many_games`; 503 `server_full`, `relays_full`, `relay_failed`, `no_public_host`, `storage`, `stopping`; 500 `internal`.
- **File caps:** the upload row used to list three names and three caps in different orders; it now names each cap's
  file (the save is the large one). Join files 512 MiB each, raw bytes as the saver sends them. All stored files together count against `--data-max-gib` (8); the relays' own folders (logs, report) are
  not counted but go with their game. What a restart of the server keeps: "A restart of the server" below.
- **Auth:** every authenticated call takes the secret or ticket in `X-X4MP-Auth` (the header wins when the body or
  the query has one too); the body's `secret`/`ticket` and the lobby's `?ticket=` work as well. The game's secret
  stands for the host's ticket. Join files are uploaded with the saver's ticket (or the secret), only for a tick the relay asked for.
- **Additions to answers:** the lobby answer has `slot` (the asker's), for the host of a `direct` game each player's
  `ip` (the master-learned address for its relay's `--allow-file`), and for a saver of a relay-mode drop-in game
  `send_join: [{tick, slot}]` (upload `j<T>.x4join` and `j<T>.xml.gz`; serve sends `send_join` over its lobby socket). The
  start answer has `{mode, load_at}`; the code lookup has `public`; `compatible` is null without `?release=`. Game
  `state` is `lobby`, `started` or `ended` (an ended game answers its players' polls for 60 s).
- **Slots and start:** joins before the start take the slots of the common load first, then open slots; after the start
  only open slots nobody had. Start needs a ready player in every slot that is not open (409 `not_ready`); the host's
  Start counts as its ready. The game starts by itself once every slot is taken and every common-load player is ready,
  only for a host that did not register `host_starts: true` (releases before 1 Dec); since then the host's Start starts
  it ("Joiner steps and the host's Start").
- **Liveness:** every authenticated request counts as a heartbeat. Before the start a player without a request for 90 s
  leaves, and a host without one for 90 s (or a host's leave) ends the game.
- **direct or relay:** the master uses its own TCP probe result for the host's IP and the registered `direct` ports, for
  an hour (one lease); the host registers `direct` only when its UDP probe arrived. `want: "direct"` without it is 409
  `unreachable`. `--relay-release R` (repeatable) limits the relay pool to the master's own releases.
- **The relay from the recipe:** `session.relay_command` needs no overlay once it has the tick rate, the lookahead and the
  tick count; serve gets those from the overlay (`session.play_settings`). The master computes them from the recipe as
  data (`relays.recipe_settings`): `window[1] + PLAY_TAIL_TICKS`, and the recipe's `--set` lines for
  `native_gate_tick_hz` and `native_gate_lookahead`, else the defaults table. A recipe with wire crypto or peer links is
  refused (409 `bad_recipe`): the master's relay runs neither.
- **Input delay (adaptive window, 1 Dec):** every play session without drop-in slots runs protocol 5 by default
  (`session.adaptive_window`): the relay measures each player's round trip while it holds tick 0, plans the window k
  (k=1 on a LAN, pilot delay 3 as the fixed default; about k=5 at 150 ms, k=8 at 250 ms) and announces it in its
  permits; raises during the session are on (`--adaptive-changes`), and an internet plan (k > 1) gets one tick of
  pilot slack for them (`--adaptive-slack 1`, at most `--adaptive-pilot-max 10`, the own-ship prediction's horizon).
  With the fixed k=1 every tick waited for a full round trip: 1 Dec, two players about 170 ms apart played at 0.3x.
  Direct and LAN games: the host's relay and every player decide it from the same session (one release per game).
  Relay mode: the host asks with `adaptive: true` in `POST /games`; the master's relay runs it for a game without
  drop-in slots and says so in the start (`relay.adaptive: true`), which is what the players' configs follow
  (`netplay.start_adaptive`). A master or a host of an older release leaves it out: the fixed window, as before. Drop-in
  games stay on protocol 4 (hot join). The chat shows the delay once (and after a raise): `Network: input delay 267 ms,
  planned for a ping up to 156 ms.` `X4LS_FIXED_WINDOW=1` keeps the fixed window for a comparison run.
  Drop-in games stay on protocol 4 (the hot join path, whose join package carries the window and checks it against
  the joiner's), with a window measured at the start instead of 1 (`session.window_for_rtt`: k frames cover the round
  trip plus 30 ms, k=6 at 150 ms, pilot delay k+2): the master takes the present players' pings to the chosen site
  (a host that asks; nobody measured: 150 ms) and puts it in the start (`relay.lookahead`), which the present players
  and every later joiner follow. It is fixed for the game: a joiner with a worse link slows it, as before.
  Raises wait for two policy intervals in a row (`--adaptive-raise-settle 2`): one ping wobble moves nothing; lowering
  is off with pilot records, so a session's window changes at most once, by the slack.
- **Lost datagrams (1 Dec):** every new report goes out with the report before it (gate `lookahead_send_new`,
  protocols 4 and 5): a lost report costs no 100 ms resend wait, and the copy of a report the relay has released already
  is a retransmission it answers with that report's permits, so a lost permit comes again one frame later. The relay can
  also send every permit N times (`--permit-copies N`, default 1). Test shim: `--latency-loss PCT` beside
  `--latency-ms` and `--latency-jitter-ms`.
- **Relay sites (1 Dec):** `x4ls master --relay-site REGION=IPv4` (repeatable) lists where relays may run; health
  answers `relay_sites` [{region, host, echo_port}] (without the option: one site `local`). Players measure each site's
  UDP echo before they are ready and send `pings: {region: ms}` with `POST /games` (the host) and `.../ready`; a
  relay-mode game takes the site nearest its slowest player (`master/sites.py choose`) and its start names it
  (`relay.region`). This master starts relays on its own machine only: a better site elsewhere is logged and the best
  site of this machine is used (relays on other servers need a relay agent there: not built).
- **Echo and probe:** the echo's reply is padded with a trailing `|....` field of dots to the request's size (no
  padding field when fewer than 2 bytes are left; a request too short for the reply gets none). The probe takes `nonce` of 16 to 64 hex digits and ports 1024..65535, refuses a body naming a target (`ip`,
  `host`, `address`, `target`), probes IPv4 only, and sends its datagram from a fresh socket (not the echo's).
- **Behind a reverse proxy** (nginx, HTTPS): `--http-bind 127.0.0.1 --trust-proxy --public-prefix /x4mp --public-host
  <IPv4>`. Only connections from 127.0.0.1/::1 have their `X-Forwarded-For` read (its last entry), and that address is
  used for everything that depends on the client's IP. The echo and the relays are UDP and never pass the proxy. The
  proxy's host name should resolve to IPv4 only: a player whose HTTP went over IPv6 has no address to allow on a relay.
  `tools/deploy_master_server.py --proxy-prefix /x4mp` writes a location block to include (`--print-nginx` shows it).

### A restart of the server (25 Dec)

A game in direct mode runs on its host's own relay and does not notice when the server is away. Until 25 Dec the server
forgot every game as it stopped: such a game played on, but its heartbeats were answered `not_found`, nobody could join it
with its code, a public game was gone from the list and its Resync got a new code (seen in a player's game that lived
through a change of the server). Now (`src/lockstep/master/keep.py`):

- **What goes on:** every lobby and every started game without a relay on this server (direct, virtual LAN, Cloudflare
  TURN), with its players, tickets, code, session files and its host's passed probe (a host probes once, as it opens its
  lobby: without it the lobby would start over the server's relay). The players' launchers need no change: a request that fails
  while the server is away is made again, only `not_found` means the game is over.
- **What ends:** a game on the server's own relay. The relay is a process that holds the game's steps and stops with the
  service. Its players hear `ended` as before, and its code is kept `restart_keep_s` (600 s) for its Resync (`continues`).
- **The file:** `DATA/games.json`, written first of all as the server stops and, for a stop nobody announced, within a
  second or two of a player's coming or going and of a game's start or end, else every `keep_every_s` (30 s); read before the first request of the next start. It holds secrets and addresses: mode 0600, and the
  log says numbers of games only. It is taken whole or not at all (the SHA-256 of its bytes stands before them), not when it
  is older than `keep_games_s` (an hour); a game that cannot be written or read, or whose files are not there, is left out
  alone. Nothing of it ends the server.
- **A server that forgets** (one from before that, or a file it did not take; 26 Dec, the launcher's half): the first `not_found`
  behind an answered heartbeat stands in the log once in plain words, and the server is asked every 5 minutes only
  (`netplay.Heartbeat.forgotten`). The host's next round after a Resync has its ports probed again (`netkeep.Kept.forgotten`):
  the server has forgotten the passed probe too, and a direct game went on over its relay. A player who fell out before and
  looks for the continued game asks the host's lobby address when no game has the old code (`netlobby.host_continues`).
  A game over Cloudflare's relay: its players find the next round by the code alone, so the host opens a small private game
  that nobody plays, the Resync's word carries its code and the next round takes it over (`HostJob.new_code`).
  A game on the server's own relay still ends with the server.
- A restored game has the time of a new one for its next heartbeat (`heartbeat_s`, 90 s): one whose host is gone ends then.
- A start that is under way as the server stops is answered 503 `stopping`; the lobby is there again after the restart.
- Not kept: rate limits, an upload under way.

Tests: `tests/test_master_restart.py`.

### LAN discovery (no server needed)

A host announces itself on UDP 47102 every 2 s (broadcast and multicast on every network, see "VLANs" below):
`X4MPLAN|1|<release>|<code or ->|<name, at most 40 bytes, url-encoded>|<tcp lobby port>|<players>/<max>|<candidate
ip,ip,...>`; a browsing launcher listens on 47102 and shows LAN games beside the public ones (joined through the
existing LAN lobby on the best candidate address).

## VLANs, several networks and virtual LANs

It must work when the players are on different VLANs of one site (routed subnets behind one router: broadcast does
not cross, the public IP is the same, the router may not hairpin), when a PC has several networks (VLAN adapters,
Hyper-V/WSL vEthernet, Wi-Fi and cable), and over the virtual LANs players use for games (ZeroTier, Hamachi, Radmin
VPN: broadcast works on their adapter; Tailscale and WireGuard: no broadcast at all, routed 100.64.0.0/10 or own
ranges).

- **No "primary interface".** Listeners (relay, TCP lobby, discovery) bind `0.0.0.0`. A host advertises every usable
  IPv4 address of every up interface (`netifs.addresses()`: address, netmask, interface name; loopback and
  169.254/16 left out) as its LAN candidates. The old `--bind` stays an override, never a filter.
- **Discovery reaches every network a PC is on:** each announce goes to every interface's directed broadcast address
  (for a /24: `.255`), to `255.255.255.255` sent from each interface address, and to the multicast group
  `239.255.71.2:47102` on each interface (`IP_MULTICAST_IF`, TTL 8, so a site whose router forwards multicast between
  VLANs sees it). The listener binds `0.0.0.0:47102` and joins the group on every interface. The announcement carries
  all candidates; a joiner tries the one on its own subnet first, then the others, then the public path.
- **Same site, other VLAN:** the master gives a joiner the host's LAN candidates only when the joiner's public IP is
  the host's (as NGNAT/1 does: no LAN address leaves its site). The joiner tries each candidate (TCP connect to the
  lobby port, 1.5 s each) before the public address or the relay; hairpin NAT is never needed.
- **Join by address:** the page's text box takes a join code, a long LAN invite code, or an address (`10.20.0.5`,
  `10.20.0.5:47001`, a host name, a Tailscale/ZeroTier address). That covers routed VLANs without multicast
  forwarding and VPNs without broadcast.
- **Virtual LANs with the master:** a game hosted with a join code runs on the host's relay over a virtual LAN when
  every joiner reaches the host there ("The connection path" above); site LAN addresses still go only to a joiner of
  the host's own public IP.
- **Who may send to a relay is learned, never claimed:** in direct and LAN modes every joiner connects once to the
  host's TCP lobby port before the relay starts; the source address the host sees there (public, LAN, VLAN or VPN
  address) goes into the relay's allow list (`--allow-file`). An address a joiner merely reports is never allowed.
- **Datagram size:** the lockstep relay's and the rendezvous's UDP payloads must stay at or under 1200 bytes
  (VLAN tags, VPN and tunnel overheads shrink the path MTU). Package 2 measures the relay's largest datagram in a
  test session's capture and reports it; a change to the lockstep wire is not part of this work.
- `src/lockstep/launcher/netifs.py` (package 2): `addresses() -> list[dict(ip, netmask, broadcast, name)]` on Windows
  (`GetAdaptersAddresses` through ctypes) and Linux (`SIOCGIFCONF`/`SIOCGIFNETMASK` or `/proc/net`/`ip -o -4 addr`),
  with `best_for(peer_ip, candidates)` (same subnet first). Tests inject interface lists.

## Port mapping and reachability (`src/lockstep/launcher/nat.py`)

`nat.map_ports(udp_port, tcp_port, lease=3600)` tries, in order: PCP (RFC 6887), NAT-PMP (RFC 6886), UPnP IGD
(SSDP `M-SEARCH` for `urn:schemas-upnp-org:device:InternetGatewayDevice:1`/`:2`, the description's
WANIPConnection/WANPPPConnection control URL, SOAP `AddPortMapping`, `GetExternalIPAddress`), and returns a
`Mapping` (method, external ip, ports, lease, `renew()`, `release()`), or `None` with the reasons. A background
renewer keeps the lease while the game runs. `nat.public_endpoint(master)` uses the echo; `nat.probe(master, ...)`
asks the master's probe and listens for the UDP datagram. Everything has fakes in `tools/dev/nat_fake_gateway.py`.

### Datagram sizes (package 2, 23 Nov)

Measured with the relay's own `Barrier` code and maximal blobs (`tests/test_netplay_nat.py`, `DatagramSizes`; no
X4, no network), and read from `lockstep_wire.h` and `docs/LOCKSTEP-NSLOT-WIRE.txt`. UDP payload bytes:

| Datagram | What bounds it | Largest |
|---|---|---|
| `NGSTATE\|3/4` client to relay | one blob of at most 480 hex; the relay drops reports above 1024 (`STATE_MAX`) | 635 with a 6-digit tick (4 h at 60 Hz), 649 with a 20-digit one; `--wire-crypto` adds 97 (746) |
| `NGGO\|3/4` relay to client (permit) | about 45 bytes of head plus, per player, 1 + its blob (at most 480 hex); the client reads up to `GATE_PERMIT_MAX` 8192 (stop 8 at that size); `NGGO\|5` above 1200 bytes goes in parts (below) | at tick 2, full blobs: N=2 1007, N=3 1488, N=8 3893; +1 byte per further tick digit; `NGGO\|5` about 30 more; `--wire-crypto` adds 64*(N+1)+33 (N=2 1245, N=8 4521) |
| NGNAT/1 rendezvous | requests padded to 256, refused above 512, replies never larger than the request | 512 |
| `NGPADDR`, `NGJOINSTATE`, `NGPING`, `NGSTOP`, `NGDROP` | fixed fields (`NGPADDR` 22 bytes per player) | under 300 |

Nothing but the blobs limits a permit: it carries every player's input blob of one tick. Reports always fit in
1200 bytes. A permit exceeds 1200 bytes when one tick's blobs together pass about 1150 hex characters: three or more
players whose blobs are near the 240-byte input budget (orders, hit claims and octree sections filling it), or two
near-full blobs with `--wire-crypto`. Above the path MTU IPv4 fragments it, and a path that drops fragments (some
firewalls and carrier NATs) loses it every time the relay answers a resent report with it: the session then stands still
until the clients' own timeout. Five players reached 1,933 bytes when a step held 8 freed runtime IDs of each beside the
flight records (step 600 and after).

So protocol 5 sends a permit above 1,200 bytes in parts (24 December 2026): `NGPART`, at most 1,100 bytes each, to every
client that said it joins them (`NGPARTON`, with its first report and every resend). The client joins the text and reads
it as the permit it is, so parts never change an input. A client of an older release gets it whole, as before (relay row
`PERMIT_WHOLE`, once a client). Relay `--permit-part-bytes BYTES` (0: always whole, as `X4MP_PERMIT_PARTS=0`
on the PC whose relay runs the session); rows `PERMIT_PARTS`; client: ` parts=<kept>/<joined>`
in the adaptive status row. Test: `--drop-over 1472` loses every larger datagram, as such a path does.
A relay of an older release ignores `NGPARTON`: such a session plays as it did before, the fault included, until its relay is new.

A line that loses packets gets more copies (26 December 2026). Every report takes the one before it along; when both
packets are lost, all players wait for the repeat after 100 ms. The relay finds the slot whose line loses (reports of
which only the copy came, at least 1 % of the last 20 s and six, or 3 % of the pings and four), tells its client to
take three older reports along (`NGCARRY`), and does the same with what it passes on to it; it ends after a minute with
less than 0.3 %. A good line gets nothing more, also when a friend's line loses. Rows: `NATIVE_GATE LINE_LOSS slot= on=
reports=<lost>/<seen> pings=<lost>/<seen> carry= relay_more=<packets>/<bytes>`, `line_loss` in the relay's summary,
` carry=<now>/<copies sent>` in the client's adaptive status row. `X4MP_LOSS_COPIES=0` on the PC whose relay runs the
session turns it off. A client of an older release passes over the word and still gets the relay's copies; a relay of an
older release says nothing, and the session plays as before. Tests: `tests/test_native_gate_line_loss.py`; a game with
loss: relay `--latency-loss PCT`.

Not a smaller input budget for each player instead: hit claims live 24 steps (`HIT_WINDOW`), and one that finds no room in
time is thrown away. Replayed on the three heaviest recorded battles, such a budget lost 20 to 41 % of the hits on a
player's ship with 5 players (0.2 to 2 % with 3).

### NAT notes (package 2: decisions where the contract left room)

- `Mapping.udp_port`/`tcp_port` are the external ports (a router may grant others than asked); it also has
  `internal_udp_port`, `internal_tcp_port`, `local_ip`, `gateway` and `released`. `lease` 0 = a permanent UPnP mapping
  (routers that take only those, error 725); `keep_mapped` adds it again every 30 min and never releases: the host calls
  `release()`.
- `map_ports` takes keyword-only test/diagnostic targets after the contract's arguments: `gateway`, `ssdp`, `interfaces`,
  `methods`, `state_file`, `reasons` (a list it fills; the reasons also go to `log` as one line). `timeout` bounds each
  step. NAT-PMP is tried only when the gateway answered PCP with a NAT-PMP "unsupported version" (as the C core); a
  gateway silent on 5351 goes straight to UPnP. A private or carrier-grade external address is refused (`double_nat`).
- Stale mappings of ours: PCP needs the old nonce, so the nonces of live PCP mappings are kept in
  `.local/netplay/nat-state.json`; NAT-PMP deletes by internal port (lifetime 0) before mapping; UPnP asks
  `GetSpecificPortMappingEntry` and deletes an entry naming this PC's address with our internal port or our description
  (`X4 Multiplayer host`). Another device's entry is never touched: the next external port is tried (up to 4).
- There is no `nat.probe`: the prose's probe is `reachable(client, udp_port, tcp_port, timeout)` of the interface list
  (keyword `bind`). It holds a temporary TCP listener only if nothing listens on the port yet, never takes over a busy
  port, and passes `MasterError` (for example 429 `rate_limited`) to the caller. The probe nonce is 16 hex.
- `public_endpoint(host, ...)` takes a host name, a base URL or the `(host, port)` of `MasterClient.echo_address()`
  (keywords `local_port`, `bind`). The request is padded with `.` to 64 bytes; the reply's endpoint field may carry pad.
- Base URLs (coordinator, 23 Nov): `'host'` or `'host:port'` become `http://host:47100` / `http://host:port`; a URL with
  a scheme is kept with its path prefix (`https://master.example.org/x4mp`); HTTPS is verified and that cannot be switched
  off: with the system's roots and the two of the authority behind the lobby server's certificate (`roots.py`; on Windows
  without the store of intermediates, where an old one hides the good one the server sends), and where that check fails
  once more with Python's default context. `GET /api/v1/health` also answers `echo_port`; `MasterClient.echo_address() ->
  (host, port) | None` is the base URL's host name and that port, cached. The probe stays plain HTTP API.
- `MasterClient` sends a secret or ticket in `X-X4MP-Auth` on every call that has one, and also in the body field the
  table names; `heartbeat` sends only `{tick, state}` and the header (the body would have to say which of the two it is).
  `lobby(wait)` is not a query field: it sets the read timeout to `wait + timeout`. `code()` refuses a text that is not
  a join code before sending (`MasterError('bad_code', status=0)`) and sends `XXXX-XXXX`. Methods return the whole JSON
  object (with `ok`), `games()` the list. `upload` checks the stored `size`/`sha256`; `download` calls
  `progress(done_bytes, total_bytes)` and returns a `dest` that already holds the announced bytes without a request.
- `master.json` has no format in this file: `master_url` reads `{"url": "..."}`, `{"master": "host[:port]"}` or
  `{"host": ..., "port": ...}` (package 5: please write `url`). Without `kit_dir` the kit is the folder holding the
  checkout, and only when `release.json` is there.
- LAN: the name is cut to 40 bytes of UTF-8 before url-encoding; at most 16 candidates; datagrams above 512 bytes, a
  release outside `[A-Za-z0-9._+-]{1,64}`, a code not in `XXXX-XXXX` form and a loopback candidate from another PC are
  dropped. `scan()` gives `code` None for `-` and keeps exactly one entry per (sender, code), so a host seen over two
  shared networks is listed twice (package 3 may merge equal codes). `netifs` rows also carry `prefix`; `broadcast` is
  None on /31, /32 and links without broadcast; `best_for(peer_ip, candidates, interfaces=None)` drops strings that are
  not dotted IPv4 and repeats, and takes `peer_ip` None for "this PC's subnets only".

## The page and the launcher: requests and state

Both backends (the launcher's X4: log rows `[X4LAN] LOBBY REQUEST <text>` and `lobby/state.lua`; the Steam-start
X4: named pipes) carry the same requests and the same state table. The launcher reads the rows of the X4 it started
only, from that start on: not while its own start is under way (the profile then still holds another X4's log), and
not from a log whose first line (`Logfile started, time ...`) names an earlier start (29 Nov, #112: a LEAVE of an
earlier session in such a log made a joiner leave its new game about 20 s after joining). An X4 that takes a game in
place keeps its log and its reader: a request counts once.

Requests (text, at most 200 bytes of UTF-8):
`CONTINUE|<public 0/1>|<save id>|<name>` (1 Dec: a saved game of this PC, the state's `saved_games` rows; since 3 Dec
the save chosen in the game's list, any of its saves, else a game's id for its newest save; LAUNCHER.md "Saved games") ·
`HOST|<public 0/1>|<players 2..8>[+<drop-in slots>]|<name>[|<start>]` (with drop-in slots: players 1..7, together at
most 8; "Drop-in games"; `<start>`: the gamestart id every player starts in, "The start of a hosted game"; without it the
launcher's default start) · `JOINCODE|<code>` · `JOIN` (code from the clipboard: a join code or a
long LAN invite code) · `BROWSE` · `JOINGAME|<game_id>` · `JOINLAN|<index>` · `START` · `READY` · `CANCEL` ·
`COPY` · `LEAVE`. The existing `JOIN`, `JOIN<k>` (start picker) and `HOST`/`COPY`/`CANCEL` keep working. `READY` is
not sent by the page: the launcher marks a player ready itself once its files and overlay are done.

Requests through pipes (Steam-started X4). A named-pipe server can only answer names it created beforehand, so typed
text cannot be a pipe name. The old requests keep their old pipe names (`<prefix>-state`, `-join`, `-join<k>`, `-stop`;
the server and LAN pages also `-host`, `-copy`, `-cancel`). Every netplay request (`HOST|...`, `JOINCODE|...`,
`BROWSE`, `JOINGAME|id`, `JOINLAN|i`, `START`, `CANCEL`, `COPY`, `LEAVE`; also the in-session `COPY` and `LEAVE`) is
spelled through fixed names, in order within one frame (loadfile waits for each answer):
1. `<prefix>-tbegin`: the helper clears its buffer;
2. for each character of the request's lowercase hex encoding (UTF-8 bytes to hex), one open of `<prefix>-t0` ..
   `<prefix>-tf`: the helper appends that digit;
3. `<prefix>-tend`: the helper decodes the buffer and runs the request.

Every open is answered with the state text, as for every other pipe; the page uses only the answer to `-tend` (shown at
the next frame). The marks are `-tbegin` and `-tend`, not `-tb` and `-te`: those two names are the digits `b` and `e`
(`K` is `4b`, `N` is `4e`), so a helper could not tell them apart. An open that does not reach the helper (loadfile's
"cannot open": no helper, or every instance of that pipe busy) is tried again at once, up to 100 times; a helper should
keep a listening instance of each digit pipe ready, since one digit can repeat many times in a row.

A request that does not get through (an open that fails 100 times or with another error, an overlong request, or an
end answered without a state table) is never left waiting (#130): the page writes `REQUEST_UNSENT <kind>: <why>` to
X4's log and shows its error view at once, with what to try and the helper's log (`log`, a field of every helper
state), until the helper's next new state replaces it. "Open log folder" (`OPENLOG`, the fixed pipe name
`<prefix>-openlog`, so it works when spelled requests do not) shows helper.log in Explorer.

State (a Lua table; every field optional except `stamp` and `phase`):

```lua
{ stamp = 12, phase = 'idle'|'browsing'|'preparing'|'hosting'|'joining'|'waiting'|'loading'|'session'|'restart'|'error'|'nohelper',
  lines = {'...', '...'},                -- at most 6 lines of text for the page header
  code = 'K7QX-3FNA', public = true, host = true, can_start = true,
  network = {mode = 'direct'|'relay'|'lan', mapping = 'upnp'|'natpmp'|'pcp'|'manual'|'none', public_ip_known = true, ping_ms = 38},
  players = { {slot = 1, ready = true, host = true}, ... },
  games = { {id = 'g1', name = '...', players = 2, max = 4, state = 'lobby', compatible = true, ping_ms = 40}, ... },
  lan = { {index = 1, name = '...', players = 1, max = 2, compatible = true}, ... },
  progress = {what = 'download'|'overlay'|'session', done = 0.4},
  host_starts = { {id = 'x4ep1_gamestart_terran1', page = 1021, line = 900, label = 'Terran Cadet', story = true,
                   default = true}, ... } }   -- in every phase (26 Nov); games rows may carry start = '<gamestart id>'
```

The page draws rows from this table only; it never talks to the network itself (X4's UI Lua cannot).

In the session, the probe's "Multiplayer session" page reads the same state (the launcher keeps writing it; in the
Steam path the helper answers the pipe) every few seconds for the players, the code and the network line, and sends
`COPY` and `LEAVE`. When the session ends on a client (a probe error, a gate stop, the page's Leave) the game pauses and the
page says so, with Back to the Multiplayer page and Quit X4; the client sends `LEAVE`, and the helper's lobby
(`--player-closes`) keeps that X4 open until its player chooses (docs/MULTIPLAYER-PAGE.md, "When the session ends").

### Page notes (package 4)

Which page a config gets (`X4LAN_CONFIG.lobby`): `netplay = true` (a release's menu extension
`{pipe = 'x4online', netplay = true}`, or `x4ls lobby` running netplay, without a pipe) draws the netplay page below;
`server = true` (a playtest kit, `{pipe = 'x4mp-playtest', server = true}`) keeps Join the game and the start picker;
neither keeps the LAN lobby of before (Host a game, Join a game (invite code from the clipboard), Copy, Cancel, sending
`HOST`, `JOIN`, `COPY`, `CANCEL`). The menu entry is "Multiplayer" in all three.

The netplay page, by phase (the state's `lines` always first, at most 6):
- `idle`, `browsing`, `error` (and, greyed, `starting` before the first state and `nohelper`): Host a game
  (Visibility Public/Private, default Private; Players 2..8, default 2; Drop-in slots; Start, once the state has
  `host_starts`; Game name box; Host), Join a game (one box for a
  join code, invite code or address; Join; Join with the code on the clipboard), Public games (Refresh, the list) and
  LAN games. `error` adds Cancel. Lists not yet asked for say "Press Refresh..." (`browsing`: "Looking for games...").
- `preparing`, `hosting`, `joining`, `waiting`, `loading`: the progress line (`progress`), the code with Copy (`code`, or
  the old `invite`), the connection line (`network`), the players (`players`: "Player 1 (host): ready"), Start for the
  host (`host`; selectable when `can_start` is true), Cancel.
- `session`, `restart`: the lines only.

What the page sends, exactly:
- `HOST|<0/1>|<2..8>|<name>`, or `HOST|<0/1>|<1..7>+<1..7>|<name>` with drop-in slots (the page's "Drop-in slots"
  dropdown, 0 = none; Players offers 1 for a host who starts alone, and the two stay valid together: at most 8, and
  without drop-in slots at least 2): an empty name is sent as `X4 game`. With `host_starts` in the state the request
  ends with `|<start>`: the Start dropdown's choice (its default: the row with `default = true`, else the first; a
  choice the next list does not have falls back to it). `JOINCODE|<text>`: the box's text as typed, trimmed
  (the launcher normalizes codes); sent by Join and by Enter in the box (a click elsewhere, which X4 also reports as a
  confirmed box, sends nothing). Typed fields lose `|` and control characters (they become spaces) and are cut at whole
  UTF-8 characters: a name at 40 bytes, the code box at 100.
- `BROWSE` once by itself when the netplay page is open in `idle` and the state has no `games`; again with Refresh.
- A public game's row names its start after its state (`start`: this PC's name of it from `host_starts`, else the id
  without `x4ep1_gamestart_`; a value that is no gamestart id is left out).
- `JOINGAME|<id>` and `JOINLAN|<index>` from the lists, only for rows that can be joined: `compatible = false` is greyed
  "(another release)", `players >= max` "(full)". At most 30 rows per list, then "and N more".
- `START`, `CANCEL`, `COPY`; in the session `COPY` and `LEAVE` (after the gate has stopped). Never `READY`.
- Through pipes: spelled as above; a request over 200 bytes is not sent (`REQUEST_UNSENT` row; the caps on typed fields
  keep every request the page makes under it), and a spelled request whose begin no helper answers stops there.
- Numbers are read with `tonumber`, so `lobby.state_text` writing floats as strings (`done = '0.4'`) works; `public` and
  `network.public_ip_known` are not shown.
- `restart` (a pipe page): the lines stay `quit_after` seconds (1 to 30; 1.5 without it, as the playtest helper's),
  measured with X4's `getElapsedTime`, then the page quits X4 once (row `RESTART notice for N s`).
- A new state while an edit box is active waits for the player's typing, at most 2.5 s after the last key (or the
  activation): a box X4 keeps active no longer holds a new list or phase back. The typed text stays. (25 Nov: the
  public games never showed while the code box was active, and the player typed the code instead.)
- Row `GAMES public=N lan=M phase=P stamp=S` whenever the lists the page draws change (`none` for a list not asked
  for yet); the launcher logs what it gave the page (`netplay: BROWSE: N public game(s) [names], M on the LAN`).
- In the session (a config with `lobby`): the state is read when the page opens and every 150 frames while it is open
  (`lobby/state.lua` of the installed extension, or `<pipe>-state` when the session's config names a pipe); the page is
  drawn again when `stamp` changed. It shows the connection line, the code with Copy and the players (host and "you"
  marked from `players[].slot` and the client's own slot). A session without `lobby` shows the page as before.
- How it looks (26 Nov, docs/MULTIPLAYER-PAGE.md): the netplay page and the in-session page are drawn as X4 draws its
  own menus, one view per phase, into X4's options frame (X4's title row, then the page's status line and tables). The
  rows above are what a menu without X4's frame gets (`DRAW_FALLBACK` once when a view fails); every request and field
  above works in both. The state's `lines` are no longer drawn as six header rows: the status line says the phase in
  plain words and has them as its mouse-over; the error notice shows them without "Cancel to go back." (its Back button
  is there). New optional fields: `game = {name, public, start, players_max, open, address}` in hosting and waiting
  (the game view's summary and its empty slots), and an unexpected failure reads "Something went wrong in Silver's Multiplayer Mod."
  with the exception in the launcher's log only. The page's own: Try again (its last HOST or join request once more),
  Copied for 2 s after Copy. Screenshots of every phase: `x4ls lobby --page-preview tools/dev/page_preview_states.json
  --shots DIR`.

## Release kit and installer (GitHub Actions)

`tools/make_release_kit.py --gate-dll DLL --out DIR [--master URL] [--python-embed ZIP] [--crypto-dll DLL]
[--sessions DIR | --prebuild-sessions 2,3,4 [--prebuild-starts discover,terran1,...] [--game DIR] [--lanes DIR]]`
makes a kit: `repo/` (git archive of HEAD without developer-only trees `make_release_kit.REPO_LEFT_OUT` — `tests/`, `reports/`, `src/native/`, `src/rust/`, `docs/native/`, `third_party/`, `.github/`, and dev-only `tools/dev/` subtrees: nothing a
player's PC runs reads them), `native/x4lan_gate_64.dll`, `python/` (embedded), `steam-menu/`, `helper.pyw`, `second.pyw`, `release.json`,
`master.json` (only with `--master`), `KIT.txt`, `VERIFY.cmd`, `kit-manifest.json`, and with `--sessions` or
`--prebuild-sessions` ready-made host sessions in `sessions/` (below). `--master` takes a URL
(`https://master.example.org/x4mp`, `http://203.0.113.10:47100`) or a bare `HOST[:PORT]`, which becomes
`http://HOST:PORT` (port 47100); `master.json` is `{"url": "<that URL>"}`, and the repository variable `X4MP_MASTER`
holds such a URL. A release ships no session (0.24, "Sessions made on the host's PC"): the host's PC makes the session
of a game (`x4ls new-session`, kept in the kit's `sessions/`), the helper prepares the most common one in the
background, and a joiner downloads the host's. `tools/make_playtest_msi.py --kit DIR` makes the installer from it as
from a playtest kit: product "Silver's Multiplayer Mod".

**Ready-made host sessions (25 Nov; since 0.24 for special builds only).** A kit that ships the sessions of its common
games (2, 3 and 4 players, coop, the default start) lets its host go straight into the game: no capture, X4 restarts
once. The 0.23.0 installer shipped twelve (2, 3 and 4 players at four starts) and was 332 MiB, 85% of it sessions; a
release kit is built without them now. A shipped session is the
folder `sessions/host-<start>-<N>p-<mode>-<8 hex of the gate DLL>-<form>/` with `session.json`,
`session-save.xml.gz`, `spec.json` and `overlay/` only (about 30 MB; new-session's `capture-overlay/` and
`overlay.base/` stay behind), in the form `netkit.portable_session` gives it: session.json, the overlay's session.json
and its recipe name the save `session-save.xml.gz` (no path of the PC that made it), the overlay's manifest follows.
`--prebuild-sessions N,...` runs `x4ls new-session` for each count with the kit's own gate DLL (X4 and Steam on the
building PC, about 2 minutes each, one capture X4; the checkout's `src/` and `tools/` must be its HEAD, since the
kit's `repo/` is `git archive HEAD`), for each start of `--prebuild-starts` (26 Nov; default `discover`; a start's id
or its id without `x4ep1_gamestart_`, checked against the starts the building PC's game can host, "The start of a
hosted game"; a story start's sessions give every player its own copy of the story and are checked to have them). `--sessions DIR` takes the `host-*` folders of DIR (an earlier build's or an
install's `sessions/`). Either way the builder refuses a session this kit could not host (`netkit.cached_session`), one
whose overlay does not verify, whose gate DLL is not `native/x4lan_gate_64.dll`, or whose overlay `ui/*.lua` differs
from the kit's `repo/tools/dev/` file of that name (the probe and its cores are copied into overlays as they are). The
manifest lists the files and names the sessions (`sessions`); VERIFY checks them (sessions a PC made or joined later
are still ignored); the installer installs exactly the manifest's files under `sessions/`. A GitHub Actions build has no
X4: its kit ships no session; a release with sessions is built on a PC with X4 (see "Restarts").

**The release workflow (7 Dec, `.github/workflows/release.yml`).** Run by hand on the commit to release (Actions,
"Release", Run workflow; or `gh workflow run release.yml -f version=X.Y.Z -f expected_code_digest=HEX -f
draft_release=true`); no push or tag starts it. Inputs: `version` (`X.Y.Z`, a hotfix `X.Y.Z.W` such as 0.26.5.1, or
either with `-preN`; the installer's Windows version is the number without `-preN`, a hotfix's fourth field included:
Windows Installer compares only three fields, so 0.26.5.1 replaces 0.26.5 through the installer's Upgrade row, which
finds any installed copy of the mod, not through a higher number), `expected_code_digest` (optional, below) and `draft_release`. It checks the
inputs; runs the kit, installer, helper and digest tool tests on Python 3.12; builds the gate DLL with the pinned Zig
0.15.2 (compile only, as `ci.yml`); checks the DLL against the tested one (`tools/dev/dll_code_digest.py --expect`)
and stops when it differs; makes the kit with the master URL of the repository variable `X4MP_MASTER` (absent: no
`master.json`, LAN and codes through `--master` only) and python.org's pinned embeddable Python, verifies it, and makes
`X4-Online-<version>-windows.msi` with `--version` (Python 3.12 on Windows: `msilib`). The run's summary gives the installer's
SHA-256, the release id, the DLL's SHA-256 and its digest without the build stamp, and whether the code was checked.
The installer (with `SHA256SUMS.txt` and `X4-Online-repair.ps1`) and the kit are the run's artifacts. With
`draft_release` a second job, the only one with write access (the run's own token, repository contents), makes a
DRAFT release `v<version>` on the built commit with the installer, and as its notes `docs/release-notes/<version>.md`
of that commit (a stub when there is none); `-preN` is marked a pre-release. It refuses a version whose release or tag
exists. Nobody sees a draft and its tag is made only when a person publishes it on GitHub: the workflow never
publishes a release. No secrets.

**What a runner's installer is, and is not.**
- *The tested code, when `expected_code_digest` is given.* The value is the gate DLL's digest without its build stamp
  (`python tools/dev/dll_code_digest.py DLL`, 16 hex digits or more; the build pool prints it after each build) of the
  DLL whose gate C tests and live checks passed on our PCs. lld writes a build stamp into every build, 16 bytes derived
  from the PDB, which records absolute paths (the COFF time stamp and checksum, the debug directory's time stamps, the
  CodeView signature); every other byte (headers, code, data, unwind tables, relocations) is the same for every build
  of one commit with the pinned Zig, on any machine. An equal digest means exactly those bytes are equal. Without the
  input the run proves that the commit builds and packages, nothing more.
- *Not the same file.* The runner's DLL has its own build stamp, so its SHA-256 differs from the tested DLL's, and so
  does the release id (`<commit 12>-<DLL sha256 12>`), which decides who can play together: a runner's installer and a
  PC's installer of the same commit do not play together. A version is built in one place only; its notes give that
  build's installer SHA-256 and release id.
- *The same kit layout* as a PC's: the same files; `repo/` is `git archive` of the commit, `python/` the pinned
  embeddable 3.12.10 (checked by SHA-256), `steam-menu/` written by the commit's own code, `master.json` the
  repository variable's URL. The files that differ from a PC's kit of that commit are `native/x4lan_gate_64.dll` (its
  stamp) and `release.json`, `KIT.txt` and `kit-manifest.json` (release id, DLL hash, build time); the installer
  differs as its files do, and every installer has a new product code.
- *Never on a runner:* X4's own executable. The gate's C tests (`build_native_gate.py --test --native-image`) and every
  live game check run on our PCs only; a green run is not a tested build.

**Version numbers (30 Nov).** Releases are numbered `0.<release line>.<patch>`: the release line rk22 is 0.22.0, rk23
0.23.0, a fix release of it 0.23.1. The installer takes the number (`make_playtest_msi.py --kit KIT --out
X4-Online-0.23.0-windows.msi --version 0.23.0`): it is the product version Windows shows in Apps, and the comment reads
"Silver's Multiplayer Mod 0.23.0, release <commit>-<gate>". The GitHub release is made by hand with `gh release create v0.23.0
X4-Online-0.23.0-windows.msi --target <the full commit hash on main> --title "Silver's Multiplayer Mod 0.23.0"` and the release notes, or
published from the release workflow's draft.
Every installer of the mod has the same upgrade code and an Upgrade row without an upper version, so a new one removes
whatever version of the mod is installed first (also one with an older build-time version such as 26.11.x), for the current
user and without administrator rights. A release's id (`release.json`: commit and gate DLL) still decides who can play
together; the number is for people.

### Release notes (package 5, 23 Nov)

What the release build does, and what the other packages need to know about it.

- **The kit** (`tools/make_release_kit.py`): `repo/` is `git archive HEAD` of the checkout; `steam-menu/` is written
  by the exported checkout's own `steamplay.write_menu` (a child Python on `repo/src`), so the whole kit is the
  commit's. `release.json` is the contract's; `kit-manifest.json` (schema `x4-online-release-kit-v1`) adds the
  file hashes, `master` and `python_embed_sha256`. `VERIFY.cmd` (`make_release_kit.py --verify`) ignores what a PC
  makes while playing: `repo/.local/`, the sessions it made or joined in `sessions/` (not the kit's ready-made ones),
  `__pycache__/`, and a `master.json` put beside a kit built without one.
- **Nothing private:** the builder refuses (and removes) a kit with any file under `.local`, `.git`, `.venv`,
  `.claude`, `__pycache__`, `overlay(s)`, `snapshot(s)`, `save(s)`, `sessions`, `runs` or `logs`; named
  `server.json`, `session.json`, `.env`, credentials, SSH keys or `X4.exe`; ending `.key`, `.pem`, `.pfx`, `.p12`,
  `.ppk`, `.log`, `.xml.gz`, `.x4join`, `.sav`, `.dmp`; an X4 catalog (`01.cat`, `ext_01.dat`); a PEM private key;
  or a JSON file whose `key`, `secret`, `token`, `ticket`, `password`, `relay_seed` or `master` is long hex (and the
  wire crypto key format). The installer checks a release kit against its manifest and these rules again. The one
  exception is a ready-made session (`make_release_kit.shipped_session_reason`): under `sessions/host-*/` only its
  files and its overlay's data and code files, no private folder, no secret, and no text (the save read unpacked) that
  names a drive, a share or a home folder. The overlay's copies of the kit's own Lua (checked to be the bytes of
  `repo/tools/dev`) are not read for paths: the probe names pipes (`\\.\pipe\`) and the Linux port's folders.
- **The installer:** a release kit becomes "Silver's Multiplayer Mod" (its folder keeps the name `%LOCALAPPDATA%\X4 Online`; Start menu "Silver's Multiplayer Mod"
  and "Silver's Multiplayer Mod (play)" (both `helper.pyw --play`: X4 in its multiplayer profile on the Multiplayer page, the helper
  started first when none runs; until 0.29.9 the first one was the helper alone, so a click on it did nothing) and "Silver's Multiplayer Mod (second window)", Run value `X4Online`, upgrade code
  `{8D3B6E2A-41C7-4F95-A0E8-6B19C2D74F31}`): a new
  release replaces an older one, never a playtest kit. Its version is `release.json`'s `built` (year, month, minute
  of the month, as playtest installers). It needs the bundled Python (`--python-embed`). Playtest kits keep "X4
  Multiplayer Playtest" and their installers' tables unchanged.
- **CI pins:** Zig as `ci.yml`; python.org's embeddable package 3.12.10 (`python-3.12.10-embed-amd64.zip`, SHA-256
  `4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3`, as python.org's SBOM for the file gives it).
  3.12.10 is the last 3.12 release with Windows binaries; a later embeddable Python means a newer minor version
  (and `python313._pth`), which `add_python` handles, while the MSI tool itself stays on 3.12 (`msilib`).
- **The wire crypto DLL** is not in a CI kit: the launcher never starts the relay with `--wire-crypto` (and the
  drop-in path `--join` excludes it). `--crypto-dll` puts it at `native/x4mp_wire_crypto.dll`; a relay started from
  a kit would then need `--wire-crypto-lib` or `X4MP_WIRE_CRYPTO_LIB`, since its default is the build folder.
- **For package 3 (`steamplay.py`, `lobby.py`):**
  - `helper.pyw` calls `steamplay.main(KIT, None)` and `second.pyw` `steamplay.second(KIT, None)`: `None` for the
    snapshot means a release kit (it has `release.json`, `native/x4lan_gate_64.dll`, `master.json` or none, and no
    `overlay/`, `snapshot/` or `server.json`). Today's `Helper` reads `overlay/play-recipe.json` and `server.json`,
    so it cannot run a release kit yet; that is package 3's to add.
  - `steamplay.TITLE` names the Start menu entry the helper restarts itself through under the redirection guard
    (`X4 Multiplayer Playtest.lnk`); a release's entry is `Silver's Multiplayer Mod.lnk`.
- **For packages 3 and 4, the menu config:** `write_menu` writes `MENU_CONFIG`, `lobby = {pipe = 'x4mp-playtest',
  server = true}`, into every kit. `server = true` makes the page the playtest server's Join-only page; a release
  needs the netplay rows (Host, Join with a code, Public games, LAN). Asked for: a release variant of the menu, for
  example `write_menu(folder, lobby_lua, release=True)` writing `lobby = {pipe = 'x4online', netplay = true}` (no
  `server`) with its own menu ID (`x4online_menu`) and pipe. Until then a playtest install and an install of the mod
  on one PC share one pipe (the second helper ends at once) and one extension folder (removing either installer
  takes the menu out of X4). The change in the release build is one call: `MENU_SCRIPT` in `make_release_kit.py`.
- **On GitHub:** only the repository variable `X4MP_MASTER` (a URL, optional). No secrets; the release workflow's
  draft job alone uses the run's own token with `contents: write`.

## Ports

| Port | Who | What |
|---|---|---|
| UDP 47000, TCP 47001 | host PC (LAN lobby, direct mode) | relay, lobby (as today) |
| TCP 47100 | master | HTTP API and lobby view |
| UDP 47101 | master | echo |
| UDP 47102 | LAN | discovery broadcast |
| UDP/TCP 47200-47263 | master | relays of `relay`-mode games (and their join files, TCP) |

## Python interfaces between the packages

`src/lockstep/launcher/masterclient.py` (package 2; used by 3):

```python
class MasterError(Exception): code: str; why: str; status: int     # the server's error, or 'unreachable'
class MasterClient:
    def __init__(self, base_url: str, timeout: float = 10): ...   # base_url 'http://host:47100'
    def health(self) -> dict
    def create_game(self, name, public, release, players_max, session_sha256, open_slots=(), want='auto', direct=None, lan=None) -> dict   # game_id, code, secret, host_ticket, slot
    def upload(self, game_id, secret, name, path) -> dict
    def games(self, release) -> list[dict]
    def code(self, code) -> dict
    def join(self, game_id, release, code=None) -> dict                 # ticket, slot, files
    def download(self, game_id, ticket, name, dest, sha256, size, progress=None) -> Path   # resumes with Range, checks sha-256
    def lobby(self, game_id, ticket, since=0, wait=25) -> dict
    def ready(self, game_id, ticket) -> dict
    def start(self, game_id, secret) -> dict
    def heartbeat(self, game_id, auth, tick=0, state='lobby') -> dict
    def leave(self, game_id, ticket) -> dict
    def delete(self, game_id, secret) -> dict
    def probe(self, udp_port, tcp_port, nonce) -> dict
def master_url(kit_dir=None, env=os.environ) -> str | None   # X4MP_MASTER, else master.json beside the kit, else None
```

`src/lockstep/launcher/nat.py` (package 2):

```python
class Mapping: method: str; external_ip: str | None; udp_port: int; tcp_port: int; lease: int
    def renew(self) -> bool; def release(self) -> None
def map_ports(udp_port, tcp_port, lease=3600, timeout=3.0, log=None) -> Mapping | None   # PCP, NAT-PMP, UPnP IGD in turn
def keep_mapped(mapping, stop: threading.Event) -> threading.Thread   # renews at half the lease until stop
def public_endpoint(host, echo_port=47101, timeout=2.0) -> tuple[str, int, float] | None   # ip, port, rtt_ms
def reachable(client, udp_port, tcp_port, timeout=4.0) -> dict      # {tcp: bool, udp: bool, ip: str}
def normalize_code(text) -> str | None                              # 'K7QX-3FNA' or None
```

`src/lockstep/launcher/landisco.py` and `src/lockstep/launcher/netifs.py` (package 2):

```python
class Announcer:   # threading; broadcast every 2 s until stop()
    def __init__(self, release, code, name, tcp_port, players, players_max, port=47102): ...
    def update(self, players=None, code=None): ...; def start(self): ...; def stop(self): ...
def scan(seconds=2.5, port=47102) -> list[dict]   # {ip (the sender), candidates, release, code, name, tcp_port, players, players_max}
# netifs.py
def addresses() -> list[dict]                       # {ip, netmask, broadcast, name}, up IPv4 interfaces, no loopback/169.254
def best_for(peer_ip, candidates) -> list[str]      # candidates ordered: the peer's own subnet first
```

`src/lockstep/master/` (package 1): `server.run(options, log=print)` and `server.MasterOptions` (bind, http_port,
echo_port, relay_ports, data, limits); `x4ls master` in `src/lockstep/launcher/__main__.py` calls it (package 1 adds
that subcommand; package 3 adds its own subcommands and must not remove it).

## Work packages

1. **Master** (`src/lockstep/master/`, `x4ls master`, `tools/deploy_master_server.py`, tests): the API, codes,
   registry, files, lobby/long poll, start, relay pool, echo, probe, the HTML view, limits. Reuses `serve.py`'s
   pieces (relay start, join files) where it can.
2. **NAT and networking client** (`src/lockstep/launcher/nat.py`, `src/lockstep/launcher/masterclient.py`,
   LAN discovery in `src/lockstep/launcher/landisco.py`, tests with `tools/dev/nat_fake_gateway.py`).
3. **Launcher flow** (`lobby.py`, `steamplay.py`, `__main__.py`): host (session cache, upload, port mapping, direct
   relay), join (code, browse, LAN), download, local overlay build, ready/start, the state table and the requests
   above, heartbeats, the in-session state.
4. **Pages** (`tools/dev/native_gate_lobby.lua`, the probe's `mp_menu`): the rows for the state above, a text box for
   the code (X4's options menu has edit boxes, `createEditBox`), the public list, Copy, Start, Leave; working with X4's
   stock options menu and with kuertee's UI extensions (which replace `ego_gameoptions/gameoptions`), protected UI
   mode on or off.
5. **Release build** (`tools/make_release_kit.py`, `.github/workflows/release.yml`, tests): built 23 Nov, see
   "Release notes".

## Launcher notes (package 3)

Where the flow lives: `netplay.py` (requests, the state table, the `Flow` and its one job at a time, the browse job),
`nethost.py` (HOST), `netjoin.py` (the joins), `netlan.py` (the host's TCP lobby: LAN admissions, check-ins, ready,
start; the learned allow list), `netfiles.py` (a LAN host's session files), `netkit.py` (kits, releases, sessions,
the recipe checks, the local overlay build), `netlobby.py` (x4ls lobby's backend: its X4, the pump between page and
flow, the session start), `netcli.py` (`x4ls host`, `x4ls games`, the netplay options of `x4ls join` and `lobby`),
`steamplay.py` (`NetHelper` for a release kit). Package 2's modules are imported when first used
(`netplay.Network`); without them there is no master and the flow keeps to the LAN.

Backends:
- `x4ls lobby` for a kit with a server (`--server-file`) is `lobby.lobby_run` exactly as before. Every other kit
  (release kit, playtest kit without a server, this checkout) runs netplay (`netlobby.run`), and its lobby config
  carries `lobby.netplay = true` (package 4's page keys its rows on it).
- The Steam helper of a playtest kit is unchanged (pipes `state`, `join`, `join<k>`, `stop`). A release kit
  (`release.json`) gets `NetHelper` under its own identity (`steamplay.RELEASE`: menu id `x4online_menu`, pipe prefix
  `x4online`, title "Silver's Multiplayer Mod", Start-menu entry `Silver's Multiplayer Mod.lnk` for the redirection-guard restart; the menu's config
  `X4LAN_CONFIG = {enabled = false, lobby = {pipe = 'x4online', netplay = true}}`). `tools/make_release_kit.py` writes
  the menu with `steamplay.write_menu(folder, lobby_lua, release=True)` (or `identity=steamplay.RELEASE`; its
  `MENU_SCRIPT` today passes neither and so writes the playtest menu); its helper.pyw calls
  `steamplay.main(KIT, None)` and second.pyw `steamplay.second(KIT, None)`. `remove_menu(install, identity)` removes
  only that identity's folder.
- The release helper lists games itself (BROWSE in the Steam-started X4). HOST and the joins are handed over, once
  readied (`backend.handover_job`, 25 Nov): `steamplay.HostHandOver` finds the session in the kit
  (`netkit.cached_session`) or makes it beside the Steam-started X4, whose page shows `preparing` with the time and
  the progress; `steamplay.JoinHandOver` joins at the master (or the LAN host), downloads and checks the session,
  builds the overlay, and gives the slot back. A join that cannot work (a bad code, another release, other DLCs, no
  master for a code) is said on that page and X4 stays. Then the helper says `restart` (with `quit_after`, the seconds
  the page shows why), the page quits X4, and the helper runs `x4ls lobby --kit KIT --request <text> --show
  --close-when-over --state-mirror repo/.local/helper-state.lua`, whose job finds everything in place (no capture, no
  download, no build) and starts X4 with the session. With `--show` the page opens by itself once (every lobby
  start, also a story session's restart for its load order): at the first poll that finds X4's options menu, and on
  `session` too, before the session's config replaces the page's, so an X4 whose first state read is already
  `session` shows the join's state until the load instead of X4's main menu (3 Dec). The session's config is written
  only once the lane's X4 log has the page's first row (`LOBBY READY`, or `LOBBY SESSION_FILES` when that UI state
  already had the session's), at most until 5 s before the load second (`netlobby.wait_for_page`): live 3 Dec a
  joiner's X4, started again with the session's overlay, logged `Entering startmenu`, the start came a second later,
  and X4's first UI state read the session's config: no page, X4's main menu until the load. A join is resolved in
  the helper (JOIN reads the clipboard
  there, JOINLAN becomes the row's code or its addresses as `JOINCODE|ip:port,ip:port`), since the lobby process has
  neither. While that game runs the helper answers `state` with the mirrored state and ignores requests. Every answer
  has the next stamp of the helper's own count when the state changed (it was the larger of the helper's and the
  flow's counts: after a game the flow's next states came with a stamp the page had, and the page kept what it showed).

Steam-path transport (coordinator's decision, replacing `req-<hex>`): `<prefix>-tbegin` clears the buffer, one
`<prefix>-t0` .. `-tf` per hex digit of the request's UTF-8 bytes, `<prefix>-tend` decodes and runs it; every open is
answered with the state. Begin and end are `tbegin`/`tend`, not `tb`/`te` (the digits b and e; pipe names do not tell
case apart). At most 400 hex digits (200 bytes); a `tend` without `tbegin`, an odd or non-UTF-8 buffer and an overlong one
are ignored with one log line each. Every name has two serving threads, and each creates its next instance before it
answers, so a run of one digit always finds a listening instance. `join` and `join<k>` keep their names.

What helper.log shows (#130, after a player's HOST on 0.22.0 left the Steam-started page waiting with nothing logged):
the page's first open (`X4's Multiplayer page reached the helper`), every request as it was parsed (`netplay: request
HOST players=.. drop-in=.. public=.. start=.. company=.. name=..`: only what the page sent), every step of HostHandOver
and JoinHandOver (`netplay: HostHandOver: looking for a ready-made session ...`) and the step a failure happened at; a
request whose next digit or end does not come within 5 s (`stopped after N digits (begins 'HOST')`, the typed fields
left out), digits without a begin, and a begin that cuts off the request before it. A failure inside an answer is
logged with its traceback and answered with an empty chunk (the page then says the helper did not confirm it); it used
to end the thread serving that name without a row anywhere, and two such opens took the name away for good. A
hand-over step without progress (a step, a new state or a progress fraction) for 5 minutes (`netplay.STALL_S`) ends the
job: the page shows `Stopped waiting: <step> made no progress for 5 minutes.`, what to try and the log, and
is the player's again (Try again starts anew). FIREWALL (Windows' elevation prompt) runs beside the pipe that asked,
so the page's frame no longer waits behind that prompt. The list of running X4s for the instance mutex has 60 s.

Phases the launcher writes: `idle`, `browsing`, `preparing` (the host's session made or found, the joiner's download and
overlay build, X4 starting again with the session), `hosting`, `joining`, `waiting` (the joiner is ready), `loading`
(the start is known; the session's config is not written yet), `session` (the config is written: the page runs it on
this phase, as before), `restart` (the Steam helper), `error` (lines say why; Cancel goes back). A kit with a server
keeps its own `starting`, `joined` and `playing`. Fields: `lines`, `code` (the join code; a LAN game's long invite code,
also as `invite` for the older page), `public`, `host`, `can_start`, `network` {mode, mapping, public_ip_known,
ping_ms}, `p2p_paths` [{pair '2-3', way 'direct' | 'via host'}] (the host's in-game page of a peer-to-peer game,
X4LS_P2P: its relay's NATIVE_GATE P2P row, netplay.p2p_paths; the host's own pairs left out), `players` [{slot, ready, host}], `games` (at most 20: id, name, players, max, state, compatible, mode), `lan`
(at most 10: index, name, players, max, compatible), `progress` {what = session|download|overlay, done (a number)},
`slot`, `arm_at`. The state keeps being written during the session (players, code, network), and the pump reads the
page's COPY and LEAVE from the log then.

Decisions where the contract left room:
- **What forces X4 to start again, and what does not (25 Nov).** What X4 reads only at its own start must be the
  session's: the `-seed:` on the command line (the save's seed; JobDB seeds job generators from it at the load) and
  the extension's start-time files (`netlobby.start_parts`: everything of the overlay but `ui/`, `native/` and the
  launcher's JSON files; that is md/, aiscripts/, libraries/, a story's patches of stock extensions, plot copies).
  Everything else is read when the session starts: the page runs the overlay's ui files (loadfile) and the new
  config.lua at `session`, the probe loads the gate DLL (`package.loadlib`) and the staged save (`LoadGame
  save_009`). Sessions of one release have equal start parts (25 Nov: the 2-, 3- and 4-player overlays of 4fdb7772
  differ only in play-recipe.json, player-identity-plan.json, session.json and ui/config.lua.append), and every session
  x4ls new-session makes has the seed 276944566. So an X4 that runs one session's overlay in lobby form takes another
  of the same release in place (`LobbyGame.take`: the runtime files copied in, the lobby config's file list, the save
  staged): no restart. `Form.same`, `extension.verify_overlay` and `Form(overlay, snapshot, players)` stay as they
  were; `install_session` asks `take` before `start`. Only the page alone (it has none of a session's start-time
  files), another seed, other start-time files (another release; a drop-in session's join overlays) or a file X4
  holds open start X4 again. The lobby's X4 therefore waits with a kept host session of the kit in lobby form when the
  kit has one (`LobbyBackend.default_form`), else the page alone.
- **The first start goes straight into the game.** A first request that hosts or joins (the Steam helper's hand-over,
  `x4ls host`, `x4ls join`) starts no X4 before its job installs the session; when the job fails before that, the
  page is started to say why. A host whose kit has no session for that many players makes it beside the X4 that is
  open (the page; the capture is a second X4, `X4LS_BESIDE=1`, without the focus) when this PC has
  `netkit.BESIDE_FREE_GIB` (6) GB of memory free, else (or when the capture beside failed) with that X4 closed, the
  page saying so first; with no X4 open yet the session is made before X4 starts. A joiner marks itself ready at the
  master (or the LAN host) only after its X4 runs the session (a ready player may be started at once, and the load is
  20 to 30 s later). The page never sends READY; the request is accepted and resent.
- **START waits for every slot of the common load.** A session of N players needs N clients at the common load (the
  relay's barrier and the overlay are made for N), so the host starts the game at the master once every slot is taken
  and ready (START before that only says so). Fewer players: host a game for fewer, or with drop-in slots (the next
  section): those are not part of the common load, and a host with drop-in slots alone starts at once.
- **Host sessions:** `x4ls new-session --base-start x4ep1_gamestart_discover --players N --mode coop --gate-dll
  <kit's native DLL>` (every slot starts with the session's start; `x4ls lobby --base-start/--mode` change it), kept in
  the kit's `sessions/host-<start>-<N>p-<mode>-<8 hex of the DLL's sha-256>`; a playtest kit and a checkout keep
  sessions in `repo/.local/netplay/sessions` (a playtest kit's folder is checked against its manifest).
- **Uploads carry no paths:** `session.json` and the recipe's `session` name the save by its file name only
  (`snapshot.path` is the host's absolute path in a registered session).
- **The joiner's checks:** each file's sha-256 against the join answer, the save against the recipe's
  `snapshot_sha` and `session.json`, the recipe's `gate_dll_sha` against this kit's DLL (another release is refused
  with a clear line), and the recipe as data only: every `--set` item must be `native_gate_<key>=` a number,
  true/false, a quoted word or a table of those (two levels); `lua_block` names only. The overlay is built with this
  checkout's `tools/build_play_overlay.py`, this kit's DLL and probe, once per session and recipe
  (`sessions/joined-<16 hex save>-<12 hex recipe>`). Values from `session.json` reach the config through the builders'
  own literal checks (`native_gate_player_identity.lua_literal` allows identifiers only); the integrator should review
  that path once more.
- **Releases of kits without release.json:** a playtest kit is `kit-<24 hex of its overlay and snapshot>` (two copies
  of one kit match), a checkout `dev-<12 hex of its gate DLL's sha-256>`.
- **Direct mode check-in:** after the start the joiner connects to the host's lobby and sends `{'checkin': game_id,
  'slot': K}`; the host checks the slot against the master's lobby and adds the connection's source address to the
  relay's `--allow-file`. The host's TCP port is the `lan` answer's `tcp_port`, else the relay's port + 1 (the host
  registers `tcp_port = udp_port + 1`). Order: the `lan` candidates (`netifs.best_for(<this PC's primary address>,
  candidates)`: this PC's subnet first), the rest, then the host's public address (`start.relay.host`). The address
  that took the check-in is the relay host in the config. If none answers the join fails with a line; it does not
  fall back to a relay (the master chose direct for the game).
- **The host's relay** binds 0.0.0.0 (`--bind 0.0.0.0 --allow-from 127.0.0.1,<sources seen> --allow-file`); its own X4
  sends to 127.0.0.1. `--bind` of x4ls lobby only names the address put into invite codes.
- **LAN games (no master):** the host's lobby takes `{'join': 1, 'release', 'kit', 'token'}` and answers `{ok, slot,
  clients, token, kit, files, file_port}`; the joiner says `{'ready': true}` after its build; the start is `{'start':
  {host, port, arm_at, slot, token}}`. A private game needs the invite code's token; a public one takes anyone of the
  same release and is announced on the LAN with code `-` (private games are not announced). An older launcher's
  hello `{'token', 'kit'}` is a same-kit join, ready at once. A master game's host refuses LAN joins with its `code`, and
  the joiner then joins by that code. The session files come from `netfiles.py` (TCP at the relay's port number, one
  HMAC'd request per connection, resumable, only the three names, only to admitted addresses); it is kept apart from
  `joinfiles.py`, which another session is changing.
- **Join texts:** a join code (`nat.normalize_code`), a long invite code, or addresses separated by `,` or `;`
  (`host`, `host:port`; the port is the host's TCP lobby, default 47001; host names are resolved to IPv4 for the
  gate). Code-shaped text the alphabet refuses is reported as a mistyped code.
- **Master client use:** URLs go to `MasterClient` as given (`X4MP_MASTER`, `master.json`, or `--master URL`); the
  ping and public endpoint come from `nat.public_endpoint(*MasterClient.echo_address())`. `download`'s progress
  callback accepts `(done, total)`, `(name, done, total)` or a fraction. A join answer that lists fewer than the three
  files (a joiner right after the host registered) is left and joined again, up to five times.

### A friend who joins a running game (0.29.6): everybody loads
On the screen this is a **Hotjoin** (the owner, 2 January 2027): "Hotjoin: NAME is joining, the game reloads for everybody." in the
chat, on the page and in the loading window, and "Hotjoin: you come in when the others have loaded." for who joins. A **Resync** is
the same common load for another reason: the game is out of sync, or the host asks for one. The code keeps its old names.

A friend who comes while the game runs does not go into it alone. He stands in a waiting room at the lobby server under
the game's own code (`waitroom.py`; without the server his launcher asks the host's lobby again until it is his turn,
`netlan.GameHost`), and the game is saved once and loaded again by everybody with him in it: the Resync's road, one player
more. X4 is restarted on no PC. The host's "Let them in now" goes at once. With a join code it goes by itself, in a public
game the host lets each newcomer in by a click. The game is saved 15 s after the first friend is ready (`letin.SAY_S`): so
long its players read the line in the chat. While nobody is in the game but a headless server, 3 s are enough
(`letin.Door.empty`).

The next friend comes in the same way once that load held (its first 600 steps were equal, `resynchold.py`) and his 15 s are
over, whether it was for friends or the host's own Resync. So that nobody loads without end (`letin.Door`):
- A load that did not hold is followed by five minutes without another one by itself.
- Somebody new, who has no place in this game, comes in after the 15 seconds as well. But a server of the public list takes
  strangers in by itself: from the third load for somebody new within 15 minutes on, whatever the names, five minutes lie between two
  of them. In a game with a join code alone they were invited: three loads for new friends within ten minutes, then not before the
  first is ten minutes ago.
- Who has a place comes back at once. Only if the last load was for him and he was never seen in the game behind it (his X4 may
  not get into it), he waits five minutes too. The same friend makes everybody load three times within 20 minutes without a wait, and from then on five
  minutes behind the last time; others with a place still come in at once.
- At a headless server with nobody in it there is nobody to protect but its own X4, which grows with each load: three in ten
  minutes, for all who are new together and for each of the others.
- Who waits holds nobody up: with any load there is meanwhile he comes in. What the host pressed or clicked does not count. The
  list is kept over the rounds, and in a server's record (`let_in`: when, by itself or not, for whom, who got in).
- In a public game of a person each newcomer waits for the host's click, however long ago he was there.

A friend who played in this game before gets his own place back. The host knows him by the key of his name: from the save and
the older ones, and from the rounds before (`nethost.names_held`), for a save names only who was there in its own session,
and a server may have played on alone since. A friend the host does not know gets a place nobody has played in. When he did
play here all the same, his own launcher knows it by its saves and takes his old place back in the next round's lobby. The
host then waits for him there and for nobody in the other place, which stays parked (`nethost.friends_at_home`). He is known
by the key of his name, never by how many are there: a friend who is still on his way is waited for as before.

The other way, in which only the friend loads while the others play on (the next sections), is **not offered until 0.30**
(owner, 28 Dec): `joinchoice.FAST_OFFERED = False` is the one switch.
- The page's state holds no `join_way`, so the page draws no choice and none of its texts promises that others play on.
- A "fast" kept from an older version counts as the common load, wherever it was kept: `player.json`, the information a
  round leaves for the next one, a game that began that way. `JOINWAY|fast` from a page is refused with a log line.
- No game opens a place for a late join: the Host form's drop-in places, `x4ls host --drop-in N` and Continue with more
  players give places that wait for the next common load.
- Every Resync is everybody's. The quick one, which sent one player alone back into the running game, takes such an open
  place, so there is none (`netlobby.rejoin_watch`).
- `X4MP_JOIN_WAY=safe|second|fast`, set by hand on the host's PC, is for test games alone. `x4ls server` sets nothing:
  every friend of a server comes in by the common load, and with nobody at the server it goes by itself.

### Drop-in games

**Off in 0.27.0: lobby joins only** (owner, 17 Dec). Every player joins in the lobby before the host starts. One default,
`netplay.DROP_IN_JOINS = False` (or `X4MP_DROP_IN=1` on one PC for test rigs), turns every path below off without
removing it: the page offers no drop-in slots (the launcher's state field `drop_in` is absent, the page's
`lobby.drop_in` false) and lists a running game as "already started"; a `HOST|p|N+M|` with M > 0 or a `CONTINUE` with
`open=` fails at once ("Drop-in slots are off in this version: every player joins in the lobby before the host
starts."); a join at a running game (the master's 409 `started`, a LAN host's "the game runs and ...") shows the joiner
one line: "This game has already started. In this version players join in the lobby before the host starts." Nothing
happens on the host. The host's Resync is no drop-in: its next round (`config.rejoin`) is never refused, and a player who
dropped comes back through it. `DROP_IN_JOINS = True` turns it all on again.

A game hosted with drop-in slots (`HOST|p|N+M|name`, `x4ls host --players N --drop-in M`) is a session of N + M players
whose last M slots are open (`x4ls new-session --open N+1,...`; the session is kept under its own key,
`host-<start>-<N+M>p-open<slots>-<mode>-<dll>`). Every open slot starts with the session's own start, at the host's
place (no far starts). The common load is slots 1..N; the master starts the game once they are ready (a host alone:
at once), and the open slots are joined while it runs.
- **Where it runs.** With the master, by default its relay: the host registers `want: "relay"` and opens no ports (no
  mapping, no probe); the master's relay runs the session with the drop-in arguments, keeps the join files and serves
  them to the joiner on its port (TCP, the pool's ports are open for it). Without the master (LAN, invite code), and with
  it in direct mode when asked, the host's own relay: see "Drop-in games without the server" below (11 Dec).
- **Which package:** every present slot saves at T and the relay writes a `saved slot=S ... package=<sha>` row per saver
  (the packages differ in their bytes, they agree in their client-independent content), then `ready saver=S
  package=<sha>`: the package the joiner is told of (NGJOINSTATE). The master, serve and a LAN host act on the ready
  row only (`hotjoin.ReadyJoins`); 0.26.5's master took the last `saved` row, the slower saver's, and the joiner
  refused that package.
- **A joiner that gives up** after the save (its files refused or not fetched, its overlay not built) sends
  `NGJOINCANCEL|1|<token>|<slot>|<nonce>` (`hotjoin.give_up`): the relay fails the join (`joiner_lost:cancelled`) at
  once and its ABORT ends the join's holds on every client at the same tick (the ID recycling rounds); without it
  the relay waits its joiner timeout (900 s) and the rounds stay held until then or 18,000 steps after T.
- **The saver** (netdropin.JoinSender, in the host's job and in every common-load joiner's): the relay asks a player of
  the common load to save; the master lists the join in that player's lobby answers (`send_join`); the launcher waits
  for `save/mpjoin/j<T>.x4join` and `j<T>.xml.gz` in its X4's profile, gzips the package (`joinfiles.gzip_file`, level
  1: a 192 MB package is about 30 MB) and uploads `j<T>.x4join.gz`, then the save. A master that refuses the compressed
  copy gets the raw package. The join saves are deleted from the profile when the session ends.
- **The master** unpacks `j<T>.x4join.gz` beside it (at most 512 MiB, counted against the data budget like an upload),
  checks the unpacked bytes against the package hash the relay announced (400 `bad_gzip`, `bad_sha256`, 409
  `not_asked`), offers the compressed copy at once (the joiner's `joinfiles.fetch_package` takes it first and checks the
  unpacked bytes itself), and once the save is there too, the raw package and the save (serve's DropIn checks).
- **Slots:** after the start only open slots are given. A drop-in player who leaves (or sends nothing for 90 s) before
  the relay took its slot (no `NATIVE_GATE JOIN slot=K` row other than `failed`) frees the slot for the next one; a slot
  the relay took is gone with its player.
- **The joiner:** the master's join gives an open slot; the session files are downloaded and the overlay built as for
  any join (the recipe keeps `--open`). Its X4 is not started with the session: the job hands the backend a start with
  `late` set, the lane's X4 closes, and `hotjoin.hot_join` plays the slot against the master's relay (its early start at
  its defaults since fast-join 113dae38: X4 boots first, the save is asked once it waits in its start menu, and files
  that come late only keep it waiting there, no restart; lane and profile `c<slot>`, the join files from the relay's
  port, waiting up to 780 s for them as `x4ls join --server-file` does). A joiner of an open slot before the start
  waits for the start, then joins the same way.
- **The lists:** the public list's games carry `open` (free drop-in slots of a running game); the page shows a running
  game as `running, 1 drop-in` and joinable, or `(no drop-in slot free)`.

Command lines (all `x4ls lobby` with the first request made): `x4ls host --players N [--drop-in M] [--name NAME] [--public]`, `x4ls
join --code CODE | --address HOST[:PORT][,...] | --game-id ID`, `x4ls games [--lan] [--json]` (no X4), and `x4ls lobby
[--kit DIR] [--master URL | --no-master] [--request TEXT] [--state-mirror FILE] [--base-start S] [--mode M]`.

Open: the in-session page for a drop-in joiner (its X4 is hot_join's, without the netplay page's state); a Ready button
(`can_ready`); the in-session page's requests from a Steam-started X4 while the game runs (ignored); the host's LEAVE
keeps its relay running for the others until the session ends.

### Drop-in games without the server (11 Dec, dropin-3)

A LAN or invite-code game with drop-in slots runs on the host's own relay; a master game does too in direct mode, by
default since 27 Dec for every host the master's probe reaches (`X4MP_DROPIN_DIRECT=0`: on the master's relay, as before;
a host it does not reach plays there in any case). Until then Start alone put a new game's empty places on the host's
relay and the next round after a Resync on the master's, where a friend could not join any more. Nothing new is needed
of the master.
- **The host's relay** (`netlobby.start_relay`) runs the join path for the open slots: `--join --absent K --join-savers
  <host slot>` (the host's PC saves every join), `--control-file` as every relay. The common load is the other slots;
  remote players of the common load are not savers (their files would not be on this PC).
- **Join files** (`nethost.serve_drop_ins`): `hotjoin.HostJoins` offers a join's package (compressed first) and save once
  the relay's ready row names them, and they are served through the host's TCP lobby port (relay port + 1): the port a
  host on the internet maps beside the relay's UDP port. `netlan.GameHost` hands a connection whose first bytes are
  `X4JF` (`joinfiles.py`, looked at with MSG_PEEK) to a `joinfiles.FileService` without a listener of its own; a lobby
  message is read as before. Same allow list as the relay (admitted and checked-in addresses), the session token's MAC,
  the session record (`session.json`: window, clients, tick rate) for the joiner's window.
- **Slots** (`netlan.GameHost`): before the start the common load's slots are given first, then the drop-in slots; Start
  needs the common load only. Once the game runs only drop-in slots are given; a ready drop-in player gets a late start
  `{'start': {host, port, arm_at, slot, token, late: true, files_port}}`. A drop-in slot is held from its late start (for
  960 s, the relay's joiner timeout, unless the relay takes it) and for good once the relay's rows say it took it; a
  `failed` row frees it. A full running game answers `the game runs and has no drop-in slot free`.
- **The joiner**: a LAN joiner of a drop-in slot builds the overlay but starts no X4 with the session; its late start
  goes to `hotjoin.hot_join` against the host's relay (the address it reached the lobby at), its join files from
  `files_port` (`HotJoinOptions.files`). A direct game's late joiner checks in at the host's lobby (its address is then
  allowed) and fetches from the same lobby port.
- **Resync, restart, saves**: as for the master's drop-in games (below), through the host's own relay's control file;
  the next round is hosted on the LAN again with the same invite token and the game's shape.
- **The window**: protocol 4, the overlay's fixed window (k=1 by default), as every drop-in game (NOTES: protocol 5).

### Resync, restart and saves in drop-in games (10 Dec, dropin-2)

A game with drop-in slots saves (periodic, person, milestone and the desync save) and is resynced and restarted like any
other: the host's `/resync` reaches its relay (the master's: `resync W` in the relay folder's control file, taken by the
drop-in relay since master fb427cb48; the host's own: its control file), the relay ends a resync once the playing clients
left (`RESYNC_END ... why=left`), and the next round continues the save in the game's own shape (`CONTINUE ...|players=N|
open=K`): a drop-in slot nobody joined is open again (`fresh`: its ship kept, its kit and story at its handover), one a
player dropped into is that player's ordinary slot. A master before 11 Dec does not pass the word on to a drop-in game's
players: the host's launcher waits for its own client to echo it (15 s) and then says once that the server is older.
Released 0.26.5 clients refuse a resync in a drop-in game before it reaches the master.

### Relay only (10 Dec, dropin-2)

`x4ls lobby/host --relay-only` or `X4MP_RELAY_ONLY=1` (`netplay.relay_only`): a master game maps no port on the router
(no NAT-PMP, PCP or UPnP), runs no reachability probe and asks for `want: "relay"`; the host's page says "Through the
master server's relay (relay only: no port mapping on the router)". It wins over `--drop-in-direct`.

### Continued by fewer players (11 Dec, dropin-3)

Any slot 2..N of a continued game may be a drop-in place, a returning player's too: `CONTINUE ...|open=K` (`x4ls host
--continue ID --open K`, `x4ls continue --open K`), with or without new players. That player is absent at the start and
hot-joins later; its ship is the save's and its saved state (inventory, blueprints, research, active missions: the
continue block's slots) is given back at its handover, as for every open slot. Slot 1 never (X4's own player). Only the
host's own CONTINUE opens returning slots (`nethost.continue_plan(returning=True)`); the round after a restart keeps the
game's shape. Start waits for the returning players of the start only. The slot list says "Ben's player · joins while
the game runs"; the game list says who is here and the slots left ("2 here · 1 left", "3 here · running · 1 left") with
the cap in the tip.

### Headless server (`x4ls server`, 5 Dec)

`x4ls server --slots N [--draw K] [--ping-target MS] [--name NAME] [--public]` is `x4ls host` unattended for a PC that only
holds the game: its X4 is slot 1, parked (`X4LS_PARKED=1:K`, docs/LAUNCHER.md "A parked host": one step of every K drawn,
default 1, every step: with fewer the server's flight map of a big station can differ from the players'), and slots 2..N are drop-in slots (`HOST|p|1+(N-1)|name`, coop
only: in factions mode slot 1 would hold X4's own player faction). A host with drop-in slots alone starts at once, so the
game runs from the start and players join it while it runs, on the master's relay as every drop-in game.
- **Server slot.** Its session's recipe carries `native_gate_server_slot = 1` (netkit: `X4LS_SERVER_SLOT`, the session kept
  under `host-...-srv1-...`), so every joiner's overlay has the same line; the probe names it (`SERVER_SLOT slot=1`). The
  rules every player agrees on (SETA) are to leave that slot out (the SETA side is its own work).
  A game that did not begin there gets the line when the server hosts it, and a server's save hosted by a player loses it
  (netkit.session_server_slot).
- **Input window.** Drop-in games keep k=1 (above: a measured k=6 parted a joiner at T+1 on 1 Dec), so each tick waits a
  full round trip (about 0.36x at 150 ms). `--ping-target MS` (opt-in) asks the master for its measured drop-in window
  with every relay site's ping raised to MS (`netplay.server_pings`; k=7 at 200 ms): the server alone would measure only
  itself. To be the default once the T+1 join split is fixed.
- **Measured (5 Dec, two desktops, 150 ms):** the parked host's own step was 35.8 ms in a far-apart battle (players 43-44
  ms) and 22.2 ms in quiet space (players 25-26), 1.2-1.7 cores, about 9 GB private: it does not hold a session back.
  Software Vulkan on Windows (Mesa 26.0.8 lavapipe by `VK_ICD_FILENAMES`) ran it in sync; Mesa 26.3.1 crashed X4 at start.
- **It keeps its game** (`src/lockstep/launcher/serverkeep.py`). The game is autosaved every 20 minutes
  (`netkit.SERVER_SAVE_EVERY`; other games with open places have no autosave until a player switches it on). Nothing starts by
  itself with Windows: the server is started by hand and lives as long as its launcher.
  - X4 crashes, its gate stops, or its log stands still for 10 minutes: the launcher starts X4 again from the newest save (the
    host's restart). The lobby server keeps the game's code, the players' launchers hear at once that the game goes on. At most
    three times within 30 minutes. While the lobby server cannot be reached (a router that starts again behind the same power cut)
    no start is counted: the server asks every 30 s and goes on when it answers; `--stop` ends that wait. It waits so before its
    first round too (`--no-master`: a game without the lobby server). A PC that slept
    does not count as an X4 that stood still.
  - The launcher is gone too (a power cut, a restart of Windows): the next `x4ls server` with the same `--lane` goes on from the
    newest save. `.local/server/server-<lane>.json` holds what it needs, also the game's secret at the lobby server: it stays on
    that PC. The code is the same if the server is back within about 150 s (90 s without a sign of life, 60 s kept); after that the
    game has a new code. `--new` begins a new game. A continued game keeps its number of places, whatever `--slots` says.
    Its players' old game never says that it ended, for the relay waits minutes for its host. A player whose X4 has made no step
    for 20 s asks every 15 s whether the code names another game by now, and joins it (`rejoin.Watch.ask_standing`; any host).
  - `x4ls server --stop --lane K`: every PC saves the game at one step, then the server and its X4 end. `--restart`: the same, and
    the game goes on at once. The answer is one line of JSON (`stopped`, `restarts`, `not saved`: the game runs on, `no answer`).
    While a player is on the way in, both wait until that player plays, 10 minutes at most.
    X4 refuses a save during some conversations; ask again then.
    Asked while a restart is under way, which a player can have begun (below): a stop takes that restart's save and the server ends
    behind it, or the next round obeys it when the players know already where the game goes on; `--restart` is the one under way.
    Each command takes only the answer to its own word.
    A stop's end word carries a mark (`rejoin.STOPPED_MARK`): the players' ended page says that the server was stopped and the game
    is saved there (cause `server_stop`), and their launchers look for the game for 20 minutes as behind a host who left.
  - A player of the running game who writes `resync` or `/resync`, alone in a line of the chat, has the server do what `--restart`
    does (`ServerKeep.hear`, from the `CHAT` rows of the server's own X4 log): out of sync at once, in sync once in ten minutes for
    the whole game and not for one who came in less than two minutes ago, never during a Resync or a join or in a round's first 600
    steps, and what is not done stands in the server's log with its reason. Out of sync as well it is done three times within half an
    hour and no more; `--restart` and FRESH START have no such limit. The launcher reads the rows of X4's log from their line's start
    (`rejoin.own_row`). The X4 of a player with 0.29.9.3 or older keeps `/resync` to itself ('Only the host can resync the game'):
    there the word goes without the slash.
  - A join that fails (failedjoin.py): the game of a friend who came into the running game did not match the others', and nobody
    sits here to press Resync. He presses Join once more and stands in the waiting room, everybody reads one chat line and loads
    together ("A friend who joins a running game" says when), and for ten minutes nobody else comes in the fast way. The second
    time within half an hour he is told why and is not taken in for ten minutes; the others play on. The room carries the mark of
    every host's (`waitroom.MARK`): a lookup has no other field for it that an older launcher passes over.
  - Behind each of these the server waits for nobody: every place but its own is open, and a player who was in gets the own ship back.
- **Nothing waits for a hand at a headless server** (1 Jan: a friend came back under another name, his own launcher took his old
  place, and the round waited for the host's Allow for as long as he sat there).
  - In a world with a company for everybody a place belongs to the name its player shows: the save's name for it, or the name he had
    in the lobby the last time (`sat_as`, kept over the rounds and in the server's record). Under any other name nobody gets it: he is
    put into the place of the name he shows, when that one is free (his own launcher takes the one it played last, under whatever
    name), else into the one that was made for him, as a new player, three times at the most, then he has to ask again
    (`HostJob.nobody_allows`; never twice for one answer of the lobby server, nor within ten seconds: it may be older than the move). Who changes his name between two rounds he plays keeps his seat (`resync_back`), unless he came out of
    the waiting room.
  - A friend in the round's lobby who does not get ready goes out when his launcher has said nothing new for five minutes, or after
    ten in all (`HostJob.nobody_waits_for`); his place is kept. His launcher comes back to the waiting room by itself, so he stays
    out for ten minutes, and for thirty when it was not the first time within half an hour (`failedjoin.held_up`): else everybody would
    load for him and stand for him again at once. Whoever is kept out reads one line with the time at which the server lets him in
    again (the room's word `out`, `waitroom.out_for`); the server's log says it once, the others read nothing. One whose X4 does not
    load is dropped by the relay after 14 minutes.
  - The server's own X4 that hangs in its load is started again at once, where a player's window has a button for it.
  - STOP SERVER is heard while a round waits for its players, too; `--restart` waits until the game runs.
- **No port to the outside.** With `X4MP_RELAY_ONLY=1` the server's lobby and its own relay listen on 127.0.0.1
  (`netplay.host_address`). X4's own socket to the lobby server's relay is the library's, as on every player's PC.
- **The server package** (`tools/make_server_package.py`, `tools/server_package/`): a folder for somebody who has never seen
  `x4ls`, made of a release kit. Its library, Release ID and lobby server are the kit's byte for byte, so players with the
  ordinary release join it; the tool refuses when a file differs that every PC must have alike. START SERVER runs
  `x4ls server-start` (`serverstart.py`): a few questions, a look at the PC, the server as a process of its own on lane 7, the
  join code. `server.sh` is the same under Linux, `server-mac.command` in a CrossOver bottle (tried on no Mac yet).
- **No graphics card** (`nocard.py`, `src/native/vk_null`): the package carries a stand-in for `vulkan-1.dll` that draws
  nothing, and for `XINPUT1_3.dll` where Windows has none. The launcher lays them into the server's own view of X4, never into
  X4's folder. `x4ls server --graphics-card` leaves them out.
- **Its PC stays awake** (`src/lockstep/launcher/stayawake.py`). While `x4ls server` runs, Windows is asked not to go to sleep by
  itself (SetThreadExecutionState: the system, not the display). It is a request of the process, no setting, needs no rights and
  is gone with it. A lid, the power button and Sleep in the start menu still work. Linux: `systemd-inhibit --what=idle`, where
  there is a systemd; a desktop that counts the idle time by itself may not listen (not tried). Mac: the launcher is inside Wine,
  where nobody hears the request, so `server-mac.command` runs it under `caffeinate -i` (tried on no Mac).
  `X4MP_SERVER_AWAKE=0` leaves it out; the server's log says in one row which it is.
- **Its disk** (`src/lockstep/launcher/serverfiles.py`). X4's log and the relay's input journal grow by about 2.4 KB a step, some 13
  GB a day at 60 steps a second. The newest three rounds keep theirs (a round ends at each common load), and beside them the
  newest three that went wrong (X4 gone, somebody out of step). A round's log is that round's part, and of the saves a game
  made by itself stay the newest 12, one an hour for a day, one a day for a week and the one it goes on from. A save a
  player asked for stays. The log of a running X4 has no limit: only a `--stop` and a
  new start begin a new one, so plan one a day. Not `--draw 0`: with it X4 writes an error for every particle mesh it cannot
  renew, up to 30 GB a day on a busy save (30 Dec).
- Open: direct mode (the relay and the join files on the server itself), slot reuse after a player leaves (the relay's
  `--rejoin`), a start with nobody signed in to Windows, a server's code that outlives a long power cut.

### The start of a hosted game (26 Nov)

The host chooses the game's start on the Host form (Start); every player of that game starts in it (coop): slot 1 is
the session's base start, and every slot 2..N, drop-in slots too, takes that start's own ship, place, money and kit
beside slot 1's (`x4ls new-session`'s own_starts: `--start K=<start> --omit K=world`). Discover stays the default. A
player who joins a drop-in slot may still choose another start there ("The start", `JOINSTART`); this section is the
game's own start.
- **Which starts** (`src/lockstep/launcher/hoststarts.py`, from the host's game data: its DLCs): a start that can be the
  session base (`native_gate_gamestarts.session_base_refusal`: the player in a ship in open space of the main galaxy)
  and every slot's own start in the ship-only form (`per_player_refusal(world=True)`), and whose session spec can be
  built (a dry `build_spec` for two players). On X4 9.00 with every DLC: The Untested Explorer (Discover), Terran
  Cadet (`terran1`, story), Spear of the Patriarch (`split2`, story) and The Dedicated Warrior (`fight`). Not offered:
  the starts that begin on foot or docked (Young Gun/`tutorial`, `trade`, `intro`, `scientist`, `terran2`, `boron2`,
  `pirate2`, `boso`: the capture needs the player in a ship in open space), in a spacesuit (`split1`), with parts the
  start reader does not know (`hyperion`, `dlc_mini_02`), without a place (the custom starts), and the tutorials,
  Timelines and test starts. The launcher logs the table (`host starts: discover, terran1 (story), ...; not hostable:
  ...`).
- **Names:** X4's own. The state's `host_starts` rows carry the start's name reference (`page`, `line`: its
  `name="{1021,900}"`), and the page shows `ReadText(page, line)` (the player's language); `label` is the game's English
  text (read from the catalogs, `gamedata.texts`) for a page without it and the launcher's logs.
- **Story starts:** a start with a story script of the stock shape (class b: `terran1`, `split2`) gives every slot
  2..N its own copy of that story, as the release check's satellite sessions: `x4ls new-session --base-start <start>
  --players N --story 2..N` (with own_starts: `--start K=<start> --omit K=world --story K`), drop-in slots included
  (their copy begins 30 ticks after the slot's handover). Slot 1 plays the stock script. For the cadet start that is
  `GS_Terran1_P<k>` and `Story_Yaki_P<k>` per player (PLAYTEST.md "Several players on one start"); each PC makes the
  copies from its own installed game. Class c starts (Discover, Fight) have no story per player: their slots get the
  ship, place and kit. **A start picked for one player** (a row 'Player k' of the Host page, or a joiner's own pick)
  brings its story the same way since 27 Dec (`--story-if <the slots>`: the story if the start has one, always as the
  slot's own copy, whoever hosts and with whatever start; before, that player had the ship and the kit alone). What
  stays the game's: the starts of a game mod (docs/MODS.md).
- **The way to a headquarters** (new games since 27 Dec; `native_gate_session_start.py` `terran_way`,
  `native_gate_plot_copies.py` `terran_way` and `own_hq_entry`): X4 has two, the Terran one (the ship Oberth) only when the
  GAME's start is a Terran one, and it switches the usual one off then. Here each player goes the way of their OWN start.
  A company each: every slot 2..N has its own copy of the headquarters plot, and one with a Terran start also of the
  Terran story, with a station made for it (`md.$X4LAN_WayStation.{K}`, 25 km beside the next); `--omit K=hq` and
  `--omit K=terran_way` leave them out. One company (new games since 30 Dec): the same, each with a ship and a station of their
  own, so nobody flies to a ship another player has taken; X4's own script is player 1's (`md.$X4LAN_WayCopies` names the
  players it never goes to). The first one home gives the station to X4's own headquarters script, on which the company's
  research and later stories hang; the next one keeps it in their copy (`share_way_end`, row `HQ_HANDOVER slot= form=own
  to_stock=`). Without the headquarters plot, or with a game script in another shape: X4's one script, begun for the first
  player who brings a Terran start (`md.$X4LAN_TerranWay`). A save names both forms, the copies as launchers before this
  one make them in `plots` and the ones that played in `plots_now` (`saves.for_older`): an older launcher makes the
  copies of a save again, compares them and would refuse the save. Row `TERRAN_WAY`. A game made before: a second cadet with a
  company of its own gets a headquarters plot that waits for the end of the story (`milestone.hq_plots`).
- **A changed game script:** when a mod's change to one of X4's scripts keeps a copy from being made, the game begins
  without that story: the launcher's log has the reason and the chat one line (`left_out`, `native_gate_left_out`).
  A story asked for by name (`--story K`) still refuses.
- **The request:** `HOST|<public>|<players>[+<drop-in>]|<name>|<start>` (at most 116 bytes with a 40-byte name and a
  64-byte id, under the 200 of a spelled request). An older page's request has no start: the launcher's default
  (`x4ls lobby --base-start`, else Discover). The page's names have no `|`, so a last field of a gamestart id's shape is
  the start; any other text after the players stays the name, as before. A start the table does not have is refused
  on the page (`A game cannot be hosted with the start <id>:` and why), before anything is made and, in the Steam path,
  before X4 closes. Without a table (no game data on that PC) the start is taken as asked and the session tool decides.
- **The session:** `netkit.make_session(..., base_start, story)` (`story` None: `netkit.start_story` asks the game data),
  kept under `host-<start>-<N>p[-open<slots>]-<mode>-<dll>-n` as before. `netkit.cached_session(..., story)` takes a kept
  session only in the asked form: every slot 2..N with its story copy for a story start (a session of the cadet start
  made before 26 Nov gave the story to player 1 only and is made again), none for the others. The Steam helper's
  hand-over (`HostHandOver`) finds or makes that session before X4 closes, and `x4ls lobby --request` hosts the same
  start: one restart. A story start's session has other start-time files (its story copies) than a Discover session,
  so an X4 that waits with a kept Discover session starts again once for it.
- **The master:** `POST /games` carries `gamestart` (the session's base start), the public list returns it, and the
  page names it in the game's row. The joiner needs nothing else: the session's files say it.
- **Command line:** `x4ls host --base-start <start>` puts the start into its HOST request (refused with
  `--milestone`: a continued game keeps its start); `x4ls lobby --base-start` sets the default the page marks.
- **Ready-made:** `make_release_kit.py --prebuild-sessions 2,3,4 --prebuild-starts discover,terran1,split2,fight`.

### Your own custom start (17 Dec, in work: command line only)

Every player may bring a start made in X4's own Custom Game Start editor. The editor's Save writes it into that player's
profile as `customgamestart/<name>.xml` (X4's gamestart schema). `customstarts.py` cuts it to a **start card**: the
place (sector, position), money, the ship with its loadout, equipment mods and crew reference, the inventory and the
blueprints, and the player's own faction relations (the editor's relations page: the rows between the player and another
faction). Known space, the relations between other factions, stories, stations, research and the universe settings are
the host's universe: left out and listed in the card. **The host's own start goes whole** (27 Dec; before, only the ship,
money, kit and relations of its card came): the host's X4 makes the session's save as its own New Game of the editor's
file, so its stations, further ships, headquarters, known sectors, stories and research are in it. The card is still what
the rules check and the page shows. The file stays on the host's PC (`cards-*/1.xml`; the others get the save as always),
and a kept session is told apart by the file (`session.json` cards: `file`), as two starts that differ in their stations
alone cut to one card. The editor writes a station as the name of its building plan: the plans the player drew himself
are in his profile's `constructionplans.xml`, so those the start names go along (`cards-*/1.plans`), in the capture X4's
profile. The X4 on the page read its plans at its start; when it lacks one, it declines and the capture X4 makes the
save. **Relations:** with own companies (`--mode factions`) a player's
card sets the relations of that player's company, as its editor set them (the stock kit step at the session's creation,
the same on every PC; the host as player 1 plays X4's own New Game of its card). With one shared company the host's start
decides them: a joiner's card that sets relations gets the notice "faction relations are the host's in a shared-company
game" and its ship, money and place still apply. The host may also turn own relations off (Host form "Own start
relations", `--no-card-relations`), and a budgeted card's relations cost the budgeted editor's relation points
(`--card-relation-points N`). A card is data (at most 64 KiB, checked field by field against a whitelist on both PCs,
never run); it is refused, with a notice naming the player and the item, when it names a macro or ware the session's game
data lacks (a mod's ship without that mod: base, DLCs and the session's mods are read at run time), or when the host
allows no cards, no creative cards, or less than its worth (money + X4's average ware prices). A host allows budgeted
and creative starts, without a credit limit, unless it chooses otherwise in the Host form's "Own starts" (Off, budgeted
only, a limit): creative starts are allowed by default since 27 Dec (`X4LS_CARDS_CREATIVE=no`: budgeted only).
The host's session makes that player's slot from the card by the stock per-player path: the card becomes a start of
the catalog (`card<K>_<sha>`), taken as `--start K=<it> --omit K=world`; one save, loaded by every PC.
- **Command line:** `x4ls new-session --base-start custom_creative --card 2=<file> [--card-budget CR]
  [--no-creative-cards] [--no-card-relations] [--card-relation-points N]` (the file: an editor save or a card JSON). The lobby's own list ("My custom starts") and the
  card's way through the lobby are on by default (proven live 18 Dec); `X4LS_CUSTOM_CARDS=0` turns them off. A master
  without the 'card' field: the joiner readies without its card and plays the host's start.

## Restarts (25 Nov)

From X4's Multiplayer button to being in the game, the player's X4 restarts once from a Steam-started X4 (its profile
is the player's own, where no session may run) and not at all from an X4 already in the multiplayer profile. Counted
from the log rows of one press (`netkit.count_restarts`; `tools/dev/netplay_live_check.py restarts LOG...`): every
`X4 RESTART` row (an X4 the player looked at closed so that another could start: the helper's when the Steam-started
X4 closed, the lobby's when it ends a running X4) and every `X4 SESSION MADE alone` row (a session made while none of
the player's X4s was open: its capture X4 came and went in that gap). `X4 SESSION MADE beside` (the page stayed and
showed the progress) does not count.

| Flow | rk16 (4fdb7772) | now |
|---|---|---|
| Steam X4, Host, the kit has the session | 1 | 1 |
| Steam X4, Host, no session yet | 2: X4 vanished for about 2 minutes without a word, then the session's X4 | 1: the page shows "Preparing a new game for N players: about 2 minutes", the capture runs beside it, then X4 restarts once |
| ... without 6 GB free for a second X4 | 2 (silent) | 2, announced: the page says why and how long, X4 closes after 8 s, a Windows message box stands in while the session is made, X4 starts by itself |
| Steam X4, Join | 2: the page X4 in the multiplayer profile first, then X4 again with the session | 1: downloaded and built while the Steam X4 shows the progress, then one restart; a join that cannot work is said there, no restart |
| X4 in the multiplayer profile (x4ls lobby, "Silver's Multiplayer Mod (play)", "(second window)"), Host with the session, or Join | 1 (the page X4 always started again with the session) | 0 when it waits with a kept session (made here before, or prepared in the background, 0.24), else 1 |
| ... Host, no session yet | 2 (the page X4 closed while the session was made, then started again) | as the row above: the session is made beside the page, which shows the progress |

Build a release kit (0.24: no session in it; any PC, X4 not needed):

```
py -3.12 tools/make_release_kit.py --gate-dll <x4lan_gate_64.dll> --out <kit> --master <URL> \
    --python-embed python-3.12.10-embed-amd64.zip
py -3.12 tools/make_playtest_msi.py --kit <kit> --out <X4-Online.msi> --version 0.24.0
```

A special build with ready-made sessions adds `--prebuild-sessions 2,3,4 --prebuild-starts discover,terran1,split2,fight
--lanes <own lanes folder>` (a PC with X4 and Steam, one capture X4 below normal priority; take a slot of
`C:/x4ls-locks` first), or `--sessions <earlier kit>/sessions` for the sessions an earlier build of the same gate DLL
and code made.

## Sessions made on the host's PC (1 Dec, 0.24)

A release ships no session. What a player's PC does instead (`src/lockstep/launcher/netprep.py`, `netkit.py`):

- **Nothing is prepared ahead of need (9 Dec).** Installing or updating Silver's Multiplayer Mod, the helper's start (with Windows,
  after the installer) and Steam's X4 make no session, start no second X4 and build no overlay. A session or save is
  made only when a player presses the button that needs it: Host (the session of that start, players and company; see
  "On demand"), Continue (`netkit.milestone_session`, no X4 runs) or a join (the host's files, the joiner's overlay).
  Each is kept and taken again the next time (the same start, players, company and gate DLL), so only the first time
  waits. Until 0.26.5 the helper made the 2-player Discover shared-company session beforehand, 45 s after every start
  (`netprep.Preparer`: a second X4 for about 2 minutes, about 45 MB); `steamplay.NetHelper` no longer builds it
  (`prepare=False`), and `tools/dev/netplay_live_check.py` is the only one that still drives it. The rest of this list
  describes the Preparer's rules, still used by `netprep.before_host`/`stop` should an older helper of the kit still run
  one.
- **The first game, prepared in the background (until 0.26.5).** The helper (`steamplay.NetHelper`, which runs while Windows runs)
  makes the most common session beforehand: 2 players, Discover, one shared company (`netprep.PLAYERS`, `START`,
  `MODE`). After the mod's first start, and after an update with another gate DLL (kept sessions are the gate DLL's),
  it starts when the kit keeps no such session; the helper has run 45 s; nobody hosts, joins or plays (the helper's
  page is idle, and no launcher of the kit holds a busy mark: `x4ls lobby` marks every phase but idle, browsing and
  error in `repo/.local/netplay/busy/<pid>.json`, refreshed each minute); no capture runs; an X4 the player started
  from Steam is open only on its Multiplayer page (the helper heard it in the last 15 s; never while that X4 may be in a
  single-player game); and the PC has 8 GB of memory free. The capture is `netkit.make_session(background=True)`:
  `x4ls new-session` and its X4 below normal priority (inherited), the window shown without activation, kept behind
  every other window (`session.sink_windows`) and never with the focus, its instance mutex freed once it started (the
  player can start an X4 meanwhile), the log row `X4 SESSION MADE background` (no restart in `count_restarts`). Its
  state is `repo/.local/netplay/prepare.json` (`running`, `done`, `failed`, `stopped`, the progress, the helper's pid,
  written every 10 s). A failed try waits 15 minutes, two failures with one gate DLL leave the session to the first
  Host; a stopped one starts again a minute after the game.
- **What the player sees.** While it runs, the idle page of either X4 (the Steam-started one through the helper, the
  multiplayer profile's through `x4ls lobby`, both read the state file) shows "Preparing your first game in the
  background (about 2 minutes)." and the line "Preparing your first game: 40%". Host and Join stay usable.
- **Host meanwhile.** A Host of that game (2 players, Discover, shared company) waits for the preparation (`netprep.before_host`:
  "Your first game is being prepared in the background: hosting goes on as soon as it is ready." with its progress)
  and then takes the kept session; Cancel leaves the preparation running. A Host of any other game stops it first (one
  capture at a time: the file `prepare.stop`, the capture X4 ended with its process tree, its view and record cleaned
  by `netkit.clean_capture`) and makes its own. A join stops it too, and so does a game that starts anyway (a busy mark
  in a game phase, the helper's page in one).
- **On demand.** A Host with no kept session for its setup makes it as before (about 2 minutes, with progress), and it
  is kept. Beside the page when 6 GB are free; else ("alone") the page says "Preparing a new game for 3 players takes
  about 2 minutes, with X4 closed (this PC has less than 6 GB of memory free for a second X4).", that X4 closes after
  8 s, a small window of Windows' own stands in, and X4 starts again by itself straight into the game. That holds for
  the Steam-started X4 (`HostHandOver`) and, since 0.24, for the multiplayer profile's (`LobbyBackend.say_alone`; it
  closed without a word before).
- **Joiners** download the host's session as before, unless they keep the identical save already
  (`netkit.local_save`: a kept or joined session whose recipe names the save's SHA-256, hashed again): it is linked (or
  copied) from there, "This PC has the host's session already: no download.". The small session.json and recipe come
  from the host as always, and the joiner's overlay is built from the host's recipe as always.
- **Upgrades.** The kept sessions of an older release are reused when their gate DLL is this one's. The installer of
  a release renames the installed release's `sessions\host-*` to `host-*.kept` right before that release's removal
  (`KeepSessions`, `make_playtest_msi.py`, sequence 1440, `OLDPRODUCTS AND NOT REMOVE`, run by the installed release's
  own `pythonw.exe`), since the removal would delete the ready-made ones it installed. The new helper and lobby take
  back those of their gate DLL (`netkit.restore_kept_sessions`) and delete the rest. An older release built its
  sessions' overlays with its own Lua and scripts: a kept session not marked as built by this release
  (`built-with.json` beside it) has its overlay built again from its recipe and save, as a joiner builds it
  (`netkit.current_session`, about 5 s; a Host before it hosts, never at the helper's start since 9 Dec), so host and joiners run
  the same code. A 0.23.0 session rebuilt with that release's own code gave the identical overlay (its manifest).
  A continued game's kept copy (`continue-*`) and a joined game's overlay (`joined-*`) have the same note since 28 Dec:
  one of another release is made again, never played.

## Sync view (1 Dec)

During play, if the next permit is still missing after two seconds, the Windows HUD shows
**Waiting for Player 2 (busy)** with the missing player's session name. When more than one
report is missing it shows the first missing slot. A relay without a fresh waiting list gets
the neutral **Waiting for the session** message. The notice clears on the next admitted step.

A click while waiting briefly lights up a label beside the pointer. Esc, Enter and the menu
key also flash a label. This confirms the local press only. The game still handles the input
through the usual lockstep path. These effects use the session's render-only frames and
`native_gate_ui_frames`. They work with the sync box closed and give way to menus that need
its layer. Both effects are off in every session since 19 Dec 2026 (no banners): only a test
that sets `native_gate_stall_notice = true` or `native_gate_stall_echo = true` gets one, and
without `native_gate_stall_echo = true` no window message hook is ever set.

Once a report has been missing for a second, the relay can append `|b,<report>,<slot>[,<slot>...]`
to its normal sync view. The list excludes stand-ins and clients that left the active roster.
It never displaces a restart message. The HUD ignores hints older than the current wait,
more than 2.5 seconds old or outside the client's report window.

A player (and a video of the game) can see that every PC runs the same world: Escape -> Multiplayer session -> Advanced stats
has every number, and **Ctrl+Shift+S** shows a small box at the top right of the HUD in plain words (docs/MULTIPLAYER-PAGE.md,
"The box on the screen"; off by default; `native_gate_sync_view = {overlay = true}` shows it from the start, `{overlay = 'line'}`
its first line alone, for showcase takes and streams; `native_gate_sync_view = false` turns the view off). **Presentation only**: nothing of the
simulation, the wire or the declared state reads it.

- **The verdict is the relay's.** The relay compares every client's declared digest of every step anyway; with
  `--sync-status` (set by `session.relay_command` for protocols 4 and 5, so for every play session and every master
  relay) it sends every client once a second
  `NGSYNC|1|<token>|<slot>|<compared>|<mismatches>|<first>|<diverged>|<digests>|<rtt>|<k>|<pilot>|<held>|<rate>` (rate with the automatic step rate only: `<hz>:<slot>:<why>`): the last compared
  step, the mismatch count, the first differing step, whether they differ now, every client's first 8 hex digits of
  that step's digest, the protocol 5 round trips (p90, ms) and the window k and pilot delay. Not with `--wire-crypto`
  (the view then says "sync unknown"). Older gates ignore the datagram (protocols 4 and 5 drop what they do not know).
- **The gate** keeps the last one as text (`lockstep_sync_view.h`, taken in `lookahead_datagram` and `adapt_datagram`
  before any permit parsing: a malformed one is counted and dropped) and `gate.sync_view()` returns
  `age_ms=.. count=.. refused=.. view=<fields>` (nil before the first). Windows and Linux gates alike.
- **The lines** (`tools/dev/native_gate_syncview.lua`, `ui/native_gate_syncview.lua` in every session overlay):
  IN SYNC / OUT OF SYNC since step N (mismatches M; never "in sync" again once a step differed) / no word from the relay for N s / SYNC UNKNOWN
  (an older relay); the current step, the compared step and the game time; the digests of every client side by side and
  this PC's; steps per second against the target and frames per second (measured over a second); the window, the input
  delay and the connection (relay, direct, LAN, region from the lobby's state); every player with its slot, its chat
  name in its slot's colour and its round trip; the session's uptime and the release.
- **No address on screen (3 Dec, 0.25.1's bug).** The Network line names the connection's kind only (relay, direct,
  LAN, and a relay site's region when it is a plain name: `M.mode_text`). 0.25.1 showed `relay <the relay's IPv4>`
  whenever it had no lobby state, which was always in the HUD box until the session page had been opened once, and the
  page's connection mouse-over had the relay's address: in a direct game the host's public address, on a stream. The
  probe now hands the sync view the lobby's network from the start (`mp_menu.network`, the state read at most every
  30 s while the page is closed). The address is on the session page only, in the sync section's "Address" row behind
  its own Show (off at every start, `MP_MENU_ADDRESS shown=` rows), never in the lines the box draws. The in-session
  fallback rows say "Connection: <kind>", the relay-address refusal's info line has no address (the log row keeps it),
  and the launcher's page lines (joining, joined, hosting on the LAN, a joiner's session line, errors) name no address.
- The overlay is its own frame on layer 1, X4's help text layer (over the top bar and context menus on 2, the chat on
  3 and the menus on 4..6; a help text takes the layer while it shows and the box comes back after), with the player's
  controls and the HUD kept, never the focus. Not layer 2 (0.24.1): X4's TopLevelMenu, the HUD's top bar, holds layer 2
  in every flight, so that box showed once at the load and never again. X4's view holds 5 frames: the box takes one only
  while there is room, and a menu that needs them all hides it first (`SYNCVIEW_YIELD`), as the chat does. It scales
  with X4's UI scale (`Helper.scaleX`, `Helper.scaleFont`). The session page section is in the lobby's sessions
  (`UI.sync_rows`); a test rig's session (no lobby) has the overlay only.
- **Nothing per frame touches the FFI's set-up (fixed 2 Dec, the 0.24.1 crash).** 0.24.1's overlay ran
  `require('ffi')` and `ffi.cdef('bool IsStartmenu(void);')` in every frame while it was on. X4 9.00's UI does not
  survive about 8,000 `require('ffi')` calls in one UI state: it exits with a stack overflow (0xC00000FD), a minute over
  the start menu at 120 frames a second (showcase take dz_svtest4; live 2 Dec: a per-frame require alone crashes at
  7,100..8,300 frames, 100 a frame at 8,000..8,500 calls; a per-frame cdef alone does not). Every cdef of a function
  also takes a new entry of LuaJIT's ctype table (65,536 for the UI state, X4's own menus included) until "table
  overflow" refuses every new FFI type; the probe's start menu wait did that too (`GetCurrentUTCDataTime`). Both are made
  once now (`M.ffi_lib`, the probe's top), the info line's FFI too (`native_gate_defaults.lua`), and
  `tests/test_native_gate_syncview.py` checks 100,000 frames and the per-frame code. `SYNCVIEW_STATUS` (once a minute)
  has the frames, their rate, the ctype table's fill (`ctypes=`, steady from row to row) and who holds the layer.
- **Performance (6 Dec, the box only).** Steps a second against the target, how many times real time, the window's
  pictures a second; whom the game waits for; the last minute's worst step with a mark per second (`.` fine, `:` over 1.5
  steps' time, `#` over 3); per player the ping and how much of the last 5 s the game waited for it; the input delay in ms;
  and this PC's step in ms by part, the biggest first, adding up to the whole step. All from counters that exist anyway
  (`gate.frame_timing`, `render_split`, `travel_determinism_status`, `gravidar_overlap_status`, `render_frames_status`;
  what each means: the comment over `M.HISTORY`), each a second's mean, and read only while the box is on.
  `SYNCVIEW_STATUS perf_us=` is the box's own cost per UI frame. Scripts, physics and X4's menus are one part until the
  stack sampler feeds the box. A player's share of waiting is the relay's (`PaceWatch.shares`, NGSYNC's last field
  `slot:permille`); a relay without it leaves that column out. Another player's own step time is not on the wire.
- **Deploy (master):** the master's relays get `--sync-status` from `session.relay_command` once the master runs this
  commit; nothing else changes for older releases.

## The session save packed for the master (11 Dec)

A long game's session save outgrew the master's 64 MiB cap for `session-save.xml.gz` (the owner's game at tick 48053:
67,545,894 bytes; the host's upload failed). The master takes 512 MiB since 11 Dec and names its caps in the create and
health answers (`file_caps`); the launcher (`src/lockstep/launcher/savepack.py`) also packs the save for the transport:

- **What goes up.** A session save larger than 8 MiB (`nethost.PACK_OVER`), or larger than the master's cap (an older
  master that names none: 64 MiB), is uploaded as a pack under the same name: `X4MP-SAVE-PACK\n`, a JSON header (the gzip
  header and trailer as they are, the deflate level, zlib's version, the save's size and SHA-256), then the XML in xz
  (preset 2). The owner's 67.6 MB save: a 30.0 MB pack, 11.4 s of one core to pack, 3.3 s to unpack.
- **Byte for byte.** The session's identity stays the SHA-256 of the gzip file (the recipe's `snapshot_sha`). The joiner
  deflates the unpacked XML again at the header's level, in 1 MiB blocks, and keeps the file only when it is that SHA-256.
  The host proves the same in the pass that packs (it deflates the XML again and compares every byte with its file); a
  save it cannot give back exactly goes as it is when it fits (one log line), else the page names its size and the limit.
  Every player of a game runs the same release (the master refuses another), so the same Python and zlib.
- **When.** The pack starts on a thread of its own at below-normal priority as soon as the session is known, so it overlaps
  X4's start, the ports and the registration (a restart after a desync takes the same path); the page shows "Packing the
  saved game for upload ..." with its progress only if the upload has to wait for it. `X4MP_SAVE_PACK=0` packs only a save
  over the master's cap. LAN games are not affected (the host's own file service sends the save as it is).
- **The joiner.** When the master's file is not the save the recipe names, the joiner downloads it as
  `session-save.xml.gz.pack`, unpacks it ("Unpacking the saved game...") and checks it; a copy it keeps already (the same
  SHA-256) is taken without a download.

## When the host leaves (7 Dec, 0.26.3)

While the others still load (24 Dec): no step runs yet, so nobody can save or hear a word, and the first step's wait may
last 15 minutes for a slow PC. The gate ends it when the relay has not pinged for 60 s (reason 7, `why=relay_silent`), and
the ended page says that the host left or the connection to it was lost before the game began.

The 7 Dec playtest (0.26.3-pre1, the host and a friend over the internet): each time the host quit, the relay dropped
slot 1 (its X4's leave, `DROP slot=1 waited_ms=0`) and played on for player 2 for a few seconds, then the host's
launcher ended ("every X4 window closed") and took its relay with it (direct mode). Player 2's game stood still with no
word and no save. Now a netplay game ends with its host, after the others saved it:

- **The relay** (`--end-with-host S`, protocol 5 with a stall drop; `session.HOST_LEFT_S` = 120 s, set by the host's
  launcher for its own relay (direct, LAN: `netlobby.start_relay`), by the master's relays and by `x4ls serve`): once slot 1
  is dropped while others play, `NATIVE_GATE HOST_LEFT tick=T remaining=... ends_in_s=S`; the others play on, and once
  every one of them left (`NGLEAVE`: saved, or the save given up, and its session ended; `HOST_LEFT_END ... why=left`, in
  hl9b 6 s after the host) or at the latest after S seconds every client still there gets the stop
  (`failure=host_left_tick_T`, `HOST_LEFT_END ... why=time`). So the host's launcher does not keep a relay for nobody. A drop-in game's relay
  (protocols 3 and 4, `--join`) has no such phase yet; `x4ls play` sessions none (the others play on, as for tests).
- **The host's launcher** keeps its relay while that runs: once its own X4 closed and the relay said HOST_LEFT, it waits
  until the relay is done (the others left or were stopped) or S + 15 s ("the host left: this PC's relay serves the other
  players while they save the game"). So too when its X4 is still open after its session ended.
- **Each other client** (the probe's `mp_menu_session_watch`, `native_gate_host_left`, on unless `false`): the gate's drop
  mask names slot 1 (and slot 1 had played here: a test's stand-in slot 1 is no host leaving). A notice "The host left the
  game. It is saved for every player still here, then it ends."; the lowest player still there asks for the host-left save
  (`ticklog.host_left_save`: a person's save named `host-left`, so every client makes it at one tick and every player is
  resumed where they were, as with any save; asked in this client's next probe frame, where its click is captured: from
  the page's watch in onUpdate it was never replayed, live 7 Dec); a person's save that was already on its way serves instead. A player who was
  dropped holds no save back by walking (`M.gone`: the host who quit on foot). Once it is saved (or failed, or 100 s went
  by) the client stops its gate and ends its session: the ended page says "The host left the game." and where the save is
  ("it is under Continue a game on the Multiplayer page"). Rows `HOST_LEFT_SEEN`, `HOST_LEFT_SAVE asked`, `HOST_LEFT_END`.
  The save is collected by that PC's launcher as any person's save (`RUN/saves/player/host-left-t<T>`).
  When no save for everyone came (it failed, the 100 s went by, or the relay ended first: a direct game whose host closed
  the launcher or switched the PC off), each client saves its own world after its gate stopped, as when the relay goes
  silent (row `HOST_LEFT_LOCAL_SAVE`, the same name `host-left-t<T>`).
- **The relay goes silent** (the host's PC or its connection gone: no LEAVE, no stop): a client whose sync view (NGSYNC,
  once a second) is older than 60 s for 3 s of its own frames writes its save rows, stops its gate, saves its own world with
  X4's SaveGame (only it plays that world from then on; `x4online_lost` in the session profile, row `LOCAL_SAVE written`, which
  `saves.py` hashes itself once X4 has finished writing the file, which gets its name only then (10 s for 30 MB; it is waited
  for by the clock, `LOCAL_COMES_S`, also by a Restart behind the stop): `RUN/saves/player/connection-lost-t<T>`) and ends its
  session ("No word from the host for 60 s: the connection was lost."). With reconnect on (`gate.reconnect_status`
  says `reconnect=1`: resync games) the limit is 660 s, past reconnect's own 600 s, and a client catching up is left alone.
- **The 60 s are real seconds** (25 Dec, two players' games). A client that waits for a permit draws no frame, so the
  probe's own count stood still with the game, and the wait ended only after 300 s. Now the gate counts them itself, at every
  permit and not at the first alone (`relay_gone`, reason 7, `why=relay_silent`; behind the first step once the relay has
  pinged this player). The page and the save come as above.
- **A UI that was loaded anew at that moment** (X4 makes a reload the gate held back in its next frame, so no UI saw the
  stop) finds an ended session without a note: it writes the row the launcher reads (`STOP ... why=ui_reload`), makes the
  save, shows the page and starts nothing (`mp_menu.end_resume`). Before, it tried to start the session, was refused, and
  the player went on alone without a word.
- **The way back in** is the host's Resync. The launcher of a player who had begun and lost the game (reasons 7, 8, 104,
  106 to 108 and 193, or the host left) asks for 20 minutes whether the game's code names a continued game, joins it by
  itself, and says so on the page beside the page's own words (`rejoin.GONE_LINE`, the state's `wait`). The host's launcher
  waits at that Resync for a player who is gone since at most 20 minutes, at most as long as for any player: whose line
  went, whose X4 crashed or who left (its relay's `DROP` row, but not behind a `KICK` row; on the lobby server's relay its
  own X4's row `PLAYER_LOST`). The host's Start goes on without them. Not a join into the running game: a late join is a harder road than a Resync. Over the
  lobby server the code of a running game whose host sent no heartbeat any more is kept one minute after the game was counted
  as gone (90 s of silence): a host who is away for longer gets a new code with their Resync, and the page of the lost player
  names that way too. A LAN game has no code to ask for: its players join again by hand.
- **At the first desync** the host asks once for a save when the split verdict is `apart`. A split that heals
  leaves this save available for a later desync. Set `native_gate_desync_save_apart=false` to ask immediately at the
  first difference, or `native_gate_desync_save=false` to disable automatic desync saves. A manual Resync still asks
  for its own save. The split stays under review until the digests match for 65 compared steps or the game
  classifies it as `apart`. It is apart if it still differs, or differs again, 60 steps from the start, has not healed after
  600 steps, starts on a census step, or is the third healed split in 1800 steps.
  The adaptive relay sends the latest split's first and last step in `NGSYNC|1` field 14
  (counting from zero). Set `X4LS_SYNC_NEWEST_SPLIT=0` on the relay to restore its old first-difference timestamp.
  The host logs `DESYNC_SAVE asked first=<step>` for the split it saves. Every client saves at one
  tick and each PC keeps its own world's file, so the host's PC has the host's world from right after the split
  (`RUN/saves/player/desync-t<T>`), a game to continue from. Resync's own save (a hot join's) is not a continuable save.
- **Who continues these saves:** they are on the other players' PCs. Continue a game there hosts the save with that PC's
  player as player 1 (the host's ship: the page says so, `savedgames.match_note`). Bringing the save to the host's PC is
  not built.
- **Deploy:** the master's relays take `--end-with-host` only after the master is redeployed with this commit; a relay of
  an older master plays on for the others as before (their probe then ends their session at its own 100 s, saved).

## A busy player is not a gone player (9 Dec, stall-1)

9 Dec (jb1, a continued game through the LAN lobby on the second test PC): the host's X4 held its main loop 22.7 s at
step 2 (3.1 GB read and 6 million page faults: a fresh game folder, a cold disk), the relay's 15 s stall drop dropped
the host (`HOST_LEFT`) and the game ended. Healthy games hold a step that long too: the first steps after a load, a save
of a busy game (13 s on a friend's PC), entering a busy sector, a shader compile. The gate answers the relay's pings on
X4's main thread, so the relay cannot tell such a step from a crash by its own datagrams.

- **The launcher** (`session.Alive`, every play session's `monitor_play`: netplay host and joiners, `x4ls lobby`, `join`,
  `play`) says `NGALIVE|5|<token>|<slot>|1` to the relay every 2 s, from its own thread and socket, while its X4 process
  lives, its gate has not stopped, its session has not ended and its crash note has no new `CRASH` line.
  `X4LS_ALIVE=0` turns it off (a rig's stand-in for an older launcher).
  When its X4 exits with neither the gate's stop row nor the session's end (End task, taskkill, a crash, a hung quit
  ended from outside: the gate sent no `NGLEAVE`), it says `NGALIVE|5|<token>|<slot>|0` three times: the relay counts
  that slot as left (`NATIVE_GATE LEFT slot=S reason=0 why=process_gone`) and drops it at once, the host too
  (`HOST_LEFT` at once instead of after the 15 s stall bound; 18 Dec ch1b). The word is taken only with the session's
  token, for a slot of the session, from the IP address of that slot's reports (during the load by the token alone).
  A test option, `X4LS_HANG_STACKS=1` (or `=dump`), makes it take evidence when the relay says a client is `BUSY`:
  that client's `x4lan-crash.txt` as it is then and every thread's stack of its X4 (`hangstacks.py`, read-only; with
  `dump` a minidump too) into `RUN/client<k>/`. A busy X4 that never comes back leaves nothing in its own log otherwise
  (10 Dec: a test client stopped at step 4915, alive and silent until it was dropped).
- **An X4 its player has closed ends** (`closehang.py`, Windows, 1 Jan): its window is gone, or the gate says that it was closed in
  the middle of a game (`EXIT_NOTE what=window_closed`) and the window takes no message. After 20 s without a sign of work (a new row
  in its notes or its log, fewer threads), 45 s in all, the launcher writes every thread's stack into `x4lan-crash.txt` and ends it.
  `X4LS_CLOSE_LIMIT_S`: another limit, 0: off.
  Before, nothing limited it once the gate had stopped: one stood for more than five minutes until its player ended it by hand.
- **The relay** (`--stall-busy-ms`, default 120000 with a stall drop; `--stall-grace-ms`, default 60000): a slot whose
  launcher spoke within 10 s is waited for up to 120 s (`NATIVE_GATE BUSY slot=S tick=T ... why=busy` once past 15 s;
  dropped after 120 s with `DROP ... why=busy`); one whose launcher went quiet after 30 s (`why=silent`: 15 s until
  25 Dec. An X4 that ended is said by its launcher at once, so a quiet launcher is a lost connection or a PC that is off,
  and a router needs 20 s and more to come back); a slot that never spoke (an older launcher) gets the 120 s too when its stall began within 60 s
  of the plan (`why=grace`: the first steps after a load), else the 15 s. The host is no different (its own relay hears
  its launcher on 127.0.0.1). A clean leave (`NGLEAVE`) still drops at once. The 120 s stay well inside every waiting
  client's own wait for a permit (300 s).
- **The host's own line** (`ownline.py`, 26 Dec): a relay on the host's PC hears nobody while that PC's own connection is
  down. At `why=silent` the host's launcher asks the lobby server once (only one that answered this game's last beats). An
  answer: the guest is gone, 30 s as above. None within 8 s: `ownline` goes into the relay's control file, this one wait
  lasts up to 75 s (`NATIVE_GATE OWN_LINE slots=.. tick=.. drop_after_s=75`), the log says that this PC's connection is
  down, and so does the row "Waiting" of the host's sync view. Refused while any guest is heard. A guest's own X4 waits 60 s for the
  relay: a line that is back by then costs nobody their place. LAN games without the server: 30 s, as before.
- **A line dead in one direction** (29 Dec): a guest's X4 waits and says so, but nothing reaches it. The relay's notice says `why=deaf`
  (waited for as long as `busy`), the host's log says so in words, and the guest's gate speaks from new UDP ports after 3 s without
  a ping (docs/native/history/adaptive.md; its row `LINE_PORT`).
- **What the players see:** the game stands still while it waits (no step runs on any PC), and then goes on. The host's
  launcher log says "waiting for player S: its game is busy ...". There is no in-game notice while the game waits:
  X4's UI (Lua) runs only in steps, or between steps only while a fullscreen menu is open. A notice would need the gate
  to draw it or to let the HUD's UI run in the frames between steps.
- **Deploy:** direct and LAN games (the host's own relay) get this with a build. Relay-mode games need the master
  redeployed: until then the master's relays ignore `NGALIVE` and keep the 15 s drop.

## Continued by any player (7 Dec, 0.26.3)

A player who joined a game (slot 2..N) and later continues that game's save from its own PC hosts it as its own player,
not as player 1 (docs/LAUNCHER.md "Whoever continues plays its own player"): `HostJob.host_slot`, `SessionStart.slot` and
`.host_slot`, the master's `host_slot`, the LAN lobby's `host_slot`, the relay's `--host-slot`. Player 1's own player gets
slot 1 back by its name in the lobby, and anyone missing at the start is parked for that session (the relay's stand-in
from tick 0, under the adaptive window or the master's relay). Joining such a session once it runs is not built (phase 2:
a late join into a saved slot, slot 1 included).

- **Needs the master redeployed** for `host_slot` (create answers it back; slot keys may name slot 1; the host's row,
  start, kick, the lookup and direct start find the host by its slot) and for stand-ins on its relay (`409 stand_in` is
  left for games with drop-in slots). A master before this still plays every host-is-slot-1 game as before; a continued
  game hosted by player K on it falls back to the host as player 1 (the page says the server is older).
- **Probe:** `native_gate_host_slot` (written by the launcher when the host's slot is not 1) moves the host-left watch,
  the host's desync save and the Remove buttons to that slot. A stand-in slot 1 from the start is no host leaving.

## Continued by more players (9 Dec, add-player)

A saved game of N players can be hosted again with N+k players (at most 8): a third player can join a game saved by two.
The page's Continue row has a Players choice (the save's count up to 8) and, with more players, "New players start" (the
game's own start by default, or any start the Host form offers, a mod's own start too). A start `milestone.late_spec`
refuses stands greyed with its reason; when it is the game's own, the first offer is another one. CONTINUE carries
`|players=N[|start=<gamestart>]`.
The starts are the saved game's own (28 Dec): it may have other mods and DLC packs than those ticked on the Host form. For a save
shown with new players the page sends `SAVESTARTS|<save id>` once; the launcher answers in the state's `save_starts`: `{save, same
= true}` when they are the Host form's, `{save, starts, greyed}` (rows as `host_starts` and `host_starts_greyed`) when not, or
`{save, why}` when they cannot be read, for one a mod of the save that is not on this PC. The list is read beside the Host form's,
whose mods stay as they are (`mods.reading_as`: for the reading thread alone); the save's are switched on by Continue.
Everyone joins before the start, as for any continued game; no hot join.

- **The save is used as it is** (`milestone.prepare`, the same copy as a plain continue): the old players continue exactly
  where they were. Slots N+1..N+k are *late slots*: session.json `slots[k]` is the start's own slot of a fresh game
  (`session_start.build_spec`, ship-only form, set apart by slot) with `late: true` and its `hull`; `hulls[k]` is a
  placeholder (`7f4c4154450000kk`, no save holds it); the continue block's `late` lists them.
- **What a new player gets:** in coop the start's ship and loadout at its place, its money (into the shared wallet) and
  its inventory; the company keeps its standings, research, blueprints and map (`COOP_LATE_OMIT`). In factions its own
  company `x4lan_player<k>` with the start's whole kit (refused when the save has no such faction). Its own story copy
  when the start has a story, and the usual way to a headquarters every player has. A start without a spot in space (it
  begins docked, on foot with a ship of its own, or names a sector alone, as most of the mods' starts do): X4 finds a free
  place 3 to 8 km around it (`milestone.late_place`, the ship's `<safepos>`), the same one on every PC, since every PC
  asks at the same step (`docs/native/history/safe_pos.md`). Until 28 Dec these starts were refused.
- **A start chosen when a running game is loaded again** (a friend at a server, or at a host's common reload;
  `milestone.apply_continue_starts`): the same as above for a place the save knows already. Every place began its copies at
  the first Start, whether somebody sat there or not, so this is another *turn* of the place (`turn` in its slot and its
  copies, `milestone.chosen_copies`): the copies are named `<Script>_T<turn>_P<k>`, the save remembers them under marks of
  their own (`BEGUN_TURN`), and the ones of the person before are gone with their steps. Every later load goes on with
  them. A company of its own that owns a headquarters keeps it, with the copy that made it (told by its turn,
  `plot_copies.kept_copies`), and gets no second way to one. Our own scripts that ask a player's copy by its first
  name (diplomacy, research, who brought the Terran station home) get the later name in the session's overlay
  (`plot_copies.name_later`). The Terran Cadet's own story asks for no relation of the company's;
  the Terran story behind it waits, as X4 has it, until the Terrans let the company dock. A place
  whose player joined this way without a story (0.29.7 and before) gets it at its next load (`give_missing_copies`).
  A launcher of before opens such a save without that place's copies (`plots_before`); in one game all need this version.
- **In the session** (every PC, the same ticks): the probe's late module (`native_gate_late_slots`) raises the generated
  MD `X4LAN_LateHulls` (the capture's hull form, fixed seed, no search) at tick 4; at tick 12 it gives each hull to the
  gate (`gate.pilot_slot_made`: the respawn's form of a ship without a saved ID) and to the identity plan by its
  placeholder; the slot is seated at the take like any other. Needs a gate DLL with `pilot_slot_made`.
- **Afterwards:** the session's saves record N+k slots (each SAVE_SLOT row names the hull), so the next Continue is an
  ordinary one for N+k. A new player absent at the start: its hull is made anyway and parked like any missing player's.
- **Joined while the game runs** (stage 2, CLI only so far): `x4ls continue --players N+k --open K[,K]` makes new
  players' slots open for a hot join (`x4ls play ... --open K`, `x4ls join --slot K`); only new players' slots can be open
  (the save's own players load together). The hull is made at tick 12 as above; the joiner gets the hull map in its
  join package (provider `hulls_late`, restored before `identity`) and the gate adopts the hull as a ship built after
  the load (`pjoin_m5_adopt_ships`); its start's money and inventory come at its handover, its story 30 ticks later.
  The same package line lets any player of a game with new players rejoin after a drop. Each new player can have its
  own start (`--new-start 3=GAMESTART,4=GAMESTART`; a slot not named: the game's own start), so a joiner picks its start
  by taking the open slot that plays it (`x4ls join --start GAMESTART`, `--starts` lists them).
- **A save of a game with open slots** continues with every slot loading together. A slot that was open and never
  joined (its SAVE_SLOT row names its ship, no player object) keeps that ship and its start's kit, and its story begins
  in the new session (the continue block's `fresh`), as a new player's would.
- **Places:** returning players get their own place by their chat name; a player whose name is no saved player's gets
  a new place first (master `free_slot`, LAN lobby `slot_for`: the first free slot without a saved name). **Needs the
  master redeployed** for that rule on join codes; until then a new player who joins before a returning player may get
  the returning player's place, and its launcher (it has no save of this game) leaves at once with a line to join again
  once the returning players are in (`netjoin.returning_place_refusal`). The page says "Returning players join first".
- **From the page (add-player 3, 9 Dec):** CONTINUE also carries `|starts=3:GAMESTART,4:GAMESTART` (each new player's
  own start; a new slot not named: `start=`, else the game's own) and `|open=3,4` (those new players join while the game
  runs; the others load with everyone). `nethost.continue_plan` turns the request into the session's `new_start` and
  drop-in slots; `x4ls host --continue ID --players 4 --new-start 3=A,4=B --open 4` does the same. A drop-in place needs
  the master's relay or (11 Dec) the host's own relay on the LAN, as a new game's drop-in slots, and, with the master as
  deployed (`games.parse_new_game`: drop-in games are hosted as slot 1), player 1 of the save as the host: otherwise the
  new players load with everyone and the host's page says why in a notice (`nethost.OPEN_NOTES`). Such a game is never
  stood in for on its drop-in places (`missing_slots`) and is not started alone on this PC (its resync and restart: "Resync,
  restart and saves in drop-in games"). It starts only with every returning player of the start (a returning player may
  be a drop-in place itself: "Continued by fewer players"): the relay cannot stand in for a missing player beside drop-in places
  (`native_gate_relay.py`: `--stand-in` and `--join` exclude each other; the master answers 409 `stand_in`), so the host's
  Start waits for them and the page says so (`OPEN_NEEDS_ALL`). The relay's `--host-slot` other than 1 needs the adaptive
  window, which drop-in games do not run: hence player 1 as the host.
- **The slots on every page:** `netplay.slot_info` rows of new players carry `start` (gamestart) and `open`; a joiner
  takes them from its own copy of the session (`nethost.new_slot_rows`, `netplay.merged_slot_info`), so they show with
  the master as deployed; the names come from the LAN host, or from the master once it sends `slot_names`.
- **A new player on a returning player's place** (a master before the add-player rule) no longer fails: its launcher
  leaves that place at once and asks again every 10 s (at most 30 minutes, Cancel stops it) until it is given a new
  player's place: once the returning players are in, or once the game runs and a drop-in place is free. A join the master
  refuses for want of a place says so plainly (`netjoin.joined_full_line`). A drop-in joiner's status window says what
  its load does (`progress.LATE_LOADING`).

## Slot select (9 Dec)

The lobby lists every slot of the game: its number, the chat name of the player who last played it (a continued game's
saved names), who sits in it now (each join's chat name), and "New player" for a slot the save has no player for yet
(a continue with more players than the save: the slots after the save's count). The host's page has the saved names
from its own save whatever the master; the joiners get them from the master (`slot_names`, `new_slots` at create; the
lobby answer's `slot_names`, `new_slots`, each row's `name`, `slot_choice: true`) or from the LAN host's `here` lines
(`slot_info`, rows with `name`, `slot_choice`).

- A joiner gets its own slot by its name key as before, and can take any other free slot of the common load before the
  start (the page's Take: `SLOT|K`; `POST .../slot`, or the LAN line `{'take': K}` answered `{'moved': K}` or
  `{'slot_refused': why}`). First come: the master's lock and the LAN host's poll take one at a time; the loser's page
  says why. Its own row then says "This was <name>'s player." when the slot was another player's.
- Never the host's slot, a drop-in slot, or after the start (the slots are fixed then; a missing player is parked as
  before). The host picks its own player on the Continue row ("Play as": CONTINUE's `slot=K`; its own one by default).
- Mixed versions: an un-redeployed master ignores the names and has no `/slot`: the host still sees its saved names,
  joiners see none and no Take (no `slot_choice`); a SLOT that reaches it anyway says "This server cannot change slots
  yet". An older LAN host sends no `slot_choice` (no Take); an older joiner sends no name and never takes a slot.

### The host's Move and the slot rows (slotui-1, 11 Dec)

The owner hosted a three-player continue of a two-player save and found nothing to press: slot choice was the joiners'
alone. Since then:
- **One kind of slot on the page** (the owner: "a player slot is a player slot"): every row reads "Slot K · <who sits
  there>", then whose player it was ("Ben's player", "New player · <start>"), then Ready / the joiner's step / "Free".
  No "drop-in", "joins later" or "open" words on the rows. A joined player's row always shows "Slot: <whose>." under it.
- **Host's Move**: on the host's page each joined player's row has a slot dropdown (every slot but the host's own;
  "here", "swap with <name>", or whose a free slot is). Choosing another sends `MOVE|<slot>|<to>`: the player goes
  there, a player already there takes its place (a swap). The moved joiner's page says "The host moved you to player K."
  - master: `POST /api/v1/games/{id}/move {secret, slot, to}` -> `{moved: {old: new}}`; 403 without the host's secret,
    409 `host` (the host's slot), `started`, `taken` (a gone slot); 404 nobody in `slot`; 400 for a drop-in slot. The
    lobby answer says `host_move: true`; the moved players' next answers name their new `slot`.
  - LAN: `netlan.GameHost.move` (each moved joiner hears `{'moved': K}`; the `here` lines change with the names).
  - Mixed versions: a master without `host_move` (deployed before this change): the host's page keeps the dropdown and a
    choice says "The server cannot move players yet (needs an update): player K presses Take on the free row of player
    L on their own page." (no call is made). An older joiner follows a move through its lobby answer's `slot` as after
    its own Take.
- **The host's log** gets one line per change of the seats, without names (a report may leave names out):
  `netplay: the lobby's slots: 1 host, 2 ready (the save's player of this slot), 3 joining (a new player)`.

## Names from Steam and the save's slots by player (names-1, 10 Dec)

- **The name** (launcher `playername.py`): `--chat-name`, else the name set on the Multiplayer page ("Your name";
  `NAME|<text>`, kept in the install's `.local/player.json`; an empty one goes back to Steam's), else a `/name` of the
  multiplayer profile, else the Steam display name (PersonaName of the logged-on account in `<Steam>/config/
  loginusers.vdf`; MostRecent, else the newest, when nobody is logged on), else "Player K". Only the player's own lobby
  takes the Steam name, not a test lane (`--lane K`; `X4LS_STEAM_NAME=0` never, `=1` also there). It goes where a chat
  name went: X4's config (`native_gate_chat_name`), the join's `name` and `name_key`, the host's `host_name` /
  `slot_names`. Only the display name: no Steam ID, login name or profile is kept or sent, and no request is made.
  Clean-up: printable, none of `| { } \ "`, at most 24 characters. One name twice in a game shows as "Name (2)" by slot
  order (the chat's `name_of`, the lobby rows).
- **The save's slots**: `savedgames.slot_table` gives each slot the name of the newest save naming it and that save's
  time ("Player 2: PlayerTwo, last played today 21:40"); the Continue rows and `x4ls saved-games --all` show it; a slot no save
  names is "unknown (an older save)". The host's continue fills slots its save names nobody in from older saves of the
  game (a player who missed the last session).
- **A returning joiner takes its own slot back by itself** once session.json is down (`netjoin.claim_own_place`): its
  own saves' slot (own_slot), else its name among the master's `slot_names` (a PC without the save). Given another slot
  (a save without names; B joining before A) it sends `POST .../slot` / the LAN take, first come; when someone else has
  it the waiting page says so. A new player given a returning player's place moves to a free new place; only when none
  is free does it leave and ask again (PlaceTaken). The slot list says "Your player last time" and each slot's last-played
  time from the joiner's own saves.
- **Factions**: Take on another player's company asks once more on the taker's page; the host's page shows "X sits in
  Y's company" with **Allow** (`ALLOW|K`), and Start waits until the host allows it or removes the player. Coop: no
  confirmation (the row says "This was Y's player."). The round after the host's Resync asks nobody who is back in the
  slot it sat in when the resync began under the same lobby name (or nameless in both): its company is its own again
  and the continued game starts by itself (rejoin info `seated`; nethost.resync_back; 18 Dec).
- **Master and older builds:** nothing new on the wire: the deployed master's fields and `/slot` carry all of it. A
  0.26.5 player in such a game is named by its /name only and never takes its slot back by itself.

## The host removes a player (7 Dec, 0.26.3)

Playtest item 17 (removing a player did not work): there was no way to remove a player at all. Now the host
has **Remove** beside each other player: on the Multiplayer page while it hosts (before the start) and on the
in-session page (Escape, Multiplayer session). The first press asks ("Sure?"), the second sends `KICK|<slot>`
(slots 2..8; the host is never removed).

- **Before the start:** a master game's host calls `POST /games/{id}/kick`: the slot is free again and the player's next
  lobby poll is answered 403 `removed` (`LobbyWatch.removed`: "The host removed you from this game."). A LAN game's lobby
  tells the player `{removed: true}` and closes its connection (`GameHost.kick`).
- **In the game:** the relay drops the slot at once, from the first step it has not reported (its reports before still
  count, as for a stall drop), and the others go on without a wait (`AdaptiveBarrier.kick`, protocol 5; rows
  `NATIVE_GATE KICK` and `DROP ... waited_ms=0`). The relay hears it through its `--control-file` (`kick K` lines, read
  when the file changes): the host's own relay (direct, LAN: `RUN/relay-control.txt`, written by `nethost.kick`) or the
  master's (`api_kick` writes the game's relay folder's `control.txt`). A master game's host also calls the API in direct
  mode, so the master frees the player's ticket. The removed client hears an NGSYNC whose last field is
  `SYNC_KICKED` (`ee:dead`, in the characters the gate's sync view takes) with its NGDROP; its gate stops and its ended
  page says "The host removed you from the game." A drop-in game (protocols 3 and 4) has no in-game Remove yet.
- **Deploy:** the master's kick needs the master redeployed with this commit (an older master answers `not_found`: the
  host's relay still drops the player in a direct game).

## A split that matches again, and each player's network and PC (11 Dec, 0.26.5.5)

The owner's games of 11 Dec: three times ONE step differed (only the pilot part of the check) and the next step was equal
again, yet the page said OUT OF SYNC for good ("will not come back together"), the chat repeated it every 2 minutes, the
host's PC wrote a 54 MB desync save and every PC sent its whole X4 log. Now each split is judged on its own by one rule
(`native_gate_syncview.lua` `X4LAN_SPLIT_JUDGE`; the launcher's `rejoin.py` mirrors it on the relay's rows):

- *healed*: no differing step for 65 compared steps after its last one (a ship's place is compared once in 64 steps, so
  ships that stay apart look equal for 63): the game is in sync. One quiet line ("One step
  differed at step N and matched again: the game is in sync."), no red, no Resync advice, no desync save; the desync
  report keeps its part 1 only (about 1 MB: the log window with the parts that differed, the census before it).
- *apart* (a real desync, as before: the out-of-sync notice, the host's Resync, the desync save, report part 2): still
  differing 60 steps after its first step, or differing again that long after it; not healed 600 steps after it (equal at single steps only); a split at a census
  step (`native_gate_world_hash_stride`, 1800: the census joins the digest at that one step, so its difference is one
  step); or three healed splits within 1800 steps. Apart stays apart until a resync, but for the next one.
  The host's page says "will not come back together" only when the world itself was unlike, when the game keeps parting, or after
  a minute (`rejoin.py` `SURE_S`, 1 Jan 2027); until then that the games differ and are being compared.
- *back* (31 Dec): only where sectors have owners. There a part of a ship can come late to one PC and be put right by its
  owner. MEASURED, a round on a server: told as out of sync at 3,430, equal again from 3,740 on, and the page said OUT OF
  SYNC for as long as they played. A split told as apart because it stayed, and then equal for 65 compared steps and at
  the next step of the world census, is told as in sync again: one chat line ("The game is in sync again, nothing is
  needed."), and the pages' OUT OF SYNC goes away.
  Three times within half an hour (1 Jan 2027; once in a game before); the next one within that time is a game that keeps
  parting, and stays. An unlike step meanwhile begins the count anew; a save, a join or a resync meanwhile
  ends it (not the split's own save). The relay's rows, the record and the whole report are as for every real desync, and
  the client's row says `SYNCVIEW_SPLIT kind=back`, never `healed`: for a test the game has parted. Why the census: it is
  compared at its own steps alone, so behind one that was unlike the steps are equal although the world is not. It costs a
  wait of up to one census stride (3600 steps as shipped: two minutes).
- *checking* until then (two to four seconds): nothing on the screen.

The relay's NGSYNC carries three more fields for it (`SYNC_SPLIT_PLAYERS` in `native_gate_relay.py`): the newest split
(first and last differing step), each player's network round trip alone (the median of the pongs' lower ends over 30 s:
the pong waits for the client's frame, so the old p90 'ping' held half a slow PC's step and every hitch) and each PC's
step time (its NGLOAD). The page Advanced stats shows per player "network N ms   PC N ms a step", and
for a PC whose step does not fit the rate: "slows the game: 54 ms per step; 50 ms needed for full speed at 20 steps a
second". A relay of an older release sends none of it: the old round trip, said as "round trip", and the first split's
step only.

## Restart after a desync (7 Dec, 0.26.4; the host's button since 9 Dec, by itself after five minutes since 1 Jan 2027)

When a netplay game goes out of sync, the host resyncs it: the game is saved, ended for everyone, continued by the host's
launcher and joined again by every other launcher; a few minutes later every player plays the same game again, in sync,
where they were (the continue gives every player its ship, place, seat or walk, inventory and mission back). In every
mode (the master's relay, direct, LAN). `src/lockstep/launcher/rejoin.py`; the full design (reloading only the odd
player, or a pause inside the running session) is "Full resync" on the resync branch.
The host's prepare (the continue's reference scan and one-player copy) runs by spans: `X4MP_SCAN_SPANS` and
`X4MP_COPY_RUNS` are on by default (17 Dec, after the live OFF / ON pair; the same bytes as line by line); `=0` turns each off.
A save holds the place of a ship its player flies twice, one step apart; in the copy both are the newer one, so every
player starts where the ship stood last (`X4MP_COPY_PLACE`, on; `=0`: as saved, one step's way back for one of them).
A ship on X4's autopilot starts with the autopilot off and goes on by its throttle, player 1's as everybody's
(`X4MP_COPY_AUTOPILOT`, on; `=0`: as until 0.29.7, player 1's stands still on an autopilot without a target).
A resync in place checks this PC's free memory (3 GB) once X4 is at its start menu, its game unloaded
(`X4MP_INPLACE_FREE_AFTER_MENU`, on; `=0`: before the leave, as before 18 Dec): only a PC still short there restarts X4.
Since 25 Dec it asks Windows' commit (RAM and page file not promised yet) for what this load really takes: X4's private
bytes with the round that ended less those at the menu, 1 GB that stays behind and 1 GB spare, never less than 2.7 GB; and
X4's pages are not pushed out before the free RAM is read. The row says all: "resync in place: .. GB of memory free at the
start menu, .. GB of commit left; the load takes about .. GB".
Each step of a resync writes `resync: <step> <ms>` (ms since the press / since the joiner heard of it) into
launcher.log, up to `resync: load_step` (the continued game's first step); `X4MP_RESYNC_ROWS=0` writes none.

- **Nothing restarts at the split (9 Dec, the owner's choice).** A split restarts
  nothing at once: no save-and-restart, no fall-back to an earlier save, no session end; the game goes on. Every player is told
  ONCE, at once, in one short line in the chat (X4's info line when the chat does not run; the probe's
  `mp_menu.oos_watch`, row `OOS_NOTICE`): "OUT OF SYNC since step N. The game resyncs by itself in 5 minutes." (1 Jan
  2027; before, and where nobody does it, "nothing restarts by itself": `mp_menu.resync_by_itself`) The host's line adds
  how to resync in the words of what that game has (10 Dec, `mp_menu.resync_how`): the installed app's game "You are the
  host: to resync, Escape, Multiplayer session, Resync; or type /resync in the chat", an `x4ls play` game (no session
  page with a button) "type /resync in the chat: a chat key (/ or \\), then Enter"; every other player's says "Waiting for the host
  to resync." (12 Dec, the owner: the same long line again every 2 minutes, in the chat and on screen, was too
  intrusive.) After it the same desync stays quiet: no repeat, no report line in the chat, no line for the other
  players' automatic reports of it (`CHAT_QUIET` rows; the probe logs `OOS_STILL` every 2 minutes); the session page
  (its status line and the report with its code) and the launcher's page keep saying it, with what a resync does. A new
  desync (another first step, or one in the continued game after a resync) is told again. A game nothing can resync
  (another launch) says so ("This game cannot be resynced from inside it: stop it and continue its desync save") and
  the host's press sends nothing (`RESYNC_REFUSED why=no_resync`). The sync view never says
  "in sync" again once a first differing step is known. The host's session page (Escape, Multiplayer session, section
  Resync) says "Out of sync: the game resyncs by itself after 5 minutes, or now when you press Resync" next to the
  **Resync** button; another player's says "or sooner when the host does it", at a server "or now when a player types /resync in the
  chat", and has no button.
- **By itself after five minutes (1 Jan 2027, the owner).** In every game, a player's and a server's, the host's launcher starts
  that Resync when the players' games have been unlike for five minutes without a break (`rejoin.Watch.by_itself_due`): real time,
  from the first unlike step that was seen. A whole round of the ships' places and a census step of the world, all equal again, clear
  the time (`alike_steps`: an unlike world shows at its census steps alone); while the steps are equal it stands still (`unlike_for`): by the `RESYNC` row of this PC's relay, over the server's relay by its count of unlike steps, which no longer grows from one answer to the next, or by
  this X4's own word that the split healed. The button, and at a server a player's `resync`, work at any time before. It waits for
  a player on the way in, a save and a Resync under way. The host's Cancel, or a save X4 refused, begins the five minutes anew.
  At most three in 30 minutes, at a server together with the players' words: a game that splits again and again is not mended by
  more of them, and the automatic restart of before 9 Dec had cut an afternoon's play several times. Then the page says so, and
  only the button or the operator is left. Not where the players' mods differ. Every save stays: a Resync makes a new one, in the
  ended round's folder. `X4MP_RESYNC_BY_ITSELF=0` on the host's PC leaves it out; our test rigs set that (`tools/dev/rigenv.py`).
- **The host's Resync** (`RESYNC` to its launcher; only the host's page has the button, a joiner's launcher ignores the
  request): the host's probe asks a desync save at the press (row `RESYNC_PRESSED`; every client at one tick), the
  launcher tells the relay `1`, waits for a desync save newer than any it had (not the split's: the game continues
  where the players are) and restarts as below. The loop guard does not apply to a press. Its Cancel is `RESYNC|cancel`.
  The same from the chat: **`/resync`** (host only; a player is told to ask the host, and in a server's game asks the server: "Headless server"). **In sync as well** (10 Dec, the
  owner: a way out of a stuck game): the same save, end and continue; the host's page always has Resync, which in sync
  asks first ("Yes, restart", a mis-click restarts nobody's game), the chat's `/resync` needs no second word and answers
  what happens; a second press or `/resync` while one is under way (the probe counts its press as under way for 30 s
  until the launcher's word) is ignored ("A resync is under way already.", row `RESYNC_IGNORED`). While X4
  refuses the save (a call or cutscene: the probe retries every 20 steps and every player sees what it waits for) no
  earlier save is taken by itself: after 60 s the host's page offers the newest earlier save of the run (the split's
  save, a periodic or milestone save) with a **Restart from that save** button (`RESYNC|offer`; chat: `/resync
  earlier`; the host's chat hears of the offer once), else the wait goes on; no save within 180 s: the game goes on
  and the host may press again.
- **In an `x4ls play` game** (10 Dec; a hand-test launch of this kind offered no way to resync): with
  every player on that PC (no `--remote-slots`, `--open` or `--solo`) and its relay's control file (an adaptive game),
  `x4ls play` is the host's launcher itself (`rejoin.play_watch`, config line `native_gate_play_resync = true`, which
  the probe names `/resync` by): the host's `/resync` (its request row in the X4 log; the Multiplayer session page there
  is the text form, whose last line says out of sync and how to resync) saves the game, ends the session through the
  relay's control file, and `x4ls play` continues that save (`RUN/resync-t<T>`, `x4ls continue`) and plays it again with
  the same settings, every player where the save has them. X4 closes and comes back, as in the installed app.
  `X4LS_PLAY_RESYNC=0` turns it off (the notice then offers no resync).
- **Restart from the last save: `/restart`** (10 Dec; the owner, after a session that stopped itself with reason 155,
  both games on the ended page, nothing could be saved; the ask: a /restart-like command for the times
  a game breaks). The host's `/restart`, or **Restart from the last save** on the session page
  (asked once: "Restart everyone from the save of <time>? Progress since then is lost.") and on the ended page (one
  press), brings every player back in the **newest save the session has** (periodic, milestone, desync or a person's
  save of the run; none yet: the save the round continued) **without a save of now**, so it works after a stop (the
  gate no longer steps, nothing can be saved, the relay may be gone) and in a stuck game. The chat's `/restart` in a
  live game saves now (below: `/restart` saves now); after the session ended it restarts from the newest save at once.
  Request `RESTART` (`rejoin.Watch.restart`): no save step; in a live game every client's notice first
  (`RESTART_TELL_S`), then the relay's end word `2:<where>` as a resync's; after a stop at once. The resync's flow after
  that (end, `x4ls continue` of that save, play again with the same players and settings). Every player sees "The host
  restarts the game from the save of <time>: X4 closes and comes back by itself" (x4ls play: the
  launcher's `RUN/restart-state.lua`, read by every client's probe, `native_gate_play_restart`; the installed app: the
  lobby state's `restart`, the host's PC; a joiner learns of it by the relay's end word while its relay lives). A
  player's `/restart` is refused ("Only the host can restart the game: ask the host"); a launch with no launcher that can
  continue a save says so; a second restart while one (or a resync) runs is ignored. The ended page says who can restart
  and how; a save asked there gets "The session has ended (<why>). Nothing can be saved now. ..." instead of the old
  refusal code. Where it looks (`rejoin.run_saves`, the layout `periodic.Collector` writes): `RUN/saves/c<K>-t<T>.json`
  (every client's periodic save; of one step the host client's `c1` first), `RUN/saves/player/*.json`,
  `RUN/saves/milestones/*.json`; the round's own start: its `--snapshot`'s sidecar, else the save its folder's
  `continued-from.json` (`x4ls continue`) or `resumed-from.json` names (10 Dec live: both were missed, "There is no save
  of this game to restart from yet" with an autosave in `RUN/saves`). Test rigs: `X4LS_TEST_RESTART_AFTER_STOP=T:S`
  (x4ls play, first round only) stops every gate at step T (`native_gate_stop_test` kind `stop`) and S s later gives
  the host client's hook the row the ended page's button writes (`LOBBY REQUEST RESTART`); a `--close-when-over`
  round stays open until then, and a round whose session ended is held while a restart is under way
  (`Watch.busy`: 10 Dec live a2, the over session returned before the restart's end and no continued round started).
- **`/restart` saves now; `/restart -N` goes back N saves** (10 Dec; the owner's ask: /restart takes a save
  at once, /restart -1 or -2 goes back a save, and there is no confirm step). Host only; every form acts on the
  first typing. Exactly `/restart` or `/restart -<digits>`; anything else changes nothing and answers with the help and
  the newest three saves.
  - `/restart` in a running game (in sync or not): **the resync's own steps** (`X4LAN_RESYNC_UI.start('restart')`: the
    save asked of every client at one step, request `RESYNC|restart`, `Watch.request(on, restart=True)`): the game is
    saved now and everyone restarts from that save; out of sync the host's save is the one continued, as for `/resync`.
    The host's chat says it to every player as one `/me` line at the same step ("<host> restarts the game for everyone
    from a save taken now (step N): X4 closes and comes back by itself"; out of sync "...(step N; the
    games differ, so the host's game is kept)"); the probe's own notices of that restart are then left out
    (`X4LAN_CHAT.restart_said`). The host alone reads under it that the world stays as it is now, and how to go back to
    the newest older save: `/restart -2`, for the save just taken is `-1` from then on. When the session cannot save (it ended: a stop, an error; or its save asks are off) it
    takes the newest save there is (`RESTART`) and says "The game cannot be saved any more: the host restarts it from the
    save of <HH:MM> (step N, M minutes ago)". The ended page's Restart keeps that meaning and names that save.
  - `/restart -N`: no save now; request `RESTART|back=N` (`Watch.restart(back=N)`): the N-th save of the game, newest
    first (`rejoin.game_saves`): -1 is the newest save there is, -2 the one before it. The list: this round's saves (one
    per step: the host client's copy), then the round this one continued, up to the save it continued (the saves whose
    sidecars name the same session save), and so back while a round was the continue of a resync or restart (its session
    save in a `resync-t<T>` folder, or x4ls play's `restart_origin`); the save the game was first continued from is the
    last one (a renamed kept copy found by its hash). A resync in place's archive (`RUN/saves/earlier-<n>/`) is read
    there, a moved save found again by its sha256 (`rejoin.archived_entry`). Steps count from 0 in every continued round,
    so rounds are never mixed by step. An N beyond the list: "Only 3 saves of this game: /restart -1 .. -3 (-1: 19:42
    (step 1998, 3 minutes ago); ...). Nothing was restarted." The host's launcher shares the list (`saves`, `count`) with
    the newest save (`save`) in `RUN/restart-state.lua` / the lobby state's `restart`.
  - What still differs from `/resync`: the words; `/resync` has no `-N`; a session that cannot save: `/resync` waits for
    a save that never comes (then gives up), `/restart` takes the newest save there is at once.
- **Automatic mode (opt-in): `X4MP_AUTO_RESTART=1`** in the host's launcher's environment (rigs: `X4LS_AUTO_RESTART=1`).
  The 0.26.4 behaviour: the game's first desync (its client's sync view, `SYNCVIEW_OUT`, or its own relay's `DESYNC`)
  restarts it with no click, not within 10 minutes of this launcher's previous restart (`X4LS_RESTART_RECENT_S` for
  rigs; a game that splits at once is restarted) and at most 2 in 30 minutes (this launcher's rounds); without a desync
  save after 60 s the newest earlier save of the run is continued instead. Refused, failed or cancelled, the game goes
  on out of sync and the host's page says what to do (Resync, or stop and continue a save; a game that split again soon
  after a restart: the newest save of the game made before a split, `savedgames.in_sync_save`).
- **Mixed releases:** a player whose version of Silver's Multiplayer Mod is older plays on with it: it shows the older notice (or none) and still
  follows the host's restart (the relay's word); only the host's release decides whether a split restarts by itself.
- **The save:** the desync save of "When the host leaves" (the host's probe asks it at the first desync, in either
  mode, and again at the host's Resync; every client at one tick; X4 refusing it during a call or cutscene is placed
  again by the probe). The host's launcher waits for its own file to be collected (`RUN/saves/player/desync-t<T>.xml.gz`
  and its sidecar: never a log row), at most 180 s. Not made in time: no restart.
- **The relay's word** (`--control-file` line `resync W`; this PC's relay in direct and LAN games, the master's relay
  through `POST .../resync` when the master answered `rejoin: 1`): `1` the game is being saved, `0` none any more,
  `2:<code hex>:<lobby port hex>:<IPv4s hex>` saved, every client ends its session now. Every NGSYNC carries it last
  (`SYNC_RESYNC`, `|ee:5e5c:<W>`, in the sync view's characters: no gate change). After `2` the relay has no host-left
  phase and ends (`resync_tick_T`, row `RESYNC_END ... why=left|time`) once every client left or 30 s after the word.
- **Every client** (the probe's `mp_menu.resync_watch`, every frame of the session watch): `1` a notice "Resync: the
  game is saved and restarted for everyone. X4 closes and comes back by itself."; `1` taken away: "The
  restart was called off"; `2`: row `RESYNC_END_SEEN slot=K where=<...>`, its gate stops and its session ends with cause
  `resync` ("Resync. The game is saved and restarted for everyone: X4 closes and comes back into the
  game by itself.").
- **On a PC running NVIDIA Streamline** the resync stays in place as everywhere else. X4 sets Streamline up again
  only when it rebuilds a lost graphics device; that second setup fails. The gate's guard (`lockstep_streamline.h`)
  then turns Streamline off in that X4 and never shuts it down, and it stays in X4's code between rounds, in the menu
  too (written again after the start menu's image restore). That X4 goes on without DLSS / frame generation; its
  resync stays in place (live 13 Dec: forced rebuilds survived in place, in sync) and the player is told once: the
  launcher's log and the next round's resync news say "NVIDIA DLSS / frame generation is off until you restart X4."
  `X4MP_LOST_DEVICE_RESTART=1` (default off): this PC's X4 restarts at that resync instead (`netlobby.hand_over`).
- **A resync's round whose X4 does not load** (`loadguard.py`): X4 has not begun its load 60 s after the common second
  and has written nothing to its log for 60 s: the launcher starts it again into the same round by itself, once a round
  (`netlobby.start_over`; the others wait at the load; text "X4 did not start loading. It is being started again.").
  X4 began its load and has written nothing for 5 minutes: nothing happens by itself, the window says so and offers
  "Start X4 again", the same way back. An X4 that still writes is slow, not stuck. Test rigs: `X4LS_TEST_LOAD_NEVER=1`
  (a kept X4 is never told its load second).
- **The host's launcher** then waits for its relay's end (at most 40 s) and starts its next round itself.
  A host that acknowledged the end of this session can return to the menu in place. If the relay finishes
  and the local session monitor has no `SESSION_ENDED` for this round, the host launches a fresh X4 using
  the saved game. This skips the extra 120-second wait for a menu command that only the ended session can
  process. In either case `netlobby.run` issues `CONTINUE|<public>|<save id>|<name>|slot=<its player>`
  for the desync save on the same port. LAN games reuse their invite token. A master game registers with
  `continues` set to the old code (see "Restart after a desync (master)").
  The continued game starts by itself once every player of the old session
  is back (auto start) or 90 s after its lobby opened with whoever is there and ready (the missing ones parked), a LAN
  game loading 4-5 s after that when every player's page is up (9 Dec), else 20 s instead of 30 (an older joiner is ready once its X4 runs; its page comes 10-20 s later); its page says "The game restarts: waiting for <names>". A first CONTINUE starts X4 straight with the
  session, as HOST does (no page X4 first). A game with drop-in slots is not restarted (a continue has none).
- **Every other launcher** (role `join`): once its session ended for the restart and its own desync save is collected
  (at most 30 s), it closes X4 and joins again (`rejoin.join_text`): a LAN game by its invite (this PC's reached
  address, the old token), a direct master game by the host's address (its lobby answers with the game's code), a relay
  game by the code. For 5 minutes a lookup that finds no game, or still the old one, and a refusal of the host's lobby
  are asked again ("The game restarts: waiting for the host to open the continued game").
  The continued game's places are its players': the host tells the server whose each one is (the manifest's
  `places`: {slot: the first 8 characters of its player's name key}). A friend who typed the code between the two rounds
  and is given such a place leaves it at once, asks again every 10 s and comes into the waiting room once the game runs
  (netjoin.place_of_another; on the LAN the host's lobby answers "the game is loading"). A player on the way back who
  meets a game without a free place asks again for 20 s. The ended game's
  lobby stays open on the host's port for the players' records (hostreports) until the next round opens its own: it
  answers a join `{ok: false, why: "the game is over", over: true}` WITHOUT the ended game's code (11 Dec, resync-1:
  live-27 L3a, 0.26.5.5 candidate: it named the old code, both joiners looked up a code the continued direct game no
  longer had and the host started alone), so the joiner asks again until the next lobby answers with the continued
  game's code. The next round's lobby closes every lingering lobby of the launcher's process first
(`hostreports.stop_lingers`: each round is a new Flow with a new Inbox; live-27 L3b1, the published 0.26.5.5: the
round before's lobby kept listening beside the new one on the same port, SO_REUSEADDR on Windows, and answered every
joiner "the game is over" until it gave up). The joiner's name key is kept as a knock for the whole process
(`hostreports.Inbox.knock`, `KNOCKS`): the next round's host waits for
  that player as for one whose launcher said it is on its way back (`nethost.start_after_due`: at most
  `rejoin.START_HOLD_MAX_S`, named in "the continued game waits for player(s) ..."). A direct master game's host tells
  the master the restart's word as well as its own relay, so the master keeps the code (below).
- **After it:** the chat says "The game was restarted, everyone where they were. Its first steps are compared now." (the
  state's `resync.news`), and "Resync held: the game is in sync again." once 600 steps ran equal (`resync_hold`); the session's summary has `restarts` (this launcher's rounds after a restart) and the round
  before's `rejoin` (`parts_s`: seconds from the desync to the save, the word and the relay's end).
- **Tests:** `tests/test_launcher_rejoin.py` (the word, the guard, both roles' watch, the next round's request),
  `tests/test_native_gate_adaptive.py` (the relay's word and end). Rigs: `X4LS_TEST_DESYNC` applies to a launcher's
  first session only (`X4LS_TEST_DESYNC_KEEP=1` keeps it). Use `K:T:once` to change only client K's digest at step T,
  `K:T` to keep it different, or `K:T:world` to split the world as well.

## Progress window (9 Dec, after 0.26.4)

While a restart after a desync runs, every player's X4 is closed for a minute or more. The launcher therefore shows a
window of its own (`progress.py` follows the wait, `progresswin.py` draws it in its own `pythonw` process with GDI). It is
on by default, and `X4MP_PROGRESS=0` turns it off.

- **What it shows:** a title in plain words, a bar with its per cent (below), the current step and what it does now, the
  time left ("Taking longer than usual" plus a reason once a step overruns), the steps done and to come, the players (back, not back yet, still loading, by the lobby's names) and, on a failure, the step that failed with
  what to do ("Continue a game" for the host, joining again by the code for the others).
- **Where and when:** on top, in the middle of the screen X4 was on (at that screen's scale), and never activated: it takes
  neither the keyboard nor the focus. A restart's window appears when the session ends (not while X4 still runs the
  game). While X4's own window is up it becomes a banner at the top of that screen. It closes by itself once the game's
  first steps run (a gate row at tick 45 or later, or this PC's relay's tick). The other waits (a first hosted game,
  a join, Continue) use the same window, but only while no X4 window is up. Closing it (x) keeps it closed for that
  wait. If the launcher stops, the window says so; it never stays up over a running X4.
- **Steps and their events:** saving and closing (`rejoin.Watch`'s phases), the next round (`netlobby.run`), the
  continued session's parts (its own log lines `continue:`, `missions:`, `player references:`, `one player:`,
  `slot K: ship`, `continued session`), X4 started and its menu up (`LobbyGame.start`), the page's phases
  (preparing with its progress, joining, hosting and waiting with the players' rows, loading with its second), X4's
  log (`Loading saved game ... first pass` and `second pass`), the relay's `STALL slot=K tick=0` (who still loads) and
  the first game steps.
- **The bar** (28 Dec, `loadtime.py`): the time gone / (that + the time still expected). What is expected comes from this
  PC's own earlier loads, by their parts (menu, read, build, prep) and by the size of the save, kept with its other steps'
  seconds for eight weeks in `load-times.json` beside the window's file (numbers only); a PC's first load takes the usual
  seconds of `loadtime.USUAL`. Every part that ends, or is over its time, corrects what the others are expected to take.
  The bar never goes back, takes at most five points in a second, stands at 97 % at most until the game runs, and does
  not move while the wait is for people (that time is no part of it). During the common load it is the slowest player's.
  Each load ends with a row in the log: its parts and how many points the bar lay beside the true time.
- **A Resync is one wait** from its save to the game (28 Dec): the page that still says "in the session" and the old
  game's steps no longer end it, which had closed the window for a while and taught this PC loads of a few seconds.
- **Tests:** `tests/test_launcher_progress.py`, `tests/test_launcher_status_window.py`; the simulation
  `tools/dev/restart_progress_sim.py --out DIR [--live]` (every flow below, a picture of each stage; `--live` also runs
  the real window off screen, for a restart and for the mod's own start with its hand-over).

### Every player's load (loadui-1, 11 Dec)

In a live game one slow PC was the last to load every time; nobody could see where it was.
From the host's Start (a new game, a continue, every resync round, in place or with X4 started again) until the game's
first steps, every player's progress window shows every player's load (`loadview.py`; not for a join into a running game:
the others play on).

- **The phases** (real events only: X4's log has no mark inside a pass): X4 at its menu, the load begins
  (the common load second) -> "Loading the saved game: reading (1 of 2)" (X4's `first pass`) -> "Loading: building the
  world (2 of 2)" (`second pass`) -> "Preparing multiplayer" (this X4's first gate step row after the second pass: the
  mod's own load work) -> "Ready" (the relay's `STALL slot=K tick=0` rows: every slot but K has its first step in; seen
  on the PC that runs the relay and passed on from there). Per player, in both sizes of the window: a bar with the per
  cent of that player's load, the phase, the time in it, "loaded in m:ss" once ready. A headline names the slowest ("Waiting for <name>: loading the saved game (building
  the world, 2 of 2), 2:11 so far": the time since the common load, the same second on every PC).
- **Silent launchers:** every launcher tells its phase again every 5 s (`REFRESH_S`); no word for 20 s (`SILENT_S`)
  marks that row "silent since HH:MM:SS (m:ss)" and the headline says so, instead of "loading" for ever; its bar stands.
- **The host leaves during a load** (28 Dec): the friend's X4 hears nothing in its load, and a player who closed the window
  that stood still read "X4's window was closed on this PC". His launcher knows (`loadview.Share.host_gone`): the server
  says the game ended, or no longer knows it and the host's own lobby is silent too; without the server, a host who had
  answered and then missed 10 asks. The headline says it at once, and X4's ended page says "The host left the game, or
  ended it, while this PC was still loading." before any reason of this PC's own (the lobby state's `host_gone`, read only
  when X4 ends before its first step).
- **Where:** the progress window. During the load it no longer steps aside for X4's window: it stays the banner at the
  top of X4's screen (topmost, never activated, no focus taken) with the table, and closes at the game's first steps as
  before (nothing in the game: no chat line, no banner). Over X4 in borderless or windowed mode it shows; over exclusive
  full screen a topmost window may not be drawn (not checked live yet).
- **How it travels** (once a second at most per channel, never on X4's thread):
  - games of the lobby server: a joiner's existing step (`POST .../step`) carries the phase as
    `{what: load|ready, done: <share of its load, by that PC's own times>, why: "lv1 <phase> <s in it> <s since the load>"}`
    (a launcher before 28 Dec sends phases/4 as `done`: its load is then taken by this PC's times at its own pace); every launcher's lobby long
    poll (alive until the session ends) brings every row's step with its age. The deployed server takes this from every
    joiner. The host's own step needs a server with `load_steps` in its lobby answer (it takes the host's step once the
    game has started); an older server answers 403 and the host's sender turns itself off: the others then see "The
    lobby server does not pass on the host's progress" for the host in a relay-mode game.
  - a LAN game and a direct game of the lobby server: each joiner asks the host's lobby TCP every 2 s
    (`{"loads": <LAN token or game id>, "slot": K, "step": ...}`, a connection of its own); the host answers every
    player's phase from its board (`netlan.GameHost.load_query`), its own and its relay's `ready` marks included.
- **Tests:** `tests/test_launcher_loadview.py` (three players at different phases, a silent one, the list cleared at
  the first steps, the host's TCP answer, the window's file and its drawing); `tests/test_master_api.py`
  (`test_the_hosts_load_step_after_the_start`).

**A slow loader is waited for longer** (11 Dec: a slow PC reached its first step 153 s after the host, 47 s
before the relay's load drop): the relay (`native_gate_adaptive.LOAD_ALIVE_DROP_S`, 240 s) keeps waiting at the common
load for a slot whose launcher says its X4 lives (`NGALIVE`; before the slot's first report, taken by the token alone),
`BUSY slot=K tick=0 ... why=loading` once past the silent bound; a slot whose launcher is quiet is dropped after
`LOAD_DROP_S` (200 s) as before. 240 s is the most the released gate allows: the waiting clients give up on their first
permit after `native_gate_arm_timeout_ms` (300 s, the probe's and gate's upper bound), and the drop keeps a minute below
it. Direct and LAN games get this with the launcher; relay-mode games with the lobby server's relay redeployed.

**The resync round waits for a player on its way back**: the round still starts 90 s after its lobby opened without a
missing player (`rejoin.START_AFTER_S`), but not while that player's launcher said it left for X4's restart (the lobby's
`away` rows other than an error): then at most `rejoin.START_HOLD_MAX_S` (300 s) after hosting. A joined player is waited
for until ready as before; a launcher nobody heard from is left out after 90 s.

### From the "Silver's Multiplayer Mod" icon on (status window, 9 Dec)

The same window is there from the click on the "Silver's Multiplayer Mod" icon until X4's own window shows its main menu, and at every
later moment when no X4 window is up (exactly one window: the old message boxes are folded into it; with
`X4MP_PROGRESS=0` they come back).

- **At once:** `helper.pyw --play` (the icon) and `second.pyw` open it before the rest of the launcher loads
  (`progress.icon_stage`: the window process paints within about half a second of the starter's start). Its file is
  `repo\.local\x4ls\progress-start-<pid>.json`.
- **The launch's steps** (kind `launch`): opening the mod; checking Steam, X4 and the installed files (`x4ls doctor`,
  the running X4s); setting up X4's multiplayer profile (the game view, `profile.prepare`, the player's own settings);
  starting X4 (its process); X4 opens its main menu (its window is up: the window becomes the banner at the top); the
  Multiplayer page (`Entering startmenu`: done, the window closes). Measured on 9 Dec: about 30 to 40 s from the click.
- **The hand-over:** the starter runs `x4ls lobby` with `X4MP_PROGRESS_FILE`, `_WINDOW`, `_KIND`, `_T0`, `_WAIT` and
  `_STEP` in its environment; the lobby writes the same file (`progress.feed_for`, `progress.go_on`), adopts the window
  (no second one), and goes on with the same wait, counted from the click. The starter pauses meanwhile and, when the
  lobby ends with a problem before X4 was ready, shows it in the window (`progress.stage_failed`: the reason in plain
  words, `progress.plain_reason`, and the log's last line) unless the lobby showed its own failure already.
- **How often X4 starts** is said up front, from each flow's own step list (`progress.starts_text`: its `x4` steps):
  "X4 starts once now. When you host, continue or join a game, X4 may close and open once more to load it." A flow
  that loses its restart loses the sentence with its step.
- **Never a silent wait:** a step with no event for three times its measured length (at least 60 s) says "This is taking too long: the mod is waiting for
  <what>. <what you can do>" (`progress.STUCK`). Waiting for players never counts.
  Every state has a "Details for support" line with the log's path.
- **Every end short of X4 stays and has a way on** (9 Dec, after the live install on a PC without Steam's X4): a failure
  of the mod's own start stays until the player closes it (`keep_s` 0); its buttons are "Try again" (the installed
  icon, through Explorer), "Close", and "Choose the X4 folder..." when X4 was not found. Never a message box at a start.
- **Where X4 is** (`game.locate`): the folder the player chose, then Steam's libraries, then GOG's list of installed
  games (LAUNCHER.md "X4 from Steam or from GOG"): the first whose X4 is of the build that is played. The choice is kept in
  `repo\.local\launcher-settings.json` (`{"game": ...}`, kept across updates). "Choose the X4 folder..." opens Windows'
  folder dialog, writes `repo\.local\x4ls\game-choice.json` and starts the icon again; that start checks the folder
  (`game.take_choice`: X4.exe there or in its "X4 Foundations" below, of a build the gate accepts; the window names the
  supported builds) and keeps it. A kept folder that has gone (or whose X4 changed build) is asked for again. The helper
  that starts with Windows says nothing when it finds no X4 (only `helper.log`); the installer's end window says once
  that X4 was not found yet.
- **The X4 found is passed down** (9 Dec, live: a continue with a new player said "this PC's game data could not be
  read"): the lobby (`x4ls lobby`: its `--game`, else the finder) and the helper (its start) hand their X4 folder to
  what reads its files: the continue (`netkit.milestone_session(game=...)`, `milestone.ContinueOptions.game`),
  new-session, the host starts, the DLC list. The continue's game data (`milestone.game_data_root`) is the tree the
  launcher unpacked for that X4 (`.local\x4ls\gamedata\<key>`, found by its catalogs: nothing is unpacked twice),
  unpacked once when there is none; with no X4 found, the tree unpacked before. When none can be read, the page says why
  and what the player can do (start the mod from its icon, which finds X4 or asks for its folder; or let Steam check
  X4's files).
- **Other X4s at the click** (`steamplay.sort_x4s`): the mod's own X4 (a pid of its lobby's or session's record, run
  from that record's game view) gives "Silver's Multiplayer Mod is already open" (or "already starting" while its lobby runs);
  another launcher's X4 (a test tool's, another folder's: a launcher profile id) is no reason to stop (the lobby takes a
  free lane and frees their instance mutex); the player's own X4 is no reason either: the mod's X4 starts beside it
  when 6 GB are free and its instance mutex is freed (as the Steam helper's Host does), else the window says which.
- **Other moments:** the Steam-Play hand-over (`NetHelper.session`: from the moment the Steam-started X4 closes
  until the lobby's X4 is up, the session made with X4 closed included, where the small Windows message box was); a game
  over with Back to the Multiplayer page (kind `page`: X4 opens once more).
- **The installer's end** (`helper.pyw --installed <version> --upgrade <older product>`, see "Install, upgrade and
  uninstall"): "Silver's Multiplayer Mod 0.26.5 is installed" or "Silver's Multiplayer Mod is updated: 0.26.4 to 0.26.5", where the icon is (the update
  from a version with the old name makes it anew, so it may move), and a "Start Silver's Multiplayer Mod now" button that opens the desktop's "Silver's Multiplayer Mod"
  icon (else the Start menu's "Silver's Multiplayer Mod (play)") through Explorer, as a click on the icon. The version shown last is kept in `repo\.local\installed-version.txt`, with a mark
  (`steamplay.INSTALLED_MARK`): a note without it (the 0.26.5 line's, stale over the 0.27 installers that showed
  nothing) names no "from" ("Silver's Multiplayer Mod is updated to 0.27.2.3"). A second mark (`INSTALLED_NAMED`) says that this version has
  the new name: without it the window tells what the icon is called now.
- **The version** (owner 19 Dec): every state of the window shows the installed version in small print, beside
  "SILVER'S MULTIPLAYER MOD" (the large window) or at the title row's right end (the banner): never a line of its own. The installer
  writes it for its install folder (`HKCU\Software\X4 Online\Kits`, the value named by the folder holds the version;
  `make_playtest_msi.py` `KIT_VERSION_KEY`, `progresswin.kit_version`); a dev tree, a kit no installer put there and an
  install by an older installer show none.

## Restart after a desync (master) (7 Dec, 0.26.3)

After a desync the game is saved, restarted for everyone and every player rejoins by itself. The master's part:

- `POST /games/{id}/resync {secret, info}`: only the host's secret (403 otherwise; 404 `not_found` for a game that is
  gone). In a relay-mode game the master appends the line `resync <info>` to the relay's `control.txt` (the file of
  the kick's `kick K` lines); `info` is at most 120 of `0-9 a-f : , -` (ticks and slots, never free text). A direct
  game's relay is the host's own: its launcher tells it itself, and the master only answers `{}` (since 11 Dec the
  host's launcher sends the word to the master in direct mode too, for the code below).
- The restarted game is registered with `continues: {game_id, secret}` of the game it continues. When the master
  still has that game (live, or ended at most `limits.ended_keep_s`, 60 s, ago) and the secret is its own, the new game
  gets the old game's code unless another live game holds it now (then a new code, as when the old game is no longer
  kept); a wrong secret is refused (403) and makes no game. A live old game hands its code over: its later end leaves
  the code with the new game.
- A game whose host sent `resync` with the first word `2` (`2`, `2:...`; "saved, every client ends now") is marked:
  after its end (delete or heartbeat loss) it stays findable for `continues` `limits.restart_keep_s` (10 min) instead
  of 60 s, and its code stays reserved (`Master.reserved`: no other create gets it; a lookup answers 404 `not_found`
  until the restart holds it, and the joiner retries). The launcher's restart comes 60..150 s after the old round's
  end. An unmarked game is forgotten 60 s after its end, as before.
- Every create answer of such a master carries `rejoin: 1`, the capability the launcher checks before it relies on
  either. Both directions stay compatible: a 0.26.2 client sends neither and is answered as before (one more field it
  ignores); a master before 0.26.3 ignores `continues` (a new code, no `rejoin`) and answers `resync` with 404
  `not_found`.
- Deploy: the master needs redeploying with this commit for either (tests: `RestartAfterDesyncTests` in
  `tests/test_master_api.py`, the real client in `tests/test_netplay_integration.py`).

## Joiner steps and the host's Start (1 Dec)

**The host starts the game.** A full game no longer starts by itself: the host's page enables Start the game once every
player of the common load is ready ("Every player is ready: Start the game when you are."), and only START starts it,
for master games (direct, relay, drop-in: `nethost.wait_for_master_start`) and LAN games (`host_lan`) alike. Joiners
see "Waiting for the host to start." once everybody is ready. The release registers `host_starts: true`
(`MasterClient.create_game`); the master's automatic start (`Master.auto_start_due`) is kept only for games without it,
so hosts of an older release behave as before. Test rigs keep the old behaviour on purpose: `FlowConfig.auto_start`,
set by `x4ls lobby --auto ...` and by `x4ls host` / `x4ls join` (`netcli`, `LobbyOptions.auto_start`).

**A press shows that it took (startbtn-1, 11 Dec).** The owner pressed Start twice, 0.8 s apart: the first press had
taken, but the page showed nothing until the launcher's next state about 1 s later. Start is now always pressable on
the host's page (grey text while not everyone is ready). A press sends START once and at once reads "Starting..."
with "Starting the game: every player loads it in a few seconds." under it, both read every frame, so no page rebuild
is needed. Another press while that lasts (until the phase changes, at most `lobby.START_HOLD_S`, 20 s) sends nothing
(`START_AGAIN` in X4's log). A press before everyone is ready sends nothing and says "Not yet: every player must be
ready first. Waiting for players: K of N ready." for `lobby.START_REFUSED_S` (`START_REFUSED` in the log). The icon:
a click while the last game's launcher is only finishing (its X4 closed, its report still being sent:
`steamplay.lobby_finishing`) now waits up to `FINISH_WAIT_S` (60 s) for it to end and then starts X4. Before this it
said "already starting" and started nothing.

**Several players behind one address.** The master takes 5 requests a second from one address (60 at once) and answers
more with 429 `rate_limited`; that limit stays. `MasterClient._open` asks again after `SLOW_DOWN_WAITS_S` (about 12 s in
all). What the job itself asks (`Flow.while_busy`: its own thread, not the watch, the beats or the steps) then goes on
being asked every 6 to 12 s (`BUSY_WAITS_S`), each wait a quarter shorter or longer, for at most `BUSY_S` (4 minutes);
the page says "The server is busy: waiting, then asking again..." and afterwards what it showed before. A job whose
cleanups run does not wait. For `CROWDED_S` (a minute) after a refusal `LobbyWatch` leaves 2 to 4 s between two looks
at a lobby in which a joiner is not ready yet, and `StepSender` tells a step moving on every 6 s instead of 1.5 s. The
launcher's log has a row at the first refusal and `requests refused before this Start (...): N` at every Start, also with 0
(`netplay.Refusals`): the short waits write nothing else.

**Joiner steps on the host's page.** A joiner's launcher says what it does (`netplay.StepSender`: a new kind of step at
once, the same step moving on at most every 1.5 s, in its own thread for the master, inline for a LAN host):
`lookup`, `download` (`done`, `bytes` [done, total]), `overlay`, `x4`, `ready`, `restart` (the Steam X4 hands over and
starts again), `error` (`why`, at most 80 characters; `Job.failing`). The master takes them at
`POST /api/v1/games/<id>/step` (`{ticket, step}`, a joiner's ticket only, checked by `games.parse_step`) and puts each
in the player's lobby row with `age_s` (seconds since it last moved). A joiner that leaves before the start for its
restart or with an error says so in its leave (`{ticket, step}`), and the lobby answer lists it in `away`
(`[{slot, step}]`) for `AWAY_S` (3 minutes) while nobody holds that slot. A LAN joiner sends `{"step": ...}` lines;
`netlan.GameHost` keeps them the same way (`rows`, `away_rows`). The host's page (`native.step_text`) shows
"Downloading the game 45% (12 of 25 MB)", "Building the game files", "X4 restarting", "Starting X4",
"Loading the world", "Ready", "Join failed: <why>", and "(no progress for N minutes)" after 2 minutes on one step.
A joiner of an older release sends no step (an older master answers `not_found`: the sender turns itself off), and its
row says "Getting ready" as before.

**Deploy (master):** the master needs this commit for `host_starts`, `/step`, `away` and the leave's step. An older
master still works with this release: it ignores `host_starts` (the host asks for the start only after its Start, so
nothing starts early unless the host had said ready), answers `/step` with `not_found` and drops the leave's step.

## Second X4 and restart notices (1 Dec)

The player is told plainly, on the page and before it happens, whenever Silver's Multiplayer Mod closes the player's X4 or starts a
second one (contrib/ferrite-restart-notice).

- **Restart notice** (Steam-started X4: Host, Join, Continue; `steamplay.HostHandOver`, `JoinHandOver`,
  `ContinueHandOver` through `Flow.hand_over_ready(kind=, game=)`): the `restart` phase with `restart_for`
  (`host`, `join`, `continue`, `alone`), `restart_game` and `restart_cancel`. The page's restart view: "X4 restarts to
  host the game", "X4 will restart into the multiplayer profile to host the game "Friday".", "Your single-player game is
  not affected: your own profile, saves and settings stay as they are.", "X4 restarts in 2 s." with the bar
  (`netplay.RESTART_COUNTDOWN_S`, 2 s since 0.26.3, 5 s before; the 'alone' notice 8 s, `CLOSE_NOTICE_S`), **Restart now** (X4 quits at the next
  frame) and **Cancel** (CANCEL: no restart, back to the page). The helper waits for X4 to close only while
  `Flow.restart_pending()`: a Cancel ends that wait, nothing starts and no `X4 RESTART` row is written. The page is
  only in X4's start menu, so no single-player game is open when it restarts.
- **After the restart** the helper starts `x4ls lobby --request ... --restarted "<game>"`; that lobby's state carries the
  sticky field `restarted` ("Restarted into the multiplayer profile for the game "Friday""), one green line under the
  status of the start, progress and game views while it prepares and hosts or joins.
- **At the end of a game** X4 never goes back to the player's own profile by itself. The ended page's "Back to the
  Multiplayer page" restarts X4 in its multiplayer profile; the page says so in a line under it and in the mouse-over
  (Quit X4 only closes it; single-player is Steam's X4).
- **A second X4** (the capture, `netkit.make_session`): beside the page (Host with no kept session, in the Steam X4 and in
  the lobby's X4) the progress view says first `netkit.second_x4_text(...)`: "The mod is starting a second X4 in the background
  to prepare and save a new game for 3 players (about 2 minutes, 6-8 GB of memory)." and that it closes
  itself, with the bar; the restart notice after it starts with "The game is ready.". With X4 closed ('alone') the notice
  says why X4 closes first, and the small window says "Silver's Multiplayer Mod has started a second X4 ... It closes itself."
- **The first game in the background** (`netprep.Preparer`, no longer run by the helper since 9 Dec): its state is `running` with `stage: announced` for
  `ANNOUNCE_S` (10 s) before the capture X4 starts (a stop then starts nothing), then `stage: capture`. The pages show
  `netprep.LINES` as a notice of their own (state field `background`, under the status line of the start view, with the
  bar) and, for `READY_SHOW_S` (10 minutes) after it ended well, "The game is ready. Hosting 2 players with one shared
  company starts at once." When no X4 page is open (no X4 runs, the page not heard for `PAGE_SEEN_S`) a small window of
  Windows' own says it while the capture runs (`NetHelper.prepare_notice`, `netprep.NOTICE_TEXT`) and closes at its end.
- Preview: `tools/dev/page_preview_states.json` has `restart-host`, `-join`, `-continue`, `-alone`, `idle-second-x4`,
  `idle-game-ready`, `preparing-second-x4` and `hosting-restarted` (a `--preview-pipe` preview quits X4 at the first
  restart state, as at the last one).

## Zero restarts (26 Nov)

A session must never run in the player's own profile: it would load the gate and the session scripts into their
single-player game, and its autosaves and settings would land there. So every multiplayer path starts X4 in its
multiplayer profile, on the Multiplayer page, with a kept session's files (`LobbyBackend.default_form`), and takes the
hosted or joined game in place. A Steam-started X4 (the player's own profile) keeps its one restart.

**Where Silver's Multiplayer Mod starts** (all `helper.pyw --play`: X4 in its multiplayer profile on the Multiplayer page, the helper
started first when none runs):
- the desktop shortcut "Silver's Multiplayer Mod" and the Start menu's "Silver's Multiplayer Mod" and "Silver's Multiplayer Mod (play)" (the installer); an entry of the
  Start menu pinned before 0.29.9.4 has no argument, which a release takes for the same click. Each such start writes `a start:`
  into `helper.log` before anything else, and `this start ends here:` with the reason where no X4 follows;
- the Steam library entry "Silver's Multiplayer Mod", a non-Steam game shortcut (`steamlib.py`, `userdata/<id>/config/shortcuts.vdf`).
  Steam reads that file at its start and writes it while it runs and when it exits, so the helper adds the entry, for
  every Steam user of the PC, at the first moment Steam is closed (every 10 s it looks; idempotent: the same name and
  program is updated, never doubled). Its program is the kit's `pythonw.exe`, its options `"<kit>\helper.pyw" --play`,
  the overlay allowed, X4's own icon. X4 started that way gets Steam's app id from the launcher
  (`steam.client_environment`: `SteamAppId=392160`), as every launcher client does;
- the last step of an install with a window (`UILevel > 2`: a double-clicked install has the basic UI, level 3, as
  `LIMITUI` makes it; the older condition `UILevel > 3` never held, so up to 0.26.5 the install ended without a word):
  Explorer opens the installed shortcut "X4 Online (installed)" (`helper.pyw --installed [ProductVersion] --upgrade
  [OLDPRODUCTS]`), so that neither the window nor the X4 its button starts is a child of the installer (the redirection
  guard). The window says the version and where the "Silver's Multiplayer Mod" icon is, and offers "Start Silver's Multiplayer Mod now"; nothing starts
  X4 by itself, a silent install (`msiexec /qn`) shows nothing, and an uninstall nothing;
- Steam's own Play, when the player turns on **"Steam's Play starts Silver's Multiplayer Mod"** on the Multiplayer page (off by default:
  an install never changes how someone's Steam starts X4 by itself). X4's launch options (app 392160,
  `userdata/<id>/config/localconfig.vdf`) become `"<kit>\python\pythonw.exe" "<kit>\helper.pyw" --steam-play %command%`:
  Steam runs the launcher with its own command line, X4 opens in the multiplayer profile, and the page's **Single-player**
  ends that X4 and starts X4 with Steam's command line as it was (the player's own profile: one restart, for single-player
  only). The launcher stays while either X4 runs, so Steam counts X4 as running. The options are written only while Steam
  is closed (it writes that file at its exit): the helper does it at the next such moment, or the Steam X4's page offers
  Restart Steam (X4 closes, `steam.exe -shutdown`, the file written, Steam started again). The options X4 had before are
  kept (`repo/.local/steam.json`) and put back exactly when the switch goes off or on uninstall, also "none"; options the
  player changed since stay the player's. Both files are read and written whole and atomically, Steam's own layout kept
  byte for byte (a copy of each as it was is kept once as `<name>.x4online-backup`). Only an installed kit (its
  manifest and helper.pyw) touches Steam; a checkout and a test's kit never do.

**What X4 reads only at its start, and what it reads at every load** (reports/INPLACE-STUDY-20261126.txt, sections 2
and 3, from X4.exe and two prototype runs): md/, aiscripts/ and libraries/ are read again at every new game and load,
and the md/ and aiscripts/ folders are listed live then, so a new MD or AI script copied in before the session's load is
found. What X4 fixes at its start is the set of enabled extensions with their load order (content.xml), and every patch
path it has once found missing: a patch (of a stock AI script, a library, another extension's script) is looked up by its
path, and a missing path is remembered until X4 exits. The start menu's own game does not remember an MD patch path
(measured: an MD patch copied in later was applied); a game load does. `-seed:` is two fields of GameClient
(+0x218, +0x220) read at every new game and load, before the databases are seeded.

So since 26 Nov (contrib/ferrite-inplace-any) an X4 in the multiplayer profile that waits with one session takes any
session of the same release in place (`LobbyGame.take`, `take_join`, `refusal`): every file of the session's overlay is
copied into its extension (md/, aiscripts/, libraries/ too), the files of the previous session that the new one lacks are
taken out (a patch path X4 had at its start becomes a placeholder `<diff/>`, which changes nothing), its plot copies are
made, its save is staged, and the seed is told (`x4mem.force_seed`: GameClient+0x218/+0x220 written by the launcher,
which started this X4 itself, only when the running image is the pinned build and the code that reads the fields is
the file's; read back). **What still forces X4 to start again:**
- a patch path the running X4 did not have when it started (`starts_late_ok`: not an MD file, not a new AI script): an
  AI or library patch of a session made by another release, a story session's patches of DLC scripts
  (`extensions/<dlc>/md/...`). The release's own AI patch paths (`netlobby.release_patch_paths`: the session defaults'
  `MD_PATCHES` that are not MD) are in every lobby X4's extension from its start, as an empty `<diff/>` where the form
  has none (`netlobby.add_placeholders`, 9 Dec): until then the page alone (an X4 that started with no session's files)
  started again for any real session (the first Host and Continue of a new install, for `aiscripts/build.shiptrader.xml`);
- a story session's load order: its content.xml loads the extension after the DLCs (read at X4's start), so a story
  session and a session without one do not take each other's place. Since 9 Dec the kit notes the game it played last
  (`sessions/last-played.json`: its kept folder and whether it is a story session, `LobbyBackend.note_played`), and the
  next X4 waits with that game, else with a kept game of its kind (host, joined or continued, `netkit.continued_sessions`),
  so a player who keeps playing a story start no longer pays this restart each time (four of six on 9 Dec);
- a seed it cannot be told: another X4 build (the pin checks), a string X4 keeps too short for the text;
- a file X4 holds open (a loaded DLL): only after a session ran, and a lobby ends with its session;
- a drop-in join that is not an early join (more than one candidate slot, or a session without a seed in its recipe).
The Steam-started X4 (the player's own profile) is not changed by any of this.

Drop-in sessions had one more start-time file, `md/native_gate_join_shipyards.xml`. Since 26 Nov every play overlay
carries it (`build_native_gate_overlay.py`; its cues act only on the probe's join events), so a session, a drop-in
session and an early joiner's overlay of one release have the same start-time files (checked offline). A drop-in joiner
is then played by the X4 that waits on the page (`netlobby.InPlaceJoin`, `session.join_running`): the joiner's overlay and
config go into its extension, the page runs them, the probe waits in the start menu for the join save and package
(`hotjoin.EarlyJoin`, the log `x4ls-c<lane>.log`), no X4 starts. When it cannot (`session.NotInPlace`, before anything
was asked of the relay), the page X4 closes and the hot join starts its own as before.

| Flow | rk17 (e405ea7c) | now |
|---|---|---|
| "Silver's Multiplayer Mod" (desktop, Start menu, Steam library), Host or Join, the kit has a kept session | 0 (Start menu "(play)" only; no desktop shortcut, no Steam entry) | 0 |
| ... Host with drop-in slots | 1 (its start-time files differed) | 0 |
| ... Join a drop-in slot | 1 (the page X4 closed for the hot join's own) | 0 |
| ... the kit has no session at all (a CI release, nothing hosted or joined yet) | 1 | 0 since 9 Dec (the release's patch paths as empty `<diff/>` from X4's start); 1 before |
| Steam's Play, the switch off (default), Host or Join from its Multiplayer page | 1 | 1; the first notice says that the mod skips it |
| Steam's Play, the switch on | - | 0 (X4 opens in the multiplayer profile); Single-player 1 |
| The installer | - | X4 opens on the Multiplayer page when it finishes (then 0) |

**Uninstall** (not an upgrade: MSI `UPGRADINGPRODUCTCODE` unset): `helper.pyw --remove --uninstall` takes the library
entry out, puts X4's launch options back (Steam is closed first when they are the mod's, so that it does not write
them back at its exit), takes the menu out of X4 and removes the game views in `<game drive>\x4ls-lanes` (for Steam's
X4 and for the folder the player chose, also when X4 has gone from it: `game.known_folders`) with the launcher's own
`game.remove_view` (links unlinked, never entered; a view an X4 runs from stays). The desktop and Start menu shortcuts
go with the installer's files. An upgrade only stops the old helper, so the switch and the library entry stay.

**Install, upgrade and uninstall without questions (1 Dec, contrib/ferrite-msi-uninstall).** A player's upgrade from a
26 Nov build to 0.23.0 stopped twice at "Files in use: Python ... close applications" (Restart Manager, once for the new
installer and once for the old one's removal, because the helper held the kit's files), then failed with "Error 1310/1304
writing to file ...\master.json / release.json"; since the old kit was removed first and on its own (RemoveExistingProducts
before InstallInitialize), Cancel left nothing of the mod at all and X4's Steam Play pointing into a folder that was gone
("the system cannot find the path specified (0x3)"). The write error: master.json was there but not the old product's
file (the 26 Nov kit did not ship it), and Windows Installer, overwriting a file it does not own, copies that file's owner
onto the new one; that owner (Administrators, from an elevated program) cannot be set by the user's installer (seen in
the rollback: system error 1307, ERROR_INVALID_OWNER), after which the cabinet stream was broken for the next file too.
Since then (`tools/make_playtest_msi.py`):
- `StopRunning` (before InstallValidate, in install, upgrade and uninstall): the installed kit's own
  `python\pythonw.exe` (found by AppSearch, property `KITPYTHON`; no kit Python on disk: the action does not run) with a
  short, readable `-c` program in the command line (`make_playtest_msi.stop_code`): it runs the installed helper's own
  `--stop` (waited for up to 45 s), then ends every process whose executable lies in `%LOCALAPPDATA%\X4 Online`
  (never by name or command line). Windows then finds nothing in use; `MSIRESTARTMANAGERCONTROL=Disable` as well.
  Until 0.26.5.9 it was Windows PowerShell with a hidden window, a policy bypass and a base64-encoded script: an
  antivirus heuristic (16 Dec, a player's report) blocked that shape, so since 0.27.0 no custom action starts
  PowerShell or any other script host. An upgrade from 0.25.x..0.26.5.9 still runs the OLD package's PowerShell
  `StopRunning` once, inside its own removal (Windows runs the installed package's uninstall as it was built); its
  result is ignored and the new `StopRunning` has ended the kit's programs before.
- The old kit is removed inside the new install's transaction (RemoveExistingProducts after InstallInitialize): a failed
  install puts the old kit back.
- **A version with the old name under it (1 Jan 2027, `make_playtest_msi.Product.old_names`).** Shown name and folder are
  two fields: the folder, the registry keys, the upgrade code and the component ids never changed. The icon on the desktop
  (Permanent, so the old removal leaves it) is looked for under both names before anything is removed; the component that
  makes the new one takes the old one away (RemoveFile on install): one icon, never two, and none for a player who deleted
  it. The entry in Steam's library gets the new name in its place and keeps its id, with the player's own picture and
  collections (`steamlib.names_of`, `id_name`); uninstall, repair and "Start now" know both names.
- RemoveFile rows: every installed folder (ready-made sessions and repo\.local apart) is emptied before the install writes
  and at the removal, and the `__pycache__` beside .py files goes too: no install overwrites a file it did not put there,
  and an uninstall leaves only repo\.local (logs, steam.json) and the sessions the games made.
- The removal (`helper.pyw --remove --uninstall --ui [UILevel]`, `steamplay.fix_steam`) takes out every X4 launch
  option that starts a helper of the mod (`helper.pyw --steam-play`, any path, recorded or not; what the player put after
  `%command%` stays) and every "Silver's Multiplayer Mod" library entry whose program lies in the kit folder, for every Steam user. While
  something is left and Steam runs, Steam is closed (twice at most), the files written, and Steam started again (Explorer,
  `steam://open/main`); when it does not close, a message box says what to clear (not for msiexec /qn). Log:
  `%TEMP%\x4online-removal.log`.
- Start menu: "Remove Silver's Multiplayer Mod" (`msiexec /x [ProductCode]`) and "Silver's Multiplayer Mod (repair Steam Play)" (`helper.pyw
  --fix-steam`: the same Steam cleanup without uninstalling).
- `tools/X4-Online-repair.ps1` (a release asset, no Python; the player right-clicks it, "Run with PowerShell": a plain
  script, no wrapper, no `iex`, no policy switch in our text; until 0.26.5.9 it was `X4-Online-repair.cmd`, a cmd +
  PowerShell file that fed itself to `iex` with `-ExecutionPolicy Bypass`, the shape antivirus heuristics flag): for a
  broken install or removal. It ends the helper, removes a registered copy of the mod with its own uninstaller, closes Steam, removes
  the launch options that start `helper.pyw --steam-play` and the library entries of either name (a copy of each changed
  file as `*.x4online-repair`), starts Steam again, and, when the mod is not installed, removes its leftover shortcuts,
  its start-with-Windows entry, the menu extension in X4 and repo\.local\steam.json.
Proven on the Windows laptop (1 Dec, Steam running, the switch on, the helper running): upgrades from the 26 Nov build
(/qb), 0.22 (/qn) and 0.23.0 (/qb) without a dialog; uninstalls by msiexec /x (full UI), the "Remove X4 Online" entry
and /qn: X4's launch options and library entries gone, Steam restarted, no shortcut, menu extension or lanes left; the
repair script on a registered 0.23.0 whose python\ and helper.pyw were deleted.

**Release notes text:** Install the MSI: X4 opens on the Multiplayer page when the installer finishes. Later, start it
from the "Silver's Multiplayer Mod" icon (desktop, Start menu) or the "Silver's Multiplayer Mod" entry in your Steam library: hosting and joining
there need no restart. X4's own Play in Steam starts your single-player game as always; its Multiplayer page still
works (X4 restarts once into the game), and the page's "Steam's Play starts Silver's Multiplayer Mod" makes Play open the mod
instead (Single-player is then one click on that page).

Not yet run live (26 Nov: the user's test of rk17 held every X4 slot): the Steam library entry and the launch options
on a real Steam (DRM, the overlay, cloud saves: X4 runs with Steam's app id in its multiplayer profile, which Steam Cloud
does not sync, and the player's own profile is not touched), the installer's last step, the uninstall, and a drop-in
join played in place. Unit tests cover them on copies of Steam's files and with fakes for X4 and the relay.

## Chat between the players (27 Nov)

The in-game chat (`tools/dev/native_gate_chat.lua`, `native_gate_chat_core.lua`; docs/PLAYTEST.md "Chat") travels the
lockstep input path, not a side channel: a line is cut into parts of at most 48 bytes, one part per tick in its sender's
input blob (section 0x43 of the input container, docs/LOCKSTEP-REGISTRY.txt section 5), and every client applies the
parts of a tick together. Why that path:
- **Every path carries it already.** The relay forwards blobs opaquely, so the host's relay (direct, a mapped port,
  LAN, Tailscale) and the master's relay carry chat without a change to the relay, the master, the wire or the relay
  datagrams; wire crypto seals it with the inputs. A side channel would have needed a new datagram in the relay, in
  both gates and in the master's deployed relay, and a reply path for the lines.
- **The same lines in the same order on every client,** at the same tick; so the join package carries the last 8 lines
  (the `chat` provider of the join core: every saver writes the same text) and a drop-in player sees them, then every
  line after its save tick as it replays.
- **Never in the simulation.** The section is presentation only: the multiplexer hands it to the chat and leaves it out
  of its receipt, so the declared digest of a tick is byte for byte the one without chat (tests/test_native_gate_chat.py
  runs three probes with and without chat and compares the digest data), nothing reaches MD, the runtime IDs or the
  simulation's RNG, and a client without the section skips it.
- **Costs:** a part goes only in the room the simulation's sections leave (after every one of them), at most 52 bytes
  of a slot's 240, and only while a line is sent: a 200-character line takes 5 ticks (170 ms at 30 Hz) after the usual
  input delay. Lines wait while the session is paused for a join's handover.
System lines: a drop-in player's handover (the join record, the same tick everywhere), a player that left (gone from the
in-session lobby state's `players`, the launcher's own list), dropped (the relay's drop mask in the permits), and the
session's end on this client. Death lines ("Lior was killed by Xenon M", "Tobi was killed by the Tide"; docs/PLAYTEST.md
"Chat") need no sender at all: every client writes them from the same simulation facts at the same tick (the gate's
death pass and X4's KillEvent of the ship), so they cost no input bytes and ride every path alike. Names are each player's own (`native_gate_chat_name`, `/name`, else "Player K"); no name
leaves the session (the master and the lobby never see them).

## Problem reports (1 Dec)

Players send everything the developers need after a desync, a stop, a crash or a failed host or join, without finding
folders: by hand with **Send report**, and automatically after every game (on by default).

**What a report holds** (`src/lockstep/launcher/report.py`, `collect`): `.local/helper.log`, `helper-lobby.log`, the
newest two game folders of `.local/runs` (the session running now first: `launcher.log`, `summary.json`,
`desync-status.json`, `desyncs.log`, `errors.log`, `relay.log`, `native-barrier.json`, each client's X4 log and
`x4lan-crash.txt` and census records `x4lan-census-*.txt`), and while a session runs the X4 log as it is now and the
running X4's census records (`live/client<k>/x4lan-census-t<step>.txt`, from the profile: x4ls copies them into the game
folder only at the end; a report by hand during a game had none before 3 Dec, and a desync could not be pinned without
them). Only `.log`, `.txt` and `.json`; never a save
(`.xml.gz`), never `netplay/` (the session's files), `saves/`, `installed/` (the session's config with its relay token),
never anything of the player's own X4 profile. A text file over 6 MB keeps its first 1 MB and its end; a
`native-barrier.json` over 2 MB keeps the rows around the first desync; the zip stops at 20 MB (the least useful files
are last). `report.json` in the zip names the release, the game id and slot, what prompted it, the note, every file
with its size and what was cut or left out, and what was taken out.

**What is taken out first** (`Scrubber`): the Windows user name (the profile path, any `Users\<name>`, `/home/<name>`,
`/Users/<name>`, `Documents and Settings\<name>` path in any spelling, %-encoded too, and the name alone), the PC's name,
Steam ids, e-mail addresses, tokens, secrets and tickets, join codes (`<code>`) and LAN invites (`<invite>`), every
public IP address but the master's (each becomes `ip-1`, `ip-2`, ... so that one address stays one name) and since
16 Dec the home network's addresses too (10.x, 172.16-31.x, 192.168.x, 169.254.x, 100.64-127.x, IPv6 fc00::/7 and
fe80::/10 become `lan-1`, `lan6-1`, ...; loopback and the master stay). The pseudonyms of one game's reports are kept
on this PC (the queue entry), so a relay row and a probe row of one report, and the parts of one desync report, still
match. Players' names (16 Dec): the lobby's slot list, this PC's own name (the page's, the Steam display name) and the
names the gate's rows give by slot (`CHAT_NAME_TOLD`, `CHAT_ARMED`) stay while the one switch "Send logs and problem
reports" has the names on (the default); off, they become `slot-K` (a name without a known slot:
`name-1`) wherever they show; a company's name in `COMPANY_NAME` rows becomes `company-K`; the host's typed game name
`<game name>`; `native_gate_chat_name` in a config block `'<player>'`. summary.json and report.json go through it too.
The players' chat (`chat.log`, and the names and lines of the chat rows in the X4 logs) goes into no report, by itself or by
hand (until 1 Jan 2027 "Chat names: included" put it into one sent by hand).

What a report sends, and whether it is scrubbed:

| file | scrubbed |
|---|---|
| report.json (meta, the note, the file list), summary.json, machine.json, the session profile's settings files | yes |
| helper.log, helper-lobby.log, a game folder's launcher.log, relay.log, desyncs.log, errors.log, desync-status.json, native-barrier.json, x4lan-crash.txt, other .log/.txt/.json/.tsv | yes |
| the X4 logs (engine-output.log, its window around the desync, the whole log `.log<k>.xz` after the zip) | yes |
| census records (x4lan-census-*.txt), the desync rings (x4lan-*-ring.txt, x4lan-hits.tsv) | yes |
| session/config.lua.append, session/play-recipe.json, session/session.json (part 3) | yes |
| chat.log | never sent |
| the other players' records a host forwards (hostreports) | stored as they are: scrubbed on their own PCs |
| part 3: `save/desync-t<T>.xml.xz`, `base/session-save.xml.xz` | no: the player's game |
| part 3: `journal/native-inputs.jsonl.xz` | no: the inputs as applied (with the chat section) |
| after a game, with "Send save & inputs for replay tests" on (the default): the save it started from, play-recipe.json, session.json, native-inputs.jsonl | no: sent as they are (the inputs with names and chat); relay.log beside them: yes |

**What a save holds** (sent as it is in a desync report's part 3): the player's world. Its header names the save, its
date, the play time, the in-game character's name, the money, the DLCs and a game id X4 made for this game; the world
holds every name players typed in the game (the company and faction names of a factions game, ships, stations, trade
rules, the logbook). A scan of test saves found no account id, no path and no address in one. The input journal holds
every slot's inputs as applied, the chat lines and the names players chose among them (the chat travels as an input
section).

**What a report says about the PC** (3 Dec, `src/lockstep/launcher/machine.py`). Every report, by hand, at a game's end
and each desync part, starts with `machine.json` and the session profile's settings, so that two players' PCs can be
compared (`tools/dev/fetch_reports.py game <id>` and `machine <folders>` print them side by side and mark what
differs). The PC's facts are collected once when the helper or the lobby starts, in a thread at the lowest priority,
into `.local/machine.json`, and again when that is a day old or the X4 folder, the release or the gate changed
(`X4MP_MACHINE_INFO=0` turns this off): registry and Win32 calls (no WMI), CPUID in a child Python; nothing of it runs
during play. A report reads only that cache and cheap files: the game folder, the head and end of the X4 log, the
session profile's `config.xml`. The fields:

- `schema`, `made` (when the report was made), `collected` (when the PC's facts were; `missing` says why there are
  none, as in a report sent before the first collection ended).
- `hardware.cpu`: `brand`, `vendor`, `family`, `model`, `stepping`, `physical_cores`, `logical_cpus`,
  `x4_native_workers` (the gate's `WORKER_LAYOUT` row: the workers X4 counted), `features` (`sse4_1`, `sse4_2`, `avx`,
  `avx2`, `avx512f`, `fma3`, and their `source`: `cpuid`, `windows` or `proc`);
  `hardware.memory`: `total_mb`, `available_mb`, `commit_limit_mb`, `page_file_mb`, and `memory_now.available_mb` when
  the report was made; `hardware.gpus[]`: `name`, `vendor`, `driver`, `driver_date`, `vram_mb`;
  `hardware.displays[]`: `width`, `height`, `refresh_hz`, `bits`, `primary`, `adapter` (the GPU's name).
- `os`: `system`, `name`, `edition`, `version`, `build` (Windows), or `name` and `kernel` (Linux), `wine`, `host`,
  `kernel`, `proton` under Proton; `locale` (`name`, `decimal`, `thousands`), `utc_offset_min` (the offset only, no
  time zone name), `python`.
- `x4`: `found`, `exe_build` (the X4.exe build the gate knows: name, number, Steam build), `exe_size`, `steam_build` (the
  appmanifest's), `steam_library`, `dlcs` (id: version), `extensions[]` (`id`, `name`, `version`, `enabled` of each other
  extension in the X4 folder), `log` (the X4 log's `X4_BUILD` row, X4's version, the gamestart, `WORKER_LAYOUT`).
- `mod`: `release`, `gate_sha256`, `defaults` (the gate's `DEFAULTS` row: version, applied, explicit, off, skipped,
  their keys, the stack digest).
- `settings`: `config` (every setting of the session profile's `config.xml`), `session_config` (the ones the session
  sets, `ownsettings.SESSION_CONFIG`), `files`; the file itself as `settings/config.xml`, and `settings/inputmap*.xml`
  when under 64 KB (`left_out` names a larger one). Only of a launcher's disposable profile (458xx), never of the
  player's own X4 profile. Without the player's name a control profile's name goes from the file, and a file he named himself
  is `inputmap-other`, here and in every row that names it (the own settings' note in `launcher.log`).
- `network`: `relay_status` (the relay's `k`, `pilot_delay`, `lookahead`, `adaptive`, `epoch`, `stalls`, `dropped`,
  `clock_splits`, `rtt_p90_ms` per slot, `tick`; the host only), `relay_plan` (its first and last `PLAN` row), `rtt_ms`
  per slot (n, min, p50, p90, max) and `jitter_ms` (p90 - p50), `pongs`, `late_pongs`, `path` (direct, relay, lan),
  `forwarding` (whose relay forwards the steps), `input_delay_ms`, `planned_ping_ms`, `client` (this X4's
  `ADAPTIVE_PLAN` and last `ADAPTIVE_SCHEDULE`: k, pilot delay, kmax, pings, resends, stale, duplicates, gaps),
  `peer_links`.
- `session`: `game_id`, `slot`, `players`, `role` (host or join), `start`, `universe`.

Never in it: serial numbers, UUIDs, MAC addresses, hardware, device or PNP ids (the GPU's registry key is read for its
name, driver and memory only), monitor names, disk names, IP addresses, the user's or the PC's name, the user folder's
path, the X4 folder's path, the Steam account. Every text goes through the Scrubber above and a MAC pattern, keys that
name an identifier are dropped, and the zip's Scrubber runs over it once more.

**The page.** Requests: `REPORT|<names 0/1, no longer heeded: the chat stays out>|<why>|<note>` (why: `manual`, `error`, `ended`, `desync`, `session`; the
note at most 150 bytes), `COPYREPORT`, `SENDALL|<0/1>` (the one switch; `AUTOREPORT|<0/1>` and the other three
of before are still understood), `REPORTNOTICE`. Send report with its note box is in the Multiplayer settings, on the error view
(a failed host or join offers it at once), behind Send report on the page during a game and on its ended view (a stop, a probe error, Leave). State
fields (sticky, so they survive the phase): `report = {state = 'sending'|'sent'|'kept'|'there'|'saved'|'failed', code, what, linked,
name, why}`, `reports_others = {{slot, kind}}` (other players of this game who sent one), `trouble = {kind = 'desync',
tick}` (the relay's first digest mismatch), `report_auto = {on, notice, text}`, `report_all = {on, left}`, `report_last = {code, kind, auto}`.
A sent report shows its code (R-7KQ2, also put on the clipboard) and what was sent; without an answer of the master the
zip is saved on the Desktop (Windows' known Desktop folder) and Explorer shows it.

The button says "Sending..." from the press on, by the page itself (28 Dec: it waited for the launcher's state, which the
page in a game reads every 150 pictures, up to 5 s): `UI.report_press` / `UI.report_now` in native_gate_lobby.lua. The page
then looks every 30 pictures, never takes an earlier report's code for this one's, and frees the button after 90 s without
any word from the launcher. The X4 log has one row for each change: `MP_MENU_REPORT page=sending`, then `sent`, `kept`,
`saved`, `failed` or `silent`.

While it is made and goes out `report` says how far it is (`step`: `making` with `doing`; `sending` with `sent` and `size` in
MB; `answer`, everything is out), once a second at most; a second press is answered on the page (`again`), one report goes at
a time. What the launcher sends of itself (pieces, desync parts, whole logs, replay files) stands back meanwhile. The zip lies
in the queue before its first byte goes, so none is lost: a line that stands for 30 s, a server without an answer 60 s behind
the last byte, a line so slow that after 3 minutes more than 5 would be left (15 minutes in all at the most), or a launcher
that ends leaves it there (`kept`, with `slow` or, at the next start, `waiting`), it goes by itself while no game runs, and
the page then shows its code. None comes twice: the server keeps nothing of half a file, and when all of it was out without an
answer the queue first asks the server for the reports of that game (it is there: the page says `there`, without a code). A test's slow line: `X4MP_REPORT_RATE` (bytes a second).

**One game's reports link together.** A host or join job names its game (`Flow.game_seen`: the master's game id, this
PC's slot; kept in `.local/netplay-last-game.json` for 6 hours, so a report after X4 started again still links). Every
report carries it. The others learn of it: the master's lobby answer carries `reports` (slots and why, no codes) and
`desync` (its relay's first mismatch), and after the game the flow asks `GET /api/v1/reports/game/<id>` every minute
for two hours. The page then says "Player 1 (host) sent a problem report for this game: send yours too", and the chat
writes one line for it (and one for a desync) pointing at Escape, Multiplayer session, Send report. A host whose own
relay runs (direct, LAN) reads its `desync-status.json` for the desync line.

**Automatic reports.** After every game (`netlobby.run_once`, once `finish` has written the folder: `Flow.game_over`,
kind `crash`, `desync`, `stop`, `error` or `ended` from the result; `crash` needs a crash note that tells of one: an X4
exit other than 0, or a line other than `CRASH_FIRST_CHANCE*`, which X4 or a guarded gate read may have handled, and the step watch's `STEP_HANG*`) and after a failed host or join (at most one in 10
minutes), the same bundle without the chat is made into `.local/reports/queue/` at the lowest thread priority. A
sender sends the queue when nobody plays on this PC (this flow's session, that of the program's newest round, or, for the
helper, its mirrored lobby or any living launcher of this version of Silver's Multiplayer Mod: that one sends then, on its page), every
5 minutes and at once after a game (the desync report's parts alone go while the game runs, throttled: below); a report
the master does not take waits 5 min, 15 min, 1 h, then 4 h between
tries, and one older than 7 days is dropped. A file being sent is renamed `.sending`, so the helper and a lobby on the
same PC never send one twice; a report being made is `.making` and becomes `.zip` only after its `.json` is written, so
no sender drops one half made (a `.zip` without its `.json` is dropped only after 2 minutes). The setting "Send logs automatically" (since 1 Jan 2027 a part of the one switch "Send logs and problem reports") is ON by default from 0.27.0 (the owner's word, 15 Dec: the mod is pre-alpha
and the reports are how problems are found; from 0.26.5.1 to 0.26.5.x it was off unless the player turned it on). It
is on the Multiplayer page; off, nothing is made or sent but by Send report. `.local/report-settings.json` holds
`version` (2 since 0.27.0) and `send`: a file below version 2 (0.26.5.x wrote `send: false` at every save, the default
as well as a click; releases before 0.26.5.1 wrote `auto: true`) is read as on, for every player at the update, also
one who had turned it off by hand, and is written back at once at version 2; from then on `send` is the player's own
switch and an off is kept across updates. The older key `auto` is dropped. Only where there is no file at all are the
defaults in force: a damaged or empty file turns every report switch off until the player sets it, and so does one that
does not open (another program has it), until it was read; nothing is written over it before that. Automatic
reports queued while it was off
wait on disk (sent once it is on, dropped 7 days after they were made). Only the players' installed launcher (its
code a release kit's `repo/`: `release.json` beside it, no git checkout; `netplay.installed_launcher`) sends by
itself: every other one (a development checkout, a tree pushed to a test PC, a playtest kit) is a test launcher and
sends nothing by itself, whatever the setting (the file keeps the player's value). The environment variable
`X4MP_AUTO_REPORTS=0` does the same in any launcher (the rigs of `tools/dev` set it for every launcher they start:
`tools/dev/rigenv.py`, so a rig that runs a release kit's own launcher is quiet too); `X4MP_AUTO_REPORTS=1` turns
automatic reports on in a test launcher (a rig that tests reporting, against a test master). A test launcher never
sends an automatic report to a master that a release kit's `master.json` names (the kit it plays with, or the kit
around its code; compared by the kit's own value): it logs `test launcher: automatic report not sent` instead.
No start-up line about it (the owner: no banners at a start): the setting's own tooltip says what is
sent (that game's logs and report, with personal paths and addresses removed; the player names and the save with the inputs have switches of their own), to whom (the developers), that it is on by
default and how to turn it off. The last
automatic report's code stays on the page ("Last game's logs: R-...").

**The desync report (3 Dec).** At a game's first desync every player's launcher sends a report of its own at once,
while the game runs, the joiner's as well as the host's (no Send report needed; "Send logs automatically" off: nothing,
the page and the chat ask for Send report as before).
- *Seen within seconds on every PC.* The sync view (`native_gate_syncview.lua` `M.note_out`, on in every session) writes
  `SYNCVIEW_OUT first=<step> compared=.. mismatches=.. diverged=.. digests=<slot:hex,..>` once when the relay's NGSYNC
  names a first differing step; the launcher reads its own X4's log (`session.Options.client_hook` -> `Flow.client_line`,
  also for drop-in joins). The host's relay (`relay_hook` -> `Flow.relay_line`: its DESYNC notice), its
  `desync-status.json` and the master's lobby answer (`desync`) start the same report; whichever comes first, one report
  per player per game (`Flow.trouble_desync`). Not when no game runs here (the game-end report has it).
- *Two small parts* (`report.collect_desync`, `Flow.desync_main`, kind `desync`, the query's `part` and `tick`): part 1
  five seconds after the desync is seen: the census records before the first differing step (the last two: the census
  agreed there) and any at or after it already written, the X4 log's start (256 KB) and 6 MB from the line in which X4
  wrote the split down (`DESYNC_RECORD first=N`, `report.offset_of_record`): the ships' rows of the steps around it are
  there, and the rings dumped behind them go out first when room is short (`report.RECORD_DUMPS`, named in the window's
  mark and in `report.json`; the whole log has them). A log without that line, and part 2: the rows around the step, 40 %
  before it (`report.log_window`, a binary search on the rows' `tick=` fields, so a log of hundreds of MB costs a few
  reads). Then the crash note, the game folder's small files (`launcher.log`, and on the host `desync-status.json`,
  `desyncs.log`, `relay.log`, `native-barrier.json` reduced to the rows around the first mismatch), the sync view's row
  and how it was seen (`desync` in `report.json`). Part 2 once the next two census captures after the step are written
  (at most 7 minutes): those records and the log around the first of them (`follows`: part 1's code). The census keeps
  only its last 8 captures, so a game that runs on for minutes after a split would have lost them by its end. Each part
  is at most 8 MB (about 1.5 MB in practice) and goes through the queue: made at the lowest thread priority, uploaded at
  24 KB/s at most (`masterclient.Throttled`; since 0.29.9.6: a far player's line of 1 Mbit/s carries the game as well), tried once more after 45 s, else sent after the game like any auto report.
- *Shown to the players.* State field `trouble = {kind = 'desync', tick, report = 'sending'|'sent'|'later', code}`; the
  chat writes one line once the code is known: "Out of sync at step 5891 - a report was sent (code R-7KQ2). Tell us this
  code." (`later`: "a report was made; it is sent after the game"; still sending after 90 s: without the code). The
  session page's notice says the same; COPYREPORT copies that code; the others' reports no longer ask "send yours too".
- *The first unlike step's world files* (`firstworld.py`, 31 Dec). X4 keeps its last eight world files (census records), so in
  a game that plays on for hours after a split the file that names the unlike thing is gone when somebody presses Report;
  the parts above hold it only where "Send logs automatically" is on. So every PC of the game, whatever that switch says,
  copies two of its own world files into the round's game folder when it first hears of the unlike step
  (`Flow.trouble_desync`, and a split the split rule calls real behind one that healed): the last count before the step and
  the first at or behind it, waited for if X4 has not written it yet (`client<k>/x4lan-census-first-t<step>.txt`). A report
  by hand takes them whole, behind the logs and before every other world file. The wait ends with the round
  (`Flow.session_over`): a Resync in place keeps the same X4, whose next world counts from step 1 again. A round keeps two
  pairs at most, each round in its own game folder, of which a report takes the newest two; 24 MB a file at most; nothing
  runs while the game is in step. `fetch_reports.py game` reads them as any world file.
- *No duplicates.* The game-end report is sent as before, with `follows` (the parts' codes) and without the census
  records and the log window the parts took (`Sources.census_skip`, `window_sent`); a game that ends before part 1 is
  made sends only the game-end report, which then has the census around the step and the log window
  (`engine-output-desync.log`). Since 0.29.9.6 part 2 is made without the whole log and waits in the queue for the game's end
  (`Flow.DESYNC_PART2_IN_GAME`), whose report has the whole log. Before: one report per player per desync and game: part 1, part 2 when the census after it came,
  and the game's end.
- *The analyst gets both sides.* Every part carries the game id; `fetch_reports.py game <id>` fetches them all, puts each
  slot's census records together (`.local/reports/game-<id>/slot<k>/`) and runs `census_record_diff` slot against slot:
  the first capture the census differs at (exact when the one before agreed), its roots and the objects
  (`fetch_reports.py census <folders>` does the same for fetched folders). `list` shows `part` and the desync step.
- *A forced desync for tests:* `native_gate_test_desync = {slot = K, tick = T, world = true}` (D.EXCLUDED, never a
  default): client K's declared digest carries one more field from step T on; `world` also signals MtGoto on client K
  only at T with a negative distance (its player ship is put 300 m from slot K's ship and an ownerless scout is made
  between them, there and nowhere else: the scout is a real census split; a player-flown ship's own motion is not in the
  census, so the warp alone leaves every capture equal).

**The whole X4 log (3 Dec).** The zip keeps a long X4 log's start, its end and the rows around a desync; the 30600 case
stalled on a friend's report whose log had lost its middle, the EVENT_RNG rows where that client fell behind. So every
report now sends the whole X4 log after its zip (`report.pack_log`, `send_entry`):
- *What.* The game's X4 log of this PC: the running X4's (`live/client<k>/engine-output.log`) or, after the game, the
  game folder's copy (`runs/<game>/client<k>/engine-output.log`, the same bytes). The automatic desync report's part 2
  has it from its first byte to the moment part 2 is made; the game-end report goes on from there (`start` > 0,
  `follows`), so nothing goes twice. A report by hand has the whole log as it is then.
- *Scrubbed as the zip* (the same `Scrubber`; an address keeps its `ip-N` name in the zip, in the log and in the next
  report of the game: the names travel in the queue's `.json` on this PC only; no chat in automatic reports).
- *Compressed* with xz preset 1 (`LOG_PRESET`): a real 55-minute session's log of 359 MB became 25.8 MB (13.9x; gzip -9 8.3x, xz -3
  14.8x at a quarter of the speed). Read, scrubbed and compressed in 256 KB blocks at the lowest thread priority
  (about 5 MB/s; that log takes about 70 s), the last line X4 is still writing left for later.
- *Capped.* At most 64 MB compressed (`LOG_PACK_MAX`, a log of about 900 MB): past it the log is packed again with the
  gate's rows only (every row with `[X4LAN]`: EVENT_RNG, WORLD_HASH, WORKER_LAYOUT, X4_BUILD, the probe's; mode `rows`;
  a player's session of about 4 h still fits); should even those pass the cap (a lab log with every probe on: the 1.8 GB
  lx13a log has 2.56 million of them), its status rows only (`STATUS_ROWS`: EVENT_RNG, WORLD_HASH, WORKER_LAYOUT,
  X4_BUILD, DESYNC, SYNCVIEW, STOP, SESSION, CRASH, ARMED; mode `status`; `status-cut` if those too pass it: they stop
  there). The zip still has the log's start, its end and the window around the desync. A log larger than 8 times the
  cap is packed full and with its rows in one read.
- *Sent in parts* of 8 MB (`LOG_PART_MAX`) to `POST /api/v1/reports/<code>/log` with the `log_token` the master gave
  for that report (`masterclient.send_log_part`), at 128 KB/s (`LOG_RATE`; the desync part's own rate while the game
  runs), each part noted in the queue's `.json`, so a part the master did not take, a launcher closed or a game started
  (no part goes while a game runs on this PC, but the desync report's own) goes on with the next part later. The zip is
  sent first and on its own (a game's end sends its zip at once, the log follows from the sender), so a report never
  waits for its log. Packed files are `<queue name>.log<k>.xz` beside the zip; a queued log that is not packed yet is
  packed only while its first 4 KB are the same (an X4 started again writes a new one). A master of an older release
  answers no `log_token`: the report goes without its log.
- *On by default.* "Send logs automatically" is on unless the player turns it off (0.27.0; opt-in in 0.26.5.x); off (or `X4MP_AUTO_REPORTS=0`):
  nothing automatic is made or sent (not at a desync, a failed host or join, or a game's end); the page's desync line
  asks for Send report; the whole log of a report sent by hand still goes after it (the same queue, its entry marked
  `manual`).

**At every autosave (27 Dec, 0.29.6).** Until then a report went at a desync, at a fault and at a game's end: who lost power,
whose launcher died or who just quit sent nothing. Now the launcher sends what is new in its X4 log while the game runs
(`src/lockstep/launcher/savereport.py`; the switch is "Send logs automatically", nothing else):
- *When.* The X4 of every player writes the autosave's rows (`PERIODIC_SAVE .. saved tick=N`). The piece goes 30 s (slot 1)
  to 90 s (slot 8) behind it, every slot at another moment, and at most one piece in 10 minutes whatever the interval.
  Autosave off: the piece at this PC's own end alone.
- *What.* The first piece makes the round's report, kind `session`: the PC, the settings, the session, `summary.json`; no log,
  save or census in its zip. Then every piece is one more log of that code: the X4 log's whole rows since the last piece's
  end, and behind them the new rows of `launcher.log`, `relay.log` and `x4lan-crash.txt` as `[@<file>] <row>`. Its name has
  its bytes (`runs/<run>.<6 digits of the log's sha>.<from>-<to>/client<k>/engine-output.log.xz`). The same `Scrubber` for
  every piece, with the names and addresses the pieces before it taught; a row X4 still writes waits for the next piece, so
  no word is cut in two.
- *Never felt.* A launcher thread at the lowest priority, 24 KB/s at most (`savereport.RATE`), never within 20 s of an autosave's row.
  Before every block it asks (`Gate`): a resync, a join, a save or a join's files on their way (`savereport.upload()`), or a line
  whose delay grew (`LineWatch`: the lobby server's UDP echo every 2 s; more than 30 ms and a third over its rest value)
  hold it; held for 2 minutes in all it is given up.
- *No loop.* A piece the server did not take is thrown away; the next one starts at the same byte.
- *This PC's own end.* X4 says that its game has ended (`SESSION_ENDED`, whatever the cause but a resync: a lost line, a stop,
  Leave) and waits on its ended page. What is new goes 20 s later (`ENDED_S`) whatever the ten minutes say, also without an
  autosave before: the game-end report is made only when the player leaves that page, and who switches the PC off there sent
  nothing of how it ended. Once a round. The end's own mark in the resync's timetable (`stopped`) holds neither it
  nor the queue once the player has left the page, nor the whole logs of a report sent by hand; a resync the host then presses does (`rejoin.resync_heard`).
- *The end sends the rest.* The game-end report and a desync's part 2 name the report (`follows`) and start at the last piece's
  byte; the next piece goes on from the desync's part. A resync's new round is a report of its own (an X4 kept through it:
  from that round's first byte).
- *The reader gets one report.* `fetch_reports.py get`, `game` and `show` lay the pieces, the desync's part and the end's log
  together by their bytes (`ONE REPORT of game .. slot .. run ..`): a double one falls out, a hole is named with its bytes.
- *The server is as it was.* The report goes without the game's id in the master's own field (its note has it, and
  `fetch_reports.py game` finds it there), so no other player's page asks for a report in the middle of a game.

**The master** (`src/lockstep/master/reports.py`): `POST /api/v1/reports?release=&game=&slot=&kind=&names=&auto=&note=`
with the zip as the body (its SHA-256 in `X-X4MP-Sha256`, at most 20 MiB, a zip's first bytes), and for a desync report
`&part=<1..9>&tick=<first desync step>` (kept in `meta.json` and the index; an older master ignores them), 12 an hour per
address (a burst of 8: a desync's two parts and the game-end report of two players behind one address) and 240 an hour
for everyone; answers `{code, size, others, log_token}`. A report's whole log comes in parts: `POST
/api/v1/reports/<code>/log?name=&index=&count=&bytes=&sha256=[&mode=&start=&end=&raw=&lines=]` (the part's SHA-256 in
`X-X4MP-Sha256`, the report's `log_token` in `X-X4MP-Log-Token`: only its sender adds to it; a part at most 8 MiB + 64
KiB, at most 16 parts and 96 MiB a log, 256 MiB of logs a report; `name` is `live/client<k>/engine-output.log.xz` or
`runs/<game>/client<k>/engine-output.log.xz`), 64 parts an hour per address (a burst of 32) and 1200 for everyone, apart
from the reports' limit; answers `{code, name, index, have, count, complete}`. The parts are kept as
`logs/<name>.part<i>`; with the last one they become `logs/<name>` (checked against the whole log's size and SHA-256),
`meta.json`'s `logs` names it (bytes, parts, mode, start, end) and the index has a row of kind `log` (its bytes count as
the report's; not a report of its own). Stored as
`<data>/reports/<date>/<code>/report.zip` and `meta.json` (no sender address), one row in `<data>/reports/index.jsonl`;
the master's own relay files of that game go beside it (`relay/`). Every relay-mode game's relay files
(`relay.log`, `native-barrier.json`, `desync-status.json`) are also kept after the game as `G-<game id>`,
whether or not anybody sent a report (the games folder is deleted with the game). Their caps (3 Dec; were 8 and 32 MiB):
`relay.log` its last 64 MiB, `native-barrier.json` up to 256 MiB (a larger one is left out), `desync-status.json` 1
MiB; a file over 4 MiB is kept xz-compressed (`<name>.xz`; fetch_reports unpacks it). Automatic reports (their logs with
them) and relay files are pruned after 30 days or when they take more than 8 GiB together, oldest first; reports sent by
hand are kept; all reports together stop at 12 GiB. Nothing lists reports over HTTP; `GET /api/v1/reports/game/<id>` names only slots and
kinds of the last day.

**Reading them:** `py -3.12 tools/dev/fetch_reports.py --ssh root@<master> list [--date D] [--release R] [--desyncs]
[--auto|--manual] [--game ID]`, `get R-7KQ2`, `game <game id>` (every report of that game and its relay files), `show
<folder>`: unpacked into `.local/reports/<code>/` with a summary (release, game, slot, why, note, the runs' outcomes and
stops, the first desync tick and the digest parts that differ there, `errors.log`'s first lines, crash notes). The
whole X4 logs are unpacked into `whole/<name>` (`whole/runs/<game>/client<k>/engine-output.log`); a game-end report's
log that goes on from a desync part's is joined with it (that report is fetched too), so `whole/` holds the log from its
first byte; the summary names each log, its size, lines and mode, and a log whose parts did not all arrive. `list` shows
`+ whole log N MiB` beside a report that has one.

### What a desync report needs to be replayed (15 Dec, 0.27.0)

A live report of "constant desyncs" held no world data, no X4 build of the other players and nothing to replay. So
every report now also carries what a replay in the lab needs (design: one table per item, the lane's state file).

**summary.json, in every report** (`src/lockstep/launcher/reportsummary.py`, written beside `report.json`, never cut by
the cap): the release, game, slot, kind and part; this PC's X4 (`x4`: build name and number, `exe_size`,
`exe_sha256` (machine.json now has it: the gate's BUILDS row's, else the file hashed in the cached collection), the
Steam build, X4's version, `language` (the X4 log's `Language:` row, else the profile's config), the DLCs with their
versions and the enabled extensions with theirs); the session's switches (`mod`: the gate's `DEFAULTS_STACK` digest,
its explicit-off and skipped keys, and `config_sha256`, the SHA-256 of the overlay's config block, which goes into the
zip as `session/config.lua.append`: every switch's value as the launcher set it, the relay token a placeholder); the
start and the base save (`session.base_save`: the session save's name, bytes and SHA-256, the same file on every PC
of the game); the game's hot joins and stand-ins (the relay's `RELAY JOIN` / `STAND_IN` / `RESYNC_REJOIN` rows, on the
relay's PC) and its resyncs (the launcher's lines); the first desync step and how it was seen (digests per slot); the
step rate before it (`timing`: the relay's last PACE rows before the step, its HITCH rows of the 1800 steps before it,
this X4's last probe PACE row). The lobby's game tells `Sources.session` (overlay, snapshot).

`fetch_reports.py game <id>` prints the **GAME SUMMARY** first: one line per slot, then what differs between them:
`BUILDS DIFFER` (build, number, size or SHA-256), `X4 VERSIONS DIFFER`, `DLCS DIFFER`, `EXTENSIONS DIFFER`, `LANGUAGES
DIFFER`, `RELEASES DIFFER`, `GATES DIFFER`, `SWITCHES DIFFER`, `BASE SAVES DIFFER`, or "same builds, ...". `summary
<folders>` does the same for fetched folders, and `show` prints a report's own X4, switches, base save and timing.

### Players' logs on the host's PC (11 Dec)

Asked for after a live game: every player's problem data, and its logs in general, sent to the host by itself. A
friend's PC is not reachable, and its half of a desync (its census record) or of its own stop (the failed check's site)
is only in its own logs. So every player's launcher sends its record of a game's problems, and of the game's end, to
the game's host by itself (`hostreports.py`); the host keeps everyone's side of one event in one folder:

    <the host's game folder>/reports/<time>-desync-step<T>/slot<K>-<name>.zip    (every player's, the host's too)
    <the host's game folder>/reports/<time>-stop-player<K>/...                   (that player's own stop, crash, failed start)
    <the host's game folder>/reports/<time>-end/slot<K>-<name>.zip                (each player's game-end record)

**What a record is:** the zip a problem report holds, made and scrubbed on the player's PC (the same Scrubber: user
name, PC name, public and LAN addresses, Steam ids, e-mail addresses, tokens, codes, players' names and the chat are
taken out before it leaves): at a
desync part 1 of the desync report (`collect_desync`: the census records around the step, the X4 log's rows around it,
the relay's and the launcher's small files; 1-3.5 MB, at most 8 MB), sent at once at 24 KB/s while the game runs; at
a player's own stop or crash, a failed start and the game's end the game-end report's zip (`collect`, at most 20 MB)
plus the X4 log's gate rows (`*.rows.log.xz`: the status, desync, stop and timing rows, xz, at most 16 MB), sent once
that player plays no more, at 512 KB/s. Every record has `machine.json` (CPU, cores, memory, GPU, X4 build, DLCs, the
mod's release). Never a save. Nothing goes while a game loads.

**How it travels:** the host's TCP lobby (the relay's port + 1, `netlan.GameHost`), which every player of a direct or
LAN game reached already: one upload per connection, a hello `{"hostreport": {v, game, slot, round, kind, tick, name,
size, sha256, nonce, mac}}` signed with HMAC-SHA256 keyed by the session's relay token (every player of the game has
it; it never crosses this link), then the bytes. The host names the folder and the file itself, takes only a whole zip
with plain relative member names (at most 64 MB, 256 MB of one player in one game), refuses a replayed nonce, and keeps
the games it hosted in the last day in `.local/reports/host-games.json` (a launcher started again still takes their
records). After the game the host's lobby takes records only, for an hour or until the host's next game opens its
lobby. A record the host does not take now waits in `.local/reports/to-host/` and is tried again (30 s .. 10 min) for
a day. **A game on the master's relay** (the host's PC not reachable from outside) sends none: the master stores no
files for a host yet (a later server change: a per-game mailbox a player's ticket writes and the game's secret reads).

**The player's switch:** a part of the one switch "Send logs and problem reports" (until 1 Jan 2027 "Send problem data to the host", `HOSTREPORT|0/1`; kept in
`report-settings.json` as `host`), on unless the player turns it off; its line says what goes where. Off: no record is
made. No start-up line. Sending to the developers stays its own switch (off by default).

**The host's page:** the Problem report section lists what arrived ("From Brightwater: desync at step 16,200, 1.2 MB")
with Open folder (`OPENHOSTREPORTS`). Send report on the host takes the players' records of the game along
(`players/<event>/slot<K>-<name>.zip`, problems first, as far as the 20 MB cap allows): the developers get every side.

**Reading them:** `python tools/dev/host_reports.py <the event folder>` (or the game's `reports` folder): each record's
player, machine and what it holds; at a desync the census records of two players compared at the same step (the object,
the field, the values); a stopped player's stop rows (`SESSION_STOPPED reason=... why=...`, `PILOT_STOP_WHY`); and a
speed table per player (step time, frame time, stalls).

## Hitches (3 Dec)

In lockstep every player waits for the slowest report of each step, so any pause anywhere freezes everyone. The
3-player games of 3 Dec (0.25.2, relay mode) froze for 0.4 to 4.2 s every minute, at the same second of the minute
(21:21:35 = 4.2 s). Every slot's report of the next step was read by the relay within 1 ms of the others after each gap.
That was the relay itself: with an input journal (`--input-journal`, every launcher session) it rewrote its whole report
(`native-barrier.json`: every tick's states, release times, arrivals and permits, indented by the pure-Python JSON
encoder) every 60 s inside its receive loop. The report grew with the game (54 MB at tick 44,000) and so did the freeze.

**The relay's report since 0.25.3** (`tools/dev/native_gate_relay.py`): while a journaled game runs, a light checkpoint
every 10 s (`REPORT_LIGHT_S`) with the verdict, the mismatch fields (the first 1000 mismatch ticks and their count),
`common_tick_count`, the states of the 3 ticks around the first desync and of the last 3 released ticks, the adaptive
plan without its per-tick permits, and `checkpoint: {light: true, released, left_out}`. Its size does not grow with the
game. The input journal holds the game's start, its newest ticks and its first desync (`InputJournal`: at most 2 GB,
128 MB on the master). The full report (as before, unindented above 20,000 ticks) is written
once at the end: at done or failure, and also when the relay is stopped by SIGTERM (the master's `RelayGame.stop`
sends SIGTERM and waits up to 30 s before it kills). A report write of 100 ms or more prints `NATIVE_GATE RELAY BUSY
what=report light=0|1 ms=N released=T`. Readers of the report that count ticks use `common_tick_count` (session.py);
`tools/dev/relay_hitches.py` refuses a light checkpoint and asks for the journal.

**Who held the steps: relay.log rows** (`PaceWatch`):
- `NATIVE_GATE RELAY_TIMING tick=T ticks=N loop_gap_max_ms=G loop_gaps_slow=K recv_late_max_ms=R send_late_max_ms=S
  release_wait_max_ms=W slow=0|1` every 60 released ticks (`RelayTiming`, 10 Dec): the relay's own longest gap between two
  rounds of its loop (a starved or paused relay), how late an emulated link's datagrams were taken in and sent (`-`
  without one), and the longest time from the report that completed a tick to its release. `slow=1` (a gap of 250 ms,
  a 50 ms late datagram or a 100 ms release wait) also goes into the launcher's log. The launcher that starts a relay
  runs itself and the relay at above-normal priority on Windows (`src/lockstep/launcher/priority.py`: ahead of builds
  and other programs, not ahead of the system's own high-priority work); `X4LS_RELAY_PRIORITY=normal` keeps both at
  the priority they were started with.
- `NATIVE_GATE RELAY STAND tick=T ms=G by=KIND journal=MS log=MS status=MS report=MS look=MS send=MS over=MS cpu=MS beat=MS|-
  at=UTC` for every round of the relay's loop of 60 ms or more (`StandWatch`): `by` is the call that took at least half of it
  (`look`: the control file; `over`: it woke late from a wait; `work`: its own computing), `pc` when none did: the PC gave
  the relay nothing. At most one such row a second; `NATIVE_GATE RELAY WRITES tick=T stands=N/MS
  KIND=CALLS/SUM_MS/LONGEST_MS ... aside=CALLS/SUM_MS/LONGEST_MS by=KIND:N/MS,...` every 1,200 steps and at the end counts them all
  since its start. `aside`: the status file and the light report, which a thread of their own writes beside the loop (`FileHelper`:
  Windows holds such a write for seconds now and then, and every player waited with it); `X4MP_FILE_HELPER=0` lets the loop write
  them itself, `X4LS_TEST_FILE_HOLD=MS:STEPS` (tests) holds the status file's write for MS once every STEPS steps.
  `X4LS_RELAY_BEAT=1` (tests) adds a second thread that only looks at the clock: `beat` near `ms` = the whole process stood, `beat=0` = only that call did.
- An address nobody named (27 Dec; `native_gate_relay.Strangers`). The relay hears the addresses of its list alone
  (`--allow-from`, `--allow-file`: the ones the players' web calls came from). A provider that gives every new connection
  another address of its pool sends the game's UDP from one more, and all of it was thrown away without a row. Now a packet
  from such an address that carries the session's token (a report of protocol 5, a join request) gets one short ping, and the
  address is known once the answer came from there: `NATIVE_GATE RELAY ADMITTED slot=S by=token kind=K addresses=N at=UTC`.
  Until then no step of the game goes there; at most two new addresses a slot and minute are asked; nothing else of a
  stranger is answered. What was thrown away is counted: `NATIVE_GATE RELAY UNKNOWN_ADDRESS packets=N addresses=M silent=K
  released=T at=UTC`, once 5 s after the first and at the end, and `unknown_addresses` in the report; no address in either
  row. `X4MP_ADMIT_BY_TOKEN=0` on the relay's PC: the list alone. It works where a player's own PC is the relay; the lobby
  server's relay needs these files on the server. A game with a fixed window (protocol 4) has no ping: the list alone.
- `NATIVE_GATE RELAY TRAFFIC tick=T s=SECONDS SLOT=IN_PACKETS/IN_BYTES/OUT_PACKETS/OUT_BYTES ... at=UTC` every 1,200 steps and at
  the end: what went over each player's line since the relay's start, the datagrams' contents alone (`Traffic`).
- `NATIVE_GATE HITCH tick=T gap_ms=G kind=K held_by=S late=1:+ms,2:+ms,...` for a release 500 ms or more after the one
  before. `late` is each slot's report time after that earlier release; `held_by` lists the slots late by most of the
  gap, latest first. Kinds:
  - `relay`: the relay was busy (a timed write), or the late reports were read within 5 ms of each other after the gap.
  - `every`: every slot was late: every PC paused at the same tick (a save).
  - `slot`: those PCs were late, the others on time.
  - `drop`: released without slots that stopped answering (`--stall-drop-ms`).
  - `hold`: no slot was late (the start hold).
- `NATIVE_GATE PACE ticks=N from=T steps_per_s=R p50_ms= p90_ms= p99_ms= max_ms= slips=A/B held=1:MS/N,...` once a
  minute. Slips are intervals over 50 and 100 ms. For each slot, held is the time the releases waited for its report
  after every other one (MS) over N releases. A slow PC shows as one slot's held time growing.

**After a game:** `py -3.12 tools/dev/relay_hitches.py <G-folder|relay folder|native-inputs.jsonl[.gz]> --log
1=<slot 1 engine-output.log> ... [--anchor TICK=HH:MM:SS]` prints the same rows for any game, including one whose relay
had none. For each hitch it adds what the slots' X4 logs say: a save of that tick (`PERIODIC_SAVE`, `MILESTONE_SAVE`,
`PLAYER_SAVE` with its ms) and the held slot's step busy time (`RENDER_MIDSTEP busy_us`). It also adds the relay's STALL
and RELAY BUSY rows. For an old relay (no RELAY BUSY rows), a one-slot hitch in step with its 60 s writes is marked as
that write.

**Where a client froze (4 Dec):** the relay's `STALL` and `DROP` notices end with `at=`, the relay's wall clock in UTC
(`2026-12-04T11:32:05.123Z`), also in `native-barrier.json` (`stalls`, `drops`). On the client the step watch
(`native_gate_step_watch`, on by default: 2000 ms; `lockstep_step_watch.h`) writes `STEP_HANG` lines into
`x4lan-crash.txt` and the X4 log when X4 holds the main thread 2 s or longer while the gate runs (a step, a drawn frame
or X4's main loop, never the gate's own relay wait): the tick, `at=` in the same form, where (`frame`: X4's frame;
`loop`: X4's main loop between frames; `gate`: the gate's own code, such as a periodic save), X4's teardown flag and
held passes, memory (`ws_mb`, `commit_mb`, `faults=+`, the machine's `avail_mb`), I/O and CPU since just before the
stretch (a thread that waits adds no CPU), and the main and UI threads' stacks (9.00 RVAs, module+offset; `>fault`
ends a stack whose walk met a stale frame). Lines at 1, 2, 4, 8, 16 and 32 times the threshold, then `STEP_HANG_END`
with the length; at most 64 hangs per X4 are written. They are written by a thread of the gate's own (the Lua UI runs
on the hung threads) and are no crash for the automatic reports. Expected ones, live 4 Dec: every periodic save is a
`where=gate` hang of 3 to 5 s (`psave_boundary` in the main stack); a player's Exit to main menu is `teardown=1`,
4 to 5 s; the first step after a load can be a `where=loop` of about 2 s. A wait for the relay's next step
of 2 s or longer is no hang: `STEP_HANG_RELAY` says behind it how long this PC waited (`ms=`) and whether it ran meanwhile
(`watch_gap_ms=`: near `ms=` the whole PC stood, near 250 nothing came over the line); at most one in ten seconds.

**What else froze the 3 Dec games (not fixed by this):**
- Saves: X4's own save (360 MB of XML, 32 MB gzipped) took 2.9 to 3.5 s on every PC at the same tick. Affected: the
  periodic save every 18,000 ticks, the milestone saves and a player's own save. Since 4 Dec (rc3) X4 compresses
  these at deflate level 1 (`native_gate_save_level`, a session default; X4 compresses on one thread the step waits
  for) and the file's hash runs on a thread of its own (docs/LAUNCHER.md "Raw saves" and "Save level"). Writing them
  without compression (`native_gate_save_raw`) is an option. On big worlds X4's writer still holds every client for
  seconds per save. The periodic saves' interval therefore stretches so that their holds stay under 2% of the play
  time (`native_gate_save_adapt`, docs/LAUNCHER.md "Save interval"). The hot-join save also uses level 1
  (`native_gate_join_save_level`).
- One slow PC: with every PC's step cost near the 33 ms of a 30 Hz tick, the slowest PC sets the pace. Late in game 2
  the step cost on one PC was 46 to 64 ms, so the game ran at 17 to 20 steps/s and every client's frames followed.

**Live (3 Dec evening, 9c058cf6):**
- A local 2-client relay-mode game at 150 ms (players apart from tick 8000) ran 10,738 ticks. Through the whole game
  there was no `RELAY BUSY` row and no `kind=relay` hitch. `native-barrier.json` stayed a 4.1 KB light checkpoint while
  the journal grew to 6.4 MB. The game stayed in sync (10,677 common ticks), and the PACE and HITCH rows came as above.
  The test PC ran short of memory: its watchdog stopped both X4, so no save tick was reached, and x4ls on Windows kills
  its relay without SIGTERM.
- A private drop-in game through the production master's relay ran 11,360 ticks: a host plus one hot join at
  T=6003. While it ran, the master's relay folder held a light checkpoint of 2 to 3 KB. When the game ended, the
  master's SIGTERM made the relay write its full report (`RELAY BUSY what=report light=0 ms=167`). The master kept
  that full report in the game's G- folder.

**The save stall, measured offline (not in X4):** take the 306 MB XML of a real save and deflate it on one thread at
zlib level 6: 2.9 s (25 MB). At level 1 it takes 1.1 s (37 MB). Writing the raw file with fsync takes 0.24 s, and
SHA-256 of the raw file 0.13 s. So nearly all of the 3 s in-step save is the compression.

X4's `compresssaves` setting cannot just be turned off for a session: the hot-join capture uses the same X4 save, and a
joiner would then fetch about 360 MB instead of about 32 MB. The way forward is a gate-side switch of the compression
byte around the periodic, milestone and player saves only. The launcher would then gzip the collected `.xml` at low
priority, off the step. The sidecar must keep the gate's hash of the `.xml` beside the hash of the `.gz` it ends up
holding.

## Live runs

**26 Nov, a game hosted at the Terran cadet start (release kit 210fcea96fd6-c7c7ece30798 from the host-start branch,
gate of rk18, a master on 127.0.0.1, two disposable profiles on one PC):** `x4ls host --players 2 --base-start
x4ep1_gamestart_terran1` sent `HOST|0|2|Cadets hs1|x4ep1_gamestart_terran1`; the launcher's table read `host starts:
discover, terran1 (story), split2 (story), fight` from the PC's game data, and the kit had no session of that start,
so it made one before X4 started (`X4 SESSION MADE alone: 2 players, start x4ep1_gamestart_terran1, a story per
player`, the capture 2 minutes): slot 2 in the cadet's own ship (`ship_ter_s_fighter_01_a_macro`) beside slot 1 in
`cluster_101_sector001`, with its own `GS_Terran1_P2` and `Story_Yaki_P2`. `x4ls join --code` joined it (direct mode);
each X4 started once, straight into the game (restarts counted: host 1, the session made alone; joiner 0). On both
clients the copies began for player 2 at tick 100 (`STORY_MD slot=2 plot=story script=GS_Terran1_P2`, `plot=yaki`,
`MPP_STORY ... signalled cues=2`), player 1's story line played on client 1 only and player 2's two lines on client
2 only (`SPEECH_START owner=k muted=0` on client k, `muted=1` on the other). 15,035 ticks, 0 mismatches, 0 clock
splits, the eight census records (ticks 1,800 to 14,400) equal byte for byte; both runs ended `played`. The release
check's satellite run on that same hosted session (`release_check.py satellite --players 2 --locks --hosted <kit>/sessions/
host-x4ep1_gamestart_terran1-2p-coop-c7c7ece3-n`): PASS, 15 of 15 (both players finished cadet chapter 1 on both
clients, 58 story lines each on its own client only, each player's mission list its own, in sync). Not run live:
the page's Start clicked in X4 (unit tests only), the Steam path with a start, and a story start with drop-in slots.

**26 Nov 02:36, a session of another seed taken in place (kits from c13a7ac3, gate c7c7ece3 = rk18's, a master on
127.0.0.1, slots x4-a + x4-b):** the host's kit shipped rk18's 2-player session; the joiner's kit kept only a copy of it
whose save header names seed 123456789, so its page X4 started with `-seed:123456789`. `x4ls lobby --page-first
--request JOINCODE|<code>` downloaded the host's session (seed 276944566), built its overlay, and its X4 took it in
place: `x4mem.force_seed` passed the pin checks and read back (`its next load takes the seed 276944566`), no `X4 RESTART`
row. Both loaded at the common second and played 2,088 ticks with 0 mismatches and 0 clock splits (with the joiner's
own seed, JobDB's job generators would have parted at once).

**25 Nov evening, the one-restart branch (kit from 32843550, gate 3fe464b7, a master on 127.0.0.1, two disposable
profiles on one PC):** `x4ls host --players 2 --public` with no session in the kit made it before X4 started (`X4
SESSION MADE alone`, counted 1) and started X4 once with it; a second host found it and started X4 once (0). A
lobby in the multiplayer profile (`x4ls lobby --show`) waited with that kept session's files, browsed, logged
`BROWSE: 1 public game(s) [live check]` and its page noted `GAMES public=1 lan=1`. `x4ls lobby --page-first --request
JOINCODE|<code>` then joined from that page: it downloaded the session and built the overlay, and its X4 took it in place
(`takes the session overlay in place`, no `X4 RESTART` row, 0 restarts). Both loaded at the common second, and the
relay counted 2,387 ticks with 0 mismatches and 0 clock splits; both runs ended `played` with 0 errors. Found on the
way: a capture made alone on a PC where other sessions' X4s run needs `X4LS_BESIDE=1` (`X4 is running; close it
first`). The probe's own text failed the shipped-session path check, which now skips the kit's own Lua.
Not run live: the Steam path (the helper and an X4 in the player's own profile), a capture beside an open X4, and the
low-memory notice. They are covered by unit tests only.

**23 Nov, first netplay game (release kit rk1 = c48f0e43e6f1-c44872287221, the master on a VPS behind nginx/TLS):**
the desktop PC ran `x4ls host --players 2 --public` from the release kit: no session yet, so X4 closed, `x4ls new-session`
made one on this PC (discover start, 2 players), X4 came back hosting; the ports were mapped by NAT-PMP on the router,
the game registered with its code and was listed publicly; the session files went up to the master (25 MB). The
Windows laptop (same site, same public IP) ran `x4ls join --code <code>`: it downloaded the session, built the overlay
with its own copy of the release, restarted X4 with it and was ready; the master started the game in relay mode
(its relay on the VPS) and both loaded at the common second. In sync through the relay (0 mismatches, 0 clock
splits) past tick 1,720; the lobby view showed the game as 2/2 started.

- **Windows Firewall decides direct hosting.** The master's probe reached the router's mapping but not the PC (TCP not
  reached): a release kit brings its own `python.exe`, which Windows Defender Firewall has never been told about, so
  inbound connections to it are blocked (Windows asks once, "Windows Security Alert", when the program first listens;
  without an answer, or without administrator rights, it stays blocked). The host then goes through the master's relay
  by itself, which is what happened here. To host directly, allow "python.exe" of the mod's folder for private (and
  public, if wanted) networks. A per-user installer cannot add a firewall rule.

**23 Nov, direct mode on one site (same kit; the host run with a Python Windows Firewall already allows):** the
master's probe reached the PC through the NAT-PMP mapping, so the game registered direct; the laptop's join by code got
the host's LAN candidates from the master (both behind one router, one public IP), reached the host's lobby on its LAN
address first try, checked in, and the host's relay (UDP on every interface) allowed exactly the address the laptop
came from. Both loaded at the common second and played 17,565 ticks (9.8 game minutes, 0.88x real time) in sync.
Found and fixed: the host's heartbeat sent the local relay's tick -1 before the first step, which the master refused.

**23 Nov, without the master (LAN discovery, a VPN address):** the desktop PC hosted with `--no-master --public`;
the laptop's `x4ls games --lan` listed the game once with all five of the host's candidates (Ethernet, Tailscale,
Hamachi, ZeroTier, WSL; a scan on the host itself had listed it once per network until the scan keyed on the
candidates). The laptop then joined with `--address <the host's Tailscale address>` (Tailscale carries no broadcast):
reached the lobby, got the session from the host, checked in from its Tailscale address, which the host's relay
allowed, and both played 12,740 ticks in sync. A scan needs the same Windows Firewall permission as hosting: the
laptop's scan with the release's own python.exe heard nothing (inbound broadcast is blocked for a program Windows
has never been told about), with a Python the firewall knows it heard the game. The page's "Allow direct connections"
(FIREWALL) covers both.

**23 Nov night, the product path end to end (the CI-built "X4 Online" MSI, b2aba19d5c60):** installed on the Windows
laptop (per user; its helper started in the desktop session and put `x4online_menu` into X4's own extensions folder).
X4 started from the game folder as Steam starts it (a disposable profile standing in for the player's own): the start
menu's Multiplayer opened the netplay page through the helper's pipes (BROWSE answered by the master); a click on Host
went to the helper as a spelled request (`-tbegin`, `-t0`..`-tf`, `-tend`: `HOST|0|2|X4 game`); X4 quit by itself, the
helper made the session (`x4ls new-session`), started X4 again in its multiplayer profile hosting, mapped the ports
(NAT-PMP), and the master's probe found the laptop's firewall closed to the new python.exe, so the game went through
the server's relay (the page said so). The desktop PC, with the same MSI installed, joined with the code; both loaded
at the common second and were in sync through the relay past tick 2,154. Playtest kit and X4 Online side by side: the
playtest kit was uninstalled first on the desktop PC (its menu entry is now named apart).

**23 Nov night, a drop-in game (release kit 004517aa4d49-7dd8b65a956b, gate from 007c9991, the master on the VPS):**
host and drop-in joiner on the Windows laptop (two X4s at about half speed). `x4ls host --players 1 --drop-in 1 --public`:
the session for 2 players with slot 2 open was made (about 2.5 min), X4 started with it, the files went up (25 MB), and
the master started the game at once in relay mode (the host is the whole common load). `x4ls join --game-id <id>` from a
second lane: the master gave the open slot of the running game, the session was downloaded and the overlay built here,
then the hot join (early start): the relay queued the join at save tick 313 and the host saved it 14 s after the ask;
the host's launcher gzipped the 188 MB package to 27 MB and uploaded it in 9 s, the master unpacked and checked it and
offered it compressed; the joiner fetched it in 11.5 s. The save's upload was answered only after the master had read
the package (about 20 s, past the client's timeout: fixed, the check now runs on its own thread), so the files were
complete 41 s after the ask; X4 had waited 24 s in its menu and started again, loaded, caught up from 313, and the relay
handed over at 3,324 (the joiner at 16.8 ticks/s could not close the gap of 2,833 ticks: why=not_gaining, a pause of
about 2 min for the host). Joined at tick 3,324 with 0 digest mismatches; the relay's status past tick 4,957: no desync,
0 mismatches. Also fixed in that run: the host's session capture went to the default lanes (another session's capture
view there blocked it; now new-session gets the lobby's --lanes/--game), and a saver's retry after the timed-out answer
met not_asked and began to send the package raw (now: not_asked ends that join's sending; raw only when the master
refuses the compressed copy).
