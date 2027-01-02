"""How this player shows to the others and sees them: the settings page's "Your colour" and "Names over the ships" (1 Jan 2027).

Until then both were to be typed in the chat of each game (/color, /nametags), which still counts for the game it is typed in.
Kept for this install beside the player's name (player.json 'color', 'nametags'); requests COLOR|<name or empty> and
NAMETAGS|<0/1>, state `look` = {color, nametags}. The session's config of this PC alone says them to its own chat and name
plates (config_lines): presentation only, no other PC is given them. A colour somebody else has already goes as with /color: the
chat says which one the player has instead (native_gate_chat.lua M.tell_color)."""
from . import loadingchoice

# The colours of the players (native_gate_ui_replay_core.lua K.PLAYER_PALETTE); '' is the one of the player's number.
COLORS = ('lime', 'violet', 'rose', 'mint', 'lavender', 'teal', 'blue', 'raspberry', 'bronze', 'steel', 'sand', 'orchid')


def _kept(path=None):
    return loadingchoice._read(loadingchoice._file(path))


def color(path=None):
    value = _kept(path).get('color')
    return value if value in COLORS else ''


def nametags(path=None):
    return _kept(path).get('nametags') is not False


def choose_color(name, path=None):
    if name not in COLORS and name != '':
        raise ValueError(name)
    loadingchoice.keep('color', name, path)


def choose_nametags(on, path=None):
    loadingchoice.keep('nametags', bool(on), path)


def page_view(path=None):
    return {'color': color(path), 'nametags': nametags(path)}


def config_lines(path=None):
    """This PC's lines of the session config; none where the player chose nothing."""
    own = color(path)
    return (f"X4LAN_CONFIG.native_gate_chat_color = '{own}'\n" if own else '') \
        + ('' if nametags(path) else 'X4LAN_CONFIG.native_gate_nametags = false\n')
