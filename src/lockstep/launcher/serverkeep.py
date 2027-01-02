"""x4ls server keeps its game (docs/NETPLAY.md "Headless server"): a stop on request with the game saved, and the same game
again after a crash of X4, of this launcher or of the PC.

- **A word from outside** (`x4ls server --stop` and `--restart` write it to STATE/server-<lane>-request.txt; the running
  session reads it, session.monitor_play). Both are the host's bare /restart (rejoin.Watch.request): every PC saves the game at
  one step and leaves. RESTART: the game goes on at once, as this launcher's next round. STOP: this launcher ends, its X4 with
  it; the next `x4ls server` goes on from that save. A game that cannot be saved is not ended: the server says so and runs on.
- **A player's word in the chat** (`resync` or `/resync` alone in a line; owner, 31 Dec 2026): nobody sits here to press Resync, so
  a player of the running game may ask for it, and the server does what RESTART does (ServerKeep.hear). Every X4 of a game writes
  the chat lines it applies into its log, the server's too (CHAT_ROW). Out of sync: at once, rejoin.BY_ITSELF_MAX times in
  BY_ITSELF_WITHIN_S: a game that parts again and again is not mended by more of them. In sync: once in CHAT_AGAIN_S for the whole game. What is not done is a line of the server's log and no more (why_not). Without a player's word nothing is resynced.
- **Nobody's word**: a game that stays out of sync is resynced by itself (rejoin.Watch.by_itself_due), as in a player's game, and as
  a player's word does it. The two count together (rejoin.UNASKED).
- **A word from outside while a restart is under way** (any player can have begun one: ServerKeep.meanwhile). A STOP takes that
  restart's save, and the server ends behind it; once the players know where the game goes on, the next round obeys it. A RESTART
  is the one under way. Each command takes only the answer to its own word (wait_answer).
- **The server's X4 is gone** (it crashed, its gate stopped, its log stood still for HUNG_S: nobody is there to close a crash
  window): the host's restart from the newest save (rejoin.Watch.restart). It tells the players' launchers where the game goes on
  and keeps its code at the lobby server. A gate that stopped (a lost line) has X4 save the game once more: its word of that save
  is waited for here (SAVE_AT_STOP_S at most), the file by the restart (rejoin.STOP_SAVE_WAIT_S), before an older one is taken.
- **This launcher is gone too** (a cut line, a restart of Windows): STATE/server-<lane>.json holds what a continue needs, written
  while the session runs. The next `x4ls server` with the same lane goes on from the newest save. Nothing starts by itself: who
  starts the server again is the person's choice. The file holds the game's secret at the lobby server and stays on this PC.
- A server never waits for its players: behind each of these every place but its own is open, and who was in comes back into
  its own ship when its launcher joins (netkit: "Continued by fewer players").
- At most AGAIN_MAX starts again by itself within AGAIN_WITHIN_S; then the server ends and its log says why. A line that is
  gone (a router that starts again behind a power cut) counts for none of them: the server waits until the lobby server answers.
  It does so before its first round too: begun without it, the game would have no join code to its end.
"""
import dataclasses
import json
import os
from pathlib import Path
import re
import time

from . import chatlog, progress, resynchold, serverfiles

AGAIN_MAX, AGAIN_WITHIN_S, AGAIN_PAUSE_S = 3, 1800.0, 15.0
HUNG_S = 600.0       # X4 writes rows at least every few seconds of play; its longest stands are a join's pause (170 s) and a save
LOOK_GAP_S = 60.0    # two looks further apart than this: the PC slept, or this launcher stood; X4 stood with it
LINE_LOOK_S = 30.0   # how often a server without a line asks whether the lobby server answers again
STOP_WAIT_S = 600.0  # x4ls server --stop: the save, the end of every client's session, X4 closed
JOIN_PATIENCE_S = 600.0   # a word waits so long for a player on the way in: one who still catches up hears nothing of the end
SAVE_AT_STOP_S = 60.0     # from the gate's STOP row to the row of X4's ended page, which comes behind X4's word that it saves
BEGUN_STEPS = 300    # and until the server's own game is this far: an X4 asked for a save in its first step loses it (27 Dec)
CHAT_AGAIN_S = 600.0      # a game in sync is resynced for a player's word this long after the last word at the earliest,
CHAT_CAME_S = 120.0       # and not for one who came in less than this long ago: a public game takes strangers in
# A line of a player, and a player who came into the running game, as X4's log has them (native_gate_chat_core.lua). The slot is
# the relay's, never the message's. A text is percent-encoded there, and the row begins the log's line.
CHAT_ROW = re.compile(r'(?:\[[^\]]*\] +(?:[\d.]+ +)?)?\[X4LAN\] NATIVE_GATE (?:CHAT tick=\d+ slot=(\d+) kind=say name=\S* text=(\S+)\s*$|'
                      r'CHAT_EVENT tick=\d+ kind=joined slot=(\d+) )')
WORDS = ('STOP', 'RESTART')
FORMAT = 'x4ls-server-game-1'


def record_path(state, lane):
    return Path(state) / f'server-{int(lane or 0)}.json'


def request_path(state, lane):
    return Path(state) / f'server-{int(lane or 0)}-request.txt'


def read_record(state, lane):
    """The game this lane's server ran last, or None: {info, run_dir, snapshot, ended, at} (ServerKeep.write)."""
    try:
        data = json.loads(record_path(state, lane).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) and data.get('format') == FORMAT and isinstance(data.get('info'), dict) else None


def write_atomic(path, text):
    part = path.with_name(path.name + '.part')
    with open(part, 'w', encoding='utf-8') as f:   # on the disk before it takes the old one's place: a cut line may come now,
        f.write(text)                              # and a start without this record would begin a new game
        f.flush()
        os.fsync(f.fileno())
    os.replace(part, path)


def ask(state, lane, word):
    """x4ls server --stop / --restart: the word for the server of this lane. Its launcher takes the file away once it acts."""
    if word not in WORDS:
        raise ValueError(word)
    Path(state).mkdir(parents=True, exist_ok=True)
    write_atomic(request_path(state, lane), word + '\n')


def wait_answer(state, lane, asked_at, limit=STOP_WAIT_S, clock=time.time, sleep=time.sleep, word=None):
    """The server's answer to a word asked at asked_at (its record's {word, what, at, save}), or None within limit seconds. word:
    the one that was asked; an answer to another one (a player's resync that ran just then) is none, but a stopped server's is
    everybody's: nothing comes after it. None: any answer."""
    until, longer = clock() + limit, JOIN_PATIENCE_S
    while clock() < until:
        answer = (read_record(state, lane) or {}).get('answer')
        if (isinstance(answer, dict) and float(answer.get('at') or 0) >= asked_at
                and (word in (None, answer.get('word')) or answer.get('what') == 'stopped')):
            if answer.get('what') != 'waits':
                return answer
            until, longer = until + longer, 0
        sleep(1)
    return None


class ServerKeep:
    """One `x4ls server` process: its rounds one after the other (session.monitor_play polls it through rejoin.Watch.server)."""

    def __init__(self, state, lane, log=print, clock=time.time, shape=None):
        self.state, self.lane, self.log, self.clock = Path(state), lane, log, clock
        self.shape = dict(shape or {})   # what this start asks of the game: slots, name, public (options)
        self.state.mkdir(parents=True, exist_ok=True)
        request_path(state, lane).unlink(missing_ok=True)   # a word for a server that is no more
        self.asked = None        # the word this session acts on
        self.waits = None        # (word, since when): it waits for a player on the way in
        self.fell = False        # this session's X4 is gone and the restart was asked
        self.stop_seen = None    # when its gate's stop was first seen, while X4 saves behind it
        self.done = False        # stopped on request
        self.again = []          # when this process started the game again by itself
        self.fell_counted = False   # the newest of them was counted when this session's X4 was gone (poll)
        self.record = None
        self.log_path, self.pid, self.grew, self.looked = None, None, None, None
        self.room = None         # () -> who holds the join code while the game runs (note_room)
        self.calls = []          # the slots whose players asked for a Resync in the chat since the last look (chat_line)
        self.begun, self.came = None, {}   # when this round's steps began here; slot -> when its player came into it
        self.resynced = None     # when a word was last acted on: from outside, or a player's
        self.restarted = False   # the last session ended with its restart, and the next one has not begun yet
        self.runs = list((read_record(state, lane) or {}).get('runs') or [])   # its rounds' folders, oldest first
        self.parts = serverfiles.LogParts()
        self.parted = None       # the round noted as one whose games parted (note_split)

    # ---- the running session ----
    def began(self, watch, info, run_dir, snapshot, log_path=None, pid=None, room=None):
        """A session starts (netlobby.play_session): the record a continue needs without this process."""
        from . import rejoin, serverplaces
        watch.server, where = self, watch.where   # a stop's end word says so to the players (rejoin.STOPPED_MARK)
        watch.where = lambda: (rejoin.marked_word(where() if callable(where) else '', rejoin.STOPPED_MARK)
                               if self.asked == 'STOP' else where() if callable(where) else rejoin.where_word())
        serverplaces.taken(info, self.log)
        info['server'] = True    # rejoin.server_opens: in the fast way every place but the server's stays open
        if rejoin.server_opens(info):
            watch.on_saved = None    # nothing is prepared ahead: it would be made without the open places
        self.asked = None        # (a word that waits outlives a crash: the next session acts on it)
        self.fell = self.fell_counted = False
        self.stop_seen = None
        self.calls, self.begun, self.came = [], None, {}
        self.room = room
        self.log_path, self.pid, self.grew, self.looked = log_path, pid, (None, self.clock()), None
        self.parts.began(log_path, pid)
        self.runs = [r for r in self.runs if r != str(run_dir)] + [str(run_dir)]
        origin = rejoin.origin_entry(snapshot, self.log) or {}   # the save this round goes on from
        self.runs = serverfiles.tidy(self.runs, self.log, spare=[snapshot, origin.get('save')])
        self.record = {'format': FORMAT, 'info': {k: v for k, v in info.items() if not callable(v)}, 'run_dir': str(run_dir),
                       'snapshot': str(snapshot or ''), 'ended': '', 'at': self.clock(), 'runs': self.runs}
        self.write()
        if self.restarted and self.word(('RESTART',)):   # asked between the two rounds: this is that restart
            self.asked = 'RESTART'
            self.answer('restarts', Path(str(snapshot or '')).name)
            self.asked = None
        self.restarted = False

    def note_room(self):
        """While a game runs its waiting room has the join code, not the game: a start behind a cut line takes the code over from
        there (nethost.code_holder), or the players look for the game under a code nobody has (28 Dec, srv-new-1)."""
        held = self.room() if callable(self.room) else None
        if held and self.record and held != self.record['info'].get('code_holder'):
            self.record['info']['code_holder'] = held
            self.write()

    def room_closed(self, info):
        """The session and its waiting room are over (netlobby.out_of_the_room). Does the next round fall before its session begins, it
        is this record that the server goes on with: it has to know the reload that was just made for friends (letin.Door)."""
        if self.record and isinstance(info, dict) and info.get('let_in') != self.record['info'].get('let_in'):
            self.record['info']['let_in'] = info.get('let_in') or []
            self.write()

    def write(self):
        try:
            write_atomic(record_path(self.state, self.lane), json.dumps(self.record, indent=1, default=str) + '\n')
        except OSError as error:   # the game is worth more than its record
            self.log(f'server: the record of this game could not be written: {error}')

    def word(self, of=WORDS):
        """The word from outside, taken out of its file, or None. One that is not heard now (of) stays there."""
        path = request_path(self.state, self.lane)
        try:
            text = path.read_text(encoding='ascii', errors='replace').strip().upper()
            if text in WORDS and text not in of:
                return None
            path.unlink()
        except OSError:
            return None
        if text not in WORDS:
            self.log(f'server: not a word for a server: {text[:20]!r}')
            return None
        return text

    def due(self, word, watch):
        """The word to act on now, or None. 27 Dec: a stop while a player caught up with the game: that X4 waited at its step
        and its launcher still said it plays. So a word waits until nobody is on the way in and the game has begun,
        JOIN_PATIENCE_S at most."""
        now, coming = self.clock(), [f'player {k}, who is just joining' for k in sorted(watch.on_way)]
        if watch.own_step < BEGUN_STEPS:
            coming.append('its own game to begin')
        if word is None and self.waits is None:
            return None
        if self.waits is None and coming:
            self.asked = word
            self.answer('waits')
            self.asked, self.waits = None, (word, now)
            self.log(f'server: asked from outside: {word}; it waits for {coming[0]}')
        word, since = (word or self.waits[0], self.waits[1]) if self.waits else (word, now)
        if self.waits:
            self.waits = word, since
        if coming and now - since < JOIN_PATIENCE_S:
            return None
        self.waits = None
        return word

    def meanwhile(self, watch):
        """A word from outside while a restart is under way, a player's or one from outside. A STOP that waited for the next round
        ended the server minutes after its asker had been told something else, and nobody started it again."""
        word = self.word(WORDS if watch.phase in ('play', 'saving') else ('RESTART',))
        if word == 'STOP':
            self.asked = word
            self.log('server: asked from outside: stop; the save that is under way is the one it ends with')
        elif word:
            self.log(f'server: asked from outside: {word}; the restart that is under way is that one')

    def save_now(self, watch):
        """Every PC saves the game at one step and leaves (self.asked says what comes after it)."""
        self.resynced = self.clock()
        watch.request(True, restart=True)   # (a plain Resync may send the players back into the running game: no save)
        watch.save_again(watch.clock())     # nobody pressed the button in X4 that asks for the save: X4 is asked here

    # ---- a player's word in the chat ----
    def chat_line(self, line):
        """A line of this X4's log (rejoin.Watch.client_line). Slot 1 is the server itself."""
        found = CHAT_ROW.match(line) if 'NATIVE_GATE CHAT' in line else None
        if found is None:
            return
        slot, said, came = found.groups()
        if came:
            self.came[int(came)] = self.clock()
        elif slot != '1' and ''.join(chatlog.text(said).split()).lower() in ('resync', '/resync'):
            self.calls.append(int(slot))

    def hear(self, watch, gone):
        """The players who asked for a Resync in the chat since the last look: done as RESTART is, or why not."""
        from . import rejoin
        calls, self.calls = self.calls, []
        for slot in calls:
            why = 'the session is over' if gone else self.why_not(slot, watch)
            if why:
                self.log(f'server: player {slot} asked for a Resync in the chat: not done, {why}')
                continue
            self.log(f'server: player {slot} asked for a Resync in the chat: the game is saved and started again')
            if self.out_of_sync(watch):
                rejoin.UNASKED.append(self.clock())
            self.asked = 'RESTART'
            self.save_now(watch)

    def out_of_sync(self, watch):
        return watch.desync is not None and watch.heal_verdict(self.clock()) == 'apart'

    def note_split(self, watch):
        """A round whose players' games parted keeps its logs (serverfiles.tidy). Over the lobby server's relay nothing on this PC writes
        desyncs.log, and the next rounds deleted the log of a real desync (1 Jan)."""
        if self.record and self.parted != self.record['run_dir'] and self.out_of_sync(watch):
            self.parted = self.record['run_dir']
            serverfiles.note_fault(self.parted, f'the games parted at step {(watch.apart or {}).get("start") or watch.desync}')

    def by_itself(self, watch):
        """A game that has been out of sync for long enough, and nobody said a word."""
        from . import rejoin
        if self.asked or self.waits or not watch.by_itself_due(self.clock()):
            return
        rejoin.UNASKED.append(self.clock())
        self.log(f'server: out of sync for {int(rejoin.BY_ITSELF_S / 60)} minutes: the game is saved and started again')
        self.asked = 'RESTART'
        self.save_now(watch)

    def why_not(self, slot, watch):
        """Why the server does not resync for this player now, or ''."""
        from . import rejoin
        now = self.clock()
        if (self.asked or self.waits or watch.phase not in ('play', 'off', 'failed', 'cancelled')
                or watch.phase == 'play' and watch.manual):
            return 'a Resync or a stop is under way already'
        coming = sorted(k for k, since in watch.on_way.items() if now - since < JOIN_PATIENCE_S)
        if coming:
            return f'player {coming[0]} is just joining'
        if watch.own_step < resynchold.HOLD_STEPS:
            return f'this round is at step {watch.own_step}: not before step {resynchold.HOLD_STEPS}'
        if self.out_of_sync(watch):
            lately = rejoin.unasked(now)
            if len(lately) < rejoin.BY_ITSELF_MAX:
                return ''
            left = int((lately[-rejoin.BY_ITSELF_MAX] + rejoin.BY_ITSELF_WITHIN_S - now) / 60) + 1
            return (f'the game is out of sync, and it was resynced {len(lately)} times within {int(rejoin.BY_ITSELF_WITHIN_S / 60)} '
                    f'minutes: again in {left} minutes')
        if now - self.came.get(slot, self.begun or now) < CHAT_CAME_S:
            return f'the game is in sync, and they are in it for less than {int(CHAT_CAME_S / 60)} minutes'
        if self.resynced is not None and now - self.resynced < CHAT_AGAIN_S:
            return (f'the game is in sync, and the last Resync was asked for {int((now - self.resynced) / 60)} minutes ago '
                    f'(one in {int(CHAT_AGAIN_S / 60)} minutes)')
        return ''

    def hung(self):
        """X4 lives and its log has not grown for HUNG_S (a crash reporter that waits for a click, a step without an end).
        Only time in which this launcher looked counts: behind a PC's sleep the log of a healthy X4 is hours old."""
        try:
            size = Path(self.log_path).stat().st_size
        except (OSError, TypeError):
            return False
        now, before = self.clock(), self.looked
        self.looked = now
        if self.grew is None or size != self.grew[0] or before is None or now - before > LOOK_GAP_S:
            self.grew = size, now
        return now - self.grew[1] > HUNG_S

    def saved_at_stop(self):
        """Only the gate's STOP row is here: behind it X4 begins to save the game, says so and says that the session ended. False
        while that word is waited for. (31 Dec 2026: the server took the save its round had begun with, 0.2 s behind the stop.)"""
        now = self.clock()
        if self.stop_seen is None:
            self.stop_seen = now
            self.log(f'server: the session broke off: X4 saves the game first, {int(SAVE_AT_STOP_S)} s at most')
        if now - self.stop_seen < SAVE_AT_STOP_S:
            return False
        self.log(f'server: X4 has not saved the game within {int(SAVE_AT_STOP_S)} s: it goes on from the newest save there is')
        return True

    def poll(self, watch, stopped, ended, exited, kill=None):
        """monitor_play's look at the session, every two seconds. stopped, ended, exited: its clients' ends (one client)."""
        self.note_room()
        gone = bool(exited) or any(cause != 'resync' for cause in ended.values()) or any(type(r) is int for r in stopped.values())
        if self.begun is None and watch.own_step > 0:
            self.begun = self.clock()
        if self.asked and not gone and watch.phase in ('failed', 'off', 'cancelled'):
            self.answer('not saved')
            self.log('server: the game could not be saved, so it is not ended: it runs on')
            self.asked = None
        elif not self.asked and not gone:
            self.asked = self.due(self.word(), watch)
            if self.asked:
                self.log('server: asked from outside: ' + ('stop, with the game saved' if self.asked == 'STOP' else
                                                           'the game is saved and started again'))
                self.save_now(watch)
        elif self.asked == 'RESTART' and not gone:
            self.meanwhile(watch)
        self.hear(watch, gone)
        self.note_split(watch)
        if not gone:
            self.by_itself(watch)
        if not gone and callable(kill) and self.hung():
            self.log(f'server: X4 has written nothing for {int(HUNG_S)} s: it is closed as one that hangs')
            self.grew = None
            kill(self.pid)
            return
        if not gone or self.fell or watch.busy() or watch.over():
            return
        if not exited and all(cause == 'resync' for cause in ended.values()) and not self.saved_at_stop():
            return
        self.fell = True
        why = 'X4 is gone' if exited else 'the session broke off'
        self.log(f'server: {why}')
        serverfiles.note_fault(self.record['run_dir'], why)
        if watch.phase == 'saving':   # a save asked of an X4 that is gone now never comes
            watch.phase = 'failed'
        if watch.stopped is None:
            watch.stopped = 'exit'    # no client here to wait for: the players hear it at once
        if self.asked != 'STOP':
            self.fell_counted = self.may_again('its X4 is gone')
            if not self.fell_counted:
                return
        if not watch.restart():
            self.log('server: this game has no save yet to go on from')

    def over(self, result):
        """The session's end (netlobby.play_session, before anything of a next round): a stop has none. The result, changed."""
        saved = result.get('rejoin') or {}
        if self.asked and saved.get('save_id'):
            self.record['ended'] = 'stopped' if self.asked == 'STOP' else ''
            self.answer('stopped' if self.asked == 'STOP' else 'restarts', Path(str(saved.get('save') or '')).name)
            self.restarted = self.asked == 'RESTART'
        if self.asked == 'STOP':
            result.pop('rejoin', None)
            self.done = True
            progress.event('stopped')   # else its window said for 15 minutes that X4 Online stopped before the game was back
            name = Path(str(saved.get('save') or '-')).name
            self.log(f'server: stopped as asked; the game goes on from {name} at the next start')
        return result

    def answer(self, what, save=''):
        self.record['answer'] = {'word': self.asked, 'what': what, 'save': save, 'at': self.clock()}
        self.write()

    # ---- the next start ----
    def options(self, o, log=None):
        """The lobby's options that go on with this lane's last game from its newest save, or None: no game, or no save."""
        from . import rejoin, serverplaces
        record = self.record or read_record(self.state, self.lane)
        if record is None:
            return None
        info = serverplaces.info_left(dict(record['info'], server=True))
        slots, wished = int(info.get('players') or 0), int(self.shape.get('slots') or 0)
        if wished and wished != slots:
            # 27 Dec: a game of 2 that went on with 3 let nobody in (the join package does not name the new place's ship)
            self.log(f'server: this game has {slots} places and keeps them; a game with {wished} begins with --new')
        info.update(players=slots, public=bool(self.shape.get('public', info.get('public'))),
                    name=self.shape.get('name') or info.get('name') or '')
        snapshot = record.get('snapshot')
        e = next((x for x in rejoin.game_saves(record['run_dir'], rejoin.origin_entry(snapshot, log),
                                               rejoin.by_restart(snapshot)) if self.whole(x)), None)
        if e is None:
            self.log('server: the last game has no save to go on from: a new game')
            return None
        self.log(f"server: goes on with the last game from {e['save'].name} "
                 f"(step {e['tick']}, {rejoin.save_when(e, self.clock())})")
        told = {'role': 'host', 'save_id': e['id'], 'save_players': int(e.get('players') or 0)}
        if rejoin.server_opens(info):   # nobody is waited for: who played comes into the running game
            info['open'], told = list(range(2, slots + 1)), {'role': 'host', 'save_id': e['id']}
        else:   # who played loads with it, on his own place (rejoin.played_since), when he is back within START_AFTER_S
            told.update(friends=rejoin.played_since(told, info), never=list(info.get('never') or ()))
        request = rejoin.next_round({'rejoin': told}, info)
        if not rejoin.server_opens(info):
            info = rejoin.next_info({'rejoin': told}, info, self.log)
        return dataclasses.replace(o, request=request, rejoin=info, auto_start=True, start_after=rejoin.START_AFTER_S)

    def whole(self, e):
        """The save's file is the one its record tells of (a cut line can leave half a file): else the one before it is taken."""
        from . import savedgames
        try:
            same = savedgames.file_sha(e['save']) == e['sha256']
        except OSError:
            same = False
        if not same:
            self.log(f"server: {e['save'].name} is damaged: the save before it is taken")
        return same

    def may_again(self, why):
        """True: the game may be started again by itself, and this start is counted."""
        now = self.clock()
        self.again = [t for t in self.again if now - t < AGAIN_WITHIN_S]
        if len(self.again) >= AGAIN_MAX:
            self.log(f'server: {why}: {AGAIN_MAX} starts again within {int(AGAIN_WITHIN_S / 60)} minutes were not enough, '
                     'it ends here. The game goes on from its newest save at the next start.')
            return False
        self.again.append(now)
        self.log(f'server: {why}: started again ({len(self.again)} of {AGAIN_MAX} within {int(AGAIN_WITHIN_S / 60)} minutes)')
        return True

    def once_more(self, o, why, counted=True):
        """The options of the start behind a round's end nobody asked for, or None: too many of them, the server ends. A game
        without a save begins anew. counted=False: the line was gone, no fault of the game. One lost game is one start: what
        poll counted for its X4 is taken back here (28 Dec: a line gone for five minutes took two of the three)."""
        if self.fell_counted and self.again:
            self.again.pop()
        self.fell_counted = False
        return (self.options(o) or dataclasses.replace(o, rejoin=None)) if not counted or self.may_again(why) else None

    def stopped_between(self, of=WORDS):
        """A stop asked while no session runs (the server waits for its line, or a round for its players: netlobby.wait_for_start): the
        last save is already the newest one."""
        if self.word(of) != 'STOP':   # RESTART: it starts again anyway
            return False
        self.asked, self.done = 'STOP', True
        if self.record is not None:
            self.record['ended'] = 'stopped'
            self.answer('stopped')
        self.log('server: stopped as asked; the game goes on from its newest save at the next start')
        return True


def tell_players(options, log=print, client=None):
    """The players of a game whose server went without a word: while the lobby server still runs it, its relay tells their
    launchers that it goes on (the Resync's end word). Without effect once the lobby server has given the game up."""
    from . import masterclient, rejoin
    info = options.rejoin or {}
    if not (info.get('game_id') and info.get('secret') and (client or options.master_url)):
        return False
    try:
        client = client or masterclient.MasterClient(options.master_url)
        word = rejoin.where_word(info.get('code') or '', int(info.get('tcp_port') or 0), info.get('addresses') or ())
        client.resync(info['game_id'], info['secret'], word)
        log('server: the players who are still in the game hear that it goes on')
        return True
    except Exception as error:   # noqa: BLE001 - it ended there already: they look for it by its code
        log(f'server: the lobby server has ended the last game ({type(error).__name__})')
        return False


def wait_for_line(keep, client, sleep=time.sleep):
    """Wait until the lobby server answers (anything at all), or a stop is asked. True: it did not answer at first."""
    from . import masterclient
    gone = False
    while True:
        try:
            client.health()
        except masterclient.MasterError as error:
            if error.code != 'unreachable':
                break
        else:
            break
        if not gone:
            keep.log('server: the lobby server cannot be reached: the game waits for the line (--no-master: a game without it)')
        gone = True
        if keep.stopped_between():
            break
        sleep(LINE_LOOK_S)
    if gone and not keep.done:
        keep.log('server: the lobby server answers again')
    return gone


def run(options, keep, first=True, lobby_run=None, tell=tell_players, sleep=time.sleep, line=wait_for_line):
    """x4ls server: rounds until it is stopped (--stop, Ctrl+C, --timeout), or its game cannot be kept up. first: with this
    lane's last game, when it has one."""
    from . import lobby, masterclient, netkit, netlobby
    lobby_run = lobby_run or lobby.run
    fresh = dataclasses.replace(options, server=keep)
    if not fresh.master_url:
        fresh.master_url = netlobby.master_url(fresh, netkit.Kit(fresh.kit or netkit.kit_root_of_checkout()))

    def no_line():
        """Whether the lobby server did not answer at first; back once it does, or a stop is asked."""
        return bool(fresh.master_url) and line(keep, masterclient.MasterClient(fresh.master_url), sleep=sleep)
    no_line()
    if keep.done:
        return {'outcome': 'closed', 'ended': 'stopped'}
    now = (keep.options(fresh) if first else None) or fresh
    while True:
        if now.rejoin:
            tell(now, keep.log)
        try:
            result = lobby_run(now)
            why = f"the round ended ({result.get('outcome')})"
        except (Exception, SystemExit) as error:   # noqa: BLE001 - a server goes on where a player would read a page
            result = {'outcome': 'failed', 'error': str(error)}
            why = f'the round failed ({type(error).__name__}: {str(error)[:200]})'
        if keep.done or str(result.get('ended') or '').startswith(('Ctrl+C', 'timeout')):
            return result
        gone = no_line()
        if keep.done:
            return dict(result, ended='stopped')
        now = keep.once_more(fresh, why, counted=not gone)
        if now is None:
            return dict(result, outcome='failed')
        sleep(AGAIN_PAUSE_S)
