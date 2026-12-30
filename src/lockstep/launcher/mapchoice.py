"""The page's switch "Map in the browser" (native_gate_lobby.lua, WEBMAP|0/1): whether this PC offers the map of the
running game in its own browser (webmap/playing.py, docs/WEBMAP.md). Off until the player turns it on.

It is this PC's alone: no other player needs it, sees it or gets anything of it, and nothing of it is in the simulation.
The choice is kept for this install (player.json 'browser_map') and counts from the next start or load of a game on.

X4LS_WEBMAP is what the launcher asks (session.client_tail, local_webmap): put_in sets it to the page's choice when the
page's launcher starts and at every click. Set on this PC by hand, or by --webmap, it wins; the page then shows it and
cannot change it. MARK tells the page's own value from such a one, in a launcher started by this one too.

`x4ls host`, `join` and `play` have no page: the variable or --webmap alone counts there."""
import os
import sys

from . import loadingchoice

DEFAULT = False
SWITCH = 'X4LS_WEBMAP'
MARK = 'X4LS_PAGE_WEBMAP'
KEY = 'browser_map'


def chosen(path=None):
    """The player's choice on the page, DEFAULT without one."""
    value = loadingchoice._read(loadingchoice._file(path)).get(KEY)
    return value if isinstance(value, bool) else DEFAULT


def choose(on, path=None):
    loadingchoice.keep(KEY, bool(on), path)


def by_hand(environ=None):
    """'1' or '0' as set on this PC, '' without one."""
    env = os.environ if environ is None else environ
    value = '' if MARK in env else env.get(SWITCH, '')
    return value if value in ('0', '1') else ''


def page_view(environ=None, path=None):
    """The state's 'webmap' for the page: {'on', 'fixed': the variable that decides here, '' when the page does, 'window':
    whether this PC has the loading window with its button (progresswin: Windows; elsewhere the log has the address)}."""
    fixed = by_hand(environ)
    return {'on': fixed == '1' if fixed else chosen(path), 'fixed': f'{SWITCH}={fixed}' if fixed else '',
            'window': sys.platform == 'win32'}


def put_in(environ=None, path=None):
    """The page's choice into the environment, unless this PC has its own; the view."""
    env = os.environ if environ is None else environ
    view = page_view(env, path)
    if not view['fixed']:
        env.pop(SWITCH, None)
        env.pop(MARK, None)
        if view['on']:
            env[SWITCH] = env[MARK] = '1'
    return view
