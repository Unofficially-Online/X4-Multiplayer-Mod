"""x4ls server keeps its game (docs/NETPLAY.md "Headless server"): a stop on request with the game saved, and the same game
again after a crash of X4, of this launcher or of the PC.

- **A word from outside** (`x4ls server --stop` and `--restart` write it to STATE/server-<lane>-request.txt; the running
  session reads it, session.monitor_play). Both are the host's bare /restart (rejoin.Watch.request): every PC saves the game at
  one step and leaves. RESTART: the game goes on at once, as this launcher's next round. STOP: this launcher ends, its X4 with
  it; the next `x4ls server` goes on from that save. A game that cannot be saved is not ended: the server says so and runs on.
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
"""
import dataclasses
import json
import os
from pathlib import Path
import time

from . import serverfiles

AGAIN_MAX, AGAIN_WITHIN_S, AGAIN_PAUSE_S = 3, 1800.0, 15.0
HUNG_S = 600.0       # X4 writes rows at least every few seconds of play; its longest stands are a join's pause (170 s) and a save
LOOK_GAP_S = 60.0    # two looks further apart than this: the PC slept, or this launcher stood; X4 stood with it
LINE_LOOK_S = 30.0   # how often a server without a line asks whether the lobby server answers again
STOP_WAIT_S = 600.0  # x4ls server --stop: the save, the end of every client's session, X4 closed
JOIN_PATIENCE_S = 600.0   # a word waits so long for a player on the way in: one who still catches up hears nothing of the end
SAVE_AT_STOP_S = 60.0     # from the gate's STOP row to the row of X4's ended page, which comes behind X4's word that it saves
BEGUN_STEPS = 300    # and until the server's own game is this far: an X4 asked for a save in its first step loses it (27 Dec)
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


def wait_answer(state, lane, asked_at, limit=STOP_WAIT_S, clock=time.time, sleep=time.sleep):
    """The server's answer to a word asked at asked_at (its record's {word, what, at, save}), or None within limit seconds."""
    until, longer = clock() + limit, JOIN_PATIENCE_S
    while clock() < until:
        answer = (read_record(state, lane) or {}).get('answer')
        if isinstance(answer, dict) and float(answer.get('at') or 0) >= asked_at:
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
        self.runs = list((read_record(state, lane) or {}).get('runs') or [])   # its rounds' folders, oldest first
        self.parts = serverfiles.LogParts()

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
        self.room = room
        self.log_path, self.pid, self.grew, self.looked = log_path, pid, (None, self.clock()), None
        self.parts.began(log_path, pid)
        self.runs = [r for r in self.runs if r != str(run_dir)] + [str(run_dir)]
        origin = rejoin.origin_entry(snapshot, self.log) or {}   # the save this round goes on from
        self.runs = serverfiles.tidy(self.runs, self.log, spare=[snapshot, origin.get('save')])
        self.record = {'format': FORMAT, 'info': {k: v for k, v in info.items() if not callable(v)}, 'run_dir': str(run_dir),
                       'snapshot': str(snapshot or ''), 'ended': '', 'at': self.clock(), 'runs': self.runs}
        self.write()

    def note_room(self):
        """While a game runs its waiting room has the join code, not the game: a start behind a cut line takes the code over from
        there (nethost.code_holder), or the players look for the game under a code nobody has (28 Dec, srv-new-1)."""
        held = self.room() if callable(self.room) else None
        if held and self.record and held != self.record['info'].get('code_holder'):
            self.record['info']['code_holder'] = held
            self.write()

    def write(self):
        try:
            write_atomic(record_path(self.state, self.lane), json.dumps(self.record, indent=1, default=str) + '\n')
        except OSError as error:   # the game is worth more than its record
            self.log(f'server: the record of this game could not be written: {error}')

    def word(self):
        path = request_path(self.state, self.lane)
        try:
            text = path.read_text(encoding='ascii', errors='replace').strip().upper()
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
        if self.asked and not gone and watch.phase in ('failed', 'off', 'cancelled'):
            self.answer('not saved')
            self.log('server: the game could not be saved, so it is not ended: it runs on')
            self.asked = None
        elif not self.asked and not gone:
            self.asked = self.due(self.word(), watch)
            if self.asked:
                self.log('server: asked from outside: ' + ('stop, with the game saved' if self.asked == 'STOP' else
                                                           'the game is saved and started again'))
                watch.request(True, restart=True)   # (a plain Resync may send the players back into the running game: no save)
                watch.save_again(watch.clock())     # nobody pressed the button in X4 that asks for the save: X4 is asked here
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
        if self.asked == 'STOP':
            result.pop('rejoin', None)
            self.done = True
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

    def stopped_between(self):
        """A stop asked while no session runs (the server waits for its line): the last save is already the newest one."""
        if self.word() != 'STOP':   # RESTART: it starts again anyway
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
            keep.log('server: the lobby server cannot be reached: the game waits for the line')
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
        gone = bool(fresh.master_url) and line(keep, masterclient.MasterClient(fresh.master_url), sleep=sleep)
        if keep.done:
            return dict(result, ended='stopped')
        now = keep.once_more(fresh, why, counted=not gone)
        if now is None:
            return dict(result, outcome='failed')
        sleep(AGAIN_PAUSE_S)
