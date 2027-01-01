"""x4ls's netplay commands for scripts and tests (docs/NETPLAY.md; docs/LAUNCHER.md "Netplay"):

  x4ls host --players N [--name NAME] [--public] [lobby options]   host a game (x4ls lobby with HOST|... chosen)
  x4ls host --milestone RUN/saves/milestones/<name>.xml.gz          host the game continued from a milestone save
  x4ls join --code CODE | --address HOST[:PORT][,...] | --game-id ID [lobby options]   join one
  x4ls games [--lan] [--json]                                       the public games (and the LAN's), no X4

host and join are x4ls lobby with the page's first request already made: the same X4, page and flow as a click in
the Multiplayer menu (--show opens the page, so what happens can be watched)."""
import json
import os
from pathlib import Path
import time

from . import lobby, netkit, netplay, nocard, session

LIST_LAN_S = 2.5


def add_netplay_options(parser, with_port=True):
    """The options x4ls lobby, host and join share for netplay."""
    parser.add_argument('--webmap', action='store_true', help='offer a local map from loading until this session ends')
    parser.add_argument('--kit', type=Path, help='the kit folder (default: the kit around this checkout, if any)')
    parser.add_argument('--master', default='', metavar='URL',
                        help='the master server (default: X4MP_MASTER, else master.json beside the kit)')
    parser.add_argument('--no-master', action='store_true', help='LAN games only: invite codes, addresses, LAN discovery')
    parser.add_argument('--relay-only', action='store_true',
                        help=f'hosting with the master: the game runs through the server\'s relay, no port mapping is tried on '
                             f'the router (NAT-PMP, PCP, UPnP) and no reachability probe; also {netplay.RELAY_ONLY_ENV}=1')
    parser.add_argument('--drop-in-direct', action='store_true',
                        help=f'hosting drop-in slots with the master on this PC\'s own relay when the server reaches it, else the '
                             f'server\'s: the default ({netplay.DROPIN_DIRECT_ENV}=0: always the server\'s). Asked for here or '
                             f'with 1, a continued game leaves places open for later without asking the server')
    parser.add_argument('--state-mirror', type=Path, metavar='FILE', help='write the page\'s state here too')
    parser.add_argument('--base-start', default='', metavar='GAMESTART',
                        help=f'hosting: the start of every player, the session made here (default {netkit.HOST_SESSION_START}; '
                             'x4ls host puts it into its HOST request as the Start of the page does; a story start gives '
                             'each player its own copy of the story)')
    parser.add_argument('--mode', choices=('coop', 'factions'), default='', help='hosting: the new session\'s mode (default coop)')
    parser.add_argument('--chat-name', default=None, metavar='NAME',
                        help="this player's name in the chat (default: the one kept in the multiplayer profile); a continued "
                             'game gives each returning player the slot of its name')
    parser.add_argument('--chat-key', default=None, metavar='KEY[,KEY]',
                        help="the keys that open this player's chat: one character, F1..F12 or X4's key name such as backslash "
                             "(default: the page's Chat key, a /chatkey kept in the profile, else / and \\; a key this player's own "
                             'X4 controls bind is swapped for a free one, said in one start line)')
    if with_port:
        parser.add_argument('--port', type=int, default=netplay.RELAY_UDP_PORT,
                            help="the host's port (UDP for the relay and TCP for the lobby/files)")
        parser.add_argument('--bind', default='',
                            help='hosting: the address put into invite codes (listeners bind every interface anyway)')


def add_lobby_options(parser):
    """The menu and session options of x4ls host (x4ls join has its own of the same names)."""
    parser.add_argument('--lane', type=int, default=0, help='the local view and profile (default: the first free one)')
    parser.add_argument('--load-wait', type=int, default=30, metavar='SECONDS')
    parser.add_argument('--lobby-timeout', type=int, default=0, metavar='SECONDS')
    parser.add_argument('--stall-drop', type=float, default=15, metavar='SECONDS')
    parser.add_argument('--show', action='store_true', help='the Multiplayer page opens by itself')
    parser.add_argument('--size', default='1280x720')
    parser.add_argument('--timeout', type=int, default=0)
    parser.add_argument('--close-when-over', action='store_true')
    parser.add_argument('--game', type=Path)
    parser.add_argument('--lanes', type=Path)
    parser.add_argument('--steam-fix', action='store_true')


def add_parsers(sub):
    host = sub.add_parser('host', help='host a netplay game: x4ls lobby with Host chosen (the master server, else the LAN)')
    host.add_argument('--players', type=int, help='the players who load the game together: 2..8 (1..7 with --drop-in); default 2, '
                                                 "with --milestone the milestone's; with --continue more than the save "
                                                 "has: the others are new players")
    host.add_argument('--session', type=Path, metavar='SESSION_JSON', dest='milestone_session',
                      help="with --milestone, a save without a sidecar (an older build's): that session's session.json")
    host.add_argument('--overlay-recipe', type=Path, metavar='DIR', dest='milestone_overlay',
                      help='with --session: a folder with that session\'s play-recipe.json (its play overlay)')
    host.add_argument('--milestone', type=Path, metavar='FILE',
                      help='the game continues from this milestone save (RUN/saves/milestones/<story>-M<n>-slot<k>.xml.gz, its .json '
                           'beside it): x4ls continue makes the session to host, joiners download it as any hosted session')
    host.add_argument('--keep-flight', action='store_true', dest='milestone_keep_flight',
                      help="with --milestone: the players' ships fly on as saved (travel drive, speed, autopilot); default: at rest")
    host.add_argument('--continue', dest='continue_save', metavar='SAVE_ID',
                      help="the game continues from this save of this PC's saved games (the page's Continue a game): the id "
                           "of any save (x4ls saved-games --all lists every save; a game's line in x4ls saved-games is its "
                           "newest save), or a game's id for its newest save; every player as saved, each back in the slot "
                           'of its chat name')
    host.add_argument('--slot', type=int, default=0, metavar='K', dest='continue_slot',
                      help="with --continue: this PC plays player K of that game (default: its own player in it, as the "
                           "save records it or its chat name says; else player 1). Slot 1 is then a joiner's like any other")
    host.add_argument('--new-start', default='', metavar='GAMESTART|K=GAMESTART[,...]', dest='continue_new_start',
                      help="with --continue and --players above the save's count: the new players' start, or each one's "
                           "(K=GAMESTART; default: the game's own start)")
    host.add_argument('--open', default='', metavar='K[,K...]', dest='continue_open',
                      help="with --continue: these players join while the game runs (drop-in places): new players' "
                           "slots (--players above the save's count) or returning players' who may come later (they get "
                           "their ship and things back when they join); never 1; the others load with everyone")
    host.add_argument('--add-mod', action='append', default=[], metavar='FOLDER', dest='continue_mods',
                      help='with --continue SAVE_ID: the game goes on with this installed mod too (its folder name; once for '
                           'each, also for what it needs); every player needs it, and the save itself stays as it is')
    host.add_argument('--start-after', type=int, default=0, metavar='S',
                      help="with --continue: start the game S seconds after hosting with the players who are there and ready "
                           "(the host alone too: every missing player stays parked); default: when every player is there")
    host.add_argument('--drop-in', type=int, default=0, metavar='M',
                      help="M more slots, joined while the game runs (on the master server's relay; players + M <= 8)")
    host.add_argument('--name', default='', help='the game\'s name in the public list (at most 40 bytes)')
    host.add_argument('--public', action='store_true', help='list the game publicly and announce it on the LAN')
    add_netplay_options(host)
    add_lobby_options(host)
    server = sub.add_parser('server', help='a headless server: x4ls host unattended, this X4 is slot 1 and parked (draws '
                                           '1 step of every --draw), every other slot is a drop-in slot (docs/NETPLAY.md '
                                           '"Headless server")')
    server.add_argument('--slots', type=int, default=netplay.PLAYERS_MAX, metavar='N',
                        help=f'slots of the game, the server\'s own slot 1 included: 2..{netplay.PLAYERS_MAX} (default {netplay.PLAYERS_MAX}: '
                             f'{netplay.PLAYERS_MAX - 1} dormant hot-join slots)')
    server.add_argument('--draw', type=int, default=SERVER_DRAW_DEFAULT, metavar='N',
                        help=f'the server draws one step of every N (default {SERVER_DRAW_DEFAULT}: every step, as the players do); '
                             '0: none (a PC without a GPU: software Vulkan)')
    server.add_argument('--graphics-card', action='store_true',
                        help="this PC's graphics card draws the server's pictures; default in the server package: no card is "
                             'used or needed (nocard.py), elsewhere the card')
    server.add_argument('--ping-target', type=int, default=0, metavar='MS',
                        help='opt-in: plan the fixed input window for players up to MS round trip (the master\'s drop-in '
                             'window for that ping, k=7 at 200 ms); default: the drop-in window of today (k=1)')
    asks = server.add_mutually_exclusive_group()
    asks.add_argument('--stop', action='store_true',
                      help='end the server that runs in this --lane: the game is saved, its next start goes on from there')
    asks.add_argument('--restart', action='store_true', help='the server that runs in this --lane saves the game and starts it again')
    asks.add_argument('--new', action='store_true', help="a new game (default: this --lane's last game goes on from its newest save)")
    server.add_argument('--name', default='', help='the game\'s name in the public list (at most 40 bytes)')
    server.add_argument('--public', action='store_true', help='list the game publicly and announce it on the LAN')
    add_netplay_options(server)
    add_lobby_options(server)
    easy = sub.add_parser('server-start', help='the server package\'s START SERVER: checks this PC, asks a few questions the first '
                                               'time, starts x4ls server and shows the join code (serverstart.py)')
    word = easy.add_mutually_exclusive_group()
    word.add_argument('--settings', action='store_true', help='ask the questions again; nothing is started')
    word.add_argument('--stop', action='store_true', help='save the game and end the server')
    word.add_argument('--fresh', action='store_true', help='save, end the server and start it again: X4 gives its memory back')
    word.add_argument('--new', action='store_true', help='begin a new game')
    saved = sub.add_parser('saved-games', help="this PC's saved multiplayer games (the page's Continue a game); no X4")
    saved.add_argument('--runs', type=Path, help='the runs folder (default: the kit\'s .local/runs)')
    saved.add_argument('--all', action='store_true', help='every save of every game (autosaves, named saves, milestones), '
                                                          'each with the id host --continue takes')
    saved.add_argument('--game', metavar='ID', help='every save of this game: its id, or the id of any of its saves')
    saved.add_argument('--json', action='store_true')
    games = sub.add_parser('games', help='list the public games of the master server (and the LAN\'s with --lan); no X4')
    games.add_argument('--kit', type=Path)
    games.add_argument('--master', default='', metavar='URL')
    games.add_argument('--no-master', action='store_true')
    games.add_argument('--lan', action='store_true', help='also listen for LAN announcements (2.5 s)')
    games.add_argument('--json', action='store_true')


def add_join_options(join):
    """x4ls join's netplay forms (the relay, server and hot join forms stay as they are)."""
    join.add_argument('--code', help='netplay: a join code (K7QX-3FNA) or a long LAN invite code (X4MP-...)')
    join.add_argument('--address', metavar='HOST[:PORT][,...]',
                      help='netplay: the host\'s address (LAN, VLAN, VPN); the port is its lobby (TCP, default 47000)')
    join.add_argument('--game-id', metavar='ID', help='netplay: a game of the public list (x4ls games)')
    add_netplay_options(join, with_port=False)
    join.add_argument('--lane', type=int, default=0)
    join.add_argument('--show', action='store_true')
    join.add_argument('--lobby-timeout', type=int, default=0, metavar='SECONDS')
    join.add_argument('--stall-drop', type=float, default=15, metavar='SECONDS')


def is_netplay_join(args):
    return bool(getattr(args, 'code', None) or getattr(args, 'address', None) or getattr(args, 'game_id', None))


def join_request(args):
    chosen = [value for value in (args.code, args.address, args.game_id) if value]
    if len(chosen) != 1:
        raise SystemExit('x4ls join takes one of --code, --address or --game-id')
    start = getattr(args, 'start', None) or ''
    if start and not netplay.START_ID.fullmatch(start):
        raise SystemExit(f'--start: invalid gamestart id {start!r}')
    fresh = bool(getattr(args, 'fresh', False))
    suffix = (f'|start={start}' if start else '') + ('|fresh=1' if fresh else '')
    if args.game_id:
        return f'JOINGAME|{args.game_id}{suffix}'
    return f'JOINCODE|{args.code or args.address}{suffix}'


def add_mods(args):
    """--add-mod FOLDER with --continue: ticked for that save, as on the page's Continue form (savemods.py). True with any."""
    names = list(getattr(args, 'continue_mods', None) or [])
    if names:
        from . import savemods
        if not savemods.on() or not all(netplay.MOD_FOLDER.fullmatch(name) for name in names):
            raise SystemExit('--add-mod FOLDER: the folder name of an installed mod (once for each)')
        savemods.tick(args.continue_save, names)
    return bool(names)


def host_request(args):
    if getattr(args, 'continue_save', None):
        if getattr(args, 'milestone', None) or getattr(args, 'base_start', ''):
            raise SystemExit('--continue: the saved game keeps its start (no --milestone or --base-start)')
        if not netplay.SAVE_ID.fullmatch(args.continue_save):
            raise SystemExit('--continue: a saved game\'s id (16 hex digits; x4ls saved-games lists them)')
        slot = getattr(args, 'continue_slot', 0) or 0
        if slot and not 1 <= slot <= 8:
            raise SystemExit('--slot K: a player 1..8 of the saved game')
        players = getattr(args, 'players', None) or 0   # more than the save has: new players (add-player, 9 Dec)
        new_start = getattr(args, 'continue_new_start', '') or ''
        opened = getattr(args, 'continue_open', '') or ''
        if players and not netplay.PLAYERS_MIN <= players <= netplay.PLAYERS_MAX:
            raise SystemExit(f'--players with --continue: {netplay.PLAYERS_MIN}..{netplay.PLAYERS_MAX} (at least the saved count)')
        starts = ''
        if '=' in new_start:   # each new player's own start (add-player 3): CONTINUE's starts=K:GAMESTART,...
            starts = new_start.replace('=', ':').replace(' ', '')
            new_start = ''
            if not (players and netplay.CONTINUE_KEYS['starts'].fullmatch(f'starts={starts}')
                    and netplay.continue_starts(starts) is not None):
                raise SystemExit('--new-start K=GAMESTART[,K=GAMESTART]: new players 2..8, each once, with --players')
        if new_start and not (players and netplay.CONTINUE_KEYS['start'].fullmatch(f'start={new_start}')):
            raise SystemExit('--new-start: a gamestart id, with --players above the saved count')
        opened = opened.replace(' ', '')
        if opened and not (netplay.CONTINUE_KEYS['open'].fullmatch(f'open={opened}')
                           and netplay.continue_open(opened) is not None):
            raise SystemExit('--open K[,K]: players 2..8, each once (new players with --players, or returning ones)')
        return (f"CONTINUE|{'1' if args.public else '0'}|{args.continue_save}|{netplay.clean_name(args.name)}"
                + (f'|slot={slot}' if slot else '') + (f'|players={players}' if players else '')
                + (f'|start={new_start}' if new_start else '') + (f'|starts={starts}' if starts else '')
                + (f'|open={opened}' if opened else '') + ('|mods=1' if add_mods(args) else ''))
    extra = getattr(args, 'drop_in', 0) or 0
    if getattr(args, 'players', None) is None:
        args.players = (netkit.milestone_players(args.milestone, getattr(args, 'milestone_session', None))
                        if getattr(args, 'milestone', None) else 2)
    if not netplay.host_counts_valid(args.players, extra):
        if extra:
            raise SystemExit(f'--players and --drop-in: at least 1 player and 1 drop-in slot, {netplay.PLAYERS_MAX} together at most')
        raise SystemExit(f'--players must be {netplay.PLAYERS_MIN}..{netplay.PLAYERS_MAX}')
    public = '1' if args.public else '0'
    players = f'{args.players}+{extra}' if extra else str(args.players)
    start = getattr(args, 'base_start', '') or ''   # the game's start, as the page's Start sends it (every player's)
    if start and not netplay.START_ID.fullmatch(start):
        raise SystemExit(f'--base-start: {start!r} is not a gamestart id (x4ls starts lists them)')
    if start and getattr(args, 'milestone', None):
        raise SystemExit('--base-start and --milestone: a continued game keeps the start it was saved with')
    return f'HOST|{public}|{players}|{netplay.clean_name(args.name)}' + (f'|{start}' if start else '')


# Every step, as a player's PC does. With one step of every 30 drawn, X4 worked out the flight map of the big Teladi station
# otherwise on the server than on the friends' PCs, and ships flew otherwise there (31 Dec: 6 of 6
# rounds unlike, parted in 2; every step drawn: 32 maps and 9,560 steps alike).
SERVER_DRAW_DEFAULT = 1
PING_TARGET_MAX = netplay.SERVER_PING_TARGET_MAX


def server_request(args, environ):
    """x4ls server: its HOST request (slot 1 = this X4, slots 2..N drop-in, coop) and the environment it runs with:
    X4LS_PARKED=1:<draw> (session.parked_tail: only slot 1 acts on it) and X4LS_SERVER_PING_TARGET (nethost: the
    drop-in window asked for that ping). environ is changed in place (this process and the X4 it starts)."""
    if not 2 <= args.slots <= netplay.PLAYERS_MAX:
        raise SystemExit(f'--slots must be 2..{netplay.PLAYERS_MAX} (the server\'s slot 1 included)')
    if not 0 <= args.draw <= 3600:
        raise SystemExit('--draw must be 0..3600 steps per drawn frame (0: none)')
    if args.ping_target and not 0 < args.ping_target <= PING_TARGET_MAX:
        raise SystemExit(f'--ping-target must be 1..{PING_TARGET_MAX} ms')
    # factions (a company each): the friends' companies are slots 2..N's own; slot 1's, X4's player faction, belongs to nobody
    args.mode, args.players, args.drop_in = args.mode or 'coop', 1, args.slots - 1
    environ.setdefault(netplay.DROP_IN_ENV, '1')   # headless servers always host drop-in slots 2..N
    environ['X4LS_PARKED'] = f'1:{args.draw}'
    environ['X4LS_SERVER_SLOT'] = '1'   # netkit: the session's recipe carries native_gate_server_slot = 1
    if args.ping_target:
        environ['X4LS_SERVER_PING_TARGET'] = str(args.ping_target)
    else:
        environ.pop('X4LS_SERVER_PING_TARGET', None)
    return host_request(args)


def lobby_options(args, width, height, request):
    """x4ls lobby's options for x4ls host or join (the page's first request made)."""
    if netplay.parse_request(request) is None:
        raise SystemExit(f'not a request: {request}')
    return lobby.LobbyOptions(kit=args.kit, master=args.master, no_master=args.no_master, state_mirror=args.state_mirror,
                              base_start=args.base_start, mode=args.mode, port=getattr(args, 'port', netplay.RELAY_UDP_PORT),
                              bind=getattr(args, 'bind', ''), lane=args.lane, load_wait=getattr(args, 'load_wait', 30),
                              lobby_timeout=args.lobby_timeout, stall_drop=args.stall_drop, show=args.show, width=width,
                              height=height, timeout=args.timeout, close_when_over=args.close_when_over, game=args.game,
                              lanes=args.lanes, steam_fix=args.steam_fix, request=request, milestone=getattr(args, 'milestone', None),
                              milestone_session=getattr(args, 'milestone_session', None),
                              milestone_overlay=getattr(args, 'milestone_overlay', None),
                              milestone_keep_flight=getattr(args, 'milestone_keep_flight', False),
                              chat_name=getattr(args, 'chat_name', None), chat_key=getattr(args, 'chat_key', None),
                              auto_start=True,
                              relay_only=bool(getattr(args, 'relay_only', False)),
                              dropin_direct=bool(getattr(args, 'drop_in_direct', False)),
                              start_after=getattr(args, 'start_after', 0) or 0)


SERVER_STATE = Path('.local') / 'server'   # below the kit's repository folder: the game each lane's server ran last


def run_server(args, width, height, request):
    """x4ls server: goes on with this lane's last game from its newest save, else (or with --new, --continue) a new one, and keeps
    it (serverkeep.py). --stop and --restart speak to the server that runs in this lane."""
    from . import serverkeep, stayawake
    state = session.ROOT / SERVER_STATE
    if args.stop or args.restart:
        word, asked_at = ('STOP' if args.stop else 'RESTART'), time.time()
        serverkeep.ask(state, args.lane, word)
        answer = serverkeep.wait_answer(state, args.lane, asked_at, word=word)
        if answer is None:
            serverkeep.request_path(state, args.lane).unlink(missing_ok=True)
        print(json.dumps(answer or {'word': word, 'what': 'no answer'}), flush=True)
        return 0 if (answer or {}).get('what') in ('stopped', 'restarts') else 1
    if nocard.use(os.environ, session.ROOT.parent, args.graphics_card):
        print('x4ls server: no graphics card is used', flush=True)
    shape = {'slots': args.slots, 'public': bool(args.public), **({'name': args.name} if args.name else {})}
    keep = serverkeep.ServerKeep(state, args.lane, shape=shape)
    own = bool(args.new or getattr(args, 'continue_save', None) or getattr(args, 'milestone', None))
    with stayawake.held(lambda text: print(text, flush=True)):   # a PC that sleeps ends the game for everybody in it
        result = serverkeep.run(lobby_options(args, width, height, request), keep, first=not own)
    # only this of the result: the rest names the game's code, its secret at the lobby server and addresses, and people send this log
    print(json.dumps({k: result[k] for k in ('outcome', 'ended', 'error') if result.get(k)}, indent=2, default=str))
    return 0 if result.get('outcome') in ('played', 'closed') else 1


def run_lobby(options):
    result = lobby.run(options)
    print(json.dumps(result, indent=2, default=str))
    return 0 if result.get('outcome') in ('played', 'closed') else 1


def list_games(kit, master_url, lan=False, net=None, log=print):
    """The public games of the master server (and the LAN's): rows of dicts, as x4ls games prints them."""
    net = net or netplay.Network()
    rows = []
    module = net.get('masterclient')
    if master_url and module is not None:
        client = module.MasterClient(master_url)
        try:
            games = client.games(kit.release)
        except netplay.master_error_types(net) as error:
            log(f'the master server does not answer: {netplay.error_why(error)}')
            games = []
        for game in games:
            if isinstance(game, dict):
                rows.append({'where': 'public', **netplay.game_row(game, kit.release)})
    elif master_url:
        log('this checkout has no master client (package 2): no public list')
    if lan:
        landisco = net.get('landisco')
        found = landisco.scan(LIST_LAN_S) if landisco is not None else []
        for index, entry in enumerate(found[:netplay.LAN_SHOWN_MAX], 1):
            row = netplay.lan_row(index, entry, kit.release)
            row.update(where='lan', code=str(entry.get('code') or '-'), candidates=list(entry.get('candidates') or []),
                       tcp_port=entry.get('tcp_port'))
            rows.append(row)
    return rows


SAVE_KIND_WORDS = {'periodic': 'autosave', 'player': 'saved', 'milestone': 'milestone'}


def run_saved_games(args):
    """x4ls saved-games: one line per saved game (its newest save first), as the page lists them; --all: every save of
    every game under its game's line, each with the id host --continue takes; --game ID: every save of that game (its
    id, or the id of any of its saves). --json: the rows, each with its saves ('list', all of them)."""
    from . import savedgames, session
    runs = args.runs or session.ROOT / '.local/runs'
    wanted = getattr(args, 'game', None)
    every = getattr(args, 'all', False) or bool(wanted)
    rows = savedgames.page_rows(runs, limit=200, saves_limit=None)
    if wanted:
        rows = [row for row in rows if row['game'] == wanted or any(save['id'] == wanted for save in row['list'])]
        if not rows:
            print(f'no saved game {wanted} in {runs}')
            return 1
    if args.json:
        print(json.dumps(rows, indent=1))
        return 0
    for row in rows:
        if not every:
            print(f"{row['id']}  {row['date']}  {row['name']}: {row['save']}, {row['players']} players ({row['names']}), "
                  f"{row['mode']}, {row['start']}, played {row['played']}, {row['saves']} save(s)")
            continue
        print(f"{row['name']}: game {row['game']}, {row['mode']}, {row['start']}, last saved {row['date']}, "
              f"{row['saves']} save(s)")
        for slot in row.get('slots') or ():   # names-1: who sat in which slot, and when
            print(f'  {savedgames.slot_line(slot)}')
        for save in row['list']:
            kind = SAVE_KIND_WORDS.get(save['kind'], save['kind'])
            by = f", saved by {save['by']}" if save.get('by') else ''
            print(f"  {save['id']}  {save['date']}  {kind:9}  played {save['played']:>5}  {save['save']} ({save['names']}{by})")
    if not rows:
        print(f'no saved games in {runs}')
    return 0


def run_games(args, net=None):
    from . import netlobby
    kit = netkit.Kit(args.kit or netkit.kit_root_of_checkout())
    options = lobby.LobbyOptions(kit=args.kit, master=args.master, no_master=args.no_master)
    url = netlobby.master_url(options, kit)
    rows = list_games(kit, url, args.lan, net)
    if args.json:
        print(json.dumps(rows, indent=2))
        return 0
    if not url:
        print('no master server is configured (X4MP_MASTER, master.json or --master)')
    for row in rows:
        compatible = 'yes' if row['compatible'] else 'another release'
        if row['where'] == 'public':
            print(f"{row['id']:12} {row['name'][:40]:40} {row['players']}/{row['max']} {row['state']:8} "
                  f"{row.get('mode') or '-':6} {compatible}")
        else:
            print(f"lan {row['index']:<8} {row['name'][:40]:40} {row['players']}/{row['max']} code {row['code']:9} "
                  f"{','.join(row['candidates'])}:{row['tcp_port']} {compatible}")
    if not rows:
        print('no games')
    return 0
