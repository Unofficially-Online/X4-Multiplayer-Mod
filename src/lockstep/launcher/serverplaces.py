"""The places of a server's game: who holds which one, and the ones its owner lets go (SETTINGS of the server package).

A place belongs to the first friend who played it: the waiting room and the lobby server give new friends a place nobody
played (waitroom.room_for, master games.free_slot). Nobody sits at a server to press Allow or Remove for a friend who never
comes back, so its owner names the place in SETTINGS. The next START leaves that friend's name out wherever the game's names
are read; the place counts as one nobody played, and the next new friend gets it with its ship, its money and, in a game with
a company each, the company. Once somebody sits there the place is his, and the entry is over."""
import json
import os
from pathlib import Path

ENV = 'X4LS_SERVER_PLACES'   # the file of the places let go ({slot: key of the name it had}), written by START, read by its server


def key_of(name):
    from . import savedgames
    return savedgames.name_key(name) if isinstance(name, str) else None


def let_go(path=None):
    """{slot: key} of the places let go; {} without a file."""
    path = path or os.environ.get(ENV)
    try:
        data = json.loads(Path(path).read_text(encoding='utf-8')) if path else {}
    except (OSError, ValueError):
        return {}
    return {int(k): v for k, v in data.items() if str(k).isdigit() and isinstance(v, str)} if isinstance(data, dict) else {}


def write(path, places):
    from . import serverkeep
    serverkeep.write_atomic(Path(path), json.dumps({str(k): v for k, v in sorted(places.items())}))


def names_left(names, places=None):
    """names ({slot: name}) without the friends whose place was let go. A new friend's name there has another key: it stays."""
    places = let_go() if places is None else places
    return {k: v for k, v in (names or {}).items() if not (str(k).isdigit() and int(k) in places and key_of(v) == places[int(k)])}


def info_left(info, places=None):
    """The round before's info (nethost.rejoin_info) as if nobody had played the places let go."""
    places = let_go() if places is None else places
    names, seated = info.get('names') or {}, info.get('seated') or {}
    gone = {slot for slot, key in places.items()
            if key in (key_of(names.get(str(slot))), key_of(seated.get(str(slot))))
            and key_of(seated.get(str(slot)) or names.get(str(slot))) == key}
    if not gone:
        return info
    out = dict(info, names={k: v for k, v in names.items() if int(k) not in gone},
               seated={k: v for k, v in seated.items() if int(k) not in gone},
               never=sorted({int(k) for k in info.get('never') or ()} | gone))
    if info.get('sat_as'):
        out['sat_as'] = {k: key for k, key in info['sat_as'].items() if int(k) not in gone}
    for field in ('sat', 'came'):
        if info.get(field):
            out[field] = [k for k in info[field] if int(k) not in gone]
    return out


def taken(info, log=print):
    """A session begins: a place let go in which somebody sits now is his."""
    path, places = os.environ.get(ENV), let_go()
    here = {int(k) for k, name in (info.get('seated') or {}).items() if str(k).isdigit() and name}
    if places and here & set(places):
        log(f'server: place(s) {", ".join(map(str, sorted(here & set(places))))}, let go in SETTINGS, have a new player')
        write(path, {k: v for k, v in places.items() if k not in here})


def holders(info):
    """{slot: name, '' for nobody} of the friends' places of a game (its record's info)."""
    names = {**(info.get('names') or {}), **{k: v for k, v in (info.get('seated') or {}).items() if v}}
    return {slot: names.get(str(slot)) or '' for slot in range(2, int(info.get('players') or 0) + 1)}
