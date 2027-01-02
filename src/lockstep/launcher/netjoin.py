"""JOIN, JOINCODE, JOINGAME, JOINLAN: find the game, get its session, build the overlay here, ready, the start, and the
joiner's part during the session (docs/NETPLAY.md "Starting a game", "VLANs", "Trust and safety rules").

A game of the master server (a join code, a public game, a LAN game that carries a code): the master's join gives a
slot, a ticket and the three session files; they are downloaded (resumed, SHA-256 checked), checked against each other
and against this release, and the overlay is built here from the host's recipe with this kit's own gate DLL. Then
READY and the master's start. In direct mode this PC checks in at the host's lobby first, trying the host's LAN
candidates on this PC's subnet first (the master names them only when both are behind one public address), then the
others, then the host's public address; the address that took the check-in is the relay's.

A LAN game (a long invite code, an address, a LAN game without a code): the host's lobby admits this PC, names the
session files its file service offers (netfiles.py), and sends the start on the same connection. A joiner with the
host's own playtest kit needs no download, and neither does a joiner that keeps the host's session save already (the same
SHA-256: JoinJob.have_already)."""
import hashlib
import json
import time
import os
import queue
import re
from pathlib import Path
import secrets
import select
import shutil
import socket
import threading

from . import game as x4game   # "game" is the joined game in this module
from . import (customstarts, dlcs, homecode, hostswitches, joinwords, loadingchoice, loadview, lobby, masterclient, netdropin, netfiles, netkit,
               netlan, netplay, netprep, perflog, resyncline, session, updatecheck, waitroom)
from .modname import MOD_NAME

ANSWER_WAIT_S = 10            # the host's lobby answers a hello within this
ONE_ADDRESS_TIMEOUT_S = 8     # a typed address or an invite code may be across the internet or a VPN
# The host's PC answers but its lobby is not open yet (connection refused): its launcher is still making the session (a
# continued game: about a minute) and starting X4 again with it. The join waits for it this long, asking every few seconds
# (hs3, 7 Dec: the joiner gave up at once and the host waited alone); Cancel ends the wait. A host that does not answer at
# all (no route, a firewall: a timeout) fails at once, as before.
HOST_OPEN_WAIT_S = 300
# A join box text that names a PC this PC cannot look up (report V, 18 Dec: a host PC's name typed in to rejoin)
NAME_NOT_FOUND = ('No PC of that name answers on this network. To join or rejoin a game, copy the join code from the '
                  'host\'s page (the host presses Copy), then press Join.')
# An invite code with an address of somebody's home (homecode.home_address) that this PC does not reach
# The first line is the page's title, which does not wrap. The host's game may have a code for everywhere by now (homecode.py).
HOME_CODE = ("This code only works inside the host's home network.",
             "Ask the host for the code that is on the host's page now. If it still begins with X4MP, the host has to host again.",
             "Are you in the same home as the host? Then a firewall on the host's PC may keep you out.")
HOME_CODE_WAITS = "This code only works inside the host's home network. Nobody answers there yet: asking again..."
HOME_WAIT_S = 30              # ... and that long: what refuses there may be any device of the friend's own home
MOVES_EVERY_S = 3             # a home game that is just getting its join code (netlan.MOVES): asked again so often
HOST_CODE_WAIT_S = 10         # behind a resync, a code the host's address gave and the server does not know: then asked there again
HOST_OPEN_EVERY_S = 5
# A friend who types the code while the host reloads the game for everybody (a Resync): the code is nobody's until the next
# round has it (28 Dec, measured: 8 s and more), then a lobby's whose places are its own players' (10 to 33 s), and only then
# the waiting room's. He is told at once, and asked again this long (every HOST_OPEN_EVERY_S; the server takes 30 a minute).
CODE_AGAIN_S = 90
REFUSED_S = 60                # behind a resync the host's lobby refuses this PC for the same reason this long: the join ends with it
GONE_ASKS = 12                # a game that ended under a joiner after a resync: whether its code leads to another one, asked so often
CHECK_IN_WAIT_S = 60          # direct mode: the host's lobby takes the check-in; asked again for this long
# A join right after the host registered its game comes before its uploads: the master names the game but not yet all of
# its session files. The join waits for them, asking every UPLOAD_EVERY_S (a join and a leave at the master each time),
# for at most UPLOAD_WAIT_S; the page says so and Cancel ends it. 9 Dec (row 88): after the host's Resync the joiner's
# automatic join gave up after 5 tries in 15 s; the host's save and upload took about a minute more (a manual join a
# minute later loaded the right game). A large save on a slow line takes several minutes.
UPLOAD_WAIT_S = 600
UPLOAD_EVERY_S = 5
# The round after a resync (13 Dec, fastsync-1): the host opens and uploads the continued game a minute or two after the
# press, and every second the joiner waits past it is a second of the resync: it asks every RESYNC_EVERY_S for the first
# RESYNC_FAST_S of each wait, then at the slower pace above.
RESYNC_EVERY_S = 1
RESYNC_FAST_S = 180
# At the master each of these asks is a join, and one address has 30 at once and 30 a minute (master/limits.py), shared by
# every player behind it: every second was refused after about a minute, and the refusal ended the join, so X4 closed and
# started again behind a Resync whose upload took longer (24 Dec). Two players behind one address that ask every second
# for JOIN_FAST_S and every JOIN_EVERY_S after it stay inside the limit however long the upload takes. More of them are
# refused now and then; that is no end of the join either (JoinJob.asks_again).
JOIN_FAST_S = 15
JOIN_EVERY_S = 4
LOOP_S = 0.2
LEAVE_READ_S = 2               # leaving a LAN host with a reason: the host has read it and closed within this
# A new player of a continued game given a returning player's place (a master before the add-player rule): it leaves that
# place at once and asks again every PLACE_EVERY_S, at most PLACE_WAIT_S, until a new player's place is free (the returning
# players are in, or the game runs and a place for players who join while it runs is free). Cancel ends the wait.
PLACE_EVERY_S = 10
# Before its ready a joiner beats every JOIN_BEAT_S (its join says so: beat_s): a master frees the slot of a joiner gone
# silent after 3 missed beats (lobbyfix-3, 12 Dec), not after the lobby's 90 s. It beats so until the game starts, ready or
# not: each upload of the host's takes the ready back at the server, and the 18 s then count from this player's last word
MODS_LOOK_S, MODS_TELL_S = 0.5, 10   # mods_accepted: how often it looks for the press; how often the host hears that the fetch goes on
JOIN_BEAT_S = 6
DOWNLOAD_AGAIN_S = 90   # a download whose line broke goes on where it stopped until no byte came for this long
DOWNLOAD_PAUSE_S = 2
PLACE_LOST_S = 10       # beats answered this much too late: the server may have freed this player's place (JOIN_BEAT_S)
PLACE_LOST_TRIES = 5
DOWNLOAD_TRIES = 2   # a session download that fails on this PC (a file in use, a broken line) is started again once, clean
PLACE_WAIT_S = 1800
FULL_AGAIN_S = 20       # behind a resync: this long a game without a free place is asked again (master_join)
# The places this PC keeps at the lobby server while it goes and comes back in a quick Resync (JoinJob.keep_place):
# (game id, slot) -> {'master', 'ticket', 'files', 'vlan'}. In this process only: a ticket is written nowhere.
PLACES_KEPT = {}
# The safe way to join (waitroom.py): a friend waits in a room under the running game's code. When the room is over, everybody
# saves and reloads: the code is looked up again until it leads to the next round (rejoin.REJOIN_WAIT_S, as for the others).
# One who was not ready by then is not in that round: he waits for the next room, which opens once that round runs.
OLD_ROOM_S = 60         # a player of the game itself: this long a room under the code is the one of the round before
NEXT_ROOM_S = 1200
ROOM_LOST_S = 120       # a room that went without the host's word that he saves: he left, or the server lost it and has it again soon


class HostRefused(netplay.JobFailed):
    """The host's lobby answered and does not let this PC in; the last line says why."""


class PlaceLost(netplay.JobFailed):
    """The server gave up this player's place while his line was gone (place_lost): it is asked for again (join_master)."""


class RoomOver(netplay.JobFailed):
    """The waiting room this friend stood in is gone: the game is saved and reloaded for everybody, or its host ended it."""


NOT_LET_IN = ('The host did not let you in, or the game has no place left.', 'Ask the host, then press Try again.')
NOT_NOW = ("This server does not let you in now: everybody had waited for your PC, your game did not match the others' twice, or "
           'no place is left.', 'The others play on. Close X4, wait ten to thirty minutes, then press Try again.')   # (failedjoin.py; again_line)


MADE_AGAIN_S = 180   # so long a session the host is just making again is waited for (made_again)
SENT_TRIES = 5   # so often a player whom the running game does not take goes on to its waiting room (sent_to_the_room)


class ByHimself(Exception):
    """The host is alone again and lets friends in while he plays on: this one goes from the waiting room straight into the game."""


class InLanRoom(Exception):
    """The host's own lobby let this friend into the waiting room of its running game: it is asked again (join_lan)."""


class ModsHere(Exception):
    """The player accepted the game's mods and they came (or the host changed the list before the press): the join goes on from
    the look-up (after_mods)."""


def mods_key(wanted):
    """What a press on "Accept and join" counts for: the host's list, every mod's item, version and files."""
    return tuple(sorted((str(m.get('folder')), str(m.get('workshop') or ''), str(m.get('version') or ''), str(m.get('sha256') or ''))
                        for m in wanted))


def ask_key(wanted):
    """The short name of a list, which its press carries (GETMODS|<key>): a press for any other list is none."""
    return hashlib.sha256(repr(mods_key(wanted)).encode('utf-8')).hexdigest()[:12]


class HostAgain(Exception):
    """The LAN host makes the round once more before its start, without a friend who gave up: its next lobby is asked."""


class NotNow(netplay.JobFailed):
    """The game behind the code takes no new player at the moment (joined_full_line)."""


class PlaceTaken(netplay.JobFailed):
    """The place given is a returning player's and this PC is a new player of the game (returning_place_refusal)."""


class PlaceKept(PlaceTaken):
    """The same in the round after a resync (place_of_another): its places are kept until it runs."""



def known_games(runs):
    """The ids of the saved games this PC has (savedgames.games), or an empty set."""
    from . import savedgames
    try:
        return {g['id'] for g in savedgames.games(runs)} if runs else set()
    except OSError:
        return set()


def returning_place_refusal(session_json, slot, games):
    """A continued game with new players (add-player, 9 Dec; session.json's continue block 'late': the new places): a
    master before the add-player rule gives a player it cannot match by name the first free place, which may be a
    returning player's who has not joined yet. A PC that has never played this game (no save of its id, games() the ids
    this PC has) given such a place leaves at once with (line, hint); None otherwise (a new place, a returning player, a
    game without new places, a session.json this cannot read: the join goes on)."""
    import json
    try:
        session = json.loads(Path(session_json).read_text(encoding='utf-8'))
        late = [int(k) for k in (session.get('continue') or {}).get('late') or []]
        game_id = str((session.get('saved_game') or {}).get('id') or '')
    except (OSError, ValueError, TypeError, AttributeError):
        return None
    if not late or slot in late or not game_id or game_id in games():
        return None
    return (f"This place is player {slot}'s, who played this game before and has not joined yet; you are a new player "
            f"of it (the new places: {', '.join(map(str, late))}).",
            'Join again once the returning players are in: you then get a new place.')


def session_of(session_json):
    """session.json as a dict, or {} when it cannot be read."""
    import json
    try:
        data = json.loads(Path(session_json).read_text(encoding='utf-8'))
    except (OSError, ValueError, TypeError):
        return {}
    return data if isinstance(data, dict) else {}


def own_record_of(flow, session):
    """This PC's own record of the continued game a session goes on (savedgames.own_record: its slot there and the
    game's slot table), or None (a new game, a game this PC never played, saves it cannot read)."""
    from . import savedgames
    game_id = str(((session or {}).get('saved_game') or {}).get('id') or '')
    if not re.fullmatch(r'[0-9a-f]{16}', game_id):
        return None
    try:
        return savedgames.own_record(flow.saved_games_folder(), game_id, flow.chat_name())
    except (OSError, ValueError, TypeError):
        return None


def named_slot(slot_names, own_name):
    """The one slot of a continued game's saved names ({"2": "Ben"}: the master's slot_names) that is this player's
    name (savedgames.name_key: case, outer spaces and a " (2)" do not count), or None."""
    from . import savedgames
    key = savedgames.name_key(own_name)
    if not key or not isinstance(slot_names, dict):
        return None
    found = [int(k) for k, name in slot_names.items()
             if str(k).isdigit() and isinstance(name, str) and savedgames.name_key(name) == key]
    return found[0] if len(found) == 1 else None


def place_plan(session, given, record, players):
    """(slots, note): where a joiner of a continued game belongs when it was given `given` (names-1, 10 Dec): the slots to
    take instead, in order (first one free wins), and the line for the page when none can be taken; ([], None) when the
    given place is right.
    - this PC played the game (record: its own slot, by its saves or its name): its own slot;
    - this PC never played it (record None) and was given a returning player's place of a game with new places
      (session.json continue.late; an older master gives a player it cannot match the first free place): a new place.
      It no longer leaves (returning_place_refusal before): when no new place is free it stays and the host decides."""
    block = (session or {}).get('continue') if isinstance((session or {}).get('continue'), dict) else {}
    try:
        late = sorted({int(k) for k in block.get('late') or []})
    except (TypeError, ValueError):
        late = []
    if record and record.get('how') in ('saved', 'name') and isinstance(record.get('slot'), int):
        own = record['slot']
        if own == given or not 1 <= own <= players:
            return [], None
        return [own], (f'Player {own}, your player last time, is taken. Take a free slot, or ask the host to free '
                       'yours (Remove).')
    if record is None and late and given not in late:
        return ([k for k in late if k <= players],
                f"This place is player {given}'s, who played this game before; you are a new player of it. Take a free "
                'new place when one is free; the host decides.')
    return [], None


def start_label(flow, start):
    """A start's name for the page's lines: the Host form's label (this PC's game text), else its short id; '' for none."""
    if not start:
        return ''
    from . import hoststarts
    row = hoststarts.find(getattr(getattr(flow, 'host_starts', None), 'rows', None), start)
    return str((row or {}).get('label') or hoststarts.short(start))


# What a guest without a place can ask for: the host's way, in the words of the Continue page (native_gate_lobby.lua)
MORE_PLAYERS_WAY = ('The host can continue this game with more players: Continue a game, then choose more under Players, '
                    'right below the chosen save.')


def started_lines():
    """The joiner's lines when the game it asked for runs already and takes nobody: lobby joins only (0.27.0,
    netplay.DROP_IN_JOINS off) say so in one line; with drop-in joins on, the host may open late places. A player who
    left this very game is refused here too (their place was no late place: 25 Dec, a player's report). What brings them
    back is the host's Resync: the continued game's lobby waits for a missing player (rejoin.START_AFTER_S) and gives
    them their own place by their name (games.Game.free_slot), so the hint says that first."""
    if not netplay.drop_in_on():
        return (netplay.STARTED_LINE,)
    return ('This game is running and takes no new players.',
            'Did you play in this game before? Ask the host to press Resync, then join again right away: you get your '
            'own place back. For somebody new: ' + MORE_PLAYERS_WAY)


def joined_full_line(error):
    """The master's refusal of a join when no place is left, in plain words (line, hint), or None for any other."""
    code = str(getattr(error, 'code', '') or '')
    why = netplay.error_why(error)
    if code == 'started' or 'takes no more players' in why:
        return started_lines()
    if code == 'full' or 'every slot of the game is taken' in why:
        return ('Every place in this game is taken: no place is open for you.',
                MORE_PLAYERS_WAY)
    return None

class JoinJob(netplay.Job):
    """One joined game, from the code or address to the end of its session."""

    # the page's progress as the joiner's step on the host's page (netplay.StepSender)
    STEP_OF = {'download': 'download', 'overlay': 'overlay', 'session': 'x4'}

    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.result_before = (getattr(self.flow, 'session_info', None) or {}).get('result')   # of the round before (keep_place)
        key = (self.kept_game_id(), self.kept_slot())   # read now: a cancel clears it (Flow.clear_rejoin) before this job ends
        if key in PLACES_KEPT:
            self.on_end(lambda held=PLACES_KEPT[key]: self.give_place_up(key, held))

    def tell_step(self, what, done=None, amounts=None, why=None):
        sender = getattr(self, 'step_sender', None)
        if sender is not None:
            sender.put(what, done, amounts, why)

    def progress(self, what, done):
        super().progress(what, done)
        if what in self.STEP_OF:
            self.tell_step(self.STEP_OF[what], done, getattr(self, 'step_bytes', None) if what == 'download' else None)

    def failing(self, lines):
        """The host's page says why this join failed (the step left with: netplay.away_rows)."""
        why = (getattr(self, 'why_there', '') or ' '.join(str(line) for line in lines if line))[:netplay.STEP_WHY_MAX]
        self.leave_step = {'what': 'error', 'why': why or 'the join failed'}
        self.tell_step('error', why=why or 'the join failed')

    def run(self):
        netprep.stop(self.config.kit, 'a game is joined', log=self.flow.log, check=self.check)   # no capture beside a game
        hostswitches.release()   # a game joined before had its host's
        loadingchoice.take_out()   # a game hosted before had the page's; this one gets its host's
        if callable(getattr(self.flow, 'log_identity', None)):
            self.flow.log_identity(role='join')
        kind, value, entry = self.flow.join_plan(self.request)
        if kind == 'invalid':
            raise netplay.NothingToJoin(value)
        if kind == 'game':
            self.join_master(game_id=value, listed=entry)
        elif value.kind == 'code':
            self.join_master(code=value.code, hint=value.addresses)
        else:
            self.join_lan(value)

    # ---- a game of the master server ----
    def join_master(self, code=None, game_id=None, listed=None, hint=()):
        """The game of a code or of the list, from the lookup to the end of its session. After a resync its host may make the
        continued game twice (nethost.PreUpload: made ahead, not the one to host after all): the code then leads to the
        second one, and this player goes there instead of being told that the game is gone (24 Dec)."""
        lost = 0
        while True:
            self.joining = None
            try:
                return self.join_master_game(code, game_id, listed, hint)
            except ModsHere:
                code = code or str(((self.joining or {}).get('manifest') or {}).get('code') or '') or None
                listed = None   # the list's row is from before
                self.after_mods()
            except RoomOver:
                code = self.follow(self.joining, code)
                game_id = listed = None
                self.let_go()
            except ByHimself as running:
                room, game_id, listed = self.joining, None, None
                code = code or str((room.get('manifest') or {}).get('code') or '')
                self.flow.log('netplay: the host is alone in the game: this PC goes from the waiting room into the running game')
                self.leave(room)
                self.let_go()
                self.beside = str(running)
            except PlaceLost as failure:
                lost += 1
                if lost > PLACE_LOST_TRIES:
                    raise
                self.flow.log(f'netplay: the server freed this player\'s place while its line was gone '
                              f'({" ".join(failure.lines)[:160]}): joined again ({lost} of {PLACE_LOST_TRIES})')
                if self.joining is not None:
                    self.let_go()
            except netplay.JobFailed as failure:
                if self.sent_to_the_room(code):
                    self.flow.log(f'netplay: the running game does not take this player ({" ".join(failure.lines)[:160]}): its code '
                                  'leads to its waiting room')
                    self.let_go()
                    continue
                if not self.game_replaced(code):
                    raise
                self.flow.log(f'netplay: the host made the continued game again ({" ".join(failure.lines)[:160]}): '
                              'its code is looked up again')
                self.let_go()

    def sent_to_the_room(self, code):
        """This player asked at a game that runs, which has another player by now or got one in the same moment: its host lets one
        friend in while he plays on, and those after him by the waiting room, which has the game's code (HostJob.third_waits). Not
        when something else went wrong on this PC's way in: that is told."""
        joining, self.beside = getattr(self, 'joining', None), ''
        if (not joining or not code or self.rejoining() is not None or joining.get('room') or joining.get('session_pending')
                or getattr(self, 'sent', 0) >= SENT_TRIES):
            return False
        try:
            room = waitroom.is_room(joining['master'].code(code))
        except netplay.master_error_types(self.net):
            return False
        if room and joining.get('ticket'):
            try:
                joining['master'].lobby(joining['game_id'], joining['ticket'], wait=0)
                room = False
            except netplay.master_error_types(self.net) as error:
                room = getattr(error, 'code', '') == 'removed'
        self.sent = getattr(self, 'sent', 0) + room
        return room

    def follow(self, room, code):
        """The room is over: the code to look up from now on. ready: this friend is in the next round; else he waits for the
        room behind it (look_up)."""
        self.followed = self.next_of(room)
        ready, saves = self.followed['ready'], self.followed['saves']
        self.flow.log('netplay: the waiting room is closed: ' + ('the host did not say that he saves: its code is looked up again'
                      if not saves else 'the game is saved and reloaded with this player: its code is looked up again' if ready
                      else 'this PC was not ready yet: it waits for the next one'))
        return code or str((room.get('manifest') or {}).get('code') or '')

    @staticmethod
    def next_of(room):
        """What this friend waits for once the room is gone, by the host's last word."""
        from . import rejoin
        says = room.get('says')
        ready, saves = waitroom.comes_in(says, room['slot']), bool(says) and says[0] == 'now'
        wait = ROOM_LOST_S if not saves else rejoin.REJOIN_WAIT_S if ready else NEXT_ROOM_S
        return {'game_id': str(room.get('game_id') or ''), 'ready': ready, 'saves': saves, 'until': time.monotonic() + wait}

    def game_replaced(self, code):
        """In the round after a resync, before its start: True when the master no longer holds the game this PC was joining.
        A join resync's kept game runs on, so it is never another one."""
        joining = getattr(self, 'joining', None)
        if not joining or not code or self.rejoining() is None or self.kept_slot() or joining.get('room'):
            return False
        for _ in range(GONE_ASKS):
            try:
                info = joining['master'].code(code)
                return isinstance(info, dict) and str(info.get('game_id') or '') != str(joining['game_id'])
            except netplay.master_error_types(self.net) as error:
                if getattr(error, 'status', 0) == 404:
                    return True
            self.sleep(HOST_OPEN_EVERY_S)   # too many lookups in the last minute, or no answer: that says nothing
        return False

    def let_go(self):
        """The game that is gone: nothing of this PC speaks to it any more."""
        game, self.joining = self.joining, None
        game['left'] = True   # there is nothing to leave (leave, at the job's end)
        self.ready_sent = False
        for what in (game.get('heartbeat'), game.get('watch'), game.get('reacher'), getattr(self, 'step_sender', None)):
            if what is not None:
                what.stop()

    def join_master_game(self, code, game_id, listed, hint):
        began, pressed = time.monotonic(), (game_id, listed)
        while True:
            try:
                master, game, files = self.master_files(code, game_id, listed)
                break
            except NotNow as no:
                room = None if code else self.room_in_the_list(*pressed)
                if room is None and not self.asked_anew(code or pressed[0], *no.lines):
                    raise
                game_id, listed = room or pressed
            except PlaceTaken as taken:   # a new player on a returning player's place: wait for a new place
                self.asks_since = None
                waited = time.monotonic() - began
                if waited >= PLACE_WAIT_S:
                    raise netplay.JobFailed(*taken.lines) from None
                if isinstance(taken, PlaceKept):
                    self.wait_for_the_players()
                    continue
                self.flow.log(f'netplay: a returning player\'s place was given to this new player: asked again in '
                              f'{PLACE_EVERY_S} s ({int(waited)} s so far)')
                self.show('joining', 'Waiting for a new player\'s place: the places of the players who played this game '
                          'before are kept for them.',
                          'You get your place once they are in, or once the game runs (when the host lets new players join '
                          f'while it runs). Asking again every {PLACE_EVERY_S} s; Cancel stops waiting.')
                self.sleep(PLACE_EVERY_S)
        if not game['late'] and files is not None:
            self.install(files)   # a drop-in joiner's X4 is started by the hot join, with the join save
        self.ready(game)
        start = self.wait_for_master_start(game, files, hint)
        self.joining = None   # it starts: from here on it is this game or none
        files = game.get('files') or files   # the host made the session on Start / remade it (session_remade)
        if files is not None and isinstance(getattr(files, 'recipe', None), dict):
            recipe_open = tuple(sorted(int(k) for k in (files.recipe.get('open') or ())))
            if recipe_open:
                game['open'] = recipe_open
            if files.recipe.get('rejoin'):
                game['joinable'] = True
        hosted_name = netplay.clean_name((game.get('info') or {}).get('name') or '')
        if hosted_name:
            self.flow.session_info['game_name'] = hosted_name
        self.flow.session_info['rejoin'] = self.rejoin_info(start, game, files)   # a restart after a desync (rejoin.py)
        self.flow.begin_session(start)
        self.in_session(start, game)

    def room_in_the_list(self, game_id, listed):
        """A game out of the public list began without this new friend: he pressed Join while its host just reloaded it, and its
        places were kept for its players. With a code he asks for the code again and comes into the waiting room of the running
        game; out of the list he was sent away for good (1 Jan 2027, the public server). (id, row) of the waiting room that
        stands in the list now under the game's name, or None. Another host's game may have the same name: what the room says
        of the game it belongs to decides, once he is in it; whatever does not say so is left (his_room)."""
        joining = getattr(self, 'joining', None) or {}
        name = (listed or joining.get('info') or {}).get('name')   # (no row: the Steam helper's launcher, find_listed)
        if not name or not joining.get('master'):
            return None
        self.room_of, others = game_id, self.__dict__.setdefault('other_rooms', set())
        try:
            rows = joining['master'].games(self.config.release)
        except netplay.master_error_types(self.net):
            return None   # (asked again with the next question)
        for row in rows:
            if waitroom.is_room(row) and row.get('name') == name and str(row.get('game_id') or '') not in others:
                self.flow.log('netplay: the game runs by now: this PC goes into its waiting room')
                self.led_to = str(row['game_id'])
                return self.led_to, row
        return None

    def his_room(self, joined):
        """Whether the lobby that the list showed as a waiting room is one, and the one of the game whose Join he pressed."""
        manifest = joined.get('manifest')
        return waitroom.is_room_manifest(manifest) and manifest.get('running') == self.room_of

    def rejoin_info(self, start, game, files=None):
        """What this PC's next round needs to join the game again after a restart after a desync (rejoin.next_round): the
        game's code (a master game), the host's address this PC reached and its lobby port and the token (direct, LAN:
        the host keeps it, and a direct game goes on over the LAN when the server is gone), the old game's id (a lookup that
        still finds it is too early) and its session save's SHA-256 (the next round never joins that session again:
        master_join)."""
        lan = start.mode == 'lan'
        info = game.get('info') if isinstance(game.get('info'), dict) else {}
        lan_info = info.get('lan') if isinstance(info.get('lan'), dict) else {}
        tcp_port = game.get('tcp_port') or lan_info.get('tcp_port') or start.port
        return {'role': 'join', 'mode': start.mode, 'slot': start.slot, 'code': '' if lan else str(game.get('code') or ''),
                'token': str(game.get('token') or '') if lan else start.token if start.mode == 'direct' else '',
                'game_id': str(game.get('game_id') or ''),
                'address': start.relay_host if start.mode in ('direct', 'lan') else '', 'tcp_port': int(tcp_port or 0),
                'game_name': '' if lan else str(game.get('name') or ''),
                'save_sha256': str(getattr(files, 'sha256', '') or ''),
                'save_listed_sha256': str(game.get('save_listed') or '')}   # the master's file: a pack (savepack) or the save

    def master_files(self, code=None, game_id=None, listed=None):
        """The game at the master joined (a ticket and a slot; left again when the job ends) and its session here: the
        files downloaded and checked, the overlay built. (master, game, files)."""
        master, note = self.flow.master(self.ask_patiently)
        while (master is None and note == netplay.MASTER_SILENT and self.rejoining() is not None
               and code != getattr(self, 'host_code', None)):   # (the host's address gave it: asked there again, join_lan)
            # the round after a resync: the host waits for the server as this PC does (nethost.ask_master)
            self.show('joining', 'The game restarts: the lobby server does not answer yet, asking again...',
                      f'For at most {int(self.rejoining()[1] - time.monotonic())} s more. Cancel stops it.')
            self.sleep(HOST_OPEN_EVERY_S)
            master, note = self.flow.master(self.ask_patiently)
        if master is None:
            raise netplay.JobFailed('Join codes and public games need the master server.',
                                    note or 'This kit names no master server: join with an invite code or an address.')
        info = self.look_up(master, code, game_id, listed)
        self.check_release(info)
        self.joining = {'master': master, 'game_id': info['game_id'], 'info': info}
        joined = self.master_join(master, info['game_id'], code, lobby=info.get('state') == 'lobby')
        game = {'master': master, 'game_id': info['game_id'], 'ticket': joined['ticket'], 'slot': joined['slot'],
                'name': netplay.clean_name(info.get('name') or 'the game'), 'code': code or '', 'info': info,
                'players_max': int(info.get('players_max') or 0), 'beat': 'lobby',
                'network': {'mode': str(info.get('mode') or '') or None}}
        self.joining = game
        game['listed'], game['vlan_offer'] = joined['files'], joined.get('vlan')   # keep_place
        self.on_end(lambda: self.leave(game))
        self.on_stall(lambda: self.leave(game))   # a job let go by the stall limit gives its slot up at once
        self.step_sender = netplay.StepSender(lambda step: master.step(game['game_id'], game['ticket'], step),
                                              netplay.master_error_types(self.net), self.flow.log, client=master)
        self.tell_step('lookup')
        self.flow.game_seen(game['game_id'], game['slot'], game['players_max'], 'join')
        game['heartbeat'] = netplay.Heartbeat(master, game['game_id'], game['ticket'], netplay.master_error_types(self.net),
                                              self.flow.log, state=lambda: (game['beat'], 0), interval=JOIN_BEAT_S)
        self.flow.copy_text = code or ''
        if joined.get('session_pending') is True:
            manifest = joined.get('manifest') if isinstance(joined.get('manifest'), dict) else {}
            game['session_pending'] = True
            game['manifest'] = manifest
            game['room'] = waitroom.is_room_manifest(manifest)
            game['room_of_server'] = game['room'] and manifest.get('server') is True
            self.followed = None
            game['save_listed'] = ''
            game['files_now'] = {}
            game['prepared'] = None
            game['open'] = tuple(sorted(int(slot) for slot in manifest.get('open_slots') or ()))
            if manifest.get('players_max'):
                game['players_max'] = int(manifest['players_max'])
            game['late'] = game['slot'] in game['open']
            game['new_rows'] = {}
            self.player_no = game['slot']
            self.check_dlcs_manifest(manifest.get('dlcs'))
            self.check_mods_manifest(manifest.get('mods'))
            self.reach_over_vlan(game, joined.get('vlan'))
            if game['room']:
                self.flow.log('netplay: the game runs: this PC waits in its waiting room (DLCs and mods are the same) until the '
                              'host reloads it for everybody')
                return master, game, None
            self.flow.log('netplay: joined pending lobby (manifest verified, 0 MB downloaded): waiting for host Start')
            return master, game, None
        game['save_listed'] = str((joined['files'].get(netkit.SESSION_SAVE) or {}).get('sha256') or '')
        game['files_now'] = listed_shas(joined['files'])   # what this PC fetched (session_remade: the host made it again)
        # the host's fingerprint, once the master passes it on (a master before it leaves it out: relay mode then checks
        # against the recipe only; direct mode gets it at the check-in)
        game['prepared'] = joined.get('prepared') if isinstance(joined.get('prepared'), dict) else None
        files = self.master_session(master, game, joined['files'])
        files = self.prepared_check(files, game, lambda: self.master_session(master, game, joined['files']))
        resync_row(self.flow.log, 'overlay')
        # slot 1 too: a continued game hosted by another of its players gives its player 1 back by name (hostslot, 7 Dec)
        if not 1 <= game['slot'] <= files.players:
            raise netplay.JobFailed(f'The master server gave slot {game["slot"]}, which this session does not have.')
        recipe = getattr(files, 'recipe', None)
        if isinstance(recipe, dict):
            game['open'] = tuple(sorted(int(slot) for slot in recipe.get('open') or ()))
        # a drop-in slot: joined while the game runs (hotjoin); a join game's slot taken again while it runs (the master
        # says late: the join resync's player coming back, sync-4)
        game['late'] = game['slot'] in game['open'] or (joined.get('late') is True and bool(files.recipe.get('rejoin')))
        if (game['late'] and joined.get('late') is not True and isinstance(joined.get('manifest'), dict)
                and 'open_slots' in joined['manifest']):
            # The game has not started. Only the slots its lobby was opened with are drop-in slots now; the session's other
            # open ones were empty at the Start, and its host makes it again for a player who takes one before it runs.
            game['lobby_open'] = tuple(joined['manifest'].get('open_slots') or ())
            game['late'] = game['slot'] in game['lobby_open']
        from . import nethost
        game['new_rows'] = nethost.new_slot_rows(files)   # a continued game's new players: their starts (add-player 3)
        self.reach_over_vlan(game, joined.get('vlan'))
        return master, game, files

    def reach_over_vlan(self, game, vlan):
        """The connection path (docs/NETPLAY.md, 16 Dec): the host offers its virtual-LAN addresses: this PC checks in
        there before the start (netlan.Reacher), so the master's start can run the game on the host's relay."""
        if not vlan or not netplay.vlan_path(self.config):
            return
        game['vlan'] = vlan
        addresses = [(ip, vlan['tcp_port']) for ip in netplay.order_candidates(vlan['candidates'], self.net)]
        reacher = netlan.Reacher(addresses, game['game_id'], lambda: game['slot'], netlan.reach_key(game['ticket']),
                                 self.flow.log)
        game['reacher'] = reacher.start()
        self.on_end(reacher.stop)

    def poll_every(self, began, slow):
        """The wait between two asks of a join: RESYNC_EVERY_S in the first RESYNC_FAST_S of a round after a resync."""
        if self.rejoining() is not None and time.monotonic() - began < RESYNC_FAST_S:
            return RESYNC_EVERY_S
        return slow

    def join_every(self, began):
        """The wait between two joins at the master while the host uploads: poll_every, but no faster than JOIN_EVERY_S
        once JOIN_FAST_S are over."""
        every = self.poll_every(began, UPLOAD_EVERY_S)
        return every if time.monotonic() - began < JOIN_FAST_S else max(every, JOIN_EVERY_S)

    def asks_again(self, error):
        """In the round after a resync: whether a join the master did not take is asked again, inside UPLOAD_WAIT_S. True
        when it says nothing about the game: too many requests from this address (429), trouble of the server or of a
        proxy before it (5xx), no answer at all. Any other refusal stands: every place taken, started without this
        player, another release, a start the game does not offer, a wrong code; and a game that is gone (404), whose code
        join_master looks up again. An ordinary join ends at the first refusal, as before: its player is at the page."""
        if not resyncline.round_after(self.config) and getattr(self, 'followed', None) is None:
            return False
        status = int(getattr(error, 'status', 0) or 0)
        return (status == 429 or status >= 500 or isinstance(error, OSError)
                or not status and getattr(error, 'code', '') == 'unreachable')

    def wait_for_upload(self, began, there, every):
        """The page's words while the host uploads (there: the session files the master has, None: not known), and the
        wait before the next ask."""
        left = max(1, int((UPLOAD_WAIT_S - (time.monotonic() - began)) // 60) + 1)
        self.show('joining', *resyncline.with_line(
            resyncline.sending(files=there, of=None if there is None else len(netkit.SESSION_FILES)),
            'Waiting for the host\'s save: the host is still uploading the game...',
            f'Asking again every {every} s, for at most {left} more minute{"s" if left != 1 else ""}. '
            'Cancel stops waiting.', on=self.rejoining() is not None))
        self.sleep(every)

    def look_up(self, master, code, game_id, listed):
        errors = netplay.master_error_types(self.net)
        self.show('joining', f'Looking up {code}...' if code else 'Looking up the game...')
        began = time.monotonic()
        said, unknown = set(), None   # the answers the log has; since when the server does not know the code
        while True:
            why, gave_up = 'the code still names the game before the resync', False
            try:
                def ask():
                    return master.code(code) if code else listed or self.find_listed(master, game_id)
                info = ask() if self.rejoining() else self.ask_patiently(master, ask)   # (a round after a resync asks on below)
            except errors as error:
                if self.rejoining() is None or not code:
                    self.not_reloaded()
                    status = getattr(error, 'status', 0)
                    if status in (404, 429) and self.asked_anew(code, *(
                            ('No game has this code at the moment.', 'Please check the code with the host.') if status == 404 else
                            ('The lobby server answers this address no more for a minute: too many questions.',))):
                        continue
                    if netplay.no_answer(error):
                        raise netplay.JobFailed('The master server does not answer:', netplay.error_why(error)) from None
                    raise netplay.JobFailed('The master server does not know this game:', netplay.error_why(error)) from None
                info, why = None, netplay.error_why(error)
                gave_up = getattr(error, 'code', '') == 'not_continued'   # its host said so (nethost.tell_not_continued)
                if getattr(error, 'status', 0) != 404:
                    unknown = None
                elif unknown is None:
                    unknown = time.monotonic()
                elif code == getattr(self, 'host_code', None) and time.monotonic() - unknown >= HOST_CODE_WAIT_S:
                    # a host that gives a code has its game at the server: this one is another game's (two hosts on one
                    # PC, 25 Dec), or that game is over: the host's address is asked again (join_lan)
                    raise netplay.JobFailed('The server does not know the game the host\'s address named.',
                                            'Its lobby is asked again.') from None
            waiting = self.rejoining()
            old = waiting[0] if waiting else ''
            if waiting and code and info is not None and self.not_yet(info, began):
                info, why = None, 'the code leads to ' + ('the waiting room' if waitroom.is_room(info) else 'a round without this player')
            if waiting and code and (info is None or (old and str((info or {}).get('game_id')) == old)):
                # the round after a restart: the host is still preparing the continued game (or the old one is not gone)
                every = self.poll_every(began, HOST_OPEN_EVERY_S)
                if why not in said:   # each answer once: a joiner that waited here for good wrote nothing (25 Dec)
                    said.add(why)
                    self.flow.log(f'netplay: the continued game is not at the server yet ({why[:120]}): asking again')
                if self.show_following(gave_up, every):
                    self.sleep(every)
                    continue
                self.show('joining', *resyncline.with_line(
                    resyncline.HOST_FAILED, "The host's PC could not open the next game. If the host tries again, this PC joins it by "
                    'itself.',
                    f'Asking again every {every} s, for at most {int(waiting[1] - time.monotonic())} s more. Cancel stops waiting.',
                    on=resyncline.round_after(self.config)) if gave_up else resyncline.with_line(
                    resyncline.HOST_MAKING, 'The game restarts: waiting for the host to open the continued game...',
                    f'Asking again every {every} s, for at most {int(waiting[1] - time.monotonic())} s more.',
                    on=resyncline.round_after(self.config)))
                self.sleep(every)
                continue
            break
        if waiting is None:
            self.not_reloaded()
        stale = self.rejoin_game_id()
        if code and stale and isinstance(info, dict) and str(info.get('game_id') or '') == stale:
            # the wait is over and the code still names the game of the round before: never joined again
            raise netplay.JobFailed(joinwords.of('The host\'s continued game did not open in time (the code still names the game '
                                                 'before the resync).'), 'Press Try again once the host says its game is ready.')
        if not isinstance(info, dict) or not netplay.GAME_ID.fullmatch(str(info.get('game_id') or '')):
            raise netplay.JobFailed('The master server sent no game for this code.')
        kept_gid = self.kept_game_id()
        beside = kept_gid or getattr(self, 'beside', '')   # (ByHimself)
        if beside and waitroom.is_room(info):   # the host's kept game runs beside its waiting room, under the same code
            info = {'game_id': beside, 'state': 'started', **{k: info[k] for k in ('name', 'release', 'compatible') if k in info}}
        if kept_gid and str(info.get('game_id') or '') != kept_gid:
            # The host waited for this PC in vain and made the whole Resync (or the lobby server was started again): the
            # code goes to its next round, which waits for this player. Joined as after any whole Resync (28 Dec: refused
            # here, the friend stood outside for good, and the host's next round waited for him).
            self.flow.log("netplay: the host's game went on to its next round while this PC was coming back: it joins that round")
            PLACES_KEPT.pop((kept_gid, self.kept_slot()), None)
            self.config.rejoin = {**{k: v for k, v in self.config.rejoin.items() if k not in ('kept', 'kept_slot', 'kept_game_id')},
                                  'game_id': kept_gid}
        if self.rejoining() is not None:
            perflog.record('resync', 'rejoin_wait_ms', (time.monotonic() - began) * 1000.0,
                           stage='lookup', mode='master')
        return info

    def asked_anew(self, code, *lines):
        """The code leads a new friend to nothing he can join now: shown, and True after a pause when it is to be asked again
        (CODE_AGAIN_S); False: that is over, or this player was in the game before."""
        if not code or isinstance(getattr(self.config, 'rejoin', None), dict) or getattr(self, 'followed', None) is not None:
            return False
        now, since = time.monotonic(), getattr(self, 'asks_since', None)
        if since is None:
            since = self.asks_since = now
            self.flow.log(f'netplay: nobody has this code, or no place is open, at the moment ({lines[0]}): asked again for '
                          f'{CODE_AGAIN_S} s')
        left = CODE_AGAIN_S - (now - since)
        if left <= 0:
            return False
        self.show('joining', *lines, 'If the host is just reloading the game, it is back in a moment: asking again for '
                  f'{int(left) + 1} s more. Cancel stops it.')
        self.sleep(HOST_OPEN_EVERY_S)
        return True

    def wait_for_the_players(self):
        """The page of a friend whose question came between two rounds of the game, and the pause before his next one: once the
        game runs, the code leads into its waiting room."""
        if not getattr(self, 'kept_said', False):
            self.kept_said = True
            self.flow.log('netplay: the game is being reloaded and this would be another player\'s place: asked again every '
                          f'{PLACE_EVERY_S} s until the game runs')
        self.show('joining', 'The game is just being reloaded, and its places are kept for its players.',
                  f'You can come in once it runs. Asking again every {PLACE_EVERY_S} s; Cancel stops waiting.')
        self.sleep(PLACE_EVERY_S)

    def place_of_another(self, joined):
        """In the round after a resync, before its start: whether the server gave this PC the place of a player who is on his way
        back (nethost.kept_places). A PC that comes back itself never leaves a place for that: its name may have changed. Without
        a name nobody knows whose a nameless place is: he stays."""
        from . import rejoin
        manifest = joined.get('manifest')
        places = manifest.get('places') if isinstance(manifest, dict) else None
        whose = places.get(str(joined.get('slot'))) if isinstance(places, dict) else None
        return (bool(whose) and joined.get('late') is not True and not isinstance(getattr(self.config, 'rejoin', None), dict)
                and whose != (self.flow.name_key() or rejoin.slot_key(joined['slot']))[:netplay.KEY_PART])

    def not_reloaded(self):
        """The wait of a friend out of the waiting room is over, and the code leads to nothing for him."""
        if getattr(self, 'followed', None) is not None:
            raise netplay.JobFailed('The host has not reloaded the game with you in it.' if self.followed['saves'] else
                                    'The game has ended, or its host cannot be reached.', 'Press Try again, or ask the host.')

    def not_yet(self, info, began):
        """Whether what the code leads to is not for this player yet. A player of the game (the round after a resync): the
        waiting room of the round before, which its host is just closing; a room that stays is the next round's, which runs
        without him: he goes in there as a friend does. A friend who was not ready when his room closed: any game but a room."""
        followed = getattr(self, 'followed', None)
        if followed is None:
            return waitroom.is_room(info) and time.monotonic() - began < OLD_ROOM_S
        return followed['saves'] and not followed['ready'] and not waitroom.is_room(info)

    def show_following(self, gave_up, every):
        """The page of a friend between the waiting room and the game; False: this is not one."""
        followed = getattr(self, 'followed', None)
        if followed is None:
            return False
        left = f'Asking again every {every} s, for at most {max(1, int(followed["until"] - time.monotonic()))} s more. Cancel stops waiting.'
        if gave_up:
            self.show('joining', "The host's PC could not open the game again. If the host tries again, this PC joins it by itself.", left)
        elif not followed['saves']:
            self.show('joining', "The game's waiting room is gone: the host left, or the line broke. Looking for the game again...", left)
        elif followed['ready']:
            self.show('joining', YOU_COME_IN, left)
        else:
            self.show('joining', 'The game is loading. You are next: your place is asked for once it runs.', left)
        return True

    def find_listed(self, master, game_id):
        """A public game by its id (JOINGAME without a list in this process: the Steam helper's hand-over)."""
        for game in master.games(self.config.release):
            if isinstance(game, dict) and str(game.get('game_id')) == game_id:
                return game
        return {'game_id': game_id}

    def check_release(self, info):
        """Another release cannot be joined (NETPLAY.md): its overlay would not be this PC's."""
        theirs = str(info.get('release') or '')
        mine = self.config.release
        if (theirs and theirs != mine) or info.get('compatible') is False:
            what = 'install the host\'s.'
            try:   # the older one updates, whoever it is (0.29.3.1 joins 0.29.3: 'install the host's' sent it back)
                if updatecheck.compare_versions(mine, theirs) > 0:
                    what = 'the host has the older one and should update.'
            except ValueError:   # a kit without a version
                pass
            raise netplay.JobFailed(f'This game is from another release ({theirs[:40] or "unknown"}); this PC has {mine[:40]}.',
                                    f'Every player needs the same release: {what}')

    def master_join(self, master, game_id, code, lobby=False):
        """The master's join (a ticket, a slot, the session files); again while the host has not uploaded them all (its
        game is registered before its uploads; after a Resync the host saves, prepares and uploads the continued game),
        every UPLOAD_EVERY_S (after a resync: join_every) for at most UPLOAD_WAIT_S. A round after a restart does not take
        the session of the round before from the game of the round before (old_session: the same session save): that is waited
        past as a session not uploaded yet. In such a round a refusal that says nothing about the game is waited past too (asks_again). lobby: the game
        has not started."""
        errors = netplay.master_error_types(self.net)
        self.show('joining', 'Joining the game...')
        began, attempt, old, before = time.monotonic(), 0, self.old_session(), self.rejoin_game_id()
        there, refused = None, ''   # the session files the master had at its last answer; its last refusal, logged once
        full_since = None   # behind a resync a friend's launcher may hold this player's place until it knows whose it is
        while True:
            self.check()
            attempt += 1
            try:
                key = self.flow.name_key()
                extra = {'name_key': key} if key else {}
                name = netplay.clean_name(self.flow.chat_name())
                if name:   # shown in every player's lobby (9 Dec; an older master ignores it)
                    extra['name'] = name
                launcher = self.flow.launcher_id()
                if launcher:   # an earlier join of this launcher that died half-way gives its slot back (lobbyfix-3)
                    extra.update(launcher=launcher, beat_s=JOIN_BEAT_S)
                kept = self.kept_slot()
                if kept and not self.fresh_join():   # the join resync: back into the host's running game, in the slot this player played
                    extra['slot'] = kept
                picked = self.chosen_start()
                if picked:
                    extra['start'] = picked
                if self.fresh_join():
                    extra['fresh'] = True
                def ask():
                    return self.place_kept(master, game_id) or master.join(game_id, self.config.release, code=code, **extra)
                # Twice is once in a lobby: the master drops the earlier join of this launcher's id (server.py retake). Not
                # so for a slot played before in a running game: there, and after a resync (asks_again), one question.
                patient = lobby and launcher and not resyncline.round_after(self.config)
                joined = self.ask_patiently(master, ask) if patient else ask()
            except errors as error:
                if self.asks_again(error) and time.monotonic() - began < UPLOAD_WAIT_S:
                    why = netplay.error_why(error)
                    if why != refused:
                        self.flow.log(f'netplay: the join was not taken after {int(time.monotonic() - began)} s ({why}): '
                                      f'asked again every {UPLOAD_EVERY_S} s')
                    refused = why
                    self.wait_for_upload(began, there, UPLOAD_EVERY_S)
                    continue
                full = joined_full_line(error)
                if (lobby and getattr(error, 'code', '') == 'full'
                        and (resyncline.round_after(self.config) or getattr(self, 'followed', None) is not None)):
                    full_since = time.monotonic() if full_since is None else full_since
                    if time.monotonic() - full_since < FULL_AGAIN_S:
                        self.show('joining', 'The game restarts: waiting for your place...',
                                  f'Asking again every {RESYNC_EVERY_S} s. Cancel stops waiting.')
                        self.sleep(RESYNC_EVERY_S)
                        continue
                if full:
                    raise NotNow(*full) from None
                raise netplay.JobFailed('The game cannot be joined:', netplay.error_why(error)) from None
            ticket = str((joined or {}).get('ticket') or '')
            slot = (joined or {}).get('slot')
            files = (joined or {}).get('files')
            if not netplay.HEX32.fullmatch(ticket) or not isinstance(slot, int) or not isinstance(files, dict):
                raise netplay.JobFailed('The master server\'s answer to the join is not one this launcher understands.')
            if not code and game_id == getattr(self, 'led_to', None) and not self.his_room(joined):
                self.leave({'master': master, 'game_id': game_id, 'ticket': ticket})
                self.other_rooms.add(game_id)
                raise NotNow(*started_lines())
            if self.place_of_another(joined):
                self.leave({'master': master, 'game_id': game_id, 'ticket': ticket})   # free again at once for its player
                raise PlaceKept('The game was not back within half an hour.', 'Press Try again, or ask the host.')
            if kept and not self.fresh_join() and slot != kept:
                self.leave({'master': master, 'game_id': game_id, 'ticket': ticket})
                raise netplay.JobFailed(
                    f'Player {kept}, your slot in the kept game, is no longer available '
                    f'(the server offered player {slot} instead).',
                    'Press Join again if you want to take another open slot.')
            room = waitroom.is_room_manifest((joined or {}).get('manifest'))
            if (joined or {}).get('session_pending') is True and (room or not old):
                resync_row(self.flow.log, 'joined')
                perflog.record('join', 'claim_slot', (time.monotonic() - began) * 1000.0,
                               mode='master', attempts=attempt, pending=True)
                return {'ticket': ticket, 'slot': slot, 'files': {}, 'late': (joined or {}).get('late') is True,
                        'vlan': vlan_of(joined), 'session_pending': True,
                        'manifest': joined.get('manifest') if isinstance(joined.get('manifest'), dict) else None}
            whole = all(isinstance(files.get(name), dict) for name in netkit.SESSION_FILES)
            # Another game with that session is the host's next round from the same save: its X4 fell, or could not save, before
            # there was a newer one (28 Dec: both friends waited ten minutes for an upload that had long arrived, and were out).
            stale = whole and before in ('', game_id) and str(files[netkit.SESSION_SAVE].get('sha256') or '') in old
            if whole and not stale:
                wait_ms = (time.monotonic() - began) * 1000.0
                if attempt > 1:
                    self.flow.log(f'netplay: the host\'s session is uploaded: joined after {int(time.monotonic() - began)} s')
                resync_row(self.flow.log, 'joined')
                perflog.record('join', 'claim_slot', wait_ms, mode='master', attempts=attempt)
                if self.rejoining() is not None and attempt > 1:
                    perflog.record('resync', 'rejoin_wait_ms', wait_ms, stage='upload_wait', mode='master')
                return {'ticket': ticket, 'slot': slot, 'files': files, 'late': (joined or {}).get('late') is True,
                        'vlan': vlan_of(joined), 'manifest': joined.get('manifest')}
            self.leave({'master': master, 'game_id': game_id, 'ticket': ticket})
            waited = time.monotonic() - began
            every = self.join_every(began)
            if attempt == 1 or int(waited) % 30 < every:
                self.flow.log(f'netplay: the host\'s session is not uploaded yet ({int(waited)} s'
                              + (', the game names the session of the round before' if stale else
                                 f', {sum(isinstance(files.get(name), dict) for name in netkit.SESSION_FILES)} of '
                                 f'{len(netkit.SESSION_FILES)} files') + '): waiting for it')
            if waited >= UPLOAD_WAIT_S:
                raise netplay.JobFailed(f'The host\'s game is open, but its save did not arrive within {UPLOAD_WAIT_S // 60} '
                                        'minutes.', 'Press Try again once the host says its game is ready, or ask the host '
                                        'whether its upload failed.')
            there = 0 if stale else sum(isinstance(files.get(name), dict) for name in netkit.SESSION_FILES)
            self.wait_for_upload(began, there, every)

    def kept_slot(self):
        """The round after a join resync (rejoin.next_info): the slot this player played in the host's kept game, else 0."""
        info = getattr(self.config, 'rejoin', None)
        return int(info.get('kept_slot') or 0) if isinstance(info, dict) and info.get('kept') else 0

    def kept_game_id(self):
        """The round after a join resync: the game_id of the host's kept game ('' if unknown or not a kept return)."""
        info = getattr(self.config, 'rejoin', None)
        return str(info.get('kept_game_id') or '') if isinstance(info, dict) and info.get('kept') else ''

    def keep_place(self, game, word=''):
        """True when this PC leaves a game only to come back into it at once, and its place at the server stays its own: a
        quick Resync (rejoin.kept_word: the host's game runs on) of a friend on an open place of a game on the host's own
        relay. The server hears nothing of such a relay and gives a left open place to nobody again: he was refused his own
        place for as long as he asked (28 Dec). Every other place is left and asked for again, as before.
        X4's ended page asks LEAVE by itself seconds before the launcher has the session's result: that LEAVE's word says it."""
        result = (getattr(self.flow, 'session_info', None) or {}).get('result')
        over = result.get('rejoin') if isinstance(result, dict) and result is not self.result_before else None
        from . import rejoin
        key = (str(game['game_id']), game['slot'])
        where = rejoin.parse_where(word) if word else over.get('where') if isinstance(over, dict) else None
        if (not isinstance(where, dict) or not where.get('kept') or (game.get('network') or {}).get('mode') != 'direct'
                or game['slot'] not in (game.get('open') or ()) or not listed_shas(game.get('listed'))):
            PLACES_KEPT.pop(key, None)
            return False
        if key not in PLACES_KEPT:
            self.flow.log(f'netplay: player {game["slot"]} comes back at once: the place at the server is kept')
        PLACES_KEPT[key] = {
            'master': game['master'], 'ticket': game['ticket'], 'files': game['listed'], 'vlan': game.get('vlan_offer')}
        return True

    def place_kept(self, master, game_id):
        """The answer to a join for a place kept (keep_place), or None: the server is asked whether the ticket still holds.
        Its refusal ends that place, and the join is asked for as ever; no answer is the join's own trouble (asks_again)."""
        key = (str(game_id), self.kept_slot())
        held = PLACES_KEPT.get(key)
        if held is None or self.fresh_join():
            return None
        try:
            now = master.lobby(game_id, held['ticket'], wait=0)
        except netplay.master_error_types(self.net) as error:
            if getattr(error, 'status', 0) not in (403, 404):
                raise
            now = {}
        del PLACES_KEPT[key]
        if not isinstance(now, dict) or now.get('state') != 'started' or now.get('slot') != key[1]:
            self.flow.log(f'netplay: the place of player {key[1]} is not kept at the server any more: asked for again')
            return None
        self.flow.log(f'netplay: back on the place of player {key[1]}, kept at the server')
        return {'ticket': held['ticket'], 'slot': key[1], 'files': held['files'], 'late': True, 'vlan': held['vlan']}

    def give_place_up(self, key, held):
        """The player cancelled the way back: the place kept for it is left. Not taken up again for another reason (the
        join failed): it stays for the next try."""
        if self.cancelled.is_set() and PLACES_KEPT.get(key) is held:
            del PLACES_KEPT[key]
            self.leave({'master': held['master'], 'game_id': key[0], 'ticket': held['ticket']})

    def fresh_join(self):
        """True when this join request explicitly asks for a fresh start rather than reclaiming a kept slot."""
        req = getattr(self, 'request', None)
        return bool(getattr(req, 'fresh', False))

    def chosen_start(self):
        """Optional per-joiner gamestart id requested by this join ('' for session default)."""
        req = getattr(self, 'request', None)
        val = str(getattr(req, 'start', '') or '').strip()
        if val and not netplay.START_ID.fullmatch(val):
            raise netplay.JobFailed(f'Invalid gamestart id {val!r}.')
        return val

    def rejoin_game_id(self):
        """The round after a restart after a desync: the id of the game the round before played ('' otherwise)."""
        info = getattr(self.config, 'rejoin', None)
        return str(info.get('game_id') or '') if isinstance(info, dict) else ''

    def old_session(self):
        """The round after a restart after a desync: the SHA-256s of the session save the round before played (rejoin_info's
        save_sha256, and save_listed_sha256: the master's file, a pack when the host packed the save), which this round
        does not take from that round's game again (master_join); () otherwise."""
        info = getattr(self.config, 'rejoin', None)
        found = [str(info.get(key) or '') for key in ('save_sha256', 'save_listed_sha256')] if isinstance(info, dict) else []
        return tuple(sha for sha in found if netkit.HEX64.fullmatch(sha))

    def master_session(self, master, game, files):
        """fetched_session; the newer one when the host makes the session again while this PC fetches it (a player came or went
        before the start: the bytes are then not the listed ones)."""
        while True:
            try:
                return self.fetched_session(master, game, files)
            except (PlaceLost, PlaceTaken):
                raise
            except netplay.JobFailed as failure:
                newer = self.made_again(master, game, files)
                if newer is None:
                    raise
                self.flow.log(f'netplay: the host made the session again while it was fetched here ({" ".join(failure.lines)[:120]}): '
                              'the new one is fetched')
                files = newer
                game.update(files_now=listed_shas(newer), listed=newer,   # (session_remade, keep_place)
                            save_listed=str(newer[netkit.SESSION_SAVE].get('sha256') or ''))

    def made_again(self, master, game, files):
        """The server's list of the session's files once it is another session than `files`; None: it is the same one, or it does
        not get whole in MADE_AGAIN_S."""
        was, until = listed_shas(files), time.monotonic() + MADE_AGAIN_S
        while True:
            try:
                answer = master.lobby(game['game_id'], game['ticket'], wait=0)
            except netplay.master_error_types(self.net):
                return None
            listed = (answer or {}).get('files')
            now = listed_shas(listed)
            if not now or not was or now == was or time.monotonic() > until:
                return None
            if now[netkit.RECIPE] != was[netkit.RECIPE]:   # the recipe goes up last (session_remade)
                return listed
            self.show('preparing', 'The host is making the game again: fetching it once it is there...')
            self.sleep(UPLOAD_EVERY_S)

    def fetched_session(self, master, game, files):
        """The session's files downloaded (or found from an earlier game), checked, and the overlay built here."""
        folder = netkit.joined_folder(self.config.kit, files[netkit.RECIPE]['sha256'], files[netkit.SESSION_SAVE]['sha256'])
        folder.mkdir(parents=True, exist_ok=True)
        errors = netplay.master_error_types(self.net)
        total = sum(int(files[name].get('size') or 0) for name in netkit.SESSION_FILES) or 1
        before = 0
        kept = []   # the files of this game already here from an earlier join of it (the quiet path: said in one line)
        dl_t0 = time.monotonic()
        dl_bytes = 0
        for name in (netkit.RECIPE, netkit.SESSION_JSON, netkit.SESSION_SAVE):
            spec = files[name]
            size = int(spec.get('size') or 0)
            dest = folder / name
            own = packed_save_spec(folder, spec) if name == netkit.SESSION_SAVE else None
            if own is not None:   # the host packed its save for the upload (savepack): unpacked here, the very same bytes
                already = dest.is_file() and netkit.sha256_file(dest) == own['sha256']
                if already:
                    kept.append(name)
                fetched = self.packed_save(master, game, folder, spec, own, byte_progress(self, 'download', before, total, size))
                if not already:
                    dl_bytes += int(fetched) if isinstance(fetched, int) else size
                files = {**files, name: own}
                before += size
                continue
            if dest.is_file() and netkit.sha256_file(dest) == spec.get('sha256'):
                kept.append(name)
            elif not self.have_already(name, spec, dest):
                self.show('preparing', f'Downloading the session from the master server ({total >> 20} MB)...',
                          progress={'what': 'download', 'done': before / total})
                self.fetch_clean(name, dest, lambda: master.download(
                    game['game_id'], game['ticket'], name, dest, spec.get('sha256'), size,
                    progress=byte_progress(self, 'download', before, total, size)), errors)
                dl_bytes += size
            before += size
            if name == netkit.RECIPE:   # fail fast on Workshop/mod mismatches BEFORE downloading a 50-100 MB save
                self._check_recipe_mods_early(dest)
            if name == netkit.SESSION_JSON:   # before the save's download: this player's own place is taken now
                session_json = session_of(dest)
                players = session_json.get('players') if type(session_json.get('players')) is int else 8
                if not self.claim_own_place(game, session_json, players):
                    why = returning_place_refusal(dest, game['slot'], set)
                    self.leave(game)   # the place is free again at once for the player it belongs to
                    raise PlaceTaken(*why)
        perflog.record('join', 'download_session', (time.monotonic() - dl_t0) * 1000.0,
                       bytes=dl_bytes, cache_hit=(dl_bytes == 0), mode='master',
                       delta=bool(game.pop('used_delta', False)))
        if kept:
            self.flow.log(f'netplay: the session files of this game are here already from an earlier join of it '
                          f'({", ".join(kept)}; save SHA-256 {str(files[netkit.SESSION_SAVE].get("sha256") or "")[:16]}, '
                          f'in {folder.name}): reused, no download')
        return self.checked_session(folder, files)

    def place_lost(self, error):
        """True when the server refuses this player's ticket after his line was gone: before his ready it frees a place it
        has not heard of for 18 s. A player the host removed was answered all the time: he is not asked in again."""
        beat = (getattr(self, 'joining', None) or {}).get('heartbeat')
        return getattr(error, 'status', 0) == 403 and beat is not None and beat.overdue() >= PLACE_LOST_S

    def line_broke(self, name, part, gone, why):
        """A download's line broke: True to go on where it stopped (after a pause), False when no byte came for too long."""
        have, now = part.stat().st_size if part.is_file() else 0, time.monotonic()
        if gone.get('have') != have:
            gone.update(have=have, since=now)
            self.flow.log(f'netplay: the download of {name} broke off after {have} bytes ({why}): goes on from there')
        elif now - gone['since'] >= DOWNLOAD_AGAIN_S:
            return False
        self.show('preparing', 'The connection is gone: the download goes on once it is back...')
        self.sleep(DOWNLOAD_PAUSE_S)
        return True

    def fetch_clean(self, name, dest, fetch, errors, source='the master server'):
        """One session file's download (fetch()), started again once from the start when it fails (lobbyfix-3, 12 Dec: a
        file in use on this PC, WinError 32, failed a first join and its partial files stayed): the file and its partial
        copy deleted first. Still failing: the page says plainly which file failed and why. A refusal of the server (a
        4xx: not this player's game any more) is not tried again; its 'slow down' is no refusal. A line that broke costs no
        try: the download goes on from its last byte (line_broke)."""
        dest = Path(dest)
        attempt, gone = 1, {}
        while True:
            self.check()
            try:
                return fetch()
            except (*tuple(errors), OSError) as error:
                if self.place_lost(error):   # what is here stays: the next join goes on with it
                    raise PlaceLost(f'The download of {name} from {source} was refused: {netplay.error_why(error)}') from None
                if getattr(error, 'code', '') == 'unreachable' and self.line_broke(
                        name, dest.with_name(dest.name + '.part'), gone, netplay.error_why(error)):
                    continue
                why = (netplay.error_why(error) if not isinstance(error, OSError) or hasattr(error, 'code')
                       else (error.strerror or str(error)))[:netplay.LINE_MAX_CHARS]
                refused = (400 <= int(getattr(error, 'status', 0) or 0) < 500
                           and not getattr(error, 'slow_down', False))
                for left in (dest, dest.with_name(dest.name + '.part')):
                    try:
                        left.unlink(missing_ok=True)
                    except OSError:
                        pass
                self.flow.log(f'netplay: the download of {name} from {source} failed (try {attempt} of {DOWNLOAD_TRIES}): '
                              f'{type(error).__name__}: {why}' + ('; its partial files deleted' if not refused else ''))
                if refused or attempt == DOWNLOAD_TRIES:
                    on_pc = isinstance(error, OSError) and not hasattr(error, 'code')
                    if getattr(error, 'slow_down', False):   # Job.while_busy has waited its minutes
                        raise netplay.JobFailed(f'The server was too busy for this address: the download of {name} did not begin.',
                                                'Several players behind one internet address asked it at once. Try again.') from None
                    raise netplay.JobFailed(f'The download of {name} from {source} failed' + (' on this PC' if on_pc else '')
                                            + f': {why}',
                                            f'Another program may hold the file (a second copy of {MOD_NAME}, an antivirus): close it, '
                                            'then Try again.' if on_pc else 'Check the connection, then Try again.') from None
                self.show('preparing', f'The download of {name} failed ({why}): starting it again...',
                          progress={'what': 'download', 'done': 0.0})
                attempt += 1

    def prepared_check(self, files, game, again):
        """Before X4 loads a joined game (the owner's order, 11 Dec): this PC's prepared game (the session files and the
        overlay, fresh or kept from an earlier join) against the host's recipe and, when the host sent one, the host's
        fingerprint for this slot; the log says 'prepared games equal: yes' or 'no: <item>'.
        LOG ONLY by default (prepfinger.check_on): one compare, one line, the game loads all the same; nothing in it may
        stop the join. X4MP_PREPARED_CHECK=enforce: a difference deletes the prepared copy, fetches and builds it again
        (again()), compares again; still different: a refusal on the page, never a load."""
        from . import prepfinger
        t_check = time.monotonic()
        if not prepfinger.check_on():
            try:
                why, mine = self.prepared_difference(files, game)
                if mine:
                    game['prepared_mine'] = mine
                self.prepared_files = files
                self.prepared_line(game, why, mine)
                perflog.record('join', 'prepared_check', (time.monotonic() - t_check) * 1000.0,
                               equal=(why is None), enforce=False)
                if why == 'mods':
                    self._refuse_prepared_mods(mine, game.get('prepared'))
                if why == 'dlcs':
                    self._refuse_prepared_dlcs(mine, game.get('prepared'))
                if why is not None:
                    self.flow.log(f'netplay: the prepared-game check only logs: loaded all the same '
                                  f'({prepfinger.SWITCH_ENV}={prepfinger.ENFORCE} would fetch again and refuse)')
            except netplay.JobFailed:
                raise
            except Exception as error:   # log only: the check never stops a join
                perflog.record('join', 'prepared_check', (time.monotonic() - t_check) * 1000.0,
                               ok=False, err=type(error).__name__, enforce=False)
                self.flow.log(f'netplay: prepared games equal: not known (the check failed: {type(error).__name__}: '
                              f'{error}); loaded all the same')
            return files
        for attempt in (1, 2):
            why, mine = self.prepared_difference(files, game)
            if why is None:
                game['prepared_mine'] = mine
                self.prepared_files = files
                self.prepared_line(game, why, mine)
                perflog.record('join', 'prepared_check', (time.monotonic() - t_check) * 1000.0,
                               equal=True, enforce=True, attempts=attempt)
                return files
            self.flow.log(f'netplay: prepared games equal: no: {why}' +
                          (': deleted, fetched and built again' if attempt == 1 else ' (after fetching and building again)'))
            if attempt == 2:
                break
            self.drop_prepared(files, why)
            files = again()
        perflog.record('join', 'prepared_check', (time.monotonic() - t_check) * 1000.0,
                       equal=False, enforce=True, ok=False)
        raise netplay.JobFailed(f'This PC could not prepare the same game as the host: {why}.',
                                'Nothing was loaded. Try again; if it stays, send a problem report.')

    def prepared_line(self, game, why, mine):
        """The joiner's log line of its pre-load check (the host's log says the same per player: netlan.note_prepared)."""
        from . import prepfinger
        said = prepfinger.line(mine) if mine else 'no fingerprint of this PC'
        if why is not None:
            self.flow.log(f'netplay: prepared games equal: no: {why} ({said})')
        elif game.get('prepared'):
            self.flow.log(f'netplay: prepared games equal: yes (this PC against the host\'s), {said}')
        else:
            self.flow.log(f'netplay: prepared game checked against the host\'s recipe ({said}); '
                          'the host sent no fingerprint (an older host, or a master game: compared at the check-in '
                          'in direct mode)')

    def prepared_difference(self, files, game):
        """(the first item that differs, or None; this PC's fingerprint or None)."""
        from . import prepfinger
        recipe_file = Path(files.snapshot).parent / netkit.RECIPE
        try:
            recipe = json.loads(recipe_file.read_text(encoding='utf-8')) if recipe_file.is_file() else files.recipe
            why = prepfinger.self_check(files, recipe)
            mine = prepfinger.of_session(files, self.config.release)
            own_dlcs = None
            active_fn = getattr(self.flow.backend, 'active_dlcs', None)
            if callable(active_fn):
                try:
                    own_dlcs = active_fn(files)
                except TypeError:
                    own_dlcs = active_fn()
                except Exception:   # noqa: BLE001
                    own_dlcs = None
            if not isinstance(own_dlcs, dict):
                inst_fn = getattr(self.flow.backend, 'installed_dlcs', None)
                own_dlcs = inst_fn() if callable(inst_fn) else None
                used = self.session_dlcs(files.snapshot, recipe)[0]
                if isinstance(own_dlcs, dict) and used is not None:   # the others stay out of this session's X4
                    own_dlcs = {name: version for name, version in own_dlcs.items() if name in used}
            if isinstance(own_dlcs, dict):
                mine = prepfinger.with_dlcs(mine, own_dlcs)
        except (OSError, ValueError) as error:
            return f'the prepared files could not be read ({type(error).__name__})', None
        if why is None and game.get('prepared'):
            why = prepfinger.first_difference(mine, game['prepared'], game['slot'])
        return why, mine

    def drop_prepared(self, files, why):
        """The prepared copy deleted: the overlay always, the session save too when it is the save that differs (or
        the release / gate DLL: everything is fetched again)."""
        folder = Path(files.snapshot).parent
        shutil.rmtree(Path(files.overlay), ignore_errors=True)
        if why not in ('overlay', 'config') and not str(why).startswith('slot '):
            for name in netkit.SESSION_FILES:
                (folder / name).unlink(missing_ok=True)

    def compare_at_check_in(self, game, answer):
        """A master game in direct mode: the host's check-in answer carries its fingerprint: compared before the load;
        a difference is logged; with X4MP_PREPARED_CHECK=enforce it is a refusal (this X4 runs the prepared game already:
        no rebuild here)."""
        from . import prepfinger
        theirs = answer.get('prepared') if isinstance(answer, dict) else None
        mine = game.get('prepared_mine')
        if not isinstance(theirs, dict) or not mine:
            self.flow.log('netplay: the host sent no fingerprint at the check-in: its prepared game is not compared')
            return
        why = prepfinger.first_difference(mine, theirs, game['slot'])
        if why is None:
            self.flow.log(f'netplay: prepared games equal: yes (check-in), fingerprint {theirs.get("digest")}')
            return
        self.flow.log(f'netplay: prepared games equal: no: {why} (check-in; host '
                      f'{theirs.get("digest")}, this PC {mine.get("digest")})')
        if why == 'mods':
            self._refuse_prepared_mods(mine, theirs)
        if why == 'dlcs':
            self._refuse_prepared_dlcs(mine, theirs)
        if not prepfinger.check_on():
            self.flow.log('netplay: the prepared-game check only logs: loaded all the same')
        else:
            raise netplay.JobFailed(f'This PC could not prepare the same game as the host: {why}.',
                                    'Nothing was loaded. Join again; if it stays, send a problem report.')

    def _refuse_prepared_mods(self, mine, theirs):
        """Workshop/mod mismatches NEVER fall through in log-only mode: refuse before X4 loads with exact mod names."""
        from . import mods
        problems = mods.compare_records((theirs or {}).get('mods') or [], (mine or {}).get('mods') or [])
        lines = mods.format_lobby_mismatch(problems)
        if not lines:
            lines = ['Workshop mod mismatch: this PC\'s active mods do not match the host\'s game.',
                     'Match the host\'s exact Workshop/mod list, then join again.']
        raise netplay.JobFailed(*lines)

    def _refuse_prepared_dlcs(self, mine, theirs):
        """DLC mismatches NEVER fall through in log-only mode: refuse before X4 loads with exact DLC names."""
        theirs_dlcs = (theirs or {}).get('dlcs')
        mine_dlcs = (mine or {}).get('dlcs')
        if isinstance(theirs_dlcs, dict) and isinstance(mine_dlcs, dict):
            self._compare_dlcs(theirs_dlcs, mine_dlcs)
        raise netplay.JobFailed(
            'DLC mismatch: this PC\'s active DLCs do not match the host\'s game.',
            'Every player needs the same DLCs: match the host\'s DLCs in Steam, then join again.',
        )

    def _check_recipe_mods_early(self, recipe_path):
        """Check play-recipe.json's DLC and mod lists as soon as it is downloaded, BEFORE fetching the large save."""
        try:
            recipe = json.loads(Path(recipe_path).read_text(encoding='utf-8'))
        except (OSError, ValueError):
            return
        if not isinstance(recipe, dict):
            return
        if isinstance(recipe.get('dlcs'), dict):
            self.check_dlcs_manifest(recipe['dlcs'])
        wanted = recipe.get('mods') or []
        if wanted and not netkit.valid_mods(wanted):
            return   # checked_session's validate_recipe reports malformed recipes in full
        self._check_and_activate_mods(wanted)

    def claim_own_place(self, game, session, players):
        """A continued game (names-1): a returning player takes its own slot back by itself when it was given another
        (POST .../slot, first come; its own by this PC's saves, else by its name among the save's names the master
        shows), a new player given a returning player's place moves to a new place. False: a new player on a returning
        player's place and no new place free (it leaves and asks again: PlaceTaken); the waiting page says a returning
        player's own slot taken by someone else (place_plan)."""
        record = own_record_of(self.flow, session)
        if record is None and (session.get('saved_game') or {}).get('id'):   # no save of it here: the save's names
            try:
                answer = game['master'].lobby(game['game_id'], game['ticket'], since=0, wait=0)
            except netplay.master_error_types(self.net) + (TypeError,):
                answer = None
            mine = named_slot((answer or {}).get('slot_names'), self.flow.chat_name())
            if mine:
                record = {'slot': mine, 'how': 'name', 'slots': []}
        game['own_record'] = record
        slots, note = place_plan(session, game['slot'], record, players)
        for slot in slots:
            try:
                answer = game['master'].take_slot(game['game_id'], game['ticket'], slot)
            except netplay.master_error_types(self.net) as error:
                self.flow.log(f'netplay: slot {slot} (this player\'s own in that game) not taken: {netplay.error_why(error)}')
                continue
            if isinstance((answer or {}).get('slot'), int):
                game['slot'] = answer['slot']
                self.flow.log(f'netplay: this player takes slot {game["slot"]} ' + ('back (its own in the saved game)'
                              if record else '(a new place)'))
                return True
        if slots and record is None:
            return False   # a new player on a returning player's place and no new place free: it waits (PlaceTaken)
        if slots and note:
            game['slot_note'] = note[:netplay.LINE_MAX_CHARS]
        return True

    def have_already(self, name, spec, dest):
        """The host's session save is one this PC keeps already (the same SHA-256: a ready-made session both kits
        shipped or kept, a session this PC made or joined before): it is linked or copied from there, no download. True
        when dest is that file now."""
        if name != netkit.SESSION_SAVE:
            return False
        found = netkit.local_save(self.config.kit, spec.get('sha256'))
        if found is None or found.resolve() == dest.resolve():
            return False
        dest.unlink(missing_ok=True)
        try:
            os.link(found, dest)
        except OSError:
            shutil.copyfile(found, dest)
        if netkit.sha256_file(dest) != spec.get('sha256'):
            dest.unlink(missing_ok=True)
            return False
        self.flow.log(f'netplay: the host\'s session save is this PC\'s already ({found.parent.name}): no download')
        self.show('preparing', 'This PC has the host\'s session already: no download.', progress={'what': 'download', 'done': 1.0})
        return True

    DELTA_FALLBACK_WAIT_S = 90
    NEED_FULL_PREFIX = 'need_full:'

    def _request_full_save_fallback(self, master, game, folder, delta_spec, own, base_sha, progress):
        """Ask the host (via master step) to replace the delta upload with the full save, then poll lobby until
        session-save.xml.gz changes and download + unpack the full save."""
        from . import savepack
        errors = netplay.master_error_types(self.net)
        reason = f'{self.NEED_FULL_PREFIX}{str(base_sha or "")[:12]}'
        self.flow.log(f'netplay: this PC lacks the previous round\'s base save ({str(base_sha or "")[:12]}): '
                      'asking the host for the full session save')
        self.show('preparing', 'Requesting full saved game from host...', progress={'what': 'download', 'done': 0.0})
        try:
            master.step(game['game_id'], game['ticket'], {'what': 'download', 'why': reason})
        except errors as error:
            self.flow.log(f'netplay: could not send full-save request step: {netplay.error_why(error)}')
        if callable(getattr(self, 'tell_step', None)):
            try:
                self.tell_step('download', why=reason)
            except Exception:   # noqa: BLE001
                pass
        delta_sha = str(delta_spec.get('sha256') or '')
        deadline = time.monotonic() + self.DELTA_FALLBACK_WAIT_S
        stamp = 0
        full_spec = None
        while time.monotonic() < deadline:
            self.check()
            try:
                answer = master.lobby(game['game_id'], game['ticket'], since=stamp, wait=5)
            except errors as error:
                raise netplay.JobFailed('Lost connection while waiting for the host\'s full saved game:',
                                        netplay.error_why(error)) from None
            if isinstance(answer, dict):
                stamp = int(answer.get('stamp') or stamp)
                if answer.get('state') == 'ended':
                    raise netplay.JobFailed('The host ended the game before sending the full saved game.')
                listed = (answer.get('files') or {}).get(netkit.SESSION_SAVE)
                if isinstance(listed, dict) and listed.get('sha256') and listed['sha256'] != delta_sha:
                    full_spec = listed
                    break
            self.sleep(0.2)
        if full_spec is None:
            raise netplay.JobFailed('The host did not upload the full saved game in time for delta fallback.',
                                    'Try joining again.')
        dest = Path(folder) / netkit.SESSION_SAVE
        full_pack = Path(folder) / (netkit.SESSION_SAVE + '.pack')
        full_size = int(full_spec.get('size') or 0)
        self.show('preparing', f'Downloading the full session from the master server ({full_size >> 20} MB)...',
                  progress={'what': 'download', 'done': 0.0})
        self.fetch_clean(netkit.SESSION_SAVE, full_pack, lambda: master.download(
            game['game_id'], game['ticket'], netkit.SESSION_SAVE, full_pack, full_spec.get('sha256'), full_size,
            progress=progress), errors)
        if not savepack.is_pack(full_pack):
            os.replace(full_pack, dest)
            own['size'] = dest.stat().st_size
            return full_size
        self.show('preparing', 'Unpacking the saved game...', progress={'what': 'unpack', 'done': 0.0})
        began = time.monotonic()
        try:
            savepack.unpack(full_pack, dest, expect_sha=own['sha256'], progress=lambda done: self.progress('unpack', done),
                            check=self.check, allow_other_zlib=True)
        except savepack.PackError as error:
            raise netplay.JobFailed('The host\'s saved game could not be unpacked here:',
                                    str(error)[:netplay.LINE_MAX_CHARS]) from None
        full_pack.unlink(missing_ok=True)
        own['size'] = dest.stat().st_size
        got_sha = netkit.sha256_file(dest)
        if got_sha != own['sha256']:
            own['repacked_sha256'] = got_sha
        self.flow.log(f'netplay: fell back to full session save ({full_size} bytes): unpacked to {own["size"]} bytes '
                      f'in {time.monotonic() - began:.1f} s')
        return full_size

    def packed_save(self, master, game, folder, spec, own, progress):
        """The session save the host uploaded packed (spec: the pack the master lists; own: the save's SHA-256 the recipe
        names): this PC's copy when it has one, else the pack (or resync delta-pack) downloaded and unpacked to
        session-save.xml.gz, checked against own. A download that is no pack is put in place as it is (the session checks
        refuse it in their words). Returns total bytes downloaded."""
        from . import savepack
        dest = Path(folder) / netkit.SESSION_SAVE
        if (dest.is_file() and netkit.sha256_file(dest) == own['sha256']) or self.have_already(netkit.SESSION_SAVE, own, dest):
            return 0
        pack = Path(folder) / (netkit.SESSION_SAVE + '.pack')
        size = int(spec.get('size') or 0)
        self.show('preparing', f'Downloading the session from the master server ({size >> 20} MB packed)...',
                  progress={'what': 'download', 'done': 0.0})
        self.fetch_clean(netkit.SESSION_SAVE, pack, lambda: master.download(
            game['game_id'], game['ticket'], netkit.SESSION_SAVE, pack, spec.get('sha256'), size, progress=progress),
            netplay.master_error_types(self.net))
        if not savepack.is_pack(pack):
            os.replace(pack, dest)
            return size
        header = None
        try:
            header = savepack.peek_header(pack)
        except savepack.PackError:
            header = None
        if isinstance(header, dict) and header.get('format') == savepack.DELTA_FORMAT:
            base_sha = header.get('base_sha256', '')
            base_path = netkit.local_save_for_delta(self.config.kit, base_sha)
            if base_path is not None:
                self.show('preparing', joinwords.of('Applying resync save delta...'), progress={'what': 'unpack', 'done': 0.0})
                began = time.monotonic()
                try:
                    savepack.unpack_delta(pack, base_path, dest, expect_sha=own['sha256'],
                                          progress=lambda done: self.progress('unpack', done),
                                          check=self.check, allow_other_zlib=True)
                    pack.unlink(missing_ok=True)
                    own['size'] = dest.stat().st_size
                    got_sha = netkit.sha256_file(dest)
                    game['used_delta'] = True
                    if got_sha != own['sha256']:
                        own['repacked_sha256'] = got_sha
                        self.flow.log(f'netplay: the host\'s session save came as a resync delta ({size} bytes): '
                                      f'reconstructed to {own["size"]} bytes in {time.monotonic() - began:.1f} s '
                                      'with local zlib (XML verified identical to host\'s)')
                    else:
                        self.flow.log(f'netplay: the host\'s session save came as a resync delta ({size} bytes): '
                                      f'reconstructed to {own["size"]} bytes in {time.monotonic() - began:.1f} s, '
                                      'its SHA-256 the session\'s')
                    return size
                except savepack.DeltaBaseError as error:
                    self.flow.log(f'netplay: local base save did not match resync delta ({error}): requesting full save')
                except savepack.PackError as error:
                    raise netplay.JobFailed('The host\'s resync delta save could not be unpacked here:',
                                            str(error)[:netplay.LINE_MAX_CHARS]) from None
            pack.unlink(missing_ok=True)
            extra = self._request_full_save_fallback(master, game, folder, spec, own, base_sha, progress)
            return size + extra
        self.show('preparing', 'Unpacking the saved game...', progress={'what': 'unpack', 'done': 0.0})
        began = time.monotonic()
        try:
            savepack.unpack(pack, dest, expect_sha=own['sha256'], progress=lambda done: self.progress('unpack', done),
                            check=self.check, allow_other_zlib=True)
        except savepack.PackError as error:
            raise netplay.JobFailed('The host\'s saved game could not be unpacked here:',
                                    str(error)[:netplay.LINE_MAX_CHARS]) from None
        pack.unlink(missing_ok=True)
        own['size'] = dest.stat().st_size
        got_sha = netkit.sha256_file(dest)
        if got_sha != own['sha256']:
            own['repacked_sha256'] = got_sha
            self.flow.log(f'netplay: the host\'s session save came packed ({size} bytes): unpacked to {own["size"]} bytes '
                          f'in {time.monotonic() - began:.1f} s with local zlib (XML verified identical to host\'s)')
        else:
            self.flow.log(f'netplay: the host\'s session save came packed ({size} bytes): unpacked to {own["size"]} bytes '
                          f'in {time.monotonic() - began:.1f} s, its SHA-256 the session\'s')
        return size

    def checked_session(self, folder, expected):
        with perflog.span('join', 'overlay_prepare'):
            recipe = netkit.check_session_files(folder, netkit.sha256_file(self.config.kit.gate_dll), expected,
                                                kit=self.config.kit)
            hostswitches.take(recipe.get('switches'), self.flow.log)   # before this PC's X4 starts or loads
            self.check_dlcs(Path(folder) / netkit.SESSION_SAVE, recipe=recipe)
            self.check_mods(recipe, Path(folder) / netkit.SESSION_SAVE)
            if ((expected or {}).get(netkit.SESSION_SAVE) or {}).get('repacked_sha256'):
                from . import prepfinger
                prepfinger.note_same_save(Path(folder) / netkit.SESSION_SAVE, recipe['snapshot_sha'])
            self.show('preparing', 'Building the overlay for this game, here, with this PC\'s own release...',
                      progress={'what': 'overlay', 'done': 0.0})
            return netkit.joined_session(self.config.kit, folder, recipe, progress=lambda done: self.progress('overlay', done),
                                         log=self.flow.log)

    @staticmethod
    def session_dlcs(save, recipe):
        """({DLC id: version} the host's world runs, or None when unknown; True when its save and its recipe name the same
        ones, or only one of them names any): the union of the save's <patches> header and the recipe's live 'dlcs'."""
        save_used = x4game.save_dlcs(save)
        recipe_used = recipe.get('dlcs') if isinstance(recipe, dict) and isinstance(recipe.get('dlcs'), dict) else None
        if save_used is None and recipe_used is None:
            return None, True
        return ({**(save_used or {}), **(recipe_used or {})},
                save_used is None or recipe_used is None or set(save_used) == set(recipe_used))

    def check_dlcs(self, save, recipe=None):
        """The host's world and this PC's X4 run the same official DLCs (docs/NETPLAY.md "Same DLCs"), else the join stops
        here, before X4 starts: a world loaded with a DLC more or less is another world from its first tick. Enforces
        the union of the save's <patches> header and play-recipe.json's live 'dlcs' set so extra DLCs loaded on the host
        during CONTINUE are never missed; nothing is checked when either side is unknown. A DLC only this PC has is left out
        of its X4 for the session (netlobby.LobbyGame.leave_out goes by the save), so it stops the join only where the
        host's X4 runs more than its save names."""
        installed = self.flow.backend.installed_dlcs()
        if installed is None:
            self.flow.log('netplay: DLC check skipped: this PC\'s X4 installation not found')
            return
        used, agreed = self.session_dlcs(save, recipe)
        if used is None:
            self.flow.log('netplay: DLC check skipped: the session save names no DLCs')
            return
        self._compare_dlcs(used, installed, leaves_out=agreed)

    def check_dlcs_manifest(self, used):
        """Fail-fast DLC check against a lobby-first manifest (< 1 s, before any session download)."""
        if not isinstance(used, dict):
            return
        installed = self.flow.backend.installed_dlcs()
        if installed is None:
            self.flow.log('netplay: manifest DLC check skipped: this PC\'s X4 installation not found')
            return
        self._compare_dlcs(used, installed, leaves_out=True)

    def x4_runs_them(self, missing=()):
        """The DLCs of the host's game are in this PC's X4 too, by X4's own word (netplay.Backend.not_loaded_dlcs): it may come
        after the check of the folders, while this player waits for the Start. 29 Dec: seven folders, X4 ran with five of them,
        the check saw seven, and X4 refused the save in the load. missing: what the check of the folders lacks beside them."""
        from . import nethost
        lacks = set(nethost.not_loaded_here(self.flow.backend)) & set(getattr(self, 'dlcs_used', ()))
        if lacks:
            lacks = sorted(lacks | set(missing))
            self.why_there = dlcs.there(lacks)
            raise netplay.JobFailed(*dlcs.lacks_lines(lacks))

    def _compare_dlcs(self, used, installed, leaves_out=False):
        self.flow.log('netplay: DLC check: the host\'s game %s, this PC %s' % (
            ','.join(sorted(used)) or '-', ','.join(sorted(installed)) or '-'))
        missing, extra, other = x4game.dlc_mismatch(used, installed)
        self.dlcs_used = tuple(used)   # looked at again when X4 says what it runs with (x4_runs_them)
        self.x4_runs_them(missing)
        if missing and set(missing) & x4game.NOT_IN_VIEWS:   # installed, switched off here (X4LS_DLC_OFF)
            raise netplay.JobFailed(f'The host\'s game uses DLC this PC switches off: {x4game.dlc_names(missing)}.',
                                    f'Every player needs the same DLCs: take them out of {x4game.DLC_OFF_ENV}, then join again.')
        if missing:
            self.why_there = dlcs.there(missing)
            raise netplay.JobFailed(f'The host\'s game uses DLC this PC does not have: {x4game.dlc_names(missing)}.',
                                    'Every player needs the same DLCs: install them in Steam, then join again. Or the host '
                                    'starts a new game with them off: Host, DLC packs.')
        if extra and leaves_out:
            self.flow.log(f'netplay: the host\'s game runs without {x4game.dlc_names(extra)}: this PC\'s X4 leaves them out for it')
        elif extra:
            raise netplay.JobFailed(f'This PC has DLC the host\'s game does not use: {x4game.dlc_names(extra)}.',
                                    'Every player needs the same DLCs: turn them off for X4 in Steam (Properties, DLC), '
                                    'or the host starts a new game with them.')
        if other:
            raise netplay.JobFailed(f'Another version of {x4game.dlc_names(other)} than the host\'s.',
                                    'Every player needs the same DLC versions: let Steam update X4, then join again.')

    def check_mods(self, recipe, save):
        """The host's game runs the mods its recipe names (mods.py, docs/MODS.md): this PC runs exactly those, the same
        files (content hash), or the join stops here, before X4 starts, with a line per mod that names it and where to get
        it. A game without mods: every mod of this PC stays off (mods.activate([]): the views link none)."""
        from . import mods
        wanted = recipe.get('mods') or []
        why = mods.save_refusal(x4game.save_head(save), wanted)
        if why:
            raise netplay.JobFailed('The host\'s game cannot be joined:', why)
        self._check_and_activate_mods(wanted)

    def check_mods_manifest(self, wanted):
        """Fail-fast mod check against a lobby-first manifest (< 1 s, before any session download)."""
        if wanted is None:
            return
        if not netkit.valid_mods(wanted):
            raise netplay.JobFailed('The host\'s lobby manifest names an invalid mod list.')
        self._check_and_activate_mods(wanted)

    def _check_and_activate_mods(self, wanted):
        from . import dlcs, mods, modyes
        mods.game_begins()
        dlcs.activate(())   # what this PC turned off for its own next new game has no part in the host's game
        if not wanted:
            mods.activate([])
            self.flow.log('netplay: the host\'s game uses no mods: this PC\'s mods stay off for it (its view links none)')
            return
        self.flow.log('netplay: the host\'s game uses the mods ' + ', '.join(f"{m['folder']}={m['version']}" for m in wanted))
        local = getattr(self.flow.backend, 'installed_mods', lambda: None)()
        if local is None:
            raise netplay.JobFailed('The host\'s game uses mods: ' + ', '.join(mods.label(m) for m in wanted) + '.',
                                    'This PC\'s X4 folder was not found, so its mods cannot be checked.')
        self.show('preparing', 'Checking this PC\'s copies of the game\'s mods...', progress={'what': 'mods', 'done': 0.0})
        cache = mods.default_cache()

        def compared():
            try:   # X4's stubs of Workshop items (an unsubscribed dependency, a failed install): the line says which
                stubs = mods.workshop_stubs(getattr(self.flow.backend, 'x4_install', lambda: None)())
            except (OSError, ValueError, SystemExit):
                stubs = {}
            found = mods.compare(wanted, local, cache, stubs=stubs)
            cache.save()
            return found
        problems, entries = compared()
        seen, key = getattr(self, 'mods_seen', None), mods_key(wanted)   # the list the player accepted in this join
        unsaid = modyes.changed(wanted, problems, local, modyes.book(self.flow.log))
        if problems and seen != key or seen not in (None, key) or unsaid:
            if self.mods_accepted(wanted, problems, local, seen not in (None, key), unsaid):
                raise ModsHere()
            if unsaid and not problems:
                raise netplay.JobFailed(f"The mod {mods.label(unsaid[0])} has changed since you said yes to it, and it has program code.")
        if problems:
            for problem in problems:
                self.flow.log(f"netplay: mod {problem['mod']['folder']}: {problem['kind']}")
            if callable(getattr(self.flow, 'mods_missing', None)):
                self.flow.mods_missing(problems)   # what the page says of them
            raise netplay.JobFailed(problems[0]['line'], *[p['line'] for p in problems[1:]][:3])
        mods.activate(entries, borrowed=True)
        if mods.unread_line():
            self.flow.log('netplay: ' + mods.unread_line())
        apart = mods.unread_apart(wanted)
        if apart:
            mods.activate([])
            self.flow.log('netplay: the PCs do not read the same mod scripts: ' + ', '.join(
                f"{mod['folder']}: here {mine or 'all'}, at the host {theirs or 'all'}" for mod, mine, theirs in apart))
            self.why_there = mods.unread_there(apart)
            raise netplay.JobFailed(*mods.unread_lines(apart, getattr(self, 'player_no', 0)))
        self.flow.log('netplay: this PC runs the game\'s mods: ' + ', '.join(f"{e['folder']} ({e['path']})" for e in entries))
        if hasattr(self.flow, 'refresh_host_starts'):
            self.flow.refresh_host_starts()

    def mods_accepted(self, wanted, problems, local, changed=False, unsaid=()):
        """The game's mods are not all here (or the host changed the list behind a press: changed): the page shows the host's
        list and the join waits, its place kept (the heartbeat and the LAN's line stay), for one press, "Accept and join"
        (GETMODS). Then Steam subscribes, X4 fetches, and this is True: the join goes on from the look-up (ModsHere), for the
        host may have changed the list or started meanwhile. False: a press could not do it (the list is shown, and the join ends
        with its lines as before). The press counts for the list that was shown: another one by then is shown first. Cancel
        ends it at every moment. Nobody waits longer for this player than for any other who is not ready: one who is put out
        while X4 fetches comes in behind the look-up, as a late friend does. The host reads what goes on beside the name: the
        step 'lookup' with the reason MODS_READS or MODS_COMES, which every lobby server takes. unsaid (modyes.changed): mods
        that are here and changed since the player's yes: the list is asked about once more."""
        from . import modyes, workshop
        game = getattr(self, 'joining', None) or {}
        marked = modyes.marks(wanted, problems, local)
        question = getattr(self.flow, 'mods_question', lambda *_args, **_more: None)(wanted, problems, local, changed=changed, unsaid=unsaid, marked=marked)
        if not isinstance(question, dict):
            return False
        page, items = dict(question['ask'], key=ask_key(wanted)), question['items']
        self.flow.state.stick(mods_ask=page)
        if not page['accept']:
            return False
        self.flow.log('netplay: the join waits for the player\'s word on the game\'s mods: ' + ', '.join(
            f"{row['name']} {row['state']}" for row in page['rows']))
        line, watch = getattr(self, 'lan_line', None), None
        if game.get('ticket') and game.get('master') is not None:
            watch = netplay.LobbyWatch(game['master'], game['game_id'], game['ticket'],
                                       netplay.master_error_types(self.net), self.flow.log)

        def still_in():
            self.check()
            if watch is not None and watch.removed():
                raise netplay.JobFailed('The host removed you from this game.')
            if watch is not None and watch.gone():
                raise netplay.JobFailed('The game is gone: the host left or cancelled it.')
            if line is not None:
                line.ready = line.poll() + line.ready   # what the host says meanwhile is for the lobby behind this
                if line.closed:
                    raise netplay.JobFailed('The host closed the game, or removed you from it.')

        over = threading.Event()

        def beside():   # the host's page while Steam and X4 work
            began = time.monotonic()
            while True:
                self.moved()
                self.tell_step('lookup', min(0.99, (time.monotonic() - began) / workshop.INSTALL_WAIT_S), why=netplay.MODS_COMES)
                if over.wait(MODS_TELL_S):
                    return

        def say(text):
            self.show('preparing', 'The game\'s mods come...', text[:netplay.LINE_MAX_CHARS], progress={'what': 'mods', 'done': 0.5})
        try:
            self.no_old_press()
            self.mods_asked = True
            self.show('preparing', 'The host changed the game\'s mods.' if changed else 'This game uses mods that are not ready on this PC.'
                      if problems else 'A mod of this game has changed since you said yes to it.',
                      'Accept them and you join by yourself; Cancel leaves the game.', progress={'what': 'mods', 'done': 0.0})
            while True:
                still_in()
                self.tell_step('lookup', why=netplay.MODS_READS)
                command = self.command(MODS_LOOK_S)
                self.moved()
                if command is not None and command.kind == 'LEAVE':
                    raise netplay.Cancelled()
                if command is not None and command.kind == 'GETMODS':
                    if command.text == page['key']:
                        break
                    self.flow.log('netplay: a press for another list of mods than the one shown: thrown away')
            self.mods_asked = False
            now = ((watch.latest() if watch is not None else None) or {}).get('manifest')
            if isinstance(now, dict) and isinstance(now.get('mods'), list) and mods_key(now['mods']) != mods_key(wanted):
                self.flow.log('netplay: the host changed the game\'s mods before the press: nothing is fetched, the new list is shown')
                raise ModsHere()
            book = modyes.book(self.flow.log)
            book.give(wanted, marked)
            self.flow.log('netplay: the player accepted the game\'s mods: ' + (', '.join(workshop.names(items)) or 'all are here'))
            self.mods_seen = mods_key(wanted)
            if items:
                book.coming([problem['mod'] for problem in problems])
                self.flow.state.stick(mods_ask=dict(page, busy=True))
                say('Steam subscribes you to them.')
                threading.Thread(target=beside, name='netjoin-mods', daemon=True).start()
                try:
                    self.flow.fetch_mods(question['install'], items, say, self.cancelled)
                except workshop.WorkshopError as error:
                    self.check()   # cancelled: that is the word, not what the fetch said of it
                    self.flow.mods_left(items, error.items)
                    raise netplay.JobFailed(str(error)) from None
                self.check()
            self.show('preparing', 'The game\'s mods are here: joining...', progress={'what': 'mods', 'done': 1.0})
            return True
        finally:
            self.mods_asked = False
            over.set()
            if watch is not None:
                watch.stop()
            self.flow.state.stick(mods_ask=None)

    def no_old_press(self):
        """A question begins: a press that still lies there (the second of a double click) was for the one before."""
        kept = []
        while True:
            try:
                kept.append(self.commands.get_nowait())
            except queue.Empty:
                break
        for command in kept:
            if command.kind != 'GETMODS':
                self.commands.put(command)

    def after_mods(self):
        """ModsHere: nothing of this PC speaks any more to the game it joined before the fetch; its look-up comes again. The server
        gives this launcher its place back (launcher_id), the LAN's host the first free one, which it was."""
        self.flow.log('netplay: the game is looked up again, with its mods as the host has them now')
        line, self.lan_line = getattr(self, 'lan_line', None), None
        if line is not None:
            line.sock.close()
        if getattr(self, 'joining', None) is not None:
            self.let_go()

    def install(self, files):
        """X4 with the session, then its Multiplayer page: this player is ready only once the page is up (or the wait
        for it is over: the ready then says page false, and the load keeps the long wait; netplay.LOAD_LEAD_S)."""
        self.wanted()   # cancelled during the download or the overlay's build: X4 stays as it is (lobbyfix-1)
        self.show('preparing', 'X4 starts with the session (about a minute)...', progress={'what': 'session', 'done': 0.0})
        self.flow.backend.install_session(files, lambda done: self.progress('session', done), check=self.wanted)
        self.check()
        self.show('preparing', 'X4 starts with the session: waiting for its Multiplayer page...',
                  progress={'what': 'session', 'done': 1.0})
        self.page = self.page_up(netplay.PAGE_UP_WAIT_S)
        self.check()
        self.x4_runs_them()

    def own_card(self):
        """The custom start card this player brings (customstarts.my_card), or None; a card that cannot be made is
        named in the log and the player plays the host's start."""
        try:
            card = customstarts.my_card()
        except (customstarts.CardError, OSError, ValueError) as error:
            self.flow.log(f'netjoin: custom start not sent: {error}')
            return None
        if card is not None:
            self.flow.log(f'netjoin: custom start {card["name"]!r} sent with the ready (sha256 {card["sha256"][:12]})')
            self.card_sent = card['sha256']
        return card

    def send_pick(self, game):
        """The start this player brings changed while it waits in the lobby (the page's "Your custom start", a game start
        pick or a card): said ready again with it, so the host's Start makes the game with it. The master refuses a change
        once the host has started (409 'state'): the page then says what this player plays."""
        if not getattr(self, 'ready_sent', False):
            return   # not ready yet: it goes with the ready
        try:
            card = customstarts.my_card()
        except (customstarts.CardError, OSError, ValueError) as error:
            self.flow.log(f'netjoin: custom start not sent: {error}')
            card = None
        try:
            game['master'].ready(game['game_id'], game['ticket'], page=bool(getattr(self, 'page', False)),
                                 card=card if card is not None else masterclient.NO_CARD)
        except netplay.master_error_types(self.net) as error:
            if getattr(error, 'code', '') == 'state' or getattr(error, 'status', 0) == 409:
                game['card_note'] = late_pick_note(getattr(self, 'start_sent', None))
                self.flow.log('netjoin: ' + game['card_note'])
                return
            raise netplay.JobFailed('The master server did not take this player\'s start:', netplay.error_why(error)) from None
        self.start_sent = card['name'] if card is not None else None
        self.flow.log('netjoin: the start this player brings is now ' + (repr(card['name']) if card else "the host's"))

    def lobby_cards_notice(self, answer):
        """A card was sent but the master's lobby answer lacks 'cards' (an older master): the plain notice, once."""
        if getattr(self, 'card_sent', None) and not answer.get('cards') and not getattr(self, 'card_notice', False):
            self.card_notice = True
            self.flow.log('netjoin: ' + customstarts.OLD_MASTER_NOTICE)
            return customstarts.OLD_MASTER_NOTICE
        return None

    def session_remade(self, game, answer):
        """The host uploaded the session for a pending lobby-first game (files_now == {}) OR remade the session before
        the start (the players' own custom starts, nethost.card_round): the lobby answer's 'files' differ from what
        this PC fetched. Fetch (or reuse cached save via have_already -> 0 MB!), build overlay, install, and re-ready.
        A player on an open place too, once he has a session: the one he has may be the one in which his own place stood
        open, made before the host saw him come."""
        now = listed_shas(answer.get('files'))
        prev = game.get('files_now') or {}
        # the recipe goes up last (netkit.upload_files' order): a new recipe means the whole session is there
        if not now or game.get('late') and not prev or answer.get('session_pending') is True:
            return False
        if prev and now[netkit.RECIPE] == prev.get(netkit.RECIPE):
            return False
        initial = not prev
        self.beat_every(game, JOIN_BEAT_S)
        if initial:
            self.flow.log('netplay: the host built and uploaded the session: fetching it now, '
                          f'save SHA-256 {now.get(netkit.SESSION_SAVE, "")[:16]}')
            self.show('preparing', 'The host started the game: fetching the session...',
                      progress={'what': 'download', 'done': 0.0})
        else:
            self.flow.log('netplay: the host made the session again (the players\' own custom starts): fetched again, '
                          f'save SHA-256 {now.get(netkit.SESSION_SAVE, "")[:16]}')
            self.show('preparing', 'The host made the game again with the players\' own starts: fetching it again...',
                      progress={'what': 'download', 'done': 0.0})
        game.update(files_now=now, listed=answer['files'], save_listed=now.get(netkit.SESSION_SAVE, ''))   # (master_session: a newer one)
        files = self.master_session(game['master'], game, answer['files'])
        if initial:
            files = self.prepared_check(files, game, lambda: self.master_session(game['master'], game, answer['files']))
        game['session_pending'] = False
        recipe = getattr(files, 'recipe', None)
        if isinstance(recipe, dict):
            game['open'] = tuple(sorted(int(slot) for slot in recipe.get('open') or ()))
        if game.get('late'):
            game['late'] = game['slot'] in (game['open'] if game.get('lobby_open') is None else game['lobby_open'])
        if not game.get('late'):
            self.install(files)
        game['files'] = files
        self.ready(game)
        return True

    def ready(self, game):
        reacher = game.get('reacher')
        if reacher is not None and not reacher.reached():   # one more try first: the host's start then knows (vlan path)
            reacher.try_now()
        try:
            pings = netplay.site_pings(game['master'], self.net, self.flow.log)
            extra = {}
            card = self.own_card()
            if card is not None:   # X4LS_CUSTOM_CARDS: the start this player brings goes with its ready
                extra['card'] = card
            def say_ready(**fields):
                if getattr(self, 'page', False):   # a master since 9 Dec sets the load second soon after the start
                    game['master'].ready(game['game_id'], game['ticket'], pings=pings, page=True, **fields)
                else:
                    game['master'].ready(game['game_id'], game['ticket'], pings=pings, **fields)
            try:
                say_ready(**extra)
            except netplay.master_error_types(self.net) as error:
                if not extra or getattr(error, 'code', '') != 'too_large':
                    raise
                # an older master's body limit (no room made for a card): ready without it, this player plays the
                # host's start (the old-server notice follows from the lobby answer)
                self.flow.log(f'netjoin: the master did not take the custom start ({netplay.error_why(error)}): ready without it')
                say_ready()
        except netplay.master_error_types(self.net) as error:
            failed = PlaceLost if self.place_lost(error) else netplay.JobFailed
            if game.get('room') and failed is not PlaceLost:   # the room's end, or the host's No, just before this PC was ready
                if getattr(error, 'status', 0) == 404:
                    raise RoomOver('The waiting room is closed.') from None
                if getattr(error, 'status', 0) == 403:
                    raise netplay.JobFailed(*(NOT_NOW if game.get('room_of_server') else NOT_LET_IN)) from None
            raise failed('The master server did not take this player as ready:', netplay.error_why(error)) from None
        self.ready_sent = True
        self.start_sent = extra['card']['name'] if extra.get('card') else None
        self.tell_step('ready')

    @staticmethod
    def beat_every(game, seconds):
        """The joiner's beat follows what the master allows: a new session takes the ready back (server.upload), and a joiner
        that is not ready is gone after 3 missed JOIN_BEAT_S. 25 Dec: the beat stayed at the ready's 30 s, X4 had to start
        again for the session (other DLCs, 35 s without a word), and the slot was free after 18. 28 Dec: a friend who had
        waited three minutes for the host's modded game was gone the second it was there: his last word was 22 s old. So
        the usual beat comes back only with the start (wait_for_master_start)."""
        if game.get('heartbeat') is not None:
            game['heartbeat'].every(seconds)

    def wait_for_master_start(self, game, files, hint):
        errors = netplay.master_error_types(self.net)
        watch = netplay.LobbyWatch(game['master'], game['game_id'], game['ticket'], errors, self.flow.log)
        self.on_end(watch.stop)
        game['watch'] = watch
        known, ping = self.flow.master_ping(game['master'])
        if ping is not None:
            game['network']['ping_ms'] = ping
        game['network']['public_ip_known'] = known
        line = netplay.line_beside(game['master'], self.net, self.flow.log)
        while True:
            self.check()
            self.x4_runs_them()
            if not game.get('line_note') and (line() or line.silent()):
                game['line_note'] = LINE_CHANGES if line() else netplay.NO_PACKETS
            if watch.gone() or game.get('room') and watch.over():
                raise (RoomOver if game.get('room') else netplay.JobFailed)('The game is gone: the host left or cancelled it.')
            if watch.removed():
                if game.get('room'):
                    raise netplay.JobFailed(*(NOT_NOW if game.get('room_of_server') else NOT_LET_IN))
                raise netplay.JobFailed('The host removed you from this game.')
            answer = watch.latest()
            start = (answer or {}).get('start')
            if not start and (answer or {}).get('state') == 'ended' and self.rejoining() is not None:
                raise netplay.JobFailed('The game is gone: the host left or cancelled it.')   # not a minute later: join_master
            if answer:
                note = self.lobby_cards_notice(answer)
                if note:
                    game['card_note'] = note
                if not start and self.session_remade(game, answer):
                    files = game['files']
                    continue
            players_max = files.players if files is not None else int(game.get('players_max') or 0)
            players = netplay.player_rows(answer)
            if players:
                game['here'] = [row['slot'] for row in players]
            game['host_slot'] = netplay.host_slot_of(players, game.get('host_slot', 1))
            stamp = (answer or {}).get('stamp')
            fresh = not isinstance(stamp, int) or stamp > game.get('took_stamp', -1)   # an answer from after own Take
            if fresh and isinstance((answer or {}).get('slot'), int) and (not players_max or 1 <= answer['slot'] <= players_max):
                if answer['slot'] != game['slot']:   # not this player's own Take (that sets it at once): the host's Move
                    game['slot_note'] = moved_note(answer['slot'])
                    self.flow.log(f'netplay: the host moved this player to slot {answer["slot"]}')
                game['slot'] = answer['slot']   # this player's slot (it may have taken another one: SLOT)
            self.flow.place_is(game['slot'])
            if start:
                if files is None and answer and listed_shas(answer.get('files')):
                    files = self.master_session(game['master'], game, answer['files'])
                    self.install(files)
                    game['files'], game['listed'] = files, answer['files']
                break
            command = self.command()
            if command is not None and command.kind == 'LEAVE':
                raise netplay.Cancelled()
            if command is not None and command.kind == 'READY':
                self.ready(game)
            if getattr(self, 'repick', False):   # the start this player brings changed on its page while it waits
                self.repick = False
                self.send_pick(game)
            if command is not None and command.kind == 'SLOT':
                self.take_master_slot(game, command.slot)
            ready = sum(1 for row in players if row['ready'])
            last = (late_line(game, self.flow) if game.get('late')
                    else waiting_line(players, players_max - len(game.get('open') or ())))
            mode_val = session_mode(files) if files is not None else str((game.get('manifest') or {}).get('mode') or '') or None
            m_cards = (game.get('manifest') or {}).get('card_rules')
            card_fields = {}
            if isinstance(m_cards, dict):
                card_fields['card_rule'] = ('off' if not m_cards.get('cards')
                                            else 'creative' if m_cards.get('creative') else 'budget')
                if m_cards.get('budget'):
                    card_fields['card_budget'] = int(m_cards['budget'])
            begins, no_start = start_fields(game, self.flow)
            card_fields.update(begins)
            if game.get('room'):
                says = waitroom.host_says(answer)
                game['says'] = says
                again = again_line(says, game['slot'])
                if again:
                    raise netplay.JobFailed(again)
                running = waitroom.by_himself(says, game)
                if running:
                    raise ByHimself(running)
                self.show('waiting', *room_lines(game, players, says), *no_start, code=game['code'] or None, host=False,
                          network=game['network'], players=players, slot=game['slot'],
                          game={'name': game['name'], 'players_max': int(players_max), 'open': [], 'mode': mode_val, **card_fields},
                          **slot_fields(game, netplay.merged_slot_info(netplay.answer_slot_info(answer, players_max), {}, players_max, ()),
                                        False))
                self.sleep(LOOP_S)
                continue
            self.show('waiting', f'Joined {game["name"]} as player {game["slot"]} of {players_max}.',
                      f'{len(players)} of {players_max} players here, {ready} ready.',
                      last, *new_player_lines(game, self.flow), *no_start, code=game['code'] or None, host=False,
                      network=game['network'], players=players, slot=game['slot'],
                      game={'name': game['name'], 'players_max': int(players_max), 'open': list(game.get('open') or ()),
                            'mode': mode_val, **card_fields},
                      **slot_fields(game, with_own_record(netplay.merged_slot_info(
                                        netplay.answer_slot_info(answer, players_max), game.get('new_rows'), players_max,
                                        game.get('open') or ()),
                                        game.get('own_record')),
                                    (answer or {}).get('slot_choice') is True and not game.get('late')))
            self.sleep(LOOP_S)
        self.beat_every(game, netplay.HEARTBEAT_S)   # it starts: nothing takes the ready back any more; the usual beat
        if game.get('reacher') is not None:
            game['reacher'].stop()
        start = netplay.checked_start(start)
        refused = netplay.late_over_old_server(start, bool(game.get('late')))
        if refused:   # before anybody is asked for a save: the others' game does not notice
            self.flow.log('netplay: a drop-in join over a server that does not read this version\'s join package: not tried')
            raise netplay.JobFailed(*refused)
        game['network'] = dict(game['network'], mode=start['mode'])
        netplay.sectors_as_the_relay_can(start, game['network'], self.flow.log)
        if start.get('path'):   # 'vlan': over the host's virtual-LAN address (The connection path)
            game['network']['path'] = start['path']
        resync_row(self.flow.log, 'start_told')
        relay_host = self.relay_address(start, game, hint)
        resync_row(self.flow.log, 'host_reached')
        # direct mode (11 Dec): a drop-in player joins on the host's own relay, its join files from the host's lobby port
        files_port = self.lobby_port(start, game) if game.get('late') and start['mode'] == 'direct' else 0
        self.flow.log(f'netplay: the game starts in {start["mode"]} mode'
                      + (' (virtual LAN)' if start.get('path') == 'vlan' else ' (Cloudflare TURN)' if start.get('path') == 'turn' else '')
                      + f': player {game["slot"]}, relay {relay_host}:'
                      f'{start["port"]}, ' + ('a drop-in join' if game.get('late') else f'load at {start["load_at"]}'))
        self.flow.refusals.at_start()
        # the master's second by this PC's clock (armclock; a drop-in join has no load second)
        shift = 0 if game.get('late') else netplay.master_arm_shift(game, self.config.master_url, start['load_at'],
                                                                    self.flow.log)
        return netplay.SessionStart(slot=game['slot'], clients=files.players, relay_host=relay_host, port=start['port'],
                                    token=start['token'], arm_at=start['load_at'], overlay=files.overlay,
                                    snapshot=files.snapshot, mode=start['mode'], late=bool(game.get('late')),
                                    adaptive=netplay.start_adaptive(start, files.overlay),
                                    window=start.get('window'), host_slot=game.get('host_slot', 1), files_port=files_port,
                                    arm_shift=shift, path=start.get('path') or '',
                                    join_start=self.chosen_start(), join_fresh=self.fresh_join(),
                                    over=game['watch'].over if game.get('late') and game.get('watch') is not None else None,
                                    here=tuple(game.get('here') or ()))

    @staticmethod
    def lobby_port(start, game):
        """The host's TCP lobby port of a direct game (its check-ins; the join files of its own relay's drop-in game)."""
        lan = game['info'].get('lan') if isinstance(game['info'].get('lan'), dict) else {}
        return int(lan.get('tcp_port') or start['port'])

    def take_master_slot(self, game, slot):
        """The page's Take this slot (SLOT|K) before the start: the master moves this player (first come). An older
        master has no such call: the page says so."""
        try:
            answer = game['master'].take_slot(game['game_id'], game['ticket'], slot)
        except netplay.master_error_types(self.net) as error:
            why = netplay.error_why(error)
            older = getattr(error, 'status', 0) == 404 or getattr(error, 'code', '') == 'not_found'   # no such call
            game['slot_note'] = ('This server cannot change slots yet (it needs an update).' if older
                                 else f'Player {slot} could not be taken: {why}'[:netplay.LINE_MAX_CHARS])
            self.flow.log(f'netplay: the master did not move this player to slot {slot}: {why}')
            return
        moved = (answer or {}).get('slot')
        if isinstance(moved, int):
            game['slot'] = moved
            game['slot_note'] = ''
            watch = game.get('watch')   # lobby answers from before this take still name the old slot: not the host's Move
            last = watch.latest() if watch is not None else None
            if isinstance((last or {}).get('stamp'), int):
                game['took_stamp'] = last['stamp']
            self.flow.log(f'netplay: this player takes slot {moved}')

    def relay_address(self, start, game, hint):
        """Relay mode: the master's relay. Direct mode: the host's address that takes this PC's check-in."""
        if start['mode'] != 'direct':
            if not game.get('prepared'):   # the master passes only the fields it knows (a master update carries it)
                self.flow.log('netplay: the host\'s fingerprint did not reach this PC (relay mode): checked against the '
                              'recipe only')
            return netplay.resolve_ipv4(start['host'])
        lan = game['info'].get('lan') if isinstance(game['info'].get('lan'), dict) else {}
        tcp_port = self.lobby_port(start, game)
        candidates = [str(ip) for ip in lan.get('candidates') or [] if netplay.session.IPV4.fullmatch(str(ip))]
        addresses = [(ip, tcp_port) for ip in netplay.order_candidates(candidates, self.net)]
        addresses += [address for address in hint if address not in addresses]
        if start['host']:
            addresses.append((start['host'], tcp_port))
        vlan = game.get('vlan') or {}
        if vlan:   # the host's virtual-LAN addresses: first on that path (the one that took the check-in first of all)
            reacher = game.get('reacher')
            first = [reacher.address] if reacher is not None and reacher.address else []
            ordered = list(dict.fromkeys(first + netplay.order_candidates(vlan['candidates'], self.net)))
            over = [(ip, int(vlan.get('tcp_port') or tcp_port)) for ip in ordered]
            if start.get('path') == 'vlan':
                addresses = over + [address for address in addresses if address not in over]
            else:
                addresses += [address for address in over if address not in addresses]
        self.show('loading', 'The game starts: reaching the host...', network=game['network'])
        began = time.monotonic()
        while True:   # its lobby may be busy a moment (the host's launcher at its start): asked again, Cancel stops
            from . import mods as modtools
            answers, refusals = [], []
            extra_kw = ({'mods_list': modtools.active_record(), 'refusals': refusals}
                        if getattr(netlan.check_in, '_supports_mods', False) else {})
            reached = netlan.check_in(addresses, game['game_id'], game['slot'], log=self.flow.log, answers=answers,
                                      prepared=game.get('prepared_mine'), **extra_kw)
            if reached is None and any('mismatch' in r.lower() or 'workshop' in r.lower() for r in refusals):
                raise netplay.JobFailed('The host refused your join:', refusals[0][:netplay.LINE_MAX_CHARS])
            if reached is not None:   # before the load: the host's prepared game against this PC's (prepfinger)
                try:
                    self.compare_at_check_in(game, answers[-1] if answers else {})
                except netplay.JobFailed:
                    raise
                except Exception as error:   # the check never stops a join by a fault of its own
                    self.flow.log(f'netplay: prepared games equal: not known (the check-in compare failed: '
                                  f'{type(error).__name__}: {error}); loaded all the same')
            if reached is not None or time.monotonic() - began >= CHECK_IN_WAIT_S:
                break
            self.show('loading', 'The game starts: waiting for the host to answer...', network=game['network'])
            self.sleep(HOST_OPEN_EVERY_S)
        if reached is None and start.get('path') == 'vlan':
            raise netplay.JobFailed(*VLAN_UNREACHED)
        if reached is None:
            raise netplay.JobFailed('This PC cannot reach the host directly (its lobby did not answer on any address).',
                                    'Ask the host to check its firewall, or to host again (the master then picks its relay).')
        return netplay.resolve_ipv4(reached)

    def leave(self, game, word=''):
        """word: the host's word the session ended with, when the ended page's own LEAVE brings it. A place kept on it alone is
        looked at again when this job ends: a player who closed X4 instead of coming back leaves it."""
        if game.get('left') and not game.pop('kept_by_word', False):
            return
        game['left'] = True
        if game.get('heartbeat') is not None:
            game['heartbeat'].stop()
        sender = getattr(self, 'step_sender', None)
        if sender is not None:
            sender.stop()
        if 'listed' in game and self.keep_place(game, word):
            game['kept_by_word'] = bool(word)
            return
        if game.get('master') is None:   # a LAN game: nobody to tell, its relay sees that this PC is silent
            return
        step = getattr(self, 'leave_step', None)
        try:
            if step:
                game['master'].leave(game['game_id'], game['ticket'], step=step)
            else:
                game['master'].leave(game['game_id'], game['ticket'])
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: leaving the game at the master failed: {netplay.error_why(error)}')

    def in_session(self, start, game):
        """The session runs: the state keeps the players and the network for the in-session page; LEAVE says so to
        the master (the game's own Leave stops this PC's gate). A common-load player of a drop-in game may be asked
        to save a join (netdropin.JoinSender)."""
        self.wait_until_running(start, code=game.get('code') or None, host=False, network=game.get('network'))
        if (game.get('open') or game.get('joinable')) and start.mode == 'relay' and game.get('watch') is not None:
            self.send_joins(game)
        share = self.load_share(start, game)
        while not self.flow.session_over.is_set():
            if self.cancelled.is_set():
                return
            if not self.flow.session_started.is_set():   # X4 starts again for this round (netlobby.start_over)
                self.wait_until_running(start, code=game.get('code') or None, host=False, network=game.get('network'))
                continue
            command = self.command()
            if command is not None and command.kind == 'LEAVE':
                self.leave(game, command.word)
            game['beat'] = 'session'   # what the heartbeat tells the master from now on
            watch = game.get('watch')
            latest = watch.latest() if watch else None
            self.flow.lobby_news(latest)
            players = netplay.player_rows(latest, game.get('players') or [])
            if not game.get('left'):
                share.tick(players)
            first = (self.flow.left_line() if game.get('left')
                     else f'You are player {start.slot} of {start.clients}' + (', joined while it runs.' if start.late else '.'))
            left = netplay.load_in(netplay.local_arm(start)) if isinstance(start.arm_at, int) and not start.late else 0
            extra = {'load_in': left} if left > 0 else {}   # before the load: the page counts 3, 2, 1 ('session' too)
            if start.late:   # the progress window says what a join into the running game does (progress.LATE_LOADING)
                extra['late'] = True
            if share.host_gone is not None:   # the ended page's words, when X4 is through its load (loadview.Share)
                extra['host_gone'] = share.host_gone
            self.show('session', first, session_line(start), code=game.get('code') or None, host=False,
                      network=game['network'], players=players, slot=start.slot, arm_at=start.arm_at, **extra)
            self.sleep(1.0)

    def load_share(self, start, game):
        """Every player's load (loadview): this player's phase to the master (its step: a master game) and to the host's
        lobby TCP (a LAN game, a master game in direct mode: the host's PC answers every player's phase)."""
        send = None
        sender = getattr(self, 'step_sender', None)
        if game.get('master') is not None and sender is not None:
            send = lambda step: sender.put(step['what'], step.get('done'), None, step.get('why'))   # noqa: E731
        ask = None
        if start.mode == 'lan' and start.token:
            ask = loadview.ask_host([(start.relay_host, int(game.get('tcp_port') or start.port))], start.token, start.slot)
        elif start.mode == 'direct' and game.get('game_id'):
            lan = (game.get('info') or {}).get('lan') if isinstance((game.get('info') or {}).get('lan'), dict) else {}
            ask = loadview.ask_host([(start.relay_host, int(lan.get('tcp_port') or start.port))], game['game_id'], start.slot)
        return loadview.Share(send=send, watch=game.get('watch'), ask=ask, log=self.flow.log, joiner=True)

    def send_joins(self, game):
        folder = self.flow.backend.save_folder()
        if folder is None:
            return
        sender = netdropin.JoinSender(game['master'], game['game_id'], game['ticket'], folder, game['watch'],
                                      netplay.master_error_types(self.net), self.flow.log)
        self.on_end(sender.stop)
        sender.start()

    # ---- a LAN game ----
    def join_lan(self, target):
        while True:
            try:
                return self.join_lan_game(target)
            except ModsHere:
                self.ready_sent = False
                self.after_mods()
            except HostAgain:
                from . import rejoin
                self.flow.log('netplay: the host makes the round once more, without a player who gave up: its lobby is asked again')
                self.ready_sent = False
                if getattr(self, 'followed', None) is not None:
                    self.followed['until'] = time.monotonic() + rejoin.REJOIN_WAIT_S

    def lan_friend(self):
        """The fields of a hello by which the lobby of a running game takes this PC into its waiting room (waitroom.LanRoom). Not
        a player of the game in the first OLD_ROOM_S behind a resync: he may still meet the round before (not_yet)."""
        followed, info = getattr(self, 'followed', None), getattr(self.config, 'rejoin', None)
        if followed is None and isinstance(info, dict) and time.monotonic() - info.setdefault('began', time.monotonic()) < OLD_ROOM_S:
            return {}
        self.friend_id = getattr(self, 'friend_id', None) or secrets.token_hex(16)
        try:   # (own_card has a row in the log; this is asked every few seconds)
            card = customstarts.my_card() if getattr(self, 'lan_checked', False) else None
        except (customstarts.CardError, OSError, ValueError):
            card = None
        return {'friend': self.friend_id, **({'back': True} if followed is None and isinstance(info, dict) else {}),
                **({'room_ready': True} if getattr(self, 'lan_checked', False) else {}),
                **({'card': card} if card is not None else {}),
                **({'waits': True} if self.next_room() else {})}

    def next_room(self):
        """Whether this friend was not ready when the room he stood in closed: he waits for the next one."""
        followed = getattr(self, 'followed', None)
        return bool(followed and followed['saves'] and not followed['ready'])

    def in_lan_room(self, room, over):
        """The answer to a friend who asked at a running game's own lobby, or at the one of the round that is just over: what he
        waits for from now on, and his page."""
        if room.get('away') is True:
            self.followed = None
            raise netplay.JobFailed('The host removed you from this game.')
        if not over and not getattr(self, 'lan_checked', False):
            manifest = room.get('manifest') if isinstance(room.get('manifest'), dict) else {}
            self.check_dlcs_manifest(manifest.get('dlcs'))
            self.check_mods_manifest(manifest.get('mods'))
            self.lan_checked = True
            self.flow.log('netplay: the game runs: this PC waits in its waiting room (its mods and expansions fit)')
        says = waitroom.says_of(room.get('says'))
        slot = room.get('slot') if isinstance(room.get('slot'), int) else 0
        if again_line(says, slot):
            self.followed = None
            raise netplay.JobFailed(again_line(says, slot))
        was, new = getattr(self, 'followed', None), self.next_of({'says': says, 'slot': slot})
        if was is None or not over or (was['ready'], was['saves']) != (new['ready'], new['saves']):
            self.followed = new
        if not over:
            self.show('joining', *room_lines({'name': 'The game', 'slot': slot}, (), says))   # (no address on the page)

    def join_lan_game(self, target):
        began, said = time.monotonic(), set()   # said: the answers the log has
        refused, since = '', 0.0   # why the host refuses this PC, and since when
        while True:
            try:
                joined = self.lan_files(target)
                break
            except InLanRoom:
                self.sleep(waitroom.LAN_KNOCK_S)
                continue
            except netplay.JobFailed as error:
                waiting = self.rejoining()
                if waiting is None:
                    self.not_reloaded()
                    if (isinstance(error, HostRefused) and error.lines[-1] == netlan.LOADS
                            and time.monotonic() - began < PLACE_WAIT_S):
                        self.wait_for_the_players()
                        continue
                    if (isinstance(error, HostRefused) and error.lines[-1] == netlan.MOVES
                            and time.monotonic() - began < PLACE_WAIT_S):
                        self.show('joining', "The host's game is just getting its join code: asking again...", 'Cancel stops it.')
                        self.sleep(MOVES_EVERY_S)
                        continue
                    raise
                if getattr(self, 'joining', None) is not None:   # the game this failed at: its beat and its steps, with a
                    self.let_go()                                # ticket the next join replaces, would go on all game long
                # the round after a restart: the host's continued game is not open to this join yet (its lobby before
                # its code, a refusal): asked again until the wait is over, every RESYNC_EVERY_S in its first
                # RESYNC_FAST_S as look_up does (resync-time-2, 17 Dec: at 5 s the joiner sat ~5 s past the host's open)
                why = error.lines[-1] if isinstance(error, HostRefused) else ''
                if why != refused:
                    refused, since = why, time.monotonic()
                elif why and time.monotonic() - since >= REFUSED_S and not self.next_room():
                    raise netplay.JobFailed('The host\'s game does not let this PC back in:', why,
                                            'The host can press Resync again, or give you the code on their page.') from None
                every = self.poll_every(began, HOST_OPEN_EVERY_S)
                answer = ' '.join(error.lines)[:120]
                if answer not in said:   # each answer once (26 Dec: the same line 80 times)
                    said.add(answer)
                    self.flow.log(f'netplay: the continued game is not open yet ({answer}): asking again')
                if not self.show_following(False, every):
                    self.show('joining', 'The game restarts: waiting for the host to open the continued game...',
                              f'Asking again every {every} s, for at most {int(waiting[1] - time.monotonic())} s more.')
                self.sleep(every)
        if self.rejoining() is not None:
            perflog.record('resync', 'rejoin_wait_ms', (time.monotonic() - began) * 1000.0, stage='lan_open', mode='lan')
        if joined is None:   # the host's game is the master's: joined by its code (refused)
            return
        sock, lines, game, files = joined
        # a drop-in slot of a game on the host's own relay (11 Dec): joined while it runs (hotjoin), X4 not started here
        if files is not None:
            from . import mods as modtools
            game['open'] = tuple(sorted(int(slot) for slot in (getattr(files, 'recipe', None) or {}).get('open') or ()))
            game['late'] = game['slot'] in game['open'] or bool(game.get('running'))
            if not game['late']:
                self.install(files)
            ready = {'ready': True, 'page': bool(getattr(self, 'page', False)), 'mods': modtools.active_record()}   # page: netplay.LOAD_LEAD_S
            card = self.own_card()
            if card is not None:
                ready['card'] = card
            self.ready_sent = True
            if game.get('prepared_mine'):   # the host's log and record say whether the prepared games are equal
                ready['prepared'] = game['prepared_mine']
        else:
            from . import mods as modtools
            ready = {'ready': True, 'page': False, 'mods': modtools.active_record()}
            card = self.own_card()
            if card is not None:
                ready['card'] = card
            self.ready_sent = True
        lobby.send(sock, ready)
        self.tell_step('ready')
        start = self.wait_for_lan_start(lines, game, files)
        files = game.get('files') or files
        sock.close()
        game['tcp_port'] = self.lan_port
        hosted_name = netplay.clean_name((game.get('info') or {}).get('name') or '')
        if hosted_name:
            self.flow.session_info['game_name'] = hosted_name
        self.flow.session_info['rejoin'] = self.rejoin_info(start, game, files)   # a restart after a desync (rejoin.py)
        self.flow.begin_session(start)
        self.in_session(start, game)

    def reach_host(self, addresses, timeout, wait_s=None, every_s=None):
        """The host's lobby: (socket, address, port). While the host's PC refuses the connection (its lobby is not open yet:
        it is still preparing the game) the join waits, asking every HOST_OPEN_EVERY_S, at most HOST_OPEN_WAIT_S (a code with an
        address of somebody's home: HOME_WAIT_S); the page says so and Cancel ends it. Any other failure (nobody answers) ends
        the join at once."""
        every_s = HOST_OPEN_EVERY_S if every_s is None else every_s
        first, began = addresses[0], time.monotonic()
        # (behind a Resync this PC was in the game already: its host is only on the way back)
        at_home = (bool(getattr(self, 'invite_token', '')) and not getattr(self.config, 'rejoin', None)
                   and homecode.home_address(first[0], self.net))
        if wait_s is None:
            wait_s = HOME_WAIT_S if at_home else HOST_OPEN_WAIT_S
        longest = f'{wait_s} s' if wait_s < 60 else f'{wait_s // 60} minutes'
        while True:
            try:
                return netlan.connect_first(addresses, timeout, self.flow.log)
            except netlan.NameNotFound as error:   # a PC's name typed into the join box (report V): no technical line
                self.flow.log(f'netplay: could not reach {first[0]}:{first[1]}: {error}')
                raise netplay.JobFailed(NAME_NOT_FOUND) from None
            except OSError as error:
                refused = 'refused' in str(error) or '10061' in str(error) or '[Errno 111]' in str(error)
                waited = time.monotonic() - began
                if not refused or waited >= wait_s:
                    self.flow.log(f'netplay: could not reach {first[0]}:{first[1]}: {error}'
                                  + (' (the code names an address of one home only)' if at_home else ''))
                    if at_home:
                        raise netplay.JobFailed(*HOME_CODE) from None
                    why = (f'The host\'s game did not open within {wait_s // 60} minutes.' if refused else 'Could not reach the host.')
                    raise netplay.JobFailed(why, str(error)[:netplay.LINE_MAX_CHARS]) from None
                if waited == 0 or int(waited) % 30 < every_s:
                    self.flow.log(f'netplay: the host\'s lobby is not open yet ({int(waited)} s): waiting for it')
                self.show('joining', HOME_CODE_WAITS if at_home else
                          'Waiting for the host: its game is not open yet (it may still be preparing it).',
                          f'Asking again every {every_s} s, for at most {longest}. Cancel stops waiting.')
                self.sleep(every_s)

    def lan_files(self, target):
        """Admitted at the host's lobby (a slot; the connection closes when the job ends, which frees it) and the session
        here: (socket, its lines, game, files), or None when the host's game is the master's and was joined by its code."""
        self.invite_token = target.token   # an invite code's; a public game's host sends its own
        first = target.addresses[0]
        # no address on the page's lines (a video or stream shows them; the log keeps it): 0.25.1 showed the host's
        self.show('joining', 'Joining the host\'s game...')
        timeout = ONE_ADDRESS_TIMEOUT_S if len(target.addresses) == 1 else netlan.CONNECT_TIMEOUT_S
        t_claim = time.monotonic()
        sock, address, tcp_port = self.reach_host(target.addresses, timeout)
        self.lan_port = tcp_port
        self.on_end(sock.close)
        self.on_end(lambda: self.lan_leaving(sock))
        hello = {'join': 1, 'release': self.config.release, 'kit': self.config.kit.kit_id, 'x4': x4game.local_build()}
        ended = getattr(self.config, 'rejoin', None) or {}   # behind a resync: the ended round's, should the host be on the LAN now
        hello['token'] = target.token or str(ended.get('token') or '') or None
        key = self.flow.name_key()
        if key:   # a continued game's host gives this player its saved slot (netlan.GameHost.admit)
            hello['name_key'] = key
        name = netplay.clean_name(self.flow.chat_name())
        if name:   # shown in every player's lobby (9 Dec; an older host ignores it)
            hello['name'] = name
        picked = self.chosen_start()
        if picked:
            hello['start'] = picked
        if self.fresh_join():
            hello['fresh'] = True
        hello.update(self.lan_friend())
        try:
            lines, answer = netlan.ask(sock, hello, ANSWER_WAIT_S)
        except OSError as error:
            sock.close()
            raise netplay.JobFailed('The host did not answer.', str(error)) from None
        if not isinstance(answer, dict):
            sock.close()   # left open it took this player's own place as soon as the host answered, and the next try was one too many
            raise netplay.JobFailed('The host did not answer.')
        if not answer.get('ok'):
            over = bool(answer.get('over'))
            if isinstance(answer.get('room'), dict) and (not over or getattr(self, 'followed', None) is not None):
                self.in_lan_room(answer['room'], over)
                if not over:
                    sock.close()
                    raise InLanRoom()
            self.refused(answer, sock, address, tcp_port)
            return None
        perflog.record('join', 'claim_slot', (time.monotonic() - t_claim) * 1000.0, mode='lan')
        game = self.admitted(answer, address)
        self.step_sender = netplay.StepSender(lambda step: lobby.send(sock, {'step': step}), (OSError,), self.flow.log,
                                              inline=True)
        self.lan_line = lines   # the place is this line's (mods_accepted)
        game['prepared'] = answer.get('prepared') if isinstance(answer.get('prepared'), dict) else None
        if answer.get('session_pending') is True:
            manifest = answer.get('manifest') if isinstance(answer.get('manifest'), dict) else {}
            game['session_pending'] = True
            game['manifest'] = manifest
            game['open'] = tuple(sorted(int(slot) for slot in manifest.get('open_slots') or ()))
            game['late'] = game['slot'] in game['open'] or bool(game.get('running'))
            self.player_no = game['slot']
            self.check_dlcs_manifest(manifest.get('dlcs'))
            self.check_mods_manifest(manifest.get('mods'))
            self.flow.log('netplay: joined pending LAN lobby (manifest verified, 0 MB downloaded): waiting for host Start')
            return sock, lines, game, None
        files = self.lan_session(answer, game, address)
        if files is not self.flow.backend.kit_session():   # the host's own playtest kit: this PC has that session
            files = self.prepared_check(files, game, lambda: self.lan_session(answer, game, address))
        if not 1 <= game['slot'] <= files.players:
            raise netplay.JobFailed(f'The host gave slot {game["slot"]}, which this session does not have.')
        return sock, lines, game, files

    def lan_leaving(self, sock):
        """Before the LAN host's connection closes: why (X4's restart, an error), for the host's page. The host reads it to
        its end first: a connection closed over a line of the host's nobody read is a reset, and Windows throws away with
        it what the host had not read yet, the reason too ("player 2 left" was all it knew)."""
        step = getattr(self, 'leave_step', None)
        if step and getattr(self, 'step_sender', None) is not None:
            try:
                lobby.send(sock, {'step': step})
                sock.shutdown(socket.SHUT_WR)
                end = time.monotonic() + LEAVE_READ_S
                while time.monotonic() < end:
                    if select.select([sock], [], [], 0.1)[0] and not sock.recv(65536):
                        break
            except (OSError, ValueError):   # ValueError: closed on this side already
                pass

    def refused(self, answer, sock, address, tcp_port):
        """A refusal; one that names a code is a master game: joined by its code, this host's address first."""
        if answer.get('over'):
            # The host's ended game's lobby (it takes the players' records a while: hostreports Inbox.linger). In the round
            # after a restart its port is the continued game's soon: join_lan asks again until that lobby answers (with
            # the continued game's code). Never its old code: a direct game's continued game has a new one (L3a, 11 Dec).
            sock.close()
            raise netplay.JobFailed('The host\'s game is over.', 'Its next game is not open yet.')
        nat = self.net.get('nat')
        code = nat.normalize_code(str(answer.get('code'))) if nat is not None and answer.get('code') else None
        if code:
            sock.close()
            self.flow.log(f'netplay: {address} hosts a game of the master server: joining it by its code')
            self.host_code = code   # look_up: not waited for as long as a code this player was given
            self.join_master(code=code, hint=((address, tcp_port),))
            return
        why = str(answer.get('why') or 'no reason given')
        if not netplay.drop_in_on() and 'the game runs and' in why:   # netlan.GameHost.refusal of a running game
            raise netplay.JobFailed(*started_lines())                    # (lobby joins only): the master's one line
        raise HostRefused('The host refused:', why[:netplay.LINE_MAX_CHARS])

    def rejoining(self):
        """The round after a restart after a desync: (old game id, deadline) while the continued game may still be in the
        making (rejoin.REJOIN_WAIT_S from this round's start), else None. For a friend who came out of the waiting room (follow): the
        room's id, and how long its next round is looked for."""
        from . import rejoin
        followed = getattr(self, 'followed', None)
        if followed is not None:
            return (followed['game_id'], followed['until']) if time.monotonic() < followed['until'] else None
        info = getattr(self.config, 'rejoin', None)
        if not isinstance(info, dict):
            return None
        began = info.setdefault('began', time.monotonic())
        if time.monotonic() - began > rejoin.REJOIN_WAIT_S:
            return None
        return str(info.get('game_id') or ''), began + rejoin.REJOIN_WAIT_S

    def admitted(self, answer, address):
        slot = answer.get('slot')
        clients = answer.get('clients')
        token = str(answer.get('token') or self.invite_token)
        if not isinstance(slot, int) or not isinstance(clients, int) or not netplay.HEX32.fullmatch(token):
            raise netplay.JobFailed('The host\'s answer is not one this launcher understands.')
        self.flow.log(f'netplay: joined {address} as player {slot} of {clients}')
        return {'slot': slot, 'clients': clients, 'token': token, 'address': address, 'code': '',
                'network': {'mode': 'lan', 'mapping': 'none'}, 'name': address,
                'running': answer.get('late') is True}   # a join game that runs: this player joins it (a slot is a slot)

    @staticmethod
    def hosts_own(own, answer):
        """The host plays this kit's own session, not another one made with the same kit (a continued game, e.g. the
        restart after a desync: rj2a, 7 Dec, the joiner loaded the kit's first session beside the host's continued one and
        the game parted at step 0): the offered session save is the kit's, or the host offers no files (an older host)."""
        files = answer.get('files') if isinstance(answer.get('files'), dict) else None
        offered = (files or {}).get(netkit.SESSION_SAVE)
        if not isinstance(offered, dict) or not offered.get('sha256'):
            return True
        return str(offered['sha256']) == str(own.sha256 or '')

    def lan_session(self, answer, game, address):
        """The host's own playtest kit: this PC has the session. Otherwise the host's file service has it."""
        own = self.flow.backend.kit_session()
        if own is not None and answer.get('kit') and answer.get('kit') == self.config.kit.kit_id and self.hosts_own(own, answer):
            self.check_dlcs(own.snapshot)
            self.check_mods(own.recipe, own.snapshot)
            hostswitches.take(answer.get('switches'), self.flow.log)   # no recipe comes: the lobby's answer has the list
            return own
        files = answer.get('files')
        port = answer.get('file_port')
        if not isinstance(files, dict) or not isinstance(port, int) or not all(isinstance(files.get(name), dict) for name in netkit.SESSION_FILES):
            raise netplay.JobFailed('The host offers no session files for this kit.')
        folder = netkit.joined_folder(self.config.kit, files[netkit.RECIPE]['sha256'], files[netkit.SESSION_SAVE]['sha256'])
        total = sum(int(files[name].get('size') or 0) for name in netkit.SESSION_FILES) or 1
        before = 0
        dl_t0 = time.monotonic()
        dl_bytes = 0
        for name in (netkit.RECIPE, netkit.SESSION_JSON, netkit.SESSION_SAVE):
            spec = files[name]
            size = int(spec.get('size') or 0)
            dest = folder / name
            if not (dest.is_file() and netkit.sha256_file(dest) == spec.get('sha256')) and not self.have_already(name, spec, dest):
                self.show('preparing', f'Downloading the session from the host ({total >> 20} MB)...',
                          progress={'what': 'download', 'done': before / total})
                self.fetch_clean(name, dest, lambda: netfiles.fetch(
                    address, port, game['token'], game['slot'], name, dest, str(spec.get('sha256')),
                    progress=byte_progress(self, 'download', before, total, size)), (netfiles.FetchError,), source='the host')
                dl_bytes += size
            before += size
            if name == netkit.RECIPE:   # fail fast on Workshop/mod mismatches BEFORE downloading the session save
                self._check_recipe_mods_early(dest)
        perflog.record('join', 'download_session', (time.monotonic() - dl_t0) * 1000.0,
                       bytes=dl_bytes, cache_hit=(dl_bytes == 0), mode='lan')
        return self.checked_session(folder, files)

    def wait_for_lan_start(self, lines, game, files):
        from . import nethost
        players = []
        players_max = files.players if files is not None else int(game.get('clients') or 0)
        new_rows = nethost.new_slot_rows(files) if files is not None else {}   # a continued game's new players and their starts (add-player 3)
        info, choice = netplay.slot_info({}, (), players_max, new_rows, game.get('open') or ()), False
        game['new_rows'] = new_rows
        session_data = ((getattr(files, 'recipe', None) or {}).get('session')) or {} if files is not None else {}
        game['own_record'] = own_record_of(self.flow, session_data)
        claim, claim_note = place_plan(session_data, game['slot'], game['own_record'], int(players_max))
        claim = list(claim)
        while True:
            self.check()
            self.x4_runs_them()
            for message in lines.poll():
                if not isinstance(message, dict):
                    continue
                if isinstance(message.get('files_ready'), dict):
                    self.flow.log('netplay: the LAN host built the session: fetching it now')
                    self.show('preparing', 'The host started the game: fetching the session...',
                              progress={'what': 'download', 'done': 0.0})
                    file_answer = {'files': message['files_ready'], 'file_port': message.get('file_port'),
                                   'kit': message.get('kit'), 'switches': message.get('switches')}
                    if isinstance(message.get('prepared'), dict):
                        game['prepared'] = message['prepared']
                    files = self.lan_session(file_answer, game, game['address'])
                    if files is not self.flow.backend.kit_session():
                        files = self.prepared_check(files, game, lambda: self.lan_session(file_answer, game, game['address']))
                    game['session_pending'] = False
                    game['files'] = files
                    players_max = files.players
                    game['open'] = tuple(sorted(int(slot) for slot in (getattr(files, 'recipe', None) or {}).get('open') or ()))
                    game['late'] = game['slot'] in game['open'] or bool(game.get('running'))
                    if not game['late']:
                        self.install(files)
                    from . import mods as modtools
                    ready = {'ready': True, 'page': bool(getattr(self, 'page', False)), 'files_sha': str(files.sha256 or ''),
                             'mods': modtools.active_record()}
                    if game.get('prepared_mine'):
                        ready['prepared'] = game['prepared_mine']
                    lobby.send(lines.sock, ready)
                    self.tell_step('ready')
                    continue
                if isinstance(message.get('start'), dict):
                    return self.lan_start(message['start'], game, files)
                if message.get('again') is True:
                    lines.sock.close()
                    raise HostAgain()
                if message.get('removed') is True:
                    why = str(message.get('why') or '').strip()
                    if why:
                        raise netplay.JobFailed('The host refused your join:', why[:netplay.LINE_MAX_CHARS])
                    raise netplay.JobFailed('The host removed you from this game.')
                if isinstance(message.get('moved'), int) and 1 <= message['moved'] <= players_max:
                    asked = game.pop('asked_slot', None) == message['moved'] or game.get('claiming')
                    game['slot'], game['slot_note'] = message['moved'], ''   # SLOT: the host moved this player
                    if not asked:   # the host's Move (slotui-1), not this player's own Take
                        game['slot_note'] = moved_note(message['moved'])
                    if game.get('claiming'):
                        game['claiming'], claim = False, []
                    self.flow.log(f'netplay: this player takes slot {game["slot"]}')
                if isinstance(message.get('slot_refused'), str):
                    if game.get('claiming'):   # this player's own slot back (names-1): the next one, else the line
                        game['claiming'] = False
                        if not claim and claim_note:
                            game['slot_note'] = claim_note[:netplay.LINE_MAX_CHARS]
                    else:
                        note = f'That slot could not be taken: {message["slot_refused"]}'
                        game['slot_note'] = note[:netplay.LINE_MAX_CHARS]
                if 'here' in message:
                    players = netplay.player_rows(message, players)
                    game['players'] = players
                    rows = [row for row in message.get('slot_info') or [] if isinstance(row, dict)]
                    info = netplay.slot_info({str(row.get('slot')): row.get('last') for row in rows if row.get('last')},
                                             [row.get('slot') for row in rows if row.get('new') is True], players_max,
                                             new_rows, game.get('open') or ())
                    choice = message.get('slot_choice') is True
            if lines.closed:
                raise netplay.JobFailed('The host closed the game.')
            if choice and claim and not game.get('claiming'):
                slot = claim.pop(0)
                if slot != game['slot']:
                    game['claiming'] = True
                    try:
                        lobby.send(lines.sock, {'take': slot})   # its own slot back: moved or slot_refused
                    except OSError as error:
                        game['claiming'] = False
                        self.flow.log(f'netplay: the take of slot {slot} was not sent: {error}')
            command = self.command()
            if command is not None and command.kind == 'LEAVE':
                raise netplay.Cancelled()
            if getattr(self, 'repick', False):
                self.repick = False
                try:
                    card = customstarts.my_card()
                except (customstarts.CardError, OSError, ValueError):
                    card = None
                try:
                    lobby.send(lines.sock, {'card': card})
                except OSError as error:
                    self.flow.log(f'netplay: the updated start pick was not sent: {error}')
            if command is not None and command.kind == 'SLOT' and choice:
                try:
                    lobby.send(lines.sock, {'take': command.slot})   # the host answers moved or slot_refused
                    game['asked_slot'] = command.slot
                except OSError as error:
                    self.flow.log(f'netplay: the take of slot {command.slot} was not sent: {error}')
            here = len(players) or '?'
            last = (late_line(game, self.flow) if game.get('late')
                    else waiting_line(players, players_max - len(game.get('open') or ())))
            mode_val = session_mode(files) if files is not None else str((game.get('manifest') or {}).get('mode') or '') or None
            m_cards = (game.get('manifest') or {}).get('card_rules')
            card_fields = {}
            if isinstance(m_cards, dict):
                card_fields['card_rule'] = ('off' if not m_cards.get('cards')
                                            else 'creative' if m_cards.get('creative') else 'budget')
                if m_cards.get('budget'):
                    card_fields['card_budget'] = int(m_cards['budget'])
            begins, no_start = start_fields(game, self.flow)
            card_fields.update(begins)
            self.show('waiting', f'Joined the host\'s game as player {game["slot"]} of {players_max}.',
                      f'{here} of {players_max} players are here.', last,
                      *new_player_lines(game, self.flow), *no_start,
                      host=False, network=game['network'], players=players, slot=game['slot'],
                      game={'players_max': int(players_max), 'mode': mode_val, **card_fields},
                      **slot_fields(game, with_own_record(info, game.get('own_record')), choice))
            self.sleep(LOOP_S)

    def lan_start(self, start, game, files):
        arm_at = start.get('arm_at')
        port = start.get('port')
        slot = start.get('slot', game['slot'])
        token = str(start.get('token') or game['token'])
        if not isinstance(arm_at, int) or not isinstance(port, int) or not 0 < port < 65536 or slot != game['slot'] \
                or not netplay.HEX32.fullmatch(token):
            raise netplay.JobFailed('The host\'s start is not one this launcher can use.')
        # the host's slot: its start says it (a continued game hosted by its player K), else its row among the players
        host_slot = start.get('host_slot')
        if not (isinstance(host_slot, int) and 1 <= host_slot <= files.players):
            host_slot = netplay.host_slot_of(game.get('players') or [], 1)
        # the address this PC reached the host's lobby at is the one its relay answers on (the host binds every one)
        late = start.get('late') is True   # a drop-in slot (11 Dec): the running game, the join files from the lobby port
        files_port = start.get('files_port') if late else 0
        if late and not (isinstance(files_port, int) and 0 < files_port < 65536):
            files_port = getattr(self, 'lan_port', 0) or port
        if late:
            self.flow.log(f'netplay: player {slot} joins the host\'s running game (drop-in)')
        return netplay.SessionStart(slot=slot, clients=files.players, relay_host=game['address'], port=port, token=token,
                                    arm_at=arm_at, overlay=files.overlay, snapshot=files.snapshot, mode='lan',
                                    adaptive=session.adaptive_window(files.overlay), host_slot=host_slot,
                                    late=late, files_port=files_port,
                                    join_start=self.chosen_start(), join_fresh=self.fresh_join(),
                                    here=tuple(row['slot'] for row in game.get('players') or ()))


def listed_shas(listed):
    """{session file: sha256} of a master's file list (its join answer, its lobby answer since 17 Dec), or None when a
    session file is not listed."""
    if not isinstance(listed, dict):
        return None
    shas = {name: (listed.get(name) or {}).get('sha256') if isinstance(listed.get(name), dict) else None
            for name in netkit.SESSION_FILES}
    return shas if all(isinstance(sha, str) and sha for sha in shas.values()) else None


def packed_save_spec(folder, listed):
    """{sha256, size} of the session save the downloaded recipe names when the master lists another file under its name
    (the host packed its save for the upload: savepack), else None (the master's file is the save itself)."""
    try:
        own = str(netkit.read_json(Path(folder) / netkit.RECIPE).get('snapshot_sha') or '')
    except (OSError, ValueError, AttributeError, netkit.KitError):
        return None
    if not netkit.HEX64.fullmatch(own) or own == str(listed.get('sha256') or ''):
        return None
    return {'sha256': own, 'size': 0}


def byte_progress(job, what, before, total, size):
    """A download's progress callback for the page: it takes (done, size) bytes, (name, done, size), or a fraction of
    this file, whichever the downloader passes, and a cancel ends the download."""
    def report(*values):
        numbers = [value for value in values if isinstance(value, (int, float)) and not isinstance(value, bool)]
        if len(numbers) >= 2:
            done = numbers[-2]
        elif len(numbers) == 1 and numbers[0] <= 1:
            done = numbers[0] * size
        else:
            done = numbers[0] if numbers else 0
        job.step_bytes = (int(min(before + done, total)), int(total))   # the joiner's step: "12 of 25 MB"
        job.progress(what, (before + done) / total)
        job.check()
    return report


def late_pick_note(name):
    """A pick changed after the host began preparing the game (the master keeps the one of the last ready)."""
    return ('The host has started preparing: your start is ' + (f"'{name}'" if name else "the host's start for the others")
            + ' (the one picked before).')


def moved_note(slot):
    """The joiner's page line after the host's Move (slotui-1): where it sits now."""
    return f'The host moved you to player {slot}. Take a free slot if that is wrong, or ask the host.'


def slot_fields(game, info, choice):
    """The waiting page's slot list fields (9 Dec, slot select): slot_info (whose player each slot was), slot_choice (the
    host or master takes SLOT|K: the page offers Take this slot) and a notice when a take failed."""
    fields = {'slot_info': info or None, 'slot_choice': True if choice else None}
    if game.get('slot_note'):
        fields['notice'] = {'level': 'warning', 'text': game['slot_note']}
    elif game.get('card_note'):   # the custom start this player brings cannot reach the host (an older lobby server)
        fields['notice'] = {'level': 'info', 'text': game['card_note']}
    elif game.get('line_note'):
        fields['notice'] = {'level': 'warning', 'text': game['line_note']}
    return fields


def session_mode(files):
    """The joined session's company mode ('coop' or 'factions'; the page asks before taking another's company)."""
    session = (getattr(files, 'recipe', None) or {}).get('session') or {}
    return session.get('mode') if session.get('mode') in ('coop', 'factions') else 'coop'


def with_own_record(info, record):
    """slot_info with this PC's own record of the game (names-1): each slot's last-played time (when) and this player's
    own slot of last time (yours); a slot only this PC's saves name gets that name. info unchanged without a record."""
    if not record or not record.get('slots'):
        return info
    rows = {e['slot']: dict(e) for e in info or () if isinstance(e, dict) and isinstance(e.get('slot'), int)}
    for entry in record['slots']:
        k = entry.get('slot')
        if not isinstance(k, int):
            continue
        row = rows.get(k)
        if row is None:
            if not entry.get('name') and not (record.get('how') != 'host' and record.get('slot') == k):
                continue
            row = rows[k] = {'slot': k, 'last': entry.get('name') or '', 'new': False}
        elif not row.get('last') and entry.get('name') and not row.get('new'):
            row['last'] = entry['name']
        if entry.get('when'):
            row['when'] = entry['when']
        if record.get('how') != 'host' and record.get('slot') == k:
            row['yours'] = True
    return [rows[k] for k in sorted(rows)]


def late_line(game, flow):
    """A drop-in joiner's line while it waits for the start: what happens when the game runs."""
    row = (game.get('new_rows') or {}).get(game.get('slot')) or {}
    start = start_label(flow, row.get('start'))
    if row:
        return ('You are a new player of this game' + (f', starting with {start}' if start else '') + '. You join it '
                'while it runs: once it has started, it is saved for you and X4 loads it; the others play on.')
    return 'You join the game while it runs: once it has started, it is saved for you and X4 loads it.'


def new_player_lines(game, flow):
    """A continued game with new players (add-player 3): this player's own start when its place is a new one (a place
    that loads with everyone; a drop-in place says it in late_line), and the free places for new players."""
    rows = game.get('new_rows') or {}
    own = rows.get(game.get('slot'))
    lines = []
    if own and not own.get('open'):
        start = start_label(flow, own.get('start'))
        lines.append('You are a new player of this game' + (f', starting with {start}.' if start else '.'))
    return lines


def again_line(says, slot):
    """The one line of a friend whom a server keeps out for a while (waitroom.out_for), with the time of this PC's clock, else ''."""
    from . import failedjoin
    minutes = waitroom.out_for(says, slot)
    return minutes and (f'This server lets you in again at {failedjoin.clock_time(time.time() + 60 * minutes)}: everybody had waited for '
                        "your PC, or your game did not match the others'. Press Try again then.")


YOU_COME_IN = 'Hotjoin: you come in when the others have loaded.'   # what who joins reads (joinwords.py has the others' sentence)


def room_lines(game, players, says):
    """The page of a friend in the waiting room (waitroom.host_says)."""
    what, seconds = says or ('', 0)
    others = [row.get('name') or 'another player' for row in players if not row['host'] and row['slot'] != game['slot']]
    when = {'ask': 'The host lets you in with a click.', 'now': 'The game is being saved now.',
            'wait': "Hotjoin: the game reloads for everybody in a moment, as soon as the host's X4 can save." if not seconds else
                    f'Hotjoin: the game reloads for everybody in about {seconds} s.' if seconds < 100 else
                    f'Hotjoin: the game reloads for everybody in about {(seconds + 30) // 60} minutes.'}
    if what == 'no':
        return (f'{game["name"]} is running. You are in its waiting room.',
                'This game makes no saves while it runs, so nobody can come in now.',
                'You come in when its host restarts it from its last save; this page then goes on by itself.')
    return (f'{game["name"]} is running. You are in its waiting room.',
            when.get(what, 'The game reloads for everybody, then you are in it.'),
            YOU_COME_IN + ' That takes about two minutes; this page goes on by itself.',
            *([f'Waiting with you: {", ".join(others)}.'] if others else []))


def start_fields(game, flow):
    """(fields, lines) for the page of a friend who waits at the host's game, by its manifest: the game's own start, the starts
    of this PC it cannot give, each with the reason (the page greys them), and a line when the one he picked is among them."""
    from . import hoststarts
    manifest = game.get('manifest') if isinstance(game.get('manifest'), dict) else {}
    own, rows = str(manifest.get('base_start') or ''), getattr(getattr(flow, 'host_starts', None), 'rows', None)
    gone = hoststarts.not_given(rows, manifest)
    fields = {**({'start': own} if own else {}), **({'no_starts': [{'id': sid, 'why': why} for sid, why in gone.items()]} if gone else {})}
    picked = customstarts.my_pick()
    if picked not in gone:
        return fields, []
    begins = start_label(flow, own)
    return fields, [f'You cannot start as {start_label(flow, picked)} here. {gone[picked]}.',
                    'You begin ' + (f'with {begins}' if begins else 'as the game does')
                    + ', or where you were if you have played here before. You may pick another start below.']


def waiting_line(players, present):
    """A joiner's last line while it waits: the host starts the game (1 Dec: a full game waits for the host's Start)."""
    if players and len(players) >= present and all(row['ready'] for row in players):
        return 'Waiting for the host to start.'
    return 'The game loads once every player is ready and the host starts it.'


VLAN_UNREACHED = ('This game runs on the host\'s PC over a virtual LAN (Hamachi, Radmin, ZeroTier, Tailscale), and this '
                  'PC does not reach the host there.',
                  'Join the host\'s virtual network and try again, or ask the host to host the game again (it then runs '
                  'on the server\'s relay when not every player reaches the host).')


def vlan_of(answer):
    """The join answer's vlan ({candidates, udp_port, tcp_port}: the host's virtual-LAN addresses, a master since 16 Dec),
    checked; None without it or for anything else."""
    vlan = (answer or {}).get('vlan') if isinstance(answer, dict) else None
    if not isinstance(vlan, dict):
        return None
    candidates = [str(ip) for ip in vlan.get('candidates') or [] if isinstance(ip, str) and netplay.session.IPV4.fullmatch(ip)]
    port = vlan.get('tcp_port')
    if not candidates or type(port) is not int or not 0 < port < 65536:
        return None
    return {'candidates': candidates[:16], 'tcp_port': port}


# The page of a player whose line takes another address for every connection (netplay.line_check): Cloudflare lets in the
# address the lobby server saw last, X4's own packets may come from another one. As the host the way is one connection.
LINE_CHANGES = ('Your internet line changes its address all the time, so the host may not hear your game. If it does not '
                'start, host it yourself.')


def session_line(start):
    """The session's connection on the page, never an address (0.25.1 showed the host's public address in direct mode)."""
    if start.mode == 'lan':
        return 'On the local network: through the host\'s relay.'
    if start.mode == 'direct' and getattr(start, 'path', '') == 'vlan':
        return 'Over a virtual LAN to the host.'
    if start.mode == 'direct':
        return 'Direct to the host.'
    return 'Through the master server\'s relay.'



def resync_row(log, what):
    """'resync: <what> <ms>' (rejoin.resync_step): once per step while a resync runs, nothing otherwise."""
    from . import rejoin
    rejoin.resync_step(log, what)


__all__ = ['JoinJob', 'byte_progress']
