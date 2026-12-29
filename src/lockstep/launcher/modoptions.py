"""What a mod's menu code keeps on this PC (X4's savedvariable of storage userdata, written into the profile's uidata.xml).

A mod names such a variable in its ui.xml; X4 loads it at its start and writes it back when it ends. Some mods hand the
table to their scripts, so in a session it is part of the world and must be the same on every PC: the gate makes it the
game's (native_gate_mod_saved, config_line), and X4 then writes the GAME's options into the profile of every player.

A player's own options are never written over by that. The launcher keeps each player's own values beside uidata.xml
(STATE) and puts them back before X4 starts again (carry). New ones are taken only from a game this PC began: a joined
game's are its host's, a continued save's are the save's (borrowed). Tables the game never made its own, a menu mod's
map settings, are the player's in every game: the gate leaves the names of the others in X4LAN_MOD_SHARED. A mod that is
used in multiplayer for the first time brings the options of the player's own single-player profile, which is only read.

Nothing here knows a mod's name: the variables are read from the ui.xml of the game's active mods (mods.active).
"""
import json
import re
from pathlib import Path
from xml.etree import ElementTree

from . import gamedata, mods

STATE = 'x4online_mod_options.json'   # in the multiplayer profile, beside uidata.xml
UI_DATA = 'uidata.xml'
NAME = re.compile(r'[A-Za-z_][A-Za-z0-9_]{0,63}')
NOT_A_MODS = re.compile(r'__CORE_|X4LAN_')   # X4's own menus' and ours
NAMES_MAX = 32   # as native_gate_mod_options_core.lua NAMES_MAX: a longer list turns its part off
UI_XML_BYTES = 1 << 20
VALUE_BYTES = 1 << 20
STATE_BYTES = 8 << 20
EMPTY = b'<?xml version="1.0" encoding="UTF-8"?>\n<uidata version="1">\n  <data environment="menus">\n</data>\n</uidata>\n'
BODY = re.compile(rb'(<data environment="menus"[^>]*>[^\n]*\n)(.*?)(^[ \t]*</data>)', re.S | re.M)
START = re.compile(rb'([A-Za-z_][A-Za-z0-9_]*) = ')
QUOTE = re.compile(rb'\\.|&quot;', re.S)
SHARED_NAME = re.compile(rb'&quot;([A-Za-z_][A-Za-z0-9_]{0,63})&quot;')

SHARED = 'X4LAN_MOD_SHARED'   # the gate's list of the tables the game made its own; absent: all of them count as such

ran_borrowed = None   # the profile folder whose X4 plays or played a game with borrowed options since its last prepare


# ---- which variables ----

def ui_xml(folder):
    """The bytes of a mod's ui.xml: the loose file, else the one of its catalogs (the last wins, as in X4); None without."""
    folder = Path(folder)
    loose = folder / 'ui.xml'
    if loose.is_file():
        return loose.read_bytes() if loose.stat().st_size <= UI_XML_BYTES else None
    found = None
    for cat in sorted(folder.glob('ext_[0-9][0-9].cat')) + sorted(folder.glob('subst_[0-9][0-9].cat')):
        if not cat.with_suffix('.dat').is_file():
            continue
        offset = 0
        for path, size in gamedata.index(cat):
            if path.lower() == 'ui.xml':
                found = (cat.with_suffix('.dat'), offset, size)
            offset += size
    if found is None or found[2] > UI_XML_BYTES:
        return None
    with open(found[0], 'rb') as dat:
        dat.seek(found[1])
        return dat.read(found[2])


def declared(folder):
    """The names of the variables a mod folder keeps on the PC ([] when its ui.xml is missing or no XML)."""
    try:
        data = ui_xml(folder)
        rows = [] if data is None else list(ElementTree.fromstring(data).iter('savedvariable'))
    except (OSError, ValueError, ElementTree.ParseError):
        return []
    names = [row.get('name') or '' for row in rows if (row.get('storage') or '').lower() == 'userdata']
    return [name for name in names if NAME.fullmatch(name) and not NOT_A_MODS.match(name)]


def saved_names(environ=None):
    """The variables of all active mods, sorted: the same list on every PC of a game (same mods, same files)."""
    names = {name for _, folder in mods.links(environ) for name in declared(folder)}
    return sorted(names)[:NAMES_MAX]


def has_lua(folder):
    """X4 loads a mod's Lua by its ui.xml. A file that cannot be read counts: X4 may read it."""
    try:
        return ui_xml(folder) is not None or (Path(folder) / 'ui.xml').is_file()
    except (OSError, ValueError):
        return True


def config_line(environ=None):
    """The config line that tells the gate their names; '' when no mod of the game has Lua. An empty list: there is Lua
    and nothing kept, and what it says before the first step waits all the same (native_gate_mod_options_core.lua)."""
    names = saved_names(environ)
    if not names and not any(has_lua(folder) for _, folder in mods.links(environ)):
        return ''
    return 'X4LAN_CONFIG.native_gate_mod_saved = {%s}\n' % ', '.join(f"'{name}'" for name in names)


# ---- X4's file ----

def blocks(body):
    """[(name or None, bytes)] of the text between <data> and </data>, nothing left out: X4 writes `NAME = value` for each
    variable, a value may span lines. A line inside a text value begins no variable, whatever stands in it."""
    out, inside = [], False
    for line in body.splitlines(keepends=True):
        start = None if inside else START.match(line)
        if start or not out:
            out.append([start.group(1).decode('ascii') if start else None, b''])
        out[-1][1] += line
        if sum(m.group() == b'&quot;' for m in QUOTE.finditer(line)) % 2:
            inside = not inside
    return out


def variables(data):
    """{name: its bytes} of an uidata.xml's menu variables; {} for None or a file of another shape."""
    match = BODY.search(data) if data else None
    return {name: text for name, text in blocks(match.group(2)) if name} if match else {}


def with_values(data, values):
    """The file with the variables of `values` set ({name: bytes}, None: taken out), every other byte as it was. None when
    the file has another shape."""
    match = BODY.search(data)
    if match is None:
        return None
    body = b''.join(text for name, text in blocks(match.group(2)) if name not in values)
    if body and not body.endswith(b'\n'):
        body += b'\n'
    for name in sorted(values):
        if values[name] is not None:
            body += values[name] if values[name].endswith(b'\n') else values[name] + b'\n'
    return data[:match.start(2)] + body + data[match.end(2):]


# ---- the player's own values ----

def read_state(folder):
    """{names, borrowed, own} as the last prepare left it: the variables of the game's mods then, whether X4 played a game
    with borrowed options since, and the player's own values {name: bytes}."""
    empty = {'names': [], 'borrowed': False, 'own': {}}
    path = Path(folder) / STATE
    try:
        if path.stat().st_size > STATE_BYTES:
            return empty
        data = json.loads(path.read_text(encoding='utf-8'))
        own = {name: text.encode('utf-8', 'surrogateescape') for name, text in data['own'].items() if usable(name, text)}
        return {'names': [n for n in data['names'] if isinstance(n, str)], 'borrowed': data['borrowed'] is True, 'own': own}
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        return empty


def usable(name, text):
    return (isinstance(text, str) and NAME.fullmatch(name) and not NOT_A_MODS.match(name) and len(text) <= VALUE_BYTES
            and text.startswith(name + ' = '))


def state_bytes(state):
    own = {name: text.decode('utf-8', 'surrogateescape') for name, text in state['own'].items()}
    return json.dumps(dict(state, own=own), indent=1, sort_keys=True, ensure_ascii=True).encode('ascii') + b'\n'


def carry(folder, source, data, environ=None):
    """(uidata.xml's bytes, STATE's bytes, a note) for a profile about to be made again. data: the bytes that would go in
    (profile.kept_ui_memory); folder: the profile as X4 left it; source: the player's own profile, only read, or None.
    (data, None, '') when no mod of this or the last game keeps anything."""
    global ran_borrowed
    ran_borrowed = None
    names, state = saved_names(environ), read_state(folder)
    if not names and not state['names'] and not state['own']:
        return data, None, ''
    there, own = variables(data), dict(state['own'])
    foreign = set(state['names']) if state['borrowed'] else set()   # what the last X4 left there is the game's
    if SHARED in there:
        foreign &= {name.decode('ascii') for name in SHARED_NAME.findall(there[SHARED])}
    for name in state['names']:
        if name in there and name not in foreign and len(there[name]) <= VALUE_BYTES:
            own[name] = there[name]
    single = None
    for name in names:
        if name in own:
            continue
        if name in there and name not in foreign:
            value = there[name]
        else:
            single = variables(read_bytes(source)) if single is None else single
            value = single.get(name)
        if value is not None and len(value) <= VALUE_BYTES:
            own[name] = value
    if len(own) > NAMES_MAX:   # names of mods no longer used go first
        own = {name: own[name] for name in (names + sorted(set(own) - set(names)))[:NAMES_MAX] if name in own}
    put = {name: own.get(name) for name in set(names) | foreign}
    if SHARED in there:
        put[SHARED] = None   # the next session writes its own list
    made = with_values(data if data else EMPTY, put) if data or any(v is not None for v in put.values()) else data
    note = ''
    if made is None:
        made, note = data, f'mod options: {UI_DATA} has another shape, left as it is'
    elif names or foreign:
        note = f'mod options: {sum(name in own for name in names)} of {len(names)} of the player\'s own' + (
            ', what the last game left is out' if foreign else '')
    return made, state_bytes({'names': names, 'borrowed': mods.borrowed(environ), 'own': own}), note


def read_bytes(folder):
    try:
        return (Path(folder) / UI_DATA).read_bytes() if folder is not None else None
    except OSError:
        return None


# ---- whose game X4 plays ----

def plays_borrowed(folder):
    """X4 with this profile now plays a joined game or a continued save: from here on what it writes there is the game's,
    not the player's."""
    global ran_borrowed
    state = read_state(folder)
    if not state['names']:
        return
    ran_borrowed = str(folder)
    if state['borrowed']:
        return
    path = Path(folder) / STATE
    part = path.with_name(path.name + '.part')
    part.write_bytes(state_bytes(dict(state, borrowed=True)))
    part.replace(path)


def start_again_why(folder, environ=None):
    """Why X4 must start again before the player begins a new game, or None: this X4 still holds another game's options."""
    if ran_borrowed == str(folder) and not mods.borrowed(environ) and saved_names(environ):
        return 'this X4 still has the mod options of the last game'
    return None
