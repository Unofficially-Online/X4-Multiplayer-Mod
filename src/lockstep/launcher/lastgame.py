"""The game this player was in last, offered again on the Multiplayer page while it still runs (the owner's page, 1 Jan 2027: one
line above the list, 'You were in "Friday coop", and it still runs.' with Back into the game, which is JOINCODE of its code).

Only a game joined through the lobby server: the code is known and the server says whether the game is there. Kept for this
install (player.json 'last_game' = {code, name, at}) from the moment the game runs; the code is asked about when the page lists
the games, at most every ASK_S, and forgotten when the server does not know it any more or after HOLD_S. Nothing else is sent
than that question, which a join by the same code asks too."""
import time

from . import loadingchoice

KEY = 'last_game'
HOLD_S = 12 * 3600
ASK_S = 60.0


def remember(joined, path=None, now=None):
    """joined: the join's way back (netjoin, session_info['rejoin']); a host's, a LAN game's or none changes nothing."""
    joined = joined if isinstance(joined, dict) else {}
    if joined.get('role') == 'join' and joined.get('code'):
        loadingchoice.keep(KEY, {'code': str(joined['code']), 'name': str(joined.get('game_name') or ''), 'at': now or time.time()}, path)


def kept(path=None, now=None):
    value = loadingchoice._read(loadingchoice._file(path)).get(KEY)
    if not (isinstance(value, dict) and isinstance(value.get('code'), str) and value['code'] and isinstance(value.get('at'), (int, float))):
        return None
    if 0 <= (now or time.time()) - value['at'] <= HOLD_S:
        return value
    loadingchoice.keep(KEY, None, path)   # too old: neither the code nor the name stays in the file
    return None


def ask(master, errors, path=None, now=None):
    """The state's last_game = {name, code}, None when there is none to go back to. A server that does not answer forgets
    nothing."""
    game = kept(path, now)
    if game is None or master is None:
        return None
    try:
        found = master.code(game['code'])
    except errors as error:
        if getattr(error, 'status', 0) == 404:
            loadingchoice.keep(KEY, None, path)
        return None
    if not isinstance(found, dict) or found.get('compatible') is False:
        return None
    return {'name': str(found.get('name') or game['name'] or 'your last game'), 'code': game['code']}
