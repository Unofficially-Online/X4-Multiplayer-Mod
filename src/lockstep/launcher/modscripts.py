"""The scripts a game's mods run in the background (md/*.xml, <mdscript name="...">), named to the gate.

Such a script listens to the whole galaxy and then asks 'is it the player's'. In a session the gate lets it hear an event
about a ship or station of a player with a company of their own as that player, and one in a player's own frame as theirs
(native_gate_mod_events; src/native/engine/x4/mission_owners/mods.h). It must know which scripts are a mod's: X4's own
have rules of their own. Nothing here knows a mod's name: the scripts are read from the files of the game's active mods
(mods.active), loose or in their catalogs, the same list on every PC of a game (same mods, same files). A file that only
changes one of X4's scripts (<diff>), or stands in X4's place (a subst catalog), names none.
"""
import io
import os
import re
import time
from pathlib import Path
from xml.etree import ElementTree

from . import gamedata, mods

NAME = re.compile(r'[A-Za-z_][A-Za-z0-9_]{0,127}')
FILE = re.compile(r'md/[^/]+\.xml', re.I)
NAMES_MAX = 2048   # as x4/mission_owners/mods.h's list (MPP_MODS)
HEAD_BYTES = 1 << 16   # a script's first tag stands behind a comment at most
SCRIPT_BYTES = 1 << 24   # a whole script (scripts)
CATALOG = re.compile(r'ext_[0-9][0-9]\.cat', re.I)
TRIES, WAIT_S = 3, 0.4   # another program (a virus scanner) holds a file for a moment


def heads(folder, most=HEAD_BYTES):
    """{lower-case path: the first bytes (MOST of them)} of a mod folder's md files as X4 reads them: a loose one before the catalogs',
    the last catalog before the others. OSError: a file or a folder this PC cannot read (listdir says so; glob gives an
    empty list for a folder without rights)."""
    folder, out = Path(folder), {}
    try:
        inside = os.listdir(folder)
    except FileNotFoundError:   # no such mod here: the content check's matter (mods.compare)
        return out
    for cat in (folder / name for name in sorted(inside) if CATALOG.fullmatch(name)):
        data = cat.with_suffix('.dat')
        if not data.is_file():
            continue
        offset = 0
        with open(data, 'rb') as dat:
            for path, size in gamedata.index(cat):
                if FILE.fullmatch(path):
                    dat.seek(offset)
                    out[path.lower()] = dat.read(min(size, most))
                offset += size
    try:
        loose = sorted(os.listdir(folder / 'md'))
    except (FileNotFoundError, NotADirectoryError):
        return out
    for path in (folder / 'md' / name for name in loose):
        if FILE.fullmatch(f'md/{path.name}') and path.is_file():
            with open(path, 'rb') as text:
                out[f'md/{path.name}'.lower()] = text.read(most)
    return out


def script_name(head):
    """The name a script's first tag gives it; None for another file."""
    try:
        for _event, tag in ElementTree.iterparse(io.BytesIO(head), events=('start',)):
            name = tag.get('name') or '' if tag.tag == 'mdscript' else ''
            return name if NAME.fullmatch(name) else None
    except (ElementTree.ParseError, ValueError):
        pass
    return None


def names(environ=None):
    """The scripts of all active mods, sorted, each once."""
    return sorted({name for files in _of_all(environ, HEAD_BYTES) for name in map(script_name, files.values()) if name})[:NAMES_MAX]


def _read(folder, most):
    """heads, with patience for a file another program holds for a moment. A catalog that is none gives nothing, as in X4,
    and on every PC alike (same files)."""
    for left in reversed(range(TRIES)):
        try:
            return heads(folder, most)
        except ValueError:
            return {}
        except OSError:
            if not left:
                raise
            time.sleep(WAIT_S)


def _file(error, folder):
    """'md/a.xml', the file of an OSError in FOLDER, lower case; 'its folder' for the folder itself."""
    try:
        name = Path(error.filename).relative_to(folder).as_posix().lower()
    except (TypeError, ValueError):
        name = '.'
    return 'its folder' if name == '.' else name


def mark(entries):
    """As the game's mods become active: one whose scripts this PC cannot read is marked with the first file it cannot read
    (mods.UNREAD, in the game's list) and why (mods.UNREAD_WHY, this PC's own words, for its log). A marked mod gives nothing
    to the lists here. Whether the PCs of a game have the same marks is asked at the join (mods.unread_apart)."""
    for mod in entries:
        try:
            _read(mod['path'], SCRIPT_BYTES)
        except OSError as error:
            mod[mods.UNREAD] = _file(error, mod['path'])
            mod[mods.UNREAD_WHY] = error.strerror or type(error).__name__


def _of_all(environ, most):
    """The md files of every active mod that is not marked, the first MOST bytes of each, in the mods' order. One that could
    be read when the game's mods became active, and cannot now, ends the start: the other PCs' lists have it."""
    out = []
    for mod in mods.active(environ):
        if not mod.get(mods.UNREAD):
            try:
                out.append(_read(mod['path'], most))
            except OSError as error:
                raise SystemExit(f'This PC can no longer read the scripts of the mod {mods.label(mod)} '
                                 f'({_file(error, mod["path"])}: {error.strerror or type(error).__name__}). Start or join again.') from None
    return out


def scripts(environ=None):
    """Every active mod's md files, whole: [{lower-case path: bytes}] in the mods' order."""
    return _of_all(environ, SCRIPT_BYTES)


def config_line(environ=None):
    """The config line that names them to the gate; '' when no mod of the game has one."""
    found = names(environ)
    return 'X4LAN_CONFIG.native_gate_mod_scripts = {%s}\n' % ', '.join(f"'{name}'" for name in found) if found else ''
