"""Mods added to a game that goes on from a save (docs/MODS.md "Adding mods to a saved game").

The page's Continue form shows the mods the save was made with (they stay on) and offers the others of this PC. What the
host ticks there is kept for that one save (SETTING) and counts only for a CONTINUE that says so (its mods=1): without it
a saved game goes on as before, with exactly its own mods. The game that goes on names all of them in its recipe, the
save's first in their order and the new ones behind; so its joiners are asked for the new ones by name, and its own saves
hold the longer list. The save it began from is not written to.

A Resync or /restart goes on with the mods the game runs: a save from before a mod was added gets it again (still_on).
X4 loads extensions in an order of its own (gamedata.x4_order), the same on every PC."""
import json
import os
from pathlib import Path

from . import mods

SWITCH = 'X4LS_ADD_MODS'    # '0': no such rows on the page, and a saved game runs its own mods alone
SETTING = 'save_mods'       # game.read_settings(): {'save': <save id>, 'mods': [folders]}: the ticks for one save
OWN_SHOWN = 6               # the save's own mods named in the page's line; the others are counted
NEW_SHOWN = 3               # the added ones in theirs (the page shows 320 bytes of a line)


def on():
    return os.environ.get(SWITCH, '1').strip() != '0'


# ---- the host's ticks ----

def ticked(save_id, local=None):
    """The folders ticked for this save, [] for another one's or none."""
    from . import game
    kept = game.read_settings(local).get(SETTING) if save_id and on() else None
    if not isinstance(kept, dict) or kept.get('save') != save_id or not isinstance(kept.get('mods'), list):
        return []
    return [name for name in kept['mods'] if isinstance(name, str)][:mods.LIST_MAX]


def tick(save_id, names, local=None):
    """The ticks for this save are these from now on (another save's are forgotten)."""
    from . import game
    data = game.read_settings(local)
    if names:
        data[SETTING] = {'save': save_id, 'mods': [str(name) for name in names][:mods.LIST_MAX]}
    else:
        data.pop(SETTING, None)
    game.write_settings(data, local)


def here(own, local):
    """The folders on this PC of the save's own mods (entries of mods.compare: they carry the names of the game's record)."""
    by_path = {str(entry['path']): name for name, entry in local.items()}
    return [by_path.get(str(entry['path']), entry['folder']) for entry in own]


def choice(own, added, folder, turn_on, local, dlcs):
    """(added, lines) after one mod was turned on or off: the Host form's rules (mods.choice) over the save's own mods and
    the added ones, and the save's own stay on whatever happens."""
    own = here(own, local)
    if folder in own or folder not in local:
        return list(added), []
    base = mods.needed(own, local, dlcs)[0]   # what the save's own need and the save lacks is not this mod's doing
    names, lines = mods.choice(base + [name for name in added if name not in base], folder, turn_on, local, dlcs)
    wanted = mods.needed([name for name in names if name not in base], local, dlcs)[0]
    return [name for name in wanted if name not in own], lines


# ---- the game that goes on ----

def same_mod(one, other):
    return bool(one.get('workshop')) and one.get('workshop') == other.get('workshop') or one['folder'] == other['folder']


def beside(own, more):
    """The save's entries in their order, then those of `more` that are not among them."""
    out = list(own)
    for entry in more:
        if not any(same_mod(entry, known) for known in out):
            out.append(entry)
    return out


def still_on(saved, info):
    """The mods (record) of the game that was running (info: its rejoin_info) which the save its next round begins from
    does not name: it is from before they were added."""
    ran = (info or {}).get('mods') if isinstance(info, dict) else None
    if not on() or not isinstance(ran, list):
        return []
    own = [mod for mod in saved.get('mods') or [] if isinstance(mod, dict) and mod.get('folder')]
    return [mod for mod in ran if isinstance(mod, dict) and mod.get('folder') and not any(same_mod(mod, known) for known in own)]


def for_continue(saved, request, info=None):
    """saved, with what its game gets besides its own mods: 'add_mods', the folders ticked for it when the CONTINUE says
    mods=1, or 'still_mods', the record of the running game's (still_on). Without either: saved itself."""
    still = still_on(saved, info)
    if still:
        return dict(saved, still_mods=still)
    names = (ticked(saved.get('id')) or ticked(getattr(request, 'save', ''))) if getattr(request, 'mods', False) else []
    return dict(saved, add_mods=names) if names else saved


def recipe_mods(recipe):
    """The mod list of a game made from this recipe of its save when mods were added to it, else None: the active ones, when
    they are the save's own and others behind them."""
    if not on():
        return None
    now, own = mods.active_record(), (recipe or {}).get('mods') or []
    if len(now) <= len(own) or [mod['folder'] for mod in now[:len(own)]] != [mod.get('folder') for mod in own]:
        return None
    return now


def session_key(milestone):
    """'' for a game that goes on with the save's own mods, else the part of its session's folder name that keeps it apart
    from that one's."""
    if not mods.key():
        return ''
    from .milestone import sidecar_of
    try:
        recipe = json.loads(Path(sidecar_of(milestone)).read_text(encoding='utf-8')).get('recipe')
    except (OSError, ValueError, AttributeError):
        return ''
    return f'-m{mods.key()}' if isinstance(recipe, dict) and recipe_mods(recipe) is not None else ''


# ---- the page ----

def names_line(entries, most=OWN_SHOWN):
    names = [mods.plain_name(entry)[:40] for entry in entries]
    return ', '.join(names[:most]) + (f' and {len(names) - most} more' if len(names) > most else '')


def page(save_id, own, added, local, note=()):
    """The state's save_mods for this save: {save, own, added: folders on this PC, own_line, new_line, note}."""
    new = [local[name] for name in added if name in local]
    return {'save': save_id, 'own': here(own, local), 'added': [name for name in added if name in local],
            'own_line': f'Mods of this save, they stay on: {names_line(own)}' if own else '',
            'new_line': (f'New in this game: {names_line(new, NEW_SHOWN)}. Every player needs {"it" if len(new) == 1 else "them"}, and '
                         'so does every save made from now on. The old save stays as it is.') if new else '',
            'note': list(note)}
