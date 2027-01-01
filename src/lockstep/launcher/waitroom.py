"""The waiting room of a running game (the safe way to join, 27 Dec 2026): a friend joins, and everybody goes through one
common save and load, as at a Resync, with the friend as one player more.

While the game runs its host keeps a second, small game at the lobby server that nobody plays: a lobby before its start
(session_pending), which stands under the running game's own join code (create_game's continues). A friend who types the code
stands in it: its launcher checks the DLCs and mods there, and the running game does not notice. The host sees who is
ready (friends). The Resync's next round is then made for the friends too, and the room is gone before that: its code goes on.

Three rules about the code (measured on the server's own code, 27 Dec):
- The next round continues whoever held the code LAST, the room with the room's secret (holder). The server keeps a code for
  the one game that was told 'resync 2...', and forgets an ended game after 60 s.
- The room is told that word before it is deleted: its code then waits 600 s for the next round.
- A room that is lost (no heartbeat for 90 s, a server started again) takes the code away from the running game: it is made again
  at once. Made with another code it is thrown away again: the running game must first be back at the server.

MARK stands in the room's 'gamestart', which the server hands on unread with every lookup and in the public list: a player of the
running game must not take the room for the round his host has continued (is_room)."""
import re
import threading
import time

from . import netplay

MARK = 'x4mp_waiting_room'
ROOM_WORD = '2:-:-:-'     # the 'resync' that keeps the code for the next round; no player of the room reads it
HOST_SAYS = re.compile(r'x4mp-room:(wait|ask|now|no|fast|out):(\d{1,5})')   # the name of the 'card' on the host's own row (say)
LOOK_S = 1.0
AGAIN_S = 30              # a room the server did not take (no answer, too many games), or one with another code: asked again
OTHER_CODE_MAX = 6        # so often another code is thrown away; then nobody has the old one any more, and the new one is told
LAN_KNOCK_S = 3           # a friend of a game without the lobby server asks its host this often (LanRoom)
LAN_GONE_S = 20           # and is gone when he was not heard for this long
LAN_PLACES = 16           # (one bit each in the host's last word)
SETTLE_S = 20             # the next round's game waits this long for a room that is still being deleted

_CLOSING = []             # rooms on their way out (settled)
_LOCK = threading.Lock()


def is_room(info):
    """Whether a lookup's answer (or a row of the public list) is a waiting room, not a game."""
    return isinstance(info, dict) and info.get('gamestart') == MARK


def is_room_manifest(manifest):
    """The same of a join's answer: the manifest of the lobby."""
    return isinstance(manifest, dict) and manifest.get('waiting_room') is True


def host_says(answer):
    """What the host tells the friends in the room (WaitRoom.say): ('wait', seconds until the game is saved and reloaded),
    ('ask', 0): the host lets friends in by a click, ('now', places): it begins, with the friends in those places of the room
    (one bit each, comes_in), ('no', 0): this game cannot be saved while it runs,
    ('fast', place): the friend in it goes straight into the running game (by_himself), ('out', place * 1000 + minutes): a server
    does not let the friend in it in for so long (out_for; a launcher of 0.29.9.3 or older passes over it); None: nothing yet."""
    for row in (answer or {}).get('players') or ():
        says = says_of(row.get('card_name')) if isinstance(row, dict) and row.get('host') else None
        if says:
            return says
    return None


def says_of(text):
    found = HOST_SAYS.fullmatch(str(text or ''))
    return (found.group(1), int(found.group(2))) if found else None


def brings(slot, card, host_slot, allowed, log):
    """(start, card) a friend of the room wants to begin with: a start of the game's, or his own custom start as far as this host
    allows it (HostJob.collect_continue_picks); ('', None): the game's own."""
    from . import customstarts
    if card is None:
        return '', None
    row = [{'slot': slot if slot <= netplay.PLAYERS_MAX else 2 if host_slot == 1 else 1, 'card': card}]   # (a place of the game's; not the host's)
    picks, refused = customstarts.lobby_picks(row, host_slot, allowed)
    cards, no = customstarts.lobby_cards(row, host_slot, customstarts.host_rules()) if customstarts.switch_on() else ({}, [])
    for why in (*refused, *no):
        log(f'waiting room: {why}: that friend begins as the game does')
    return next(iter(picks.values()), ''), next(iter(cards.values()), None)


def by_himself(says, room):
    """The running game's id when the host's word sends this friend into it (letin.Door.alone), else ''."""
    running = str((room.get('manifest') or {}).get('running') or '')
    return running if says == ('fast', room.get('slot')) and netplay.GAME_ID.fullmatch(running) else ''


def comes_in(says, slot):
    """Whether the host's word takes the friend in this place of the room into the reload."""
    return bool(says and slot and says[0] == 'now' and says[1] >> (int(slot) - 1) & 1)


def out_for(says, slot):
    """The minutes for which the host does not let the friend in this place of the room in, else 0."""
    return says[1] % 1000 if says and slot and says[0] == 'out' and says[1] // 1000 == int(slot) else 0


def settled(timeout=SETTLE_S):
    """Every room that is being closed is gone from the server (at most `timeout`): only then another game gets its code."""
    until = time.monotonic() + timeout
    with _LOCK:
        rooms = list(_CLOSING)
    for room in rooms:
        room.gone.wait(max(0.0, until - time.monotonic()))


class WaitRoom:
    """The room of `running`, the host's own game (a dict that is followed: game_id, secret, code change when the server
    forgot the game). keys: {slot: name key} of every player of the game, away or not; players: how many places it has;
    never: those of them nobody ever sat in (new friends get them first).
    allowed(): {id: label} of the starts a friend may pick (HostJob.pick_allowed).
    on_code(code): the room stands under another code than the game had. Everything at the server is done in its own thread."""

    def __init__(self, *, master, errors, running, name, public, release, manifest, keys, players, host_slot=1, host_name='',
                 never=(), allowed=None, on_code=None, server=False, log=print, clock=time.monotonic):
        self.master, self.errors, self.running = master, errors, running
        self.name, self.public, self.release = name, bool(public), release
        self.players, self.never = int(players), tuple(sorted(int(k) for k in never))
        # the code: a friend from the public list has none, and it leads to the next round
        # server: nobody sits at the host. It stands here alone: every launcher knows a room by MARK and by nothing else
        self.manifest = dict(manifest or {}, waiting_room=True, players_max=netplay.PLAYERS_MAX, open_slots=[],
                             **({'server': True} if server else {}))
        self.keys = {str(k): v for k, v in (keys or {}).items() if v}
        self.host_slot, self.host_name = int(host_slot), host_name
        self.allowed, self.on_code, self.log, self.clock = allowed, on_code, log, clock
        self.code = str(running.get('code') or '')
        self.lock = threading.Lock()
        self.stopped, self.gone = threading.Event(), threading.Event()
        self.game = self.watch = self.beat = None
        self.last = None          # the newest room there was: it held the code last, also when it is lost
        self.other_codes = 0
        self.said = None
        self.word = self.word_sent = None   # what the friends are to read (say), and what the server has
        self.unheard = None       # why it does not have the newest
        self.seen = {}            # (slot, name) -> since when that friend is here
        self.brought = {}         # (slot, name) -> (his card's hash, brings)
        self.left_ready = None    # the friends who were ready when the room closed
        self.closing = False
        self.thread = threading.Thread(target=self.run, name='wait-room', daemon=True)

    def start(self):
        self.thread.start()
        return self

    # ---- at the server (the room's own thread) ----
    def run(self):
        pause = 0.0
        while not self.stopped.wait(pause):
            pause = self.step()

    def step(self):
        """Makes the room when there is none; the seconds until the next look."""
        if self.game is not None:
            if not self.watch.over():
                self.send_word()
                return LOOK_S
            self.log('waiting room: the server does not have it any more: it is made again')
            self.drop()
        return LOOK_S if self.make() else AGAIN_S

    def make(self):
        """The room under the game's code: it continues the running game, or, when the server knows that one no more, the last
        room. True once it stands."""
        self.code = str(self.running.get('code') or '') or self.code
        for held in (self.running, self.last):
            if not (held and held.get('game_id') and held.get('secret')):
                continue
            try:
                game = self.create(held)
            except self.errors as error:
                self.tell(f'the server did not take it ({netplay.error_why(error)})')
                return False
            if game is None:
                self.tell('the server\'s answer is not one this launcher understands')
                return False
            if game['code'] != self.code and self.other_codes < OTHER_CODE_MAX:
                self.delete(game)   # not the game's code: a friend who has the old one would not find it
                continue
            return self.stands(game)
        self.other_codes += 1
        self.tell('the game\'s code is not free for it')
        return False

    def create(self, held):
        keys = {str(k): self.keys.get(str(k)) or self.no_name(k) for k in range(1, self.players + 1) if k != self.host_slot}
        made = self.master.create_game(
            self.name, self.public, self.release, netplay.PLAYERS_MAX, '', want='auto', gamestart=MARK, session_pending=True,
            manifest=dict(self.manifest, code=self.code, running=str(self.running.get('game_id') or '')),
            continues={'game_id': held['game_id'], 'secret': held['secret']},
            **({'slot_keys': keys} if keys else {}), **({'host_slot': self.host_slot} if self.host_slot != 1 else {}),
            **({'host_name': self.host_name} if self.host_name else {}))
        if not isinstance(made, dict) or not all(made.get(k) for k in ('game_id', 'secret', 'host_ticket', 'code')):
            return None
        return {k: str(made[k]) for k in ('game_id', 'secret', 'host_ticket', 'code')}

    @staticmethod
    def no_name(slot):
        """A player without a name keeps his place: it is never the first free one for a friend."""
        from . import rejoin
        return rejoin.slot_key(slot)

    def stands(self, game):
        with self.lock:
            if self.closing:
                late = True
            else:
                late = False
                self.game = self.last = game
                self.watch = netplay.LobbyWatch(self.master, game['game_id'], game['host_ticket'], self.errors, self.log)
                self.beat = netplay.Heartbeat(self.master, game['game_id'], game['secret'], self.errors, self.log,
                                              state=lambda: ('lobby', 0))
        if late:   # closed while the server made it
            self.last = game
            self.end(game)
            return True
        self.other_codes, self.said = 0, None
        self.log(f'waiting room: open under the game\'s code ({game["game_id"]}): a friend who joins waits there, the game runs on')
        if game['code'] != self.code:
            self.code = game['code']
            if callable(self.on_code):
                self.on_code(self.code)
        return True

    def tell(self, why):
        if why != self.said:   # each reason once
            self.said = why
            self.log(f'waiting room: not open: {why}; asked again every {AGAIN_S} s, the game runs on')

    def say(self, what, seconds=0):
        """For the friends' pages (host_says): on the host's own row, which the server hands on with its 'card'."""
        self.word = f'x4mp-room:{what}:{max(0, min(99999, int(seconds)))}'

    def take(self, slots):
        """The resync is under way, with the friends in these places: the last word they read (comes_in)."""
        self.say('now', sum(1 << (int(k) - 1) for k in set(slots)))

    def send_word(self):
        word, game = self.word, self.game
        if word is None or game is None or (game['game_id'], word) == self.word_sent:
            return
        try:
            self.master.ready(game['game_id'], game['host_ticket'], card={'name': word})
            self.word_sent, self.unheard = (game['game_id'], word), None
        except self.errors as error:   # (the same word again at the next look)
            why = netplay.error_why(error)
            if why != self.unheard:
                self.unheard = why
                self.log(f'waiting room: the friends there do not hear from this host ({why}): said again')

    def drop(self):
        with self.lock:
            game, watch, beat = self.game, self.watch, self.beat
            self.game = self.watch = self.beat = None
        for what in (watch, beat):
            if what is not None:
                what.stop()
        return game

    def delete(self, game):
        try:
            self.master.delete(game['game_id'], game['secret'])
        except self.errors as error:
            if getattr(error, 'status', 0) != 404:
                self.log(f'waiting room: not deleted at the server ({netplay.error_why(error)}): it ends there by itself')

    def end(self, game):
        """The room gone from the server, its code kept for the next round."""
        try:
            self.master.resync(game['game_id'], game['secret'], ROOM_WORD)
        except self.errors as error:
            self.log(f'waiting room: its code is not kept at the server ({netplay.error_why(error)})')
        self.delete(game)

    # ---- the host's side ----
    def rows(self):
        """The lobby's rows of the room, without the host's."""
        with self.lock:
            watch = self.watch
        answer = watch.latest() if watch is not None else None
        rows = (answer or {}).get('players') if isinstance(answer, dict) else None
        return [row for row in rows or () if isinstance(row, dict) and isinstance(row.get('slot'), int) and not row.get('host')]

    def friends(self):
        """[{slot, name, key, known, ready, since, start, card}] in the order they came. known: the place this friend had in this
        game before (his name's key), else 0; in a full room he may stand in another one. start, card: brings."""
        from . import savedgames
        out, now, had = [], self.clock(), {self.host_slot}
        rows = [(row, netplay.clean_name(row.get('name') or '')) for row in self.rows()]
        rows = [(row, name, savedgames.name_key(name)) for row, name in rows]
        for row, name, key in sorted(rows, key=lambda one: self.keys.get(str(one[0]['slot'])) != one[2]):   # who stands in his own first
            slot = row['slot']
            known = next((k for k in (slot, *range(1, self.players + 1)) if key and k not in had and self.keys.get(str(k)) == key), 0)
            had.add(known)
            start, card = self.brings((slot, name), row.get('card'))
            out.append({'slot': slot, 'name': name, 'key': key or '', 'known': known, 'ready': bool(row.get('ready')),
                        'since': self.seen.setdefault((slot, name), now), 'start': start, 'card': card})
        here = {(one['slot'], one['name']) for one in out}
        self.seen = {who: since for who, since in self.seen.items() if who in here}
        return sorted(out, key=lambda one: (one['since'], one['slot']))

    def brings(self, who, card):
        """brings, asked once for each card."""
        mark = str(card.get('sha256') or card) if isinstance(card, dict) else str(card)
        if self.brought.get(who, ('',))[0] != mark:
            allowed = self.allowed() if callable(self.allowed) else None
            self.brought[who] = mark, brings(who[0], card, self.host_slot, allowed, self.log)
        return self.brought[who][1]

    def knows(self, slot, key):
        """Somebody plays in this place who was not there when the room was made (the fast way)."""
        self.players = max(self.players, slot)
        if key:
            self.keys[str(slot)] = key

    def room_for(self):
        """How many new players the game still takes: the places of players who are away count."""
        return netplay.PLAYERS_MAX - self.players + len(self.never)

    def send_away(self, slot):
        """The host does not let this friend in, or the game is full."""
        with self.lock:
            game = self.game
        if game is None:
            return
        try:
            self.master.kick(game['game_id'], game['secret'], slot)
        except self.errors as error:
            self.log(f'waiting room: the friend in place {slot} was not sent away: {netplay.error_why(error)}')

    def holder(self):
        """{game_id, secret} of whoever held the code last, for the next round's `continues`; None: there was no room."""
        last = self.last
        return {'game_id': last['game_id'], 'secret': last['secret']} if last else None

    def close(self):
        """The session is over, or its next round is on its way: the friends who are ready are noted (left_ready), the room is
        deleted in a thread of its own (settled waits for it). The second call changes nothing."""
        with self.lock:
            if self.closing:
                return self.left_ready
            self.closing = True
        self.left_ready = [one for one in self.friends() if one['ready']]
        self.stopped.set()
        with _LOCK:
            _CLOSING.append(self)
        threading.Thread(target=self.leave, name='wait-room-close', daemon=True).start()
        return self.left_ready

    def leave(self):
        try:
            self.send_word()   # the last one, should it not be there yet
            game = self.drop()
            if game is not None:
                self.end(game)
            if self.thread.is_alive():
                self.thread.join(SETTLE_S)   # one that is just being made: stands() ends it
        finally:
            self.gone.set()
            with _LOCK:
                if self in _CLOSING:
                    _CLOSING.remove(self)


class LanRoom:
    """The waiting room of a game without the lobby server (LAN, an invite code). No second game is needed: the friend's launcher
    asks at the host's own lobby `gate` (netlan.GameHost) every LAN_KNOCK_S, and the answer has the host's word. The next round's
    lobby has this one's port and token, so his invite leads there. All of it runs in the session's loop, which polls the lobby;
    the ended game's lobby gives the last word a while longer (hostreports.Inbox.linger)."""

    def __init__(self, gate, *, manifest, keys, players, never=(), host_slot=1, allowed=None, log=print, clock=time.monotonic):
        self.gate, self.manifest, self.players = gate, dict(manifest or {}, waiting_room=True), int(players)
        self.keys = {str(k): v for k, v in (keys or {}).items() if v}
        self.never, self.allowed, self.log, self.clock = tuple(sorted(int(k) for k in never)), allowed, log, clock
        self.host_slot, self.brought = int(host_slot), {}
        self.here = {}            # the number of the friend's launcher -> his row
        self.away = set()         # those the host sent away
        self.word = self.left_ready = None
        self.closing = False

    def start(self):
        self.gate.room = self
        return self

    say, take, room_for, brings, knows = WaitRoom.say, WaitRoom.take, WaitRoom.room_for, WaitRoom.brings, WaitRoom.knows

    def knock(self, hello):
        """What the lobby answers a friend who asks: his place in the room, the host's word, and until he says that he has them
        what his PC needs. None: this is no friend's launcher."""
        from . import savedgames
        who = str(hello.get('friend') or '')
        if not netplay.HEX32.fullmatch(who):
            return None
        if who in self.away:
            return {'away': True}
        row = self.here.get(who)
        if row is None:
            name = netplay.clean_name(hello.get('name') or '')
            key = savedgames.name_key(name) or ''
            known = self.place_of(key)
            slot = known or next((k for k in range(self.players + 1, LAN_PLACES + 1) if k not in self.taken_places()), 0)
            if self.closing or not slot:
                return {'slot': 0, 'says': self.word}
            row = self.here[who] = {'slot': slot, 'name': name, 'key': key, 'known': known, 'ready': False, 'since': self.clock(),
                                    'start': '', 'card': None}
            self.log(f'waiting room: a friend waits in place {slot}, the game runs on')
        row['start'], row['card'] = self.brings((row['slot'], row['name']), hello.get('card'))
        row.update(ready=hello.get('room_ready') is True, seen=self.clock())
        return {'slot': row['slot'], 'says': self.word, **({} if row['ready'] else {'manifest': self.manifest})}

    def taken_places(self):
        return {row['slot'] for row in self.here.values()}

    def place_of(self, key):
        """The place this friend had in this game before (his name's key), else 0."""
        return next((int(k) for k, whose in self.keys.items()
                     if key and whose == key and int(k) not in self.taken_places() | {self.host_slot}), 0)

    def friends(self):
        """WaitRoom.friends."""
        if not self.closing:
            for who in [who for who, row in self.here.items() if self.clock() - row['seen'] > LAN_GONE_S]:
                self.log(f'waiting room: the friend in place {self.here.pop(who)["slot"]} is gone')
        return sorted(({k: v for k, v in row.items() if k != 'seen'} for row in self.here.values()),
                      key=lambda one: (one['since'], one['slot']))

    def send_away(self, slot):
        for who in [who for who, row in self.here.items() if row['slot'] == slot]:
            self.away.add(who)
            del self.here[who]

    def holder(self):
        return None   # no code of the lobby server's

    def close(self):
        if not self.closing:
            self.left_ready = [one for one in self.friends() if one['ready']]
            self.closing = True
        return self.left_ready
