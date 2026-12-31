"""The host's page switch "Dynamic Sector Loading" (native_gate_lobby.lua, LOADING|0/1): on or off for the games this
PC hosts or continues from the page. No player needs a command window for it any more.

On, each PC computes the full detail only around its own player while the players are in different sectors
(perf_engine/src/split_attention). The choice is kept for this install (player.json 'sector_loading', beside the
player's name) and counts for the next game made here, a Resync of it included: a request that comes while a game is
being made or played is refused (netplay). It is a switch of the simulation, so every player of the game gets the
host's: hostswitches.host_list puts it into the recipe, config_lines into every config.lua. A joiner's own choice
counts for nothing in another host's game.

DEFAULT is the one place that says what a host who never touched the switch gets. The library's own default is ON
(split_attention/mod.rs mode(): unset = 2), so On leaves the variable unset and only Off sets it (0): a game with the
loading on starts bit for bit as it did before the switch was there.

X4MP_SPLIT_ATTENTION set on this PC to a value the library knows wins over the page, which then shows it and cannot
change it. MARK tells the page's own 0 from such a value, in the environment too: a launcher started by this one
inherits both.

`x4ls host` and `x4ls server` have no page: the variable alone counts there, and unset is the library's default."""
import json
import os
from pathlib import Path

from . import hostswitches

DEFAULT = True
SWITCH = 'X4MP_SPLIT_ATTENTION'
OFF = '0'
ACTIVE = '2'      # the library's mode that loads by sector; 1 only watches
MARK = 'X4LS_PAGE_LOADING'   # 'was:<the variable before>' while it holds the page's choice (never empty: Windows drops those)
WAS = 'was:'
KEY = 'sector_loading'


def _file(path=None):
    from . import playername
    return Path(path or playername.player_file())


def _read(path):
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def chosen(path=None):
    """The player's choice on the page, DEFAULT without one."""
    value = _read(_file(path)).get(KEY)
    return value if isinstance(value, bool) else DEFAULT


def choose(on, path=None):
    """Keep the page's choice, also when it is today's default: a later version with another one does not change it."""
    keep(KEY, bool(on), path)


def keep(key, value, path=None):
    """One choice into this install's player.json, beside the others in it."""
    path = _file(path)
    data = _read(path)
    data[key] = value
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(path.name + '.tmp')
    temp.write_text(json.dumps(data, indent=1), encoding='utf-8')
    os.replace(temp, path)


def by_hand(environ=None):
    """The value set on this PC (setx, a rig), '' without one. What put_in set is not by hand, nor what the host of the
    game joined last has (hostswitches.take), nor a value the library does not know (hostswitches takes that as unset)."""
    env = os.environ if environ is None else environ
    value = '' if MARK in env else hostswitches.own(SWITCH, env)
    return value if hostswitches.allowed(SWITCH, value) else ''


def page_view(environ=None, path=None, old_server=False):
    """The state's 'loading' for the page: {'on', 'fixed': the variable that decides here, '' when the page does}, and
    'old_server' when the lobby server cannot carry it (netplay.sectors_as_the_relay_can): the page says so."""
    fixed = by_hand(environ)
    view = {'on': fixed == ACTIVE, 'fixed': f'{SWITCH}={fixed}'} if fixed else {'on': chosen(path), 'fixed': ''}
    return dict(view, old_server=True) if old_server else view


def take_out(environ=None):
    """The variable as it was before put_in: this PC joins a game, or makes the next one."""
    env = os.environ if environ is None else environ
    if MARK in env:
        before = env[MARK].removeprefix(WAS)
        if before:
            env[SWITCH] = before
        else:
            env.pop(SWITCH, None)
        del env[MARK]


def put_in(log=None, environ=None, path=None):
    """A game is made here: the choice into the environment, before the list for the joiners and any config.lua is made
    from it. Returns whether the game has the loading on."""
    env = os.environ if environ is None else environ
    take_out(env)
    view = page_view(env, path)
    if not view['on'] and not view['fixed']:
        env[MARK] = WAS + (env.get(SWITCH) or '')
        env[SWITCH] = OFF
    if log:
        log(f'loading: Dynamic Sector Loading {"on" if view["on"] else "off"} for this game '
            + (f'({view["fixed"]} is set on this PC)' if view['fixed'] else '(the page\'s switch)'))
    return view['on']
