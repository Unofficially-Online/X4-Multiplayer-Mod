"""The host's page choice "Joining" (native_gate_lobby.lua, JOINWAY|safe or JOINWAY|fast): how a friend comes into a game that runs.

safe: everybody saves and reloads together, with the friend in it (waitroom.py, letin.py). Nothing of the running game is
handed to one PC alone, so nothing can be missing there; the others stand for one Resync.
fast: only the friend loads, the others play on (experimental: netplay.auto_open_on, the open places of a running game). That is
for the second player alone: from the third on a join goes the safe way here too (main, 28 Dec 2026: with the two others in
different sectors 983 of 1,150 bodies were missing on the third PC). Set by hand (SWITCH) it is for everybody, for tests; SECOND
set there is the page's fast way, for tests; with x4ls server its own X4 counts as the first player.

THE FAST WAY IS NOT OFFERED (FAST_OFFERED; the owner, 28 Dec 2026: "disable unsafe hotjoins till 0.30"): the page has no
choice, and every friend of every game comes in by the common reload, however he comes (code, public list, LAN, back after a lost
line). A 'fast' from before, in player.json or of a game that began so, counts as safe and stays written. The quick Resync is
the same road (one friend sent out alone and back by the join package: rejoin.Watch.join_possible), so it goes with it: every
Resync reloads everybody (quick_resync). Only SWITCH set by hand still opens the road, for our tests.

The choice is kept for this install (player.json 'join_way') and counts for the next game made or continued here; a Resync goes on
with what its game began with (of_game). It is the host's alone: the simulation does not know it. X4MP_JOIN_WAY set on this PC to
one of the words wins over the page, which then shows it and cannot change it."""
import json
import os
from dataclasses import replace

from . import loadingchoice

FAST_OFFERED = False   # the one switch; the text above
SAFE, FAST = WAYS = ('safe', 'fast')
SECOND = 'second'
DEFAULT = SAFE       # the one place that says what a host who never chose gets
SWITCH = 'X4MP_JOIN_WAY'
KEY = 'join_way'
# From the third player on the waiting room, with the fast way chosen, too. The one switch of that stop: False once a third
# player's own load is shown to have every body of every sector with a player in it.
THIRD_BY_THE_ROOM = True


def offered(environ=None):
    """Whether a friend can come into a running game of this PC alone, the others playing on."""
    return FAST_OFFERED or by_hand(environ) in (FAST, SECOND)


def chosen(path=None):
    value = loadingchoice._read(loadingchoice._file(path)).get(KEY)
    return value if value == SAFE or value == FAST and FAST_OFFERED else DEFAULT


def choose(way, path=None):
    """Keep the page's choice, also when it is today's default. Without the choice nothing is written."""
    if way not in WAYS or not FAST_OFFERED:
        return
    path = loadingchoice._file(path)
    data = loadingchoice._read(path)
    data[KEY] = way
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(path.name + '.tmp')
    temp.write_text(json.dumps(data, indent=1), encoding='utf-8')
    os.replace(temp, path)


def by_hand(environ=None):
    value = (os.environ if environ is None else environ).get(SWITCH, '').strip().lower()
    return value if value in (*WAYS, SECOND) else ''


def second_only(way, environ=None):
    """Whether the way of a game lets one friend in the fast way and those after him by the waiting room (THIRD_BY_THE_ROOM);
    where nobody can come into the running game, all of them wait there."""
    return way == FAST and by_hand(environ) != FAST


def page_view(environ=None, path=None):
    """The state's 'join_way' for the page: {'way', 'fixed': the variable that decides here, '' when the page does},
    and 'every': True where the fast way is for every friend. None: there is nothing to choose, and the page has no such row."""
    fixed = by_hand(environ)
    if not fixed and not FAST_OFFERED:
        return None
    return {'way': FAST if fixed == SECOND else fixed or chosen(path),
            **({'every': True} if fixed == FAST or not THIRD_BY_THE_ROOM else {}),
            'fixed': f'{SWITCH}={fixed}' + (', for every friend' if fixed == FAST else '') if fixed else ''}


def of_game(rejoin, environ=None, path=None):
    """The way of the game that is made now: a Resync's next round has its game's (rejoin: config.rejoin)."""
    kept = (rejoin or {}).get('join_way')
    if kept not in WAYS:
        kept = (page_view(environ, path) or {}).get('way', DEFAULT)
    return kept if kept == SAFE or offered(environ) else SAFE


def quick_resync(rejoin, environ=None, path=None):
    """Whether a Resync of this game may send players out alone and take them back into the running game (netlobby.rejoin_watch)."""
    return of_game(rejoin, environ, path) != SAFE


def places_open(request):
    """How many places the request leaves open for players who come while the game runs."""
    return int(getattr(request, 'open', 0) or 0) + len(getattr(request, 'open_slots', ()) or ())


def request_for(request, way):
    """In the safe way no place of a running game is open: places asked for as drop-in places are ordinary ones, and who does
    not sit in one when the game starts comes in by the waiting room."""
    if way != SAFE:
        return request
    if request.kind == 'HOST' and request.players and request.open:
        return replace(request, players=request.players + request.open, open=0)
    if request.kind == 'CONTINUE' and request.open_slots:
        return replace(request, open_slots=())
    return request
