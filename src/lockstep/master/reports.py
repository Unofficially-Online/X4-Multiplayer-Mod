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
GZIP_MAGIC = b'\x1f\x8b'
RECENT_S = 24 * 3600                # GET .../reports/game/<id> names the reports of the last day
AUTO_KEEP_S = 30 * 86400            # an automatic report is kept 30 days ...
AUTO_BYTES_MAX = 8 << 30            # ... and all of them together at most this much (the oldest go first; whole logs: ~50 MB a game)
RELAY_REPLAY_FILES = frozenset(('native-inputs.jsonl',))
RELAY_FILES = {'desync-status.json': 1 * MIB, 'native-barrier.json': 256 * MIB, 'relay.log': 64 * MIB,
               'native-inputs.jsonl': 256 * MIB}
RELAY_PACK_OVER = 4 * MIB          # a relay file larger than this is kept xz-compressed (<name>.xz)
SAVE_MAX = 512 * MIB               # one deduplicated session-save.xml.gz
SAVE_BYTES_MAX = 16 << 30          # 16 GiB total deduplicated save store (LRU + 30-day pruned in prune_auto)
SAVE_PART_MAX = 8 * MIB + 64 * 1024  # one part of a save/replay upload (launcher sends at most 8 MiB)
SAVE_PARTS_MAX = 64                # 64 * 8 MiB = 512 MiB
SHA256_RE = re.compile(r'[0-9a-f]{64}')
REPLAY_KINDS = {
    'save': (SAVE_MAX, 'session-save.xml.gz', True),
    'journal': (128 * MIB, 'native-inputs.jsonl.xz', False),
    'recipe': (1 * MIB, 'play-recipe.json', False),
    'session': (1 * MIB, 'session.json', False),
    'relay_log': (32 * MIB, 'relay.log.xz', False),
}
REPLAY_SMALL_MAX = 1 * MIB         # play-recipe.json and session.json cap when copying from a relayed game
SAVE_LIST_CAP = 200                # max game/report ids recorded in a save's metadata json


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


def parse_save_check_query(query):
    """(sha256, link) of GET /reports/<code>/save?sha256=<hex>[&link=1], or ReportError."""
    def one(key, default=''):
        values = query.get(key) or [default]
        return str(values[0])
    sha = one('sha256').strip().lower()
    if not SHA256_RE.fullmatch(sha):
        raise ReportError(400, 'bad_request', 'sha256: 64 lowercase hex digits')
    link = one('link', '0').strip()
    if link not in ('0', '1', ''):
        raise ReportError(400, 'bad_request', 'link: 0 or 1')
    return sha, link == '1'


def parse_save_query(query):
    """(kind, index, count, bytes, sha256) of POST /reports/<code>/save, or ReportError."""
    def one(key):
        values = query.get(key) or ['']
        return str(values[0])

    def number(key, low, high):
        text = one(key)
        if not text.isdigit() or not low <= int(text) <= high:
            raise ReportError(400, 'bad_request', f'{key} must be a number from {low} to {high}')
        return int(text)
    kind = one('kind').strip()
    if kind not in REPLAY_KINDS:
        raise ReportError(400, 'bad_request', f'kind: one of {", ".join(REPLAY_KINDS)}')
    max_bytes = REPLAY_KINDS[kind][0]
    count = number('count', 1, SAVE_PARTS_MAX)
    index = number('index', 0, count - 1)
    total = number('bytes', 1, max_bytes)
    whole_sha = one('sha256').strip().lower()
    if not SHA256_RE.fullmatch(whole_sha):
        raise ReportError(400, 'bad_request', 'sha256: 64 lowercase hex digits')
    return kind, index, count, total, whole_sha


def _file_sha256(path):
    digest = hashlib.sha256()
    with Path(path).open('rb') as handle:
        while True:
            block = handle.read(1 << 20)
            if not block:
                break
            digest.update(block)
    return digest.hexdigest()


class ReportStore:
    """The reports folder: new codes, stored uploads, the index, and which slots of a game sent one lately."""

    def __init__(self, folder, bytes_max, clock=time.time, log=print, auto_keep_s=AUTO_KEEP_S,
                 auto_bytes_max=AUTO_BYTES_MAX, save_bytes_max=SAVE_BYTES_MAX):
        self.folder = Path(folder)
        self.bytes_max = bytes_max
        self.auto_keep_s = auto_keep_s
        self.auto_bytes_max = auto_bytes_max
        self.save_bytes_max = save_bytes_max
        self.rows = []             # every index row, oldest first (prune_auto writes the index again from it)
        self.clock = clock
        self.log = log
        self.lock = threading.Lock()
        self.codes = set()
        self.dates = {}            # code -> its date folder
        self.by_game = {}          # game id -> [(time, slot, kind)] of the last day
        self.used = 0
        self.uploading = 0
        self.save_uploading = 0
        self.load()

    @property
    def index_file(self):
        return self.folder / 'index.jsonl'

    @property
    def saves_dir(self):
        return self.folder / 'saves'

    def save_path(self, sha):
        return self.saves_dir / f'{sha}.xml.gz'

    def save_meta_path(self, sha):
        return self.saves_dir / f'{sha}.json'

    def has_save(self, sha):
        sha = str(sha or '').strip().lower()
        return bool(SHA256_RE.fullmatch(sha) and self.save_path(sha).is_file())

    def save_store_bytes(self):
        if not self.saves_dir.is_dir():
            return 0
        total = 0
        for path in self.saves_dir.glob('*.xml.gz'):
            try:
                if path.is_file():
                    total += path.stat().st_size
            except OSError:
                continue
        return total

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
            if row.get('kind') != 'save':
                self.used += int(row.get('size') or 0)
            at = float(row.get('at') or 0)
            if row.get('game') and row.get('kind') not in ('relay', 'log', 'save', 'replay') and now - at < RECENT_S:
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
              extra=None, keep_replay=True):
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
                self.copy_relay(Path(relay_dir), target / 'relay', keep_replay=keep_replay)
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
    def copy_relay(source, dest, keep_replay=True):
        """The master's relay files of the reported game (relay-mode games): what the relay saw, beside the player's
        view. Each file is capped (RELAY_FILES; relay.log: its last part; a larger native-barrier.json is left out) and
        one over RELAY_PACK_OVER is kept xz-compressed as <name>.xz. Replay-only files (native-inputs.jsonl) are copied
        only when keep_replay=True."""
        if not source.is_dir():
            return
        dest.mkdir(parents=True, exist_ok=True)
        for name, cap in RELAY_FILES.items():
            if not keep_replay and name in RELAY_REPLAY_FILES:
                continue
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

    # ---- deduplicated save store and replay bundle endpoints ----
    def _write_json_atomic(self, path, data):
        path = Path(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        part = path.with_name(path.name + f'.{secrets.token_hex(4)}.part')
        part.write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')
        os.replace(part, path)

    def _update_save_meta(self, sha, size, now, game_id='', report_code=''):
        """(Under self.lock.) Update <reports>/saves/<sha>.json metadata with last_at and games/reports."""
        meta_path = self.save_meta_path(sha)
        try:
            meta = json.loads(meta_path.read_text(encoding='utf-8'))
            if not isinstance(meta, dict):
                meta = {}
        except (OSError, ValueError):
            meta = {}
        stamp = round(now)
        games = [str(g) for g in (meta.get('games') or ()) if isinstance(g, str)]
        if game_id and game_id not in games:
            games = (games + [str(game_id)])[-SAVE_LIST_CAP:]
        reps = [str(r) for r in (meta.get('reports') or ()) if isinstance(r, str)]
        if report_code and report_code not in reps:
            reps = (reps + [str(report_code)])[-SAVE_LIST_CAP:]
        updated = {'sha256': sha, 'bytes': int(size),
                   'first_at': int(meta.get('first_at') or stamp),
                   'last_at': stamp, 'games': games, 'reports': reps}
        self._write_json_atomic(meta_path, updated)
        return updated

    def _update_replay_bundle(self, target, **updates):
        """(Under self.lock.) Merge fields into <target>/replay-bundle.json."""
        bundle_path = Path(target) / 'replay-bundle.json'
        try:
            bundle = json.loads(bundle_path.read_text(encoding='utf-8'))
            if not isinstance(bundle, dict):
                bundle = {}
        except (OSError, ValueError):
            bundle = {}
        base = {'save_sha256': None, 'save_bytes': None, 'recipe': None, 'session': None,
                'journal': None, 'relay_log': None}
        base.update(bundle)
        for key, value in updates.items():
            if value is not None:
                base[key] = value
        self._write_json_atomic(bundle_path, base)
        return base

    def store_save_file(self, src_path, sha=None, game_id='', report_code='', move=False):
        """Validate gzip magic + size, deduplicate into <reports>/saves/<sha>.xml.gz, update <sha>.json.
        Returns (sha, size, already_have). Raises ReportError on invalid gzip, size > SAVE_MAX, or full store."""
        src_path = Path(src_path)
        size = src_path.stat().st_size
        if not 0 < size <= SAVE_MAX:
            raise ReportError(413, 'too_large', f'a save has at most {SAVE_MAX >> 20} MiB')
        with src_path.open('rb') as handle:
            magic = handle.read(2)
        if magic != GZIP_MAGIC:
            raise ReportError(400, 'not_gzip', 'a save must be a gzip file')
        sha = str(sha).strip().lower() if sha else _file_sha256(src_path)
        if not SHA256_RE.fullmatch(sha):
            raise ReportError(400, 'bad_sha256', 'sha256: 64 lowercase hex digits')
        now = self.clock()
        with self.lock:
            self.saves_dir.mkdir(parents=True, exist_ok=True)
            dest = self.save_path(sha)
            if dest.is_file():
                actual_size = dest.stat().st_size
                self._update_save_meta(sha, actual_size, now, game_id=game_id, report_code=report_code)
                if move:
                    src_path.unlink(missing_ok=True)
                return sha, actual_size, True
            if self.save_store_bytes() + size > self.save_bytes_max:
                raise ReportError(503, 'server_full', 'the server save store is full')
            if move:
                os.replace(src_path, dest)
            else:
                tmp = self.saves_dir / f'.{sha}.{secrets.token_hex(4)}.part'
                try:
                    shutil.copyfile(src_path, tmp)
                    os.replace(tmp, dest)
                finally:
                    tmp.unlink(missing_ok=True)
            self._update_save_meta(sha, size, now, game_id=game_id, report_code=report_code)
            return sha, size, False

    def _authenticate_report(self, code, token):
        target = self.folder_of(code)
        if target is None:
            raise ReportError(404, 'not_found', 'no such report')
        meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
        if not meta.get('log_token') or not secrets.compare_digest(str(meta['log_token']), str(token or '')):
            raise ReportError(403, 'forbidden', 'only the sender of a report adds its replay files')
        return target, meta

    def _link_existing_save(self, code, target, sha):
        """(Under self.lock.) Link an already-stored deduplicated save to report R-XXXX."""
        dest = self.save_path(sha)
        if not dest.is_file():
            return None
        size = dest.stat().st_size
        now = self.clock()
        meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
        prev = (meta.get('replay') or {}).get('save') or {}
        already_linked = prev.get('complete') and prev.get('sha256') == sha
        self._update_save_meta(sha, size, now, game_id=meta.get('game', ''), report_code=code)
        self._update_replay_bundle(target, save_sha256=sha, save_bytes=size)
        meta.setdefault('replay', {})['save'] = {'sha256': sha, 'bytes': size, 'already_have': True, 'complete': True}
        (target / 'meta.json').write_text(json.dumps(meta, indent=2) + '\n', encoding='utf-8')
        if not already_linked:
            row = {'code': code, 'at': round(now), 'date': meta.get('date', ''), 'game': meta.get('game', ''),
                   'release': meta.get('release', ''), 'slot': meta.get('slot', 0), 'kind': 'save',
                   'auto': bool(meta.get('auto')), 'size': 0, 'save_bytes': size, 'sha256': sha,
                   'already_have': True}
            with self.index_file.open('a', encoding='utf-8') as index_out:
                index_out.write(json.dumps(row, separators=(',', ':')) + '\n')
            self.rows.append(row)
        return size

    def check_report_save(self, code, token, query):
        """GET /reports/<code>/save?sha256=<hex>[&link=1]: checks whether the deduplicated save store already holds
        sha256; with link=1 and have=True, links R-XXXX/replay-bundle.json to it in one request."""
        sha, link = parse_save_check_query(query)
        target, _meta = self._authenticate_report(code, token)
        have = self.has_save(sha)
        if have and link:
            with self.lock:
                size = self._link_existing_save(code, target, sha)
            if size is not None:
                self.log(f'master: report {code}: linked existing save {sha[:12]} ({size >> 10} KiB)')
                return {'have': True, 'sha256': sha, 'linked': True, 'save_bytes': size}
            have = False
        return {'have': have, 'sha256': sha}

    def check_save_part(self, code, token, length, query):
        """Validate a chunked replay upload part (POST /reports/<code>/save) and reserve room before reading body."""
        kind, index, count, total, whole_sha = parse_save_query(query)
        target, meta = self._authenticate_report(code, token)
        if not 0 < length <= SAVE_PART_MAX:
            raise ReportError(413, 'too_large', f'a replay part has at most {SAVE_PART_MAX >> 10} KiB')
        _max_bytes, filename, is_save = REPLAY_KINDS[kind]
        if is_save and self.has_save(whole_sha):
            return {'code': code, 'target': target, 'kind': kind, 'index': index, 'count': count, 'total': total,
                    'sha256': whole_sha, 'length': length, 'filename': filename, 'is_save': True,
                    'already_have': True, 'done': False}
        replay = meta.get('replay') or {}
        done = bool((replay.get(kind) or {}).get('complete'))
        with self.lock:
            if is_save:
                if not done and self.save_store_bytes() + self.save_uploading + total > self.save_bytes_max:
                    raise ReportError(503, 'server_full', 'the server save store is full')
                self.save_uploading += length
            else:
                if self.used + self.uploading + length > self.bytes_max:
                    raise ReportError(503, 'server_full', 'the server keeps no more reports now')
                self.uploading += length
        return {'code': code, 'target': target, 'kind': kind, 'index': index, 'count': count, 'total': total,
                'sha256': whole_sha, 'length': length, 'filename': filename, 'is_save': is_save,
                'already_have': False, 'done': done}

    def release_save(self, length):
        with self.lock:
            self.save_uploading = max(0, self.save_uploading - length)

    def store_save_part(self, part, stream, length, expect_sha):
        """Receive one part of a replay file; assemble & verify once all parts arrive."""
        code, target, kind = part['code'], part['target'], part['kind']
        index, count, total, whole_sha = part['index'], part['count'], part['total'], part['sha256']
        filename, is_save = part['filename'], part['is_save']
        if part.get('already_have'):
            # Drain body cleanly so HTTP/1.0 peer sees the JSON answer rather than a TCP reset.
            left = length
            while left > 0:
                block = files.read_block(stream, min(files.CHUNK, left))
                if not block:
                    break
                left -= len(block)
            with self.lock:
                size = self._link_existing_save(code, target, whole_sha)
            if size is not None:
                self.log(f'master: report {code}: save {whole_sha[:12]} already stored ({size >> 10} KiB), linked')
                return {'code': code, 'kind': 'save', 'already_have': True, 'complete': True}
            raise ReportError(404, 'not_found', 'the save was pruned; upload again')
        folder = target / 'replay'
        try:
            try:
                received = files.receive(stream, length, self.folder / '.incoming', expect_sha)
            except files.UploadError as error:
                raise ReportError(error.status, error.code, error.why) from None
            piece = folder / f'.{filename}.part{index}'
            piece.parent.mkdir(parents=True, exist_ok=True)
            os.replace(received, piece)
        finally:
            if is_save:
                self.release_save(length)
            else:
                self.release(length)
        if part['done']:
            (folder / f'.{filename}.part{index}').unlink(missing_ok=True)
            return {'code': code, 'kind': kind, 'index': index, 'have': count, 'count': count, 'complete': True}
        parts = [folder / f'.{filename}.part{number}' for number in range(count)]
        have = sum(p.is_file() for p in parts)
        if have < count:
            return {'code': code, 'kind': kind, 'index': index, 'have': have, 'count': count, 'complete': False}
        whole = folder / f'.{filename}.{secrets.token_hex(4)}.whole'
        digest, size = hashlib.sha256(), 0
        try:
            with whole.open('wb') as out:
                for p in parts:
                    with p.open('rb') as src:
                        while True:
                            block = src.read(files.CHUNK)
                            if not block:
                                break
                            out.write(block)
                            digest.update(block)
                            size += len(block)
            for p in parts:
                p.unlink(missing_ok=True)
            if size != total or digest.hexdigest() != whole_sha:
                whole.unlink(missing_ok=True)
                raise ReportError(400, 'bad_save', 'the parts do not make the file')
            now = self.clock()
            if is_save:
                meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
                sha, stored_size, already = self.store_save_file(whole, sha=whole_sha, game_id=meta.get('game', ''),
                                                                 report_code=code, move=True)
                with self.lock:
                    meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
                    meta.setdefault('replay', {})['save'] = {'sha256': sha, 'bytes': stored_size,
                                                             'already_have': already, 'complete': True}
                    (target / 'meta.json').write_text(json.dumps(meta, indent=2) + '\n', encoding='utf-8')
                    self._update_replay_bundle(target, save_sha256=sha, save_bytes=stored_size)
                    row = {'code': code, 'at': round(now), 'date': meta.get('date', ''), 'game': meta.get('game', ''),
                           'release': meta.get('release', ''), 'slot': meta.get('slot', 0), 'kind': 'save',
                           'auto': bool(meta.get('auto')), 'size': 0 if already else stored_size,
                           'save_bytes': stored_size, 'sha256': sha, 'already_have': already}
                    with self.index_file.open('a', encoding='utf-8') as index_out:
                        index_out.write(json.dumps(row, separators=(',', ':')) + '\n')
                    self.rows.append(row)
                self.log(f'master: report {code}: save {sha[:12]} stored ({stored_size >> 10} KiB in {count} part(s)'
                         + (', deduplicated)' if already else ')'))
                return {'code': code, 'kind': 'save', 'index': index, 'have': count, 'count': count,
                        'already_have': already, 'complete': True}
            final_path = folder / filename
            os.replace(whole, final_path)
            rel_name = f'replay/{filename}'
            with self.lock:
                meta = json.loads((target / 'meta.json').read_text(encoding='utf-8'))
                meta.setdefault('replay', {})[kind] = {'file': rel_name, 'bytes': total, 'sha256': whole_sha,
                                                       'parts': count, 'complete': True}
                (target / 'meta.json').write_text(json.dumps(meta, indent=2) + '\n', encoding='utf-8')
                self._update_replay_bundle(target, **{kind: rel_name})
                row = {'code': code, 'at': round(now), 'date': meta.get('date', ''), 'game': meta.get('game', ''),
                       'release': meta.get('release', ''), 'slot': meta.get('slot', 0), 'kind': 'replay',
                       'replay_kind': kind, 'auto': bool(meta.get('auto')), 'size': total, 'sha256': whole_sha}
                with self.index_file.open('a', encoding='utf-8') as index_out:
                    index_out.write(json.dumps(row, separators=(',', ':')) + '\n')
                self.rows.append(row)
                self.used += total
            self.log(f'master: report {code}: replay {kind} stored ({total >> 10} KiB in {count} part(s))')
            return {'code': code, 'kind': kind, 'index': index, 'have': count, 'count': count, 'complete': True}
        finally:
            whole.unlink(missing_ok=True)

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

    def prune_saves(self, now=None):
        """Prune deduplicated saves older than auto_keep_s (by last_at) and LRU while total exceeds save_bytes_max."""
        now = self.clock() if now is None else now
        if not self.saves_dir.is_dir():
            return 0
        with self.lock:
            items = []
            for path in self.saves_dir.glob('*.xml.gz'):
                try:
                    if not path.is_file():
                        continue
                    sha = path.name[:-len('.xml.gz')]
                    size = path.stat().st_size
                    meta_path = self.save_meta_path(sha)
                    last_at = None
                    try:
                        meta = json.loads(meta_path.read_text(encoding='utf-8'))
                        if isinstance(meta, dict) and meta.get('last_at') is not None:
                            last_at = float(meta['last_at'])
                    except (OSError, ValueError):
                        pass
                    if last_at is None:
                        last_at = path.stat().st_mtime
                    items.append((last_at, sha, size, path, meta_path))
                except OSError:
                    continue
            items.sort(key=lambda item: (item[0], item[1]))   # oldest last_at first (LRU)
            total = sum(item[2] for item in items)
            gone = []
            for item in items:
                last_at, _sha, size, _path, _meta_path = item
                old = now - last_at > self.auto_keep_s
                if old or total > self.save_bytes_max:
                    gone.append(item)
                    total -= size
            for _last_at, _sha, _size, path, meta_path in gone:
                path.unlink(missing_ok=True)
                meta_path.unlink(missing_ok=True)
        if gone:
            self.log(f'master: {len(gone)} deduplicated save(s) pruned')
        return len(gone)

    def prune_auto(self):
        """Automatic reports older than auto_keep_s go, and the oldest ones while all of them together take more than
        auto_bytes_max (a report a player sent by hand is kept). Deduplicated saves are also pruned by age and LRU cap
        (save_bytes_max). The index is written again without pruned reports."""
        now = self.clock()
        codes = set()
        gone = []
        with self.lock:
            autos = [row for row in self.rows if row.get('auto') and row.get('kind') != 'save']
            total = sum(int(row.get('size') or 0) for row in autos)
            for row in autos:   # oldest first
                old = now - float(row.get('at') or 0) > self.auto_keep_s
                if old or total > self.auto_bytes_max:
                    gone.append(row)
                    total -= int(row.get('size') or 0)
            if gone:
                codes = {row['code'] for row in gone}
                self.used -= sum(int(row.get('size') or 0) for row in self.rows
                                 if row['code'] in codes and row.get('kind') != 'save')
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
        if codes:
            self.log(f'master: {len(codes)} automatic report(s) pruned')
        pruned_saves = self.prune_saves(now)
        return len(codes) + pruned_saves

    @staticmethod
    def _find_game_file(name, game_dir, game_files):
        """Locate a game session file (path, sha256_or_none) from game_files mapping or game_dir."""
        if isinstance(game_files, dict) and name in game_files:
            stored = game_files[name]
            path = Path(getattr(stored, 'path', stored))
            sha = getattr(stored, 'sha256', None)
            if path.is_file():
                return path, sha
        if game_dir is not None:
            base = Path(game_dir)
            for candidate in (base / name, base / 'files' / name):
                if candidate.is_file():
                    return candidate, None
        return None, None

    def keep_relay(self, game_id, release, relay_dir, players=0, step=None, status=None,
                   game_dir=None, keep_replay=True, game_files=None):
        """A relay-mode game is over: the master's own relay files (relay.log, native-barrier.json, desync-status.json,
        and when keep_replay=True native-inputs.jsonl) are kept as G-<game id> beside the players' reports, whether or
        not anybody sent one, and pruned as the automatic reports are. When keep_replay=True and game_dir / game_files
        provide session-save.xml.gz, play-recipe.json, session.json, the save is deduplicated into <reports>/saves/ and
        replay-bundle.json is written. Returns the folder, or None (no files, or no room)."""
        if not GAME_ID.fullmatch(game_id or '') or not Path(relay_dir).is_dir():
            return None
        code = f'G-{game_id}'
        if not RELAY_CODE.fullmatch(code):
            return None
        now = self.clock()
        date = time.strftime('%Y-%m-%d', time.gmtime(now))
        target = self.folder / date / code
        self.copy_relay(Path(relay_dir), target, keep_replay=keep_replay)
        save_sha, save_bytes = None, None
        recipe_rel, session_rel = None, None
        if keep_replay and (game_dir is not None or game_files):
            save_src, known_sha = self._find_game_file('session-save.xml.gz', game_dir, game_files)
            if save_src is not None:
                try:
                    save_sha, save_bytes, already = self.store_save_file(save_src, sha=known_sha, game_id=game_id,
                                                                         report_code=code, move=False)
                    self.log(f'master: game {game_id}: save {save_sha[:12]} '
                             + ('deduplicated' if already else f'kept ({save_bytes >> 10} KiB)'))
                except (ReportError, OSError) as error:
                    self.log(f'master: game {game_id}: save not kept ({error})')
            replay_dir = target / 'replay'
            for fname, key in (('play-recipe.json', 'recipe'), ('session.json', 'session')):
                src, _sha = self._find_game_file(fname, game_dir, game_files)
                if src is not None:
                    try:
                        if 0 < src.stat().st_size <= REPLAY_SMALL_MAX:
                            replay_dir.mkdir(parents=True, exist_ok=True)
                            shutil.copyfile(src, replay_dir / fname)
                            if key == 'recipe':
                                recipe_rel = f'replay/{fname}'
                            else:
                                session_rel = f'replay/{fname}'
                    except OSError:
                        pass
        journal_rel = ('native-inputs.jsonl.xz' if (target / 'native-inputs.jsonl.xz').is_file()
                       else ('native-inputs.jsonl' if (target / 'native-inputs.jsonl').is_file() else None))
        relay_log_rel = ('relay.log.xz' if (target / 'relay.log.xz').is_file()
                         else ('relay.log' if (target / 'relay.log').is_file() else None))
        if keep_replay and any((save_sha, recipe_rel, session_rel, journal_rel)):
            with self.lock:
                self._update_replay_bundle(target, save_sha256=save_sha, save_bytes=save_bytes,
                                           recipe=recipe_rel, session=session_rel,
                                           journal=journal_rel, relay_log=relay_log_rel)
        size = sum(path.stat().st_size for path in target.rglob('*') if path.is_file()) if target.is_dir() else 0
        if not size:
            shutil.rmtree(target, ignore_errors=True)
            return None
        status = status if isinstance(status, dict) else {}
        row = {'code': code, 'at': round(now), 'date': date, 'game': game_id, 'release': release or '', 'slot': 0,
               'kind': 'relay', 'note': '', 'names': False, 'auto': True, 'size': size, 'sha256': '',
               'players': players, 'step': step, 'desync': bool(status.get('desync')),
               'first_mismatch': status.get('first_mismatch'), 'mismatches': status.get('mismatches')}
        if save_sha:
            row['save_sha256'] = save_sha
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
