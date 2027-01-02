"""Other X4 mods (extensions) in a multiplayer game: the host picks them, every player runs exactly those (docs/MODS.md).

A MOD here is an extension that is neither an official DLC nor X4 Online's own: a folder of the X4 installation's
extensions/: a mod site's download unpacked there, or a Steam Workshop item. X4 installs Workshop items ITSELF, not Steam
(workshop.py): at each start without -noworkshopsync its Workshop sync downloads every subscribed item (the old
ISteamRemoteStorage way: one file in X4's own archive form) into extensions/ws_<id>, writes id="ws_<id>" and
lastupdate=<Steam's update time> into its content.xml and renames the folder after the item's file name (After the Fall:
extensions/after_the_fall). So an installed Workshop mod is a folder of extensions/ whose content.xml id is ws_<id>; a
folder ws_<id> holding only a content.xml with an error attribute is X4's STUB of an item it could not install (error 6:
a dependency of another mod that is not subscribed). Steam's own steamapps/workshop/content/392160 is read as well but
stays empty for X4. A session never loads anything else: every client runs X4 from a game view whose
extensions/ links only the official DLCs, our extension and the game's mods (game.create_view), its profile enables exactly
those (profile.content_xml), and X4 starts with -noworkshopsync, so the player's other Workshop subscriptions and other
installed mods are off for the session. Nothing of the player's normal X4 setup is changed (their own profile's
content.xml, Steam's subscriptions, X4's extensions folder).

The game's mod list (the record) names each mod by the folder name it has in the view: the host's folder name, for a
Workshop item the name X4's own sync gave it (taken from the item's file, so the same on every PC), with its content.xml id, name and version, its Workshop id
and a content hash: SHA-256 over the sorted relative paths, sizes and SHA-256 of every file of the mod's folder, so the
same mod files give the same hash on every PC. The host's launcher puts the record into its session's recipe; a joiner's
launcher compares it with the mods installed on its PC before X4 starts and either runs the same ones or stops with a
line that names the mod and what to do. With no mod picked, nothing changes (no record, no link, no recipe key).

The ACTIVE mods of this launcher process (the game being hosted or joined) travel in the environment variable
X4LS_GAME_MODS (JSON: the record with each mod's folder on this PC): every view, profile, start catalog and the session
tools started as subprocesses (x4ls new-session's capture) read it from there. A game's own list (activate) stays: what
the host ticked on the Host form is switched on beside it, for the list of starts, only while no game has its own
(activate_ticked): a Continue, a Resync and a join run the mods of the save or of the host, whichever thread is last."""
import contextlib
import hashlib
import json
import os
from pathlib import Path
import re
import threading

from .modname import MOD_NAME

ENV = 'X4LS_GAME_MODS'
BORROWED_ENV = 'X4LS_GAME_MODS_BORROWED'   # '1': what their menus keep is the game's, not this player's (modoptions.py)
APP_ID = '392160'
OWN_EXTENSIONS = frozenset(('x4_lan_lab', 'x4online_menu'))   # X4 Online's own: never a mod of a game
DLC_PREFIX = 'ego_dlc_'
WORKSHOP_PREFIX = 'ws_'
FOLDER_NAME = re.compile(r'[A-Za-z0-9_][A-Za-z0-9_.\- ]{0,79}')
WORKSHOP_ID = re.compile(r'[1-9][0-9]{0,19}')
HASH_CACHE_NAME = 'mod-hashes.json'
LIST_MAX = 32                 # mods of one game at most
TEXT_MAX = 80                 # a mod's name or version in a record
_HEAD_BYTES = 131072        # X4 writes the item's Steam description (up to 8000 characters, escaped) into the tag
_ATTRIBUTE = re.compile(r'''\b([a-z]+)\s*=\s*(?:"([^"]*)"|'([^']*)')''')   # either quote, as XML allows
TEXT_SUFFIXES = frozenset(('.xml', '.xsd', '.lua', '.txt', '.md', '.json', '.csv', '.ini', '.html'))
HASH_FORM = 2   # the content hash's form (cache entries of another form are hashed again)


class ModError(Exception):
    """A mod list or a mod folder that cannot be used."""


# ---- one mod's folder ----

def content_tag(folder):
    """The attributes of a folder's content.xml <content> tag, or None (no content.xml, no tag)."""
    try:
        with open(Path(folder) / 'content.xml', 'rb') as content:
            head = content.read(_HEAD_BYTES).decode('utf-8', 'replace')
    except OSError:
        return None
    tag = re.search(r'<content\b[^>]*>', head)
    if not tag:
        return None
    return {key: unescape(double or single) for key, double, single in _ATTRIBUTE.findall(tag.group(0))}


def unescape(text):
    return (text.replace('&quot;', '"').replace('&apos;', "'").replace('&lt;', '<').replace('&gt;', '>')
            .replace('&amp;', '&'))


def clean_text(text):
    kept = ''.join(ch for ch in str(text or '') if ch.isprintable()).strip()
    return kept[:TEXT_MAX]


def files_of(folder):
    """[(relative posix path, absolute path)] of every file in a mod's folder, sorted; links and junctions inside it are
    not followed (a mod is its own files)."""
    folder = Path(folder)
    out = []
    for root, dirs, names in os.walk(folder, followlinks=False):
        dirs[:] = sorted(d for d in dirs if not os.path.islink(os.path.join(root, d)) and not _reparse(os.path.join(root, d)))
        for name in names:
            path = Path(root) / name
            if path.is_file() and not path.is_symlink():
                out.append((path.relative_to(folder).as_posix(), path))
    return sorted(out)


def _reparse(path):
    from . import game
    return game.is_link_or_reparse(path)


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as source:
        for block in iter(lambda: source.read(1 << 20), b''):
            digest.update(block)
    return digest.hexdigest()


def file_digest(path):
    """(size, sha256) of one file of a mod as the content hash counts it: a loose text file (TEXT_SUFFIXES) with its line
    ends as LF (a copy made through a tool that writes CRLF, a git checkout, is the same mod to X4), any other file as
    it is (catalogs, data, pictures)."""
    if Path(path).suffix.lower() not in TEXT_SUFFIXES:
        return Path(path).stat().st_size, sha256_file(path)
    data = Path(path).read_bytes().replace(b'\r\n', b'\n')
    return len(data), hashlib.sha256(data).hexdigest()


def content_hash(folder, cache=None):
    """The mod's content hash: SHA-256 over 'path NUL size NUL sha256 LF' of every file, sorted by path; the path in lower
    case (X4 on Windows reads 'MD/' and 'md/' alike; two copies of a mod differ in case when one was unpacked by another
    tool), a text file's line ends as LF (file_digest). The same files give the same hash on every PC, whatever the order
    the folder lists them in. cache: a dict {absolute path: [size, mtime_ns, size counted, sha256, HASH_FORM]} reused
    and filled (HashCache)."""
    lines = []
    for relative, path in sorted(files_of(folder), key=lambda item: item[0].lower()):
        if relative.lower() == 'content.xml':   # its version is compared by itself; its id differs between a Steam download
            continue                            # and X4's copy of the same item (X4 writes id="ws_<item>")
        info = path.stat()
        key = str(path)
        known = cache.get(key) if cache is not None else None
        if (isinstance(known, list) and len(known) == 5 and known[4] == HASH_FORM and known[0] == info.st_size
                and known[1] == info.st_mtime_ns):
            size, file_sha = known[2], known[3]
        else:
            size, file_sha = file_digest(path)
            if cache is not None:
                cache[key] = [info.st_size, info.st_mtime_ns, size, file_sha, HASH_FORM]
        lines.append(f'{relative.lower()}\0{size}\0{file_sha}\n')
    if not lines:
        raise ModError(f'{folder} has no files')
    return hashlib.sha256(''.join(lines).encode('utf-8')).hexdigest()


class HashCache:
    """The file hashes of the mods (a JSON file in the launcher's .local): a mod of a few GB is hashed once."""

    def __init__(self, path=None):
        self.path = Path(path) if path else None
        self.data = {}
        if self.path is not None:
            try:
                data = json.loads(self.path.read_text(encoding='utf-8'))
                self.data = data if isinstance(data, dict) else {}
            except (OSError, ValueError):
                self.data = {}

    def save(self):
        if self.path is None:
            return
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            tmp = self.path.with_name(self.path.name + '.new')
            tmp.write_text(json.dumps(self.data), encoding='utf-8')
            os.replace(tmp, self.path)
        except OSError:
            pass


def default_cache():
    from . import game
    return HashCache(game.LOCAL / 'x4ls' / HASH_CACHE_NAME)


# ---- the mods installed on this PC ----

def workshop_root(install):
    """steamapps/workshop/content/392160 of the Steam library that holds this X4 (…/steamapps/common/X4 Foundations), or
    None for an X4 outside a Steam library (a GOG copy: no Workshop, hand copies only). For X4 9.00 that folder stays
    empty (X4 installs its Workshop items into its own extensions/: module text); a Steam copy is told by it all the
    same."""
    install = Path(install)
    if install.parent.name.lower() != 'common' or install.parent.parent.name.lower() != 'steamapps':
        return None
    return install.parent.parent / 'workshop' / 'content' / APP_ID


def mod_entry(folder, name, workshop=''):
    """{folder, path, id, name, version, workshop} of a mod folder, or None when it is no usable extension (no content.xml,
    a content.xml X4 marked with an error: X4's stub of a Workshop item it could not get, or nothing but the content.xml)."""
    tag = content_tag(folder)
    if tag is None or 'error' in tag:
        return None
    try:
        if not any(p.name.lower() != 'content.xml' for p in Path(folder).iterdir()):
            return None
    except OSError:
        return None
    ext_id = clean_text(tag.get('id')) or name
    if not workshop:   # a hand-placed copy of a Workshop item: X4's own copies carry id="ws_<item>" (or the folder name)
        for text in (ext_id, name):
            number = text[len(WORKSHOP_PREFIX):] if text.startswith(WORKSHOP_PREFIX) else ''
            if WORKSHOP_ID.fullmatch(number):
                workshop = number
                break
    # The folder name in a game's views: the folder's own name, as X4 installed it (X4's sync names a Workshop item's
    # folder after the item's file, the same on every PC: after_the_fall); a mod's Lua and XML may name its own folder
    # in paths (extensions/<folder>/...), so a view never renames it. A joiner's copy under another name is linked
    # under the HOST's name (compare: Workshop mods match by item).
    return {'folder': name, 'path': str(folder), 'id': ext_id, 'name': clean_text(tag.get('name')) or name,
            'version': clean_text(tag.get('version')), 'workshop': workshop}


def _x4_order(folder):
    """X4's own copy of a Workshop item first (its content.xml has lastupdate: only X4's Workshop sync writes that), then
    the folder name: a hand copy beside it is linked only when X4 has none."""
    tag = content_tag(folder) or {}
    return (0 if tag.get('lastupdate') else 1, folder.name.lower())


def installed(install, workshop=None):
    """The mods of this PC for an X4 installation: {view folder name: entry}. X4's extensions/ FIRST (not the DLCs, not
    X4 Online's own, not X4's ws_<id> stubs): there X4's Workshop sync installs Workshop items (named after the item's
    file, content.xml id ws_<item>; module text) and a player puts a mod site's download or a hand copy. Then the items
    of Steam's Workshop content folder (workshop: default workshop_root(install)) that X4's extensions/ lacks: empty for
    X4 9.00, kept for a copy installed that way."""
    found, items = {}, set()
    extensions = Path(install) / 'extensions'
    folders = [f for f in (extensions.iterdir() if extensions.is_dir() else []) if f.is_dir()]
    for folder in sorted(folders, key=_x4_order):
        if folder.name.startswith(DLC_PREFIX) or folder.name in OWN_EXTENSIONS:
            continue
        if not FOLDER_NAME.fullmatch(folder.name):
            continue
        entry = mod_entry(folder, folder.name)
        if entry and not (entry['workshop'] and entry['workshop'] in items):   # one copy of a Workshop item
            found.setdefault(entry['folder'], entry)
            if entry['workshop']:
                items.add(entry['workshop'])
    root = Path(workshop) if workshop else workshop_root(install)
    for folder in sorted(root.iterdir()) if root is not None and root.is_dir() else []:
        if folder.is_dir() and WORKSHOP_ID.fullmatch(folder.name) and folder.name not in items:
            entry = mod_entry(folder, WORKSHOP_PREFIX + folder.name, folder.name)
            if entry:
                found.setdefault(entry['folder'], entry)
    return found


def by_item(local):
    """{Workshop item: entry} of installed mods."""
    return {entry['workshop']: entry for entry in local.values() if entry.get('workshop')}


def picked(name, entry, names):
    """True when the host's kept choice (names) names this installed mod: by its folder, or as ws_<item> (the name the
    choice had before views kept X4's folder names)."""
    return name in names or (entry.get('workshop') and WORKSHOP_PREFIX + entry['workshop'] in names)


def workshop_stubs(install):
    """{Workshop item: X4's error code} of X4's stubs in its extensions/: a folder ws_<item> whose content.xml carries an
    error attribute (X4 wrote it for an item it did not install: '6' = a dependency of another installed mod that is not
    subscribed). An item that also has a real installed folder is not listed."""
    extensions = Path(install) / 'extensions' if isinstance(install, (str, os.PathLike)) else None
    stubs = {}
    for folder in sorted(extensions.iterdir()) if extensions is not None and extensions.is_dir() else []:
        number = folder.name[len(WORKSHOP_PREFIX):] if folder.name.startswith(WORKSHOP_PREFIX) else ''
        if not folder.is_dir() or not WORKSHOP_ID.fullmatch(number):
            continue
        tag = content_tag(folder)
        if tag is not None and 'error' in tag:
            stubs[number] = clean_text(tag.get('error'))[:8]
    for entry in installed(install).values() if stubs else ():
        stubs.pop(entry.get('workshop'), None)
    return stubs


def stub_text(code):
    """What X4's stub of a Workshop item says, for a player's line."""
    if code == '6':
        return ('X4 lists it only as a missing dependency of another of your mods: you are not subscribed to it in '
                'Steam')
    return f"X4 could not install it at its last start (X4's error {code})"


def with_hash(entry, cache=None):
    """The entry with its content hash (sha256)."""
    return dict(entry, sha256=content_hash(entry['path'], cache.data if isinstance(cache, HashCache) else cache))


# ---- the game's record ----

RECORD_KEYS = ('folder', 'id', 'name', 'version', 'sha256', 'workshop', 'link')
UNREAD, UNREAD_WHY = 'unread', 'unread_why'   # modscripts.mark: on a mod whose scripts cannot be read, on no other one


def record(entries):
    """The game's mod list as every player sees it: each mod without this PC's path, in the given order."""
    return [dict({key: str(entry.get(key) or '') for key in RECORD_KEYS}, **({UNREAD: str(entry[UNREAD])} if entry.get(UNREAD) else {}))
            for entry in entries]


def valid_record(data):
    """A record read from a host's recipe: a list of mods with safe fields; ModError else."""
    if not isinstance(data, list) or len(data) > LIST_MAX:
        raise ModError('the game\'s mod list is not a list of mods')
    seen = set()
    for mod in data:
        if not isinstance(mod, dict) or not all(isinstance(mod.get(key, ''), str) for key in RECORD_KEYS):
            raise ModError('the game\'s mod list has a malformed entry')
        if not FOLDER_NAME.fullmatch(mod.get('folder', '')) or mod['folder'] in seen or mod['folder'].startswith(DLC_PREFIX) \
                or mod['folder'] in OWN_EXTENSIONS or mod['folder'].strip() != mod['folder']:
            raise ModError(f"the game's mod list names a bad folder {mod.get('folder')!r}")
        if not re.fullmatch(r'[0-9a-f]{64}', mod.get('sha256', '')):
            raise ModError(f"the game's mod {mod['folder']} has no content hash")
        if mod.get('workshop') and not WORKSHOP_ID.fullmatch(mod['workshop']):
            raise ModError(f"the game's mod {mod['folder']} names a bad Workshop id")
        if not isinstance(mod.get(UNREAD, ''), str) or not mod.get(UNREAD, '').isprintable() or len(mod.get(UNREAD, '')) > 200:
            raise ModError(f"the game's mod {mod['folder']} names a bad file")
        seen.add(mod['folder'])
    return data


_DEPENDENCY = re.compile(r'<dependency\b[^>]*>')
_COMMENT = re.compile(r'<!--.*?-->', re.S)
_CONTENT_BYTES = 1 << 20


def dependencies(folder):
    """[{id, name, version, optional}] of the other extensions a mod's content.xml names (X4's own version row is none).
    X4 does not load a mod whose required one is missing, off or older than the version named."""
    try:
        with open(Path(folder) / 'content.xml', 'rb') as content:
            text = _COMMENT.sub('', content.read(_CONTENT_BYTES).decode('utf-8', 'replace'))
    except OSError:
        return []
    out = []
    for tag in _DEPENDENCY.findall(text):
        row = {key: clean_text(unescape(double or single)) for key, double, single in _ATTRIBUTE.findall(tag)}
        if row.get('id'):
            out.append({'id': row['id'], 'name': row.get('name') or row['id'], 'version': row.get('version', ''),
                        'optional': row.get('optional', '').lower() in ('true', '1')})
    return out


def older(have, wanted):
    """True when an extension's version is under the one a dependency names (whole numbers, as X4 compares them)."""
    return have.isdigit() and wanted.isdigit() and int(have) < int(wanted)


def _by_id(local):
    """{id, folder name or ws_<item>: folder name} of the installed mods: the ways a dependency or a choice names one."""
    out = {}
    for name, entry in local.items():
        for key in (name, entry['id'], WORKSHOP_PREFIX + entry['workshop'] if entry['workshop'] else name):
            out.setdefault(key, name)
    return out


def needed(names, local, dlcs):
    """(names, lacking, could) for picked mods: names with every mod they need added behind them, at any depth; lacking:
    [(mod, dependency, version here or None)] of what this PC does not have; could: [(mod, dependency)] installed mods
    that one of them can use and that are not picked. local: installed(); dlcs: {id: version} of this X4."""
    by_id = _by_id(local)
    names, lacking, could = [by_id.get(name, name) for name in names], [], []
    for name in names:                      # grows while it is read: what an added mod needs comes too
        entry = local.get(name)
        for row in dependencies(entry['path']) if entry else []:
            if row['id'].startswith(DLC_PREFIX):
                if row['id'] not in dlcs and not row['optional']:
                    lacking.append((entry, row, None))
                continue
            other = by_id.get(row['id'])
            if other is None or older(local[other]['version'], row['version']):
                if not row['optional']:
                    lacking.append((entry, row, local[other]['version'] if other else None))
            elif other not in names:
                if row['optional']:
                    could.append((entry, row))
                else:
                    names.append(other)
    return names, lacking, [(entry, row) for entry, row in could if by_id[row['id']] not in names]


def plain_name(entry):
    return entry['name'][:TEXT_MAX]


def replaced(folder):
    """The files of X4 a mod puts its own in place of (its subst_NN catalogs), in lower case."""
    from . import gamedata
    out = set()
    for cat in Path(folder).glob('subst_[0-9][0-9].cat'):
        try:
            out |= {path.lower() for path, _size in gamedata.index(cat)}
        except (OSError, ValueError):
            pass   # said where the mod's files are read for the game
    return out


def clashes(names, local):
    """A line for every two picked mods that replace the same file of X4: X4 takes the one loaded last, whole."""
    files = [(local[name], replaced(local[name]['path'])) for name in names if name in local]
    out = []
    for n, (one, his) in enumerate(files):
        for other, theirs in files[n + 1:]:
            same = len(his & theirs)
            if same:
                out.append(f"Only one of these two can work, they replace the same {same} file{'' if same == 1 else 's'} of X4: "
                           f'{plain_name(one)[:40]} / {plain_name(other)[:40]}')
    return out


def choice(names, folder, on, local, dlcs):
    """(names, lines) after the host turned one mod on or off: the ones it needs come with it, the ones that need it go
    with it, and lines say so, with the picked mods that cannot work together first. A mod that needs what this PC does not
    have stays off: X4 would not load it."""
    names, lines = _choice(names, folder, on, local, dlcs)
    return names, clashes(names, local) + lines


def _choice(names, folder, on, local, dlcs):
    entry, by_id = local.get(folder), _by_id(local)
    names = [by_id.get(name, name) for name in names]
    if entry is None:
        return [name for name in names if name != folder], []
    if not on:
        gone = [folder]
        for one in gone:
            gone += [name for name in names if name not in gone and name in local
                     and one in {by_id.get(row['id']) for row in dependencies(local[name]['path']) if not row['optional']}]
        left = [name for name in names if name not in gone]
        lines = [f'Also off, it needs {plain_name(entry)}: {plain_name(local[name])}' for name in gone[1:]]
        lines += [f'Still on: {plain_name(local[name])}' for name in needed(gone, local, dlcs)[0]
                  if name in left and not any(name in needed([other], local, dlcs)[0][1:] for other in left)]
        return left, lines
    before = [name for name in names if name != folder]
    after, lacking, could = needed(before + [folder], local, dlcs)
    old = needed(before, local, dlcs)[1]
    lacking = [row for row in lacking if row not in old]
    if lacking:
        return before, [f"{plain_name(mod)} stays off. It needs {row['name']}"
                        + (f" version {row['version']}, this PC has {have}" if have else ', which this PC does not have')
                        for mod, row, have in lacking]
    if len(after) > LIST_MAX:
        return before, [f'{plain_name(entry)} stays off: a game takes {LIST_MAX} mods at most.']
    lines = [f'Also on, {plain_name(entry)} needs it: {plain_name(local[name])}' for name in after if name not in before + [folder]
             and name in local]
    lines += [f"{plain_name(mod)} can also use {row['name']} (off)" for mod, row in could if mod['folder'] not in before]
    return after, lines


def label(mod):
    """'After the Fall (version 3)' for a player's line."""
    version = f" (version {mod['version']})" if mod.get('version') else ''
    return f"{mod.get('name') or mod.get('folder')}{version}"


def workshop_tag(mod):
    """' [ws_<id>]' when `mod` is a Steam Workshop item, else ''."""
    item = str(mod.get('workshop') or '').strip()
    return f' [{WORKSHOP_PREFIX}{item}]' if item else ''


def mismatch_prefix(mod):
    """Plain-English prefix identifying a Workshop vs local mod mismatch."""
    return 'Workshop mod mismatch: ' if mod.get('workshop') else 'Mod mismatch: '


def where(mod):
    """Where a player gets the mod, for the line."""
    if mod.get('workshop'):
        return f"Steam Workshop item {mod['workshop']}"
    if mod.get('link'):
        return mod['link']
    return "the host's source (ask the host)"


GET_HINT = "join again and say yes to the game's mods (Steam subscribes you; X4 fetches Workshop mods itself when it starts)"


def missing_line(mod, stubs=None):
    """The line for a game's mod this PC does not have; stubs: workshop_stubs of this PC's X4."""
    name = f'{label(mod)}{workshop_tag(mod)}'
    prefix = mismatch_prefix(mod)
    if not mod.get('workshop'):
        return f"{prefix}This game uses the mod {name}, which this PC does not have: get it from {where(mod)}, then join again."
    code = (stubs or {}).get(mod['workshop'])
    if code is not None:
        return f"{prefix}This game uses the mod {name}: {stub_text(code)}. To get it: {GET_HINT}."
    return (f"{prefix}This game uses the mod {name}, which this PC does not have ({where(mod)}): {GET_HINT}.")


def update_hint(mod):
    """For a Workshop mod: X4 updates it at its next start (its sync compares Steam's update time)."""
    return '; X4 updates Workshop mods itself when it starts' if mod.get('workshop') else ''


VERSION = re.compile(r'\d{1,9}(\.\d{1,9})?')


def newer(one, other):
    """1: the version `one` is the newer copy's; -1: `other` is; 0: nobody can say (the same, none, no number, or a pair
    that reads both ways: 1.9 and 1.10)."""
    if not all(VERSION.fullmatch(str(version or '')) for version in (one, other)):
        return 0
    parts = [[int(part) for part in str(version).split('.')] for version in (one, other)]
    values = [float(version) for version in (one, other)]
    orders = {(a > b) - (a < b) for a, b in (parts, values)}
    return orders.pop() if len(orders) == 1 else 0


def host_update_hint(mod):
    """How the host gets the newer copy of `mod`: a Workshop mod by X4's own sync, as update_hint."""
    return ' (X4 from Steam updates Workshop mods itself when it starts)' if mod.get('workshop') else ''


def version_line(mod, have, saved=False):
    """(the side with the older copy: 'host', 'here' or '' when nobody can say, the line) for a mod of which this PC has
    the version `have` and the game another one. saved: the game is a saved game of this PC, there is no host."""
    begin = f"{mismatch_prefix(mod)}This game uses {label(mod)}{workshop_tag(mod)}; this PC has version {have or '(none)'}"
    order = newer(have, mod.get('version'))
    if order >= 0 and saved:
        copy = ', a newer copy' if order else ''
        return ('host' if order else ''), f"{begin}{copy}: the game goes on only with the version it was saved with."
    if order > 0:
        return 'host', (f"{begin}, the newer copy: the HOST has to update this mod{host_update_hint(mod)} and open the game "
                        "again. Tell the host; nothing is to be done on this PC.")
    if order < 0:
        return 'here', f"{begin}, the older copy: update it on this PC ({where(mod)}{update_hint(mod)}), then join again."
    return '', (f"{begin}: host and friend need the same version, and these two do not say which is the newer: whoever has "
                f"the older copy updates it ({where(mod)}{update_hint(mod)}), then join again.")


def compare(game_mods, local, cache=None, stubs=None, saved=False):
    """(problems, entries) of the game's record against this PC's installed mods ({folder: entry}): problems are
    {mod, kind, line} for each mod that is missing ('missing'), of another version ('version', with older: whose copy is
    the older one, version_line) or of other files ('files'); entries the local entries (with paths) of the game's mods, in
    the record's order, when none is wrong. stubs: workshop_stubs of this PC's X4 (the missing line then says what X4's stub
    of the item means); saved: the game is a saved game of this PC."""
    problems, entries = [], []
    items = by_item(local)
    for mod in game_mods:
        # a Workshop mod is the same item whatever its folder here (a hand copy under another name): it is linked under
        # the host's folder name (below), the name X4 gives it, so its own paths work
        mine = items.get(mod['workshop']) if mod.get('workshop') else local.get(mod['folder'])
        if mine is None:
            problems.append({'mod': mod, 'kind': 'missing', 'line': missing_line(mod, stubs)})
            continue
        name = f'{label(mod)}{workshop_tag(mod)}'
        prefix = mismatch_prefix(mod)
        if (mod.get('version') or '') != (mine.get('version') or ''):
            older, line = version_line(mod, mine.get('version'), saved)
            problems.append({'mod': mod, 'kind': 'version', 'older': older, 'line': line})
            continue
        try:
            sha = content_hash(mine['path'], cache.data if isinstance(cache, HashCache) else cache)
        except (OSError, ModError) as error:
            problems.append({'mod': mod, 'kind': 'files', 'line': f"{prefix}The mod {name} could not be read here: {error}"})
            continue
        if sha != mod['sha256']:
            than, who = (('than it had when the game was saved', 'the game goes on only with the copy it was saved with') if saved else
                         ("than the host's", 'host and friend need the same copy'))
            problems.append({'mod': mod, 'kind': 'files',
                             'line': f"{prefix}This PC's copy of {name} has other files {than}, under the same version (one of "
                                     f"the two is an older download, or was changed): {who} ({where(mod)}{update_hint(mod)}), "
                                     "then join again."})
            continue
        entries.append(dict(mine, folder=mod['folder'], sha256=sha, link=mod.get('link', '')))
    return problems, (entries if not problems else [])


def ask_rows(game_mods, problems, local, steam=True):
    """The game's mods as a joiner reads them before "Accept and join" (docs/MODS.md): {name, version, have, state, item} each, in
    the game's order. item: its Workshop number ('' without one), for its page in Steam: the name is the host's word. have: this PC's version, '' without one. state: 'on' (here, gets turned on), 'get' (missing, Steam's
    Workshop has it), 'update' (this PC's copy is the older one or has other files), 'host' (the host's copy is the older one)
    or 'hand' (nothing X4 Online can fetch: no Workshop item, or this X4 is not Steam's)."""
    wrong = {problem['mod']['folder']: problem for problem in problems}
    items, rows = by_item(local), []
    for mod in game_mods:
        mine = items.get(mod['workshop']) if mod.get('workshop') else local.get(mod['folder'])
        problem = wrong.get(mod['folder'])
        if problem is None:
            state = 'on'
        elif problem.get('older') == 'host':
            state = 'host'
        elif not (mod.get('workshop') and steam):
            state = 'hand'
        else:
            state = 'get' if problem['kind'] == 'missing' else 'update'
        rows.append({'name': str(mod.get('name') or mod.get('folder')), 'version': str(mod.get('version') or ''),
                     'have': str((mine or {}).get('version') or ''), 'state': state,
                     'item': str(mod['workshop']) if mod.get('workshop') and WORKSHOP_ID.fullmatch(str(mod['workshop'])) else ''})
    return rows


def compare_records(host_mods, joiner_mods):
    """Compare two mod records (host's exact mod list vs joiner's active/reported mod list).
    Detects missing mods, extra mods, version mismatches, and file/hash mismatches.
    Returns a list of {mod, kind, line} problems ([] on exact match)."""
    host_list = list(host_mods or [])
    joiner_list = list(joiner_mods or [])

    def key_of(mod):
        item = str(mod.get('workshop') or '').strip()
        return ('ws', item) if item else ('folder', str(mod.get('folder') or mod.get('id') or '').lower())

    host_by_key = {key_of(m): m for m in host_list if isinstance(m, dict)}
    joiner_by_key = {key_of(m): m for m in joiner_list if isinstance(m, dict)}
    problems = []
    for key, hmod in host_by_key.items():
        jmod = joiner_by_key.get(key)
        name = f'{label(hmod)}{workshop_tag(hmod)}'
        prefix = mismatch_prefix(hmod)
        if jmod is None:
            problems.append({
                'mod': hmod,
                'kind': 'missing',
                'line': f"{prefix}Missing {name} required by the host ({where(hmod)}). Subscribe/install it to match the host.",
            })
            continue
        hver = str(hmod.get('version') or '')
        jver = str(jmod.get('version') or '')
        if hver != jver:
            order = newer(jver, hver)
            todo = (f"The host has the older copy: the host updates it{host_update_hint(hmod)} and opens the game again."
                    if order > 0 else
                    f"The joiner has the older copy and updates it ({where(hmod)}), then joins again." if order < 0 else
                    f"Whoever has the older copy updates it ({where(hmod)}).")
            problems.append({
                'mod': hmod,
                'kind': 'version',
                'older': 'host' if order > 0 else 'here' if order < 0 else '',
                'line': f"{prefix}{name} version mismatch (host: {hver or '(none)'}, joiner: {jver or '(none)'}). {todo}",
            })
            continue
        hsha = str(hmod.get('sha256') or '')
        jsha = str(jmod.get('sha256') or '')
        if hsha and jsha and hsha != jsha:
            problems.append({
                'mod': hmod,
                'kind': 'files',
                'line': f"{prefix}{name} has different files than the host's copy. Re-sync or match the host's copy ({where(hmod)}).",
            })
    for key, jmod in joiner_by_key.items():
        if key not in host_by_key:
            name = f'{label(jmod)}{workshop_tag(jmod)}'
            prefix = mismatch_prefix(jmod)
            problems.append({
                'mod': jmod,
                'kind': 'extra',
                'line': f"{prefix}Extra mod {name} that the host does not run. Disable extra mods so your game matches the host.",
            })
    return problems


def format_lobby_mismatch(problems, max_lines=4):
    """Plain-English lobby refusal lines for a list of compare/compare_records problems."""
    if not problems:
        return []
    lines = [str(p.get('line') or '') for p in problems if p.get('line')]
    if len(lines) > max_lines:
        extra = len(lines) - (max_lines - 1)
        lines = lines[:max_lines - 1] + [f'...and {extra} more mismatched mod(s). Match the host\'s exact Workshop/mod list, then join again.']
    return lines


def view_extensions(view):
    """Sorted folder names inside <view>/extensions (what this X4's isolated view exposes), without the DLC packs that
    are there by name only (game.turned_off)."""
    extensions = Path(view) / 'extensions' if isinstance(view, (str, os.PathLike)) else None
    if extensions is None or not extensions.is_dir():
        return []
    from . import game
    off = game.turned_off(view)
    return sorted(p.name for p in extensions.iterdir() if p.is_dir() and p.name not in off)


def view_extension_specs(view):
    """Sorted list of '<folder>:<version>' (or '<folder>') specs for every extension folder in <view>/extensions."""
    extensions = Path(view) / 'extensions' if isinstance(view, (str, os.PathLike)) else None
    if extensions is None or not extensions.is_dir():
        return []
    from . import game
    off = game.turned_off(view)
    specs = []
    for folder in sorted(extensions.iterdir(), key=lambda p: p.name.lower()):
        if not folder.is_dir() or folder.name in off:
            continue
        tag = content_tag(folder)
        version = clean_text(tag.get('version')) if tag is not None else ''
        name = re.sub(r'[^A-Za-z0-9_.-]+', '_', folder.name)
        ver = re.sub(r'[^A-Za-z0-9_.-]+', '_', version) if version else ''
        specs.append(f'{name}:{ver}' if ver else name)
    return specs


def unexpected_view_extensions(view, active_mods=None):
    """Folder names inside <view>/extensions that are NOT official DLCs, NOT our own extensions, and NOT in active_mods."""
    allowed = {m['folder'] for m in (active() if active_mods is None else active_mods) if isinstance(m, dict) and m.get('folder')}
    return [name for name in view_extensions(view)
            if not name.startswith(DLC_PREFIX) and name not in OWN_EXTENSIONS and name not in allowed]


def _parse_ext_spec(item):
    """Normalize an extension entry ('ws_123:100', 'ws_123', or dict) -> (key, version, is_workshop, is_dlc, display)."""
    if isinstance(item, dict):
        folder = str(item.get('folder') or item.get('id') or '').strip()
        ext_id = str(item.get('id') or folder).strip()
        version = str(item.get('version') or '').strip()
        ws = str(item.get('workshop') or '').strip()
        name = str(item.get('name') or '').strip()
        key = (WORKSHOP_PREFIX + ws) if ws else (folder or ext_id)
        is_ws = bool(ws) or key.lower().startswith(WORKSHOP_PREFIX) or ext_id.lower().startswith(WORKSHOP_PREFIX)
        is_dlc = key.lower().startswith(DLC_PREFIX)
        display = f'{name} ({key})' if name and name.lower() != key.lower() else key
        return key, version, is_ws, is_dlc, display
    raw = str(item or '').strip()
    if not raw:
        return '', '', False, False, ''
    key, _, version = raw.partition(':')
    key, version = key.strip(), version.strip()
    is_ws = key.lower().startswith(WORKSHOP_PREFIX)
    is_dlc = key.lower().startswith(DLC_PREFIX)
    return key, version, is_ws, is_dlc, key


def diff_slot_extensions(slot_extensions):
    """Compare loaded extensions across slots ({slot: [spec, ...]}).
    Returns None when all slots match, else {'kind', 'ref_slot', 'diffs': [{slot, extra, missing, version_diffs}]}."""
    if not isinstance(slot_extensions, dict) or len(slot_extensions) < 2:
        return None
    normalized = {}
    for slot, items in slot_extensions.items():
        table = {}
        for item in items or ():
            key, version, is_ws, is_dlc, display = _parse_ext_spec(item)
            if not key or key in OWN_EXTENSIONS:
                continue
            table[key.lower()] = {'key': key, 'version': version, 'workshop': is_ws, 'dlc': is_dlc, 'display': display}
        normalized[slot] = table
    slots = sorted(normalized, key=lambda s: (int(s) if str(s).isdigit() else 999, str(s)))
    ref_slot = slots[0]
    ref = normalized[ref_slot]
    diffs = []
    has_workshop = False
    has_mod = False
    has_dlc = False
    for slot in slots[1:]:
        cur = normalized[slot]
        extra = [cur[k] for k in sorted(cur) if k not in ref]
        missing = [ref[k] for k in sorted(ref) if k not in cur]
        version_diffs = []
        for k in sorted(set(ref) & set(cur)):
            rv, cv = ref[k]['version'], cur[k]['version']
            if rv and cv and rv != cv:
                version_diffs.append({'key': ref[k]['key'], 'display': ref[k]['display'],
                                      'workshop': ref[k]['workshop'], 'dlc': ref[k]['dlc'],
                                      'ref_version': rv, 'slot_version': cv})
        if extra or missing or version_diffs:
            for item in extra + missing + version_diffs:
                if item['workshop']:
                    has_workshop = True
                elif item['dlc']:
                    has_dlc = True
                else:
                    has_mod = True
            diffs.append({'slot': slot, 'extra': extra, 'missing': missing, 'version_diffs': version_diffs})
    if not diffs:
        return None
    kind = 'workshop_mod_mismatch' if has_workshop else ('mod_mismatch' if has_mod else 'dlc_mismatch')
    return {'kind': kind, 'ref_slot': ref_slot, 'diffs': diffs}


def _short_ext_list(items, limit=3):
    names = [item['display'] for item in items]
    if len(names) <= limit:
        return ', '.join(names)
    return ', '.join(names[:limit]) + f', +{len(names) - limit} more'


def explain_extension_mismatch(slot_extensions, player_names=None, desync=False):
    """Plain-English explanation of why players' loaded extensions differ (and why a desync happened), or '' if equal."""
    info = diff_slot_extensions(slot_extensions)
    if not info:
        return ''
    names = player_names or {}

    def who(slot):
        n = names.get(slot) or names.get(str(slot))
        return f'{n} (Player {slot})' if n else f'Player {slot}'

    ref_who = who(info['ref_slot'])
    parts = []
    for d in info['diffs']:
        slot_who = who(d['slot'])
        if d['extra']:
            ws_extra = [x for x in d['extra'] if x['workshop']]
            target = ws_extra or d['extra']
            noun = 'Workshop mod' if ws_extra else ('DLC' if all(x['dlc'] for x in target) else 'mod')
            plural = 's' if len(target) != 1 else ''
            parts.append(f"{slot_who} has {len(target)} extra {noun}{plural} ({_short_ext_list(target)}) that {ref_who} does not have")
        if d['missing']:
            ws_missing = [x for x in d['missing'] if x['workshop']]
            target = ws_missing or d['missing']
            noun = 'Workshop mod' if ws_missing else ('DLC' if all(x['dlc'] for x in target) else 'mod')
            plural = 's' if len(target) != 1 else ''
            parts.append(f"{slot_who} is missing {len(target)} {noun}{plural} ({_short_ext_list(target)}) that {ref_who} has")
        if d['version_diffs']:
            first = d['version_diffs'][0]
            noun = 'Workshop mod' if first['workshop'] else ('DLC' if first['dlc'] else 'mod')
            more = f' (+{len(d["version_diffs"]) - 1} more)' if len(d['version_diffs']) > 1 else ''
            parts.append(f"{noun} {first['display']} version differs ({ref_who}: {first['ref_version']}, {slot_who}: {first['slot_version']}){more}")
    kind_title = {'workshop_mod_mismatch': 'Workshop mod mismatch',
                  'mod_mismatch': 'Mod mismatch',
                  'dlc_mismatch': 'DLC mismatch'}[info['kind']]
    detail = '; '.join(parts)
    if desync:
        return f"{kind_title}: this is why the game desynced: {detail}. Match every player's mods to the host and restart."
    return f"{kind_title}: {detail}. Every player must run the exact same mods to stay in sync."


# ---- the active mods of this launcher (the game it hosts or joins) ----

_SWITCH = threading.Lock()   # the jobs and the Host form's thread switch mods on side by side
_game_has_its_own = False
_READING = threading.local()   # .environ: what this thread alone reads the active mods and packs from (reading_as)


def activate(entries, environ=None, borrowed=False):
    """The game's mods (entries with their folder on this PC) for every view, profile and session tool from now on;
    [] or None: none (as without mods). They stay until no_game. borrowed: the game brings its mods' options along
    (joined, or a save that is continued). Returns the record."""
    global _game_has_its_own
    with _SWITCH:
        if environ is None:
            _game_has_its_own = True
        return _switch_on(entries, environ, borrowed)


def activate_ticked(entries):
    """The mods the host ticked, while no game has its own (activate); once one has: None, and nothing changes."""
    with _SWITCH:
        return None if _game_has_its_own else _switch_on(entries, None)


def no_game():
    """No game is being made here (a new page, a tick on the Host form): the ticked mods count again."""
    global _game_has_its_own
    with _SWITCH:
        _game_has_its_own = False


def game_begins():
    """A game with mods and DLC packs of its own is being made or joined here: from now on the Host form's ticks do not
    change what is active (activate_ticked, while_no_game), until no_game."""
    global _game_has_its_own
    with _SWITCH:
        _game_has_its_own = True


def while_no_game(change):
    """change() while no game has its own, and what it returned; once one has: None, and it is not called."""
    with _SWITCH:
        return None if _game_has_its_own else change()


def _switch_on(entries, environ, borrowed=False, starts_only=False):
    environ = os.environ if environ is None else environ
    entries = list(entries or [])
    if borrowed and entries:
        environ[BORROWED_ENV] = '1'
    else:
        environ.pop(BORROWED_ENV, None)
    if not entries:
        environ.pop(ENV, None)
        return []
    data = [dict({key: str(entry.get(key) or '') for key in RECORD_KEYS}, path=str(entry['path'])) for entry in entries]
    if not starts_only:
        from . import modscripts
        modscripts.mark(data)
    environ[ENV] = json.dumps(data, sort_keys=True)
    return record(data)


def unread_apart(game_mods, environ=None):
    """The active mods of a game this PC joins, beside the host's list of them: [(mod, the file this PC cannot read, the one
    the host's cannot)] for each mod where the two are not the same ('' for a PC that reads them all). The game cannot start
    with those: the mod's scripts would be in one PC's lists alone. Where both miss the same file it goes on, and no PC
    copies or names anything of that mod."""
    theirs = {mod['folder']: mod.get(UNREAD) or '' for mod in game_mods or []}
    return [(mod, mod.get(UNREAD) or '', theirs.get(mod['folder'], '')) for mod in active(environ)
            if (mod.get(UNREAD) or '') != theirs.get(mod['folder'], '')]


def unread_lines(apart, player=0):
    """The page's lines for a join that stops there: the mod, the file, and whose PC cannot read it."""
    here, lines = f"Player {player}'s PC (this one)" if player else 'This PC', []
    for mod, mine, theirs in apart:
        for who, file in ((here, mine), ("The host's PC", theirs)):
            if file:
                lines.append(f'{who} cannot read the scripts of the mod {label(mod)}: {file}.')
    return lines[:3] + [f'Every PC of a game must read them: close the program that holds the file, or allow {MOD_NAME} to read '
                        'the mod\'s folder, then host or join again.']


def unread_there(apart):
    """The same in the few words the host's page has room for, beside the player's name (netplay.STEP_WHY_MAX)."""
    mod, mine, _ = apart[0]
    return f"{'' if mine else 'the host' + chr(39) + 's PC '}cannot read the mod {mod.get('name') or mod['folder']}"


def unread_line(environ=None):
    """The log's words for the active mods whose scripts this PC cannot read; '' for none."""
    out = [f'{label(mod)} ({mod[UNREAD]}: {mod.get(UNREAD_WHY) or "?"})' for mod in active(environ) if mod.get(UNREAD)]
    return 'the scripts of these mods cannot be read here, nothing is copied or named for them: ' + ', '.join(out) if out else ''


@contextlib.contextmanager
def reading_as(entries, packs_off=()):
    """While it lasts THIS thread reads the game's data as if these mods were active and these packs left out (active, links,
    dlcs.off), and nothing else of the launcher does: the starts of a saved game's own mods, read beside the Host form's."""
    from . import dlcs
    environ = {}
    _switch_on(entries, environ, borrowed=True, starts_only=True)
    dlcs.activate(packs_off, environ)
    before = getattr(_READING, 'environ', None)
    _READING.environ = environ
    try:
        yield
    finally:
        _READING.environ = before


def environment(environ=None):
    """Where the active mods and packs are read: the caller's own, else this thread's (reading_as), else the launcher's."""
    if environ is None:
        environ = getattr(_READING, 'environ', None)
    return os.environ if environ is None else environ


def active(environ=None):
    """The active mods: [{folder, path, id, name, version, sha256, workshop, link}] ([] without)."""
    text = environment(environ).get(ENV, '')
    if not text.strip():
        return []
    try:
        data = json.loads(text)
    except ValueError:
        raise SystemExit(f'{ENV} is not JSON') from None
    if not isinstance(data, list) or not all(isinstance(m, dict) and m.get('folder') and m.get('path') for m in data):
        raise SystemExit(f'{ENV} is not a list of mods with folder and path')
    return data


def borrowed(environ=None):
    """True while the active mods are those of a game this PC joined, or of a save it continues."""
    return bool(active(environ)) and environment(environ).get(BORROWED_ENV) == '1'


def active_record(environ=None):
    return record(active(environ))


def links(environ=None):
    """[(folder name in the view, folder on this PC)] of the active mods."""
    return [(mod['folder'], Path(mod['path'])) for mod in active(environ)]


def ids(environ=None):
    """The content.xml ids of the active mods (a profile enables them; our extension loads after them)."""
    return [mod.get('id') or mod['folder'] for mod in active(environ)]


def key(environ=None):
    """'' without active mods, else 8 hex of the record's hash: a session made with mods is kept apart from one without
    (netkit.host_session_key)."""
    data = active_record(environ)
    if not data:
        return ''
    return hashlib.sha256(json.dumps(data, sort_keys=True).encode('utf-8')).hexdigest()[:8]


def same(game_mods, environ=None):
    """True when the active mods are the game's (folder and content hash, in order)."""
    return [(m['folder'], m['sha256']) for m in active_record(environ)] == [(m['folder'], m['sha256']) for m in game_mods or []]


# ---- the host's choice ----

SETTING = 'host_mods'   # game.read_settings(): the folder names of the mods the host ticked, kept for the next game
SERVER_MODS_ENV = 'X4LS_SERVER_MODS'   # START SERVER's answer (serverstart.py), JSON: a server has no Host form, and the player's
                                       # own launcher on the same PC keeps its ticks in the setting above


def chosen(local=None):
    from . import game
    value = game.read_settings(local).get(SETTING)
    if local is None and os.environ.get(SERVER_MODS_ENV):
        value = json.loads(os.environ[SERVER_MODS_ENV])
    return [name for name in value if isinstance(name, str)] if isinstance(value, list) else []


def choose(names, local=None):
    from . import game
    data = game.read_settings(local)
    data[SETTING] = [str(name) for name in names][:LIST_MAX]
    game.write_settings(data, local)
    return data[SETTING]


def host_entries(install, names, cache=None, workshop=None):
    """(entries, missing) of the host's chosen mods on this PC: each installed one with its content hash, in the order of
    the installed list; missing the chosen names no longer installed (said to the host, left out)."""
    local = installed(install, workshop)
    names = set(names)
    entries = [with_hash(local[name], cache) for name in sorted(local, key=str.lower) if picked(name, local[name], names)]
    found = {e['folder'] for e in entries} | {WORKSHOP_PREFIX + e['workshop'] for e in entries if e.get('workshop')}
    missing = [name for name in sorted(names) if name not in found]
    return entries, missing


def page_rows(install, names, workshop=None, known=None):
    """The Host form's mod rows: {folder, label, version, on, workshop} of every installed mod, by name. known (knownmods.
    Known.page_lines): the line under a mod with a known problem in multiplayer, as known in its row."""
    local = installed(install, workshop)
    names = set(names)
    said = known(local.values()) if known is not None else {}
    rows = [{'folder': name, 'label': label(entry)[:TEXT_MAX], 'version': str(entry.get('version') or '')[:TEXT_MAX],
             'on': bool(picked(name, entry, names)), 'workshop': entry['workshop'],
             **({'known': said[name]} if name in said else {})}
            for name, entry in local.items()]
    return sorted(rows, key=lambda row: row['label'].lower())


# ---- what a save names ----

def save_mods(head):
    """{extension id: version} of the non-DLC extensions a save's <patches> header names (head: game.save_head's text),
    or None without a header. X4 names there every extension the world was made with that is a save dependency."""
    if not head:
        return None
    start = head.find('<patches')
    if start < 0:
        return None
    end = min(i for i in (head.find('<history', start), head.find('</patches>', start), len(head)) if i >= 0)
    rows = {}
    for tag in re.findall(r'<patch\b[^>]*>', head[start:end]):
        values = {key: double or single for key, double, single in _ATTRIBUTE.findall(tag)}
        name = values.get('extension', '')
        if name and not name.startswith(DLC_PREFIX) and name not in OWN_EXTENSIONS:
            rows[name] = values.get('version', '')
    return rows


def save_refusal(head, game_mods):
    """Why a save does not fit the game's mod list (it names a mod the list lacks), or None. A mod of the list that the
    save does not name is fine: an extension whose content.xml says save="0" is no save dependency."""
    used = save_mods(head)
    if not used:
        return None
    listed = {m.get('id') for m in game_mods or []} | {m.get('folder') for m in game_mods or []}
    extra = sorted(name for name in used if name not in listed)
    if extra:
        return (f"the game's save was made with the mod(s) {', '.join(extra)}, which the game's mod list does not name: "
                'the host must pick them too')
    return None
