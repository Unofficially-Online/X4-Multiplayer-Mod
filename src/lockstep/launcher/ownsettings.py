"""The player's own X4 settings in the multiplayer profile.

A multiplayer game runs X4 in a launcher profile (profile.py), never in the player's own one, so without this the player
gets X4's default window, graphics, sound and controls. Each start of a player path (x4ls lobby, the netplay flow that
the Steam helper runs) copies them in from the player's own profile:

- config.xml: every element but SESSION_CONFIG (resolution, window mode, display, vsync, frame limit, graphics, UI
  scale, FOV, gamma, volumes, subtitles, mouse steering style, ...). Then FORCED on top, and a frame limit below the
  highest step rate raised to it (lift_frame_limit).
- inputmap*.xml (key, mouse and joystick bindings, inverted axes, sensitivities, dead zone): copied
  byte for byte but the SESSION_PARAMS lines.

The own profile is only read: its files are opened for reading and copied out, nothing there is written, moved or
locked. Test clients (x4ls play/join lanes) never import (X4LS_TEST_OWN_PROFILE gives one test folder as the source).

Which own profile: the logged-on Steam user's folder (Steam's ActiveUser is X4's personal folder id) when it has
settings, else the numeric folder under Documents\\Egosoft\\X4 (the shell's Documents, %USERPROFILE%\\Documents and
%USERPROFILE%\\OneDrive\\Documents) with the newest settings file that is not one of ours. X4LS_OWN_PROFILE=DIR names it;
X4LS_OWN_SETTINGS=0 turns the import off. X4 from GOG (shop.HERE) has another folder there: the newest one that is not the
Steam user's (the X4 folder itself counts), and the Steam user's only when there is no other. There userdata.xml counts
like a settings file: X4 writes config.xml only when a setting is changed, userdata.xml at every start.

Changes made in multiplayer (OVERRIDES, 3 Dec; a player's 0.25.1 report "editing settings doesn't save"): the
profile is wiped at each start, and until then the own profile's values always won, so an option changed in X4's menu
inside a multiplayer game was gone at the next start. Now the STAMP records what this import wrote (each config.xml
setting; per inputmap file each <param> value and a digest of the rest, its bindings) and what the own profile held
then. At the next start, before the wipe, every setting the multiplayer files hold with another value than the import
wrote was changed in multiplayer (by the player in X4's options; X4 itself writes the same values back, compared as
numbers where they are numbers), and so are an inputmap file's bindings when they differ from what was written. Such a
change becomes an override, kept in the multiplayer profile only (OVERRIDES, with the own profile's value at that time),
and wins over the import at every start, per setting: the newest change of each setting wins, from either profile:
- until the player changes the same setting (an inputmap param, a file's bindings) in single player: the own profile's
  value no longer matches the one the override was made against, so the newer single-player change wins and the
  override is dropped. File times say nothing here (X4 rewrites config.xml at every start), so "newer" is this change
  test. A change of another setting leaves the override alone (until 4 Dec an inputmap file was one setting: a key
  bound in single player dropped a sensitivity changed in multiplayer);
- never for SESSION_CONFIG, FORCED or SESSION_PARAMS: those stay the session's, and a change to one of them in a
  multiplayer game is noted (held) for the launcher's log and the multiplayer page's notice, also when the import did
  not write it (a SESSION_PARAMS line X4 adds when the player turns the option over).
A setting the own config lacks but the multiplayer config has also stays (as before). Nothing is ever written to the
player's own profile.

Without own settings (15 Dec; a player's report: "it keeps going to a windowed screen instead of borderless, and any
change I make to borderless reverts"): a player's start that finds no own profile (keep_without_own), or whose own
config.xml cannot be read or parsed (apply), wrote the launcher's base until now: a test client's windowed 1280x720,
and the multiplayer config of the last game was thrown away at every start, so the window mode (and every other option)
the player set in the multiplayer X4 was lost at the next start. Now such a start leaves the base's test window out (X4's
defaults, as for an import) and keeps the multiplayer profile's own settings from its last start, but the session's.
"""
import hashlib
import json
import os
import re
import time
from pathlib import Path
from xml.etree import ElementTree

from . import shop

STAMP = 'x4ls-own-settings.json'
OVERRIDES = 'x4ls-mp-settings.json'      # settings changed in multiplayer (module notes); in the multiplayer profile only
OVERRIDE_MAP = 'x4ls-mp-%s'              # an inputmap file whose bindings changed in multiplayer, kept under this name
NO_OWN = 'none'               # the STAMP's 'own' of a player's start that found no own profile (keep_without_own)
STATE_KEY = '@state'          # remember()'s entry for the STAMP and OVERRIDES as they were (no settings file is named so)
PRIVACY_KEY = '@privacy'      # remember()'s entry for the STAMP's privacy state (no settings file is named so)
CONFIG = 'config.xml'
USERDATA = 'userdata.xml'   # X4 writes it at every start, config.xml only once a setting is changed
INPUTMAP = re.compile(r'(?i)inputmap[\w\-]*\.xml')
MAX_BYTES = 4 << 20        # an own settings file larger than this is not a settings file

# config.xml elements that stay the session's: never taken from a player's profile (X4's default then holds on every PC,
# as before this import, or FORCED sets them).
# lodfactor (read from X4 9.00, 1 Dec): Lua::SetLODOption 0x2a3a80 stores it at [0x6cf1910]+0x18 and derives
# +0x1c = x^2 - 2.5x + 2 (x clamped 0..2: 0.25 -> 1.44, 0.5 -> 1.0, 1.0 -> 0.5); its readers are the draw only: the
# render queue's level-of-detail pick 0x74ff70 (from Positional::vfunc693 0x751770, the draw entry: an object's
# projected size / (+0x1c x its distance to the view's own camera) against the LOD table) and
# VideoBase::RenderTarget_Render. +0x18 is read only by X4::SetMovieCaptureMode. Higher lodfactor = more detail.
# X4's privacy-policy notice (the 2 Dec 2026 hotfix, docs/X4-BUILDS.md): the start menu shows it while the config has
# privacypolicychanged = true, and its OK removes that. X4 sets the flag when it upgrades a config older than
# configversion 5, which a multiplayer profile without a configversion is at every start: so the launcher sets the
# flag itself until the player's OK and names the version from then on (ACKNOWLEDGED_CONFIG), once per player. It is
# set until the player has pressed OK in a multiplayer profile (the STAMP's 'privacy': 'shown' and the next start finds
# the kept config without the flag: 'acknowledged', kept from then on), or the player's own X4 has been acknowledged
# (configversion 5 or more, no flag). Never acknowledged for a player.
PRIVACY_FLAG = 'privacypolicychanged'
PRIVACY_BUILD = 634655          # the first X4 build with the notice
# An acknowledged player's profile on a build with the notice: no config upgrade, and the session value a profile whose
# upgrade ran holds: effectdistance 0.50, X4's own for a profile without it (the loader's 0.5 at 0x121efbd; live on the
# hotfix, 3 Dec: a launcher profile after the upgrade). Until 0.25.1 this named 0.30: an acknowledged player's effects
# were culled nearer than every other player's (see determinism/attention/region_camera.h 'Effect
# distance', where the gate now gives the simulation 0.5 whatever the setting).
ACKNOWLEDGED_CONFIG = [('configversion', '5'), ('effectdistance', '0.50')]

SESSION_CONFIG = frozenset({
    # the session's own settings
    'autosave', 'autosaveintervalfactor', 'uisafemode',
    # what the simulation does. effectdistance: an EffectObject (muzzle flash, impact, short explosion) is a component of
    # the simulation, and its creation 0xd717a0 skips one farther from the camera than its visible distance, which
    # SpawnEffect's placement 0xd71340 makes from (100 + 4900 * effectdistance) x the effect's own (X4 9.00 0xd715fe):
    # a different value creates other objects (IDs, RNG draws) on one client (determinism/attention/region_camera.h 'effects').
    # Population: chardensity, trafficdensity (mass traffic is the session's, native_gate_mass_traffic 'sync').
    # lodfactor is NOT here: it only scales the drawn level of detail (below), so a player's own value comes over.
    'effectdistance', 'chardensity', 'trafficdensity', 'gamespeed',
    # nosound changes what X4 runs (speech timing; the speech checks count lines): test clients are muted in the mixer
    'nosound', 'speaktargetname',
    # flight and combat options X4 reads in the replayed player control path (players/input/pilot_stock.h pstk_settings_using
    # fingerprints them into the per-tick receipt: differing values are a desync at the first tick) or in the death path
    'emergencyeject', 'fpusecameraforward',
    # sticky full throttle (config.xml only, no menu line): PlayerController::vfunc33 0xd97e80, the step of every slot's
    # ship, reads it and then holds the throttle setpoint at full after a short full-throttle input (9 Dec sweep): a
    # player's own value would run on every slot's ship on that PC alone. Never imported: X4's default (off) everywhere.
    'stickyfullthrottle',
    # this file's version: X4 writes its own (it decides which of X4's config upgrades run, and those set effectdistance
    # and aimassist); the privacy notice flag: PRIVACY below decides it per player
    'configversion', PRIVACY_FLAG,
})
# config.xml elements that were the session's before and are each player's own now (9 Dec): X4 reads them on the player's
# own PC only, where the input becomes what is recorded, or in the UI (X4 9.00, the config loader 0x121df00):
# - togglemouselook (0x38f52d6): only the mouse look state's handler 0x122d740 (state 0x51, a local id: the look
#   camera's input+0x9059 and options+0x348) and the options menu;
# - gamepadmode (input+0x8fd4, set by 0xdd270): X4's device layer (0xdac60, 0xdad90, 0xdb3b0, 0xde3c0, 0xdfbb0,
#   0xdfc30: how a pad's input becomes ranges and states, before the dispatch that records them), the HUD's
#   initialisation and GameClient's controller-mode change 0x122dbb0 (UI callbacks), the options menu;
# - improvedcontrollermode (input+0x8fd8): the map and construction behaviours' controller cursor (0xe02a80, 0xe075c0,
#   ...), the radar and map mouse position, the options menu.
# None is in the stock pilot's settings fingerprint or held (lockstep_pilot_stock.h pstk_options / pstk_input_fields).
# A start whose STAMP took them out (its 'session_config' names them, or it is older than that list) left in the
# multiplayer config X4's default or a change the player was told would not be kept: not carried over as his (below).
# - orderqueue (13 Dec, the owner: "the priority order popup keeps showing"): X4's map asks its question about queued
#   orders (do new orders clear the queue, and which modifier key queues or gives a priority order) every time it opens
#   while config.xml has no orderqueue element, and as the session's the element was never there: every new session
#   (each round, resync, install) asked again, and the answer went with the next prepare. X4 9.00 reads the setting only
#   in GetOrderQueueOption / SetOrderQueueOption (UI Lua: the interaction menu's "clear the queue by default", the
#   options menu): a preference of the player's own clicks, whose orders reach every client as that player's commands.
#   Now the player's own answer comes over; a player without one gets profile.config_xml's 'keep' (what X4's
#   interaction menu does while the setting is unset, as every session did until now), so the question never shows.
# - aimassist (options 0x2f4b9c0/0x2f4b9c4) and forceshootatcursor (0x38f52d8) (17 Dec, the owner: "per player is
#   probably needed"): X4 reads them in the options menu, the HUD's aim assist icon, an input action and its player
#   gun aim (PlayerShootController 0x7e8650 / 0x7e8e60). The gun aim of every player's ship is decided on that
#   player's own PC and travels in the record (the manual and assist bits, players/input/pilot_aim); on the replayed
#   path X4's aim reads the record's bits in their place (native_gate_pilot_aim_own_options: neither held nor in the
#   receipt, pilot_stock/settings.h pstk_own_option).
# - autoroll (0x2f4b9be) (25 Dec, a player asked for it off, the owner: each player's own): the player's own PC puts the
#   choice into every record, and every PC flies that player's ship by it from the step the record is applied
#   (players/input/pilot_stock/c_kept_flight.h). Without the element X4's default holds: on.
# - collisionassist (0x2f4b9cc): the same road (X4 reads it at the end of the same flight, 0xd96dc0, and nowhere else but
#   the options menu and the HUD's sign). X4's default: on.
# - toggleboost2 (0x38f52d7): the same road (X4's handler of the boost key 0xd870b0 asks it, and that handler runs on
#   every PC when a player's key is replayed). X4's default: off, boost while the key is held.
# - stopshipinmenu (0x2f4b9bf, "Maintain Speed in Menus" the other way round): the same road; what comes over: below.
FORMER_SESSION_CONFIG = frozenset({'togglemouselook', 'gamepadmode', 'improvedcontrollermode', 'orderqueue',
                                   'aimassist', 'forceshootatcursor', 'autoroll', 'collisionassist',
                                   'toggleboost2', 'stopshipinmenu'})
# Each player's own, but only as set in multiplayer; the value of the own X4 stays home (merge_config, apply). X4's
# default lets a menu stop the ship, and X4 writes that into every config.xml, chosen or not; in a session ships have flown
# on under menus since 0.24 (profile.config_xml's base), so taking it over would stop the ship of nearly every player who
# never asked for that. A change made in X4's options in a multiplayer game is kept like every other.
MULTIPLAYER_ONLY = frozenset({'stopshipinmenu'})
# profile.config_xml: the target's name is not read aloud (speaktargetname, X4's default on:
# U::Player 0x705b80 queues that line on the player's computer only when THIS PC's input steers by mouse (input +0x9053)
# or the player stands, so the line, the computer's busy state and the MD instances its end makes were on one PC only:
# rid split at tick 16095 on 9 Dec, the gate answers the option off as well, lockstep_speech_local.h).
FORCED = {'autosave': 'false', 'uisafemode': 'false', 'speaktargetname': 'false'}
# X4's own frame limit sleeps on the main thread, inside the step (0xfa2ba0): one player's limit holds the steps of all.
# Measured 27 Dec, two players on one PC: a limit of 30 at one of them gave both 18 to 21 steps/s, without it 45 to 56. So a
# lower limit is raised to the highest step rate; not switched off, for the menu and the loading screens have no steps
# that pace their pictures. The own X4's limit stays as it is. X4LS_KEEP_FRAME_LIMIT=1 takes the player's own number over.
FRAME_LIMIT_LEAST = 120
# With frame generation X4 counts the made pictures into the limit and divides it (0xfa2ba0): by 2 with FSR's, by 2 to 4
# with NVIDIA's. So a limit of 120 would hold the steps at 60 or at 30: {setting: the most pictures a drawn one becomes}.
FRAMES_MADE = {'fsr3g': 2, 'dlssg': 4}
# The launcher base's window settings (profile.config_xml: a test client's windowed 1280x720, no antialiasing, no vsync,
# the mouse not confined). A player's import leaves them out: a setting the own config.xml lacks then has X4's default,
# as in the player's own X4. Live 3 Dec 2026 (0.25.2): a player's own config said fullscreen and no resolution (X4's
# default: the display's own, 2560x1440) and the multiplayer X4 came up fullscreen at the base's 1280x720 on that
# display; switched to borderless in the game, the cursor no longer met what it clicked. X4 writes no res_width or
# res_height until the player picks a resolution, so most own configs lack them.
BASE_WINDOW = frozenset({'fullscreen', 'borderless', 'res_width', 'res_height', 'antialiasing', 'vsync', 'confinemouse'})
# X4's display mode is one setting kept in two elements (config loader 0x121df00: neither = windowed, borderless alone =
# borderless, fullscreen = fullscreen; its options menu writes both, 0xfa9bb0): an override of one half does not outlive
# a newer single-player change of the other.
WINDOW_MODE = frozenset({'fullscreen', 'borderless'})
# The base's defaults a player's own value replaces (profile.config_xml): written from the base when the own config has
# none, and then not carried as a setting of the multiplayer profile unless the player changed it in a game.
BASE_DEFAULTS = frozenset({'orderqueue', 'stopshipinmenu'})

# inputmap.xml <config><param name=...> entries that stay the session's (taken out: X4's default then). Yaw into roll and
# the inverted mouse roll (input+0x905c) enter the stock control path's settings fingerprint (probes of 1 Dec,
# docs/LAUNCHER.md "Own settings"): d95180 mixes the yaw into the roll and flips it by the mouse inversions on every client.
# Inverted mouse yaw is held. Each client converts its own throttle range at capture.
# The stick's and direct mouse steering's roll inversions do not (each player's own since 9 Dec): they are members of X4's
# set of inverted ranges (input+0x6340: STEERING_ROLL 3, DIRECT_MOUSE_STEERING_ROLL 0x1f), which X4 reads on the player's
# own PC only, before anything is recorded: its device layer (1253910) flips a joystick, pad or mouse axis bound to the
# range before the dispatch, so the record holds the flipped value; a pad's steering axis becomes roll in d87d00, which
# pstk_axis_dispatch does with the same set before its record; direct mouse steering's roll (d87f70 cases 0x1f, 0x20) is
# local and reaches the ship through d88a10, whose results are recorded. The replayed roll (d87f70 case 3) reads no set,
# and the set is in no fingerprint. Keys roll without it. Its script property is asked by the flight school alone.
# The other inverted axes (yaw, pitch, throttle, strafe, on foot), the sensitivities and the dead zone do not, nor do the two
# adaptive steering switches, each player's own: adaptive mouse steering since 6 Dec (X4 reads input+0x912a only where the
# mouse becomes yaw or roll, d88a10 and the axes it alone reads, which runs for the record on the player's own PC; the
# others replay the result), adaptive joystick steering since 9 Dec (X4 reads input+0x9129 only in its range handler's
# cases for a pad's STEERING_PRIMARY / SECONDARY, d88151 / d881b0, which pick yaw or roll; since 6 Dec those two ranges are
# never replayed: the player's own PC makes the same choice with its own switch and records the yaw or roll axis it gave,
# lockstep_pilot_stock.h pstk_axis_dispatch, and every PC replays that axis, whose case reads no switch).
# On-foot gamepad stick sensitivities (sensitivity_fp_yaw, sensitivity_fp_pitch -> input+0x6380 keys 0xd/0xe) are read
# inside FirstPersonController::Move (0xd7ed80: divides by sensitivity, applies radial curve, multiplies back): differing
# values per client diverge the first-person stick curve immediately, so they stay the session's (1.0f; also held live in
# pilot_foot).
SESSION_PARAMS = frozenset({'yaw_into_roll', 'invert_mouse_yaw', 'invert_mouse_roll',
                            'sensitivity_fp_yaw', 'sensitivity_fp_pitch'})
# Params that were the session's before and are each player's own now (adaptive joystick steering, the stick's and direct
# mouse steering's roll inversions, 9 Dec). A start whose STAMP took them out (its 'session_params' names them, or it is
# older than that list) left a value in the multiplayer file that was X4's default or one the player was told would not
# be kept: not a change made in multiplayer (no override), and the own profile's value comes over.
# Until 9 Dec the two roll inversions were taken out, and X4's loader (0x1250770) reads a missing line as NOT inverted while
# X4's own input profiles say inverted (all 13 for direct mouse steering, 11 for the stick: the two VKB ones say not), so
# for nearly every player a stick, pad or direct mouse roll went the other way in every multiplayer game than in his
# single player.
FORMER_SESSION_PARAMS = frozenset({'stick_steering_adaptive', 'invert_steering_roll', 'invert_direct_mouse_steering_roll',
                                   'bidirectionalthrottle'})


last_held = []   # the enforced settings the player changed in the last multiplayer game (apply()), for the page's notice


# The names X4's options menu gives the enforced settings a player can change there (the page's notice).
HELD_NAMES = {'autosave': 'Autosave', 'autosaveintervalfactor': 'Autosave interval', 'uisafemode': 'Protected UI mode',
              'effectdistance': 'Effect distance', 'chardensity': 'Character density', 'trafficdensity': 'Traffic density',
              'gamespeed': 'Game speed', 'nosound': 'Sound off', 'speaktargetname': 'Speak target name',
              'aimassist': 'Aim assist',
              'forceshootatcursor': 'Shoot at the cursor', 'emergencyeject': 'Emergency eject',
              'fpusecameraforward': 'First person: camera forward', 'orderqueue': 'Order queue',
              # SESSION_PARAMS (inputmap.xml)
              'invert_mouse_yaw': 'Invert mouse yaw',
              'yaw_into_roll': 'Yaw into roll', 'invert_mouse_roll': 'Invert mouse roll',
              'sensitivity_fp_yaw': 'First person yaw sensitivity',
              'sensitivity_fp_pitch': 'First person pitch sensitivity'}
# Session settings X4 writes into a config by itself (its upgrade of a config without configversion sets effectdistance
# and aimassist; the notice flag): found in the multiplayer config without the import having written them, they are
# X4's, not the player's change.
X4_FILLS = frozenset({'configversion', PRIVACY_FLAG, 'effectdistance', 'aimassist'})


def held_notice(held=None):
    """The page's line for enforced settings the player changed in the last multiplayer game, or None."""
    held = last_held if held is None else held
    if not held:
        return None
    names = ', '.join(HELD_NAMES.get(tag, tag) for tag in held)
    return (f'Not kept from your last game: {names}. Multiplayer keeps these the same for every player; '
            'your other option changes made in a game are kept.')


def enabled():
    return (os.environ.get('X4LS_OWN_SETTINGS') or '1').strip().lower() not in ('0', 'false', 'no', 'off')


def ours(name):
    """A launcher's profile id (profile.py ALL_PROFILES, the capture profile and the tools' 4584x/4585x ids)."""
    return name.isdigit() and 45800 <= int(name) <= 45899


def roots():
    """Every Egosoft\\X4 folder X4 may keep profiles in (the shell's Documents first)."""
    from . import profile
    seen, out = set(), []
    home = Path(os.environ.get('USERPROFILE') or Path.home())
    for documents in (profile.known_documents(), home / 'Documents', home / 'OneDrive' / 'Documents'):
        if documents is None:
            continue
        folder = Path(documents) / 'Egosoft' / 'X4'
        key = os.path.normcase(str(folder))
        try:
            exists = folder.is_dir()
        except OSError:
            exists = False
        if key not in seen and exists:
            seen.add(key)
            out.append(folder)
    return out


def steam_user():
    """The logged-on Steam account id (HKCU\\Software\\Valve\\Steam\\ActiveProcess ActiveUser; 0 when nobody is logged
    on), as text, or None."""
    if os.name != 'nt':
        return None
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Valve\Steam\ActiveProcess') as key:
            value, _ = winreg.QueryValueEx(key, 'ActiveUser')
        return str(int(value)) if int(value) else None
    except (OSError, ValueError, TypeError):
        return None


def settings_files(folder):
    """{name: path} of the settings files a profile folder holds (config.xml, inputmap*.xml)."""
    found = {}
    try:
        for entry in Path(folder).iterdir():
            if entry.is_file() and (entry.name.lower() == CONFIG or INPUTMAP.fullmatch(entry.name)):
                found[entry.name.lower()] = entry
    except OSError:
        pass
    return found


def newest(folder):
    times = [p.stat().st_mtime for p in settings_files(folder).values()]
    return max(times) if times else None


def last_played(folder):
    """When X4 last wrote into a profile folder: its settings files or USERDATA; None when it has none of them."""
    times = [newest(folder)]
    try:
        times.append((Path(folder) / USERDATA).stat().st_mtime)
    except OSError:
        pass
    return max((t for t in times if t is not None), default=None)


def own_profile(search=None, user=None):
    """The player's own X4 profile folder or None: X4LS_OWN_PROFILE, else the Steam user's folder (with GOG's X4: any
    other before it), else the newest numeric folder that is not ours (search: the roots, for tests; user: the Steam
    account id, for tests)."""
    named = os.environ.get('X4LS_OWN_PROFILE')
    if named:
        return Path(named) if Path(named).is_dir() else None
    search = roots() if search is None else [Path(p) for p in search]
    user = steam_user() if user is None else (user or None)
    gog = shop.HERE == shop.GOG
    seen = last_played if gog else newest
    candidates = []
    for root in search:
        try:
            entries = list(root.iterdir())
        except OSError:
            continue
        for entry in entries:
            if not entry.is_dir() or not entry.name.isdigit() or ours(entry.name):
                continue
            stamp = seen(entry)
            if stamp is not None:
                candidates.append(((entry.name == user) != gog, stamp, entry))
        stamp = seen(root) if gog else None
        if stamp is not None:
            candidates.append((True, stamp, root))
    if not candidates:
        return None
    return max(candidates, key=lambda c: (c[0], c[1]))[2]


def read_limited(path):
    if path.stat().st_size > MAX_BYTES:
        raise ValueError(f'{path.name} is larger than {MAX_BYTES} bytes')
    with open(path, 'rb') as f:       # read only: the own profile is never opened for writing
        return f.read()


def source_key(own):
    """Which own profile an import came from, as the stamp keeps it: a digest of its resolved path (no path or id in the
    multiplayer profile)."""
    return hashlib.sha256(os.path.normcase(str(Path(own).resolve())).encode('utf-8')).hexdigest()[:16]


def remember(folder, own):
    """Before the multiplayer profile is wiped: {name: bytes} of its settings files, when the last import there came from
    the same own profile (STAMP). Nothing for a profile a test lane, another player or another source made."""
    folder = Path(folder)
    try:
        stamp = json.loads((folder / STAMP).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    if not isinstance(stamp, dict) or stamp.get('own') != source_key(own):
        return {}
    kept = {PRIVACY_KEY: stamp.get('privacy')} if stamp.get('privacy') else {}
    for name, path in settings_files(folder).items():
        try:
            kept[name] = read_limited(path)
        except (OSError, ValueError):
            pass
    overrides = {}
    try:
        overrides = json.loads((folder / OVERRIDES).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        pass
    if not isinstance(overrides, dict) or overrides.get('own') != source_key(own):
        overrides = {}
    maps = {}
    for name in set(overrides.get('bindings') or {}) | set(overrides.get('inputmap') or {}):
        try:
            maps[name] = read_limited(folder / (OVERRIDE_MAP % name))
        except (OSError, ValueError):
            pass
    kept[STATE_KEY] = {'stamp': stamp, 'overrides': overrides, 'maps': maps}
    return kept


def remember_player(folder):
    """Before the multiplayer profile is wiped, for a player's start that finds no own profile: {name: bytes} of its
    settings files when its last start was a player's (a STAMP, from any source: a test lane's start wipes it and writes
    none). Nothing otherwise."""
    folder = Path(folder)
    try:
        stamp = json.loads((folder / STAMP).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    if not isinstance(stamp, dict) or 'own' not in stamp:
        return {}
    kept = {}
    for name, path in settings_files(folder).items():
        try:
            kept[name] = read_limited(path)
        except (OSError, ValueError):
            pass
    return kept


def without_own_config(base_text, kept_data):
    """config.xml for a player without a readable own config.xml: the launcher's base without its test window
    (BASE_WINDOW: X4's defaults then, as for an import), then the last multiplayer config's settings (what the player set
    in the multiplayer X4: its window mode, resolution, options) but SESSION_CONFIG; FORCED last.
    Returns (text, [tags from the multiplayer config]); a kept config that does not parse counts as none."""
    try:
        config_elements(kept_data)
    except (TypeError, ValueError):
        kept_data = None
    text, tags, _ = merge_config(base_text, kept_data or b'<root/>', player=True, own_x4=False)
    return text, tags


def keep_without_own(folder, kept=None, extra=()):
    """A player's start that found no own profile: config.xml without_own_config() from the files remember_player()
    kept, and each kept inputmap file (SESSION_PARAMS taken out), so the options set in the last multiplayer game stay.
    The STAMP names no source (NO_OWN): an own profile found at a later start is imported afresh. Returns the log note."""
    from . import profile
    global last_held
    folder, kept = Path(folder), dict(kept or {})
    record = {'written': None, 'own': NO_OWN, 'files': {}, 'session_params': sorted(SESSION_PARAMS),
              'session_config': sorted(SESSION_CONFIG)}
    text, tags = without_own_config((folder / CONFIG).read_text(encoding='utf-8'), kept.get(CONFIG))
    text, lifted = lift_frame_limit(profile.with_settings(text, extra))
    (folder / CONFIG).write_text(text, encoding='utf-8')
    record['carried'] = tags
    record['files'][CONFIG] = 'multiplayer profile' if tags else "X4's defaults"
    notes = [f'{CONFIG} ({len(tags)} settings, {record["files"][CONFIG]})'] + ([lifted] if lifted else [])
    for name, data in sorted(kept.items()):
        if name == CONFIG:
            continue
        try:
            (folder / name).write_bytes(merge_inputmap(data))
            record['files'][name] = 'multiplayer profile'
            notes.append(f'{name} (multiplayer profile)')
        except (OSError, ValueError) as error:
            notes.append(f'{name} skipped: {error}')
    record['written'] = time.time()
    record['wrote'] = config_values((folder / CONFIG).read_bytes())
    (folder / STAMP).write_text(json.dumps(record, indent=1) + '\n', encoding='utf-8')
    last_held = []
    return 'own settings: none (no own X4 profile found); kept from the last multiplayer game: ' + ', '.join(notes)


def config_elements(data):
    """[(tag, element)] of a config.xml's root children; ValueError when it is not one."""
    try:
        root = ElementTree.fromstring(data)
    except ElementTree.ParseError as error:
        raise ValueError(f'config.xml does not parse: {error}') from None
    if root.tag != 'root':
        raise ValueError(f'config.xml root is <{root.tag}>, not <root>')
    return [(child.tag, child) for child in root if isinstance(child.tag, str)]


def session_config_then(stamp):
    """The config.xml elements the start that wrote stamp kept the session's: its 'session_config', or for a STAMP from
    before 9 Dec (none: nothing kept then, or 0.25.2's) SESSION_CONFIG with FORMER_SESSION_CONFIG."""
    then = (stamp or {}).get('session_config') if isinstance(stamp, dict) else None
    return frozenset(then) if isinstance(then, list) else SESSION_CONFIG | FORMER_SESSION_CONFIG


def merge_config(base_text, own_data, kept_data=None, player=False, stamp=None, own_x4=True):
    """config.xml text: the launcher's base (profile.config_xml), then the previous multiplayer config's elements that the
    own profile does not have (kept_data: a setting made only in multiplayer stays), then every own element (the own
    profile's value always wins), all but SESSION_CONFIG; FORCED last. Returns (text, [own tags], [kept tags]).
    player (own_data is the player's own config.xml): the base's BASE_WINDOW settings are left out (X4's default where
    the own config has none), and so is a kept one that the last start (stamp: the STAMP) wrote from the base, unchanged
    since: 0.25.2 wrote the base's 1280x720 under an own fullscreen. A start since writes none from the base, and its
    STAMP names what came from the multiplayer config ('carried'): one the player set in a game stays.
    own_x4 (own_data is of the player's own X4, not of the last multiplayer game): its MULTIPLAYER_ONLY settings stay
    out."""
    stay_home = SESSION_CONFIG | (MULTIPLAYER_ONLY if own_x4 else frozenset())
    base = config_elements(base_text.encode('utf-8'))
    own = [(tag, el) for tag, el in config_elements(own_data) if tag not in stay_home]
    mine = {tag for tag, _ in own}
    stamp = stamp if isinstance(stamp, dict) else {}
    wrote = stamp.get('wrote') if isinstance(stamp.get('wrote'), dict) else {}
    from_game = set(stamp.get('carried') or ()) if 'carried' in stamp else None   # None: 0.25.2's stamp, without it
    was_session = session_config_then(stamp) if player else SESSION_CONFIG
    if player:
        base = [(tag, el) for tag, el in base if tag not in BASE_WINDOW]
    kept = []
    if kept_data:
        try:
            kept = [(tag, el) for tag, el in config_elements(kept_data) if tag not in SESSION_CONFIG and tag not in mine
                    and tag not in was_session
                    and not (player and (tag in BASE_WINDOW or tag in BASE_DEFAULTS) and from_game is not None
                             and tag not in from_game and tag in wrote)
                    and not (player and tag in BASE_WINDOW and from_game is None
                             and same_value((el.text or '').strip(), wrote.get(tag)))]
        except ValueError:
            kept = []
    order, values = [], {}
    for tag, el in base + kept + own:
        if tag not in values:
            order.append(tag)
        values[tag] = el
    for tag, value in FORCED.items():
        el = ElementTree.Element(tag)
        el.text = value
        if tag not in values:
            order.append(tag)
        values[tag] = el
    body = []
    for tag in order:
        el = values[tag]
        el.tail = None
        body.append(ElementTree.tostring(el, encoding='unicode'))
    return '<?xml version="1.0"?><root>' + ''.join(body) + '</root>\n', [tag for tag, _ in own], [tag for tag, _ in kept]


def config_value(data, tag):
    """The text of a config.xml element, or None (no file, no element, a file that does not parse)."""
    if not data:
        return None
    try:
        for name, el in config_elements(data):
            if name == tag:
                return (el.text or '').strip()
    except ValueError:
        return None
    return None


def privacy_state(own_data, kept_data, previous):
    """'acknowledged' or 'shown' (the notice is due at this start) for a player: own_data the own config.xml (bytes or
    None), kept_data the previous multiplayer config.xml, previous the STAMP's last state."""
    if previous == 'acknowledged':
        return 'acknowledged'
    if previous == 'shown' and kept_data and config_value(kept_data, PRIVACY_FLAG) not in ('true', '1'):
        return 'acknowledged'         # X4's OK removed the flag in the multiplayer profile
    version = config_value(own_data, 'configversion')
    if version and version.isdigit() and int(version) >= 5 and config_value(own_data, PRIVACY_FLAG) not in ('true', '1'):
        return 'acknowledged'         # the player's own X4 has had its notice
    return 'shown'


def notice_build(build=None):
    """Whether X4 of this build has the notice (game.local_build(): 'x4-<number>')."""
    if build is None:
        from . import game
        build = game.local_build()
    try:
        return int(str(build).split('-')[-1]) >= PRIVACY_BUILD
    except ValueError:
        return False


def lift_frame_limit(text):
    """(config.xml text with X4's frame limit raised to FRAME_LIMIT_LEAST (times FRAMES_MADE) when it is on and lower, the note
    for the launcher log or None)."""
    from . import profile
    found = config_values(text.encode('utf-8'))
    if (found.get('frameratelimit') or '').lower() not in ('true', '1') or os.environ.get('X4LS_KEEP_FRAME_LIMIT', '').strip() == '1':
        return text, None
    try:
        limit = int(float(found.get('frameratetarget') or 0)) or 60   # X4: 0 = 60
    except ValueError:
        limit = 60
    least = FRAME_LIMIT_LEAST * max([made for tag, made in FRAMES_MADE.items()
                                     if (found.get(tag) or 'off').lower() not in ('off', 'false', 'none', '0')] or [1])
    if limit >= least:
        return text, None
    return (profile.with_settings(text, [('frameratetarget', str(least))]),
            f"X4's frame limit {limit} raised to {least} (it would hold every player's steps)")


def config_values(data):
    """{tag: text} of a config.xml's plain elements (no attributes, no children); {} for no file or one that does not
    parse."""
    if not data:
        return {}
    try:
        return {tag: (el.text or '').strip() for tag, el in config_elements(data) if not len(el) and not el.attrib}
    except ValueError:
        return {}


def same_value(a, b):
    """Two config values alike: equal text, or equal numbers (X4 writes 0.3 back as 0.30)."""
    if a is None or b is None:
        return a is b
    if a == b:
        return True
    try:
        return float(a) == float(b)
    except ValueError:
        return a.lower() == b.lower()


def digest(data):
    return hashlib.sha256(data).hexdigest()[:16] if data is not None else None


def enforced(tag):
    return tag in SESSION_CONFIG or tag in FORCED


def multiplayer_changes(state, kept_config, kept_maps):
    """The overrides after the last game: (config {tag: {'value', 'own'}}, bindings {inputmap name: the own bindings'
    digest then}, params {inputmap name: {param: {'value', 'own'}}}, held [tags and params]). Earlier overrides stay; a
    setting the last game's multiplayer files hold with another value than the import wrote is a new one ('own': the own
    profile's value then); an enforced setting changed there is only held."""
    stamp, earlier = state.get('stamp') or {}, state.get('overrides') or {}
    config = {tag: dict(o) for tag, o in (earlier.get('config') or {}).items()
              if isinstance(o, dict) and 'value' in o and not enforced(tag)}
    bindings = {name: own for name, own in (earlier.get('bindings') or {}).items() if name in kept_maps}
    # 0.25.2's whole-file overrides: {name: the own file's digest then}; legacy_map() turns each into this start's form
    legacy = {name: own for name, own in (earlier.get('inputmap') or {}).items() if name in kept_maps}
    params = {name: {p: dict(o) for p, o in (entries or {}).items() if isinstance(o, dict) and 'value' in o
                     and p not in SESSION_PARAMS}
              for name, entries in (earlier.get('params') or {}).items() if isinstance(entries, dict)}
    held = set()
    wrote, own_then = stamp.get('wrote'), stamp.get('own_values') or {}
    if isinstance(wrote, dict) and kept_config:
        for tag, value in config_values(kept_config).items():
            if same_value(value, wrote.get(tag)) or tag == PRIVACY_FLAG:
                continue
            if enforced(tag):
                if tag in wrote or tag not in X4_FILLS:
                    held.add(tag)
                continue
            if tag not in wrote and tag not in config:
                continue        # X4 filled in a setting the import did not write: X4's own default, not a change
            config[tag] = {'value': value, 'own': own_then.get(tag)}
    # the session's params at the last start (a STAMP from before 9 Dec does not say: they were FORMER_SESSION_PARAMS too)
    was_session = stamp.get('session_params')
    was_session = set(was_session) if isinstance(was_session, list) else SESSION_PARAMS | FORMER_SESSION_PARAMS
    for name, entry in (stamp.get('inputmaps') or {}).items():
        data = kept_maps.get(name) if name in kept_maps else None
        if not isinstance(entry, dict) or data is None:
            continue
        found = map_params(data)
        held.update(p for p in found if p in SESSION_PARAMS)    # the import never writes one: X4 added it
        if 'params' not in entry:       # a 0.25.2 stamp: only the whole file's digest
            if digest(data) != entry.get('wrote'):
                legacy[name] = entry.get('own')
            continue
        wrote_params, own_params = entry.get('params') or {}, entry.get('own_params') or {}
        for p, value in found.items():
            if p in SESSION_PARAMS or same_value(value, wrote_params.get(p)):
                continue
            if p in was_session and p not in wrote_params:
                continue        # the session's then (taken out): not the player's change; the own value comes over now
            params.setdefault(name, {})[p] = {'value': value, 'own': own_params.get(p)}
        if bindings_digest(data) != entry.get('bindings'):
            bindings[name] = entry.get('own_bindings')
    for name, own in legacy.items():
        bindings.setdefault(name, {'file': own})
    return config, bindings, {name: entries for name, entries in params.items() if entries}, sorted(held)


PARAM = re.compile(rb'<param\s+name="([^"]*)"\s+value="([^"]*)"[^>]*/>')
PARAM_LINE = rb'[ \t]*<param\s+name="%s"[^>]*/>[ \t]*(\r?\n)?'


def map_params(data):
    """{name: value} of an inputmap file's <config><param> entries (text as X4 wrote it)."""
    return {m.group(1).decode('utf-8', 'replace'): m.group(2).decode('utf-8', 'replace') for m in PARAM.finditer(data or b'')}


def bindings_digest(data):
    """A digest of an inputmap file but its <param> lines: the bindings (and whatever else X4 keeps there)."""
    return digest(re.sub(PARAM_LINE % rb'[^"]*', b'', data)) if data is not None else None


def set_params(data, items):
    """An inputmap file's bytes with each (param, value): its line's value replaced where it is, else a line added at the
    end of <config> (X4's own layout: one param a line, indented two more than <config>)."""
    for name, value in items:
        key = re.escape(name.encode('utf-8'))
        line = rb'(<param\s+name="' + key + rb'"\s+value=")[^"]*(")'
        data, n = re.subn(line, lambda m: m.group(1) + value.encode('utf-8') + m.group(2), data, count=1)
        if n:
            continue
        close = data.find(b'</config>')
        if close < 0:
            continue                    # no <config> to put it in: X4's default then
        entry = b'<param name="' + name.encode('utf-8') + b'" value="' + value.encode('utf-8') + b'"/>'
        start = data.rfind(b'\n', 0, close) + 1
        indent = data[start:close]
        if indent.strip(b' \t'):        # </config> after other text on its line
            data = data[:close] + entry + data[close:]
        else:
            newline = b'\r\n' if data[:start].endswith(b'\r\n') else b'\n'
            data = data[:start] + indent + b'  ' + entry + newline + data[start:]
    return data


def inputmap_for(name, sources, kept, kept_maps, bindings, params, bind_record, param_record, dropped, record):
    """(source note, bytes) of one inputmap file for this start: the bindings the multiplayer copy's while its bindings
    override holds (the own file's bindings unchanged since), else the own file's (else the multiplayer one's); each
    param the own file's but where a param override holds; SESSION_PARAMS taken out. Fills the records."""
    own_data = read_limited(sources[name]) if name in sources else None
    own_digest, own_bindings = digest(own_data), bindings_digest(own_data)
    own_params = {p: v for p, v in map_params(own_data).items() if p not in SESSION_PARAMS}
    mp = kept_maps.get(name)
    legacy = isinstance(bindings, dict)          # 0.25.2's whole-file override: {'file': the own file's digest then}
    keep = mp is not None and bindings is not None and (
        (bindings.get('file') == own_digest) if legacy else (bindings == own_bindings))
    if bindings is not None and not keep:
        dropped.append(name)
    entries = dict(params or {})
    if keep and legacy:     # that file's params were the override too: against the own file's values now
        for p, value in map_params(mp).items():   # 0.25.2 took FORMER_SESSION_PARAMS out as well: none was a change
            if p not in SESSION_PARAMS and p not in FORMER_SESSION_PARAMS and not same_value(value, own_params.get(p)):
                entries.setdefault(p, {'value': value, 'own': own_params.get(p)})
    holds = {p: o for p, o in entries.items() if same_value(own_params.get(p), o.get('own'))}
    dropped.extend(f'{name} {p}' for p in sorted(set(entries) - set(holds)))
    items = []
    if keep:
        base, source = mp, 'changed in multiplayer'
        bind_record[name] = own_bindings
        items = sorted(own_params.items())       # the own file's params over the copy's (one only the copy has stays)
    elif own_data is not None:
        base, source = own_data, 'own profile'
    else:
        base, source = kept[name] if name in kept else mp, 'multiplayer profile'
    items += [(p, o['value']) for p, o in sorted(holds.items())]
    if holds:
        param_record[name] = holds
        source += f', {len(holds)} {"setting" if len(holds) == 1 else "settings"} changed in multiplayer'
    data = merge_inputmap(set_params(base, items))
    record.setdefault('inputmaps', {})[name] = {
        'wrote': digest(data), 'own': own_digest, 'params': map_params(data), 'bindings': bindings_digest(data),
        'own_params': own_params, 'own_bindings': own_bindings}
    return source, data


def merge_inputmap(data):
    """An inputmap file's bytes with SESSION_PARAMS taken out (X4's default then); ValueError when it is not one."""
    try:
        root = ElementTree.fromstring(data)
    except ElementTree.ParseError as error:
        raise ValueError(f'inputmap does not parse: {error}') from None
    if root.tag != 'inputmap':
        raise ValueError(f'inputmap root is <{root.tag}>, not <inputmap>')
    # the file stays byte for byte X4's own but for those lines (comments, layout and order kept)
    for name in sorted(SESSION_PARAMS):
        data = re.sub(rb'[ \t]*<param\s+name="' + re.escape(name.encode()) + rb'"[^>]*/>[ \t]*(\r?\n)?', b'', data)
    return data


def apply(folder, own, kept=None, extra=(), build=None):
    """Write the merged settings into the freshly made multiplayer profile `folder` (its config.xml already holds the
    launcher's base) from the own profile `own` and the files remember() kept: config.xml merged per setting (the own
    profile's values always; a setting only the multiplayer config has stays), an inputmap file the own profile's if it
    has one, else the multiplayer one. extra: (key, value) pairs over the merged config (profile.client_settings).
    Returns a short note for the launcher log: file names and their source, never a path or a profile id (the lobby log
    reaches the server)."""
    from . import profile
    folder, own, kept = Path(folder), Path(own), dict(kept or {})
    previous = kept.pop(PRIVACY_KEY, None)
    state = kept.pop(STATE_KEY, None) or {}
    sources = settings_files(own)
    notes, record = [], {'written': None, 'own': source_key(own), 'files': {}, 'session_params': sorted(SESSION_PARAMS),
                         'session_config': sorted(SESSION_CONFIG)}
    # what the last multiplayer game changed (and what it held), the multiplayer copies of changed inputmap files
    kept_maps = {name: data for name, data in kept.items() if name != CONFIG}
    for name, data in (state.get('maps') or {}).items():
        kept_maps.setdefault(name, data)
    changed, changed_maps, changed_params, held = multiplayer_changes(state, kept.get(CONFIG), kept_maps)
    bind_record, param_record, dropped_maps = {}, {}, []
    own_config = None
    if CONFIG in sources:
        try:
            own_config = read_limited(sources[CONFIG])
        except (OSError, ValueError):
            own_config = None
    privacy = privacy_state(own_config, kept.get(CONFIG), previous)
    own_values = {tag: value for tag, value in config_values(own_config).items()
                  if not enforced(tag) and tag not in MULTIPLAYER_ONLY}
    # an override wins while the own profile still has the value it was made against; a newer single-player change
    # of the same setting wins over it (and ends it)
    overrides = {tag: o for tag, o in changed.items() if same_value(own_values.get(tag), o.get('own'))}
    if WINDOW_MODE & set(changed) - set(overrides):
        # X4's one display mode in two elements: a newer single-player mode ends the multiplayer one's both halves
        overrides = {tag: o for tag, o in overrides.items() if tag not in WINDOW_MODE}
    dropped = sorted(set(changed) - set(overrides))
    if notice_build(build):
        record['privacy'] = privacy
        if privacy == 'shown':
            extra = list(extra) + [(PRIVACY_FLAG, 'true')]
        else:
            # X4 upgrades a config without configversion at every start, and the hotfix's last step sets the flag again
            # (0x121d250): an acknowledged player's profile names the version, and what the upgrade gives every fresh
            # profile's session settings comes with it (effectdistance 0.50, ACKNOWLEDGED_CONFIG), so its session
            # values are those of a player whose upgrade ran (and of X4 9.00's profiles)
            extra = ACKNOWLEDGED_CONFIG + list(extra)
        notes.append(f'privacy notice {"due (X4 shows it until OK)" if privacy == "shown" else "acknowledged before"}')
    elif previous:
        record['privacy'] = previous  # a build without the notice keeps what the player did
    for name in sorted(set(sources) | set(kept) | set(changed_maps) | {CONFIG}):
        try:
            if name == CONFIG:
                base_text = (folder / CONFIG).read_text(encoding='utf-8')
                try:
                    if name not in sources:
                        raise ValueError('none in the own profile')
                    text, tags, carried = merge_config(base_text, read_limited(sources[name]), kept.get(name),
                                                       player=True, stamp=state.get('stamp'))
                    source = 'own profile' + (f', {len(carried)} more from the multiplayer profile' if carried else '')
                except (OSError, ValueError) as error:
                    # no own config.xml, or one that cannot be read: never the launcher's test window, and what the
                    # player set in the last multiplayer game stays (module notes, 'Without own settings')
                    text, tags = without_own_config(base_text, kept.get(name))
                    carried = tags
                    why = 'unreadable' if isinstance(error, OSError) else str(error)   # an OSError names the path
                    source = (f'own config.xml not used ({why}), '
                              + ('multiplayer profile' if tags else "X4's defaults"))
                record['carried'] = carried
                text = profile.with_settings(text, [(tag, o['value']) for tag, o in sorted(overrides.items())])
                text, lifted = lift_frame_limit(profile.with_settings(text, extra))
                (folder / CONFIG).write_text(text, encoding='utf-8')
                if overrides:
                    source += f', {len(overrides)} changed in multiplayer'
                notes.append(f'{CONFIG} ({len(tags)} settings, {source})')
                if lifted:
                    notes.append(lifted)
            else:
                source, data = inputmap_for(name, sources, kept, kept_maps, changed_maps.get(name), changed_params.get(name),
                                            bind_record, param_record, dropped_maps, record)
                (folder / sources[name].name if name in sources else folder / name).write_bytes(data)
                notes.append(f'{name} ({source})')
            record['files'][name] = source
        except (OSError, ValueError) as error:
            notes.append(f'{name} skipped: {error}')
    if CONFIG not in record['files'] and record.get('privacy') == 'shown' and notice_build(build):
        (folder / CONFIG).write_text(profile.with_settings((folder / CONFIG).read_text(encoding='utf-8'), [(PRIVACY_FLAG, 'true')]),
                                     encoding='utf-8')
    record['written'] = time.time()
    record['wrote'] = config_values((folder / CONFIG).read_bytes()) if (folder / CONFIG).is_file() else {}
    record['own_values'] = own_values
    (folder / STAMP).write_text(json.dumps(record, indent=1) + '\n', encoding='utf-8')
    (folder / OVERRIDES).write_text(json.dumps({'own': record['own'], 'config': overrides, 'bindings': bind_record,
                                                'params': param_record}, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    for name in bind_record:
        (folder / (OVERRIDE_MAP % name)).write_bytes(kept_maps[name])
    if dropped or dropped_maps:
        notes.append('single player changed since: ' + ', '.join(dropped + dropped_maps))
    if held:
        notes.append('kept the same for every player (not changed): ' + ', '.join(held))
    global last_held
    last_held = held
    return 'own settings: ' + (', '.join(notes) if notes else 'none found')
