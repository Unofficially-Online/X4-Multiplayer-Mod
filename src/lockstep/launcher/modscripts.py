"""The scripts a game's mods run in the background (md/*.xml, <mdscript name="...">), named to the gate.

Such a script listens to the whole galaxy and then asks 'is it the player's'. In a session the gate lets it hear an event
about a ship or station of a player with a company of their own as that player, and one in a player's own frame as theirs
(native_gate_mod_events; src/native/engine/x4/mission_owners/mods.h). It must know which scripts are a mod's: X4's own
have rules of their own. Nothing here knows a mod's name: the scripts are read from the files of the game's active mods
(mods.active), loose or in their catalogs, the same list on every PC of a game (same mods, same files). A file that only
changes one of X4's scripts (<diff>), or stands in X4's place (a subst catalog), names none.
"""
import io
import re
from pathlib import Path
from xml.etree import ElementTree

from . import gamedata, mods

NAME = re.compile(r'[A-Za-z_][A-Za-z0-9_]{0,127}')
FILE = re.compile(r'md/[^/]+\.xml', re.I)
NAMES_MAX = 2048   # as x4/mission_owners/mods.h's list (MPP_MODS)
HEAD_BYTES = 1 << 16   # a script's first tag stands behind a comment at most


def heads(folder):
    """{lower-case path: the first bytes} of a mod folder's md files as X4 reads them: a loose one before the catalogs',
    the last catalog before the others."""
    folder, out = Path(folder), {}
    for cat in sorted(folder.glob('ext_[0-9][0-9].cat')):
        data = cat.with_suffix('.dat')
        if not data.is_file():
            continue
        offset = 0
        with open(data, 'rb') as dat:
            for path, size in gamedata.index(cat):
                if FILE.fullmatch(path):
                    dat.seek(offset)
                    out[path.lower()] = dat.read(min(size, HEAD_BYTES))
                offset += size
    for path in (folder / 'md').glob('*') if (folder / 'md').is_dir() else ():
        if FILE.fullmatch(f'md/{path.name}') and path.is_file():
            with open(path, 'rb') as text:
                out[f'md/{path.name}'.lower()] = text.read(HEAD_BYTES)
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
    out = set()
    for _, folder in mods.links(environ):
        try:
            out.update(name for name in map(script_name, heads(folder).values()) if name)
        except (OSError, ValueError):   # a catalog that is none: X4 reads nothing from it either
            continue
    return sorted(out)[:NAMES_MAX]


def config_line(environ=None):
    """The config line that names them to the gate; '' when no mod of the game has one."""
    found = names(environ)
    return 'X4LAN_CONFIG.native_gate_mod_scripts = {%s}\n' % ', '.join(f"'{name}'" for name in found) if found else ''
