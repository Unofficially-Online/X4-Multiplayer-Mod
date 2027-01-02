"""Compose a client's x4_lan_lab extension from a gate overlay.

An overlay (tools/dev/build_native_gate_overlay.py and friends) holds ui/*.lua,
native/*.dll, md/*.xml, optional libraries/, a ui.xml.files list, a
ui/config.lua.append with @X4LANE_PORT@ / @X4LANE_TOKEN@ / @X4LANE_SLOT@ /
@X4LANE_CLIENTS@ placeholders, and an x4lane-manifest.json of SHA-256 sums. The
lockstep probe needs only X4LAN_CONFIG and X4LAN_SHA256 from a base, so the base
is src/lockstep/base (sha256.lua, the player-faction libraries and icons, the
x4lan_net DLL for live inputs) plus generated content.xml/ui.xml/config.lua.
"""
import hashlib
import json
import locale
import os
import re
from pathlib import Path
import shutil

from . import hostswitches, modfirsts, modoptions, modscripts
from .modname import MOD_NAME

EXTENSION_ID = 'x4_lan_lab'
BASE = Path(__file__).resolve().parents[1] / 'base'  # sha256.lua, player faction data, x4lan_net DLL
BASE_UI = ['ui/sha256.lua']
PLACEHOLDERS = ('@X4LANE_PORT@', '@X4LANE_TOKEN@', '@X4LANE_SLOT@', '@X4LANE_CLIENTS@')
CONTENT_HEAD = ('<?xml version="1.0" encoding="utf-8"?>\n'
                f'<content id="x4_lan_lab" name="{MOD_NAME}" description="The multiplayer game itself. Comes and goes with '
                f'each game." author="{MOD_NAME}" version="100" date="2026-11-01" save="false">\n'
                '  <dependency version="900" />\n')
CONTENT = CONTENT_HEAD + '</content>\n'
# A session with start stories (tools/dev/native_gate_session_start.py story_files: md/x4lan_story.xml and patches of the
# stock extensions' start scripts under extensions/<extension>/) loads after those extensions. optional: only the order.
STORY_MD = 'md/x4lan_story.xml'
# A chains test session (tools/dev/mission_chains.py) reads the cue states of the stock DLCs' plots: the same order.
CHAINS_MD = 'md/x4lan_chains.xml'
CONTENT_STORY = (CONTENT_HEAD
                 + ''.join(f'  <dependency id="{name}" version="100" optional="true" />\n' for name in
                           ('ego_dlc_split', 'ego_dlc_terran', 'ego_dlc_pirate', 'ego_dlc_boron', 'ego_dlc_timelines',
                            'ego_dlc_mini_01', 'ego_dlc_mini_02'))
                 + '</content>\n')


ONE_ORDER_ENV = 'X4MP_HOST_ONE_ORDER'


def one_order(environ=None):
    """True (the default; X4MP_HOST_ONE_ORDER=0 turns it off): every session, the Multiplayer page's X4 and every capture
    load this extension after the DLCs (CONTENT_STORY), so that a story session and a session without one take each
    other's place in an X4 that runs already (host-fast, 18 Dec: 4 of the Host presses and 5 joins that day closed X4
    for the load order alone). The DLC dependencies are optional: only the order changes; a story game ran it already."""
    return (os.environ if environ is None else environ).get(ONE_ORDER_ENV, '1').strip() != '0'


def content_text(after_dlcs=False, mod_ids=None):
    """The extension's content.xml: CONTENT_STORY for a story or chains session (and for every session while one_order),
    else CONTENT; with the game's mods
    (mod_ids, default mods.ids(): the active ones) an optional dependency on each, so that X4 loads this extension after
    them and our patches of the base game's scripts apply on top of a mod's patches of the same files. No mods: as
    before, byte for byte."""
    from . import mods
    mod_ids = mods.ids() if mod_ids is None else list(mod_ids)
    text = CONTENT_STORY if after_dlcs or one_order() else CONTENT
    if not mod_ids:
        return text
    rows = ''.join(f'  <dependency id="{escape(name)}" optional="true" />\n' for name in mod_ids)
    return text.replace('</content>\n', rows + '</content>\n')


def escape(text):
    return (str(text).replace('&', '&amp;').replace('"', '&quot;').replace('<', '&lt;').replace('>', '&gt;'))


def verify_overlay(overlay):
    overlay = Path(overlay)
    manifest_path = overlay / 'x4lane-manifest.json'
    if not manifest_path.is_file():
        raise SystemExit(f'{overlay} has no x4lane-manifest.json; not a built overlay')
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    actual = {str(p.relative_to(overlay)).replace('\\', '/'): hashlib.sha256(p.read_bytes()).hexdigest()
              for p in overlay.rglob('*') if p.is_file() and p.name != 'x4lane-manifest.json'}
    manifest = {k.replace('\\', '/'): v for k, v in manifest.items()}
    if actual != manifest:
        changed = sorted(set(actual.items()) ^ set(manifest.items()))
        raise SystemExit(f'overlay {overlay} differs from its manifest: {changed[:4]}')
    for required in ('ui.xml.files', 'ui/config.lua.append'):
        if required not in actual:
            raise SystemExit(f'overlay {overlay} lacks {required}')
    return manifest


# X4 keeps a savedvariable of storage userdata in the profile's uidata.xml across its starts: the chat name a player chose
# with /name (tools/dev/native_gate_chat.lua, X4LAN_CHAT_SAVED). The launcher's test profiles are disposable; a release
# keeps its multiplayer profile. X4LAN_MOD_SHARED: the saved tables of mods that the game made its own in this session
# (tools/dev/native_gate_mod_options_core.lua), read by modoptions.carry.
SAVED_VARIABLES = ('X4LAN_CHAT_SAVED', 'X4LAN_MOD_SHARED')


def ui_xml(files):
    rows = ''.join(f'    <file name="{name}" />\n' for name in ['ui/config.lua', *files])
    saved = ''.join(f'    <savedvariable name="{name}" storage="userdata" />\n' for name in SAVED_VARIABLES)
    return ('<?xml version="1.0" encoding="utf-8"?>\n<addon name="x4_lan_lab">\n  <environment type="menus">\n'
            f'    <dependency name="ego_detailmonitor" />\n{rows}{saved}  </environment>\n</addon>\n')


def overlay_config(overlay):
    """The overlay's config block (ui/config.lua.append). A session kept by 0.29.5.4 or before was written in the PC's own
    code page: it is read as that when it is no UTF-8, so that an update keeps every session."""
    data = (Path(overlay) / 'ui/config.lua.append').read_bytes()
    try:
        text = data.decode('utf-8')
    except UnicodeDecodeError:
        text = data.decode(locale.getpreferredencoding(False), 'replace')
    return text.replace('\r\n', '\n')


def config_text(overlay, slot, port, token, clients, profile_id=None, config_tail=''):
    """ui/config.lua of client `slot`: the overlay's config.lua.append with its placeholders filled, the game's simulation
    switches (hostswitches.config_lines), then config_tail."""
    config = overlay_config(overlay)
    for placeholder, value in zip(PLACEHOLDERS, (str(port), token, f'p{slot}', str(clients))):
        config = config.replace(placeholder, value)
    if '@X4LANE_' in config:
        raise SystemExit('overlay config has an unknown @X4LANE_ placeholder')
    if profile_id is not None:
        config = re.sub(r'(X4LAN_CONFIG\.test_profile = )"\d+"', rf'\g<1>"{profile_id}"', config)
    return ('X4LAN_CONFIG = {enabled = false}\n' + config + hostswitches.config_lines() + modoptions.config_line() + modscripts.config_line()
            + config_tail)


def plot_copies(overlay, target, game, cache=None):
    """A session whose slots run their own copies of stock plots (tools/dev/native_gate_plot_copies.py; the overlay's
    md-copies.json): the copies are made here, on this PC, from its own installed game (game: the client's view, which
    holds the catalogs), and written into the composed extension. The overlay and a kit carry the recipe only. A game
    file or a result that is not the session's (another game version or set of DLCs, a mod that changes the plot)
    refuses the client. Returns the files written."""
    import sys
    dev = Path(__file__).resolve().parents[3] / 'tools/dev'
    if str(dev) not in sys.path:
        sys.path.insert(0, str(dev))
    import native_gate_plot_copies as copies
    try:
        entries = copies.read_recipe(overlay)
        if not entries:
            return []
        from . import gamedata
        root = gamedata.unpack(game, cache or gamedata.default_cache(), log=lambda *_: None)
        return copies.write(copies.generate(entries, root), target)
    except copies.PlotError as error:
        raise SystemExit(f'plot copies: {error}') from None


FIGURE_MACROS = 'libraries/character_macros.xml'   # native_gate_figure_macros.TARGET: the figure macros' file


def figure_macros_text(game, cache=None):
    """The figure macros of this PC's installed game (`game`: the client's view): one NPC twin of every player character
    of every start, made from its own game files; they do not depend on the session. '' for a view without the game's
    catalogs (a test tree)."""
    import sys
    dev = Path(__file__).resolve().parents[3] / 'tools/dev'
    if str(dev) not in sys.path:
        sys.path.insert(0, str(dev))
    import native_gate_figure_macros as figures
    from . import gamedata
    try:
        root = gamedata.unpack(game, cache or gamedata.default_cache(), log=lambda *_: None)
    except (SystemExit, OSError, ValueError):
        return ''
    return figures.generate(root)


def figure_macros(target, game, cache=None):
    """The walking players' figures look like the players (tools/dev/native_gate_figure_macros.py): an NPC twin of
    every player character of this PC's installed game, made here from its own game files and written into the
    extension: the composed one and the Multiplayer page's one (netlobby.install_page_only: X4 reads libraries/ at its
    start, so a session taken in place finds them only there; 18 Dec: a joiner's page-started X4 had none, its figure
    bodies took other created IDs and the fresh game split at its first world check). A view without the game's
    catalogs (a test tree) gets none: the figures are crew characters then. Returns the file written, or None."""
    import sys
    dev = Path(__file__).resolve().parents[3] / 'tools/dev'
    if str(dev) not in sys.path:
        sys.path.insert(0, str(dev))
    import native_gate_figure_macros as figures
    return figures.write(figure_macros_text(game, cache), target)


def stage_native_gate_so(target, kit=None, environ=None):
    """When X4ONLINE_PLATFORM=linux-native, ensure native/libx4lan_gate_64.so is staged into `target`.
    Returns the staged Path, or None when not in linux-native mode or already present / unavailable."""
    from . import linuxplat
    if not linuxplat.is_native_linux(environ):
        return None
    dest = Path(target) / 'native' / linuxplat.NATIVE_GATE_SO
    if dest.is_file():
        return dest
    src = linuxplat.native_gate_so(kit=kit, environ=environ)
    if src is None or not src.is_file():
        return None
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(src, dest)
    return dest


def compose(overlay, extensions, slot, port, token, clients, extra=None, config_tail='', profile_id=None):
    """Write <extensions>/x4_lan_lab for client `slot` (1-based).

    extra: {relative ui path: source file} loaded before the overlay's ui files;
    config_tail: Lua appended to ui/config.lua;
    profile_id: the client's disposable profile, written as X4LAN_CONFIG.test_profile.
    """
    overlay = Path(overlay)
    verify_overlay(overlay)
    target = Path(extensions) / EXTENSION_ID
    if target.exists():
        raise SystemExit(f'{target} already exists')
    shutil.copytree(BASE, target)
    shutil.copytree(overlay, target, dirs_exist_ok=True,
                    ignore=shutil.ignore_patterns('x4lane-manifest.json', 'ui.xml.files', 'config.lua.append'))
    stage_native_gate_so(target)
    files = [line.strip() for line in (overlay / 'ui.xml.files').read_text(encoding='utf-8').splitlines() if line.strip()]
    missing = [name for name in files if not (target / name).is_file()]
    if missing:
        raise SystemExit(f'overlay lists missing ui files: {missing}')
    plot_copies(overlay, target, Path(extensions).parent)
    figure_macros(target, Path(extensions).parent)
    modfirsts.write(target)
    config = config_text(overlay, slot, port, token, clients, profile_id=profile_id, config_tail=config_tail)
    for name, source in (extra or {}).items():
        shutil.copyfile(source, target / name)
    after_dlcs = (overlay / STORY_MD).is_file() or (overlay / CHAINS_MD).is_file()
    (target / 'content.xml').write_text(content_text(after_dlcs), encoding='utf-8')   # its header says so (a mod's id may not be ASCII)
    (target / 'ui.xml').write_text(ui_xml([*BASE_UI, *(extra or {}), *files]), encoding='utf-8')
    (target / 'ui/config.lua').write_text(config, encoding='utf-8')
    return target
