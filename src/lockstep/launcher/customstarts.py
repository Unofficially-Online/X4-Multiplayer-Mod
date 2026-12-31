"""Custom game starts brought by the players (docs/NETPLAY.md "Your own custom start"): each player's OWN start, made in
X4's Custom Game Start editor and saved in that player's own profile, becomes a START CARD that the host's session makes
that player's start from.

Where X4 keeps them: the editor's Save (ExportCustomGameStart) writes <profile>/customgamestart/<name>.xml, a file of X4's
own gamestart schema (the one of libraries/gamestarts.xml): one <gamestart id="custom_creative|custom_budgeted"> with its
<location>, its <player> (money, ship and loadout, inventory, blueprints, known space, ...) and its universe and budget parts
(relations, stories, stations, people). The launcher reads only its own player's profile, read-only.

A card is that <gamestart> cut down by a whitelist (CARD_TREE: tags, attributes, value patterns) to the parts a player of a
shared universe may bring: the place (sector, position), the money, the ship with its loadout, equipment mods and crew
reference, the inventory, the blueprints and the player's own faction relations (own companies: its company's; one shared
company: the host's, relations_note). Everything else (known space, the relations between other factions, stories,
stations, research, the universe settings) is the host's universe: left out and named in the card's 'dropped' list. A card is data only: the host
checks it again with the same whitelist (strict: nothing to drop), then against the session's own game data (a macro or ware
of a mod the session does not run is refused by name) and against the host's rules (cards allowed, creative allowed, a
budget in credits). The only reader of its XML is the start catalog's own (native_gate_gamestarts.describe), and the slot
is made by the stock per-player path (x4ls new-session --card K=FILE: --start K=<the card's start> --omit K=world).
"""
import gzip
import hashlib
import json
import math
import os
from pathlib import Path
import re
import xml.etree.ElementTree as ET

FOLDER = 'customgamestart'      # <profile>/customgamestart/<name>.xml(.gz): X4's editor saves (module text)
CARD_FORM = 1
CARD_MAX_BYTES = 65536          # a card as sent (its JSON)
FILE_MAX_BYTES = 4 << 20        # an editor file read (unpacked)
EDITOR_BASES = ('custom_creative', 'custom_budgeted')
CREATIVE = 'custom_creative'
SWITCH_ENV = 'X4LS_CUSTOM_CARDS'   # the lobby's own cards: ON by default (proven live 18 Dec); '0' turns them off

MACRO = re.compile(r'[A-Za-z0-9_]{1,128}')
WARE = re.compile(r'[A-Za-z0-9_]{1,128}')
CONN = re.compile(r'(\.\./)?[A-Za-z0-9_.]{1,128}')
START_ID = re.compile(r'[a-z0-9_]{1,64}')
FACTION = re.compile(r'[a-z][a-z0-9_]{0,63}')
BOOL = re.compile(r'true|false|0|1')
NAME_MAX = 64
MONEY_MAX = 10 ** 12
AMOUNT_MAX = 10 ** 6
MAX_ENTRIES = 4000


class CardError(ValueError):
    """A card refused: the text is the plain notice the players see."""


def _int(lo, hi):
    def check(text):
        if not re.fullmatch(r'-?\d{1,13}', text or '') or not lo <= int(text) <= hi:
            return False
        return True
    return check


def _num(text):
    try:
        value = float(text)
    except (TypeError, ValueError):
        return False
    return math.isfinite(value) and abs(value) <= 1e9


def _pattern(regex):
    return lambda text: bool(regex.fullmatch(text or ''))


def _relation(text):
    """A relation value of X4's gamestart schema: a number from -1 (at war) to 1 (allied)."""
    return _num(text) and -1.0 <= float(text) <= 1.0 and len(text) <= 24


# The whitelist: tag -> (attributes {name: check}, children {tag: node}). A tag not listed under its parent is dropped (the
# reader) or refused (the strict check); an attribute not listed is dropped too (those X4 needs for display only: names,
# descriptions, images), a listed one with a bad value refuses the card.
_EMPTY = ({}, {})
_POS = ({a: _num for a in 'xyz'}, {})
_ROT = ({a: _num for a in ('yaw', 'pitch', 'roll')}, {})
_LOADOUT = ({'ref': _pattern(MACRO)}, {
    'macros': ({}, {kind: ({'macro': _pattern(MACRO), 'path': _pattern(CONN), 'optional': _pattern(BOOL)}, {})
                    for kind in ('engine', 'weapon', 'shield', 'turret')}),
    'ammunition': ({}, {'ammunition': ({'macro': _pattern(MACRO), 'exact': _int(0, AMOUNT_MAX), 'optional': _pattern(BOOL)}, {})}),
    'software': ({}, {'software': ({'ware': _pattern(WARE)}, {})}),
    'virtualmacros': ({}, {'thruster': ({'macro': _pattern(MACRO)}, {})}),
})
_SHIP = ({'macro': _pattern(MACRO)}, {
    'loadout': _LOADOUT,
    'modification': ({'paint': _pattern(WARE)}, {'equipment': ({}, {kind: ({'ware': _pattern(WARE)}, {})
                                                                    for kind in ('engine', 'weapon', 'shield', 'ship', 'thruster')})}),
    'people': ({'ref': _pattern(MACRO), 'people': _pattern(MACRO)}, {}),
})
CARD_TREE = ({}, {
    'location': ({'galaxy': _pattern(MACRO), 'sector': _pattern(MACRO), 'zone': _pattern(MACRO)},
                 {'position': _POS, 'rotation': _ROT}),
    'player': ({'money': _int(0, MONEY_MAX)}, {   # the character (macro, female, name) is the player's own already
        'ship': _SHIP,
        'inventory': ({}, {'ware': ({'ware': _pattern(WARE), 'amount': _int(1, AMOUNT_MAX)}, {})}),
        'blueprints': ({}, {'ware': ({'ware': _pattern(WARE)}, {})}),
    }),
    # The player's own faction relations (the editor's relations page, X4's <universe><factions><relations>): only the rows
    # between the player and another faction (card_xml leaves the others' rows to the host's universe). Own companies:
    # that player's company takes them; one shared company: the host's (relations_note).
    'universe': ({}, {'factions': ({}, {'relations': ({}, {'relation': (
        {'faction': _pattern(FACTION), 'otherfaction': _pattern(FACTION), 'relation': _relation}, {})})})}),
})
PLAYER_FACTION = 'player'
# A location that is not open space (a station, a room, an interior): a card starts in space; refused, not cut down.
DOCKED_ATTRS = ('station', 'room', 'equipmentdock', 'faction')


def _cut(src, node, where, dropped, strict, count):
    """A copy of src holding only what node allows (module text); dropped gets 'where/tag' of each part left out."""
    attrs, children = node
    out = ET.Element(src.tag)
    for name, value in sorted(src.attrib.items()):
        if value == '':   # X4's editor writes an attribute it does not set as empty (galaxy=""): not set
            continue
        check = attrs.get(name)
        if check is None:
            if strict:
                raise CardError(f'{where}: attribute {name} is not part of a start card')
            continue
        if not check(value):
            raise CardError(f'{where}: {name}={value[:40]!r} is not a valid value')
        out.set(name, value)
    for child in src:
        if not isinstance(child.tag, str):
            continue
        count[0] += 1
        if count[0] > MAX_ENTRIES:
            raise CardError(f'more than {MAX_ENTRIES} entries')
        sub = children.get(child.tag)
        if sub is None:
            if strict:
                raise CardError(f'{where}/{child.tag} is not part of a start card')
            dropped.append(f'{where}/{child.tag}')
            continue
        out.append(_cut(child, sub, f'{where}/{child.tag}', dropped, strict, count))
    return out


def _parse(text):
    if '<!DOCTYPE' in text or '<!ENTITY' in text:
        raise CardError('the file declares a document type or entities (an editor save never does)')
    try:
        return ET.fromstring(text)
    except ET.ParseError as error:
        raise CardError(f'not readable XML ({error})') from None


def _gamestart(root, base=None):
    """The editor's <gamestart> of a file (the root itself, or under <gamestarts>), or None."""
    found = [root] if root.tag == 'gamestart' else [g for g in root if isinstance(g.tag, str) and g.tag == 'gamestart']
    found = [g for g in found if (g.get('id') in EDITOR_BASES if base is None else g.get('id') == base)]
    return found[0] if found else None


def _own_relations(cut, dropped, strict):
    """The card's relation rows cut to the player's own (one row per other faction, the first kept); the rows between
    other factions are the host's universe (dropped, named); empty <universe> parts are left out."""
    rows = cut.find('universe/factions/relations')
    seen = set()
    for row in list(rows) if rows is not None else ():
        a, b = row.get('faction'), row.get('otherfaction')
        other = b if a == PLAYER_FACTION else a if b == PLAYER_FACTION else None
        if other is None or other == PLAYER_FACTION or other in seen or row.get('relation') is None:
            if strict:
                raise CardError(f'gamestart/universe/factions/relations: the row {a}/{b} is not one of the player\'s own')
            rows.remove(row)
            dropped.append('gamestart/universe/factions/relations/relation between other factions'
                           if other is None else 'gamestart/universe/factions/relations/relation (a second or empty row)')
            continue
        seen.add(other)
    for path, parent in (('universe/factions/relations', 'universe/factions'), ('universe/factions', 'universe'),
                         ('universe', '.')):
        node, up = cut.find(path), cut.find(parent)
        if node is not None and len(node) == 0 and not node.attrib:
            up.remove(node)


def with_base_ship(card, stock):
    """The card with its ship's macro: X4's editor writes <ship> without a macro when the player kept the base start's
    own ship (a real editor save, sce2 18 Dec), and X4's import of it keeps that ship; so does the host (stock: the base
    start's <gamestart> of the session's game data). A card that names its ship is returned as it is."""
    root = ET.fromstring(card['xml'])
    ship = root.find('player/ship')
    if ship is None or ship.get('macro'):
        return card
    base = stock.find('player/ship') if stock is not None else None
    if base is None or not MACRO.fullmatch(base.get('macro') or ''):
        raise CardError('the start names no ship, and its base start has none')
    ship.set('macro', base.get('macro'))
    xml, _ = card_xml(root, strict=True)
    return dict(card, xml=xml, sha256=hashlib.sha256(xml.encode('utf-8')).hexdigest())


def record_keys(entry):
    """The keys a session's record of a player's own start answers to: the whole editor save's (file, the host's), else the
    card's as the session was made with it (sha256) and as the player sent it (sent: before with_base_ship)."""
    if not isinstance(entry, dict):
        return set()
    return {entry[k] for k in (('file',) if entry.get('file') else ('sha256', 'sent')) if isinstance(entry.get(k), str)}


def started_with(entry, card):
    """True when a saved game's record of a returning player's own start (entry) is of this card: the player keeps what it
    played on with. A record made before 27 Dec has no 'sent', and its sha256 is not the sent card's when the host filled
    in the ship: then the start's name and base tell, for a card that names no ship (hs-b-cont-1: the start was given a
    second time, ship and money, and the player left its saved place)."""
    if not isinstance(entry, dict):
        return False
    if card['sha256'] in (entry.get('sha256'), entry.get('sent')):
        return True
    return ('sent' not in entry and not summary(card)['ship']
            and (entry.get('name'), entry.get('base')) == (card['name'], card['base']))


def player_relations(card):
    """{faction: relation (-1..1)} the card sets for its player (its editor's relations page)."""
    root = ET.fromstring(card['xml'])
    out = {}
    for row in root.findall('universe/factions/relations/relation'):
        a, b = row.get('faction'), row.get('otherfaction')
        out[b if a == PLAYER_FACTION else a] = float(row.get('relation'))
    return out


def card_xml(gamestart, strict=False):
    """(xml text, dropped) of a <gamestart> cut to CARD_TREE."""
    location = gamestart.find('location')
    if location is not None:
        docked = [a for a in DOCKED_ATTRS if location.get(a)]
        if docked or location.find('player') is not None or location.find('interior') is not None:
            raise CardError('the start begins docked or on foot (a card starts in space in its own ship)')
    dropped = []
    bare = ET.Element('gamestart')   # its own attributes (id, name, image, tags) are the editor's, not the card's
    bare.extend(list(gamestart))
    cut = _cut(bare, CARD_TREE, 'gamestart', dropped, strict, [0])
    _own_relations(cut, dropped, strict)
    cut.set('id', 'card')
    if cut.find('player') is None or cut.find('player/ship') is None:
        raise CardError('the start has no ship (a card brings its own ship)')
    if cut.find('location') is None or not cut.find('location').get('sector') and not cut.find('location').get('zone'):
        raise CardError('the start has no sector')
    return ET.tostring(cut, encoding='unicode'), sorted(set(dropped))


def make_card(text, name):
    """The card of an editor save's text (its file name as the card's name)."""
    gamestart = _gamestart(_parse(text))
    if gamestart is None:
        raise CardError(f'no custom game start ({" or ".join(EDITOR_BASES)}) in it')
    xml, dropped = card_xml(gamestart)
    card = {'card': CARD_FORM, 'name': clean_name(name), 'base': gamestart.get('id'), 'xml': xml,
            'sha256': hashlib.sha256(xml.encode('utf-8')).hexdigest(), 'dropped': dropped}
    if len(json.dumps(card, sort_keys=True).encode('utf-8')) > CARD_MAX_BYTES:
        raise CardError(f'the card is larger than {CARD_MAX_BYTES // 1024} KiB')
    return card


def clean_name(name):
    text = ''.join(ch for ch in str(name or '') if ch.isprintable()).strip()[:NAME_MAX]
    return text or 'custom start'


def read_file(path):
    """The text of an editor save (.xml or .xml.gz), at most FILE_MAX_BYTES unpacked."""
    path = Path(path)
    with (gzip.open(path, 'rb') if path.name.lower().endswith('.gz') else open(path, 'rb')) as handle:
        data = handle.read(FILE_MAX_BYTES + 1)
    if len(data) > FILE_MAX_BYTES:
        raise CardError(f'{path.name}: larger than {FILE_MAX_BYTES >> 20} MiB')
    return data.decode('utf-8', errors='replace')


def card_name(path):
    name = Path(path).name
    for suffix in ('.xml.gz', '.xml'):
        if name.lower().endswith(suffix):
            return name[:-len(suffix)]
    return name


def own_files(profile):
    """This player's own editor saves: <profile>/customgamestart/*.xml(.gz), by name."""
    folder = Path(profile) / FOLDER
    if not folder.is_dir():
        return []
    return sorted((p for p in folder.iterdir() if p.is_file() and p.name.lower().endswith(('.xml', '.xml.gz'))),
                  key=lambda p: p.name.lower())


def own_profiles():
    """The profile folders to scan for this player's Custom Game Start editor saves: the player's own (single-player)
    profile and the active multiplayer profile (e.g. 45850), deduplicated, existing directories only."""
    from . import ownsettings, profile as mp_profile
    candidates = []
    try:
        sp = ownsettings.own_profile()
        if sp is not None:
            candidates.append(Path(sp))
    except (OSError, ValueError):
        pass
    try:
        mp = mp_profile.profile_dir(mp_profile.PROFILES[0])
        if mp is not None:
            candidates.append(Path(mp))
    except (OSError, ValueError, SystemExit):
        pass
    seen, out = set(), []
    for folder in candidates:
        if not folder.is_dir():
            continue
        try:
            key = os.path.normcase(str(folder.resolve()))
        except OSError:
            key = os.path.normcase(str(folder))
        if key not in seen:
            seen.add(key)
            out.append(folder)
    return out


def own_cards_from(profiles):
    """[{name, file, card or None, refused}] across multiple profile folders (e.g. single-player + multiplayer 45850).
    When the same card name (case-insensitive) exists in more than one profile, the newest file by mtime wins."""
    ordered = [Path(p) for p in (profiles or ()) if p is not None]
    if len(ordered) == 1:
        return own_cards(ordered[0])
    by_name = {}
    for prof_idx, prof in enumerate(ordered):
        for path in own_files(prof):
            row = {'name': card_name(path), 'file': path.name, 'path': path, 'card': None, 'refused': ''}
            try:
                text = read_file(path)
                row['name'] = stored_name(text) or row['name']
                row['card'] = make_card(text, row['name'])
            except (CardError, OSError) as error:
                row['refused'] = str(error)
            try:
                mtime = path.stat().st_mtime
            except OSError:
                mtime = 0.0
            key = row['name'].lower()
            prev = by_name.get(key)
            if prev is None or (mtime, prof_idx) > (prev[0], prev[1]):
                by_name[key] = (mtime, prof_idx, row)
    return [entry[2] for entry in sorted(by_name.values(), key=lambda e: (e[2]['name'].lower(), e[2]['file'].lower()))]


def own_cards(profile):
    """[{name, file, card or None, refused}] of this player's own editor saves (the lobby's 'My custom starts')."""
    out = []
    for path in own_files(profile):
        row = {'name': card_name(path), 'file': path.name, 'path': path, 'card': None, 'refused': ''}
        try:
            text = read_file(path)
            row['name'] = stored_name(text) or row['name']   # the editor keeps the typed name in the file
            row['card'] = make_card(text, row['name'])
        except (CardError, OSError) as error:
            row['refused'] = str(error)
        out.append(row)
    return out


def stored_name(text):
    """The name the editor stored in the file (its <gamestart name>), or '' (the file name is used then)."""
    try:
        gamestart = _gamestart(_parse(text))
    except (CardError, ET.ParseError, ValueError):
        return ''
    return clean_name(gamestart.get('name')) if gamestart is not None and gamestart.get('name') else ''


MY_CARD_ENV = 'X4LS_MY_CARD'   # the start this player brings: the name of one of its own editor saves (or a file path)
OLD_MASTER_NOTICE = ('This lobby server does not pass custom starts yet: you play the start the host chose.')

# A PICK (starts-mod, 18 Dec; the owner: 'people bring their own, even modded, joiners as well as the host'): a joiner
# takes one of the game's own starts (every base game start, every mod start whose copy can be made: hoststarts
# others_rows) instead of an editor card. It travels exactly as a card does (the ready's 'card', a JSON object the
# master passes to the host as data: no new lobby field) in the form {'card': 'start', 'start': <gamestart id>, 'name',
# 'sha256': 'start:<id>'}; the host checks it against its own table (lobby_picks) and makes that slot's start
# (netkit.set_slot_starts: new-session --start K=<id> --omit K=world, a mod start with its copy). The page's "Your custom
# start" lists them as 'start:<id>' (CARD|start:<id>); they work with the editor cards' switch off too.
PICK_FORM = 'start'
PICK_PREFIX = 'start:'


def pick_card(start, name=''):
    """The pick of the game start start (a gamestart id) as it goes with the ready. CardError when start is no id."""
    start = str(start or '').strip()
    if not START_ID.fullmatch(start):
        raise CardError(f'{start[:64]!r} is not a game start id')
    return {'card': PICK_FORM, 'name': clean_name(name or start), 'start': start, 'sha256': PICK_PREFIX + start}


def my_pick(environ=None):
    """The id of the game start this player picked ('CARD|start:<id>'), or '' (an own custom start, or none)."""
    chosen = (os.environ if environ is None else environ).get(MY_CARD_ENV, '').strip()
    return chosen[len(PICK_PREFIX):] if chosen.startswith(PICK_PREFIX) else ''


def is_pick(card):
    return isinstance(card, dict) and card.get('card') == PICK_FORM


def check_pick(card):
    """A pick as received, checked field by field; CardError names what is wrong."""
    if not is_pick(card) or set(card) - {'card', 'name', 'start', 'sha256'}:
        raise CardError('not a start pick')
    return pick_card(card.get('start'), card.get('name'))


def lobby_picks(rows, host_slot, allowed):
    """The game start picks of the master's lobby rows ({slot: gamestart id}, [notice] refused). allowed: {id: label} of
    the starts the host's game lets the other players take (hoststarts.others_rows of the host's start), None when this
    PC has no table (then every pick is refused: the player plays the host's start for the others)."""
    taken, refused = {}, []
    for row in rows or ():
        slot, card = row.get('slot'), row.get('card')
        if not is_pick(card) or not isinstance(slot, int) or slot == host_slot or not 1 <= slot <= 8:
            continue
        try:
            sid = check_pick(card)['start']
        except CardError as error:
            refused.append(f'the start pick of player {slot} is not valid: {error}')
            continue
        if sid in EDITOR_BASES:
            refused.append(f"the start {sid} picked by player {slot} is a blank custom editor template "
                           "(save/export your custom start inside X4's Custom Game Editor instead)")
        elif allowed is None or sid not in allowed:
            refused.append(f"the start {sid} picked by player {slot} is not one the host's game gives the other players")
        else:
            taken[slot] = sid
    return taken, refused


def switch_on(environ=None):
    """The lobby's own cards: on by default (proven live 18 Dec); X4LS_CUSTOM_CARDS=0 (off, false, no) turns them off."""
    return (os.environ if environ is None else environ).get(SWITCH_ENV, '').strip().lower() not in ('0', 'off', 'false', 'no')


def my_card(environ=None, profile=None):
    """The card this player brings to a lobby, or None (switch off, none chosen). The chosen name is one of the own
    profile's editor saves (own_cards' 'name'), or a path to a card / editor file. CardError names what is wrong."""
    return _chosen(environ, profile)[0]


def host_start(environ=None, profile=None):
    """(card, whole): the host's own start as player 1. The card as my_card's: what the rules check and the page shows.
    whole: (text, plans) of the editor save it was cut from, which X4 itself plays as its New Game (netkit.set_player_cards,
    newsession.host_card): its stations, further ships, headquarters, known sectors, stories and research are in no card.
    None for a card file (JSON) and for a pick, which have no more than the card. It never leaves the host's PC."""
    card, path = _chosen(environ, profile)
    if card is None or path is None:
        return card, None
    text = read_file(path)
    folders = [path.parent.parent] + ([] if profile is not None else own_profiles())
    return check_card(make_card(text, card['name'])), (text, own_plans(text, folders))   # the card of the same reading


# X4's editor writes a station as its place and the NAME of its building plan (<construction ref="player_1700000001"/>,
# measured 27 Dec): a plan the player drew is in his own profile's constructionplans.xml, which X4 reads once, at its start.
# The X4 that makes the session's save runs in another profile, so the plans a start names go with it (own_plans).
DRAWN_PREFIX = 'player_'          # X4's name of a plan the player drew
PLANS_MAX_BYTES = 32 << 20


def plan_names(text):
    """The building plans an editor save's stations name."""
    try:
        gamestart = _gamestart(_parse(text))
    except CardError:
        return []
    found = gamestart.findall('player/property/station/construction') if gamestart is not None else ()
    return sorted({row.get('ref') for row in found if row.get('ref')})


def own_plans(text, profiles):
    """The <plans> file of the building plans this editor save names that lie in these profile folders (the first that has
    one counts), '' when it names none of them: the game's own plans are in every X4."""
    from .profile import STATION_PLANS
    names, found = plan_names(text), {}
    for folder in profiles if names else ():
        path = Path(folder) / STATION_PLANS
        try:
            if path.is_file() and path.stat().st_size <= PLANS_MAX_BYTES:
                have = plan_contents(path.read_text(encoding='utf-8', errors='replace'))
                found = {**{name: body for name, body in have.items() if name in names}, **found}
        except (CardError, OSError):
            continue
    if not found:
        return ''
    return '<?xml version="1.0" encoding="UTF-8"?>\n<plans>\n' + '\n'.join(found[n] for n in sorted(found)) + '\n</plans>\n'


def plan_contents(plans):
    """{id: the plan as text} of a <plans> file's text."""
    return {plan.get('id'): ET.tostring(plan, encoding='unicode').strip() for plan in _parse(plans).iter('plan')}


def plans_beside(path):
    """The plans netkit.set_player_cards wrote beside the host's whole editor save (1.xml), or '' (no such file)."""
    plans = Path(path).with_name('1.plans')
    return plans.read_text(encoding='utf-8') if plans.is_file() else ''


def start_key(card, whole=None):
    """What one start is told from another by: the card's sha256, or for a whole editor save (host_start) that of the file
    and its plans: two saves that differ in their stations alone cut to the same card."""
    return card['sha256'] if whole is None else 'file-' + hashlib.sha256('\0'.join(whole).encode('utf-8')).hexdigest()


def file_key(path):
    """start_key of a file of netkit.set_player_cards: a card (JSON) or the host's whole editor save (XML)."""
    path = Path(path)
    if path.suffix.lower() == '.json':
        return json.loads(path.read_text(encoding='utf-8')).get('sha256')
    return start_key(None, (read_file(path), plans_beside(path)))


def _chosen(environ, profile):
    """(card, editor file or None) of the start this player chose (my_card, host_start)."""
    environ = os.environ if environ is None else environ
    chosen = environ.get(MY_CARD_ENV, '').strip()
    if chosen.startswith(PICK_PREFIX):   # a game start of the host's game (no editor file): the pick, switch or not
        return pick_card(chosen[len(PICK_PREFIX):]), None
    if not switch_on(environ):
        return None, None
    if not chosen:
        return None, None
    if Path(chosen).is_file():
        return load_card(chosen), None if Path(chosen).suffix.lower() == '.json' else Path(chosen)
    if profile is not None:
        rows = own_cards(profile)
        searched = str(Path(profile) / FOLDER)
    else:
        profiles = own_profiles()
        if not profiles:
            raise CardError(f'custom start {chosen!r}: no own X4 profile found')
        rows = own_cards_from(profiles)
        searched = ', '.join(str(p / FOLDER) for p in profiles)
    for row in rows:   # by the shown name (stored in the file) or the file's own name
        if chosen.lower() in (row['name'].lower(), card_name(row['file']).lower()):
            if row['card'] is None:
                raise CardError(f'custom start {chosen!r}: {row["refused"]}')
            return check_card(row['card']), row['path']
    raise CardError(f'custom start {chosen!r} is not in {searched}')


def editor_text(path, card):
    """The editor file X4 imports for a card (slot 1's own start, X4's own New Game of it): the player's own editor save
    as it is, or for a card file (JSON) its gamestart in the editor file's frame with id=card['base'] and
    name=card['name'] so X4's GetAvailableCustomGameStarts / ImportCustomGameStart find and import it."""
    path = Path(path)
    if path.suffix.lower() != '.json':
        return read_file(path)
    root = ET.fromstring(card['xml'])
    root.set('id', card['base'])
    root.set('name', card['name'])
    return '<?xml version="1.0" encoding="utf-8"?>\n<gamestarts>\n' + ET.tostring(root, encoding='unicode') + '\n</gamestarts>\n'


def load_card(path):
    """A card file (JSON, as sent) or an editor save (XML): the checked card."""
    path = Path(path)
    if path.suffix.lower() == '.json':
        if path.stat().st_size > CARD_MAX_BYTES:
            raise CardError(f'{path.name}: larger than {CARD_MAX_BYTES // 1024} KiB')
        return check_card(json.loads(path.read_text(encoding='utf-8')))
    return check_card(make_card(read_file(path), card_name(path)))


def check_card(card):
    """The card as received, checked field by field (strict whitelist, size, sha256); CardError names what is wrong."""
    if not isinstance(card, dict) or card.get('card') != CARD_FORM:
        raise CardError(f'not a start card of form {CARD_FORM}')
    if len(json.dumps(card, sort_keys=True).encode('utf-8')) > CARD_MAX_BYTES:
        raise CardError(f'the card is larger than {CARD_MAX_BYTES // 1024} KiB')
    unknown = sorted(set(card) - {'card', 'name', 'base', 'xml', 'sha256', 'dropped'})
    if unknown:
        raise CardError(f'unknown card fields {unknown}')
    if card.get('base') not in EDITOR_BASES:
        raise CardError(f"base {str(card.get('base'))[:40]!r} is not one of X4's custom starts")
    xml = card.get('xml')
    if not isinstance(xml, str) or hashlib.sha256(xml.encode('utf-8')).hexdigest() != card.get('sha256'):
        raise CardError('the card is damaged (its sha256 does not match)')
    dropped = card.get('dropped', [])
    if not isinstance(dropped, list) or not all(isinstance(d, str) and len(d) <= 200 for d in dropped) or len(dropped) > 200:
        raise CardError('the card\'s list of left-out parts is not a list of short texts')
    root = _parse(xml)
    if root.tag != 'gamestart' or root.attrib != {'id': 'card'}:
        raise CardError('the card holds no <gamestart id="card">')
    again, _ = card_xml(root, strict=True)
    if again != xml:
        raise CardError('the card is not in its normal form')
    return {'card': CARD_FORM, 'name': clean_name(card.get('name')), 'base': card['base'], 'xml': xml,
            'sha256': card['sha256'], 'dropped': list(dropped)}


def start_id(slot, card):
    return f"card{int(slot)}_{card['sha256'][:8]}"


def add_to_catalog(catalog, slot, card, describe, galaxy):
    """Card `card` as a start of the catalog (describe: native_gate_gamestarts.describe, the reader of every stock start);
    returns its start id. galaxy: the main galaxy, for a card whose location names none (the per-player check then
    refuses a card of another galaxy than the session's)."""
    sid = start_id(slot, card)
    element = ET.fromstring(card['xml'])
    element.set('id', sid)
    location = element.find('location')
    if location is not None and not location.get('galaxy'):
        location.set('galaxy', galaxy)
    catalog.starts[sid] = element
    catalog.records[sid] = describe(element)
    return sid


# ---- the session's game data: a card naming content it lacks is refused by name ----

def card_content(card):
    """{'macro': [...], 'ware': [...]}: every macro and ware the card names."""
    root = ET.fromstring(card['xml'])
    macros = {node.get('macro') for node in root.iter() if node.get('macro')}
    wares = {node.get('ware') for node in root.iter() if node.get('ware')}
    wares |= {node.get('paint') for node in root.iter('modification') if node.get('paint')}
    return {'macro': sorted(macros), 'ware': sorted(wares)}


def missing_content(card, macros, wares):
    """[(kind, name)] the card names that the session's game data (macros: every macro name of its catalogs; wares: every
    ware id of its wares library) does not have."""
    named = card_content(card)
    return [('macro', m) for m in named['macro'] if m not in macros] + [('ware', w) for w in named['ware'] if w not in wares]


def content_refusal(card, slot, macros, wares, extensions=()):
    missing = missing_content(card, macros, wares)
    if not missing:
        return None
    shown = ', '.join(f'{kind} {name}' for kind, name in missing[:6]) + (f' and {len(missing) - 6} more' if len(missing) > 6 else '')
    data = 'base game and DLCs' + (f", mods {', '.join(extensions)}" if extensions else ', no mods')
    return (f"the custom start '{card['name']}' of player {slot} names what this game's data does not have: {shown} "
            f'(the session runs: {data}; a mod\'s content needs that mod in the session)')


def catalog_macros(install):
    """Every macro name of the game's catalogs (gamedata.catalogs: base, DLCs, the active mods): the file names
    <name>_macro.xml of their indexes."""
    from . import gamedata
    names = set()
    for _ext, cat in gamedata.catalogs(install):
        for path, _size in gamedata.index(cat):
            base = path.replace('\\', '/').rsplit('/', 1)[-1].lower()
            if base.endswith('_macro.xml'):
                names.add(base[:-4])
    return names


def library_wares(libraries, extra=(), extensions=None, parse=None):
    """{ware id: element} of every <ware id> in the wares library of the base game and each extension (the stock DLCs and
    extra, the session's mods: extensions = native_gate_gamestarts.extensions, parse = its parse): a ware a diff adds is
    one of the game's; the first definition is kept (its price: a diff that changes a price later is not applied: the
    budget check is a reading of X4's prices, not X4's own sum)."""
    out = {}
    for ext in extensions(libraries, extra):
        path = Path(libraries) / ext / 'libraries' / 'wares.xml'
        if not path.is_file():
            continue
        for ware in parse(path).iter('ware'):
            if ware.get('id'):
                out.setdefault(ware.get('id'), ware)
    return out


# ---- the host's rules ----

def prices(wares):
    """(ware -> average price, macro -> ware) of a wares library (libraries/wares.xml <price average>, <component ref>)."""
    price, by_macro = {}, {}
    for wid, ware in wares.items():
        p = ware.find('price')
        try:
            price[wid] = int(float(p.get('average'))) if p is not None and p.get('average') else 0
        except ValueError:
            price[wid] = 0
        comp = ware.find('component')
        if comp is not None and comp.get('ref'):
            by_macro.setdefault(comp.get('ref'), wid)
    return price, by_macro


def card_value(card, price, by_macro):
    """The card's worth in credits, by X4's own average ware prices: money + the ship + its equipment, ammunition and
    software + the inventory + one blueprint per ware at the ware's price (a reading of the budgeted editor's rule: the
    editor checks its own budget when the start is made; the host checks again, a file may be edited by hand)."""
    root = ET.fromstring(card['xml'])
    player = root.find('player')
    total = int(player.get('money', '0'))
    for node in root.iter():
        macro = node.get('macro') if node.tag in ('ship', 'engine', 'weapon', 'shield', 'turret', 'thruster', 'ammunition') else None
        if macro:
            count = int(node.get('exact', '1')) if node.tag == 'ammunition' else 1
            total += price.get(by_macro.get(macro, ''), 0) * count
        if node.tag == 'software' and node.get('ware'):
            total += price.get(node.get('ware'), 0)
    for ware in player.findall('inventory/ware'):
        total += price.get(ware.get('ware'), 0) * int(ware.get('amount', '1'))
    for ware in player.findall('blueprints/ware'):
        total += price.get(ware.get('ware'), 0)
    return total


def relation_factors(gamestart):
    """[(relation, factor)] ascending: the budget table of X4's budgeted editor for relations (a stock start's
    <budget><relations><parameters><relations><relation relation factor>, custom_budgeted's: one row per relation level
    1..30, the factor its points)."""
    out = []
    for row in gamestart.findall('budget/relations/parameters/relations/relation') if gamestart is not None else ():
        try:
            out.append((float(row.get('relation')), int(row.get('factor'))))
        except (TypeError, ValueError):
            continue
    return sorted(out)


def relation_points(card, factors):
    """The card's relations in the budgeted editor's points: per faction the factor of the highest level its relation
    reaches (a raise toward a faction costs, a lowered relation costs nothing; a reading of the editor's rule)."""
    total = 0
    for value in player_relations(card).values():
        reached = [factor for level, factor in factors if 0 < level <= value]
        total += reached[-1] if reached else 0
    return total


def relations_note(card, slot, mode, rules):
    """None, or the plain notice of a card whose own faction relations are not applied (its ship, money and place are):
    one shared company (coop: the host's start decides the company's relations), or the host's rule 'own relations: not
    allowed'. Slot 1, the host, always plays its own."""
    if slot == 1 or not player_relations(card):
        return None
    who = f"the custom start '{card['name']}' of player {slot}"
    if mode != 'factions':
        return f"{who}: faction relations are the host's in a shared-company game"
    if rules.get('relations') is False:
        return f"{who}: the host does not allow own faction relations in this game: the host's apply"
    return None


def host_rules(environ=None):
    """The host's rules for the lobby's cards: cards on with the switch (X4LS_CUSTOM_CARDS) unless the host's form turned
    them off (X4LS_CARDS_ALLOW=off); creative starts too, unless the host chose 'budgeted only' (X4LS_CARDS_CREATIVE=off,
    no, 0 or false; allowed by default since 27 Dec); a credit limit only with X4LS_CARDS_BUDGET (default none); a
    player's own faction relations (own companies) unless X4LS_CARDS_RELATIONS=off, within X4LS_CARDS_RELATION_POINTS
    (the budgeted editor's points; default no limit)."""
    environ = os.environ if environ is None else environ
    budget = environ.get('X4LS_CARDS_BUDGET', '').strip().replace(',', '')
    points = environ.get('X4LS_CARDS_RELATION_POINTS', '').strip().replace(',', '')
    return {'cards': switch_on(environ) and environ.get('X4LS_CARDS_ALLOW', '').strip().lower() != 'off',
            'creative': environ.get('X4LS_CARDS_CREATIVE', '').strip().lower() not in ('off', 'no', '0', 'false'),
            'budget': int(budget) if budget.isdigit() else None,
            'relations': environ.get('X4LS_CARDS_RELATIONS', '').strip().lower() not in ('off', 'no', '0', 'false'),
            'relation_points': int(points) if points.isdigit() else None}


def set_host_rules(rule, budget=0, environ=None, relations=None):
    """The Host form's choice (CARDRULES|off|budget|creative|<budget>[|relations=on|off]) as host_rules reads it."""
    environ = os.environ if environ is None else environ
    environ['X4LS_CARDS_ALLOW'] = 'off' if rule == 'off' else 'on'
    environ['X4LS_CARDS_CREATIVE'] = 'yes' if rule == 'creative' else 'no'
    if budget:
        environ['X4LS_CARDS_BUDGET'] = str(int(budget))
    else:
        environ.pop('X4LS_CARDS_BUDGET', None)
    if relations is not None:
        environ['X4LS_CARDS_RELATIONS'] = 'on' if relations else 'off'


def summary(card):
    """{'ship', 'money'} of a card for the lobby (the ship macro, the player's money), '' / 0 when not there."""
    try:
        root = ET.fromstring(card['xml'])
    except (ET.ParseError, KeyError, TypeError):
        return {'ship': '', 'money': 0}
    player = root.find('.//player')
    ship = player.find('ship') if player is not None else None
    money = player.get('money', '0') if player is not None else '0'
    return {'ship': ship.get('macro', '') if ship is not None else '', 'money': int(money) if money.isdigit() else 0}


def page_view(rows, chosen, rules, enabled=None):
    """The page's "My custom starts" (state my_cards): this profile's editor saves (own_cards rows) with their ship and
    money or why they cannot be brought, the chosen one, and this PC's host rules for the Host form.
    `enabled` distinguishes the feature switch (X4LS_CUSTOM_CARDS) from the host's Own starts = Off choice so toggling
    Own starts to Off keeps the dropdown visible and reversible."""
    chosen = (chosen or '').strip().lower()
    items = []
    for row in rows[:32]:
        item = {'name': row['name'], 'chosen': bool(chosen) and chosen in (row['name'].lower(), card_name(row['file']).lower())}
        if row['card'] is not None:
            item.update(summary(row['card']), base='creative' if row['card']['base'] == CREATIVE else 'budget')
        else:
            item['refused'] = str(row['refused'])[:200]
        items.append(item)
    rule = 'off' if not rules.get('cards') else 'creative' if rules.get('creative', True) else 'budget'
    start = chosen[len(PICK_PREFIX):] if chosen.startswith(PICK_PREFIX) else ''
    cards_flag = bool(rules.get('cards')) if enabled is None else bool(enabled)
    return {'items': items, 'chosen': chosen != '', 'start': start, 'cards': cards_flag, 'rules': {'rule': rule, 'budget': int(rules.get('budget') or 0),
                                                              'relations': 'off' if rules.get('relations') is False else 'on'}}


def lobby_cards(rows, host_slot, rules, price=None, by_macro=None):
    """The cards of the master's lobby rows (a host's answer: each joiner's 'card'), checked again here (strict whitelist,
    sha256) and against the host's rules. Returns ({slot: card} taken, [notice] refused): a refused card's player plays
    the host's start, its notice names the player, the card and why. The host's own slot is never taken from a row."""
    taken, refused = {}, []
    for row in rows or ():
        slot, card = row.get('slot'), row.get('card')
        if card is None or is_pick(card) or not isinstance(slot, int) or slot == host_slot or not 1 <= slot <= 8:
            continue   # a game start pick: lobby_picks
        try:
            card = check_card(card)
        except CardError as error:
            refused.append(f'the custom start of player {slot} is not a valid card: {error}')
            continue
        why = rules_refusal(card, slot, rules, price, by_macro)
        if why:
            refused.append(why)
        else:
            taken[slot] = card
    return taken, refused


def rules_refusal(card, slot, rules, price=None, by_macro=None, factors=None):
    """The host's rules (rules: {'cards': bool, 'creative': bool, 'budget': credits or None, 'relation_points': points or
    None}; factors: relation_factors of the session's custom_budgeted): None, or the notice."""
    who = f"the custom start '{card['name']}' of player {slot}"
    if not rules.get('cards'):
        return f'{who}: the host allows no custom starts in this game'
    if card['base'] == CREATIVE and not rules.get('creative'):
        return f'{who} is a creative start: the host allows budgeted starts only'
    budget = rules.get('budget')
    if budget is not None:
        value = card_value(card, price or {}, by_macro or {})
        if value > int(budget):
            return f'{who} is worth {value:,} Cr: the host allows {int(budget):,} Cr'
    points = rules.get('relation_points')
    if points is not None and card['base'] != CREATIVE:
        used = relation_points(card, factors or [])
        if used > int(points):
            return (f"{who}: its faction relations cost {used:,} relation points (X4's budgeted editor): the host "
                    f'allows {int(points):,}')
    return None
