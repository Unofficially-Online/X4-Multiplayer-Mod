"""The host's TCP lobby of a netplay game (same port as the UDP relay, every interface) and the joiner's side of it.

One JSON line comes in on each connection (lobby.send / lobby.Lines, as x4ls lobby's admissions always had):
- a join of a game hosted without a master server: {'join': 1, 'release': R, 'kit': K or None, 'token': T or None}.
  A public game takes anyone of the same release; a private one only with the invite code's token. The answer
  names the slot, the relay token and the session files the host's file service offers (TCP, the relay's port);
  the joiner says {'ready': true} once it has built its overlay (since 9 Dec: and its X4 shows the page, 'page': true).
  The start goes to every player on the connection. Before it (9 Dec, slot select) a joiner may say {'take': K}: it
  moves to that free slot (first come), the answer {'moved': K} or {'slot_refused': why}; the 'here' lines carry
  every player's chat name (the hello's name) and slot_info (whose player each slot was) with slot_choice true.
- a check-in of a master game's player in direct mode: {'checkin': GAME_ID, 'slot': K}, once, before the load. The
  address the host sees it from (public, LAN, VLAN or VPN) is what the relay allows (docs/NETPLAY.md "VLANs": who may
  send to a relay is learned, never claimed). Before the start (16 Dec, docs/NETPLAY.md "The connection path") a joiner
  checks in at the host's virtual-LAN addresses with 'reach': its reach key (the first 32 hex of its ticket's SHA-256):
  the host reports the keys to the master's start, which runs the game on this PC's relay when every joiner did.
- a player's load while the game loads (loadview): {'loads': TOKEN or GAME_ID, 'slot': K, 'step': ...}, answered with
  every player's phase ({'loads': [...]}) and closed.
- an older launcher's join (x4ls lobby before netplay): {'token': T, 'kit': K}: a LAN game of the same playtest kit;
  it is ready at once and its start message has the fields it knows.
A join of a game the master holds is refused with the game's code, so the joiner can take the code path instead.
"""
from dataclasses import dataclass
import hmac
import os
from pathlib import Path
import re
import select
import socket
import threading
import time

from . import game, hostswitches, lobby, session

REACH_KEY = re.compile(r'[0-9a-f]{32}')   # a joiner's reach key (master/games.reach_key)
HELLO_WAIT_S = 10          # a connection that says nothing for this long is closed
CONNECT_TIMEOUT_S = 1.5    # each LAN candidate gets this long (NETPLAY.md "Same site, other VLAN")
BACKLOG = 16


class AllowList:
    """The relay's allowed sources: the addresses the host's lobby took connections from, in a set (the session file
    service reads it live) and in a file the relay reads again whenever it changes (--allow-file)."""

    def __init__(self, path):
        self.path = Path(path)
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.addresses = {'127.0.0.1'}   # this PC's own game sends from the loopback address
        self.path.write_text('127.0.0.1\n', encoding='ascii')

    def add(self, address):
        if not session.IPV4.fullmatch(address) or address in self.addresses:
            return False
        self.addresses.add(address)
        with self.path.open('a', encoding='ascii') as out:
            out.write(address + '\n')
        return True


@dataclass
class Player:
    lines: object          # lobby.Lines of the joiner's connection
    ip: str                # the source address the host saw (the relay allows it)
    local: str             # this PC's address the joiner reached (the relay host for that joiner)
    ready: bool
    legacy: bool           # an older launcher: no ready message, the start in the fields it knows
    step: dict | None = None   # the joiner's step ({'step': ...} lines, netplay.clean_step), for the host's page
    step_at: float = 0.0       # monotonic time it last changed
    page: bool = False         # its ready said its X4 shows the page (a launcher since 9 Dec): the short lead
    name: str = ''             # its chat name (the hello's name, 9 Dec; '' from an older launcher)
    card: dict | None = None   # its custom start card / start pick (lobby-first LAN)
    files_sha: str = ''        # the session save SHA-256 this joiner confirmed ready with


class Runs(str):
    """The refusal of a game that runs and has no free place: whoever asks waits in its waiting room, when it has one."""


def one_listener(server):
    """The options of a listening TCP socket whose port belongs to one program. On Windows SO_REUSEADDR lets a second
    program listen on the same port, and each takes some of the calls: a player behind a Resync got the code of another
    game whose host had its lobby on that port too, and never came back (25 Dec). Without it Windows refuses the second
    one, and a port whose lobby just closed is free at once even while its players' connections end; elsewhere the option
    only allows the latter."""
    if os.name != 'nt':
        server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)


AWAY_S = 180   # a joiner who left for X4's restart or with an error is shown this long on the host's page
LOADS = 'the game is loading'   # the refusal of a friend who has to wait until it runs
MOVES = 'the game is just getting its join code'   # ... and of one with the home code while it goes over to the server
KNOCK_S = 15   # a saved player's PC refused this lately still tries to come in (it asks every 5 s at most: netjoin.poll_every)


class GameHost:
    """The host's TCP lobby. port: the host port (UDP relay and TCP lobby/files share it on every interface
    (NETPLAY.md: no primary interface)."""

    def __init__(self, port, clients, release, kit, allow, log=print, bind='0.0.0.0', public=False, token='', host_slot=1):
        self.port = port
        self.clients = clients
        # The host's own slot: 1, or in a continued game the player this PC was in it (savedgames.own_slot); every other
        # slot, slot 1 then too, is a joiner's.
        self.host_slot = host_slot
        self.release = release
        self.kit = kit
        self.allow = allow
        self.log = log
        self.public = public
        self.token = token
        self.moving = False        # a home game on its way to the lobby server: nobody gets a place here (homecode.Door)
        self.knocks = {}           # slot -> (monotonic time, why): the saved players refused lately (knocking)
        self.game_id = None        # a master game: check-ins are taken for it, joins are sent to its code
        self.code = ''
        self.checkin_slots = set() # the master's joined slots that may check in
        self.checked_in = {}       # slot -> the address it checked in from
        self.reach_keys = {}       # slot -> the reach key its check-in carried (The connection path; reached())
        self.noted = set()         # slots whose prepared game the log compared (note_prepared)
        self.files = {}            # the session files a LAN joiner downloads: name -> {size, sha256}
        self.file_port = 0
        self.external_port = 0       # router-mapped external UDP port (0 = self.port)
        self.external_lobby_port = 0 # router-mapped external TCP port (0 = self.port)
        self.session_files = None    # netfiles.FileHost(listen=False) handed X4NS connections on this same TCP port
        self.session_pending = False   # lobby-first (Option B): lobby open with manifest before session build
        self.manifest = None           # lightweight manifest ({dlcs, mods, base_start, mode, ...}) while pending
        self.players = {}          # slot -> Player
        self.slot_keys = {}        # a continued game: slot -> key of its saved player's chat name (savedgames.name_key)
        self.place_keys = {}       # the same with the places of friends who have no name (nethost.given_keys)
        self.pending = []          # (Lines, ip, local, since)
        self.away = {}             # slot -> (step, monotonic time): left for X4's restart or with an error
        self.host_name = ''        # the host's chat name, and a continued game's slot_info (netplay.slot_info): the
        self.slot_info = []        # 'here' lines and the host's page show whose player each slot was (9 Dec)
        self.prepared = None       # the host's prepared game's fingerprint (prepfinger): every joiner compares its own
        self.mods = None           # the host's exact mod record ([...] or [] for vanilla; None = unknown/legacy)
        # Drop-in slots of a game on this PC's own relay (LAN or direct, 11 Dec; docs/NETPLAY.md "Drop-in games without
        # the server"): not part of the common load; before the start they are given after the common load's slots, after
        # it only they are. A drop-in player gets a late start (hotjoin.hot_join against this PC's relay) once it is ready
        # and the game runs; the join files come through this lobby's port (join_files: a joinfiles.FileService without a
        # listener, handed every connection whose first bytes are X4JF).
        self.open_slots = frozenset()
        self.join_files = None
        self.by_room = None        # by_room(): True while a new player comes in by the waiting room alone (HostJob.third_waits)
        self.late_start = None     # after start(): {port, arm_at, token} for the drop-in players' late starts
        self.late_given = {}       # open slot -> monotonic time its player was given a late start (held while it joins)
        self.played = set()        # open slots this PC's relay took for a join (relay rows; gone with their players)
        # A slot is a slot (a join game: hotjoin-2): the session's rejoin slots (every slot 2..N). The ones nobody plays at
        # the Start and the ones whose player dropped later (the relay's DROP row) are `gone`: given as late starts while
        # the game runs, to a returning player by its name key first (slot_for), and kept so until the relay takes a join.
        self.rejoin_slots = frozenset()
        self.gone = set()
        self.vacated = {}          # slot -> monotonic time when dropped on relay (reclaimable by name_key / recyclable LRU)
        self.held_by = {}          # open/rejoin slot -> name key of the player who played it (its own slot when it returns)
        self.told = None
        self.server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        try:
            one_listener(self.server)
            self.server.bind((bind, port))
            self.server.listen(BACKLOG)
        except OSError:
            self.server.close()
            raise
        self.server.setblocking(False)

    def release_players(self):
        """The joiners' connections closed (the game is over); the listening socket stays (Inbox.linger)."""
        for player in self.players.values():
            try:
                player.lines.sock.close()
            except OSError:
                pass
        self.players = {}

    def close(self):
        for entry in [*self.pending, *self.players.values()]:
            lines = entry[0] if isinstance(entry, tuple) else entry.lines
            try:
                lines.sock.close()
            except OSError:
                pass
        self.pending = []
        self.players = {}
        try:
            self.server.close()
        except OSError:
            pass

    def free_slots(self):
        """The slots a joiner may be given: before the start the common load's first, then the drop-in slots; once the
        game runs only drop-in slots nobody holds (a late start given and not failed, or taken by the relay)."""
        host = getattr(self, 'host_slot', 1)
        opened = getattr(self, 'open_slots', frozenset())
        if getattr(self, 'late_start', None) is not None:
            held = self.late_held()
            return [slot for slot in sorted(self.late_slots()) if slot not in self.players and slot not in held]
        order = [slot for slot in range(1, self.clients + 1) if slot not in opened] + sorted(opened)
        return [slot for slot in order if slot != host and slot not in self.players]

    def late_slots(self):
        """The slots joined while the game runs: the drop-in slots and a join game's gone rejoin slots."""
        return set(getattr(self, 'open_slots', ())) | set(getattr(self, 'gone', ()))

    def join_game(self):
        return bool(getattr(self, 'rejoin_slots', ()))

    LATE_HOLD_S = 960   # a late start the relay never took is free again after this (the relay's joiner timeout, 900 s)

    def late_held(self):
        """The drop-in slots that are not free: taken by the relay, or given a late start lately."""
        now = time.monotonic()
        return set(self.played) | {slot for slot, at in self.late_given.items() if now - at < self.LATE_HOLD_S}

    def relay_row(self, slot, state):
        """This PC's relay says what became of a join (serve.JOIN_ROW): a taken slot stays held; a failed join frees it."""
        if slot not in self.late_slots():
            return
        if state == 'failed':
            self.played.discard(slot)
            self.late_given.pop(slot, None)
            self.log(f'netplay: the join of slot {slot} failed: the slot is free again')
        elif state in ('requested', 'queued', 'saved', 'catching_up', 'handover', 'joined'):
            self.played.add(slot)

    def relay_drop(self, slot):
        """This PC's relay dropped `slot` (its DROP row: gone, kicked, never loaded): any rejoin or open slot is vacated
        and free for a late start from now on (its previous player first by name_key, else recycled once dormant slots
        are full)."""
        droppable = set(getattr(self, 'rejoin_slots', ())) | set(getattr(self, 'open_slots', ()))
        if slot == getattr(self, 'host_slot', 1) or slot not in droppable or getattr(self, 'late_start', None) is None:
            return
        self.gone.add(slot)
        self.vacated[slot] = time.monotonic()
        self.played.discard(slot)
        self.late_given.pop(slot, None)
        player = self.players.pop(slot, None)   # a lobby connection of the dropped player (it rejoins with a new one)
        if player is not None:
            try:
                player.lines.sock.close()
            except OSError:
                pass
        self.log(f'netplay: slot {slot} dropped out of the running game: it may be joined again')
        self.tell_here()

    def present_players(self):
        """The joiners of the common load (not the drop-in slots, not a join game's slots nobody plays at the Start)."""
        late = self.late_slots()
        return {slot: player for slot, player in self.players.items() if slot not in late}

    def ready_slots(self):
        return sorted(slot for slot, player in self.players.items() if player.ready)

    def all_ready(self):
        """Every slot of the common load has a ready joiner (drop-in slots join while the game runs)."""
        opened = getattr(self, 'open_slots', frozenset())
        ready = [slot for slot, player in self.present_players().items() if player.ready]
        return len(ready) == self.clients - 1 - len(opened)

    def all_on_page(self):
        """Every joiner's ready said its X4 shows the Multiplayer page (netplay.LOAD_LEAD_S): the load second may be a
        few seconds after the start. An older joiner (no page in its ready, a legacy one) keeps the long wait."""
        return all(player.ready and player.page for player in self.present_players().values())

    def rows(self, with_cards=False):
        """The players as the state's players list: the host first."""
        rows = [{'slot': getattr(self, 'host_slot', 1), 'ready': True, 'host': True}]
        if getattr(self, 'host_name', ''):
            rows[0]['name'] = self.host_name
        now = time.monotonic()
        for slot in sorted(self.players):
            player = self.players[slot]
            row = {'slot': slot, 'ready': player.ready, 'host': False}
            if player.name:
                row['name'] = player.name
            if player.step is not None:
                row['step'] = dict(player.step, age_s=max(0, int(now - player.step_at)))
            if player.card is not None:
                cname = player.card.get('name') if isinstance(player.card, dict) else ''
                if isinstance(cname, str) and cname:
                    row['card_name'] = cname[:64]
                if with_cards:
                    row['card'] = player.card
            rows.append(row)
        if getattr(self, 'late_start', None) is not None:   # drop-in players who left the lobby for their join
            for slot in sorted(self.late_held() - set(self.players)):
                rows.append({'slot': slot, 'ready': True, 'host': False})
            rows.sort(key=lambda row: (not row['host'], row['slot']))
        return rows

    def away_rows(self):
        """The joiners who left for X4's restart or with an error lately: [{slot, step}] (the state's away)."""
        now = time.monotonic()
        return [{'slot': slot, 'step': dict(step, age_s=max(0, int(now - at)))} for slot, (step, at) in sorted(self.away.items())
                if slot not in self.players and now - at < AWAY_S]

    def poll(self):
        """Accept, answer and follow the players; call it often (it never blocks)."""
        self.accept()
        for entry in list(self.pending):
            self.read_hello(entry)
        for slot, player in list(self.players.items()):
            for message in player.lines.poll():
                if isinstance(message, dict) and message.get('ready'):
                    mod_why = self.ready_mod_refusal(message)
                    if mod_why:
                        self.log(f'netplay: player {slot} ({player.ip}) refused at ready: {mod_why}')
                        try:
                            lobby.send(player.lines.sock, {'removed': True, 'why': mod_why})
                        except OSError:
                            pass
                        del self.players[slot]
                        player.lines.sock.close()
                        break
                    if not player.ready:
                        self.note_prepared(slot, message)
                    if 'card' in message:
                        player.card = message['card'] if isinstance(message['card'], dict) else None
                    if 'files_sha' in message:
                        player.files_sha = str(message.get('files_sha') or '')
                    player.ready = True
                    player.page = message.get('page') is True
                    if slot in self.late_slots() and getattr(self, 'late_start', None) is not None:
                        self.tell_late(slot, player)   # the game runs: this drop-in player joins it now
                elif isinstance(message, dict) and 'card' in message:
                    player.card = message['card'] if isinstance(message['card'], dict) else None
                if isinstance(message, dict) and 'take' in message:
                    slot = self.take(slot, message.get('take'))   # the slot it holds from now on
                if isinstance(message, dict) and 'step' in message:
                    from . import netplay
                    step = netplay.clean_step(message['step'])
                    if step is not None and step != player.step:
                        step.pop('age_s', None)
                        player.step, player.step_at = step, time.monotonic()
            if player.lines.closed:
                if player.step is not None and player.step['what'] in ('restart', 'error'):
                    self.away[slot] = (player.step, time.monotonic())
                del self.players[slot]
                player.lines.sock.close()
                self.log(f'netplay: player {slot} ({player.ip}) left')
        self.tell_here()

    def accept(self):
        while select.select([self.server], [], [], 0)[0]:
            try:
                sock, peer = self.server.accept()
            except OSError:
                return
            sock.setblocking(True)
            sock.settimeout(5)
            local = sock.getsockname()[0]
            self.pending.append((lobby.Lines(sock), peer[0], local, time.time()))

    def join_files_request(self, entry):
        """A connection whose first bytes are a hot-join file request (X4JF, joinfiles.py) or a session file request
        (X4NS, netfiles.py) is handed off cleanly on this single TCP port using MSG_PEEK."""
        lines, ip, _local, since = entry
        join_svc = getattr(self, 'join_files', None)
        sess_svc = getattr(self, 'session_files', None)
        if (join_svc is None and sess_svc is None) or lines.buffer:
            return False
        try:
            if not select.select([lines.sock], [], [], 0)[0]:
                return False
            head = lines.sock.recv(4, socket.MSG_PEEK)
        except (OSError, ValueError):
            return False
        if not head:
            return False
        targets = []
        if join_svc is not None:
            targets.append((b'X4JF', join_svc))
        if sess_svc is not None:
            targets.append((b'X4NS', sess_svc))
        matches = [(tag, svc) for tag, svc in targets if head == tag[:len(head)]]
        if not matches:
            return False
        if len(head) < 4:
            if time.time() - since > HELLO_WAIT_S:
                self.pending.remove(entry)
                lines.sock.close()
            return True
        self.pending.remove(entry)
        matches[0][1].serve_connection(lines.sock, (ip, 0))
        return True

    def read_hello(self, entry):
        lines, ip, local, since = entry
        if self.join_files_request(entry):
            return
        messages = lines.poll()
        if not messages:
            if lines.closed or time.time() - since > HELLO_WAIT_S:
                self.pending.remove(entry)
                lines.sock.close()
            return
        self.pending.remove(entry)
        hello = messages[0]
        if isinstance(hello, dict) and 'hostreport' in hello:   # a player's record for the host (hostreports.py)
            inbox = getattr(self, 'inbox', None)
            if inbox is None:
                self.refuse(lines, ip, 'this host takes no records')
                return
            import threading
            threading.Thread(target=inbox.receive, args=(lines.sock, hello['hostreport'], ip, lines.buffer),
                             name='host-reports-receive', daemon=True).start()
            return
        if getattr(self, 'reports_only', False):   # the game is over: the lobby only takes records (Inbox.linger)
            # A joiner of the round after a restart that reaches this ended game's lobby (its port is the next round's,
            # resync-1, 11 Dec: L3a): no code (the ended game's is not the continued game's: a direct game's continued
            # game has a new one) and 'over', so it asks again until the next lobby answers; its knock is kept for the
            # next round's host (it is on its way back: nethost.start_after_due).
            self.knocked(hello)
            self.refuse(lines, ip, 'the game is over', over=True, room=self.room_word(hello))
            return
        if isinstance(hello, dict) and 'checkin' in hello:
            self.check_in(lines, ip, hello)
            return
        if isinstance(hello, dict) and 'loads' in hello:
            self.load_query(lines, ip, hello)
            return
        why = self.refusal(hello)
        room = self.room_word(hello) if isinstance(why, Runs) else None
        if room is not None:   # the safe way to join: this friend asks again every few seconds (no row in the log each time)
            self.answer(lines, {'ok': False, 'why': str(why), 'room': room})
            lines.sock.close()
            return
        if why:
            key = hello.get('name_key') if isinstance(hello, dict) else None
            for slot in (slot for slot, whose in self.slot_keys.items() if key and whose == key):
                self.knocks[slot] = (time.monotonic(), why)
            self.refuse(lines, ip, why)
            return
        if lines.closed:   # asked while this host did not answer yet, and gave up: no place for it, its next try is on the way
            lines.sock.close()
            return
        self.admit(lines, ip, local, hello)

    def knocking(self):
        """{slot: why} of the saved players whose PCs ask to come in and are refused."""
        now = time.monotonic()
        return {slot: why for slot, (at, why) in self.knocks.items() if now - at < KNOCK_S and slot not in self.players}

    def expected_mods(self):
        """The host's exact mod list ([] for vanilla, [...] for modded), or None when unknown (e.g. a legacy unit test)."""
        if self.mods is not None:
            return list(self.mods)
        if isinstance(self.manifest, dict) and isinstance(self.manifest.get('mods'), list):
            return list(self.manifest['mods'])
        if isinstance(self.prepared, dict) and isinstance(self.prepared.get('mods'), list):
            return list(self.prepared['mods'])
        return None

    def mod_mismatch_reason(self, theirs):
        """Plain-English refusal string when a joiner's mod list differs from the host's, or None."""
        expected = self.expected_mods()
        if expected is None or not isinstance(theirs, list):
            return None
        from . import mods as modtools
        problems = modtools.compare_records(expected, theirs)
        if not problems:
            return None
        return ' '.join(modtools.format_lobby_mismatch(problems, max_lines=3))

    def ready_mod_refusal(self, message):
        """Check explicit mods or prepared.mods in a LAN ready / direct check-in message against the host's exact mods."""
        if not isinstance(message, dict):
            return None
        if isinstance(message.get('mods'), list):
            return self.mod_mismatch_reason(message['mods'])
        prepared = message.get('prepared')
        if isinstance(prepared, dict) and self.expected_mods() is not None:
            return self.mod_mismatch_reason(prepared.get('mods') or [])
        return None

    def note_prepared(self, slot, message):
        """The host's log (and so its report record) says whether a joiner's prepared game equals its own: the
        joiner's fingerprint in its ready message (LAN) or check-in (a master game in direct mode)."""
        from . import prepfinger
        theirs = message.get('prepared') if isinstance(message, dict) else None
        if not self.prepared:
            return
        if not isinstance(theirs, dict):
            self.log(f'netplay: player {slot}: prepared games equal: not known (the player sent no fingerprint)')
            return
        why = prepfinger.first_difference(theirs, self.prepared, slot)
        self.log(f'netplay: player {slot}: prepared games equal: ' + ('yes' if why is None else f'no: {why}') +
                 f' (host {self.prepared.get("digest")}, player {theirs.get("digest")})')

    def check_in(self, lines, ip, hello):
        """A master game's player says where it sends from: its address goes into the relay's allow list."""
        slot = hello.get('slot')
        if not self.game_id or hello.get('checkin') != self.game_id or slot not in self.checkin_slots:
            self.refuse(lines, ip, 'not a player of this game')
            return
        if hello.get('x4'):   # a joiner's X4 build (15 Dec; an older joiner sends none: its master compared the release)
            why = game.build_refusal(game.local_build(), hello.get('x4'))
            if why:
                self.refuse(lines, ip, why)
                return
        mod_why = self.ready_mod_refusal(hello)
        if mod_why:
            self.refuse(lines, ip, mod_why)
            return
        self.checked_in[slot] = ip
        reach = hello.get('reach')
        early = isinstance(reach, str) and REACH_KEY.fullmatch(reach) is not None
        if early:   # before the start, at a virtual-LAN address: the master's start learns who reached this PC
            if self.reach_keys.get(slot) != reach:
                self.log(f'netplay: player {slot} reaches this PC before the start (virtual LAN)')
            self.reach_keys[slot] = reach
        if self.allow.add(ip):
            self.log(f'netplay: player {slot} checked in from {ip}')
        if slot not in self.noted and (not early or isinstance(hello.get('prepared'), dict)):
            self.noted.add(slot)   # an early check-in without the fingerprint leaves the compare to the one at the start
            self.note_prepared(slot, hello)
        answer = {'ok': True, 'checked_in': slot}
        if self.prepared:   # a master game's joiner compares its prepared game before its load (prepfinger)
            answer['prepared'] = self.prepared
        self.answer(lines, answer)
        lines.sock.close()

    def reached(self):
        """The reach keys of the joiners that checked in before the start (for the master's start; at most one per slot of
        the game, the ones of slots no longer joined left out)."""
        slots = set(getattr(self, 'checkin_slots', ()) or ())
        return sorted({key for slot, key in getattr(self, 'reach_keys', {}).items() if slot in slots})

    def load_query(self, lines, ip, hello):
        """A player's load (loadview, docs/NETPLAY.md "Every player's load"): its phase in, every player's phase out, on
        a connection of its own (once every loadview.ASK_S while the game loads). The key is the LAN game's token or
        the master game's id; the slot one of the game's. Nothing is answered when no load is shown on this PC."""
        from . import loadview
        key, slot = str(hello.get('loads') or ''), hello.get('slot')
        keys = [k for k in (self.token, self.game_id) if k]
        ok_key = any(hmac.compare_digest(key.encode('utf-8'), str(k).encode('utf-8')) for k in keys)   # any text: bytes
        if not ok_key or type(slot) is not int or not 1 <= slot <= self.clients or slot == getattr(self, 'host_slot', 1):
            self.refuse(lines, ip, 'not a player of this game')
            return
        board = loadview.board()
        if board is None:
            self.answer(lines, {'ok': True, 'loads': []})
        else:
            board.take(slot, hello.get('step'), 0, board.clock())
            self.answer(lines, {'ok': True, 'loads': board.export()})
        lines.sock.close()

    def refusal(self, hello):
        if not isinstance(hello, dict):
            return 'not a lobby message'
        if self.game_id:   # the master holds this game: its slots are the master's
            return 'this game is joined with its code'
        legacy = 'release' not in hello
        token_ok = bool(self.token) and hmac.compare_digest(str(hello.get('token') or ''), self.token)
        if not self.public and not token_ok:
            return 'the invite code is not this game\'s'
        if legacy and hello.get('kit') != self.kit:
            return 'the overlay or the snapshot differs from the host\'s (copy the host\'s kit again)'
        if not legacy and str(hello.get('release')) != self.release:
            return f'this game runs release {self.release}, not {str(hello.get("release"))[:40]}'
        if getattr(self, 'moving', False):
            return MOVES
        why = game.build_refusal(game.local_build(), hello.get('x4'))
        if why:
            return why
        if isinstance(hello.get('mods'), list):
            mod_why = self.mod_mismatch_reason(hello['mods'])
            if mod_why:
                return mod_why
        raw_start = hello.get('start')
        if raw_start is not None and raw_start != '':
            if not isinstance(raw_start, str) or not re.fullmatch(r'[a-z0-9_]{1,64}', raw_start):
                return 'invalid gamestart id'
            allowed = getattr(self, 'allowed_starts', None)
            if allowed and raw_start not in allowed:
                return f'start {raw_start} is not available in this game'
        if getattr(self, 'late_start', None) is None and (hello.get('waits') is True or self.kept_from(hello)):
            return LOADS   # a friend for the next waiting room: the places of this round are its players'
        by_room = getattr(self, 'by_room', None)
        if getattr(self, 'late_start', None) is not None and callable(by_room) and by_room():
            return Runs('the game runs: who comes now waits in its waiting room')
        if not self.free_slots():
            if getattr(self, 'late_start', None) is not None:
                if self.join_game():
                    return Runs('every player slot is taken')
                return Runs('the game runs and has no drop-in slot free' if getattr(self, 'open_slots', ())
                            else 'the game runs and takes no more players')
            return 'the game is full'
        return None

    def kept_from(self, hello):
        """The round after a resync, before its start: whether this friend, who is new in the game ('friend', and not 'back':
        netjoin.lan_friend), would get the place of a player who is on his way back."""
        if not getattr(self, 'places_kept', False) or 'friend' not in hello or hello.get('back') is True or not self.free_slots():
            return False
        from . import rejoin
        slot = self.slot_for(hello)
        whose = self.place_keys.get(slot)
        return bool(whose) and whose != (hello.get('name_key') or rejoin.slot_key(slot))   # (without a name: as place_of_another)

    def room_word(self, hello):
        """The waiting room's answer to this friend (waitroom.LanRoom.knock); None: there is no room, or he is no friend."""
        room = getattr(self, 'room', None)
        return room.knock(hello) if room is not None and isinstance(hello, dict) else None

    def tell_again(self):
        """The host makes this round once more (HostJob.go_on_without): its players ask for the next lobby."""
        for player in self.players.values():
            self.answer(player.lines, {'again': True})

    def slot_for(self, hello):
        """A joiner's slot: returning player by name_key first (unless fresh=True), then never-used dormant open slots,
        then oldest vacated/recyclable slot."""
        free = self.free_slots()
        key = hello.get('name_key') if isinstance(hello, dict) else None
        fresh = isinstance(hello, dict) and hello.get('fresh') is True
        held_by = getattr(self, 'held_by', {})
        vacated = getattr(self, 'vacated', {})
        if isinstance(key, str) and key and not fresh:
            for slot in free:   # a continued game's saved player, or a returning player reclaiming their own slot
                if self.slot_keys.get(slot) == key or held_by.get(slot) == key:
                    return slot
        dormant = [slot for slot in free if slot not in vacated and not self.slot_keys.get(slot) and not held_by.get(slot)]
        if dormant:
            return dormant[0]
        unowned = [slot for slot in free if not self.slot_keys.get(slot) and slot not in vacated]
        if unowned:
            return unowned[0]
        recyclable = sorted((vacated.get(slot, 0.0), slot) for slot in free)
        return recyclable[0][1]

    def admit(self, lines, ip, local, hello):
        slot = self.slot_for(hello)
        legacy = 'release' not in hello
        answer = {'ok': True, 'slot': slot, 'clients': self.clients, 'token': self.token, 'kit': self.kit}
        if getattr(self, 'late_start', None) is not None and slot in self.late_slots():
            answer['late'] = True   # the game runs: this player joins it (its X4 takes no common load)
        raw_start = hello.get('start') if isinstance(hello, dict) else None
        if isinstance(raw_start, str) and raw_start:
            answer['start'] = raw_start
        if isinstance(hello, dict) and hello.get('fresh') is True:
            answer['fresh'] = True
        key = hello.get('name_key') if isinstance(hello, dict) else None
        was_vacated = slot in getattr(self, 'vacated', {})
        getattr(self, 'vacated', {}).pop(slot, None)
        if slot in (set(getattr(self, 'rejoin_slots', ())) | set(getattr(self, 'open_slots', ()))):
            if isinstance(key, str) and key:
                self.held_by[slot] = key   # its own slot when it comes back after a drop
            elif was_vacated:
                self.held_by.pop(slot, None)
        if self.session_pending and not legacy:
            answer['session_pending'] = True
            if self.manifest is not None:
                answer['manifest'] = dict(self.manifest)
        if self.files and not legacy:
            answer['files'] = self.files
            answer['file_port'] = self.file_port
        if self.prepared and not legacy:   # an older joiner ignores it
            answer['prepared'] = self.prepared
        if not legacy:   # for a joiner that has the session already (the same playtest kit) and fetches no recipe
            answer['switches'] = hostswitches.values()
        if self.answer(lines, answer):
            name = netplay_name(hello.get('name')) if not legacy else ''
            self.players[slot] = Player(lines, ip, local, ready=legacy, legacy=legacy, name=name)
            self.allow.add(ip)
            self.log(f'netplay: player {slot} joined from {ip}')

    def take(self, slot, wanted):
        """The joiner of `slot` takes the free slot `wanted` before the start (9 Dec, slot select): first come (the polls
        take one message at a time), any slot of the session but the host's; a continued game's saved player's slot too
        (the page says whose it was). Answered {'moved': K} or {'slot_refused': why}; every page hears the new rows.
        Returns the slot it holds now."""
        player = self.players.get(slot)
        if player is None:
            return slot
        why = None
        if getattr(self, 'late_start', None) is not None:
            why = 'the game has started: the slots are fixed'
        elif type(wanted) is not int or not 1 <= wanted <= self.clients:
            why = 'not a slot of this game'
        elif wanted == getattr(self, 'host_slot', 1):
            why = "that is the host's slot"
        elif wanted != slot and wanted in self.players:
            why = f'player {wanted} is taken'
        if why:
            self.answer(player.lines, {'slot_refused': why, 'slot': slot})
            return slot
        if wanted != slot:
            del self.players[slot]
            self.players[wanted] = player
            if slot in getattr(self, 'held_by', {}):
                self.held_by[wanted] = self.held_by.pop(slot)
            self.away.pop(wanted, None)
            self.log(f'netplay: player {slot} ({player.ip}) took slot {wanted}')
        self.answer(player.lines, {'moved': wanted})
        self.tell_here()
        return wanted

    def move(self, slot, to):
        """The host's Move before the start (slotui-1, 11 Dec): the joiner of `slot` goes to slot `to`; a joiner sitting
        there goes to `slot` (a swap). Each moved joiner hears {'moved': K} (as after its own take); every page hears the
        new rows. None when done, else why not (the host's page says it)."""
        host = getattr(self, 'host_slot', 1)
        if type(slot) is not int or type(to) is not int or not 1 <= to <= self.clients:
            return 'not a slot of this game'
        if host in (slot, to):
            return "that is the host's slot"
        player = self.players.get(slot)
        if player is None:
            return f'nobody sits in player {slot}'
        if to == slot:
            return None
        other = self.players.pop(to, None)
        del self.players[slot]
        self.players[to] = player
        if other is not None:
            self.players[slot] = other
        self.away.pop(to, None)
        self.log(f'netplay: the host moved player {slot} to slot {to}' + (f' and player {to} to slot {slot}' if other else ''))
        self.answer(player.lines, {'moved': to})
        if other is not None:
            self.answer(other.lines, {'moved': slot})
        self.tell_here()
        return None

    def kick(self, slot):
        """The host removes the player of `slot` before the start (its page's Remove): told so, its connection closed."""
        player = self.players.pop(slot, None)
        if player is None:
            return False
        self.answer(player.lines, {'removed': True})
        try:
            player.lines.sock.close()
        except OSError:
            pass
        self.log(f'netplay: the host removed player {slot} ({player.ip})')
        self.tell_here()
        return True

    def knocked(self, hello):
        """A joiner's hello at the ended game's lobby: its name key goes to the records' inbox (Inbox.knock), which the
        next round's host reads (a player on its way back)."""
        inbox = getattr(self, 'inbox', None)
        key = hello.get('name_key') if isinstance(hello, dict) else None
        if inbox is not None and callable(getattr(inbox, 'knock', None)) and isinstance(key, str) and key:
            inbox.knock(key)

    def refuse(self, lines, ip, why, over=False, room=None):
        message = {'ok': False, 'why': why, **({'room': room} if room else {})}
        if over:   # the game is over: no code (a joiner must not join the ended game's code), ask again later
            message['over'] = True
        elif self.game_id and self.code:
            message['code'] = self.code
        self.answer(lines, message)
        lines.sock.close()
        self.log(f'netplay: refused {ip}: {why}')

    def answer(self, lines, message):
        try:
            lobby.send(lines.sock, message)
            return True
        except OSError:
            lines.closed = True
            return False

    def tell_here(self):
        """Every player's page says how many are here and who is ready."""
        # who sits where by name too: a swap (the host's Move) keeps the same slots and ready set
        here = (len(self.players) + 1, tuple(self.ready_slots()),
                tuple(sorted((slot, player.name) for slot, player in self.players.items())))
        if here == self.told:
            return
        self.told = here
        for player in self.players.values():
            self.answer(player.lines, {'here': here[0], 'clients': self.clients, 'players': self.rows(),
                                       'slot_info': list(getattr(self, 'slot_info', []) or []), 'slot_choice': True})

    def gone_at_start(self):
        """A join game's rejoin slots nobody plays at the Start: no ready joiner holds them (a joiner not ready yet joins
        the running game once it is: a late start)."""
        ready = {slot for slot, player in self.players.items() if player.ready}
        return tuple(sorted(slot for slot in getattr(self, 'rejoin_slots', ()) if slot not in ready
                            and slot != getattr(self, 'host_slot', 1)))

    def publish_files(self, prepared=None):
        """Lobby-first (Option B): host built the session on Start and attached self.files / self.file_port.
        Broadcast {'files_ready', 'file_port', ...} to all connected non-legacy joiners and unready them so they
        fetch/reuse the files, install, and send ready again before the host sends start."""
        self.session_pending = False
        if prepared is not None:
            self.prepared = prepared
        payload = {'files_ready': dict(self.files), 'file_port': self.file_port, 'kit': self.kit,
                   'switches': hostswitches.values()}
        if self.prepared:
            payload['prepared'] = self.prepared
        for player in list(self.players.values()):
            if not player.legacy:
                player.ready = False
                player.page = False
                self.answer(player.lines, payload)
        self.told = None
        self.tell_here()

    def start(self, arm_at, token, gone=()):
        """Tell every player of the common load the load second, and every ready drop-in player its late start; the
        joiners' source addresses (the relay allows them). From now on drop-in players are given late starts. gone: a
        join game's slots nobody plays at the Start (gone_at_start): late slots from now on."""
        self.gone = set(getattr(self, 'gone', ())) | set(gone)
        opened = self.late_slots()
        ext_port = self.external_port or self.port
        self.late_start = {'port': ext_port, 'arm_at': arm_at, 'token': token}
        for slot, player in list(self.players.items()):
            if slot in opened:
                if player.ready:
                    self.tell_late(slot, player)
                continue
            start = {'host': player.local, 'port': ext_port, 'arm_at': arm_at, 'slot': slot, 'token': token}
            if getattr(self, 'host_slot', 1) != 1:
                start['host_slot'] = self.host_slot   # a continued game hosted by its player K (older joiners ignore it)
            self.answer(player.lines, {'start': start})
        return tuple(dict.fromkeys(player.ip for player in self.players.values()))

    def tell_late(self, slot, player):
        """A drop-in player's start: it joins the running game (late; hotjoin.hot_join against this PC's relay at the
        address it reached this lobby at), its join files from this lobby's port (files_port)."""
        late = self.late_start
        ext_lobby = self.external_lobby_port or self.port
        start = {'host': player.local, 'port': late['port'], 'arm_at': late['arm_at'], 'slot': slot, 'token': late['token'],
                 'late': True, 'files_port': ext_lobby}
        if self.answer(player.lines, {'start': start}):
            self.late_given[slot] = time.monotonic()
            self.allow.add(player.ip)
            self.log(f'netplay: drop-in player {slot} ({player.ip}) joins the running game')


def netplay_name(value):
    """A joiner's chat name as its hello said it (shown only): printable, at most 40 bytes; '' for anything else."""
    if not isinstance(value, str):
        return ''
    from . import netplay
    return netplay.clean_name(value)


# ---- the joiner's side ----
class NameNotFound(OSError):
    """connect_first: every address given was a name this PC could not look up (18 Dec, report V: a player typed the
    host PC's name into the join box to rejoin)."""


def connect_first(addresses, timeout=CONNECT_TIMEOUT_S, log=print):
    """A TCP connection to the first of (host, port) that answers, in the order given (the host's LAN candidates on this
    PC's subnet first, then the others, then its public address). Returns (socket, the IPv4 address connected to, the
    port). Raises OSError naming every address tried."""
    tried, unknown = [], 0
    for host, port in addresses:
        try:
            found = socket.getaddrinfo(host, port, socket.AF_INET, socket.SOCK_STREAM)
        except (OSError, UnicodeError) as error:
            tried.append(f'{host}: {error}')
            unknown += isinstance(error, socket.gaierror) or isinstance(error, UnicodeError)
            continue
        for entry in found:
            address = entry[4][0]
            try:
                sock = socket.create_connection((address, port), timeout=timeout)
            except OSError as error:
                tried.append(f'{address}:{port}: {error}')
                continue
            log(f'netplay: reached {address}:{port}' + (f' ({host})' if host != address else ''))
            return sock, address, port
    if tried and unknown == len(tried):
        raise NameNotFound('no address answered: ' + '; '.join(tried[:6]))
    raise OSError('no address answered: ' + '; '.join(tried[:6]))


def ask(sock, message, timeout):
    """Send one message and wait for one answer on the same connection; (Lines, the answer or None)."""
    sock.settimeout(timeout)
    lines = lobby.Lines(sock)
    lobby.send(sock, message)
    return lines, lines.wait(timeout)


def check_in(addresses, game_id, slot, timeout=CONNECT_TIMEOUT_S, log=print, answers=None, prepared=None, reach=None,
             mods_list=None, refusals=None):
    """A master game's joiner in direct mode: check in at the host's lobby, at the first address that takes it. The
    address that worked is the one this PC's game sends to. None when none did. prepared: this PC's prepared game's
    fingerprint (prepfinger), for the host's log and record. reach: this player's reach key, for a check-in before the
    start (The connection path: the host tells the master's start who reached it)."""
    hello = {'checkin': game_id, 'slot': slot}
    if reach:
        hello['reach'] = reach
    if game.local_build():   # the host refuses another X4 build (bug-join-12, 15 Dec)
        hello['x4'] = game.local_build()
    if prepared:
        hello['prepared'] = prepared
    if mods_list is not None:
        hello['mods'] = list(mods_list)
    for host, port in addresses:
        try:
            sock, address, _ = connect_first([(host, port)], timeout, log)
        except OSError as error:
            log(f'netplay: no check-in at {host}:{port}: {error}')
            continue
        with sock:
            try:
                _, answer = ask(sock, hello, timeout + 3)
            except OSError as error:
                log(f'netplay: no check-in at {address}:{port}: {error}')
                continue
        if isinstance(answer, dict) and answer.get('ok'):
            if answers is not None:   # the host's answer (its prepared game's fingerprint) for the caller
                answers.append(answer)
            return address
        why = answer.get('why') if isinstance(answer, dict) else 'no answer'
        if refusals is not None and isinstance(answer, dict) and answer.get('why'):
            refusals.append(str(answer['why']))
        log(f'netplay: the host at {address}:{port} refused the check-in: {why}')
    return None


check_in._supports_mods = True


def reach_key(ticket):
    """A joiner's reach key: the first 32 hex of its ticket's SHA-256 (the master's games.reach_key: the same). The host
    passes it on to the master's start; it never learns the ticket."""
    import hashlib
    return hashlib.sha256(str(ticket).encode('ascii', 'replace')).hexdigest()[:32]


REACH_EVERY_S = 3.0   # a joiner's check-in at the host's virtual-LAN addresses is tried again this often until it worked


class Reacher:
    """A master game's joiner before the start (docs/NETPLAY.md "The connection path"): checks in at the host's
    virtual-LAN addresses with its reach key on a thread of its own, again every REACH_EVERY_S until one took it, and
    again when its slot changes (a Take, the host's Move). address: the host's address that took it (None so far): the
    first one tried at the start. Nothing here decides the game's path: the host reports the keys, the master decides."""

    def __init__(self, addresses, game_id, slot, key, log=print, every=REACH_EVERY_S, check=None):
        self.addresses = list(addresses)
        self.game_id = game_id
        self.slot = slot if callable(slot) else (lambda: slot)
        self.key = key
        self.log = log
        self.every = every
        self.check = check or check_in
        self.address = None
        self.reached_slot = None
        self.tries = 0
        self.stopped = threading.Event()
        self.lock = threading.Lock()
        self.thread = threading.Thread(target=self.run, name='x4mp-vlan-reach', daemon=True)

    def start(self):
        self.thread.start()
        return self

    def stop(self):
        self.stopped.set()

    def reached(self):
        """True once the host took a check-in of this player's present slot."""
        return self.address is not None and self.reached_slot == self.slot()

    def try_now(self):
        """One check-in now unless the present slot has one (the joiner's ready waits for it: the host's start then
        knows). True when reached."""
        quiet = lambda text: None   # noqa: E731 (every try names the addresses; the log says the first and the outcome)
        with self.lock:
            slot = self.slot()
            if self.address is not None and slot == self.reached_slot:
                return True
            self.tries += 1
            try:
                found = self.check(self.addresses, self.game_id, slot, log=self.log if self.tries == 1 else quiet,
                                   reach=self.key)
            except Exception as error:   # never stops the join: the start then takes the server's relay
                found = None
                if self.tries == 1:
                    self.log(f'netplay: the virtual-LAN check-in failed: {type(error).__name__}: {error}')
            if found is not None:
                if self.address is None:
                    self.log(f'netplay: the host is reachable over a virtual LAN (after {self.tries} tries)')
                self.address, self.reached_slot = found, slot
                return True
            if self.tries == 1:
                self.log('netplay: the host is not reachable over a virtual LAN yet: tried again every '
                         f'{self.every:g} s until the start (else the game runs on the server\'s relay)')
            return False

    def run(self):
        while not self.stopped.is_set():
            self.try_now()
            self.stopped.wait(self.every)
