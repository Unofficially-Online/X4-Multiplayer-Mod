"""Stock X4 game starts: catalogue, classes and per-player start templates (read-only, no installation, no launch).

Reads the game's own libraries and MD scripts at session setup (never copied into git): libraries/gamestarts.xml of
the base game with every stock extension's diff applied, the god.xml entries that only exist for one start, and the
MD cues that run only for one start (cue module="<id>" or a player.module == '<id>' test). Each start is catalogued
by what it touches and put into one class (reports/LOCKSTEP-STARTS-20261101.txt):

  a  per-player safe       only player-level parts (ship and loadout, money, inventory, blueprints, research,
                           position, reputation toward factions)
  b  session base only     at least one world-level part (pre-placed or player-owned stations, plot cues, start MD
                           with world effects, relations between NPC factions, universe settings).
                           It can be the session's own start (the save every client loads), never a second player's.
  c  per-player, rebuilt   world-level parts that this code rebuilds deterministically, each listed and applied by
                           the identity plan at the same tick on every client (today: the start MD's map uncover,
                           a literal sector list passed to the stock library action)
  -  refused               not a playable stock start here (tutorials, Timelines scenarios, debug and test starts,
                           the station designer)

The galaxy is no class: a start of another galaxy (a total conversion's) hosts a session in that galaxy, and
slots 2..N then take starts of that same galaxy only (per_player_refusal's galaxy).

A start is never applied in part without saying so: a per-player start whose class is b or refused, or whose parts
this code does not know, is refused at session setup, naming the start and the parts that block it. MD effects of a
start ran only for the session base (new-game MD keys on player.module, which is the base start on every client); for
a per-player start they are either rebuilt (class c parts) or refused.

Ship only (world=True; x4ls new-session --omit K=world): a class b start whose every part this reader knows may give
slot k its player-level parts alone - the ship with its loadout at the start's place, the money and the rest of the
kit - while its world-level parts (its plot, stations, faction relations) are left out and listed in the spec. The
session's world is then the base start's; the player has that start's ship and place, not its story. A start whose
player begins docked or on foot at a station gets its ship in open space near the start's zone (place 'near': the
capture puts it at a safe position there, once; the save is the truth afterwards).

    python tools/dev/native_gate_gamestarts.py catalog --libraries <gamelibs root> --scripts <gamescripts root>
    python tools/dev/native_gate_gamestarts.py template x4ep1_gamestart_fight --libraries ... --scripts ...

Roots hold one directory per extension (base, ego_dlc_*), each with libraries/ resp. md/ (the extracted and
resolved catalog layout); X4LAN_GAME_LIBRARIES / X4LAN_GAME_SCRIPTS name them when the options are absent.
"""
import argparse
import json
import os
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

BASE = 'base'
# Stock extensions in load order (alphabetical: none of them edits another's start).
STOCK_EXTENSIONS = ('ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02', 'ego_dlc_pirate', 'ego_dlc_split',
                    'ego_dlc_terran', 'ego_dlc_timelines')
MAIN_GALAXY = os.environ.get('X4LS_MAIN_GALAXY') or 'xu_ep2_universe_macro'   # the default galaxy (env: tests only)
# A start in another galaxy (a total conversion's: a mod's own galaxy macro) can be hosted: the session's galaxy FOLLOWS
# the host's start (slot 1), and every slot 2..N takes a start of that same galaxy (per_player_refusal's galaxy).
CLASSES = ('a', 'b', 'c', '-')
# Tags of starts that are not a game in the shared universe (gamestart tags="...").
REFUSED_TAGS = {'tutorial': 'tutorial', 'nosave': 'no saving (tutorial/hub/designer)', 'timelineshub': 'Timelines hub',
                'stationdesigner': 'station designer'}
# Observed, not in the libraries: a start whose own script takes the player out of the start ship for a fullscreen plot
# cutscene (docs/LOCKSTEP-SCENARIOS.txt "OTHER PLAYER STARTS"). gs_boron1 hands the start scout to nobody and puts the
# player on foot on the bridge of an NPC destroyer; the player's own fighter comes chapters later (story_boron). The
# Pirate start 1 was listed here too: its script keeps the player in the start ship (a delivery) and its only cutscene
# plays later, near a trader; the gamestart's intro is the one every start has, which the capture waits out.
CUTSCENE_STARTS = {'x4ep1_gamestart_boron1'}
CUTSCENE_REASON = 'fullscreen plot cutscene at start with the player taken out of the start ship (observed)'
# On-foot starts whose own scripts give the player a ship docked at the station the player stands on. The session
# capture seats the player in it with X4's own teleport_player (the action the stock start scripts use for that) before
# the fixture is spawned: the session begins with player 1 in that ship's seat, docked, instead of standing beside it.
# start -> (the ship's macro, where it comes from). The other on-foot starts have no ship of the player's at all (boso,
# boron2) or begin with an escape on foot (pirate2): they stay refused as a session base.
SEATED_STARTS = {
    'x4ep1_gamestart_trade': ('ship_tel_s_scout_01_a_macro', "the start ship, docked at the player's factory"),
    'x4ep1_gamestart_scientist': ('ship_gen_s_fighter_01_a_macro', 'the fighter gs_scientist SetupPlayerShip docks at the HQ'),
    'x4ep1_gamestart_terran2': ('ship_ter_s_scout_01_a_macro', 'the scout gs_terran2 Setup_Start_Station docks at the station'),
}
STORY_CUE = 'Start'   # every stock start script's root cue (md/gs_*.xml)
# Starts whose story has been played by a slot 2..N in a live session: their story is on by default for the slot that takes
# the start. Any other start's story is asked for by name (x4ls new-session --story K) until a run has shown it.
STORY_DEFAULT = frozenset()
# MD actions that only build cue structure or log; anything else in a start-keyed cue is an effect.
MD_STRUCTURE = {'conditions', 'actions', 'cues', 'cue', 'library', 'delay', 'do_if', 'do_elseif', 'do_else', 'do_all',
                'do_while', 'do_any', 'debug_text', 'set_value', 'remove_value', 'param', 'params', 'patch', 'check_value',
                'check_any', 'check_all', 'event_cue_signalled', 'event_game_started', 'event_game_loaded', 'force',
                'checktime', 'reset_cue', 'cancel_cue', 'signal_cue', 'signal_cue_instantly', 'return', 'break', 'continue'}
UNCOVER = 'md.LIB_Generic.UncoverMap_SectorsAndGates'
UNCOVER_PARAMS = {'InitialMap', 'UncoverStationFaction', 'UncoverShipyardsAndWharfs'}
MACRO_REF = re.compile(r'macro\.([a-z][a-z0-9_]*_macro)')
FACTION_REF = re.compile(r'faction\.([a-z][a-z0-9_]*)')
MODULE_TEST = re.compile(r"player\.module\s*==\s*'([a-z0-9_]+)'")
SPACESUIT = re.compile(r'_spacesuit_')
# Where each player-level part of a start can go for slot k >= 2 (slot 1 plays the session base start, the save).
#   money       factions: slot k's own account (set); coop: added to the one shared wallet
#   reputation  factions: slot k's faction, the start's list over what X4 gives every new player (standings);
#               coop: the one shared faction takes the better of what it has and what the start gives, per faction (a team
#               with a Terran cadet is friendly with Terran and keeps the base start's friends; nobody's start makes the team
#               worse off)
#   blueprints, research
#               coop: the one player library; factions: slot k's faction's own library (below)
#   known       (map uncover) both modes: the one shared map. X4 keeps map knowledge for the player faction alone, and
#               in factions mode client k sees what is known to the player faction as known to its own (the known-to
#               hook of players/factions/faction_present.h), so a slot's start uncovers its sectors on the map every player has
#   inventory   both modes: slot k's own player entity P_k (MD does not reach it; the probe adds the wares inside slot
#               k's scope, native_gate_probe.lua pilot_view.kit_inventory; needs missions per player, the scope's owner)
#   ship, place a hull with the start's macro and loadout, created at its start position in the session save
#               (the capture), because pilot slots need saved IDs fixed before the load
# Factions: blueprints and research go to slot k's faction's own library (the gate's library per faction, a session
# default); map knowledge is the one shared map (a slot's start adds its sectors to it, as in coop).
APPLIES = {'factions': {'blueprints', 'research', 'known', 'reputation', 'inventory'},
           'coop': {'blueprints', 'research', 'known', 'inventory', 'reputation'}}
KIT_REPUTATION_MAX = 64   # native_gate_player_identity.py KIT_ITEMS
OMITTABLE = ('blueprints', 'inventory', 'known', 'reputation', 'research')
NEAR_KINDS = ('docked', 'on_foot')   # ship-only: the player's ship goes into open space near the start's zone
SAME_START_OFFSET = 300   # metres along x between hulls of slots that take the same start


class CatalogError(ValueError):
    """Stock data this reader does not understand: never guessed around."""


# ---------------------------------------------------------------- libraries and diffs

def parse(path):
    """XML with comments kept (stock diffs replace placeholder comments)."""
    parser = ET.XMLParser(target=ET.TreeBuilder(insert_comments=True))
    try:
        return ET.parse(path, parser).getroot()
    except ET.ParseError as error:
        raise CatalogError(f'{path}: {error}') from None


STEP = re.compile(r"""^(?P<name>@?[A-Za-z_][\w.-]*|comment\(\))(?P<preds>(?:\[[^\]]*\])*)$""")
PRED = re.compile(r"""\[\s*(?:@(?P<attr>[\w.-]+)\s*=\s*(?P<q>['"])(?P<value>.*?)(?P=q)|\.\s*=\s*(?P<q2>['"])(?P<text>.*?)(?P=q2)|(?P<index>\d+))\s*\]""")


def _steps(sel):
    if not sel.startswith('/'):
        raise CatalogError(f'diff selector {sel!r} is not absolute')
    parts, depth, current = [], 0, ''
    for ch in sel[1:]:
        if ch == '[':
            depth += 1
        elif ch == ']':
            depth -= 1
        if ch == '/' and depth == 0:
            parts.append(current)
            current = ''
        else:
            current += ch
    parts.append(current)
    out = []
    for part in parts:
        m = STEP.match(part)
        if not m:
            raise CatalogError(f'diff selector step {part!r} of {sel!r} is not supported')
        preds = []
        rest = m['preds']
        while rest:
            p = PRED.match(rest)
            if not p:
                raise CatalogError(f'diff selector predicate {rest!r} of {sel!r} is not supported')
            preds.append(('attr', p['attr'], p['value']) if p['attr'] else ('text', None, p['text']) if p['q2'] else ('index', None, int(p['index'])))
            rest = rest[p.end():]
        out.append((m['name'], preds))
    return out


def select(root, sel):
    """Nodes of a (stock subset) diff selector: element steps with [@a='v'], [n] and comment()[. = 'text'],
    a final @attribute. Returns (nodes, attribute or None)."""
    if sel.startswith('//'):   # '//name...': every element of that name (a total conversion's whole-file replace: //gamestarts)
        steps = _steps(sel[1:])
        name, preds = steps[0]
        if preds or name.startswith('@') or name == 'comment()':
            raise CatalogError(f'diff selector {sel!r} is not supported')
        nodes, attribute = [n for n in root.iter(name)], None
    else:
        steps = _steps(sel)
        name, preds = steps[0]
        if name != root.tag or preds:
            return [], None
        nodes, attribute = [root], None
    for index, (name, preds) in enumerate(steps[1:], 1):
        if name.startswith('@'):
            if index != len(steps) - 1 or preds:
                raise CatalogError(f'attribute step must be last in {sel!r}')
            return [n for n in nodes if name[1:] in n.attrib], name[1:]
        found = []
        for node in nodes:
            if name == 'comment()':
                kids = [c for c in node if c.tag is ET.Comment]
            else:
                kids = [c for c in node if c.tag == name]
            for kind, attr, value in preds:
                if kind == 'attr':
                    kids = [c for c in kids if c.get(attr) == value]
                elif kind == 'text':
                    kids = [c for c in kids if (c.text or '') == value]
                else:
                    kids = kids[value - 1:value]
            found += kids
        nodes = found
    return nodes, attribute


def _parent_map(root):
    return {child: parent for parent in root.iter() for child in parent}


def apply_diff(root, diff, source='diff', errors=None):
    """Apply a stock <diff> (add/replace/remove, the subset stock gamestarts and god files use) in place.
    A selector that matches nothing fails unless the operation is silent, as the game logs it. errors: a list to
    collect each failed operation's reason in, the operation skipped (as X4 does: it logs a failed patch operation and
    goes on with the next): a mod's diff; None (the stock files): the first failure raises."""
    if diff.tag != 'diff':
        raise CatalogError(f'{source}: not a diff')
    if errors is None:
        return _apply_ops(root, list(diff), source)
    for op in diff:
        try:
            _apply_ops(root, [op], source)
        except CatalogError as error:
            errors.append(str(error))
    return root


def _apply_ops(root, ops, source):
    for op in ops:
        if op.tag is ET.Comment:
            continue
        sel = op.get('sel')
        if op.tag not in ('add', 'replace', 'remove') or not sel:
            raise CatalogError(f'{source}: unsupported diff operation {op.tag} {sel!r}')
        nodes, attribute = select(root, sel)
        if not nodes:
            if op.get('silent') == 'true':
                continue
            raise CatalogError(f'{source}: {op.tag} {sel!r} matches nothing')
        if len(nodes) > 1:
            raise CatalogError(f'{source}: {op.tag} {sel!r} matches {len(nodes)} nodes')
        node = nodes[0]
        parents = _parent_map(root)
        children = [c for c in op]
        if attribute is not None:
            if op.tag == 'replace':
                node.set(attribute, op.text or '')
            elif op.tag == 'remove':
                del node.attrib[attribute]
            else:
                raise CatalogError(f'{source}: add to attribute {sel!r}')
            continue
        if op.get('type'):
            if op.tag != 'add' or not op.get('type').startswith('@'):
                raise CatalogError(f'{source}: unsupported diff type {op.get("type")!r}')
            node.set(op.get('type')[1:], op.text or '')
            continue
        if op.tag == 'remove':
            parents[node].remove(node)
        elif op.tag == 'replace' and node is root:   # the whole file (//gamestarts): the root keeps its identity
            new = [c for c in children if isinstance(c.tag, str)]
            if len(new) != 1 or new[0].tag != root.tag:
                raise CatalogError(f'{source}: replace {sel!r} of the root needs one <{root.tag}>')
            root.clear()
            root.attrib.update(new[0].attrib)
            root.text = new[0].text
            root.extend(list(new[0]))
        elif op.tag == 'replace':
            parent = parents[node]
            at = list(parent).index(node)
            parent.remove(node)
            for offset, child in enumerate(children):
                parent.insert(at + offset, child)
        else:
            pos = op.get('pos', 'append')
            if pos == 'append':
                node.extend(children)
            elif pos == 'prepend':
                for offset, child in enumerate(children):
                    node.insert(offset, child)
            elif pos in ('after', 'before'):
                parent = parents[node]
                at = list(parent).index(node) + (1 if pos == 'after' else 0)
                for offset, child in enumerate(children):
                    parent.insert(at + offset, child)
            else:
                raise CatalogError(f'{source}: unsupported add position {pos!r}')
    return root


def extensions(root, extra=()):
    """Present stock extension directories under a resolved root, base first."""
    root = Path(root)
    if not (root / BASE).is_dir():
        raise CatalogError(f'{root} has no {BASE}/ directory (expected the resolved per-extension layout)')
    names = [BASE] + [e for e in STOCK_EXTENSIONS + tuple(extra) if (root / e).is_dir()]
    return names


def is_stock(ext):
    return ext == BASE or ext in STOCK_EXTENSIONS


def load_library(libraries, name, extra=(), errors=None):
    """The base library file with every present stock extension's diff applied, and the list of sources.
    errors: a list that collects what of an EXTRA extension's (a mod's) file could not be applied (an unreadable file,
    a file that is no diff, a failed operation), that part skipped as X4 skips it; the stock files stay strict. None:
    the first problem raises, a mod's too."""
    root, sources = None, []
    for ext in extensions(libraries, extra):
        path = Path(libraries) / ext / 'libraries' / name
        if not path.is_file():
            continue
        lenient = errors is not None and not is_stock(ext)
        try:
            tree = parse(path)
        except CatalogError as error:
            if not lenient:
                raise
            errors.append(f'{ext}/libraries/{name}: {error}')
            continue
        if root is None:
            if ext != BASE:
                raise CatalogError(f'{name}: {ext} patches a library the base game does not have')
            root = tree
        elif tree.tag == 'diff':
            apply_diff(root, tree, f'{ext}/libraries/{name}', errors if lenient else None)
        elif lenient:
            errors.append(f'{ext}/libraries/{name} is not a diff (left out)')
            continue
        else:
            raise CatalogError(f'{ext}/libraries/{name} is not a diff')
        sources.append(ext)
    if root is None:
        raise CatalogError(f'{libraries}: no base libraries/{name}')
    return root, sources


def god_entries(libraries, extra=(), errors=None):
    """start id -> world parts the galaxy generator (god.xml) creates only for that start. Each file is scanned
    as it is (a diff adds its stations inside <add>); no diff needs applying for that. errors: as load_library's."""
    out = {}
    for ext in extensions(libraries, extra):
        path = Path(libraries) / ext / 'libraries' / 'god.xml'
        if not path.is_file():
            continue
        try:
            root = parse(path)
        except CatalogError as error:
            if errors is None or is_stock(ext):
                raise
            errors.append(f'{ext}/libraries/god.xml: {error}')
            continue
        parents = _parent_map(root)
        for node in root.iter():
            if node.tag is ET.Comment:
                continue
            start = node.get('gamestart') if node.tag == 'quota' else node.get('ref') if node.tag == 'gamestart' else None
            if not start:
                continue
            owner = node
            while owner in parents and owner.tag in ('quota', 'quotas', 'location'):
                owner = parents[owner]
            if node.tag == 'gamestart':
                parts = [f'god {c.tag} {c.get("id") or c.get("macro") or ""}'.strip() for c in node.iter()
                         if c is not node and c.tag in ('station', 'object', 'ship', 'product')]
                for part in parts or ['god gamestart block']:
                    out.setdefault(start, []).append({'part': part, 'source': f'{ext}/libraries/god.xml'})
                continue
            desc = owner.tag
            for key in ('id', 'owner', 'type', 'race'):
                if owner.get(key):
                    desc += f' {key}={owner.get(key)}'
            out.setdefault(start, []).append({'part': f'god {desc}', 'source': f'{ext}/libraries/god.xml'})
    return out


# ---------------------------------------------------------------- MD keyed on the start

def _cue_path(parents, node):
    names = []
    while node is not None:
        if node.tag in ('cue', 'library') and node.get('name'):
            names.append(node.get('name'))
        node = parents.get(node)
    return '.'.join(reversed(names))


def _effects(node):
    """Action tags in a cue subtree that are not structure or logging (sorted, unique)."""
    out = set()
    for e in node.iter():
        if not isinstance(e.tag, str) or e.tag in MD_STRUCTURE or e.tag.startswith('event_') or e.tag.startswith('check_'):
            continue
        out.add(e.tag)
    return out


def _uncover(cue):
    """A start cue whose only effect is the stock map uncover with literal lists: the explicit part, else None."""
    effects = _effects(cue)
    if effects - {'run_actions'}:
        return None
    runs = [e for e in cue.iter('run_actions')]
    if len(runs) != 1 or runs[0].get('ref') != UNCOVER:
        return None
    values = {}
    for e in cue.iter('set_value'):
        values[e.get('name')] = e.get('exact') or ''
    params = {}
    for p in runs[0].findall('param'):
        name, value = p.get('name'), p.get('value') or ''
        if name not in UNCOVER_PARAMS:
            return None
        params[name] = values.get(value, value) if value.startswith('$') else value
    sectors = MACRO_REF.findall(params.get('InitialMap', ''))
    if not sectors or len(params.get('InitialMap', '').split(',')) != len(sectors):
        return None
    station = params.get('UncoverStationFaction')
    faction = None
    if station is not None:
        m = FACTION_REF.fullmatch(station.strip())
        if not m:
            return None
        faction = m[1]
    yards = params.get('UncoverShipyardsAndWharfs')
    if yards not in (None, 'true', 'false'):
        return None
    ordered = []
    for s in sectors:
        if s not in ordered:
            ordered.append(s)
    return {'sectors': ordered, 'station_faction': faction, 'shipyards': yards == 'true'}


def md_keys(scripts, extra=(), errors=None):
    """start id -> cues (MD) or scripts (AI) that run only for that start: {source, cue, how, effects, uncover}.
    Keyed means a cue with module="<id>" (the whole subtree) or a player.module == '<id>' test (its cue).
    errors: as load_library's (a mod's unreadable script is left out)."""
    out = {}
    for ext in extensions(scripts, extra):
        for kind in ('md', 'aiscripts'):
            directory = Path(scripts) / ext / kind
            for path in sorted(directory.glob('*.xml')) if directory.is_dir() else ():
                try:
                    root = parse(path)
                except CatalogError as error:
                    if errors is None or is_stock(ext):
                        raise
                    errors.append(f'{ext}/{kind}/{path.name}: {error}')
                    continue
                if root.tag not in ('mdscript', 'aiscript'):
                    continue
                for start, entry in _keyed(root):
                    out.setdefault(start, []).append(dict(entry, source=f'{ext}/{kind}/{path.name}'))
    return out


def _keyed(root):
    parents = _parent_map(root)
    keyed, seen = [], set()
    for node in root.iter():
        if not isinstance(node.tag, str):
            continue
        module = node.get('module') if node.tag in ('cue', 'mdscript') else None
        if module and module not in ('true', 'none'):
            keyed.append((module, node, 'module'))
        for value in node.attrib.values():
            for start in MODULE_TEST.findall(value):
                cue = node
                while cue is not None and cue.tag not in ('cue', 'library'):
                    cue = parents.get(cue)
                keyed.append((start, cue if cue is not None else root, 'test'))
    for start, cue, how in keyed:
        if (start, id(cue)) in seen:
            continue
        seen.add((start, id(cue)))
        yield start, {'cue': _cue_path(parents, cue) or root.get('name'), 'how': how, 'effects': sorted(_effects(cue)),
                      'uncover': _uncover(cue) if how == 'module' else None,
                      'script': root.get('name') if root.tag == 'mdscript' else None,
                      'gate': _story_gate(cue) if how == 'module' and cue is not root else None}


def _story_gate(cue):
    """How a module cue starts: 'signal' when its conditions are one event_cue_signalled or event_cue_completed of
    another cue (every stock start script's Start cue: md.Setup.GameStart or the extension's shared setup cue), which a
    per-player story replaces by its own signal; None for anything else."""
    conditions = cue.find('conditions')
    events = [c for c in conditions if isinstance(c.tag, str)] if conditions is not None else []
    if len(events) == 1 and events[0].tag in ('event_cue_signalled', 'event_cue_completed') and events[0].get('cue'):
        return 'signal'
    return None


# ---------------------------------------------------------------- one start

def _num(text, what):
    try:
        value = float(text)
    except (TypeError, ValueError):
        raise CatalogError(f'{what}: {text!r} is not a number') from None
    return value


def _equipment_mods(modification):
    """The equipment mod wares of a <modification><equipment><engine ware=".."/>...</equipment></modification>, in
    order, or None for any other shape (the stock form of a start ship's mods)."""
    children = [c for c in modification if isinstance(c.tag, str)]
    if modification.attrib or len(children) != 1 or children[0].tag != 'equipment' or children[0].attrib:
        return None
    wares = []
    for mod in children[0]:
        if not isinstance(mod.tag, str):
            continue
        if set(mod.attrib) != {'ware'} or any(isinstance(c.tag, str) for c in mod):
            return None
        wares.append(mod.get('ware'))
    return wares


def _ship_parts(ship):
    """The start ship's parts beside its loadout: (paint, equipment mods, crew, what this reader does not know). The
    paint is presentation; the mods and the crew go onto a slot's hull (X4's add_equipment_mods and create_ship's
    people ref, as the stock start scripts use them)."""
    paint = None
    mods = []
    people = None
    extra = []
    for child in ship:
        if not isinstance(child.tag, str) or child.tag == 'loadout':
            continue
        own = [c for c in child if isinstance(c.tag, str)]
        if child.tag == 'modification' and set(child.attrib) == {'paint'} and not own and paint is None:
            paint = child.get('paint')
        elif child.tag == 'modification' and _equipment_mods(child) is not None:
            mods += _equipment_mods(child)
        elif child.tag == 'people' and len(child.attrib) == 1 and set(child.attrib) <= {'people', 'ref'} and not own \
                and people is None:
            people = child.get('people') or child.get('ref')
        elif child.tag == 'people' and 'fillpercent' in child.attrib and set(child.attrib) <= {'people', 'ref', 'fillpercent'} \
                and not own and people is None:
            # the custom game start editor's form (a game mod's starts are made with it): a people ref with its fill
            people = child.get('people') or child.get('ref') or ''
            fill = _num(child.get('fillpercent'), 'people fillpercent')
            if not 0 <= fill <= 100:
                extra.append('ship people fillpercent out of 0..100')
            people = (people, round(fill, 4))
        else:
            extra.append(f'ship {child.tag}')
    return paint, mods, people, extra


LOADOUT_GROUPS = ('shields', 'turrets')   # a loadout's <groups>: equipment by connection group (the editor's form)
CREW_ROLES = re.compile(r'[a-z]{1,32}')


def _ship(ship):
    loadout = ship.find('loadout')
    equipment, ammunition, software, thrusters, extra = [], {}, [], [], []
    groups, units, crew = [], {}, []
    loadout_ref = None
    if loadout is not None:
        if loadout.get('ref'):
            # a library loadout (libraries/loadouts.xml of the start's extension): X4's create_ship takes it by name
            loadout_ref = loadout.get('ref')
            if set(loadout.attrib) != {'ref'} or any(isinstance(c.tag, str) for c in loadout):
                extra.append(f'loadout ref {loadout_ref} with entries of its own')
        for child in loadout:
            if not isinstance(child.tag, str):
                continue
            if child.tag == 'macros':
                for m in child:
                    if isinstance(m.tag, str):
                        if m.tag not in ('engine', 'weapon', 'shield', 'turret'):
                            raise CatalogError(f'loadout macro kind {m.tag!r}')
                        equipment.append({'kind': m.tag, 'macro': m.get('macro'), 'path': m.get('path')})
            elif child.tag == 'ammunition':
                for a in child:
                    if isinstance(a.tag, str):
                        into = units if a.tag == 'unit' else ammunition   # drones are <unit> entries (create_loadout's own)
                        into[a.get('macro')] = into.get(a.get('macro'), 0) + int(a.get('exact', '1'))
            elif child.tag == 'groups':
                for g in child:
                    if not isinstance(g.tag, str):
                        continue
                    if g.tag not in LOADOUT_GROUPS or not g.get('macro') or not g.get('group'):
                        extra.append(f'loadout groups {g.tag}')
                        continue
                    groups.append({'kind': g.tag, 'macro': g.get('macro'), 'group': g.get('group'),
                                   'exact': int(g.get('exact', '1'))})
            elif child.tag == 'crew':
                for c in child:
                    if not isinstance(c.tag, str):
                        continue
                    if c.tag != 'crew' or not CREW_ROLES.fullmatch(c.get('role') or ''):
                        extra.append(f'loadout crew {c.tag}')
                        continue
                    crew.append({'role': c.get('role'), 'exact': int(c.get('exact', '0'))})
            elif child.tag == 'software':
                software += [s.get('ware') for s in child if isinstance(s.tag, str)]
            elif child.tag == 'virtualmacros':
                thrusters += [t.get('macro') for t in child if isinstance(t.tag, str)]
            else:
                extra.append(f'loadout {child.tag}')
    paint, mods, people, unknown = _ship_parts(ship)
    fill = None
    if isinstance(people, tuple):
        people, fill = people
        people = people or None
    return {'macro': ship.get('macro'), 'equipment': equipment, 'ammunition': ammunition, 'software': software,
            'thrusters': thrusters, 'loadout_ref': loadout_ref, 'mods': mods, 'people': people, 'paint': paint,
            'groups': groups, 'units': units, 'crew': crew, 'people_fill': fill,
            'unsupported': extra + unknown}


PROPERTY_ID = re.compile(r'[A-Za-z0-9_]{1,96}')   # also an MD table key of the capture's copies
NAME_MACRO = re.compile(r'[a-z][a-z0-9_]{0,95}')
COUNT = re.compile(r'(\d{1,4})(m)?')   # an editor count; '1m' (After the Fall's) reads as X4's number with a unit: 1


def _count(text, what):
    m = COUNT.fullmatch((text or '1').strip())
    if not m or not 1 <= int(m[1]) <= 200:
        raise CatalogError(f'{what}: count {text!r} (1..200)')
    return int(m[1])


def _place(node, what):
    """{sector, x, y, z} of a property entry's <location sector=...><position .../></location> (no position: None)."""
    loc = node.find('location')
    if loc is None and node.tag == 'ship':   # no location: X4 puts it beside the player's ship (the copy: beside slot k's)
        return {'sector': None, 'position': None}
    if loc is None or not loc.get('sector') or set(loc.attrib) - {'sector'}:
        raise CatalogError(f'{what}: a location naming its sector (and nothing else) is needed')
    pos = loc.find('position')
    place = {'sector': loc.get('sector'), 'position': None}
    if pos is not None:
        place['position'] = [int(round(_num(pos.get(a, '0'), f'{what} position'))) for a in 'xyz']
    return place


SKILL_TYPES = ('boarding', 'engineering', 'management', 'morale', 'piloting')
SKILL_MAX = 15   # X4's skill scale (the save's and the editor's numbers: a start's value 8 is a saved 8)


def _skills(node, what):
    """{type: value} of an editor-form person (<manager> / <pilot>): <skills><skill type=... value=.../></skills>. Only
    the skills the start gives a value; a skill named without one is X4's own pick (the copy's person keeps its own)."""
    out = {}
    if node is None:
        return out
    for part in node:
        if not isinstance(part.tag, str):
            continue
        if part.tag != 'skills' or part.attrib:
            raise CatalogError(f'{what}: part {part.tag}')
        for skill in part:
            if not isinstance(skill.tag, str):
                continue
            kind = skill.get('type')
            if skill.tag != 'skill' or kind not in SKILL_TYPES or set(skill.attrib) - {'type', 'value'}:
                raise CatalogError(f'{what}: skill {skill.tag} {dict(skill.attrib)}')
            if skill.get('value') is not None:
                value = _num(skill.get('value'), f'{what} skill {kind}')
                if value != int(value) or not 0 <= value <= SKILL_MAX:
                    raise CatalogError(f'{what}: skill {kind} value {skill.get("value")!r} (0..{SKILL_MAX})')
                out[kind] = int(value)
    return out


def _property(node):
    """A start's <player><property> (the custom game start editor's form): {'stations': [...], 'ships': [...]} with
    each entry's own parts, or CatalogError naming what this reader does not know. A station: macro, its construction
    plan by name, its place, its manager's skills with a value; a ship: macro, count, commander (another entry's id),
    place, loadout (as the player ship's), crew (people ref and fill), its pilot's skills with a value."""
    stations, ships = [], []
    for entry in node:
        if not isinstance(entry.tag, str):
            continue
        what = f"property {entry.tag} {entry.get('id')}"
        if entry.tag not in ('station', 'ship') or not PROPERTY_ID.fullmatch(entry.get('id') or ''):
            raise CatalogError(f'{what}: not a station or ship with an id')
        if not NAME_MACRO.fullmatch(entry.get('macro') or ''):
            raise CatalogError(f'{what}: macro {entry.get("macro")!r}')
        if entry.tag == 'station':
            if set(entry.attrib) - {'id', 'macro'}:
                raise CatalogError(f'{what}: attributes {sorted(set(entry.attrib) - {"id", "macro"})}')
            plan = entry.find('construction')
            if plan is None or not PROPERTY_ID.fullmatch(plan.get('ref') or '') or set(plan.attrib) != {'ref'}:
                raise CatalogError(f'{what}: a construction plan by name (construction ref=...) is needed')
            for part in entry:
                if isinstance(part.tag, str) and part.tag not in ('location', 'construction', 'manager'):
                    raise CatalogError(f'{what}: part {part.tag}')
            place = _place(entry, what)
            if place['position'] is None:
                raise CatalogError(f'{what}: a station needs its position')
            stations.append({'id': entry.get('id'), 'macro': entry.get('macro'), 'plan': plan.get('ref'), **place,
                             'manager_skills': _skills(entry.find('manager'), f'{what} manager')})
            continue
        if set(entry.attrib) - {'id', 'macro', 'count', 'commander', 'name'}:
            raise CatalogError(f'{what}: attributes {sorted(set(entry.attrib) - {"id", "macro", "count", "commander", "name"})}')
        ship = _ship(entry)
        # its location is read below; its <pilot>: the capture's own pilot with the skills the start gives a value
        rest = [u for u in ship.pop('unsupported') if u not in ('ship location', 'ship pilot')]
        if rest or ship['loadout_ref'] or ship['mods']:
            raise CatalogError(f'{what}: parts this reader does not know: ' + '; '.join(rest or ['library loadout or mods']))
        if ship['people'] is not None and not PROPERTY_ID.fullmatch(ship['people']):
            raise CatalogError(f'{what}: people {ship["people"]!r}')
        ships.append({'id': entry.get('id'), 'count': _count(entry.get('count'), what), 'commander': entry.get('commander'),
                      **_place(entry, what), **{k: v for k, v in ship.items() if k not in ('paint', 'loadout_ref', 'mods')},
                      'pilot_skills': _skills(entry.find('pilot'), f'{what} pilot')})
    ids = {e['id'] for e in stations + ships}
    if len(ids) != len(stations) + len(ships):
        raise CatalogError('property: two entries with one id')
    for s in ships:
        if s['commander'] and s['commander'] not in ids:
            raise CatalogError(f"property ship {s['id']}: commander {s['commander']} is no entry of the start")
    return {'stations': stations, 'ships': ships}


def describe(start, god=(), md=()):
    """Every part of one start, split into player-level and world-level, plus presentation-only parts."""
    sid = start.get('id')
    rec = {'id': sid, 'tags': sorted((start.get('tags') or '').split()), 'debug': start.get('debug') == 'true',
           'player': {}, 'world': [], 'presentation': [], 'unknown': [], 'refused': []}
    for tag in rec['tags']:
        if tag in REFUSED_TAGS:
            rec['refused'].append(REFUSED_TAGS[tag])
    if rec['debug']:
        rec['refused'].append('debug start')
    if sid.startswith(('test_', 'scenario_')) or sid in ('default', 'thevoid', 'testbed1'):
        rec['refused'].append('test or Timelines scenario start')
    if sid in CUTSCENE_STARTS:
        rec['refused'].append(CUTSCENE_REASON)
    player = rec['player']
    for child in start:
        if not isinstance(child.tag, str):
            continue
        tag = child.tag
        if tag in ('info', 'cutscene', 'intro', 'type', 'loadingscreen', 'extension', 'unlock'):
            rec['presentation'].append(tag)
        elif tag == 'location':
            galaxy = child.get('galaxy')
            if not galaxy:
                rec['refused'].append('location without a galaxy')
            rec['galaxy'] = galaxy or MAIN_GALAXY
            loc = {'zone': child.get('zone'), 'sector': child.get('sector')}
            pos, rot = child.find('position'), child.find('rotation')
            if pos is not None:
                loc['position'] = [_num(pos.get(a, '0'), f'{sid} position') for a in 'xyz']
            if rot is not None:
                loc['yaw'] = _num(rot.get('yaw', '0'), f'{sid} yaw')
            kind = 'space'
            if child.get('station') or child.get('room'):
                kind = 'docked'
                if child.get('faction') == 'player':
                    rec['world'].append(f"player-owned station {child.get('station')} (location)")
            inner = child.find('player')
            if (inner is not None and inner.get('disembarked') == 'true') or child.find('interior') is not None:
                kind = 'on_foot'
            loc['kind'] = kind
            for key in ('equipmentdock', 'station', 'room'):
                if child.get(key):
                    loc[key] = child.get(key)
            player['location'] = loc
        elif tag == 'player':
            player['money'] = int(_num(child.get('money', '0'), f'{sid} money'))
            player['character'] = child.get('macro')
            for part in child:
                if not isinstance(part.tag, str):
                    continue
                if part.tag == 'ship':
                    player['ship'] = _ship(part)
                    rec['unknown'] += player['ship'].pop('unsupported')
                    if player['ship']['paint']:
                        rec['presentation'].append('ship paint')
                elif part.tag == 'inventory':
                    inv = {}
                    for w in part:
                        if isinstance(w.tag, str):
                            inv[w.get('ware')] = inv.get(w.get('ware'), 0) + int(w.get('amount', '1'))
                    player['inventory'] = inv
                elif part.tag in ('blueprints', 'research'):
                    player[part.tag] = [w.get('ware') for w in part if isinstance(w.tag, str)]
                elif part.tag == 'encyclopedia':
                    player['encyclopedia'] = [(e.get('type'), e.get('ref')) for e in part if isinstance(e.tag, str)]
                elif part.tag in ('theme', 'timeline'):
                    rec['presentation'].append(f'player {part.tag}')
                elif part.tag == 'knownspace':
                    rec['world'].append('known space (player/knownspace)')
                    player['known_space'] = [s.get('sector') for s in part
                                             if isinstance(s.tag, str) and NAME_MACRO.fullmatch(s.get('sector') or '')]
                elif part.tag == 'knownobjects':   # map knowledge of objects: not copied (the shared map keeps the host's)
                    rec['world'].append('known objects (player/knownobjects)')
                elif part.tag == 'property':
                    # stations and further ships (the editor's form): world parts of the start (X4 makes them for slot 1);
                    # a slot 2..N that takes the start gets its own copy of them (COPIES, native_gate_session_start)
                    try:
                        player['property'] = _property(part)
                        own = player['property']
                        rec['world'].append(f"player property ({len(own['stations'])} stations, "
                                            f"{sum(s['count'] for s in own['ships'])} ships)")
                    except CatalogError as error:
                        rec['unknown'].append(f'player property: {error}')
                else:
                    rec['unknown'].append(f'player {part.tag}')
        elif tag == 'universe':
            for part in child:
                if not isinstance(part.tag, str):
                    continue
                if part.tag == 'factions':
                    for sub in part:
                        if not isinstance(sub.tag, str):
                            continue
                        if sub.tag != 'relations':
                            rec['world'].append(f'universe factions {sub.tag}')
                            continue
                        for r in sub:
                            if not isinstance(r.tag, str):
                                continue
                            a, b = r.get('faction'), r.get('otherfaction')
                            value = _num(r.get('relation'), f'{sid} relation')
                            if 'player' in (a, b) and a != b:
                                other = b if a == 'player' else a
                                player.setdefault('reputation', {})[other] = value
                            else:
                                rec['world'].append(f'relation {a}/{b} {r.get("relation")}')
                elif part.tag in ('god', 'jobs', 'masstraffic'):
                    if part.get('enabled') == 'false':
                        rec['world'].append(f'universe {part.tag} disabled')
                    elif part.attrib or len(part):
                        rec['world'].append(f'universe {part.tag} settings')
                else:
                    rec['world'].append(f'universe {part.tag}')
        elif tag in ('custom', 'budget'):
            rec['world'].append(f'custom editor {tag} (stories, known space, people, stations)')
        else:
            rec['unknown'].append(tag)
    for g in god:
        rec['world'].append(f"{g['part']} ({g['source']})")
    rec['rebuild'] = []
    for cue in md:
        where = f"MD {cue['source']} {cue['cue']}"
        if cue['uncover']:
            rec['rebuild'].append({'part': 'map uncover', 'source': where, **cue['uncover']})
        elif cue['effects']:
            rec['world'].append(f"{where} ({cue['how']}): {', '.join(cue['effects'][:8])}{' ...' if len(cue['effects']) > 8 else ''}")
        else:
            rec['presentation'].append(f'{where} (no effect)')
    return rec


def classify(rec):
    """(class, reasons): a/b/c by world parts, '-' for refused starts. Unknown parts are world parts here:
    whatever this reader cannot name cannot be applied per player."""
    if rec['refused']:
        return '-', list(rec['refused'])
    blocking = list(rec['world']) + [f'unknown part {u}' for u in rec['unknown']]
    if blocking:
        return 'b', blocking
    if rec['rebuild']:
        return 'c', [f"rebuilt: {r['part']} ({r['source']})" for r in rec['rebuild']]
    return 'a', []


def galaxy_of(rec):
    """The galaxy macro a start places the player in (MAIN_GALAXY when its record names none)."""
    return rec.get('galaxy') or MAIN_GALAXY


def per_player_refusal(rec, klass=None, world=False, galaxy=None):
    """None when slot k may take this start in a shared session; else the reason (start id and blocking parts).
    world: the ship-only form (module text): a class b start's world-level parts are left out by the caller's own word,
    and a place may be a sector position instead of a zone. galaxy: the session's galaxy (the galaxy of the host's
    start, galaxy_of; None: MAIN_GALAXY): a start of another galaxy is refused."""
    klass = klass or classify(rec)[0]
    reasons = classify(rec)[1]
    if klass == '-' or (klass == 'b' and not world):
        return f"start {rec['id']} is class {klass}: " + '; '.join(reasons)
    session_galaxy = galaxy or MAIN_GALAXY
    if galaxy_of(rec) != session_galaxy:
        return f"start {rec['id']}: another galaxy than the host's ({galaxy_of(rec)}; the host's: {session_galaxy})"
    if klass == 'b' and rec['unknown']:
        return f"start {rec['id']}: parts this reader does not know: " + '; '.join(rec['unknown'])
    loc = rec['player'].get('location', {})
    near = world and loc.get('kind') in NEAR_KINDS and bool(loc.get('zone'))   # its ship in space near the start's zone
    centre = world and sector_centre(loc)                                     # a sector alone: near its centre
    if loc.get('kind') != 'space' and not near:
        return f"start {rec['id']}: player starts {loc.get('kind', 'without a location')} (slot ships start in space)"
    if 'ship' not in rec['player']:
        return f"start {rec['id']}: no player ship"
    if SPACESUIT.search(rec['player']['ship']['macro'] or ''):
        return f"start {rec['id']}: the player starts in a spacesuit (slot ships are ships)"
    if not loc.get('zone') and not (world and loc.get('sector') and loc.get('position')) and not centre:
        return f"start {rec['id']}: location without a zone" + (' or a sector position' if world else '')
    return None


def sector_centre(loc):
    """A start in space whose location names a sector and nothing else (the custom game starts: the editor picks the
    sector, X4 the spot): a slot's hull goes to a safe position near that sector's centre."""
    return loc.get('kind') == 'space' and bool(loc.get('sector')) and not loc.get('zone') and not loc.get('position')


def base_form(rec):
    """How the session capture takes this start as the session's own start: 'space' (the player's ship is warped to
    the fixture's place); 'docked' (the start puts the player inside a station with its start ship: in its seat, or
    standing beside it in a docking bay, as the intro start's location places the player in the bay room); 'seat'
    (the player stands on a station and its start script makes it a ship docked there, SEATED_STARTS). For both the
    capture seats the player in that ship when it is not in it yet and undocks it with X4's own undock: the session
    starts in open space just outside the start's station, the fixture beside it (a session cannot begin docked: the
    gate's first pass needs X4's player controller in flight). None for any other start."""
    loc = rec['player'].get('location', {})
    ship = rec['player'].get('ship')
    if loc.get('kind') == 'space' and ship:
        return 'space'
    if loc.get('kind') == 'docked' and ship:
        return 'docked'
    if loc.get('kind') == 'on_foot' and rec['id'] in SEATED_STARTS:
        # 'foot' (the default since 15 Dec): the player stays where X4 put it, on foot beside that ship, and the ship is
        # slot 1's (the capture finds it and names it in the save; the gate's walking start, as a continue of a save with
        # player 1 on foot). 'seat' (X4LS_START_SEAT=1): the form before, seated in the ship and undocked.
        return 'seat' if os.environ.get('X4LS_START_SEAT') == '1' else 'foot'
    if loc.get('kind') == 'on_foot' and not ship and (loc.get('zone') or loc.get('sector')):
        # 'shipless' (15 Dec: Queen's Herald, Stranded, Boso): the player owns no ship at the start; it walks where X4
        # put it (a briefing room aboard another faction's ship, a cell, its headquarters) until it sits down in a ship,
        # which then becomes slot 1's (the gate's shipless walking start: slot 1's saved ID is SHIPLESS_SHIP).
        return 'shipless'
    return None


# Slot 1's saved ID in a shipless session: the late-hull placeholder of slot 1 (launcher milestone.LATE_HULL_BASE + 1),
# which no save object holds; the gate (pilot_native pass_apply, pilot_foot starts_latch) knows it by this value.
SHIPLESS_SHIP = '7f4c415445000001'


def session_base_refusal(rec):
    """None when the start can be the session's own start (the snapshot capture: player in a ship in open space of
    the start's galaxy, fixture spawned next to it)."""
    klass, reasons = classify(rec)
    if klass == '-':
        return f"start {rec['id']} is refused: " + '; '.join(reasons)
    loc = rec['player'].get('location', {})
    if base_form(rec) is None:
        return (f"start {rec['id']}: the snapshot capture needs the player in a ship (in space or docked) or a ship of its "
                f"start to seat it in ({loc.get('kind', 'no location')})")
    if 'ship' in rec['player'] and SPACESUIT.search(rec['player']['ship']['macro'] or ''):
        return f"start {rec['id']}: the player starts in a spacesuit (the capture's fixture needs a ship)"
    return None


def hostable(rec, mode='coop'):
    """None when a hosted game can have this start (slot 1 = the session base, slots 2..N its ship-only form beside it,
    launcher hoststarts.table); else the plain reason why not yet. The one call besides classify() that the start finder
    of mods (modstart lane) uses. mode: coop or factions (the same rule today)."""
    if mode not in ('coop', 'factions'):
        return f'mode {mode!r}'
    # a start of any galaxy: the session's galaxy follows it, so its slots 2..N are checked in that galaxy
    return session_base_refusal(rec) or per_player_refusal(rec, world=True, galaxy=galaxy_of(rec))


# X4 gives the player of every new game more than its start's <player> lists: the stock setup script's grant cue (signalled
# at every game start) adds blueprints and research of its own, except for the starts it names and, when it says so, the
# scenario starts (every one of them 'nosave'). Measured 18 Dec (players' own-company games): X4's player held its start's
# 17 blueprints + 8 and 1 research more, slots 2..N the start's 17 alone. Read from the game data at session setup (never
# copied into git), so a game version that changes the grant changes the kits with it.
DEFAULT_GRANTS_FILE = ('base', 'md', 'setup.xml')
DEFAULT_GRANTS_CUE = 'EnableVentures'
_GRANT_WARE = re.compile(r'\bware\.([A-Za-z0-9_]+)')
_GRANT_EXCEPT = re.compile(r"player\.module\s*!=\s*'([A-Za-z0-9_]+)'")


def default_grants(scripts):
    """{'blueprints', 'research', 'except', 'scenario'} of the stock grant cue under the scripts root; all empty when the
    file or the cue is not there (synthetic catalogs, another game version)."""
    none = {'blueprints': [], 'research': [], 'except': [], 'scenario': False}
    path = Path(scripts).joinpath(*DEFAULT_GRANTS_FILE)
    try:
        root = ET.parse(path).getroot()
    except (OSError, ET.ParseError):
        return none
    cue = next((c for c in root.iter('cue') if c.get('name') == DEFAULT_GRANTS_CUE), None)
    if cue is None:
        return none
    blueprints, research, excepted, scenario = [], [], [], False
    for el in cue.iter():
        if el.tag == 'add_blueprints':
            blueprints += _GRANT_WARE.findall(el.get('wares') or '')
        elif el.tag == 'add_research':
            research += _GRANT_WARE.findall(el.get('ware') or '')
        elif el.tag in ('do_if', 'do_elseif', 'check_value'):
            value = el.get('value') or ''
            excepted += _GRANT_EXCEPT.findall(value)
            scenario = scenario or 'isscenario' in value
    return {'blueprints': sorted(set(blueprints)), 'research': sorted(set(research)), 'except': sorted(set(excepted)),
            'scenario': scenario}


class Catalog:
    """Every stock start of one game data set."""

    def __init__(self, libraries, scripts, extra=()):
        self.libraries, self.scripts = Path(libraries), Path(scripts)
        self.extra = tuple(extra)
        self._origins = None
        # problems: what of a mod's data X4 would skip and this catalog skips too (a failed diff operation, an unreadable
        # file); broken: {start id: why} for a start whose definition this catalog cannot read (listed, never hosted).
        # The stock data stays strict: a problem there raises as before.
        self.problems = []
        self.broken = {}
        root, self.sources = load_library(libraries, 'gamestarts.xml', extra, self.problems)
        # the New Game menu's groups (<groups><group group="N" name=...> of the game, <group id=...> of a mod): a start
        # of another group (the developers' tests) is not in X4's own menu
        groups = root.find('groups')
        self.menu_groups = {key for g in (groups if groups is not None else ()) if isinstance(g.tag, str)
                            for key in (g.get('group'), g.get('id')) if key}
        self.god = god_entries(libraries, extra, self.problems)
        self.md = md_keys(scripts, extra, self.problems)
        self.starts = {}
        for g in root.findall('gamestart'):
            sid = g.get('id')
            if not sid or sid in self.starts:
                if self.extra and sid:
                    self.problems.append(f'gamestart id {sid!r} repeated (the first one kept)')
                    continue
                raise CatalogError(f'gamestart id {sid!r} missing or repeated')
            self.starts[sid] = g
        self.records = {}
        for sid, g in self.starts.items():
            try:
                self.records[sid] = describe(g, self.god.get(sid, ()), self.md.get(sid, ()))
            except Exception as error:   # a mod's start of a shape this reader does not know: listed with the reason
                if not self.extra:
                    raise
                self.broken[sid] = f'its definition could not be read ({type(error).__name__}: {error})'[:200]
        orphans = sorted(set(self.god) - set(self.starts))
        self.orphans = orphans   # god.xml entries keyed to a start id that does not exist (logged by the report)

    def origins(self):
        """{start id: the extension that brings it}: BASE for the base game's and the stock extensions' starts, else the
        extra extension (a mod: mods.py) whose gamestarts diff adds it, found by loading the library with the extra
        extensions one more at a time (each in the load order, so a diff that needs an earlier one still applies)."""
        if self._origins is None:
            origins = {}
            present = [e for e in self.extra if (self.libraries / e).is_dir()]
            for count in range(len(present) + 1):
                root, _ = load_library(self.libraries, 'gamestarts.xml', present[:count], [])
                for g in root.findall('gamestart'):
                    origins.setdefault(g.get('id'), present[count - 1] if count else BASE)
            self._origins = origins
        return self._origins

    MENU_HIDDEN_TAGS = frozenset(('tutorial', 'nosave', 'timelineshub', 'stationdesigner'))

    def in_menu(self, sid):
        """Whether X4's own New Game menu lists this start: its group is one of the menu's and no tag puts it elsewhere
        (the tutorials, the Timelines hub, the station designer)."""
        g = self.starts.get(sid)
        if g is None or g.get('group') not in self.menu_groups:
            return False
        return not (set((g.get('tags') or '').split()) & self.MENU_HIDDEN_TAGS)

    def record(self, sid):
        if sid not in self.records:
            raise CatalogError(f'unknown gamestart {sid!r}')
        return self.records[sid]

    def defaults(self, sid):
        """{'blueprints': [...], 'research': [...]}: what X4 gives the player of a new game on start sid beyond the start's
        own <player> lists (default_grants: the stock setup script's grant to every new game). X4 gives it to its own
        player (slot 1) only; a slot 2..N with a company of its own gets it with its kit (slot_kit defaults)."""
        if not hasattr(self, '_defaults'):
            self._defaults = default_grants(self.scripts)
        grants = self._defaults
        g = self.starts.get(sid)
        tags = set(((g.get('tags') if g is not None else '') or '').split())
        if not grants['blueprints'] and not grants['research'] or sid in grants['except'] \
                or (grants['scenario'] and 'nosave' in tags):
            return {'blueprints': [], 'research': []}
        return {'blueprints': list(grants['blueprints']), 'research': list(grants['research'])}

    def standings(self):
        """{faction: standing} of X4's own player toward every other faction of this game data at a new game, before a
        start's list changes any (libraries/factions.xml with the extensions' changes; 0 where neither side names the
        other). Without the factions X4 locks (no script changes theirs: the pool companies' library has them). A company
        of its own gets these with its start (slot_kit): it had player 1's, whose start had changed them (28 Dec)."""
        if not hasattr(self, '_standings'):
            root = None
            for ext in extensions(self.libraries, self.extra):
                path = self.libraries / ext / 'libraries' / 'factions.xml'
                if not path.is_file():
                    continue
                try:
                    tree = parse(path)
                    if root is None and ext == BASE:
                        root = tree
                    elif root is not None:   # a DLC's change of another DLC's faction finds nothing without it: left out, as X4 does
                        apply_diff(root, tree, f'{ext}/libraries/factions.xml', [])
                except CatalogError as error:
                    self.problems.append(str(error))
            self._standings = standings_of(root)
        return dict(self._standings)

    def story(self, sid):
        """The start's own story script, or None: the one root cue 'Start' with module="<id>" of an MD file gs_*.xml
        whose only condition is another cue's signal (every stock start has this shape). A per-player story
        (native_gate_session_start.py story_files) runs an instance of that cue for the slot that took the start."""
        own = [c for c in self.md.get(sid, ()) if c['how'] == 'module' and c['cue'] == STORY_CUE and c.get('script')
               and c.get('gate') == 'signal' and re.fullmatch(r'[a-z0-9_]+/md/gs_[a-z0-9_]+\.xml', c['source'])
               and re.fullmatch(r'[A-Za-z][A-Za-z0-9_]*', c['script'])]
        if len(own) != 1:
            return None
        extension, _, name = own[0]['source'].split('/')
        return {'extension': extension, 'file': name, 'script': own[0]['script'], 'cue': STORY_CUE}

    def story_states(self, sid):
        """{story ref: state} the start sets for the game it begins (<universe><stories><story ref= state=>: what X4's
        scripts read as gamestart.storystate.<ref>, e.g. story_hq_boso for a start that comes with the headquarters and its
        mentor). X4 reads them for its own player alone; a slot 2..N that takes the start gets the stories they name as
        its own copies (native_gate_plot_copies.py hq_entry). {} for a start without them or one this catalog lacks."""
        g = self.starts.get(sid)
        out = {}
        for story in (g.findall('universe/stories/story') if g is not None else ()):
            ref, state = story.get('ref'), story.get('state')
            if ref and re.fullmatch(r'[a-z][a-z0-9_]*', ref) and state is not None and re.fullmatch(r'-?[0-9]+', state.strip()):
                out[ref] = int(state)
        return out

    def story_scripts(self, sid):
        """The MD scripts that are the start's own story, in name order: every script with a cue module="<id>" (X4 runs
        that cue only in a game begun with this start). On 9.00: the start script itself (GS_Terran1, GS_DLC_Mini_02, ...)
        and, for the Teladi start x4ep1_gamestart_dlc_mini_02, Story_Unbihexium ("The Envoy": its GS_Case begins the story
        for that start; its calls come from there). A script that only tests player.module is not one (the stories of
        other starts that leave something out for this one: Story_Boron, Story_Thefan for the Terran cadet)."""
        return sorted({c['script'] for c in self.md.get(sid, ()) if c['how'] == 'module' and c.get('script')
                       and re.fullmatch(r'[a-z0-9_]+/md/[a-z0-9_.]+\.xml', c['source'])
                       and re.fullmatch(r'[A-Za-z][A-Za-z0-9_]*', c['script'])})

    def rows(self):
        out = []
        for sid, rec in sorted(self.records.items()):
            klass, reasons = classify(rec)
            out.append({'id': sid, 'class': klass, 'reasons': reasons, 'base': session_base_refusal(rec),
                        'per_player': per_player_refusal(rec, klass), 'ship_only': per_player_refusal(rec, klass, world=True),
                        'player': rec['player'], 'rebuild': rec['rebuild'], 'story': self.story(sid) if klass == 'b' else None,
                        'presentation': rec['presentation']})
        return out


def zone_sector(zone):
    """Sector macro of a stock zone macro (zoneNNN_cluster_X_sectorY_macro -> cluster_X_sectorY_macro)."""
    m = re.fullmatch(r'zone\d+_(cluster_\d+_sector\d+_macro)', zone or '')
    if not m:
        raise CatalogError(f'zone {zone!r} does not name its sector')
    return m[1]


def template(catalog, sid, world=False, galaxy=None):
    """The resolved per-player start of a class a/c start (values only; refuses everything else). world: the ship-only
    form of a class b start; the world-level parts it leaves out are listed in 'world_omitted'. galaxy: the session's
    (per_player_refusal)."""
    rec = catalog.record(sid)
    why = per_player_refusal(rec, world=world, galaxy=galaxy)
    if why:
        raise CatalogError(why)
    p = rec['player']
    loc = p['location']
    x, y, z = (int(round(v)) for v in loc.get('position', (0, 0, 0)))
    yaw = int(round(loc.get('yaw', 0))) % 360
    ship = p['ship']
    known = [dict(r) for r in rec['rebuild'] if r['part'] == 'map uncover']
    if len(known) > 1 or len(known) != len(rec['rebuild']):
        raise CatalogError(f'start {sid}: {len(rec["rebuild"])} rebuilt parts, this code rebuilds one map uncover')
    return {'gamestart': sid, 'class': classify(rec)[0],
            'ship': {'macro': ship['macro'], 'equipment': [dict(e) for e in ship['equipment']],
                     'ammunition': dict(sorted(ship['ammunition'].items())), 'software': sorted(ship['software']),
                     'thrusters': list(ship['thrusters']),
                     **({'loadout_ref': ship['loadout_ref']} if ship.get('loadout_ref') else {}),
                     **({'mods': list(ship['mods'])} if ship.get('mods') else {}),
                     **({'people': ship['people']} if ship.get('people') else {}),
                     **({k: ship[k] for k in ('groups', 'units', 'crew', 'people_fill') if ship.get(k)})},
            'place': {'zone': loc.get('zone') or None, 'sector': zone_sector(loc['zone']) if loc.get('zone') else loc['sector'],
                      'x': x, 'y': y, 'z': z, 'yaw': yaw - 360 if yaw > 180 else yaw,
                      **({'near': True} if loc.get('kind') in NEAR_KINDS or (world and sector_centre(loc)) else {})},
            'world_omitted': list(rec['world']) if classify(rec)[0] == 'b' else [],
            'story': catalog.story(sid) if classify(rec)[0] == 'b' else None,
            'money': p.get('money', 0), 'inventory': dict(sorted(p.get('inventory', {}).items())),
            'blueprints': sorted(set(p.get('blueprints', []))), 'research': sorted(set(p.get('research', []))),
            'reputation': dict(sorted(p.get('reputation', {}).items())),
            'known': known[0] if known else ({'part': 'map uncover', 'source': 'player knownspace', 'sectors': list(p['known_space']),
                                              'shipyards': False} if world and p.get('known_space') else None),
            **({'copies': copies_of(p['property'])} if world and p.get('property') else {}),
            'presentation': sorted(set(rec['presentation']) | ({'player encyclopedia'} if p.get('encyclopedia') else set()))}


COPY_OFFSET = 20000   # metres along x between the copies of one start's stations and placed ships (copy n: n x this)


def copies_of(prop):
    """The parts of a start's property a slot 2..N gets its own copy of (deep copies of the reader's entries)."""
    return {'stations': [dict(s, position=list(s['position']), manager_skills=dict(s.get('manager_skills') or {}))
                         for s in prop['stations']],
            'ships': [dict(s, position=list(s['position']) if s['position'] else None, equipment=[dict(e) for e in s['equipment']],
                           groups=[dict(g) for g in s['groups']], crew=[dict(c) for c in s['crew']],
                           ammunition=dict(s['ammunition']), units=dict(s['units']), software=list(s['software']),
                           thrusters=list(s['thrusters']), pilot_skills=dict(s.get('pilot_skills') or {}))
                      for s in prop['ships']]}


def not_copied(rec):
    """The world parts of a start a slot's copy does not get (plain words for the page): every world part but the
    property (copied) and the known space (the slot's kit uncovers its sectors)."""
    out = []
    for part in rec['world']:
        if part.startswith(('player property', 'known space (player')):
            continue
        out.append(part)
    return out


def standings_of(root):
    """Catalog.standings of a read factions library (None: {})."""
    factions = {f.get('id'): f for f in root.iter('faction') if f.get('id')} if root is not None else {}
    toward = {fid: {r.get('faction'): r.get('relation') for r in f.iter('relation')} for fid, f in factions.items()}
    out = {}
    for fid, faction in sorted(factions.items()):
        relations = faction.find('relations')
        if fid == 'player' or fid.startswith('x4lan_player') or not re.fullmatch(r'[a-z][a-z0-9_]*', fid) \
                or relations is not None and relations.get('locked') in ('1', 'true'):
            continue
        try:
            value = float(toward.get('player', {}).get(fid) or toward[fid].get('player') or 0)
        except ValueError:   # a mod's: no number
            continue
        out[fid] = min(1.0, max(-1.0, value))
    return out


def kit_reputation(own, defaults, limit=KIT_REPUTATION_MAX):
    """The kit's rows: the start's own list over the defaults ({} or None: the list alone). A game with more factions
    than a kit holds (mods) leaves out defaults, those of 0 first."""
    rest = sorted((f for f in defaults or {} if f not in own), key=lambda f: (defaults[f] == 0, f))[:max(0, limit - len(own))]
    rows = {**{f: defaults[f] for f in rest}, **own}
    return [{'faction': f, 'value': int(round(v * 1_000_000))} for f, v in sorted(rows.items())]


def slot_kit(tpl, mode, slot, omit=(), defaults=None):
    """The identity plan kit of slot k (2..N) from a resolved template (native_gate_player_identity kits). Every
    non-empty part that cannot be applied for this mode must be named in omit; otherwise the start is refused,
    naming the slot, the start and the parts (a start is never applied in part without saying so). defaults: what X4
    gives every new player beyond the start's lists (Catalog.defaults, standings), added to the kit's parts
    unless the part is omitted: in factions mode the slot's company would not have it otherwise (coop: X4's player,
    the one shared library, has it already)."""
    if mode not in APPLIES:
        raise CatalogError(f'mode {mode!r}')
    if not isinstance(slot, int) or slot < 2:
        raise CatalogError(f'slot {slot!r}: per-player starts are for slots 2..N (slot 1 plays the session base start)')
    omit = sorted(set(omit))
    unknown = [o for o in omit if o not in OMITTABLE]
    if unknown:
        raise CatalogError(f'slot {slot}: unknown parts to omit {unknown} (parts: {", ".join(OMITTABLE)})')
    present = {'reputation': bool(tpl['reputation']), 'blueprints': bool(tpl['blueprints']), 'research': bool(tpl['research']),
               'known': tpl['known'] is not None, 'inventory': bool(tpl['inventory'])}
    blocked = [part for part in OMITTABLE if present[part] and part not in APPLIES[mode] and part not in omit]
    if blocked:
        raise CatalogError(f"slot {slot} start {tpl['gamestart']} ({mode}): parts {', '.join(blocked)} cannot be applied for "
                           f"slot {slot} in {mode} mode; name them in --omit {slot}={','.join(blocked)} or choose another start")
    kit = {'slot': slot, 'gamestart': tpl['gamestart'], 'money': int(tpl['money']), 'omitted': omit}
    whole = mode == 'factions' and bool((defaults or {}).get('reputation'))   # every faction's standing, not the start's list alone
    if 'reputation' in APPLIES[mode] and 'reputation' not in omit and (tpl['reputation'] or whole):
        kit['reputation'] = kit_reputation(tpl['reputation'], defaults['reputation'] if whole else None)
        if whole:
            kit['own_standings'] = True
    for part in ('blueprints', 'research'):
        wares = set(tpl[part] or ()) | set((defaults or {}).get(part) or ())
        if part in APPLIES[mode] and part not in omit and wares:
            kit[part] = sorted(wares)
    if 'inventory' not in omit and tpl['inventory']:
        kit['inventory'] = [{'ware': ware, 'amount': int(amount)} for ware, amount in sorted(tpl['inventory'].items())]
    if 'known' in APPLIES[mode] and 'known' not in omit and tpl['known']:
        known = tpl['known']
        kit['known'] = {'sectors': list(known['sectors']), 'shipyards': bool(known['shipyards'])}
        if known.get('station_faction'):
            kit['known']['faction'] = known['station_faction']
    return kit


# ---------------------------------------------------------------- command line

def roots(args):
    libraries = args.libraries or os.environ.get('X4LAN_GAME_LIBRARIES')
    scripts = args.scripts or os.environ.get('X4LAN_GAME_SCRIPTS')
    if not libraries or not scripts:
        raise CatalogError('--libraries and --scripts (or X4LAN_GAME_LIBRARIES / X4LAN_GAME_SCRIPTS) are required: '
                           'the stock game data is read at session setup, never copied into git')
    return libraries, scripts


def add_roots(parser):
    parser.add_argument('--libraries', help='resolved libraries root (<ext>/libraries/*.xml per extension)')
    parser.add_argument('--scripts', help='resolved scripts root (<ext>/md/*.xml per extension)')


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='command', required=True)
    c = sub.add_parser('catalog', help='every stock start: class, why, player-level parts')
    add_roots(c)
    c.add_argument('--json', action='store_true')
    c.add_argument('--all', action='store_true', help='also list refused (tutorial, test, Timelines) starts')
    t = sub.add_parser('template', help='the resolved per-player start of a class a or c start (JSON)')
    add_roots(t)
    t.add_argument('gamestart')
    args = p.parse_args(argv)
    try:
        catalog = Catalog(*roots(args))
        if args.command == 'template':
            print(json.dumps(template(catalog, args.gamestart), indent=1, sort_keys=True))
            return 0
        rows = [r for r in catalog.rows() if args.all or r['class'] != '-']
        if args.json:
            print(json.dumps(rows, indent=1, sort_keys=True))
            return 0
        for r in rows:
            pl = r['player']
            loc = pl.get('location', {})
            ship = pl.get('ship', {}).get('macro', '-')
            print(f"{r['id']:34} class={r['class']} base={'yes' if not r['base'] else 'no'} "
                  f"per-player={'yes' if not r['per_player'] else 'no'} loc={loc.get('kind', '-')} "
                  f"zone={loc.get('zone') or loc.get('sector') or '-'} ship={ship} money={pl.get('money', '-')}")
            for reason in r['reasons']:
                print(f'    {reason}')
            if r['per_player'] and r['class'] in ('a', 'c'):
                print(f"    per-player refused: {r['per_player']}")
    except (CatalogError, OSError) as error:
        p.error(str(error))
    return 0


if __name__ == '__main__':
    sys.exit(main())
