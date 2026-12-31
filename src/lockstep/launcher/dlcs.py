"""The DLC packs of a NEW game hosted here (docs/NETPLAY.md "Same DLCs"): the host turns packs off on the Host form, so that
a friend without them can join.

The choice decides one thing: how a new game is made. Its first X4 leaves the packs out of its view and its profile, so the
session's save does not name them, and from then on the save's own list counts, as for every game (game.leave_out_for):
the joiners' check, a Continue, a Resync, a late join. A game made before keeps the packs it was made with.

It is not X4LS_DLC_OFF (game.NOT_IN_VIEWS), which hides a pack from the whole launcher: with a choice that may change
while the launcher runs, a Resync would compute another list to leave out than the one the running X4 was started with,
and X4 would start again (netlobby.LobbyGame.take_refusal). Here installed_dlcs always says what this PC has.

ENV carries the choice to the session tools (x4ls new-session is a process of its own).

X4's own Extensions page makes the same choice in X4 Online's X4 (look). X4 writes a press into its profile's content.xml at
once and reads it at its next start; ours makes the profile anew then, so the press is read before that (profile.prepare)
and kept under SETTING, as a press on the Host form. The newest press counts, wherever it was made. A pack that is off by
this choice is still in X4's list (shown_off): a folder of its name with nothing but its content.xml."""
from pathlib import Path
import hashlib
import os
import re
import threading

ENV = 'X4LS_NEW_GAME_DLC_OFF'   # the packs the game being made here is made without, comma separated; unset: none
SETTING = 'host_dlcs_off'       # game.read_settings(): the packs the host turned off, kept for the next new game
SEEN = 'host_dlcs_pages'        # game.read_settings(): {profile: the packs off on its X4's Extensions page at the last look}
ANEW = 'anew'                   # ... its value while a launcher makes that profile anew (made_anew)
OFF_LIST = '.x4ls-dlcs-off'     # in a view: the packs that are only there by name (game.create_view's turned_off)
DLC_ID = re.compile(r'ego_dlc_[a-z0-9_]{1,40}')
ROWS_MAX = 32

_DEPENDENCY = re.compile(r'<dependency\b[^>]*>', re.S)
_ATTRIBUTE = re.compile(r'''\b([a-z_]+)\s*=\s*(?:"([^"]*)"|'([^']*)')''')
_GAMESTART = re.compile(r'''<gamestart\b[^>]*?\bid\s*=\s*["']([^"']+)["']''', re.S)
_OF_A_PACK = re.compile(r'''<extension\b[^>]*?\bid\s*=\s*["'](ego_dlc_[a-z0-9_]+)["']''')
_CONTENT_HEAD = 262144
_ROW = re.compile(r'<extension\b[^>]*>', re.S)
_LOOKING = threading.RLock()


def clean(names):
    """The DLC ids among names, each once, sorted."""
    return tuple(sorted({str(name) for name in names or () if DLC_ID.fullmatch(str(name))}))


# ---- the game being made ----

def off(environ=None):
    """The packs a new game made now leaves out ((): none)."""
    from . import mods
    return clean(mods.environment(environ).get(ENV, '').split(','))


def activate(names, environ=None):
    """The packs the next new game leaves out; () or None: none. Returns them."""
    environ = os.environ if environ is None else environ
    names = clean(names)
    if names:
        environ[ENV] = ','.join(names)
    else:
        environ.pop(ENV, None)
    return names


def left_of_save(used, installed):
    """The installed packs a save was made without (used, installed: {DLC id: version}; one of them not known: none)."""
    known = isinstance(used, dict) and isinstance(installed, dict)
    return clean(set(installed) - set(used) if known else ())


def for_save(used, installed, environ=None):
    """CONTINUE and Resync: left out is exactly what the save was made without (used, installed: {DLC id: version}; one of
    them not known: nothing), whatever the Host form says now. So the game data read for this game, and the starts a late
    joiner may choose from, are the ones its X4 runs. Returns them."""
    return activate(left_of_save(used, installed), environ)


# ---- what this PC's X4 really runs with ----
# A pack's folder on the disk is not yet a pack in the game: X4 leaves it out when Steam does not name the pack as this
# account's, and writes that nowhere. The page asks X4 for its own list, once a start (native_gate_lobby.lua tell_packs).

# X4's own row for such a folder, among the first of its log (29 Dec, every start of that player's X4)
NOT_OWNED = re.compile(r"is not owned, ignoring installed Egosoft extension '(ego_dlc_[a-z0-9_]{1,40})'")
SAID = re.compile(r'(?:[a-z0-9_]{1,40}[-?]?(?:,[a-z0-9_]{1,40}[-?]?){0,31})?')   # HASDLC|<these>


def said(text):
    """(the packs X4 has, the ones of them that are switched off) of HASDLC's field; None when it is none. One X4 lists with an
    error ('?') counts as here: nobody knows whether it runs, and a player who has everything is never refused for it. If it
    does not, X4's refusal of the save says so (loadguard.OwnGame)."""
    if not SAID.fullmatch(text or ''):
        return None
    names = [name for name in (text or '').split(',') if name]
    here = clean('ego_dlc_' + name.rstrip('-?') for name in names)
    return here, clean('ego_dlc_' + name[:-1] for name in names if name.endswith('-'))


def not_loaded(folders, here, before=()):
    """The packs whose folder X4 was given (folders) and does not run with (here: the ones it does), sorted. before: what was
    known already; it stays for a pack this X4 was not given at all."""
    folders = set(folders)
    return clean((folders - set(here)) | (set(before) - folders))


def there(names):
    """For the other players: why this one does not come in (a step's why: netplay.STEP_WHY_MAX)."""
    from . import game
    return f'X4 there runs without {game.dlc_names(names)}'


def lacks_lines(names, what="the host's game", again='join'):
    """For the player whose X4 lacks them: (what is missing, what to do)."""
    from . import game
    return (f'X4 on this PC runs without {game.dlc_names(names)}, which {what} uses.',
            f"X4 only takes a DLC that Steam names as yours: look under X4's DLC in Steam, start X4 Online anew and {again} "
            'again. Or the host makes a new game with them off.')


def of_new_game(installed, environ=None):
    """{DLC id: version} a new game made now has: this PC's (installed) without the ones turned off."""
    left = off(environ)
    return {name: version for name, version in (installed or {}).items() if name not in left}


def left_out(installed, environ=None):
    """The installed packs a new game made now leaves out (create_view's leave_out), sorted."""
    return tuple(name for name in off(environ) if name in (installed or {}))


def key(environ=None):
    """'' with every pack on, else 8 hex: a game made without some is kept apart from one with all (netkit.host_session_key)."""
    left = off(environ)
    return hashlib.sha256(','.join(left).encode('utf-8')).hexdigest()[:8] if left else ''


# ---- the host's choice ----

def chosen(local=None):
    from . import game
    value = game.read_settings(local).get(SETTING)
    return clean(value) if isinstance(value, list) else ()


def choose(names, local=None):
    from . import game
    data = game.read_settings(local)
    data[SETTING] = list(clean(names))
    game.write_settings(data, local)
    return tuple(data[SETTING])


def toggled(names, dlc, on):
    """The packs turned off after DLC|<id>|on|off."""
    kept = [name for name in names if name != dlc]
    return clean(kept if on else kept + [dlc])


# ---- the same choice on X4's own Extensions page, in X4 Online's X4 ----

def counts(own):
    """Whether presses on that page are the player's: a person's start (own: prepare's own=, never None there), or a test
    that clicks (X4LS_TEST_PAGE_PICKS). A test seat neither reads nor changes the choice."""
    return own is not None or bool(os.environ.get('X4LS_TEST_PAGE_PICKS'))


def page_file(profile_id):
    from . import profile
    return profile.profile_dir(profile_id) / 'content.xml'


def page_state(path):
    """(the packs that are off, the ones a launcher wrote off) in a launcher profile's content.xml. None: it cannot be read
    now, X4 is writing it, or no X4 ran in this profile yet. (packs off, None): X4's 'defaults' button deleted the file.
    A launcher writes what runs in front of our own extension's row and what does not behind it (profile.content_xml), and
    X4 changes a row where it stands: so the file itself tells what was pressed, whichever version wrote it."""
    from . import extension, game
    try:
        with open(path, encoding='utf-8', errors='replace') as source:
            text = source.read(_CONTENT_HEAD)
    except FileNotFoundError:
        try:   # X4 ran here since the profile was made: its log is there
            return ((), None) if any(log.stat().st_size for log in Path(path).parent.glob('x4ls-*.log')) else None
        except OSError:
            return None
    except OSError:
        return None
    if '</content>' not in text and not re.search(r'<content\b[^>]*/>', text):
        return None
    off, written, behind = set(), set(), False
    for tag in _ROW.findall(text):
        row = {name: double or single for name, double, single in _ATTRIBUTE.findall(tag)}
        name = row.get('id', '')
        behind = behind or name == extension.EXTENSION_ID
        if name in game.NOT_IN_VIEWS or not DLC_ID.fullmatch(name):
            continue
        if behind:
            written.add(name)
        if row.get('enabled', 'true').strip().lower() in ('false', '0'):
            off.add(name)
    return clean(off), clean(written)


def signature(path):
    """What tells that a page's file was written since."""
    try:
        info = os.stat(path)
        return info.st_mtime_ns, info.st_size
    except OSError:
        return None


def look(profile_id, log=None, local=None):
    """The presses made on the Extensions page of this profile's X4 since the last look, kept as the host's choice:
    [(DLC id, on)]. Reads the page, writes only the launcher's settings."""
    from . import game
    with _LOOKING:
        data = game.read_settings(local)
        value, seen = data.get(SETTING), data.get(SEEN)
        kept = set(clean(value if isinstance(value, list) else ()))
        seen = dict(seen) if isinstance(seen, dict) else {}
        last = seen.get(str(profile_id))
        state = page_state(page_file(profile_id)) if last != ANEW else None
        if state is None:
            return []
        off, written = state
        known = set(clean(last)) if isinstance(last, list) else kept if written is None else set(written)
        pressed = [(name, name not in off) for name in sorted(set(off) ^ known)]
        if not pressed:
            return []
        pressed = [(name, on) for name, on in pressed if on == (name in kept)]   # the others say what is kept already
        for name, on in pressed:
            (kept.discard if on else kept.add)(name)
        data[SETTING], data[SEEN] = list(clean(kept)), {**seen, str(profile_id): list(off)}
        try:
            game.write_settings(data, local)
        except OSError as error:   # not kept: the next look finds the same presses
            if log:
                log(f"X4's Extensions page: the DLC packs could not be kept: {error}")
            return []
    if pressed and log:
        log(told(pressed))
    return pressed


def told(pressed):
    from . import game
    return ("X4's Extensions page, for the next new game hosted here: "
            + ', '.join(f"{game.dlc_names([name])} {'on' if on else 'off'}" for name, on in pressed))


def made_anew(profile_id, done, local=None):
    """This profile is wiped now (done False) and its content.xml written anew (done True): profile.prepare. In between, and
    for good when that start fails, its page says nothing (look), in every launcher process: a wiped profile whose X4 log is
    still held looks like X4's 'defaults' button. What was off at the last look says nothing any more either."""
    from . import game
    with _LOOKING:
        data = game.read_settings(local)
        seen = dict(data[SEEN]) if isinstance(data.get(SEEN), dict) else {}
        key = str(profile_id)
        if done and key in seen:
            del seen[key]
        elif not done and (key in seen or data.get(SETTING)):   # nothing off and nothing looked at: no press can be misread
            seen[key] = ANEW
        else:
            return
        data[SEEN] = seen
        try:
            game.write_settings(data, local)
        except OSError:
            pass


def shown_off(leave, local=None):
    """Of the packs an X4 leaves out (leave), the ones that are off by the host's own choice: X4's Extensions page still
    lists them, to turn them on again (game.create_view's turned_off)."""
    kept = chosen(local)
    return tuple(name for name in leave if name in kept)


def needed(folder):
    """The extension ids the extension in folder cannot run without: its content.xml's <dependency> rows that are not
    optional; () when it cannot be read."""
    try:
        with open(Path(folder) / 'content.xml', encoding='utf-8', errors='replace') as source:
            text = source.read(_CONTENT_HEAD)
    except OSError:
        return ()
    out = []
    for tag in _DEPENDENCY.findall(text):
        values = {name: double or single for name, double, single in _ATTRIBUTE.findall(tag)}
        if values.get('id') and values.get('optional', '').strip().lower() not in ('true', '1'):
            out.append(values['id'])
    return tuple(out)


def locks(install, names, off_now=(), mods=()):
    """{DLC id: one short sentence} of the installed packs that must stay on: another pack that is on, or a mod the host
    turned on (mods: [(label, folder)]), needs them."""
    from . import game
    out = {}
    folder = Path(install) / 'extensions'
    for name in names:
        if name not in off_now:
            for other in needed(folder / name):
                if other in names and other != name:
                    out.setdefault(other, f'{game.dlc_names([name])} needs it.')
    for label, path in mods:
        for other in needed(path):
            if other in names:
                out.setdefault(other, f'The mod {label} needs it.')
    return out


def allowed(names, install, installed, mods=()):
    """(the packs of names that can be off on this PC now, {id: why} of the others)."""
    names = [name for name in clean(names) if name in installed]
    refused = {}
    while True:   # a pack that has to stay on may need another one
        held = {name: why for name, why in locks(install, installed, names, mods).items() if name in names}
        if not held:
            return tuple(names), refused
        refused.update(held)
        names = [name for name in names if name not in held]


def start_packs(tree):
    """{gamestart id: the DLC that brings it} of an unpacked game data tree (gamedata.unpack). X4 9.00's base game lists the
    packs' starts too, without their content: each names its pack in an <extension>. Any other start of the base is no pack's."""
    out = {}
    for folder in sorted(Path(tree).glob('ego_dlc_*')):
        try:
            text = (folder / 'libraries' / 'gamestarts.xml').read_text(encoding='utf-8', errors='replace')
        except OSError:
            continue
        for start in _GAMESTART.findall(text):
            out.setdefault(start, folder.name)
    try:
        base = (Path(tree) / 'base/libraries/gamestarts.xml').read_text(encoding='utf-8', errors='replace')
    except OSError:
        return out
    found = list(_GAMESTART.finditer(base))
    for row, after in zip(found, [*(one.start() for one in found[1:]), len(base)]):
        pack = _OF_A_PACK.search(base, row.end(), after)
        if pack:
            out[row.group(1)] = pack.group(1)
        else:
            out.pop(row.group(1), None)
    return out


def page_rows(install, installed, names, mods=()):
    """The Host form's rows (state host_dlcs): {id, label, on, why} of every installed pack, in the shop's order. why: the
    sentence of a pack that cannot go off. (The pack of the chosen start is locked by the page: hoststarts' rows name it.)"""
    from . import game
    order = {name: place for place, name in enumerate(game.DLC_NAMES)}
    can, _ = allowed(names, install, installed, mods)
    held = locks(install, installed, can, mods)
    rows = []
    for name in sorted(installed, key=lambda name: (order.get(name, len(order)), name))[:ROWS_MAX]:
        row = {'id': name, 'label': game.dlc_names([name]), 'on': name not in can}
        if name in held:
            row['why'] = held[name]
        rows.append(row)
    return rows
