"""Which of a game's mods have program code, for the player's one yes to the host's list (docs/MODS.md "Accept and join"), and
this PC's book of those yeses.

program_in(folder) looks into a mod that lies on this PC and says what in it counts as program code, or None. It is made to
be wrong on the strict side only: whatever it does not know, or cannot read to its end, counts. Everything is looked at here, on
the player's own PC; what the host says of a mod is never asked.
- A folder may hold .xml, catalogues, and pictures, sounds and models whose first bytes are those of their kind; one readme at
  the top. Any other kind counts: Lua, libraries, scripts of Windows, shaders, packed files.
- ui/ and every ui.xml count: X4 loads Lua by them, under whatever name.
- X4's own script language can write a file, call Lua that is already there, and keep values in the player's profile (REACHES): a
  script that does counts. So does an .xml with a DOCTYPE or an ENTITY, or in another writing than UTF-8.
- A catalogue is read as strictly: only the names X4 itself reads, each line in one form, the sizes together the .dat's.

Yeses is this PC's book of them: which mods came by a press of ours (came), and which the player said yes to, by their sum (given).
A mod the player brought here himself is not in it and is not asked about. One of ours with another sum is a new mod."""
import json
import os
import re
import threading
import time
from pathlib import Path

NAME = 'mod-yes.json'
KINDS = {   # the kinds of files that are no program, and how one begins
    '.dds': (b'DDS ',), '.png': (b'\x89PNG\r\n\x1a\n',), '.jpg': (b'\xff\xd8\xff',), '.jpeg': (b'\xff\xd8\xff',), '.bmp': (b'BM',),
    '.gif': (b'GIF8',), '.ogg': (b'OggS',), '.wav': (b'RIFF',), '.webm': (b'\x1aE\xdf\xa3',), '.mkv': (b'\x1aE\xdf\xa3',),
    '.xmf': (b'XUMF',), '.xac': (b'XAC ',)}
TEXTS = ('.xml', '.xsd')
CATALOGS = re.compile(r'(?:ext|subst)_[0-9]{2}')
README = re.compile(r'(?:readme|license|licence|changelog|credits)[a-z0-9_ -]*(?:\.txt|\.md)?')
LINE = re.compile(rb'([^\r\n]+) ([0-9]{1,12}) ([0-9]{1,12}) ([0-9a-f]{32})')
REACHES = re.compile(rb'<(debug_to_file|[a-z_]*lua[a-z_]*|[a-z_]*userdata|[a-z_]*achievement[a-z_]*|[a-z_]*online[a-z_]*)\b', re.I)
DECLARES = re.compile(rb'<!\s*(?:DOCTYPE|ENTITY)', re.I)
WRITING = re.compile(rb'<\?xml[^>]*encoding\s*=\s*["\']([^"\']*)["\']', re.I)
TEXT_BYTES = 64 << 20
FILES = 100_000


def _text(name, data):
    if b'\0' in data or data[:2] in (b'\xff\xfe', b'\xfe\xff'):
        return f'{name}: not in UTF-8'
    told = WRITING.search(data[:400])
    if told and told[1].decode('ascii', 'replace').lower() not in ('utf-8', 'utf8', 'us-ascii', 'ascii'):
        return f'{name}: not in UTF-8'
    if DECLARES.search(data):
        return f'{name}: declares its own words'
    reach = REACHES.search(data)
    return f'{name}: the script action {reach[1].decode("ascii").lower()}' if reach else None


def _one(name, size, read):
    """What counts as program code in the file `name` (of the mod's folder or a catalogue of it), or None. read(n): its first n bytes."""
    low = name.lower().replace('\\', '/')
    parts = low.split('/')
    kind = os.path.splitext(parts[-1])[1]
    if not low.isprintable() or ':' in low or any(part in ('', '.', '..') or part != part.strip(' .') for part in parts):
        return f'{name!r}: not the name of a file X4 reads'
    if parts[0] == 'ui' or parts[-1] == 'ui.xml':
        return f'{name}: a part of the user interface'
    if kind in TEXTS:
        return f'{name}: too long to look at' if size > TEXT_BYTES else _text(name, read(size))
    if kind in KINDS:
        begin = read(16)
        return None if size == 0 or begin.startswith(KINDS[kind]) else f'{name}: not what its name says'
    if len(parts) == 1 and README.fullmatch(low):
        return f'{name}: too long to look at' if size > 1 << 20 else None
    return f'{name}: a kind of file that can be a program'


def _catalog(cat, dat, name):
    with open(cat, 'rb') as file:
        listed = file.read(TEXT_BYTES + 1)
    if len(listed) > TEXT_BYTES:
        return f'{name}: too long to look at'
    place = 0
    with open(dat, 'rb') as data:
        whole = os.fstat(data.fileno()).st_size
        for n, line in enumerate(listed.splitlines(), 1):
            row = LINE.fullmatch(line)
            try:
                inner = row[1].decode('utf-8') if row else ''
            except UnicodeDecodeError:
                row = None
            if row is None or n > FILES:
                return f'{name}: line {n} cannot be read'
            size = int(row[2])
            if place + size > whole:
                return f'{name}: it does not fit its .dat'

            def read(most, at=place, size=size):
                data.seek(at)
                return data.read(min(most, size))
            why = _one(inner, size, read)
            if why:
                return f'{name}, {why}'
            place += size
    return None if place == whole else f'{name}: it does not fit its .dat'


def program_in(folder):
    """What in the mod at `folder` counts as program code (one file and why, for the player and the log), or None: nothing does."""
    from . import game
    folder, count = Path(folder), 0

    def stop(error):
        raise error
    try:
        for root, dirs, names in os.walk(folder, onerror=stop):
            dirs.sort()
            for name in (*dirs, *sorted(names)):
                path = Path(root) / name
                inner = path.relative_to(folder).as_posix()
                count += 1
                if count > FILES:
                    return 'more files than can be looked at'
                if path.is_symlink() or game.is_link_or_reparse(path):
                    return f'{inner}: a link to another place'
                if name in dirs:
                    continue
                stem, kind = os.path.splitext(inner.lower())
                if kind in ('.cat', '.dat', '.sig'):
                    if not CATALOGS.fullmatch(stem.removesuffix('.cat').removesuffix('.dat') if kind == '.sig' else stem):
                        if kind == '.sig' and path.with_suffix('').is_file():
                            continue   # the signature beside another file, which is looked at by itself
                        return f'{inner}: a catalogue X4 does not read by itself'
                    if kind == '.cat':
                        why = _catalog(path, path.with_suffix('.dat'), inner)
                        if why:
                            return why
                    elif kind == '.dat' and not path.with_suffix('.cat').is_file():
                        return f'{inner}: without its catalogue'
                    continue

                def read(most, path=path):
                    with open(path, 'rb') as file:
                        return file.read(most)
                why = _one(inner, path.stat().st_size, read)
                if why:
                    return why
    except (OSError, ValueError) as error:
        return f'it could not be read to its end ({type(error).__name__})'
    return None


def key_of(mod):
    """A mod's own name in the book: its Workshop item, else its folder."""
    item = str(mod.get('workshop') or '')
    return f'item {item}' if item else f"folder {str(mod.get('folder') or '').lower()}"


def source_of(mod):
    """Where a player who lacks it gets it: 'workshop' or 'host'."""
    return 'workshop' if mod.get('workshop') else 'host'


def checked(mod, rows=None):
    """Whether these very files are on our list of mods somebody has looked through ('checked' in known_mods.json: {item or folder,
    sha256}; empty until somebody does)."""
    if rows is None:
        from . import knownmods
        try:
            rows = json.loads(Path(knownmods.FILE).read_text(encoding='utf-8')).get('checked') or []
        except (OSError, ValueError, AttributeError):
            rows = []
    return any(isinstance(row, dict) and row.get('sha256') == mod.get('sha256') and key_of(
        {'workshop': row.get('item'), 'folder': row.get('folder')}) == key_of(mod) for row in rows)


class Yeses:
    """The book (module text), kept in `path`. One that cannot be kept holds for as long as this launcher runs."""

    def __init__(self, path, log=print):
        self.path, self.log, self.lock = Path(path), log, threading.Lock()
        self.came, self.given, self.lost = set(), {}, False
        try:
            data = json.loads(self.path.read_text(encoding='utf-8'))
            self.lost = data.get('lost') is True
            self.came = {str(key) for key in data['came']}
            self.given = {str(key): [str(sha) for sha in shas] for key, shas in data['given'].items()}
        except FileNotFoundError:
            pass
        except (OSError, ValueError, KeyError, TypeError, AttributeError) as error:
            self.came, self.given, self.lost = set(), {}, True   # which mods came by us is not known any more: each is asked about
            self.log(f'mods: the yeses of before could not be read: {type(error).__name__}')

    def keep(self):
        part = self.path.with_name(f'{self.path.name}.{os.getpid()}-{time.time_ns()}.part')
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            part.write_text(json.dumps({'came': sorted(self.came), 'given': self.given, 'lost': self.lost}, indent=1), encoding='utf-8')
            os.replace(part, self.path)
        except OSError as error:
            part.unlink(missing_ok=True)
            self.log(f'mods: the yeses could not be kept: {type(error).__name__}')

    def give(self, wanted, marked):
        """The player's yes to the whole list: kept for each mod with these very files, and each is named in the log."""
        from . import mods
        with self.lock:
            for mod in wanted:
                shas = self.given.setdefault(key_of(mod), [])
                if mod['sha256'] not in shas:
                    shas.append(mod['sha256'])
            self.keep()
        for mod in wanted:
            self.log(f"netplay: MOD_YES {key_of(mod)} version={mod.get('version') or '-'} sha256={mod['sha256']} source={source_of(mod)} "
                     f"program={'yes' if marked.get(mod['folder']) else 'no'} name={mods.clean_text(mod.get('name') or mod['folder'])!r}")

    def coming(self, mods):
        """These are about to come by a press of ours."""
        with self.lock:
            self.came |= {key_of(mod) for mod in mods}
            self.keep()

    def open(self, mod, path, rows=None):
        """What in a mod that lies here at `path`, and came by a press of ours, still wants a yes; None: nothing."""
        key = key_of(mod)
        if not (self.lost or key in self.came) or mod['sha256'] in self.given.get(key, ()) or checked(mod, rows):
            return None
        return program_in(path)


def marks(wanted, problems, local):
    """{folder: bool} for the host's list: marked as a program for the player's one yes (mods.ask_rows). A mod that is here is looked
    into; into one that X4 has still to fetch nobody can look before, so it is marked. None that is on our list."""
    from . import mods
    wrong, items, out = {p['mod']['folder'] for p in problems}, mods.by_item(local), {}
    for mod in wanted:
        mine = items.get(mod['workshop']) if mod.get('workshop') else local.get(mod['folder'])
        out[mod['folder']] = not checked(mod) and (mod['folder'] in wrong or mine is None or program_in(mine['path']) is not None)
    return out


def changed(wanted, problems, local, yeses):
    """The mods of the list that are here by a press of ours, in files with program code that the player has not said yes to (X4's
    sync brought an update meanwhile)."""
    from . import mods
    wrong, items = {p['mod']['folder'] for p in problems}, mods.by_item(local)
    here = [(mod, items.get(mod['workshop']) if mod.get('workshop') else local.get(mod['folder'])) for mod in wanted
            if mod['folder'] not in wrong]
    return [mod for mod, mine in here if mine and yeses.open(mod, mine['path'])]


_books = {}


def book(log=print):
    """This launcher's book."""
    from . import game
    path = game.LOCAL / 'x4ls' / NAME
    if path not in _books:
        _books[path] = Yeses(path, log)
    return _books[path]
