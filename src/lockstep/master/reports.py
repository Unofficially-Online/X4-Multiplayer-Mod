"""Problem reports on the master (docs/NETPLAY.md, "Problem reports"): the zips players send with the page's Send report.

A report is a zip the player's launcher made (lockstep.launcher.report: text logs and small JSON, personal data
removed, at most 20 MiB). The master stores the bytes and never opens the zip: it checks the size, the SHA-256 the
upload names and the zip's first bytes, and keeps what the query says about it (game id, release, slot, why, the
player's short note) beside it:

    <data>/reports/<YYYY-MM-DD>/<code>/report.zip   the player's zip
    <data>/reports/<YYYY-MM-DD>/<code>/meta.json    code, time, game, release, slot, kind, note, size, sha256
    <data>/reports/<YYYY-MM-DD>/<code>/relay/       the master's own relay files of that game, when it relayed it
    <data>/reports/index.jsonl                      one meta row per report (tools/dev/fetch_reports.py reads it)

There is no listing of reports over HTTP. The only question anyone may ask is whether a game has reports (which slots
sent one in the last day), so that the other players of that game are offered to send theirs; it names no code. The
sender's address is not stored. Reports survive a restart of the master (games do not)."""
from dataclasses import dataclass
import hashlib
import json
import lzma
import os
from pathlib import Path
import re
import secrets
import shutil
import threading
import time
import unicodedata

from . import files

MIB = 1 << 20
REPORT_MAX = 20 * MIB
NOTE_MAX = 300                     # characters of the player's note (the page sends at most 150 bytes)
PLAYER_CHARS = 24                  # the player's display / Steam name (matches playername.NAME_CHARS)
PLAYER_BYTES = 40                  # matches playername.NAME_BYTES
NOT_IN_PLAYER = set('|{}\\"')
CODE_ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'   # no I, O, 0, 1: read aloud and typed without mix-ups
CODE = re.compile(r'R-[A-HJ-NP-Z2-9]{4}')
RELAY_CODE = re.compile(r'G-[0-9a-f]{16}')   # a relayed game's own files (keep_relay), one per game
KINDS = ('manual', 'error', 'ended', 'desync', 'session', 'stop', 'crash')
GAME_ID = re.compile(r'[0-9a-f]{16}|[A-Za-z0-9_-]{1,64}')   # the master's ids, and a LAN game's own
RELEASE = re.compile(r'[0-9a-z][0-9a-z._-]{0,63}')
ZIP_MAGIC = (b'PK\x03\x04', b'PK\x05\x06')   # a zip with files, an empty zip
RECENT_S = 24 * 3600                # GET .../reports/game/<id> names the reports of the last day
AUTO_KEEP_S = 30 * 86400            # an automatic report is kept 30 days ...
AUTO_BYTES_MAX = 8 << 30            # ... and all of them together at most this much (the oldest go first; whole logs: ~50 MB a game)
RELAY_FILES = {'desync-status.json': 1 * MIB, 'native-barrier.json': 256 * MIB, 'relay.log': 64 * MIB}
RELAY_PACK_OVER = 4 * MIB          # a relay file larger than this is kept xz-compressed (<name>.xz)


class ReportError(Exception):
    def __init__(self, status, code, why):
        super().__init__(why)
        self.status = status
        self.code = code
        self.why = why


@dataclass
class ReportMeta:
    code: str
    at: float
    game: str
    release: str
    slot: int
    kind: str
    note: str
    names: bool
    auto: bool
    size: int
    sha256: str
    date: str
    part: int = 0                  # a desync report's part (1: at the desync, 2: the census after it); 0: a whole report
    tick: int | None = None        # the game's first desync step the sender knew of
    player: str = ''               # the reporter's display / Steam username (opt-out; '' when omitted or opted out)
    steam_user: str = ''           # the reporter's Steam PersonaName when known and not opted out
    log_token: str = ''            # the sender's key for the parts of its whole log (meta.json only, never the index)

    def row(self):
        row = {'code': self.code, 'at': round(self.at), 'date': self.date, 'game': self.game, 'release': self.release,
               'slot': self.slot, 'kind': self.kind, 'note': self.note, 'names': self.names, 'auto': self.auto,
               'size': self.size,
               'sha256': self.sha256}
        if self.part:
            row['part'] = self.part
        if self.tick is not None:
            row['tick'] = self.tick
        if self.player:
            row['player'] = self.player
        if self.steam_user:
            row['steam_user'] = self.steam_user
        return row


def clean_note(text):
    """The player's note as stored: printable characters only (newlines become spaces), at most NOTE_MAX."""
    text = ''.join(char if char.isprintable() else ' ' for char in str(text or ''))
    return ' '.join(text.split())[:NOTE_MAX]


def clean_player(text):
    """The reporter's username as stored: printable characters only (no control/bidi/|{}\"), at most PLAYER_CHARS
    characters and PLAYER_BYTES UTF-8 bytes; '' for none."""
    kept = []
    for ch in str(text or ''):
        if ch in NOT_IN_PLAYER:
            continue
        category = unicodedata.category(ch)
        if ch.isspace():
            kept.append(' ')
        elif category[0] != 'C' and category not in ('Zl', 'Zp') and ch.isprintable():
            kept.append(ch)
    name = re.sub(r' +', ' ', ''.join(kept)).strip()[:PLAYER_CHARS].strip()
    return name.encode('utf-8')[:PLAYER_BYTES].decode('utf-8', 'ignore').strip()


def parse_query(query):
    """(game, release, slot, kind, note, names, auto) from the upload's query; ReportError 400 for a bad field."""
    def one(key, default=''):
        values = query.get(key) or [default]
        return str(values[0])
    game = one('game').strip()
    if game and not GAME_ID.fullmatch(game):
        raise ReportError(400, 'bad_request', 'game: a game id')
    release = one('release').strip()
    if not RELEASE.fullmatch(release):
        raise ReportError(400, 'bad_request', 'release: the release id')
    slot_text = one('slot', '0').strip()
    if not slot_text.isdigit() or int(slot_text) > 8:
        raise ReportError(400, 'bad_request', 'slot: 0..8')
    kind = one('kind', 'manual').strip()
    if kind not in KINDS:
        raise ReportError(400, 'bad_request', f'kind: one of {", ".join(KINDS)}')
    names = one('names', '0').strip()
    if names not in ('0', '1'):
        raise ReportError(400, 'bad_request', 'names: 0 or 1')
    auto = one('auto', '0').strip()
    if auto not in ('0', '1'):
        raise ReportError(400, 'bad_request', 'auto: 0 or 1')
    return game, release, int(slot_text), kind, clean_note(one('note')), names == '1', auto == '1'


def parse_extra(query):
    """{part, tick, player, steam_user} of a report's upload (all optional; older launchers send none): part 1..9,
    tick the first desync step, player/steam_user the reporter's display/Steam username (opt-out); ReportError 400
    for bad part/tick."""
    out = {}
    for key, top in (('part', 9), ('tick', 10 ** 9)):
        values = query.get(key)
        if not values:
            continue
        text = str(values[0]).strip()
        value = int(text) if text.isdigit() and len(text) <= 10 else -1
        if value > top or value < (1 if key == 'part' else 0):
            raise ReportError(400, 'bad_request', f'{key}: a whole number up to {top}')
        out[key] = value
    for key in ('player', 'steam_user'):
        vals = query.get(key)
        if vals:
            cleaned = clean_player(vals[0])
            if cleaned:
                out[key] = cleaned
    return out


LOG_PART_MAX = 8 * MIB + 64 * 1024   # one part of a report's whole X4 log (the launcher sends at most 8 MiB)
LOG_MAX = 96 * MIB                   # one whole log, xz (the launcher packs at most 64 MiB, a little more after the flush)
LOGS_MAX = 256 * MIB                 # every whole log of one report (a test rig's report has each client's)
LOG_PARTS_MAX = 16
LOG_NAME = re.compile(r'(?:live|runs/[0-9A-Za-z_-][0-9A-Za-z_.-]{0,79})/client[1-9][0-9]?/engine-output\.log\.xz')
LOG_MODES = ('full', 'rows', 'status', 'status-cut')


def parse_log_query(query):
    """(name, index, count, bytes, sha256, info) of a part of a whole log (POST /reports/<code>/log), or ReportError.
    info: what the launcher says of the log (mode, start, end, raw, lines), kept in meta.json."""
    def one(key):
        values = query.get(key) or ['']
        return str(values[0])

    def number(key, low, high):
        text = one(key)
        if not text.isdigit() or not low <= int(text) <= high:
            raise ReportError(400, 'bad_request', f'{key} must be a number from {low} to {high}')
        return int(text)
    name = one('name')
    if not LOG_NAME.fullmatch(name) or '..' in name:
        raise ReportError(400, 'bad_request', 'name is a client X4 log (live/clientK/engine-output.log.xz, ...)')
    count = number('count', 1, LOG_PARTS_MAX)
    index = number('index', 0, count - 1)
    total = number('bytes', 1, LOG_MAX)
    whole_sha = one('sha256').lower()
    if not re.fullmatch(r'[0-9a-f]{64}', whole_sha):
        raise ReportError(400, 'bad_request', 'sha256 is the whole log\'s SHA-256')
    info = {}
    if one('mode') in LOG_MODES:
        info['mode'] = one('mode')
    for key in ('start', 'end', 'raw', 'lines'):
        if one(key).isdigit() and len(one(key)) <= 13:
            info[key] = int(one(key))
    return name, index, count, total, whole_sha, info


class ReportStore:
    """The reports folder: new codes, stored uploads, the index, and which slots of a game sent one lately."""

    def __init__(self, folder, bytes_max, clock=time.time, log=print, auto_keep_s=AUTO_KEEP_S,
                 auto_bytes_max=AUTO_BYTES_MAX):
        self.folder = Path(folder)
        self.bytes_max = bytes_max
        self.auto_keep_s = auto_keep_s
        self.auto_bytes_max = auto_bytes_max
        self.rows = []             # every index row, oldest first (prune_auto writes the index again from it)
        self.clock = clock
        self.log = log
        self.lock = threading.Lock()
        self.codes = set()
        self.dates = {}            # code -> its date folder
        self.by_game = {}          # game id -> [(time, slot, kind)] of the last day
        self.used = 0
        self.uploading = 0
        self.load()

    @property
    def index_file(self):
        return self.folder / 'index.jsonl'

    def load(self):
        """The codes and recent rows of the index, and the bytes the stored reports take."""
        self.folder.mkdir(parents=True, exist_ok=True)
        now = self.clock()
        try:
            rows = self.index_file.read_text(encoding='utf-8').splitlines()
        except OSError:
            rows = []
        for text in rows:
            try:
                row = json.loads(text)
            except ValueError:
                continue
            if not isinstance(row, dict) or not isinstance(row.get('code'), str):
                continue
            self.codes.add(row['code'])
            if row.get('date'):
                self.dates.setdefault(row['code'], str(row['date']))
            self.rows.append(row)
            self.used += int(row.get('size') or 0)
            at = float(row.get('at') or 0)
            if row.get('game') and row.get('kind') not in ('relay', 'log') and now - at < RECENT_S:
                self.by_game.setdefault(row['game'], []).append((at, int(row.get('slot') or 0), str(row.get('kind') or '')))

    def new_code(self):
        for _ in range(1000):
            code = 'R-' + ''.join(secrets.choice(CODE_ALPHABET) for _ in range(4))
            if code not in self.codes:
                self.codes.add(code)
                return code
        raise ReportError(503, 'server_full', 'no free report code; try again later')

    def reserve(self, length):
        """Room for an upload of `length` bytes, or ReportError (too large, the store is full)."""
        if length > REPORT_MAX:
            raise ReportError(413, 'too_large', f'a report has at most {REPORT_MAX >> 20} MiB')
        if length < 22:
            raise ReportError(400, 'bad_request', 'a report is a zip file')
        with self.lock:
            if self.used + self.uploading + length > self.bytes_max:
                raise ReportError(503, 'server_full', 'the server keeps no more reports now; save it and send it to us')
            self.uploading += length

    def release(self, length):
        with self.lock:
            self.uploading = max(0, self.uploading - length)

    def store(self, stream, length, expect_sha, game, release, slot, kind, note, names, relay_dir=None, auto=False,
              extra=None):
        """Read the upload (reserve() first), keep it under a new code; returns its ReportMeta."""
        partial = self.folder / '.incoming'
        try:
            path = files.receive(stream, length, partial, expect_sha)
        except files.UploadError as error:
            raise ReportError(error.status, error.code, error.why) from None
        try:
            with path.open('rb') as handle:
                head = handle.read(4)
            if head not in ZIP_MAGIC:
                raise ReportError(400, 'not_zip', 'a report is a zip file')
            now = self.clock()
            date = time.strftime('%Y-%m-%d', time.gmtime(now))
            with self.lock:
                code = self.new_code()
            target = self.folder / date / code
            target.mkdir(parents=True, exist_ok=False)
            os.replace(path, target / 'report.zip')
            meta = ReportMeta(code=code, at=now, game=game, release=release, slot=slot, kind=kind, note=note,
                              names=names, auto=auto, size=length, sha256=expect_sha, date=date,
                              part=int((extra or {}).get('part') or 0), tick=(extra or {}).get('tick'),
                              player=clean_player((extra or {}).get('player') or ''),
                              steam_user=clean_player((extra or {}).get('steam_user') or ''),
                              log_token=secrets.token_hex(16))
            (target / 'meta.json').write_text(json.dumps({**meta.row(), 'log_token': meta.log_token}, indent=2) + '\n',
                                              encoding='utf-8')
            if relay_dir is not None:
                self.copy_relay(Path(relay_dir), target / 'relay')
            with self.lock:
                with self.index_file.open('a', encoding='utf-8') as index:
                    index.write(json.dumps(meta.row(), separators=(',', ':')) + '\n')
                self.rows.append(meta.row())
                self.dates[code] = date
                self.used += length
                if game:
                    self.by_game.setdefault(game, []).append((now, slot, kind))
            self.log(f'master: report {code} stored ({length >> 10} KiB, game {game or "-"}, slot {slot}, {kind}'
                     + (f' part {meta.part}' if meta.part else '') + (f' step {meta.tick}' if meta.tick is not None else '')
                     + (f', player {meta.player}' if meta.player else '')
                     + (f', steam {meta.steam_user}' if meta.steam_user and meta.steam_user != meta.player else '')
                     + (', auto)' if auto else ')'))
            return meta
        finally:
            path.unlink(missing_ok=True)

    @staticmethod
    def copy_relay(source, dest):
        """The master's relay files of the reported game (relay-mode games): what the relay saw, beside the player's
        view. Each file is capped (RELAY_FILES; relay.log: its last part; a larger native-barrier.json is left out) and
        one over RELAY_PACK_OVER is kept xz-compressed as <name>.xz."""
        if not source.is_dir():
            return
        dest.mkdir(parents=True, exist_ok=True)
        for name, cap in RELAY_FILES.items():
            path = source / name
            try:
                size = path.stat().st_size
                if size > cap and not name.endswith('.log'):
                    continue
                with path.open('rb') as handle:
                    head = b''
                    if size > cap:
                        handle.seek(size - cap)
                        head = b'[... the first part is left out ...]\n'
                    if min(size, cap) > RELAY_PACK_OVER:
                        with lzma.open(dest / (name + '.xz'), 'wb', preset=1) as out:
                            out.write(head)
                            shutil.copyfileobj(handle, out, 1 << 20)
                    else:
                        (dest / name).write_bytes(head + handle.read())
            except OSError:
                continue

    def folder_of(self, code):
        """The folder of a stored report (R-XXXX), or None."""
        if not CODE.fullmatch(code or ''):
            return None
        with self.lock:
            date = self.dates.get(code)
        folder = self.folder / date / code if date else None
        return folder if folder is not None and (folder / 'meta.json').is_file() else None

    def check_log_part(self, code, token, length, query):
        """A part of a report's whole X4 log (POST /reports/<code>/log, report.pack_log's xz in parts) checked before
        its bytes are read, and room reserved for it: what store_log_part takes, or ReportError."""
        name, index, count, total, whole_sha, info = parse_log_query(query)
        target = self.folder_of(code)
        if target is None:
            raise ReportError(404, 'not_found', 'no such report')
        meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
        if not meta.get('log_token') or not secrets.compare_digest(str(meta['log_token']), str(token or '')):
            raise ReportError(403, 'forbidden', 'only the sender of a report adds its log')
        if not 0 < length <= LOG_PART_MAX:
            raise ReportError(413, 'too_large', f'a part of a log has at most {LOG_PART_MAX >> 10} KiB')
        logs = meta.get('logs') or {}
        done = bool((logs.get(name) or {}).get('complete'))
        if not done and sum(int(item.get('bytes') or 0) for item in logs.values()) + total > LOGS_MAX:
            raise ReportError(413, 'too_large', f'the logs of a report have at most {LOGS_MAX >> 20} MiB')
        with self.lock:
            if self.used + self.uploading + length > self.bytes_max:
                raise ReportError(503, 'server_full', 'the server keeps no more reports now')
            self.uploading += length
        return {'code': code, 'target': target, 'name': name, 'index': index, 'count': count, 'total': total,
                'sha256': whole_sha, 'info': info, 'done': done, 'length': length}

    def store_log_part(self, part, stream, length, expect_sha):
        """The part check_log_part let in: kept as <report>/logs/<name>.part<i>; once every part is there they become
        <name> (checked against the whole log's size and SHA-256), meta.json's 'logs' names it and the index has a row
        of kind 'log' (its bytes count as the report's). Answers {code, name, index, have, count, complete}."""
        code, target, name, index, count = part['code'], part['target'], part['name'], part['index'], part['count']
        total, whole_sha, info = part['total'], part['sha256'], part['info']
        try:
            try:
                path = files.receive(stream, length, self.folder / '.incoming', expect_sha)
            except files.UploadError as error:
                raise ReportError(error.status, error.code, error.why) from None
            folder = target / 'logs'
            piece = folder / f'{name}.part{index}'
            piece.parent.mkdir(parents=True, exist_ok=True)
            os.replace(path, piece)
        finally:
            self.release(length)
        if part['done']:
            (folder / f'{name}.part{index}').unlink(missing_ok=True)
            return {'code': code, 'name': name, 'index': index, 'have': count, 'count': count, 'complete': True}
        parts = [folder / f'{name}.part{number}' for number in range(count)]
        have = sum(path.is_file() for path in parts)
        if have < count:
            return {'code': code, 'name': name, 'index': index, 'have': have, 'count': count, 'complete': False}
        whole = folder / name
        digest, size = hashlib.sha256(), 0
        with whole.open('wb') as out:
            for path in parts:
                data = path.read_bytes()
                out.write(data)
                digest.update(data)
                size += len(data)
        for path in parts:
            path.unlink(missing_ok=True)
        if size != total or digest.hexdigest() != whole_sha:
            whole.unlink(missing_ok=True)
            raise ReportError(400, 'bad_log', 'the parts do not make the log')
        now = self.clock()
        with self.lock:
            meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
            meta.setdefault('logs', {})[name] = {'bytes': total, 'sha256': whole_sha, 'parts': count, **info}
            meta['logs'][name]['complete'] = True
            (target / 'meta.json').write_text(json.dumps(meta, indent=2) + '\n', encoding='utf-8')
            row = {'code': code, 'at': round(now), 'date': meta.get('date', ''), 'game': meta.get('game', ''),
                   'release': meta.get('release', ''), 'slot': meta.get('slot', 0), 'kind': 'log', 'log': name,
                   'auto': bool(meta.get('auto')), 'size': total, 'sha256': whole_sha}
            with self.index_file.open('a', encoding='utf-8') as index_out:
                index_out.write(json.dumps(row, separators=(',', ':')) + '\n')
            self.rows.append(row)
            self.used += total
        self.log(f'master: report {code}: its whole log {name} ({total >> 10} KiB in {count} part(s), '
                 f'{info.get("mode", "?")})')
        return {'code': code, 'name': name, 'index': index, 'have': count, 'count': count, 'complete': True}

    def recent(self, game):
        """The reports of a game in the last day: [{slot, kind, age_s}] (no codes), oldest first."""
        now = self.clock()
        with self.lock:
            rows = [row for row in self.by_game.get(game, []) if now - row[0] < RECENT_S]
            if rows:
                self.by_game[game] = rows
            else:
                self.by_game.pop(game, None)
        return [{'slot': slot, 'kind': kind, 'age_s': int(now - at)} for at, slot, kind in rows]

    def prune(self):
        """Drop games without a report of the last day from memory (the index on disk keeps everything)."""
        now = self.clock()
        with self.lock:
            for game in list(self.by_game):
                rows = [row for row in self.by_game[game] if now - row[0] < RECENT_S]
                if rows:
                    self.by_game[game] = rows
                else:
                    del self.by_game[game]

    def prune_auto(self):
        """Automatic reports older than auto_keep_s go, and the oldest ones while all of them together take more than
        auto_bytes_max (a report a player sent by hand is kept). The index is written again without them."""
        now = self.clock()
        with self.lock:
            autos = [row for row in self.rows if row.get('auto')]
            total = sum(int(row.get('size') or 0) for row in autos)
            gone = []
            for row in autos:   # oldest first
                old = now - float(row.get('at') or 0) > self.auto_keep_s
                if old or total > self.auto_bytes_max:
                    gone.append(row)
                    total -= int(row.get('size') or 0)
            if not gone:
                return 0
            codes = {row['code'] for row in gone}
            self.used -= sum(int(row.get('size') or 0) for row in self.rows if row['code'] in codes)   # its logs too
            self.rows = [row for row in self.rows if row['code'] not in codes]
            for code in codes:
                self.dates.pop(code, None)
            part = self.index_file.with_name('index.jsonl.part')
            with part.open('w', encoding='utf-8') as index:
                for row in self.rows:
                    index.write(json.dumps(row, separators=(',', ':')) + '\n')
            os.replace(part, self.index_file)
        for row in gone:
            folder = self.folder / str(row.get('date') or '') / row['code']
            if (CODE.fullmatch(row['code']) or RELAY_CODE.fullmatch(row['code'])) and folder.is_dir():
                shutil.rmtree(folder, ignore_errors=True)
        self.log(f'master: {len(codes)} automatic report(s) pruned')
        return len(codes)

    def keep_relay(self, game_id, release, relay_dir, players=0, step=None, status=None):
        """A relay-mode game is over: the master's own relay files (relay.log, native-barrier.json, desync-status.json,
        each capped as copy_relay) are kept as G-<game id> beside the players' reports, whether or not anybody sent
        one, and pruned as the automatic reports are. Returns the folder, or None (no files, or no room)."""
        if not GAME_ID.fullmatch(game_id or '') or not Path(relay_dir).is_dir():
            return None
        code = f'G-{game_id}'
        if not RELAY_CODE.fullmatch(code):
            return None
        now = self.clock()
        date = time.strftime('%Y-%m-%d', time.gmtime(now))
        target = self.folder / date / code
        self.copy_relay(Path(relay_dir), target)
        size = sum(path.stat().st_size for path in target.glob('*') if path.is_file()) if target.is_dir() else 0
        if not size:
            shutil.rmtree(target, ignore_errors=True)
            return None
        status = status if isinstance(status, dict) else {}
        row = {'code': code, 'at': round(now), 'date': date, 'game': game_id, 'release': release or '', 'slot': 0,
               'kind': 'relay', 'note': '', 'names': False, 'auto': True, 'size': size, 'sha256': '',
               'players': players, 'step': step, 'desync': bool(status.get('desync')),
               'first_mismatch': status.get('first_mismatch'), 'mismatches': status.get('mismatches')}
        with self.lock:
            if self.used + self.uploading + size > self.bytes_max:
                shutil.rmtree(target, ignore_errors=True)
                self.log(f'master: the relay files of game {game_id} were not kept (the report store is full)')
                return None
            (target / 'meta.json').write_text(json.dumps(row, indent=2) + '\n', encoding='utf-8')
            with self.index_file.open('a', encoding='utf-8') as index:
                index.write(json.dumps(row, separators=(',', ':')) + '\n')
            self.rows.append(row)
            self.used += size
        self.log(f'master: game {game_id}: relay files kept ({size >> 10} KiB)')
        return target
