"""A player's name in multiplayer: the one the player set on the page, else its Steam name (names-1, 10 Dec).

The name shows wherever a player name shows: the lobby's player list, the chat, death lines, the saved games' players and
the host's lines about who is not there yet. A continued game also gives every returning player its own slot by it
(savedgames.name_key). Before this a player had a name only after typing /name in a game, so most saves had none and
the places of a continued game went in join order.

Where the name comes from, the first that has one:
1. the name given on the command line (x4ls lobby --chat-name: test lanes and scripts);
2. the name the player set on the Multiplayer page (NAME|<text>; kept in the install's .local/player.json);
3. a /name typed in a game (kept by X4 in the multiplayer profile, savedgames.profile_chat_name);
4. the Steam display name (persona name) of the account on this PC (steam_persona_name), for the player's own lobby
   only: a test lane (x4ls lobby --lane K) does not take it, so that the lanes of one PC keep their own names;
5. none: the chat shows "Player K".

Privacy: only Steam's display name is read, from Steam's own file on this PC (<Steam>/config/loginusers.vdf); no
request goes anywhere. The account's number picks which of the file's accounts is the logged-on one (in memory, the
value ownsettings already reads to find X4's profile); the login name, the Steam ID and the profile are not kept or sent.
The name goes where a chat name goes: to the other players of a game, the lobby server's record of a listed game and
the saves' sidecars on the players' PCs.
"""
import json
import os
from pathlib import Path
import re
import unicodedata

NAME_CHARS = 24                 # the chat's limit (native_gate_chat_core.lua K.NAME_CHARS)
NAME_BYTES = 40                 # the launcher's (savedgames.NAME_BYTES) and the master's limit
NOT_IN_NAMES = set('|{}\\"')    # the page pipes' separator, X4 text references, Lua strings
STEAM_ID_BASE = 76561197960265728   # a Steam ID 64 = this + the account's number (only to find the logged-on block)
FILE_BYTES_MAX = 1 << 20
SOURCES = ('given', 'page', 'chat', 'steam', 'none')


def clean(text, chars=NAME_CHARS):
    """A name as every place shows it: printable characters only (no control, format or bidi characters, no line
    breaks), none of | { } \\ ", inner spaces as one, at most `chars` characters and NAME_BYTES bytes; '' for none."""
    kept = []
    for ch in str(text or ''):
        if ch in NOT_IN_NAMES:
            continue
        category = unicodedata.category(ch)
        if ch.isspace():
            kept.append(' ')
        elif category[0] != 'C' and category not in ('Zl', 'Zp') and ch.isprintable():
            kept.append(ch)
    name = re.sub(r' +', ' ', ''.join(kept)).strip()[:chars].strip()
    return name.encode('utf-8')[:NAME_BYTES].decode('utf-8', 'ignore').strip()


def distinct(names):
    """{slot: name} -> {slot: shown name}: a name a lower slot already has (case does not count) is shown as
    "Name (2)", "Name (3)" by how often it came before, so that every PC, given the same names, shows the same."""
    seen, out = {}, {}
    for slot in sorted(names):
        name = clean(names[slot])
        if not name:
            continue
        key = name.casefold()
        seen[key] = seen.get(key, 0) + 1
        out[slot] = name if seen[key] == 1 else clean(f'{name[:NAME_CHARS - 4]} ({seen[key]})')
    return out


def drawn(name, slot):
    """A player's name as a text on the page says it: with "(player K)" behind it when X4 has no letter of it. X4's font in
    an English game has U+0021 to U+0491 (Latin, Greek, Cyrillic) and draws '?' for the rest, so two such names look alike
    (native_gate_chat_core.lua K.look and S.shown). The name itself is kept, sent and logged as it is."""
    return name if any(0x21 <= ord(ch) <= 0x491 for ch in name) else f'{name} (player {slot})'


def without_suffix(name):
    """"Name (2)" -> "Name" (the slot match of a continued game: a name shown with distinct()'s suffix is the same
    player's)."""
    return re.sub(r' \([2-8]\)$', '', clean(name))


# Steam's display name (loginusers.vdf)
def steam_root():
    from . import steamlib
    return steamlib.steam_root()


def active_account():
    from . import ownsettings
    return ownsettings.steam_user()


def steam_persona_name(root=None, account=None):
    """The persona name of the Steam account on this PC, cleaned, or '': the logged-on account's (account: its number
    as text, default the registry's ActiveUser), else the block marked MostRecent, else the newest timestamp; '' without
    Steam, without the file or when it cannot be read."""
    from . import steamlib
    root = Path(root) if root else steam_root()
    if root is None:
        return ''
    path = Path(root) / 'config' / 'loginusers.vdf'
    try:
        if path.stat().st_size > FILE_BYTES_MAX:
            return ''
        entries = steamlib.read_text(path.read_text(encoding='utf-8', errors='replace'))
    except (OSError, ValueError):
        return ''
    users = next((v for k, v in entries if k.lower() == 'users' and isinstance(v, list)), None)
    if not users:
        return ''
    blocks = []
    for key, value in users:
        if isinstance(value, list):
            fields = {k.lower(): v for k, v in value if isinstance(v, str)}
            blocks.append((key, fields))
    account = active_account() if account is None else account
    wanted = None
    if account and str(account).isdigit():
        wanted = str(STEAM_ID_BASE + int(account))
    chosen = next((fields for key, fields in blocks if wanted and key == wanted), None)
    if chosen is None:
        chosen = next((fields for _key, fields in blocks if fields.get('mostrecent') == '1'), None)
    if chosen is None and blocks:
        def stamp(fields):
            text = fields.get('timestamp', '')
            return int(text) if text.isdigit() else 0
        chosen = max((fields for _key, fields in blocks), key=stamp)
    return clean((chosen or {}).get('personaname', ''))


# the name set on the page (per install)
def player_file(local=None):
    """The install's player file (X4LS_PLAYER_FILE names another one: tests)."""
    named = os.environ.get('X4LS_PLAYER_FILE')
    if named:
        return Path(named)
    if local is None:
        from . import session
        local = session.ROOT / '.local'
    return Path(local) / 'player.json'


def page_name(path=None):
    """The name the player set on the page, or ''."""
    try:
        data = json.loads(Path(path or player_file()).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return ''
    return clean(data.get('name')) if isinstance(data, dict) else ''


def set_page_name(text, path=None):
    """Keep the page's name (an empty one: back to the Steam name). Returns the name kept ('' for none)."""
    path = Path(path or player_file())
    name = clean(text)
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
        data = data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        data = {}
    if name:
        data['name'] = name
    else:
        data.pop('name', None)
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(path.name + '.tmp')
    temp.write_text(json.dumps(data, indent=1), encoding='utf-8')
    os.replace(temp, path)
    return name


def steam_enabled(own_lobby=True):
    """The Steam name is taken in the player's own lobby (X4LS_STEAM_NAME=0: never; =1: also on test lanes)."""
    switch = os.environ.get('X4LS_STEAM_NAME', '')
    if switch == '0':
        return False
    return own_lobby or switch == '1'


def resolve(given='', profile_name='', path=None, own_lobby=True, steam=None):
    """(name, source): the player's name and where it came from (SOURCES; ('', 'none') without any). steam: a callable
    for the Steam name (default steam_persona_name)."""
    for source, read in (('given', lambda: given), ('page', lambda: page_name(path)), ('chat', lambda: profile_name)):
        name = clean(read())
        if name:
            return name, source
    if steam_enabled(own_lobby):
        try:
            name = clean((steam or steam_persona_name)())
        except (OSError, ValueError):
            name = ''
        if name:
            return name, 'steam'
    return '', 'none'


def steam_username(own_lobby=True):
    """This PC's Steam display name (PersonaName) when Steam lookup is enabled, else ''."""
    if not steam_enabled(own_lobby):
        return ''
    try:
        return clean(steam_persona_name())
    except Exception:   # noqa: BLE001
        return ''


def identity_line(name='', steam_name='', slot=None, prefix='netplay', role=''):
    """One log line naming this player's Steam username and multiplayer display name."""
    steam_s = clean(steam_name) or '-'
    name_s = clean(name) or '-'
    parts = [f'{prefix}: identity', f'steam={steam_s}', f'name={name_s}']
    if slot is not None and int(slot or 0) > 0:
        parts.append(f'slot={int(slot)}')
    if role:
        parts.append(f'role={role}')
    return ' '.join(parts)


def page_view(name, source):
    """The state's player_name for the page's "Your name" row: {name, source, from} (from: the words beside it)."""
    words = {'given': 'given at the start', 'page': 'your own', 'chat': 'chosen with /name', 'steam': 'from Steam',
             'none': 'no name: the others see Player and your number'}
    return {'name': name, 'source': source, 'from': words.get(source, '')}
