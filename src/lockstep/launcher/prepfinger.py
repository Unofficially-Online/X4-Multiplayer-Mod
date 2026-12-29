"""The prepared game's fingerprint (lobbyfix-1, 11 Dec, the owner's order after a step-1 split): what a PC's X4 will load
for a session, so that a joiner never loads a game prepared otherwise than the host's.

A fingerprint is a dict of items: the release, the gate DLL in the overlay (SHA-256), the session save (SHA-256), the
overlay's config block (ui/config.lua.append, SHA-256), the overlay (one SHA-256 over every file: sorted relative paths,
sizes and SHA-256s; the joiner builds it from the host's recipe with build_overlay, which gives the very same bytes as the host's own: measured 11 Dec on a three-player continue,
153 of 156 files equal, the three apart the launcher's own METADATA, which X4 never reads: the served recipe has no host
paths), and per slot whose player it is ('saved player' or 'new player') and a new player's start. The host
computes its own once per game (of_session) and sends it in its lobby answers (the LAN / invite lobby's admit, a master
game's check-in in direct mode); every joiner computes its own over what it is about to load and compares
(first_difference). The joiner checks its prepared game against the host's recipe in any case (self_check): the save and
the overlay's gate DLL by the recipe's SHA-256s, every overlay file by its manifest.

LOG ONLY by default (0.26.5.6: the check had not run in a real game yet and must never stop a game): the joiner compares
once and writes 'prepared games equal: yes' or 'no: <item>' into its log (the host's log and record say the same for
each player) and loads all the same: no deletion, no second fetch, no refusal. X4MP_PREPARED_CHECK=enforce: a
difference deletes the prepared copy, fetches and builds it again, compares again and refuses a game still apart."""
import hashlib
import json
import os
from pathlib import Path

ITEMS = ('release', 'gate_dll', 'save', 'config', 'overlay')
SLOT_ITEMS = ('role', 'start')
SWITCH_ENV = 'X4MP_PREPARED_CHECK'
GATE_DLL = 'native/x4lan_gate_64.dll'
GATE_SO = 'native/libx4lan_gate_64.so'
CONFIG = 'ui/config.lua.append'   # the session's config block (named on its own: a config line apart says 'config')
# the launcher's own files of an overlay (the host's carry its paths, the served recipe has none): not in the digest
METADATA = frozenset(('play-recipe.json', 'session.json', 'x4lane-manifest.json'))
SAME_SAVE = 'session-save.same.json'   # beside the save: note_same_save
_SHA_CACHE = {}   # (path, size, mtime_ns) -> SHA-256: a 55 MB save is hashed once per launcher


ENFORCE = 'enforce'


def check_on(environ=None):
    """True only with X4MP_PREPARED_CHECK=enforce: a difference is rebuilt once and then refused. Otherwise (unset,
    '0', anything else) the check only logs."""
    return (os.environ if environ is None else environ).get(SWITCH_ENV, '').strip().lower() == ENFORCE


def file_sha(path):
    path = Path(path)
    stat = path.stat()
    key = (str(path.resolve()), stat.st_size, stat.st_mtime_ns)
    if key not in _SHA_CACHE:
        digest = hashlib.sha256()
        with open(path, 'rb') as handle:
            for block in iter(lambda: handle.read(1 << 20), b''):
                digest.update(block)
        _SHA_CACHE[key] = digest.hexdigest()
    return _SHA_CACHE[key]


def note_same_save(save, host_sha):
    """This PC packed the host's save into other bytes (another zlib, savepack.unpack): its XML was compared with the host's
    there, and from here on this very file counts as the host's."""
    Path(save).with_name(SAME_SAVE).write_text(json.dumps({'file': file_sha(save), 'host': str(host_sha)}) + '\n', encoding='utf-8')


def save_sha(save):
    """The SHA-256 of a session's save as its host has it (note_same_save), else the file's own."""
    own = file_sha(save)
    try:
        noted = json.loads(Path(save).with_name(SAME_SAVE).read_text(encoding='utf-8'))
        return str(noted['host']) if noted['file'] == own else own
    except (OSError, ValueError, KeyError, TypeError):
        return own


def overlay_files(overlay):
    """{relative path: (size, SHA-256)} of every file of the overlay X4 gets (not the launcher's METADATA)."""
    overlay = Path(overlay)
    found = {str(path.relative_to(overlay)).replace('\\', '/'): path for path in sorted(overlay.rglob('*')) if path.is_file()}
    return {name: (path.stat().st_size, file_sha(path)) for name, path in found.items() if name not in METADATA}


def overlay_digest(overlay):
    rows = ''.join(f'{name}\0{size}\0{sha}\n' for name, (size, sha) in sorted(overlay_files(overlay).items()))
    return hashlib.sha256(rows.encode('utf-8')).hexdigest()


def slot_roles(files):
    """{slot: {'role', 'start'}} for every slot of the session: a new player's slot (a continue with more players: its
    own start) or a saved player's."""
    from . import nethost
    new = nethost.new_slot_rows(files)
    return {slot: ({'role': 'new player', 'start': str((new.get(slot) or {}).get('start') or '')} if slot in new
                   else {'role': 'saved player', 'start': ''})
            for slot in range(1, int(files.players) + 1)}


def _gate_file(overlay):
    from . import linuxplat
    overlay = Path(overlay)
    if linuxplat.is_native_linux() and (overlay / GATE_SO).is_file():
        return overlay / GATE_SO
    return overlay / GATE_DLL


def _canonical_mods(mods_list):
    """Canonical mod list for fingerprint equality: sorted (folder, id, version, workshop, sha256) dicts."""
    out = []
    for mod in mods_list or ():
        if not isinstance(mod, dict):
            continue
        out.append({
            'folder': str(mod.get('folder') or ''),
            'id': str(mod.get('id') or ''),
            'name': str(mod.get('name') or ''),
            'version': str(mod.get('version') or ''),
            'workshop': str(mod.get('workshop') or ''),
            'sha256': str(mod.get('sha256') or ''),
        })
    return sorted(out, key=lambda m: (m['folder'].lower(), m['workshop'], m['id'].lower()))


def _canonical_dlcs(dlcs):
    """Canonical DLC map for fingerprint equality: {lowercase_id: version} sorted by key."""
    if not isinstance(dlcs, dict):
        return {}
    return {str(k).strip().lower(): str(v or '').strip() for k, v in sorted(dlcs.items()) if str(k).strip()}


def with_dlcs(found, dlcs):
    """Return a copy of fingerprint `found` carrying canonical `dlcs` ({id: version}) with its digest updated."""
    if not isinstance(found, dict) or not isinstance(dlcs, dict):
        return found
    out = dict(found)
    out['dlcs'] = _canonical_dlcs(dlcs)
    out['digest'] = digest(out)
    return out


def of_session(files, release):
    """The fingerprint of what X4 loads for this session on this PC (SessionFiles: overlay, snapshot, recipe)."""
    from . import mods
    overlay = Path(files.overlay)
    dll = _gate_file(overlay)
    config = overlay / CONFIG
    recipe = getattr(files, 'recipe', None) or {}
    recipe_mods = recipe.get('mods')
    active_mods = mods.active_record()
    chosen_mods = _canonical_mods(active_mods if active_mods else (recipe_mods or []))
    found = {'release': str(release or ''), 'gate_dll': file_sha(dll) if dll.is_file() else '',
             'save': save_sha(files.snapshot), 'config': file_sha(config) if config.is_file() else '',
             'overlay': overlay_digest(overlay),
             'slots': {str(slot): row for slot, row in slot_roles(files).items()}}
    if chosen_mods:
        found['mods'] = chosen_mods
    if isinstance(recipe.get('dlcs'), dict):
        found['dlcs'] = _canonical_dlcs(recipe['dlcs'])
    if bool(recipe.get('mixed_platform')):
        found['mixed_platform'] = True
    found['digest'] = digest(found)
    return found


def digest(found):
    """16 hex of the fingerprint's items (the log's short form)."""
    items = {key: found.get(key) for key in (*ITEMS, 'slots')}
    if found.get('mods'):
        items['mods'] = _canonical_mods(found.get('mods'))
    if isinstance(found.get('dlcs'), dict):
        items['dlcs'] = _canonical_dlcs(found.get('dlcs'))
    return hashlib.sha256(json.dumps(items, sort_keys=True).encode('utf-8')).hexdigest()[:16]


def first_difference(mine, theirs, slot):
    """The first item in which this PC's prepared game differs from the host's for this slot, or None.
    In mixed-platform sessions (Windows/Proton <-> Native Linux), the binary gate library, config block, and
    overlay manifest naturally differ by OS while release, session save, mods, DLCs, and slot roles must still match."""
    if _canonical_mods(mine.get('mods')) != _canonical_mods(theirs.get('mods')):
        return 'mods'
    if isinstance(mine.get('dlcs'), dict) and isinstance(theirs.get('dlcs'), dict):
        if _canonical_dlcs(mine['dlcs']) != _canonical_dlcs(theirs['dlcs']):
            return 'dlcs'
    mixed = bool(mine.get('mixed_platform') or theirs.get('mixed_platform'))
    skip = frozenset(('gate_dll', 'config', 'overlay')) if mixed else frozenset()
    for item in ITEMS:
        if item in skip:
            continue
        if str(mine.get(item) or '') != str(theirs.get(item) or ''):
            return item
    own = (mine.get('slots') or {}).get(str(slot)) or {}
    host = (theirs.get('slots') or {}).get(str(slot)) or {}
    for item in SLOT_ITEMS:
        if str(own.get(item) or '') != str(host.get(item) or ''):
            return f'slot {slot} {item}'
    return None


def line(found):
    """The log's words for a fingerprint."""
    return (f"fingerprint {found.get('digest')} (release {str(found.get('release'))[:25]}, gate DLL "
            f"{str(found.get('gate_dll'))[:16]}, save {str(found.get('save'))[:16]}, overlay {str(found.get('overlay'))[:16]})")


def self_check(files, recipe):
    """The joiner's prepared game against the host's recipe: the first thing that differs, or None. The save by the
    recipe's snapshot SHA-256, the overlay's gate DLL by its gate_dll_sha, the overlay's own recipe naming the same
    save, every overlay file by its manifest (extension.verify_overlay)."""
    from . import extension
    overlay = Path(files.overlay)
    if save_sha(files.snapshot) != str(recipe.get('snapshot_sha') or ''):
        return 'save'
    dll = _gate_file(overlay)
    want_gate = str(recipe.get('gate_so_sha') or recipe.get('gate_dll_sha') or '') if dll.name == Path(GATE_SO).name else str(recipe.get('gate_dll_sha') or '')
    if not dll.is_file() or file_sha(dll) != want_gate:
        return 'gate_dll'
    try:
        built = json.loads((overlay / 'play-recipe.json').read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return 'overlay'
    if built.get('snapshot_sha') != recipe.get('snapshot_sha'):
        return 'overlay'
    try:
        extension.verify_overlay(overlay)
    except SystemExit:
        return 'overlay'
    return None
