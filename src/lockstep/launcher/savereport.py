"""A report at every autosave (docs/NETPLAY.md "Problem reports", "At every autosave"): what is new since the last piece of
this game's report goes to the developers while the game runs, so a game whose PC loses power, whose launcher dies or whose
player just quits has its record up to its last autosave.

ONE report of one game round on one PC. The first piece makes it: a zip of kind 'session' that describes the PC, the
settings and the session (collect_start: no log, no save, no census record), for which the master answers a code and a
key. Every piece is then one more log of that code (POST /reports/<code>/log, as a report's whole X4 log), named by its
bytes: runs/<run>.<log's sha, 6 digits>.<from>-<to>/client<K>/engine-output.log.xz. It holds the X4 log's rows from the
byte the last piece ended at, whole rows only, and behind them the new rows of the small files beside it (EXTRAS), each
as '[@<file>] <row>'. The game-end report and a desync's second part name the code (follows) and go on from the last
piece's byte. tools/dev/fetch_reports.py lays the pieces together by their bytes: a double one falls out, a hole is named.

Each piece goes through the report's Scrubber (report.py), with the names and addresses the earlier pieces taught it.
The rest goes as soon as this PC's own game has ended (ENDED_ROW: its line was lost, it stopped, its player left): X4 then
waits on its ended page, and the game-end report is made only when the player leaves that page, never if the PC is switched off.
A piece the server did not take is thrown away and never tried again by itself: the next autosave's piece starts at the
same byte. Never in the game's way: made and sent by a launcher thread at the lowest priority, FIRST_S to LAST_S after
the autosave (another moment for each slot), RATE bytes a second at most, at most one in GAP_S, and held while a resync,
a join or a save upload runs or the line's delay grows (LineWatch); after HOLD_MAX_S it is given up."""
from contextlib import contextmanager
from dataclasses import dataclass, field
import hashlib
import lzma
from pathlib import Path
import re
import threading
import time

from . import report

SAVE_ROW = 'NATIVE_GATE PERIODIC_SAVE'          # any row of an autosave (armed, held, saved): no byte goes now
SAVED = re.compile(r'NATIVE_GATE PERIODIC_SAVE saved tick=(\d+) ')
JOIN_ROW = re.compile(r'NATIVE_GATE (?:JOIN_(?!ARMED|EARLY)|PILOT_JOIN_PARK )')   # in this X4's log: another player joins now
ENDED_ROW = re.compile(r'NATIVE_GATE SESSION_ENDED slot=\S+ cause=(?!resync )')   # this X4's game is over (a resync's goes on)
ENDED_S = 20.0                 # the rest goes this long after it: X4 and the launcher have written their last rows by then
GAP_S = 600.0                  # two pieces of a game start at least this long after one another, whatever the interval
FIRST_S, LAST_S = 30.0, 90.0   # behind the autosave: slot 1, slot SLOTS (the others between them)
SLOTS = 8
SAVE_QUIET_S = 20.0            # nothing goes this long after a row of an autosave (its stop is the longest of the game)
RATE = 24 * 1024               # bytes a second, beside the running game: a fifth of a line of 1 Mbit/s
HOLD_MAX_S = 120.0             # a piece held this long in all is given up: the next autosave's has its rows
HOLD_POLL_S = 1.0
JOIN_MAX_S = 600.0             # a join whose end nobody told counts as over after this long ...
JOIN_ROW_S = 90.0              # ... and one this PC knows from its X4's rows alone (no relay here) after this
PIECE_MAX = 16 << 20           # a piece's packed size at most; past it the gate's rows only (report.pack_log)
EXTRA_MAX = 1 << 20            # new rows of one small file in a piece at most (their end)
EXTRAS = ('launcher.log', 'relay.log', 'x4lan-crash.txt')
EXTRA_MARK = '[X4 Online report piece] file={name} from={start} to={end} cut={cut}\n'
NOTE = 'pieces of game {game} run {run} slot {slot}'
SIGNED = 4096                  # the log's first bytes and those before the last piece's end: the same log still

PROBE_GAP_S = 2.0              # the line's delay is asked this often while a piece goes ...
PROBE_WAIT_S = 1.0             # ... and an answer this late counts as grown
GROWN_MS, GROWN_BY = 30.0, 4 / 3   # grown: more than both over the rest value
GROWN_HOLD_S = 6.0             # one late answer holds the piece this long


class Stopped(Exception):
    """This piece goes no further now (the game's end, a desync's report, the player's switch, held too long)."""


def moment(slot):
    """The seconds between an autosave and slot `slot`'s piece."""
    place = min(max(int(slot or 1), 1), SLOTS) - 1
    return FIRST_S + (LAST_S - FIRST_S) * place / (SLOTS - 1)


# ---- what else uses this PC's line ----
_uploads = [0]
_uploads_lock = threading.Lock()


@contextmanager
def upload():
    """A save, a join's files or a session's files leave this PC now: no piece of a report goes beside them."""
    with _uploads_lock:
        _uploads[0] += 1
    try:
        yield
    finally:
        with _uploads_lock:
            _uploads[0] -= 1


def uploading():
    return _uploads[0] > 0


class LineWatch:
    """The delay of this PC's line while a piece goes. ask(): the round trip in ms to the lobby server's echo now, or
    None (no answer in PROBE_WAIT_S). The rest value is the best of three answers before the first byte; without one
    (no echo there) the piece goes at its rate alone."""

    def __init__(self, ask, clock=time.monotonic):
        self.ask = ask
        self.clock = clock
        self.rest = None
        self.asked_at = None
        self.held_until = None
        self.worst = 0.0

    def begin(self):
        answers = [value for value in (self.ask() for _ in range(3)) if value is not None] if self.ask else []
        self.rest = min(answers) if answers else None
        return self.rest

    def grown(self):
        now = self.clock()
        if self.rest is None:
            return False
        if self.asked_at is None or now - self.asked_at >= PROBE_GAP_S:
            value = self.ask()
            now = self.asked_at = self.clock()
            if value is not None:
                self.worst = max(self.worst, value)
            if value is None or (value > self.rest + GROWN_MS and value > self.rest * GROWN_BY):
                self.held_until = now + GROWN_HOLD_S
        return self.held_until is not None and now < self.held_until


# ---- one round's pieces ----
@dataclass
class Pieces:
    """The report of one game round on this PC while the round runs."""
    run: str                                       # the game folder's name
    client: str                                    # client<K>: this PC's X4 in the reports' names
    slot: int = 0
    game: str = ''
    code: str = ''                                 # the master's code and key (the description has gone)
    token: str = ''
    base: int = 0                                  # this round's first byte in the X4 log (an X4 kept from the last round)
    end: int = 0                                   # the X4 log is at the server up to here
    head: str = ''                                 # the log's signature (signature()): the same file still
    extras: dict = field(default_factory=dict)     # small file -> the byte its next rows start at
    ips: list = field(default_factory=list)        # the pseudonyms given so far (report.scrubbed_ips)
    count: int = 0                                 # pieces at the server
    refused: bool = False                          # this server takes no logs (an older release)
    due: float | None = None                       # the running piece's moment (monotonic)
    last_due: float | None = None
    saving_at: float | None = None                 # the last row of an autosave
    join_at: dict = field(default_factory=dict)    # slot (0: this X4's rows) -> when the join began
    held: dict = field(default_factory=dict)       # why -> seconds, of the running piece
    closed: bool = False                           # the round is over: no piece any more
    yielding: bool = False                         # a desync's report goes first
    last_at: float | None = None                   # this X4's game has ended: the rest goes at this moment
    idle: threading.Event = field(default_factory=threading.Event)

    def __post_init__(self):
        self.idle.set()
        self.lock = threading.Lock()

    # the moment
    def saved(self, now):
        """An autosave is written: when its piece goes (the seconds from now), or None: too soon after the last one, or
        that one still goes."""
        with self.lock:
            if self.closed or self.refused or self.due is not None:
                return None
            due = now + moment(self.slot)
            if self.last_due is not None and self.last_due + GAP_S > due:
                if self.last_due + GAP_S > due + LAST_S:
                    return None
                due = self.last_due + GAP_S
            self.due = due
            return due - now

    def ended(self, now):
        """This X4's game has ended: the rest goes ENDED_S from now, whatever GAP_S says. A piece that still waits for its
        moment is that one; behind one on its way the rest follows (over). True: a new thread is needed."""
        with self.lock:
            if self.closed or self.refused or self.last_at is not None:
                return False
            self.last_at = now + ENDED_S
            if self.due is None:
                self.due = self.last_at
                return True
            if self.idle.is_set():
                self.due = min(self.due, self.last_at)
            return False

    def over(self):
        """The running piece is done with. True: the rest is still to go, at `due`."""
        with self.lock:
            self.last_due, self.due = self.due, None
            self.held = {}
            if self.last_at is None or self.last_due >= self.last_at or self.closed or self.refused:
                return False
            self.due = self.last_at
            return True

    def stop(self, wait=0.0, close=False):
        """The piece on its way goes no further (its rows wait for the next one). close: for good. True once it stopped."""
        self.closed = self.closed or close
        self.yielding = True
        return self.idle.wait(wait)

    def go_on(self):
        self.yielding = False

    # what holds it
    def join_row(self, slot, state, now):
        """The relay's row of a join (rejoin.RELAY_JOIN, on the PC that runs the relay): it runs until 'joined' or
        'failed'. slot 0: a row of this PC's X4 (JOIN_ROW), whose first one counts."""
        began = self.join_at.get(slot)
        if state in ('joined', 'failed'):
            self.join_at.pop(slot, None)
        elif began is None or now - began >= JOIN_MAX_S:
            self.join_at[slot] = now

    def busy(self, now):
        if self.saving_at is not None and now - self.saving_at < SAVE_QUIET_S:
            return 'autosave'
        if any(now - began < (JOIN_MAX_S if slot else JOIN_ROW_S) for slot, began in list(self.join_at.items())):
            return 'join'
        return 'upload' if uploading() else ''

    # where the log goes on
    def match(self, path):
        """The byte the X4 log `path` goes on at: where the last piece ended when it is that log still, else None."""
        return self.end if self.head and signature(path, self.end) == self.head else None

    def forget(self):
        """The server threw this report away: the next piece makes a new one, from the round's first byte on."""
        self.code = self.token = self.head = ''
        self.end, self.count, self.extras = 0, 0, {}

    def went(self, path, end):
        """Another report (a desync's second part) has the X4 log `path` up to `end`."""
        self.end, self.head = end, signature(path, end)

    def rest(self, logs, run_dir=None):
        """report.report_logs' logs with this PC's X4 log from the last piece on. After a resync that started X4 again the
        running log is another one: the ended round's own log is then the game folder's copy."""
        out, found = [], False
        for name, path, start in logs:
            at = self.match(path) if name.split('/')[-2] == self.client else None
            if at is not None:
                found, start = True, max(start, at)
            if Path(path).stat().st_size > start:
                out.append((name, path, start))
        own = Path(run_dir) / self.client / report.LOG_NAME if run_dir else None
        at = self.match(own) if not found and own is not None and own.is_file() else None
        if at is not None:   # what runs now is the next round's log: its own pieces and report have it
            out = [item for item in out if item[0].split('/')[-2] != self.client]
            if own.stat().st_size > at:
                out.append((f'runs/{self.run}/{self.client}/{report.LOG_NAME}', own, at))
        return out


def signature(path, end):
    """The log's first bytes and the ones before `end`: an X4 started again writes another log at the same path."""
    try:
        with Path(path).open('rb') as handle:
            digest = hashlib.sha256(handle.read(min(SIGNED, end)))
            handle.seek(max(0, end - SIGNED))
            tail = handle.read(min(SIGNED, end))
    except OSError:
        return ''
    if len(tail) < min(SIGNED, end):   # shorter than the last piece's end
        return ''
    digest.update(tail)
    return digest.hexdigest()


# ---- the description, once ----
def collect_start(sources, out_zip, meta, scrubber):
    """The report's zip: the PC, the settings and the session (report.add_machine) and summary.json. Returns the
    Manifest."""
    bundle = report.Bundle(out_zip, scrubber, report.DESYNC_PART_MAX)
    report.add_machine(bundle, sources, meta)
    bundle.manifest.runs.append(meta['run'])
    return bundle.finish(meta, summary=report.report_summary(bundle, sources, meta))


def pack_extras(files, starts, scrubber):
    """(text, {name: end}): the new whole rows of the small files [(name, path)], each row behind its file's name."""
    out, ends = [], {}
    for name, path in files:
        start = int(starts.get(name, 0))
        try:
            size = Path(path).stat().st_size
            if size < start:       # written anew
                start = 0
            begin = max(start, size - EXTRA_MAX)
            with Path(path).open('rb') as handle:
                handle.seek(begin)
                data = handle.read(size - begin)
        except OSError:
            continue
        if begin > start:          # the middle left out: from a row's start on
            begin += data.find(b'\n') + 1
            data = data[data.find(b'\n') + 1:]
        data = data[:data.rfind(b'\n') + 1]
        if not data:
            continue
        ends[name] = begin + len(data)
        text = scrubber.apply(data.decode('utf-8', 'replace'))
        out.append(EXTRA_MARK.format(name=name, start=begin, end=ends[name], cut=begin - start))
        out += [f'[@{name}] {row}\n' for row in text.split('\n')[:-1]]
    return ''.join(out), ends


def learn_names(files, scrubber):
    """The players' names the small files tell, before the first byte of the round is cleaned: the game still runs, and a
    launcher started anew may know a name from its own rows only."""
    for _name, path in files:
        report.learn_file(scrubber, path, pause=report.LEARN_PAUSE_S)


def pack(pieces, log_path, files, out, scrubber):
    """The next piece into `out`: {name, start, end, raw, lines, mode, bytes, sha256, parts, extras}, or None (nothing
    new). Nothing of `pieces` changes: done() does it once the server has the piece."""
    out = Path(out)
    start = pieces.match(log_path)
    if start is None:   # the round's first piece, or an X4 that started again and writes a new log
        start = 0 if pieces.head else pieces.base
    learn_names(files, scrubber)
    info = report.pack_log(log_path, out, scrubber, start=start, cap=PIECE_MAX)
    if info['end'] <= start:
        out.unlink(missing_ok=True)
        return None
    text, ends = pack_extras(files, pieces.extras, scrubber)
    if text:   # an xz of its own behind the log's: xz files one after the other are one file to every reader
        with out.open('ab') as handle:
            handle.write(lzma.compress(text.encode('utf-8'), format=lzma.FORMAT_XZ, preset=report.LOG_PRESET))
    data = out.read_bytes()
    log_sha = signature(log_path, min(info['end'], SIGNED))[:6]
    info.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest(), extras=ends,
                parts=max(1, -(-len(data) // report.LOG_PART_MAX)), head=signature(log_path, info['end']),
                name=f'runs/{pieces.run}.{log_sha}.{info["start"]}-{info["end"]}/{pieces.client}/{report.LOG_NAME}.xz')
    return info


def send(pieces, path, info, master, hold=None, rate=RATE):
    """The packed piece to the master; MasterError when it is not taken, Stopped when `hold` says so. The master puts the
    parts together and answers complete at the last one."""
    answer = {}
    for index in range(info['parts']):
        offset = index * report.LOG_PART_MAX
        more = {'hold': hold} if hold is not None else {}
        answer = master.send_log_part(pieces.code, pieces.token, info['name'], index, info['parts'], path, offset,
                                      min(report.LOG_PART_MAX, info['bytes'] - offset), info['bytes'], info['sha256'],
                                      info={key: info[key] for key in ('mode', 'start', 'end', 'raw', 'lines')},
                                      rate=rate, **more)
    return bool(answer.get('complete', True))


def done(pieces, info, scrubber):
    """The server has the piece: the next one starts where it ended."""
    pieces.end, pieces.head = info['end'], info['head']
    pieces.extras.update(info['extras'])
    pieces.ips = report.scrubbed_ips(scrubber)
    pieces.count += 1


# ---- the launcher's thread of one piece ----
class Gate:
    """Asked before every block of the piece (masterclient.Throttled's hold): '' (go on), why it waits, or Stopped."""

    def __init__(self, flow, pieces, clock):
        self.flow, self.pieces, self.clock = flow, pieces, clock
        self.watch = None
        self.last = None

    def __call__(self):
        from . import rejoin
        pieces, now = self.pieces, self.clock()
        if self.last is not None and self.last[1]:
            pieces.held[self.last[1]] = pieces.held.get(self.last[1], 0.0) + now - self.last[0]
        self.last = None
        if pieces.closed:
            raise Stopped('the round is over: its report has the rest')
        if pieces.yielding:
            raise Stopped('a desync report goes first')
        if not self.flow.report_settings.get('auto'):
            raise Stopped('sending is switched off')
        if sum(pieces.held.values()) > HOLD_MAX_S:
            raise Stopped('held too long: ' + held_text(pieces))
        why = 'resync' if rejoin.resync_heard() else pieces.busy(now)
        if not why and self.watch is not None and self.watch.grown():
            why = 'delay'
        self.last = (now, why)
        return why


def held_text(pieces):
    return ', '.join(f'{why} {seconds:.0f} s' for why, seconds in sorted(pieces.held.items()) if seconds >= 0.5) or 'no wait'


def run(flow, pieces, clock=time.monotonic, sleep=time.sleep):
    """The thread of one piece (netplay.Flow.piece_thread starts it): waits for its moment, makes it and sends it, and the
    rest behind it when this X4's game ended meanwhile. What does not go now goes with the next autosave's piece or the
    game-end report."""
    report.low_priority()
    while turn(flow, pieces, clock, sleep):
        pass


def turn(flow, pieces, clock, sleep):
    """One piece at its moment. True: the rest is still to go."""
    again = False
    try:
        while not pieces.closed and clock() < pieces.due:
            sleep(min(HOLD_POLL_S, max(0.0, pieces.due - clock())))
        pieces.idle.clear()
        one_piece(flow, pieces, clock, sleep)
    except Stopped as stopped:
        flow.log(f'netplay: report at autosave: no piece now ({stopped})')
    except Exception as error:   # noqa: BLE001 - a report never disturbs the game
        if getattr(error, 'code', '') in report.LOG_FINAL_CODES:   # the server has this report no more, nor its pieces
            pieces.forget()
        flow.log(f'netplay: report at autosave: no piece now ({type(error).__name__}: {error}): the next one has its rows')
    finally:
        again = pieces.over()
        pieces.idle.set()
    return again


def one_piece(flow, pieces, clock, sleep):
    sources = flow.report_sources()
    if sources is None or flow.auto_refused():
        return
    gate = Gate(flow, pieces, clock)
    while gate():
        sleep(HOLD_POLL_S)
    name = f'{pieces.client}/{report.LOG_NAME}'
    log_path = dict(sources.live).get(name)
    if log_path is None or not Path(log_path).is_file():
        return
    master, note = flow.master()
    if master is None:
        raise Stopped(note or 'no master server')
    gate.watch = LineWatch(flow.line_echo(master), clock)
    gate.watch.begin()
    names = flow.report_name_on()
    meta = flow.attach_report_identity({
        'release': flow.config.release, 'game': pieces.game, 'slot': pieces.slot, 'kind': 'session', 'phase': 'session',
        'note': NOTE.format(game=pieces.game or '-', run=pieces.run, slot=pieces.slot), 'run': pieces.run, 'pieces': True})
    keep = report.master_addresses(flow.config.master_url or '')
    scrubber = report.seeded(report.this_pc_scrubber(
        keep_ips=keep, keep_usernames=names, extra_players=[meta.get('player'), meta.get('steam_user')] if names else ()),
        flow.report_ips(pieces))
    folder = Path(sources.local) / 'reports'
    folder.mkdir(parents=True, exist_ok=True)
    out = folder / f'piece-{pieces.run}-{pieces.client}.tmp'
    began = clock()
    try:
        run_dir, live = Path(sources.runs) / pieces.run, dict(sources.live)
        files = [(extra, live.get(f'{pieces.client}/{extra}') or run_dir / extra) for extra in EXTRAS]
        if not pieces.code:
            if not pieces.head:
                pieces.base = int(dict(sources.live_from).get(name, 0))
            learn_names([*files, (name, log_path)], scrubber)
            manifest = collect_start(sources, out, {**meta, 'auto': True, 'from': pieces.base}, scrubber)
            # without the game's id in the master's own field: with it every other player's page would say that this
            # player sent a problem report, and the master would copy a relayed game's files into it while it runs
            answer = report.send_with(master, out, {**meta, 'game': ''}, auto=True, rate=RATE, hold=gate)
            pieces.code, pieces.token = str(answer.get('code') or ''), str(answer.get('log_token') or '')
            pieces.ips = report.scrubbed_ips(scrubber)
            flow.log(f'netplay: report at autosave: this round is {pieces.code} ({manifest.zip_bytes >> 10} KB, '
                     f'the PC and its settings); its log follows in pieces')
            if not pieces.token:
                pieces.refused = True
                raise Stopped('the server takes no logs (an older release)')
        info = pack(pieces, log_path, files, out, scrubber)
        if info is None:
            return
        if not send(pieces, out, info, master, hold=gate):
            raise OSError('the server did not put the piece together')
        done(pieces, info, scrubber)
        flow.log(f'netplay: report at autosave: piece {pieces.count} of {pieces.code}: log bytes {info["start"]} to '
                 f'{info["end"]} ({info["bytes"] >> 10} KB, {info["mode"]}), {clock() - began:.0f} s, held: '
                 f'{held_text(pieces)}, line at rest {gate.watch.rest or 0:.0f} ms, worst {gate.watch.worst:.0f} ms')
    finally:
        out.unlink(missing_ok=True)
