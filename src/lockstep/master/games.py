"""A game on the master: what the host registered, who has joined, how it was started, and the API's answers about it.

Everything here is held in memory under the server's lock (server.Master); keep.py writes the games that go on without
the server and reads them at its next start: a field added here is written by itself, or belongs in keep's lists. The registration is checked field by field: a game name is the only free text anyone can
publish, so it is short, printable and escaped wherever it is shown; nothing personal is asked for or kept beyond the
public IP each request comes from (it decides who may send to a relay and who sees a host's LAN addresses)."""
from dataclasses import dataclass, field
import ipaddress
import json
import re
import threading
import time
import unicodedata

NAME_MAX = 40                     # characters of a game name (the LAN announcement's 40 bytes, url-encoded there)
RELEASE = re.compile(r'[0-9a-z][0-9a-z._-]{0,63}')   # release.json's '<12 hex>-<12 hex>', and test builds
X4_BUILD = re.compile(r'x4-[0-9]{1,9}')   # the launcher's game.build_name: 'x4-<X4 build number>'
SHA256 = re.compile(r'[0-9a-f]{64}')
JSON_LEVELS_MAX = 20              # objects and lists in one another in the data a launcher sends as it is (manifest, card)
SECRET = re.compile(r'[0-9a-f]{32}')
GAME_ID = re.compile(r'[0-9a-f]{16}')
WANTS = ('auto', 'direct', 'relay')
PLAYERS_MIN = 2
PLAYERS_MAX = 8
PORT_MIN = 1024
PORT_MAX = 65535
LAN_CANDIDATES_MAX = 16
CLIENT_STATE = re.compile(r'[a-z_]{0,24}')
GAMESTART = re.compile(r'[a-z0-9_]{1,64}')   # a game's start, as X4's gamestarts.xml names it
TICK_LIMIT = 1 << 31
# The host's word after a desync (POST .../resync, docs/NETPLAY.md "Restart after a desync (master)"): what its relay
# hears in the control line 'resync <info>' (ticks, slots: digits, hex, ':', ',', '-'); never free text.
RESYNC_INFO = re.compile(r'[0-9a-f:,-]{0,120}')
# info's first word '2' ('2', '2:...', '2,...'; not '2f40'): the host saved, every client ends now (the game restarts)
RESYNC_SAVED = re.compile(r'2(?![0-9a-f])')
# A joiner's step (POST .../step, docs/NETPLAY.md "Joiner steps and the host's Start"): what it does now, shown on the
# host's page instead of "Getting ready". Shown, never trusted for anything.
STEPS = ('lookup', 'download', 'overlay', 'restart', 'x4', 'load', 'ready', 'error')
STEP_WHY_MAX = 80                 # characters of an error's reason
STEP_BYTES_MAX = 1 << 40
AWAY_S = 180                      # a player who left for X4's restart or with an error is shown this long


class BadRequest(ValueError):
    """A request body that cannot be taken; the text says which field (shown on the page)."""


@dataclass
class Player:
    slot: int
    ticket: str
    host: bool
    ip: str                  # the public IP of this player's last request (learned, never claimed)
    joined: float
    seen: float              # monotonic time of the last request with this ticket
    ready: bool = False
    ready_at: float = 0.0    # wall time of the readiness (the load second is 30 s after the last one)
    page: bool = False       # its ready (the host: its start) said its X4 shows the page: the load needs no long margin
    name: str = ''           # its chat name as its join said it (9 Dec; '' from an older launcher): the lobby's rows
    tick: int = 0            # the last heartbeat's tick and state (shown, never trusted for anything)
    pings: dict = field(default_factory=dict)   # {region: ms} this player measured to the relay sites (sites.py)
    state: str = ''
    step: dict | None = None # the joiner's step (parse_step), or None (a joiner of an older release says none)
    step_at: float = 0.0     # monotonic time the step last changed (what, or done/bytes moving on)
    launcher: str = ''       # the joining launcher's own id (lobbyfix-3, 12 Dec; '' from an older one): its next join
                             # retakes this slot (an earlier attempt that died half-way never locks it out)
    beat_s: float = 0.0      # the heartbeat period its join announced (0: an older launcher, player_idle_s applies)
    card: dict | None = None # its custom start card (its ready's 'card', 17 Dec; None: none or an older launcher). Data
                             # passed to the host only; the host's launcher checks it against its own rules and game data
    start: str = ''          # per-joiner chosen gamestart id (Step 5; '': session default)
    fresh: bool = False      # rejoiner opted to start fresh instead of resuming previous ship/slot (Step 5)


@dataclass
class StoredFile:
    path: object
    size: int
    sha256: str


@dataclass
class Game:
    game_id: str
    code: str
    secret: str
    name: str
    public: bool
    release: str
    players_max: int
    session_sha256: str
    open_slots: tuple
    want: str
    direct: dict | None
    lan: dict | None
    host_ip: str
    created: float           # wall time
    heartbeat: float         # monotonic time of the last heartbeat (or of the registration)
    changed: threading.Condition
    players: dict = field(default_factory=dict)      # slot -> Player
    files: dict = field(default_factory=dict)        # name -> StoredFile (the session's data files)
    join_sizes: dict = field(default_factory=dict)   # name -> StoredFile of the join files received (the budget's part)
    bytes_stored: int = 0                            # every stored file of the game (released with the game)
    uploading: set = field(default_factory=set)      # names being uploaded now (one upload per name at a time)
    uploading_bytes: dict = field(default_factory=dict)   # name -> announced length of an upload under way (game_bytes_max)
    state: str = 'lobby'     # 'lobby', 'started', 'ended'
    mode: str | None = None  # 'direct' or 'relay' once started
    start: dict | None = None
    starting: bool = False   # a start (a relay being started) is under way
    relay: object = None     # relays.RelayGame of a relay-mode game
    stamp: int = 1           # grows with every change a lobby answer shows
    ended_at: float = 0.0    # monotonic
    end_reason: str = ''
    gone_slots: set = field(default_factory=set)     # slots whose player left after the start (not given out again)
    vacated_slots: dict = field(default_factory=dict)  # slot -> monotonic time: played open/rejoin slot vacated on relay (reclaimable/recyclable)
    recycle_grace_s: float = 0.0  # optional grace period (s) before a different player recycles a vacated slot
    leaving_joins: set = field(default_factory=set)  # gone slots whose player left during its join: free if it fails
    gamestart: str = ''      # the session's start (a gamestart id) as the host named it, for the list; '' unknown
    allowed_starts: tuple = ()  # optional whitelist of valid gamestart ids for per-joiner start picker (Step 5)
    adaptive: bool = False   # the host's session can run the adaptive window (relay mode: the master's relay runs it)
    slot_keys: dict = field(default_factory=dict)    # a continued game: slot -> key of its saved player's chat name
    # A continued game (9 Dec, slot select): slot -> the chat name of the player who last played it (the host's saved
    # names), and the slots that are new players (a continue with more players than the save has): the lobby shows them.
    slot_names: dict = field(default_factory=dict)
    new_slots: tuple = ()
    # The host's slot: 1, or in a continued game hosted by another of its players that player's slot (hostslot, 7 Dec:
    # whoever continues a save plays its own player); slot 1 is then given by its name key like any other.
    host_slot: int = 1
    stand_in: tuple = ()     # a continued game started without these saved players: its relay stands in for them
    x4: str = ''               # the host's X4 build ('x4-611726'), '' from a launcher before 15 Dec: joins compare it
    host_starts: bool = False  # the host's release starts the game itself (its Start): no automatic start when full
    away: dict = field(default_factory=dict)         # slot -> (step, monotonic time): left for a restart or an error
    removed: dict = field(default_factory=dict)      # ticket -> slot: players the host removed (kick); told so at their polls
    # A join game (a slot is a slot, the recipe's rejoin slots; sync-4, 13 Dec): these slots are joined again while it
    # runs by whoever comes with the code, a player that left included (the host's join resync sends its players back
    # into the running game). An older host sends none: only open slots nobody had are given after the start.
    rejoin_slots: tuple = ()
    restarting: bool = False  # the host restarts it after a desync (resync '2...'): once ended it is kept and its code
                              # reserved for the restart limits.restart_keep_s (docs/NETPLAY.md "Restart after a desync")
    # The host's virtual-LAN addresses (Hamachi, Radmin, ZeroTier, Tailscale; never a site's LAN range) and ports
    # (docs/NETPLAY.md "The connection path"): given to every joiner with its ticket; when the probe does not reach the
    # host and every joiner proved it reaches the host's lobby port before the start, the game runs on the host's relay.
    vlan: dict | None = None
    path: str = ''           # a started direct game: 'vlan' when its players reach the host over a virtual LAN
    # Lobby-first (Option B): the lobby opens immediately with a lightweight manifest (DLCs, mods, start, rules) before
    # the host builds or uploads the 3 session files. Once all 3 SESSION_FILES are uploaded on Start, session_pending
    # flips to False, session_sha256 is set, non-host players are unreadied, and long polls wake.
    session_pending: bool = False
    manifest: dict | None = None
    report_save: bool = True  # host opt-out for retaining session save & input journal for replay tests

    @property
    def present_slots(self):
        """The slots that load together at the start (every slot that is not open)."""
        return [slot for slot in range(1, self.players_max + 1) if slot not in self.open_slots]

    def touch(self):
        """Something a lobby answer shows has changed: wake the long polls."""
        self.stamp += 1
        self.changed.notify_all()

    def free_slot(self, name_key=None, want=None, fresh=False, now=None):
        """The slot a new player gets now, or None: before the start the slots of the common load first, then the open
        ones (their players join the running game); after the start:
          1. Explicit `want` slot if free & reclaimable (when not `fresh`).
          2. Returning player's own vacated/rejoin slot matched by `name_key` (when not `fresh`) — preserves ship/progress.
          3. Never-used dormant open slots (zero collision with departed players).
          4. Recyclable vacated/rejoin slots once all dormant open slots are taken (oldest vacated first, respecting
             `recycle_grace_s`)."""
        taken = set(self.players) | self.gone_slots
        if self.state == 'lobby' and name_key and self.slot_keys:
            for slot in self.present_slots:
                if slot not in taken and self.slot_keys.get(slot) == name_key:
                    return slot
        if self.state == 'lobby' and self.slot_keys:
            for slot in self.present_slots:
                if slot not in taken and not self.slot_keys.get(slot):
                    return slot
        if self.state == 'lobby':
            for slot in self.present_slots + list(self.open_slots):
                if slot not in taken:
                    return slot
            return None
        if self.state == 'started':
            now = time.monotonic() if now is None else now
            back = [slot for slot in self.rejoin_slots if slot not in self.players]
            vacated = [slot for slot in sorted(self.vacated_slots) if slot not in self.players and slot != self.host_slot]
            reclaimable = sorted(set(back) | set(vacated))
            if want in reclaimable and not fresh:
                return want
            if name_key and self.slot_keys and not fresh:
                for slot in reclaimable:
                    if self.slot_keys.get(slot) == name_key:
                        return slot
            for slot in self.open_slots:
                if slot not in taken and slot not in self.vacated_slots:
                    return slot
            recyclable = sorted(
                (self.vacated_slots.get(slot, 0.0), slot)
                for slot in reclaimable
                if slot not in self.vacated_slots or (now - self.vacated_slots[slot]) >= self.recycle_grace_s
            )
            return recyclable[0][1] if recyclable else None
        return None

    def joinable_count(self):
        taken = set(self.players) | self.gone_slots
        if self.state == 'lobby':
            return sum(1 for slot in range(1, self.players_max + 1) if slot not in taken)
        if self.state == 'started':
            dormant = {slot for slot in self.open_slots if slot not in taken and slot not in self.vacated_slots}
            reclaimable = {slot for slot in set(self.rejoin_slots) | set(self.vacated_slots)
                           if slot not in self.players and slot != self.host_slot}
            return len(dormant | reclaimable)
        return 0


def require(condition, why):
    if not condition:
        raise BadRequest(why)


def is_int(value):
    return type(value) is int


def clean_name(value):
    """A game name as the host typed it: 1..40 printable characters, surrounding spaces dropped."""
    require(isinstance(value, str), 'name: text')
    name = value.strip()
    require(1 <= len(name) <= NAME_MAX, f'name: 1 to {NAME_MAX} characters')
    for character in name:
        category = unicodedata.category(character)
        require(category[0] != 'C' and category not in ('Zl', 'Zp'), 'name: printable characters only')
    return name


def port_pair(value, what):
    require(isinstance(value, dict), f'{what}: an object with udp_port and tcp_port')
    for key in ('udp_port', 'tcp_port'):
        port = value.get(key)
        require(is_int(port) and PORT_MIN <= port <= PORT_MAX, f'{what}.{key}: a port {PORT_MIN}..{PORT_MAX}')
    return {'udp_port': value['udp_port'], 'tcp_port': value['tcp_port']}


def lan_address(text):
    """A LAN candidate a host advertises: a dotted IPv4 address a PC can have (no loopback, link-local, multicast)."""
    try:
        address = ipaddress.ip_address(text)
    except ValueError:
        return False
    if not isinstance(address, ipaddress.IPv4Address):
        return False
    if address.is_loopback or address.is_link_local or address.is_multicast or address.is_unspecified:
        return False
    return str(address) == text and text != '255.255.255.255'


def parse_lan(value):
    if value is None:
        return None
    require(isinstance(value, dict), 'lan: an object or null')
    candidates = value.get('candidates')
    require(isinstance(candidates, list) and 1 <= len(candidates) <= LAN_CANDIDATES_MAX,
            f'lan.candidates: 1 to {LAN_CANDIDATES_MAX} addresses')
    require(all(isinstance(ip, str) and lan_address(ip) for ip in candidates), 'lan.candidates: dotted IPv4 addresses')
    ports = port_pair(value, 'lan')
    return {'candidates': list(dict.fromkeys(candidates)), **ports}


SITE_RANGES = tuple(ipaddress.IPv4Network(net) for net in ('10.0.0.0/8', '172.16.0.0/12', '192.168.0.0/16'))
VLAN_KINDS = ('hamachi', 'radmin', 'tailscale', 'zerotier', 'wireguard', 'netbird', 'nebula', 'other')
REACH_KEY = re.compile(r'[0-9a-f]{32}')   # a joiner's proof that it reached the host's lobby: reach_key(ticket)


def vlan_address(text, adapter=False):
    """A virtual-LAN candidate: a LAN candidate outside a site's own ranges (those never go to another public IP),
    or inside them when the host found it on a virtual-LAN adapter (adapter=True: ZeroTier on 10.147/16 and the like)."""
    if not lan_address(text):
        return False
    return adapter or not any(ipaddress.ip_address(text) in network for network in SITE_RANGES)


def parse_vlan(value):
    """The host's virtual-LAN addresses ({candidates, udp_port, tcp_port, kinds?}); None without them (a host before
    16 Dec sends none) and for anything this master does not take: the game is registered all the same, it only never
    takes this path (an optional field never refuses a game). A site's own LAN address is kept only when kinds is one
    named adapter kind per candidate (the host found it on a ZeroTier / WireGuard / ... adapter); never beside 'other'."""
    if not isinstance(value, dict):
        return None
    candidates = value.get('candidates')
    if not isinstance(candidates, list):
        return None
    kinds = value.get('kinds')
    kinds = kinds if isinstance(kinds, list) else []
    paired = len(kinds) == len(candidates)
    kept = [ip for index, ip in enumerate(candidates[:LAN_CANDIDATES_MAX])
            if isinstance(ip, str) and vlan_address(ip, paired and kinds[index] in VLAN_KINDS and kinds[index] != 'other')]
    try:
        ports = port_pair(value, 'vlan')
    except BadRequest:
        return None
    kinds = [kind for kind in kinds[:LAN_CANDIDATES_MAX] if kind in VLAN_KINDS]
    if not kept:
        return None
    return {'candidates': list(dict.fromkeys(kept)), **ports, 'kinds': list(dict.fromkeys(kinds))}


def reach_key(ticket):
    """The key a joiner's check-in carries to the host before the start (the host reports the keys it saw; the master
    matches them to its players' tickets): the first 32 hex of the ticket's SHA-256. The host never learns the ticket."""
    import hashlib
    return hashlib.sha256(str(ticket).encode('ascii', 'replace')).hexdigest()[:32]


def parse_reached(value):
    """The start's reached: the reach keys the host's lobby took check-ins with (an empty set without them, a host
    before 16 Dec, and for anything else: the game then starts as before, never refused for it)."""
    if not isinstance(value, list):
        return set()
    return {key for key in value[:4 * PLAYERS_MAX] if isinstance(key, str) and REACH_KEY.fullmatch(key)}


MANIFEST_MAX_BYTES = 16 * 1024   # a lobby-first manifest as JSON (dlcs, mods, start, mode, rules)


def flat(value, levels=JSON_LEVELS_MAX):
    """Whether objects and lists in `value` stand in one another at most `levels` deep. JSON of a few KiB can be thousands
    deep, and everything that walks it (an answer, keep.py's file) would end in a RecursionError."""
    layer = [value]
    for _ in range(levels + 1):
        layer = [one for held in layer if isinstance(held, (dict, list))
                 for one in (held.values() if isinstance(held, dict) else held)]
        if not layer:
            return True
    return False


def parse_manifest(value):
    """A lobby-first manifest ({dlcs, mods, base_start, mode, story, players_max, open_slots, card_rules, ...}),
    checked as bounded JSON data (<= 16 KiB), or None."""
    if value is None:
        return None
    require(isinstance(value, dict), 'manifest: an object or null')
    require(flat(value), f'manifest: at most {JSON_LEVELS_MAX} levels of objects and lists')
    size = len(json.dumps(value, separators=(',', ':')).encode('utf-8'))
    require(size <= MANIFEST_MAX_BYTES, f'manifest: {size} bytes, at most {MANIFEST_MAX_BYTES}')
    return value


def parse_new_game(body):
    """The fields of POST /api/v1/games, checked; BadRequest names the first wrong one."""
    name = clean_name(body.get('name'))
    public = body.get('public')
    require(isinstance(public, bool), 'public: true or false')
    release = body.get('release')
    require(isinstance(release, str) and RELEASE.fullmatch(release), 'release: the release string of release.json')
    players_max = body.get('players_max')
    require(is_int(players_max) and PLAYERS_MIN <= players_max <= PLAYERS_MAX, 'players_max: 2..8')
    session_pending = body.get('session_pending') is True
    manifest = parse_manifest(body.get('manifest'))
    session_sha = body.get('session_sha256')
    if session_pending and (session_sha is None or session_sha == ''):
        session_sha = ''
    else:
        require(isinstance(session_sha, str) and SHA256.fullmatch(session_sha), 'session_sha256: 64 lowercase hex digits')
    open_slots = body.get('open_slots', [])
    require(isinstance(open_slots, list) and all(is_int(slot) for slot in open_slots), 'open_slots: slot numbers')
    require(len(set(open_slots)) == len(open_slots), 'open_slots: each slot once')
    require(all(2 <= slot <= players_max for slot in open_slots), f'open_slots: slots 2..{players_max} (slot 1 is the host)')
    want = body.get('want', 'auto')
    require(want in WANTS, 'want: auto, direct or relay')
    direct = body.get('direct')
    if direct is not None:
        direct = port_pair(direct, 'direct')
    require(want != 'direct' or direct is not None, 'want direct: needs direct ports')
    gamestart = body.get('gamestart', '')
    require(isinstance(gamestart, str) and (gamestart == '' or GAMESTART.fullmatch(gamestart)),
            'gamestart: a gamestart id (a-z, 0-9, _; at most 64)')
    host_slot = body.get('host_slot', 1)
    require(is_int(host_slot) and 1 <= host_slot <= players_max, f'host_slot: a slot 1..{players_max}')
    require(host_slot == 1 or not open_slots, 'host_slot: a game with drop-in slots is hosted as slot 1')
    x4 = body.get('x4', '')
    require(isinstance(x4, str) and (x4 == '' or X4_BUILD.fullmatch(x4)), "x4: the X4 build, like 'x4-611726'")
    rejoin_slots = body.get('rejoin_slots', [])
    require(isinstance(rejoin_slots, list) and all(is_int(slot) and 1 <= slot <= players_max and slot != host_slot
                                                   for slot in rejoin_slots) and len(set(rejoin_slots)) == len(rejoin_slots),
            f'rejoin_slots: slots 1..{players_max} but the host\'s, each once')
    report_save = body.get('report_save', True)
    require(isinstance(report_save, bool), 'report_save: true or false')
    return {'x4': x4, 'rejoin_slots': tuple(sorted(rejoin_slots)), 'host_slot': host_slot, 'name': name, 'public': public,
            'release': release, 'players_max': players_max, 'session_sha256': session_sha,
            'session_pending': session_pending, 'manifest': manifest, 'report_save': report_save,
            'open_slots': tuple(sorted(open_slots)), 'want': want, 'direct': direct, 'lan': parse_lan(body.get('lan')),
            'vlan': parse_vlan(body.get('vlan')),
            'gamestart': gamestart, 'adaptive': body.get('adaptive') is True, 'host_starts': body.get('host_starts') is True,
            'slot_keys': parse_slot_keys(body.get('slot_keys'), players_max, host_slot),
            'slot_names': parse_slot_names(body.get('slot_names'), players_max),
            'new_slots': parse_new_slots(body.get('new_slots'), players_max)}


def parse_slot_names(value, players_max):
    """A continued game's slot_names ({"2": "Ben", ...}: the chat name of the player who last played each slot, as the
    host's save says; shown in the lobby, never used to give a slot): {slot: name}; {} without it."""
    if value is None:
        return {}
    require(isinstance(value, dict) and len(value) <= PLAYERS_MAX, 'slot_names: {slot: name}')
    out = {}
    for key, name in value.items():
        require(isinstance(key, str) and key.isdigit() and 1 <= int(key) <= players_max,
                f'slot_names: slots 1..{players_max}')
        out[int(key)] = clean_name(name)
    return out


def parse_new_slots(value, players_max):
    """A continued game's new_slots ([3, ...]: slots the save has no player for yet): a sorted tuple; () without it."""
    if value is None:
        return ()
    require(isinstance(value, list) and all(is_int(slot) and 1 <= slot <= players_max for slot in value)
            and len(set(value)) == len(value), f'new_slots: slots 1..{players_max}, each once')
    return tuple(sorted(value))


def clean_player_name(value):
    """A joiner's chat name (join's name): the printable text, at most NAME_MAX characters; '' when it is not one (a
    name is only shown, so a bad one is left out instead of refusing the join)."""
    try:
        return clean_name(value) if value is not None else ''
    except BadRequest:
        return ''


def parse_turn(value):
    """Optional Cloudflare TURN relayed endpoint from POST .../start: {'host': <ipv4>, 'port': <int>} or None."""
    if value is None:
        return None
    require(isinstance(value, dict), 'turn: {host, port}')
    host = value.get('host')
    port = value.get('port')
    if not isinstance(host, str):
        raise BadRequest('turn.host: dotted IPv4 address')
    try:
        addr = ipaddress.ip_address(host.strip())
    except ValueError:
        raise BadRequest('turn.host: dotted IPv4 address') from None
    require(isinstance(addr, ipaddress.IPv4Address) and not addr.is_unspecified, 'turn.host: valid IPv4 address')
    require(is_int(port) and PORT_MIN <= port <= PORT_MAX, f'turn.port: {PORT_MIN}..{PORT_MAX}')
    return {'host': str(addr), 'port': port}


def parse_continues(value):
    """A restarted game's continues ({"game_id": <16 hex>, "secret": <32 hex>}: the game it continues, with that game's
    secret): (game_id, secret), or None without it."""
    if value is None:
        return None
    require(isinstance(value, dict), 'continues: {game_id, secret} of the game it continues')
    game_id, secret = value.get('game_id'), value.get('secret')
    require(isinstance(game_id, str) and GAME_ID.fullmatch(game_id), 'continues.game_id: 16 lowercase hex digits')
    require(isinstance(secret, str) and SECRET.fullmatch(secret), 'continues.secret: 32 lowercase hex digits')
    return game_id, secret


def parse_resync(body):
    """POST .../resync's info: '' without it."""
    info = body.get('info', '')
    require(isinstance(info, str) and RESYNC_INFO.fullmatch(info), 'info: up to 120 of 0-9 a-f : , -')
    return info


def parse_slot_keys(value, players_max, host_slot=1):
    """A continued game's slot_keys ({"2": "<32 hex>", ...}: the key of each slot's saved player's chat name, a hash,
    never the name): {slot: key}; none without it. Every slot but the host's: 2..N, or with another host slot 1 too."""
    if value is None:
        return {}
    require(isinstance(value, dict) and len(value) <= PLAYERS_MAX, 'slot_keys: {slot: key}')
    keys = {}
    low = 2 if host_slot == 1 else 1
    for slot, key in value.items():
        require(isinstance(slot, str) and slot.isdigit() and low <= int(slot) <= players_max and int(slot) != host_slot,
                f'slot_keys: slots {low}..{players_max}' + (f' but {host_slot} (the host)' if host_slot != 1 else ''))
        require(isinstance(key, str) and SECRET.fullmatch(key), 'slot_keys: a key is 32 lowercase hex digits')
        keys[int(slot)] = key
    return keys


def parse_heartbeat(body):
    tick = body.get('tick', 0)
    require(is_int(tick) and 0 <= tick < TICK_LIMIT, 'tick: a tick number')
    state = body.get('state', '')
    require(isinstance(state, str) and CLIENT_STATE.fullmatch(state), 'state: up to 24 letters a-z or _')
    return tick, state


def parse_step(value):
    """A joiner's step ({"what": ..., "done": 0..1, "bytes": [done, total], "why": text}), checked: the dict kept, or
    BadRequest."""
    require(isinstance(value, dict), 'step: an object')
    what = value.get('what')
    require(what in STEPS, 'step.what: ' + ', '.join(STEPS))
    step = {'what': what}
    done = value.get('done')
    if done is not None:
        require(isinstance(done, (int, float)) and not isinstance(done, bool) and 0 <= done <= 1, 'step.done: 0..1')
        step['done'] = round(float(done), 3)
    amounts = value.get('bytes')
    if amounts is not None:
        require(isinstance(amounts, list) and len(amounts) == 2 and all(is_int(n) and 0 <= n <= STEP_BYTES_MAX for n in amounts)
                and amounts[0] <= amounts[1], 'step.bytes: [done, total]')
        step['bytes'] = list(amounts)
    why = value.get('why')
    if why is not None:
        require(isinstance(why, str), 'step.why: text')
        kept = ''.join(ch for ch in why if ch.isprintable())[:STEP_WHY_MAX].strip()
        if kept:
            step['why'] = kept
    return step


def step_row(step, since, now):
    """A step as a lobby answer shows it: the step and its age in whole seconds (the host's stall hint)."""
    return dict(step, age_s=max(0, int(now - since)))


def build_refusal(game, x4):
    """Why a joiner of X4 build `x4` may not join `game` (None: it may). Two X4 builds do not play one game (a mixed-build
    census has not shown their simulation equal; launcher game.build_refusal). A host from before 15 Dec says no build:
    only the release is compared, as before. A joiner of a game that has one must say its own (the release check already
    keeps out every launcher from before 15 Dec: one that says none has not verified its X4)."""
    if not game.x4 or x4 == game.x4:
        return None
    if not isinstance(x4, str) or not X4_BUILD.fullmatch(x4):
        return (f'this game runs X4 build {game.x4[3:]} and this PC did not say its X4 build: every player needs the same '
                'X4 build (start the launcher again, then join again)')
    return (f'this game runs X4 build {game.x4[3:]} and this PC X4 build {x4[3:]}: every player needs the same X4 build '
            '(let Steam update X4 on every PC, then join again)')


def summary(game, release, now):
    """A game as the public list and the code lookup show it."""
    return {'game_id': game.game_id, 'name': game.name, 'release': game.release,
            'compatible': (release == game.release) if release is not None else None,
            'players': len(game.players), 'players_max': game.players_max, 'state': game.state, 'mode': game.mode,
            'open_slots_free': game.joinable_count(), 'age_s': max(0, int(now - game.created)),
            **({'gamestart': game.gamestart} if game.gamestart else {})}


CARD_MAX_BYTES = 64 * 1024   # a custom start card as JSON (the launcher's own limit is the same)
CARD_NAME_MAX = 64


def card_of(value):
    """A ready's 'card', checked as data only: a JSON object of at most CARD_MAX_BYTES, or None (no card). The master
    never reads its content beyond the name; the host's launcher checks the card itself. BadRequest names why."""
    if value is None:
        return None
    if not isinstance(value, dict):
        raise BadRequest('card: an object or null')
    if not flat(value):
        raise BadRequest(f'card: at most {JSON_LEVELS_MAX} levels of objects and lists')
    size = len(json.dumps(value, separators=(',', ':')).encode('utf-8'))
    if size > CARD_MAX_BYTES:
        raise BadRequest(f'card: {size} bytes, at most {CARD_MAX_BYTES}')
    return value


def card_name(card):
    """The card's name for every player's lobby row: printable, at most CARD_NAME_MAX characters ('' when it has none)."""
    name = card.get('name') if isinstance(card, dict) else None
    if not isinstance(name, str):
        return ''
    return ''.join(c for c in name if c.isprintable())[:CARD_NAME_MAX]


def lobby_answer(game, player, pending_joins=None, now=None):
    """GET .../lobby for `player`: the players, the state, the start. Additions to the contract's fields: `slot` (the
    asker's own); for the host of a direct game each player's `ip` (its relay's --allow-file, learned by the master);
    `send_join` for a saver of a relay-mode drop-in game (the join files it is to upload); a joiner's `step` (1 Dec)
    with its age, `away` (who left for X4's restart or with an error lately) and `host_starts`."""
    now = time.monotonic() if now is None else now
    rows = []
    for slot in sorted(game.players):
        member = game.players[slot]
        row = {'slot': slot, 'ready': member.ready, 'host': member.host}
        if member.name:
            row['name'] = member.name
        if player.host and (game.mode == 'direct' or game.path == 'turn'):
            row['ip'] = member.ip
        if member.step is not None and (not member.host or game.state == 'started'):   # the host's: its load (loadui-1)
            row['step'] = step_row(member.step, member.step_at, now)
        if member.card is not None:
            row['card_name'] = card_name(member.card)
            if player.host:
                row['card'] = member.card   # the whole card to the host only: it makes the session
        rows.append(row)
    answer = {'ok': True, 'stamp': game.stamp, 'state': game.state, 'slot': player.slot, 'players': rows,
              'start': game.start, 'host_starts': game.host_starts,
              'slot_choice': True,   # 9 Dec: POST .../slot moves a joiner to a free slot before the start
              'host_move': True,     # 11 Dec (slotui-1): POST .../move: the host moves or swaps joiners before the start
              'load_steps': True,    # 11 Dec (loadui-1): the host's step too once the game has started (its load)
              'cards': True}         # 17 Dec: a ready's 'card' (a player's custom start) reaches the host
    if game.state == 'lobby':
        answer['session_pending'] = bool(game.session_pending)
        if game.manifest is not None:
            answer['manifest'] = dict(game.manifest)
    if game.state == 'lobby' and game.files:   # 17 Dec: the session files as now (the host may make them again before the
        # start with the players' own custom starts: a joiner fetches them again and says ready again)
        answer['files'] = {name: {'size': stored.size, 'sha256': stored.sha256} for name, stored in sorted(game.files.items())}
    if game.slot_names:
        answer['slot_names'] = {str(slot): name for slot, name in sorted(game.slot_names.items())}
    if game.new_slots:
        answer['new_slots'] = list(game.new_slots)
    away = [{'slot': slot, 'step': step_row(step, at, now)} for slot, (step, at) in sorted(game.away.items())
            if slot not in game.players and now - at < AWAY_S]
    if away:
        answer['away'] = away
    if pending_joins:
        wanted = [{'tick': tick, 'slot': slot} for tick, (slot, saver, _sha) in sorted(pending_joins.items())
                  if saver == player.slot]
        if wanted:
            answer['send_join'] = wanted
    return answer
