"""x4ls command line: doctor, session, play, join, starts, new-session, resume, continue, snapshot, triage, clean, steam-fix, master, webmap."""
import argparse
import dataclasses
import json
import os
from pathlib import Path
import sys

from . import console, extension, game, netcli, profile, session, shop, steam, steamwhy
from .modname import MOD_NAME


def doctor(args):
    install = game.install_of(args.game)
    print('X4:', install)
    build = game.verify_exe(install)
    where = 'from GOG' if shop.of_build(build) == shop.GOG else f"Steam build {build['steam']}"
    print(f"X4.exe: accepted build {build['name']} ({where}, X4 build {build['number']})")
    profile.check_documents()
    print('Documents:', profile.documents())
    ok, message = steam.status()
    print('Steam:', message)
    if args.overlay:
        extension.verify_overlay(args.overlay)
        print('overlay: manifest matches')
    print('relay:', session.RELAY, 'present' if session.RELAY.is_file() else 'MISSING')
    if not ok:   # no X4 starts, so no launcher.log says it: the window's last line, and helper.log (steamplay.second)
        print('no X4 started:', steamwhy.row(steamwhy.facts()))
    return 0 if ok else 1


def play_clients(overlay, solo):
    """x4ls play without --clients: 2, or with --solo the players the overlay's recipe was built for (2 without one)."""
    if solo is None:
        return 2
    from . import hotjoin
    recipe = hotjoin.recipe_tools().read_recipe(overlay)
    return recipe['players'] if recipe else 2


def open_slots_arg(text):
    """x4ls continue --open K[,K...] as a tuple of slots (milestone.open_refusal checks which ones may be)."""
    parts = [v.strip() for v in str(text or '').split(',') if v.strip()]
    if not all(v.isdigit() for v in parts):
        raise SystemExit('--open takes slot numbers K[,K...]')
    return tuple(sorted({int(v) for v in parts}))


def new_start_arg(text):
    """x4ls continue --new-start: one start (GAMESTART) or each new player's (K=GAMESTART[,K=GAMESTART...]); None: none."""
    if not text or '=' not in text:
        return text or None
    out = {}
    for part in filter(None, (v.strip() for v in text.split(','))):
        slot, _, start = part.partition('=')
        if not slot.strip().isdigit() or not start.strip() or int(slot) in out:
            raise SystemExit('--new-start takes GAMESTART or K=GAMESTART[,K=GAMESTART...]')
        out[int(slot)] = start.strip()
    return out


def slot_map(texts, what, transform=str):
    out = {}
    for text in texts or ():
        k, _, v = text.partition('=')
        if not k.isdigit() or not v or int(k) in out:
            raise SystemExit(f'{what} takes K=VALUE once per slot, not {text!r}')
        out[int(k)] = transform(v)
    return out


def run_master(args):
    """x4ls master: the options as server.MasterOptions, then serve until stopped."""
    from ..master import server
    from ..master.limits import MasterLimits
    first, dash, last = args.relay_ports.partition('-')
    if not dash or not first.isdigit() or not last.isdigit():
        raise SystemExit('--relay-ports must be FIRST-LAST, e.g. 47200-47263')
    from lockstep.master import sites
    try:
        relay_sites = [sites.parse_site(text) for text in args.relay_site]
    except ValueError as error:
        raise SystemExit(f'--relay-site: {error}') from None
    limits = MasterLimits(games_max=args.games_max, relays_max=args.relays_max, games_per_ip=args.games_per_ip,
                          data_bytes_max=int(args.data_max_gib * (1 << 30)))
    options = server.MasterOptions(bind=args.bind, http_bind=args.http_bind, http_port=args.http_port,
                                   echo_port=args.echo_port, relay_ports=(int(first), int(last)), data=args.data,
                                   limits=limits, public_host=args.public_host, public_prefix=args.public_prefix,
                                   trust_proxy=args.trust_proxy, relay_releases=tuple(args.relay_release),
                                   relay_sites=tuple(relay_sites), vlan_path=not args.no_vlan_path,
                                   turn_env=args.turn_env)
    return server.run(options)


def main(argv=None):
    console.guard()   # before the first line: a name the console has no letters for ends nothing
    p = argparse.ArgumentParser(prog='x4ls', description=__doc__)
    sub = p.add_subparsers(dest='command', required=True)

    d = sub.add_parser('doctor', help='check installation, Steam and (optionally) an overlay')
    d.add_argument('--game', type=Path)
    d.add_argument('--overlay', type=Path)

    s = sub.add_parser('session', help='run relay + N windowed clients until the relay finishes')
    s.add_argument('--clients', type=int, default=2)
    s.add_argument('--overlay', type=Path, required=True, help='built gate overlay directory')
    s.add_argument('--snapshot', type=Path, help='native .xml.gz save the overlay was built for')
    s.add_argument('--ticks', type=int, default=1800)
    s.add_argument('--tick-hz', type=int, choices=range(20, 121), metavar='20..120', help="default: the overlay's native_gate_tick_hz")
    s.add_argument('--observe', action='store_true', help='keep running through desyncs and record them')
    s.add_argument('--lookahead', type=int, default=0)
    s.add_argument('--net-delay', type=float, default=None, metavar='MS',
                   help=f'emulated round trip at the relay (default X4LS_NET_DELAY_MS, else {session.NET_DELAY_DEFAULT_MS}; 0: none)')
    s.add_argument('--timeout', type=int, default=900, help='seconds')
    s.add_argument('--size', default='960x540', help='client window size, WIDTHxHEIGHT')
    s.add_argument('--game', type=Path)
    s.add_argument('--lanes', type=Path, help='where client views go (default <game drive>:\\x4ls-lanes)')
    s.add_argument('--keep-views', action='store_true')
    s.add_argument('--fast', action='store_true', help='minimum render settings, no frame cap, no sound (soaks)')
    s.add_argument('--startup', type=int, default=70, help='seconds budgeted per client to reach the start menu (snapshot clients then arm together)')
    s.add_argument('--steam-fix', action='store_true', help='register the Steam pid before each client and restore it afterwards')
    s.add_argument('--parallel-boot', action='store_true', help='release EGOSOFT_X4_INSTANCE early so local clients boot to the start menu in parallel')
    s.add_argument('--checkpoint-at', type=int, metavar='TICK',
                   help='every client saves the world after this tick (save_001) and the session ends there; '
                        'a save is a --snapshot for later runs')
    s.add_argument('--stop-after-desync', type=int, metavar='TICKS', help='with --observe: end the session TICKS ticks after the first mismatch')
    s.add_argument('relay_args', nargs='*', help='extra relay arguments after --')

    pl = sub.add_parser('play', help='a session for people: desyncs are silent, errors are logged, nothing ends it early')
    pl.add_argument('--webmap', action='store_true', help='offer an optional local map during this game')
    pl.add_argument('--clients', type=int, help="the session's players (default 2; with --solo the overlay's own count)")
    pl.add_argument('--solo', type=int, metavar='K',
                    help="one X4 only, for player K: the relay stands in for every other slot from the start (their players sit "
                         'idle in their ships), to test what player K sees and hears without more X4 windows. A protocol 4 '
                         'overlay without open slots; desyncs cannot show (docs/LAUNCHER.md "One X4 for one player")')
    pl.add_argument('--overlay', type=Path, required=True, help='built play overlay (tools/build_play_overlay.py)')
    pl.add_argument('--snapshot', type=Path, required=True, help='native .xml.gz save the overlay was built for')
    pl.add_argument('--ticks', type=int, help="relay ticks (default: the overlay's pilot window end + 1, the tick the controls go back)")
    pl.add_argument('--net-delay', type=float, default=None, metavar='MS',
                    help=f'emulated round trip at the relay (default X4LS_NET_DELAY_MS, else {session.NET_DELAY_DEFAULT_MS} '
                    'with every client on this PC; 0: none)')
    pl.add_argument('--stall-drop', type=float, default=session.PLAY_STALL_DROP_S, metavar='SECONDS',
                    help='drop a client the others waited for this long (its gate stopped, it froze or it exited)')
    pl.add_argument('--timeout', type=int, default=0, help='seconds (default 0: none; the session ends with its window)')
    pl.add_argument('--keep-saves', type=int, default=3, metavar='N',
                    help="periodic saves (the overlay's --save-every): how many save ticks stay in RUN/saves while the session is "
                         'in sync (default 3); after a desync the last N before it stay for good')
    pl.add_argument('--close-when-over', action='store_true',
                    help='close the X4 windows and collect once the session is over (unattended runs)')
    pl.add_argument('--size', default='1280x720', help='client window size, WIDTHxHEIGHT')
    pl.add_argument('--borderless', action='store_true',
                    help="X4's borderless window at --size for every client of this PC (it cannot be resized; a resize reloads "
                         "X4's UI). The windows lie on top of each other: Alt+Tab between them")
    pl.add_argument('--display', type=int,
                    help='keep the client windows on this monitor only (the number Windows gives it: 1, 2, 3, ...)')
    pl.add_argument('--no-focus', action='store_true',
                    help='while the clients start, a client window that takes the keyboard focus gives it back to the window '
                         'the person was working in (click a client window after that to play in it)')
    pl.add_argument('--never-focus', action='store_true',
                    help='--no-focus for the whole session: a client window never keeps the keyboard focus or the cursor '
                         '(scripted test clients beside a person at work; such a window cannot be played in)')
    pl.add_argument('--background', action='store_true',
                    help='a game that runs while you work: its windows open behind your other windows and stay there, never '
                         'take the keyboard or the mouse, are muted and run below normal priority. Click one to look at it; '
                         'it goes back behind when you go to another window')
    pl.add_argument('--tile-skip', type=int, default=0,
                    help="the first client window's cell on the tiling grid (two columns): for a second session beside a "
                         'running one, whose windows hold the cells before it')
    pl.add_argument('--game', type=Path)
    pl.add_argument('--lanes', type=Path, help='where client views go (default <game drive>:\\x4ls-lanes)')
    pl.add_argument('--startup', type=int, default=70, help='seconds budgeted per client to reach the start menu')
    pl.add_argument('--steam-fix', action='store_true', help='register the Steam pid before each client and restore it afterwards')
    pl.add_argument('--parallel-boot', action='store_true', help='release EGOSOFT_X4_INSTANCE early so local clients boot to the start menu in parallel')
    pl.add_argument('--remote-slots', default='', metavar='K[,K...]',
                    help='slots that play on other PCs (x4ls join there); needs --port, --bind and --allow-from')
    pl.add_argument('--bind', default='127.0.0.1', help='with --remote-slots: the address of this PC the other PCs reach')
    pl.add_argument('--allow-from', default='', metavar='IP[,IP...]', help='with --remote-slots: the other PCs\' addresses')
    pl.add_argument('--port', type=int, default=0, help='with --remote-slots: the relay\'s UDP port (forward it on the router)')
    pl.add_argument('--public-host', default='', help='with --remote-slots: the address the other PCs reach (default --bind)')
    pl.add_argument('--join-wait', type=int, default=240, metavar='SECONDS',
                    help='with --remote-slots: extra time before the common load for the other PCs to start')
    pl.add_argument('--open', default='', metavar='K[,K...]',
                    help='hot join: these slots start absent and a player joins one while the session runs (x4ls join without '
                         '--arm-at); the overlay must be built with build_play_overlay.py --open K')
    pl.add_argument('--gone', default='', metavar='K[,K...]',
                    help='a join game (an overlay built with build_play_overlay.py --rejoin: its rejoin slots are run as such): '
                         'these rejoin slots start without a player (no client here; the relay drops them from tick 0) and a '
                         'player joins one while the session runs (x4ls join --slot K without --arm-at)')
    pl.add_argument('relay_args', nargs='*', help='extra relay arguments after --')

    j = sub.add_parser('join', help='play one slot of a session whose relay runs on another PC (the line x4ls play printed): '
                                    'with --arm-at a slot that loads with the others, without it an open slot (hot join)')
    j.add_argument('--relay', metavar='HOST:PORT')
    j.add_argument('--server-file', type=Path, metavar='server.json',
                   help="hot join the game on a kit's server (x4ls serve) instead of --relay and --token")
    j.add_argument('--token')
    j.add_argument('--slot', type=int)
    j.add_argument('--window', type=int, default=None, metavar='K',
                   help="a drop-in game's measured fixed window (the host's join line prints it); default: the overlay's")
    j.add_argument('--start', metavar='GAMESTART',
                   help='hot join: pick this gamestart when joining (works on any open/rejoin slot; see --starts)')
    j.add_argument('--fresh', action='store_true',
                   help='rejoin: start fresh with a new starter ship/start instead of resuming your previous ship')
    j.add_argument('--starts', action='store_true', help='list the open slots of --overlay with the start each one plays, and stop')
    j.add_argument('--clients', type=int, help='with --arm-at: the session\'s slots (a hot join reads them from the overlay)')
    j.add_argument('--arm-at', type=int, metavar='UTC_SECOND',
                   help='the UTC second the session loads at (a --remote-slots slot); without it: a hot join of an --open slot')
    j.add_argument('--overlay', type=Path, help='the same play overlay as the host (a copy of its folder); not with netplay\'s '
                                                '--code, --address, --game-id')
    j.add_argument('--snapshot', type=Path, help='with --arm-at: the same snapshot save as the host (a hot join gets the join save)')
    j.add_argument('--wait', type=int, default=600, metavar='SECONDS',
                   help='hot join: how long to wait for the session to save the join (default 600)')
    j.add_argument('--nonce', metavar='HEX16', help="hot join: resume the join this PC asked for (its run folder's join/state.json; "
                                                     'the last one of the slot and relay is resumed by default)')
    j.add_argument('--size', default='1280x720')
    j.add_argument('--timeout', type=int, default=0)
    j.add_argument('--close-when-over', action='store_true')
    j.add_argument('--game', type=Path)
    j.add_argument('--lanes', type=Path)
    j.add_argument('--startup', type=int, default=70)
    j.add_argument('--steam-fix', action='store_true')
    j.add_argument('--same-pc', action='store_true', help='test: the host runs on this PC too (own state file, its X4 tolerated)')
    j.add_argument('--late-boot', action='store_true',
                   help='hot join: start X4 only after the join files are here (the order before 23 Nov); by default X4 boots '
                        'to its start menu first and the session saves once it waits there')
    j.add_argument('--join-fetch-delay', type=float, default=0.0, metavar='S',
                   help='DIAGNOSTIC: an early start acts as if the download took S seconds longer (a slow link)')
    j.add_argument('--ask-first', action='store_true',
                   help='hot join, early start: ask for the save as X4 starts (in about 10 s sooner; the others wait a few seconds '
                        'longer at the handover); by default the save is asked once X4 waits in its start menu')
    j.add_argument('--display', type=int, help='keep the client window on this monitor only (as x4ls play --display)')
    j.add_argument('--no-focus', action='store_true', help='while the client starts its window gives the keyboard focus back')
    j.add_argument('--never-focus', action='store_true',
                   help='--no-focus for the whole session (a scripted test client beside a person at work)')
    j.add_argument('--tile-skip', type=int, default=0, help="the window's cell on the tiling grid (as x4ls play --tile-skip)")
    netcli.add_join_options(j)

    sv = sub.add_parser('serve', help='the server of a kit made with make_playtest_kit.py --server: admits the players who '
                                      'choose Join and runs the relay (no X4 needed; Linux or Windows)')
    sv.add_argument('--overlay', type=Path, required=True, help="the kit's play overlay")
    sv.add_argument('--server-file', type=Path, required=True, metavar='server.json', help="the kit's server.json (address, port, key)")
    sv.add_argument('--bind', default='0.0.0.0', help='the address the lobby (TCP) and relay (UDP) listen on')
    sv.add_argument('--load-wait', type=int, default=45, metavar='SECONDS', help='from the last player joining to the common load')
    sv.add_argument('--stall-drop', type=float, default=15, metavar='SECONDS')
    sv.add_argument('--idle-end', type=int, default=420, metavar='SECONDS', help='a game without a step for this long is over')
    sv.add_argument('--idle-left', type=int, default=60, metavar='SECONDS',
                    help='the same once the game has stepped: every player has left (default 60)')
    sv.add_argument('--runs', type=Path, help="where each game's relay files go (default: .local/runs)")
    sv.add_argument('--join-max-pause', type=int, default=0, metavar='SECONDS',
                    help="the longest pause a join may cost everyone (default: 25 s less than the clients' wait for the relay, at most 170)")
    sv.add_argument('--join-catchup', type=int, default=120, metavar='SECONDS',
                    help='how long a joiner catches up while the others play before the pause is placed (default 120)')
    sv.add_argument('--keep-joins', action='store_true', help="keep each game's join files (default: deleted when the game is over)")
    sv.add_argument('--games', type=int, default=0, help='test: end after this many games')

    ms = sub.add_parser('master', help='the central lobby server of netplay (docs/NETPLAY.md): join codes, public games, '
                                       'the UDP echo and a relay pool (no X4 needed; Linux or Windows)')
    ms.add_argument('--bind', default='0.0.0.0', help='the address the UDP echo and the relays listen on')
    ms.add_argument('--http-bind', default='',
                    help='the address the HTTP API listens on (default --bind; 127.0.0.1 behind a reverse proxy)')
    ms.add_argument('--http-port', type=int, default=47100)
    ms.add_argument('--echo-port', type=int, default=47101)
    ms.add_argument('--relay-ports', default='47200-47263', metavar='FIRST-LAST',
                    help='UDP (relay) and TCP (its join files) ports of the relay pool')
    ms.add_argument('--data', type=Path, required=True,
                    help="where the games' files and relay folders go (its games/ folder is emptied at the start)")
    ms.add_argument('--public-host', default='',
                    help='the IPv4 address players send UDP to (the echo and the relays); default: the address a request '
                         'reached. Needed behind a proxy or NAT')
    ms.add_argument('--public-prefix', default='', help="the HTML view's link prefix behind a proxy (e.g. /x4mp)")
    ms.add_argument('--trust-proxy', action='store_true',
                    help='the HTTP side is behind a reverse proxy on this machine: for connections from 127.0.0.1/::1 the '
                         'client IP is the last address of X-Forwarded-For')
    ms.add_argument('--relay-site', action='append', default=[], metavar='REGION=IPV4',
                    help='a place relays may run, with a UDP echo on --echo-port (repeatable; players measure each and the '
                    'game takes the one nearest its slowest player; this master starts relays on its own --public-host '
                    'only). Default: this machine alone')
    ms.add_argument('--relay-release', action='append', default=[], metavar='RELEASE',
                    help='a release the relay pool serves (repeatable; default: any). Other releases can still play direct')
    ms.add_argument('--no-vlan-path', action='store_true',
                    help='never start a game on its host\'s relay over a virtual LAN (Hamachi, Radmin, ZeroTier, Tailscale) '
                    'when the probe does not reach the host: the server\'s relay as before (docs/NETPLAY.md "The connection path")')
    ms.add_argument('--games-max', type=int, default=200)
    ms.add_argument('--relays-max', type=int, default=32)
    ms.add_argument('--games-per-ip', type=int, default=4)
    ms.add_argument('--data-max-gib', type=float, default=8, help='every uploaded file together')
    ms.add_argument('--turn-env', type=Path, default=None,
                    help='path to Cloudflare TURN env file (CF_TURN_KEY_ID / CF_TURN_API_TOKEN); defaults to /etc/x4mp-master/turn.env if present')

    wm = sub.add_parser('webmap', help='serve a live Squaremap-style interactive X4 galaxy map over HTTP (no external CDN)')
    wm.add_argument('--current', action='store_true', help='open the local map offered by a running --webmap session')
    wm.add_argument('--open', action='store_true', help='open this loopback map in the default browser')
    wm.add_argument('--lanes', type=Path, help='session lanes directory to watch for saves, live-map.json, and chat.log')
    wm.add_argument('--runs', type=Path, help='optional runs directory to also watch for saves and telemetry')
    wm.add_argument('--save', type=Path, help='explicit X4 .xml.gz (or .xml) save file to render')
    wm.add_argument('--live-file', type=Path, help='optional live-map.json path written by X4MP_WEBMAP_FILE')
    wm.add_argument('--peer-live-file', type=Path, help='second local pilot export from the same run as --live-file')
    wm.add_argument('--host', default='127.0.0.1', help='bind address (default 127.0.0.1)')
    wm.add_argument('--port', type=int, default=8088, help='HTTP listen port (default 8088)')
    wm.add_argument('--local-stop', action='store_true', help='allow stopping this map from its direct 127.0.0.1 page')
    wm.add_argument('--base-path', default='', help='URL path prefix when hosted behind a reverse proxy (e.g. /x4map)')
    wm.add_argument('--dashboard-url', default='', help='optional top-bar link URL (e.g. /x4agents/)')
    wm.add_argument('--title', default=f'{MOD_NAME}: live map', help='map page title')
    wm.add_argument('--poll-seconds', type=float, default=2.0, help='background file watch interval in seconds (default 2.0)')

    lb = sub.add_parser('lobby', help='open X4 in its main menu and choose there: Multiplayer, Host a game or Join a game '
                                      '(netplay: a code, the public list, the LAN; a kit with a server: Join)')
    lb.add_argument('--overlay', type=Path, help='a play overlay without open slots (a playtest kit\'s; a release kit has none)')
    lb.add_argument('--snapshot', type=Path, help='the save the overlay was built for')
    netcli.add_netplay_options(lb)
    lb.add_argument('--request', default='', metavar='TEXT',
                    help="the page's first request, as if it had been chosen there (HOST|1|4|name, JOINCODE|K7QX-3FNA, ...)")
    lb.add_argument('--restarted', default='', metavar='GAME',
                    help="the Steam helper's hand-over: the page says 'Restarted into the multiplayer profile for GAME'")
    lb.add_argument('--lane', type=int, default=0,
                    help='the local view and profile (default: the first free one, so a second start on one PC just works)')
    lb.add_argument('--load-wait', type=int, default=30, metavar='SECONDS',
                    help='from the last player joining to the common load (default 30)')
    lb.add_argument('--lobby-timeout', type=int, default=0, metavar='SECONDS', help='give up in the menu after this long (default: never)')
    lb.add_argument('--stall-drop', type=float, default=15, metavar='SECONDS')
    lb.add_argument('--server-file', type=Path, metavar='server.json',
                    help="a kit's server (make_playtest_kit.py --server): the page has Join only, x4ls serve runs the relay")
    lb.add_argument('--show', action='store_true', help='test: the Multiplayer page opens by itself')
    lb.add_argument('--single-player-mark', type=Path, metavar='FILE',
                    help="helper.pyw --steam-play: the page offers Single-player, which writes FILE and ends the lobby")
    lb.add_argument('--page-first', action='store_true',
                    help='test: with --request HOST or a join, X4 opens on the Multiplayer page first and takes the '
                         'session in place (no restart; netlobby.LobbyGame.take), as a click on that page would')
    lb.add_argument('--auto', default='', metavar='host|join|start|CODE',
                    help='test: host, join the server, take the first free start of its running game, or join with this '
                         'invite code, without a click in the menu')
    lb.add_argument('--auto-start', action='store_true',
                    help='test: a hosted game starts by itself once every player has joined (as x4ls host), without the '
                         "host's Start; the page still chooses what is hosted")
    lb.add_argument('--display', type=int, help='netplay: the X4 window goes to this monitor (as x4ls play --display)')
    lb.add_argument('--page-preview', type=Path, metavar='STATES.json',
                    help='test: X4 shows the Multiplayer page alone with these states in turn (no flow, no network; '
                         'tools/dev/page_preview_states.json), then closes')
    lb.add_argument('--shots', type=Path, metavar='DIR', help='with --page-preview: a picture of the window per state')
    lb.add_argument('--preview-pipe', action='store_true',
                    help='with --page-preview: the page reads the states through named pipes, as a Steam-started page '
                         'from its helper (prefix x4mp-preview), and its requests are logged')
    lb.add_argument('--size', default='1280x720')
    lb.add_argument('--timeout', type=int, default=0)
    lb.add_argument('--close-when-over', action='store_true')
    lb.add_argument('--player-closes', action='store_true',
                    help='with --close-when-over: an X4 whose session ended stays paused on its ended page until its '
                         'player quits it or goes back to the Multiplayer page (X4 then starts again on the page)')
    lb.add_argument('--game', type=Path)
    lb.add_argument('--lanes', type=Path)
    lb.add_argument('--steam-fix', action='store_true')

    netcli.add_parsers(sub)

    st = starts_parser = sub.add_parser('starts', help="the game's starts: which can be the session's (slot 1) and which a player's own")
    st.add_argument('--game', type=Path)
    st.add_argument('--all', action='store_true', help='also list the refused starts (tutorials, tests, Timelines)')

    ns = sub.add_parser('new-session', help='a session from a chosen start with per-player starts: capture, register, overlay')
    ns.add_argument('--base-start', required=True, metavar='GAMESTART', help='the session start (slot 1; x4ls starts: session-base=yes)')
    ns.add_argument('--players', type=int, default=2)
    ns.add_argument('--mode', choices=('coop', 'factions'), default='coop')
    ns.add_argument('--seta', choices=('all', 'majority', 'host', 'off'),
                    help="SETA by vote, the session's rule (build_play_overlay.py --seta; default all)")
    ns.add_argument('--relations', choices=('allied', 'neutral', 'hostile'),
                    help="factions: the relation between the players' companies (build_play_overlay.py --relations; default allied)")
    ns.add_argument('--start', action='append', default=[], metavar='K=GAMESTART',
                    help="slot K's own start (x4ls starts: player-start=yes); every other slot starts in the session start's "
                         'own ship beside slot 1 (its ship, place and kit)')
    ns.add_argument('--card', action='append', default=[], metavar='K=FILE',
                    help="slot K starts with a player's own custom start (X4's Custom Game Start editor save, "
                         '<profile>/customgamestart/NAME.xml, or its start card JSON): its ship, loadout, money, inventory, '
                         "blueprints and place; the universe stays the host's (docs/NETPLAY.md 'Your own custom start')")
    ns.add_argument('--card-budget', type=int, metavar='CR',
                    help='refuse a card worth more than this (money + X4 average prices of its ship, equipment, wares)')
    ns.add_argument('--no-creative-cards', action='store_true', help='refuse cards made in the creative editor')
    ns.add_argument('--no-card-relations', action='store_true',
                    help="own companies: a card's own faction relations are not applied (the host's are; its ship, money "
                         'and place are); one shared company always takes the host\'s')
    ns.add_argument('--card-relation-points', type=int, metavar='N',
                    help="refuse a budgeted card whose faction relations cost more than N of X4's budgeted editor's points")
    ns.add_argument('--fixture-ships', action='store_true',
                    help="slots without --start fly the capture fixture's fighters (the form before 24 Nov, for tests of it)")
    ns.add_argument('--omit', action='append', default=[], metavar='K=PART[,PART]',
                    help="parts slot K's start leaves out (inventory, reputation, blueprints, research, known; world: only "
                         "that start's ship, place and kit, for a start x4ls starts lists as player-start=ship-only or ship+story; "
                         "story: its story; yaki: the Terran story after the Terran cadet's; hq: in own companies, that player's own "
                         "copy of the headquarters plot; terran_way: the Terran way to a headquarters, which a Terran start brings)")
    ns.add_argument('--story', default='', metavar='K[,K...]',
                    help="slots whose start's own story (its missions) runs for that slot's player; for a start x4ls starts lists "
                         'as player-start=ship+story, taken with --omit K=world. Several players may take one start (also '
                         "the session's): each plays the story as its own copy. The Terran cadet's story brings the Terran "
                         'story after it (Story_Yaki) as its own copy too (--omit K=yaki leaves it out), and the Envoy '
                         "Pack's start The Envoy (--omit K=envoy)")
    ns.add_argument('--story-if', default='', metavar='K[,K...]',
                    help="as --story for a start that has a story of the game's own, always as the slot's own copy; a start without "
                         'one gives none and is not refused (the starts players pick on the Host page)')
    ns.add_argument('--piloted', default='', metavar='K[,K...]',
                    help="slots whose start ship keeps an NPC pilot. The default is none, as a stock start's own ship: with one, "
                         'that pilot appears in the seat when the player gets up')
    ns.add_argument('--unpiloted', default='', metavar='K[,K...]', help='the default for every slot now; accepted for older scripts')
    ns.add_argument('--hull', action='append', default=[], metavar='K=MACRO[@LOADOUT]',
                    help="slot K's ship is MACRO (with the library loadout LOADOUT, else bare) at its start's place, in place of "
                         "its start's own ship (tests: a ship whose consoles a player can take, e.g. 2=ship_gen_m_yacht_01_a_macro, "
                         'its gunner post); 1=MACRO: player 1 is put at the helm of such a ship made beside its start ship '
                         '(a base start that begins in space), e.g. a carrier: '
                         '1=ship_arg_xl_carrier_01_b_macro@story_paranid_buccaneer_flagship_carrier')
    ns.add_argument('--plot', action='append', default=[], metavar='K=PLOT[,PLOT]',
                    help="slot K runs its own copy of a stock plot, as its own player (hq: the player headquarters plot; "
                         "hq_ready: the same begun with the headquarters there, the mentor in it and research unlocked, as a "
                         "start that comes with one; each PC makes the copy from its own game files). Factions mode. "
                         "1=hq_ready: player 1 begins with the headquarters (in coop the one the players share)")
    ns.add_argument('--gate-dll', type=Path, required=True)
    ns.add_argument('--out', type=Path, required=True, help='new session folder (spec, save, session.json, overlay)')
    ns.add_argument('--minutes', type=float, default=40)
    ns.add_argument('--open', default='', metavar='K[,K...]', help='hot-joinable slots (x4ls play --open)')
    ns.add_argument('--save-every', type=float, metavar='MINUTES', help='autosaves (build_play_overlay.py --save-every)')
    ns.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=LUA_VALUE')
    ns.add_argument('--game', type=Path)
    ns.add_argument('--lanes', type=Path)
    ns.add_argument('--timeout', type=int, default=900, help='seconds for the capture')
    ns.add_argument('--display', type=int, help="the capture client's window on this monitor (1 = primary)")
    ns.add_argument('--no-focus', action='store_true', help="the capture client's window never keeps the keyboard focus or the cursor")
    ns.add_argument('--steam-fix', action='store_true')

    rs = sub.add_parser('resume', help='a new session from the world of a periodic save (RUN/saves; src/lockstep/launcher/resume.py)')
    rs.add_argument('--save', type=Path, required=True, help='a periodic save of a play session (RUN/saves/c<K>-t<TICK>.xml.gz); '
                                                              'with --continue a milestone save (RUN/saves/milestones/<name>.xml.gz)')
    rs.add_argument('--continue', dest='continue_', action='store_true',
                    help='every player continues as saved (x4ls continue --milestone SAVE): the save must be a milestone save')
    rs.add_argument('--spec', type=Path, help="that session's spec.json (x4ls new-session OUT/spec.json); not with --continue")
    rs.add_argument('--overlay', type=Path, help='the play overlay that session ran with (its recipe is used again; --continue: '
                                                 "default the recipe in the milestone's sidecar)")
    rs.add_argument('--gate-dll', type=Path, required=True)
    rs.add_argument('--out', type=Path, required=True, help='new session folder (capture overlay, save, session.json, overlay)')
    rs.add_argument('--minutes', type=float, help="length of the new session (default: the first session's)")
    rs.add_argument('--story', action='store_true', help="start the slots' stories again (default: the saved world keeps their state)")
    rs.add_argument('--save-every', type=float, metavar='MINUTES', help="periodic saves of the new session (default: the first session's)")
    rs.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=LUA_VALUE', help='further settings')
    rs.add_argument('--keep-player', metavar='ID', help="the saved ID of X4's own player object, when the save holds several named ones")
    rs.add_argument('--display', type=int, help="the prepare client's window on this monitor (1 = primary)")
    rs.add_argument('--no-focus', action='store_true', help="the prepare client's window never keeps the keyboard focus or the cursor")
    rs.add_argument('--game', type=Path)
    rs.add_argument('--lanes', type=Path)
    rs.add_argument('--timeout', type=int, default=900, help='seconds for the prepare step')
    rs.add_argument('--steam-fix', action='store_true')

    co = sub.add_parser('continue', help='a new session from a session save, every player as saved (src/lockstep/launcher/milestone.py)')
    what = co.add_mutually_exclusive_group(required=True)
    what.add_argument('--milestone', type=Path, help='RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz (its .json beside it)')
    what.add_argument('--save', type=Path, help='any session save: RUN/saves/c<K>-t<T>.xml.gz, RUN/saves/player/<name>-t<T>.xml.gz, '
                                                'a milestone save (its .json beside it)')
    co.add_argument('--session', type=Path, help="a save without a sidecar (an older build's): that session's session.json; with "
                                                 '--overlay, a folder with its play-recipe.json')
    co.add_argument('--gate-dll', type=Path, required=True)
    co.add_argument('--out', type=Path, required=True, help='new session folder (session-save.xml.gz, session.json, overlay)')
    co.add_argument('--overlay', type=Path, help="the first session's play overlay (default: the recipe the sidecar holds)")
    co.add_argument('--minutes', type=float, help="length of the new session (default: the first session's)")
    co.add_argument('--save-every', type=float, metavar='MINUTES', help="periodic saves of the new session (default: the first session's)")
    co.add_argument('--set', action='append', default=[], metavar='native_gate_KEY=LUA_VALUE', help='further settings')
    co.add_argument('--keep-player', metavar='ID', help="the saved ID of X4's own player object, when neither the sidecar nor its name tells")
    co.add_argument('--keep-flight', action='store_true',
                    help="keep the players' ships flying as saved (travel drive, speed, autopilot); default: every one starts at rest")
    co.add_argument('--players', type=int, help="more players than the save has (at most 8): the others join as new players, "
                                                 "each in its start's own ship (default: the save's count)")
    co.add_argument('--new-start', metavar='GAMESTART|K=GAMESTART[,...]',
                    help="with --players: the new players' start, or each one's (K=GAMESTART: an open slot's, which a joiner "
                         "picks with x4ls join --start); default: the game's own start")
    co.add_argument('--open', default='', metavar='K[,K...]',
                    help="with --players: these new players' slots start absent and are joined while the game runs (x4ls join)")
    co.add_argument('--card', action='append', default=[], metavar='K=FILE',
                    help="slot K starts fresh with this custom start card (editor XML or card JSON) on continue")
    co.add_argument('--add-dlc', default='', metavar='ID[,ID...]',
                    help='take DLC the save lacks into its world (ego_dlc_mini_01,ego_dlc_mini_02): player 1 plays this session '
                         'alone, saves, and everybody continues from that save; the older save stays as it is')
    co.add_argument('--gamedata', type=Path, help="this PC's unpacked game data (default: the launcher's tree of the X4 found, "
                                                  'unpacked once)')
    co.add_argument('--game', type=Path, help="this PC's X4 folder (default: Steam's libraries, then the folder chosen in "
                                              f'{MOD_NAME})')

    n = sub.add_parser('snapshot', help='capture a starting snapshot (new game + 12-ship gate fixture)')
    n.add_argument('--out', type=Path, required=True, help='new .xml.gz file')
    n.add_argument('--gamestart', default='custom_creative')
    n.add_argument('--timeout', type=int, default=900)
    n.add_argument('--game', type=Path)
    n.add_argument('--lanes', type=Path)
    n.add_argument('--seed', type=int, default=session.SESSION_SEED, help='X4 session seed of the new game (saved in its header)')
    n.add_argument('--steam-fix', action='store_true')

    c = sub.add_parser('clean', help='stop processes and remove views left by a crashed session')
    c.add_argument('--keep-views', action='store_true')

    t = sub.add_parser('triage', help='rerun a diverged session with diagnostic windows around its first mismatch')
    t.add_argument('run', type=Path, help='the diverged run directory (.local/runs/<time>)')
    t.add_argument('--steam-fix', action='store_true')
    t.add_argument('--report-only', type=Path, metavar='RERUN', help='only write the report of an existing rerun directory')

    f = sub.add_parser('steam-fix', help='register the running Steam pid so direct X4 starts can reach Steam')
    f.add_argument('--restore', action='store_true', help='put back the value recorded by steam-fix')

    universe_help = ("test only: run in a test universe of X4's galaxy with fewer clusters (tests/fixtures/universes, "
                     "tools/dev/small_universe.py; never in a kit). A session from a save runs that save's universe "
                     "without it (src/lockstep/launcher/universe.py)")
    for parser in (s, pl, j, starts_parser, ns, rs, co, n, t):
        parser.add_argument('--universe', choices=('full', 'tiny', 'small'), help=universe_help)
    args = p.parse_args(argv)
    if not getattr(args, 'webmap', False):
        return dispatch(args, wm)
    previous = os.environ.get('X4LS_WEBMAP')
    os.environ['X4LS_WEBMAP'] = '1'
    try:
        return dispatch(args, wm)
    finally:
        if previous is None:
            os.environ.pop('X4LS_WEBMAP', None)
        else:
            os.environ['X4LS_WEBMAP'] = previous


def dispatch(args, wm):
    from . import universe
    universe.choose(getattr(args, 'universe', None))
    if args.command in ('session', 'play', 'join') and getattr(args, 'snapshot', None):
        universe.follow_save(args.snapshot)
    elif args.command in ('resume', 'continue') and (getattr(args, 'save', None) or getattr(args, 'milestone', None)):
        universe.follow_save(getattr(args, 'save', None) or args.milestone)
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(line_buffering=True)  # progress lines reach a redirected log as they happen
    state = session.ROOT / '.local/x4ls'
    if args.command == 'doctor':
        return doctor(args)
    if args.command == 'starts':
        from . import newsession
        newsession.starts(args.game, show_all=args.all)
        return 0
    if args.command == 'continue' or (args.command == 'resume' and args.continue_):
        from . import milestone
        result = milestone.prepare(milestone.ContinueOptions(
            milestone=(args.milestone or args.save) if args.command == 'continue' else args.save, gate_dll=args.gate_dll, out=args.out,
            overlay=args.overlay, minutes=args.minutes, sets=args.set, save_every=args.save_every, keep_player=args.keep_player,
            session=getattr(args, 'session', None), keep_flight=getattr(args, 'keep_flight', False),
            players=getattr(args, 'players', None), new_start=new_start_arg(getattr(args, 'new_start', None)),
            open=open_slots_arg(getattr(args, 'open', '') if args.command == 'continue' else ''),
            gamedata=getattr(args, 'gamedata', None), game=getattr(args, 'game', None),
            slot_cards=slot_map(getattr(args, 'card', []), '--card', Path) if args.command == 'continue' else {},
            add_dlcs=tuple(name.strip() for name in getattr(args, 'add_dlc', '').split(',') if name.strip())))
        print(json.dumps(result, indent=2))
        return 0 if result['outcome'] == 'ready' else 1
    if args.command == 'resume':
        from . import resume
        if not args.spec or not args.overlay:
            raise SystemExit('x4ls resume needs --spec and --overlay (or --continue with a milestone save)')
        result = resume.resume(resume.ResumeOptions(save=args.save, spec=args.spec, overlay=args.overlay, gate_dll=args.gate_dll,
                                                    out=args.out, minutes=args.minutes, story=args.story, sets=args.set,
                                                    save_every=args.save_every, keep_player=args.keep_player, display=args.display,
                                                    focus=not args.no_focus, game=args.game, lanes=args.lanes,
                                                    timeout=args.timeout, steam_fix=args.steam_fix))
        return 0 if result['outcome'] == 'ready' else 1
    if args.command == 'new-session':
        from . import newsession
        def slots(texts, what):
            out = {}
            for text in texts:
                k, _, v = text.partition('=')
                if not k.isdigit() or not v or int(k) in out:
                    raise SystemExit(f'{what} takes K=VALUE once per slot, not {text!r}')
                out[int(k)] = v
            return out
        result = newsession.new_session(newsession.NewSessionOptions(
            base_start=args.base_start, players=args.players, mode=args.mode, out=args.out, gate_dll=args.gate_dll,
            starts=slots(args.start, '--start'), omit=slots(args.omit, '--omit'), minutes=args.minutes, open=args.open,
            save_every=args.save_every,
            story=tuple(int(k) for k in args.story.split(',') if k.strip()),
            story_if=tuple(int(k) for k in args.story_if.split(',') if k.strip()),
            plots={k: [p for p in v.split(',') if p] for k, v in slots(args.plot, '--plot').items()},
            unpiloted=tuple(int(k) for k in args.unpiloted.split(',') if k.strip()),
            piloted=tuple(int(k) for k in args.piloted.split(',') if k.strip()),
            hulls={k: tuple(v.split('@', 1)) for k, v in slots(args.hull, '--hull').items()},
            sets=args.set, game=args.game, lanes=args.lanes, timeout=args.timeout, steam_fix=args.steam_fix,
            display=args.display, focus=not args.no_focus, fixture_ships=args.fixture_ships, seta=args.seta or '',
            relations=args.relations or '', cards=slots(args.card, '--card'),
            card_rules={'cards': True, 'creative': not args.no_creative_cards, 'budget': args.card_budget,
                        'relations': not args.no_card_relations, 'relation_points': args.card_relation_points}))
        print(json.dumps(result, indent=2))
        return 0
    if args.command == 'snapshot':
        outcome = session.capture_snapshot(args.out, args.gamestart, args.game, args.lanes, args.timeout,
                                           seed=args.seed, steam_fix=args.steam_fix)
        return 0 if outcome == 'saved' else 1
    if args.command == 'clean':
        print(session.clean(state, args.keep_views))
        return 0
    if args.command == 'triage':
        from . import triage
        if args.report_only:
            first = json.loads((args.run / 'summary.json').read_text(encoding='utf-8'))['first_digest_mismatch']
            print(triage.report(args.report_only, first))
        else:
            triage.triage(args.run, steam_fix=args.steam_fix)
        return 0
    if args.command == 'steam-fix':
        if args.restore:
            print('ActiveProcess pid restored to', steam.restore(state / 'steam-fix.json'))
        else:
            previous, pid = steam.fix(state / 'steam-fix.json')
            print(f'ActiveProcess pid {previous} -> {pid}; undo with: x4ls steam-fix --restore')
        return 0
    if args.command == 'serve':
        from . import serve
        serve.run(serve.ServeOptions(overlay=args.overlay, server_file=args.server_file, bind=args.bind, load_wait=args.load_wait,
                                     stall_drop=args.stall_drop, idle_end=args.idle_end, idle_left=args.idle_left, keep_joins=args.keep_joins, join_max_pause=args.join_max_pause,
                                     join_catchup=args.join_catchup, games=args.games,
                                     **({'runs': args.runs} if args.runs else {})))
        return 0
    if args.command == 'master':
        return run_master(args)
    if args.command == 'webmap':
        from ..webmap import WebMapOptions, run as run_webmap
        if args.current:
            from ..webmap.playing import open_current
            return open_current()
        if args.open and args.host != '127.0.0.1':
            wm.error('--open requires 127.0.0.1')
        if args.peer_live_file and not args.live_file:
            wm.error('--peer-live-file requires --live-file')
        if args.local_stop and (args.host != '127.0.0.1' or args.base_path.strip('/ ')):
            wm.error('--local-stop requires 127.0.0.1 without a base path')
        return run_webmap(WebMapOptions(
            local_stop=args.local_stop,
            lanes=args.lanes,
            runs=args.runs,
            save=args.save,
            live_file=args.live_file,
            peer_live_file=args.peer_live_file,
            host=args.host,
            port=args.port,
            base_path=args.base_path,
            dashboard_url=args.dashboard_url,
            title=args.title,
            poll_seconds=args.poll_seconds,
        ), open_browser=args.open)
    if args.command == 'games':
        return netcli.run_games(args)
    if args.command == 'saved-games':
        return netcli.run_saved_games(args)
    if args.command == 'server-start':
        from . import serverstart
        return serverstart.main(args)
    width, height = (int(v) for v in args.size.lower().split('x'))
    if args.command == 'host':
        return netcli.run_lobby(netcli.lobby_options(args, width, height, netcli.host_request(args)))
    if args.command == 'server':
        request = netcli.server_request(args, os.environ)
        drawn = f'draws 1 step of every {args.draw}' if args.draw else 'draws nothing'
        if not (args.stop or args.restart):
            print(f'x4ls server: slot 1 here (parked, {drawn}), {args.slots - 1} drop-in slot(s), coop'
                  + (f', input window for players up to {args.ping_target} ms' if args.ping_target else ''), flush=True)
        return netcli.run_server(args, width, height, request)
    if args.command == 'join' and netcli.is_netplay_join(args):
        return netcli.run_lobby(netcli.lobby_options(args, width, height, netcli.join_request(args)))
    if args.command == 'join' and not args.overlay:
        raise SystemExit('x4ls join needs --overlay (or netplay\'s --code, --address or --game-id)')
    if args.command == 'lobby':
        from . import lobby
        result = lobby.run(lobby.LobbyOptions(overlay=args.overlay, snapshot=args.snapshot, port=args.port, bind=args.bind,
                                              lane=args.lane, load_wait=args.load_wait, width=width, height=height,
                                              game=args.game, lanes=args.lanes, steam_fix=args.steam_fix, timeout=args.timeout,
                                              close_when_over=args.close_when_over, stall_drop=args.stall_drop,
                                              player_closes=args.player_closes,
                                              lobby_timeout=args.lobby_timeout, auto=args.auto, show=args.show,
                                              server_file=args.server_file, kit=args.kit, master=args.master,
                                              no_master=args.no_master, request=args.request, restarted=args.restarted, state_mirror=args.state_mirror,
                                              relay_only=bool(getattr(args, 'relay_only', False)),
                                              dropin_direct=bool(getattr(args, 'drop_in_direct', False)),
                                              base_start=args.base_start, mode=args.mode, page_first=args.page_first,
                                              single_player_mark=args.single_player_mark, display=args.display,
                                              page_preview=args.page_preview, shots=args.shots,
                                              preview_pipe=args.preview_pipe, chat_name=args.chat_name,
                                              chat_key=getattr(args, 'chat_key', None),
                                              auto_start=args.auto_start))
        print(json.dumps(result, indent=2, default=str))
        return 0 if result['outcome'] in ('played', 'closed', 'preview') else 1
    if args.command == 'join' and args.starts:
        from . import hotjoin
        recipe = hotjoin.recipe_tools().read_recipe(args.overlay)
        if recipe is None:
            raise SystemExit(f'{args.overlay}: not a play overlay with a recipe')
        print(hotjoin.starts_text(recipe))
        return 0
    if args.command == 'join' and args.server_file:
        from . import lobby
        if (args.slot is None) == (args.start is None):
            raise SystemExit('x4ls join --server-file needs one of --slot K or --start GAMESTART')
        result = lobby.join_running(args.overlay, args.server_file, slot=args.slot, start=args.start, wait=args.wait,
                                    width=width, height=height, game=args.game, lanes=args.lanes, startup=args.startup,
                                    steam_fix=args.steam_fix, timeout=args.timeout, close_when_over=args.close_when_over,
                                    same_pc=args.same_pc,
                                    **({'state': session.ROOT / '.local/x4ls-join'} if args.same_pc else {}))
        print(json.dumps(result, indent=2))
        return 0 if result['outcome'] == 'played' else 1
    if args.command == 'join' and (not args.relay or not args.token or (args.slot is None) == (args.start is None)):
        raise SystemExit('x4ls join needs --relay, --token and one of --slot K or --start GAMESTART (x4ls join --overlay DIR --starts lists them)')
    if args.command == 'join' and args.start and args.arm_at is not None:
        raise SystemExit('x4ls join --start is for a hot join (no --arm-at)')
    if args.command == 'join' and args.arm_at is None:
        from . import hotjoin
        if args.snapshot or args.clients:
            raise SystemExit('a hot join (no --arm-at) takes no --snapshot or --clients: the join save and the slots come from the session')
        result = hotjoin.hot_join(hotjoin.HotJoinOptions(relay=args.relay, token=args.token, slot=args.slot, start=args.start,
                                                         fresh=bool(getattr(args, 'fresh', False)),
                                                         window=args.window,
                                                         overlay=args.overlay,
                                                         wait=args.wait, nonce=args.nonce, width=width, height=height, game=args.game,
                                                         lanes=args.lanes, startup=args.startup, steam_fix=args.steam_fix,
                                                         timeout=args.timeout, close_when_over=args.close_when_over,
                                                         same_pc=args.same_pc, display=args.display,
                                                         focus=not (args.no_focus or args.never_focus), never_focus=args.never_focus,
                                                         tile_skip=args.tile_skip, early=not args.late_boot, ask_first=args.ask_first,
                                                         fetch_delay=args.join_fetch_delay,
                                                         **({'state': session.ROOT / '.local/x4ls-join'} if args.same_pc else {})))
        print(json.dumps(result, indent=2))
        return 0 if result['outcome'] == 'played' else 1
    if args.command == 'join':
        if not args.clients or not args.snapshot:
            raise SystemExit('x4ls join --arm-at needs --clients and --snapshot')
        _, tick_hz, _ = session.play_settings(args.overlay, args.clients)
        result = session.join(session.JoinOptions(relay=args.relay, token=args.token, slot=args.slot, clients=args.clients,
                                                  adaptive=session.adaptive_window(args.overlay), window=args.window,
                                                  arm_at=args.arm_at, overlay=args.overlay, snapshot=args.snapshot, width=width,
                                                  height=height, game=args.game, lanes=args.lanes, startup=args.startup,
                                                  steam_fix=args.steam_fix, timeout=args.timeout,
                                                  close_when_over=args.close_when_over, tick_hz=tick_hz, same_pc=args.same_pc,
                                                  **({'state': session.ROOT / '.local/x4ls-join'} if args.same_pc else {})))
        print(json.dumps(result, indent=2))
        return 0 if result['outcome'] == 'played' else 1
    if args.command == 'play':
        args.clients = args.clients or play_clients(args.overlay, args.solo)
        lookahead, tick_hz, last = session.play_settings(args.overlay, args.clients)
        ticks = args.ticks or (last + session.PLAY_TAIL_TICKS if last else None)
        if not ticks:
            raise SystemExit('the overlay has no pilot window: pass --ticks')
        if not lookahead:
            print('note: a protocol 3 overlay (no lookahead): the relay cannot drop a stopped client, the others would wait')
        options = session.Options(clients=args.clients, overlay=args.overlay, snapshot=args.snapshot, ticks=ticks, tick_hz=tick_hz,
                                  lookahead=lookahead, timeout=args.timeout, width=width, height=height, game=args.game,
                                  lanes=args.lanes, startup=args.startup, steam_fix=args.steam_fix, parallel_boot=args.parallel_boot, play=True,
                                  stall_drop_ms=1000 * args.stall_drop if lookahead else 0, relay_args=args.relay_args,
                                  close_when_over=args.close_when_over, borderless=args.borderless, display=args.display, focus=not (args.no_focus or args.never_focus or args.background), never_focus=args.never_focus, background=args.background, tile_skip=args.tile_skip,
                                  keep_saves=args.keep_saves,
                                  remote_slots=tuple(int(v) for v in args.remote_slots.split(',') if v.strip()),
                                  bind=args.bind, allow_from=tuple(a for a in args.allow_from.split(',') if a.strip()),
                                  port=args.port, join_wait=args.join_wait, public_host=args.public_host,
                                  open_slots=tuple(int(v) for v in args.open.split(',') if v.strip()), solo=args.solo)
        options.adaptive = session.adaptive_window(args.overlay, options.open_slots, args.solo)
        # a join game (a slot is a slot): the overlay's rejoin slots run as such; --gone: those nobody plays at the start
        from . import netlobby
        options.rejoin_slots = tuple(netlobby.recipe_rejoin(args.overlay))
        options.gone_at_start = tuple(sorted({int(v) for v in args.gone.split(',') if v.strip()}))
        if not set(options.gone_at_start) <= set(options.rejoin_slots):
            raise SystemExit(f'--gone: rejoin slots of the overlay only ({",".join(map(str, options.rejoin_slots)) or "none"}; '
                             'build it with build_play_overlay.py --rejoin K)')
        options.net_delay_ms = args.net_delay
        # test rigs: a netplay game's end with its host (relay --end-with-host; docs/NETPLAY.md "When the host leaves")
        options.host_left_s = float(os.environ.get('X4LS_END_WITH_HOST') or 0)
        dyn = session.overlay_tick_dynamic(args.overlay, tick_hz)
        print(f'play: {args.clients} clients, relay ticks {ticks} ({ticks / tick_hz / 60:.0f} min at {tick_hz} Hz), lookahead '
              + (f'adaptive 1..{session.adaptive_kmax(tick_dynamic=dyn)}' if options.adaptive else f'{lookahead}') + ', stall drop ' + (f'{args.stall_drop:g} s' if lookahead else 'off') +
              (f', solo: only client {args.solo} starts' if args.solo is not None else ''))
        options.resync = True   # the host's /resync restarts this PC's game from the save of that moment (rejoin.play_watch)
        result = session.run(options)
        print(json.dumps(result, indent=2))
        # The host resynced (rejoin.play_continue): the save of the press continued as a new session, played with the same
        # settings, every player where the save has them; again for each resync.
        while result.get('rejoin', {}).get('save'):
            from . import rejoin
            try:
                made = rejoin.play_continue(result, Path(options.overlay) / 'native' / 'x4lan_gate_64.dll')
            except SystemExit as error:
                print(f'resync: the continued game could not be made: {error}')
                return 1
            for name in ('X4LS_TEST_DESYNC', 'X4LS_TEST_SCRIPT', rejoin.TEST_RESTART):   # a rig's forced split, scripted press, stop + restart: the first round's
                if os.environ.pop(name, None):
                    print(f'resync: {name} applies to the first round only: the continued game runs without it')
            lookahead, tick_hz, last = session.play_settings(made[0], args.clients)
            options = dataclasses.replace(options, overlay=made[0], snapshot=made[1], rejoin=None, client_hook=None,
                                          restart_origin=result['rejoin']['save'],
                                          control_file=None, alive_to=None, lookahead=lookahead, tick_hz=tick_hz,
                                          ticks=args.ticks or (last + session.PLAY_TAIL_TICKS if last else options.ticks))
            options.adaptive = session.adaptive_window(made[0], options.open_slots, args.solo)
            result = session.run(options)
            print(json.dumps(result, indent=2))
        return 0 if result['outcome'] == 'played' else 1
    options = session.Options(clients=args.clients, overlay=args.overlay, snapshot=args.snapshot, ticks=args.ticks,
                              tick_hz=args.tick_hz, observe=args.observe, lookahead=args.lookahead,
                              timeout=args.timeout, width=width, height=height, game=args.game, lanes=args.lanes,
                              keep_views=args.keep_views, fast=args.fast, startup=args.startup, steam_fix=args.steam_fix, parallel_boot=args.parallel_boot,
                              checkpoint_at=args.checkpoint_at,
                              stop_after_desync=args.stop_after_desync, relay_args=args.relay_args, net_delay_ms=args.net_delay)
    result = session.run(options)
    return 0 if result['outcome'] in ('passed', 'checkpointed') else 1


if __name__ == '__main__':
    sys.exit(main())
