"""The host's page choice "Autosave" (native_gate_lobby.lua): every how many minutes a game saves itself on every player's PC.

It is set before the game begins, for a new game and for one that goes on (the owner, 1 Jan 2027: "the autosave setting ...
should be in the host settings at game start ... set autosaves to default to every 20 min going forward"). HOST and CONTINUE
carry autosave=<off|minutes> when the host chose another one than the page showed; without it:

- a new game takes the host's last choice for a new game (player.json 'autosave'), DEFAULT without one;
- a game that goes on keeps what it had. What an older release's recipe says was nobody's choice (15 minutes, or none with
  open places): MARK in the recipe (build_play_overlay.py) tells the two apart, and without it the game is as a new one.

A Resync is a game that goes on. The interval is the session's own (the recipe's 'save_every', native_gate_save_every), the
same on every PC. A dedicated server has its own (netkit.SERVER_SAVE_EVERY), a game with a native Linux X4 has none."""
from . import loadingchoice

DEFAULT = 20
CHOICES = (0, 5, 10, 15, 20, 30, 60)   # minutes, 0: off (the probe's AUTOSAVE_MINUTES, the page's UI.AUTOSAVE_CHOICES)
WORDS = {'off' if minutes == 0 else str(minutes): minutes for minutes in CHOICES}   # autosave=<word>
KEY = 'autosave'
MARK = 'save_every_known'   # build_play_overlay.py's recipe field


def valid(value):
    return type(value) in (int, float) and value in CHOICES


def chosen(path=None):
    """The host's last choice for a new game, DEFAULT without one."""
    value = loadingchoice._read(loadingchoice._file(path)).get(KEY)
    return int(value) if valid(value) else DEFAULT


def choose(minutes, path=None):
    """Keep the choice for the next new game, also when it is today's default."""
    loadingchoice.keep(KEY, int(minutes), path)


def of_recipe(recipe):
    """The minutes a game was made with, None when its recipe is from before this choice."""
    value = recipe.get('save_every') if isinstance(recipe, dict) and recipe.get(MARK) is True else None
    return value if type(value) in (int, float) and value >= 0 else None


def wanted(word, saved=None, path=None):
    """The minutes of the game to host: the request's word, else what the saved game had, else the host's own choice."""
    if word in WORDS:
        return WORDS[word]
    own = (saved or {}).get('autosave')
    return own if own is not None else chosen(path)


def page_view(path=None):
    """The state's 'autosave' for the page's row."""
    return {'minutes': chosen(path)}
