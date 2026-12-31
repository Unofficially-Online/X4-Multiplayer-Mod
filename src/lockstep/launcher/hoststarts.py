"""The starts a hosted game may have: the Host form's Start (docs/NETPLAY.md "The start of a hosted game").

A hosted game gives every player the same start (coop): slot 1 is the session's base start, and every slot 2..N takes
that start's own ship, place and kit beside it (x4ls new-session's own_starts: --start K=BASE --omit K=world). So a
start can be hosted when it can be both: the session base (native_gate_gamestarts.session_base_refusal: the player in a
ship in open space of the start's galaxy: the session's galaxy follows the host's start) and a slot's own start in the ship-only form (per_player_refusal with world=True).
A start with a story script of the stock shape (a class b start: the Terran cadet, the Split Patriarch's) gives every
slot 2..N its own copy of that story (x4ls new-session --story 2..N, as the release check's satellite sessions:
GS_Terran1_P<k> and Story_Yaki_P<k>); slot 1 plays the stock script. A class c start (Discover, Fight) has no story per
player: its slots get the ship, place and kit.

The table comes from this PC's game data (gamedata.unpack: the installed DLCs), every start's own name from the game's
English text (the page shows X4's own text in the player's language: ReadText of the start's name reference)."""
from pathlib import Path
import json
import re
import threading

DEFAULT = 'x4ep1_gamestart_discover'   # netkit.HOST_SESSION_START
START_ID = re.compile(r'[a-z0-9_]{1,64}')
PREFIX = 'x4ep1_gamestart_'
CHECK_PLAYERS = 2   # the dry run of each start's session spec (the story copies are made per slot alike)


def short(start):
    """'x4ep1_gamestart_terran1' -> 'terran1' (make_release_kit.py --prebuild-starts, log rows)."""
    return start[len(PREFIX):] if start.startswith(PREFIX) else start


def full(name, rows):
    """The id of the row named 'terran1' or 'x4ep1_gamestart_terran1' (short() or the id), or None."""
    name = str(name or '').strip().lower()
    ids = {row['id'] for row in rows or ()}
    return next((candidate for candidate in (name, PREFIX + name) if candidate in ids), None)


def name_ref(text):
    """A gamestart's name attribute '{1021,900}' -> (1021, 900), or None."""
    m = re.fullmatch(r'\s*\{\s*(\d{1,9})\s*,\s*(\d{1,9})\s*\}\s*', str(text or ''))
    return (int(m.group(1)), int(m.group(2))) if m else None


# Starts the mission sweep's session tools can capture (native_gate_gamestarts: the docked and seated forms, a sector's
# centre, library loadouts, equipment mods and crew, the Pirate start without its cutscene refusal) that no hosted game
# has shown yet: the Host form offers them once a live hosted run has (until then x4ls new-session takes them).
HOST_UNPROVEN_STARTS = {'x4ep1_gamestart_pirate1': 'fullscreen plot cutscene at start (observed); not offered for hosted games yet'}
# Starts of those forms that a live hosted run has shown (the session made by the Host form's own new-session line, two
# players in from the start, in sync to the end, no error row, each player in the start's own ship): offered.
HOST_PROVEN_STARTS = frozenset({'custom_budgeted', 'custom_creative'})


def unproven(gamestarts, rec):
    """Why a start the session tools take is not offered for hosting yet (HOST_UNPROVEN_STARTS), or None. A start in
    HOST_PROVEN_STARTS is offered whatever its form."""
    return base_unproven(gamestarts, rec) or copy_unproven(gamestarts, rec)


def base_unproven(gamestarts, rec):
    """unproven()'s reasons that are about slot 1's own start (the capture of X4's new game), or None."""
    if rec['id'] in HOST_PROVEN_STARTS:
        return None
    if rec['id'] in HOST_UNPROVEN_STARTS:
        return HOST_UNPROVEN_STARTS[rec['id']]
    form = gamestarts.base_form(rec) if hasattr(gamestarts, 'base_form') else 'space'
    loc = rec['player'].get('location', {})
    if form != 'space':
        kind = loc.get('kind', form)
        return f"player starts {kind} (the capture's {form} form is not offered for hosted games yet)"
    return None


def copy_unproven(gamestarts, rec):
    """unproven()'s reasons that are about the copies of the start's ship for slots 2..N, or None."""
    if rec['id'] in HOST_PROVEN_STARTS:
        return None
    loc = rec['player'].get('location', {})
    ship = rec['player'].get('ship', {})
    if hasattr(gamestarts, 'sector_centre') and gamestarts.sector_centre(loc):
        return 'location without a zone (a sector centre: not offered for hosted games yet)'
    if ship.get('loadout_ref') or ship.get('mods'):
        return "its ship's library loadout or mods (parts the hosted games' reader does not know yet)"
    return None


def hostable(gamestarts, rec, mode='coop'):
    """The ONE classifier's verdict (native_gate_gamestarts.hostable, the starts lane's): None when a start of this class
    can be hosted, else the plain reason; the same rule before that function existed."""
    if hasattr(gamestarts, 'hostable'):
        return gamestarts.hostable(rec, mode)
    return gamestarts.session_base_refusal(rec) or gamestarts.per_player_refusal(rec, world=True)


class Table(tuple):
    """(rows, refused) of table(), with labels: {start id: its name} for every start, the refused ones too, and listed:
    the starts X4's own New Game menu lists (Catalog.in_menu): the Host form shows every refused one of those greyed
    with the reason (none of them is hidden; the developers' test starts and the tutorials X4 itself keeps out of that
    menu are not shown). Unpacks as the (rows, refused) pair it was."""

    def __new__(cls, rows, refused, labels=None, listed=None):
        made = super().__new__(cls, (rows, refused))
        made.labels = dict(labels or {})
        made.listed = set(listed) if listed is not None else set(made.labels)
        return made


TEXT_REF = re.compile(r'\{\s*(\d{1,9})\s*,\s*(\d{1,9})\s*\}')
LABEL_MAX = 80


def label_of(attr, names):
    """A start's name as the game shows it: its text reference's text (names: gamedata.texts), else the attribute's own
    text (a mod's literal name, its inline {page,line} references resolved where known), else None."""
    ref = name_ref(attr)
    if ref:
        return names.get(ref)
    text = str(attr or '').strip()
    if not text:
        return None
    text = TEXT_REF.sub(lambda m: names.get((int(m.group(1)), int(m.group(2))), ''), text).strip()
    return ' '.join(text.split())[:LABEL_MAX] or None


def text_refs(cat):
    """Every {page,line} reference of the catalog's start names (whole-name and inline): what gamedata.texts reads."""
    out = set()
    for g in cat.starts.values():
        out.update((int(a), int(b)) for a, b in TEXT_REF.findall(str(g.get('name') or '')))
    return sorted(out)


def table(cat, names=None, mode='coop', log=print):
    """(rows, refused) of a start catalog (native_gate_gamestarts.Catalog), as a Table (labels of every start): rows are
    the starts a hosted game can give every player, DEFAULT first and then in the game's own order, each {id, page,
    line, label, story}, then the game mods' own starts (galaxy starts, below: the host's alone; {.., galaxy: True, mod:
    <its mod's folder>}); refused is {id: why} for EVERY other start of the catalog (the Host form lists them greyed
    with the reason): tutorials and the like (classify's class '-'), starts of a class not hosted yet, a mod's start
    this reader cannot read. The catalog is the game's data as the session's extensions make it (gamedata: base, DLCs
    and the game's mods, in X4's layering): a mod's start is found there, never by a list naming it.
    names: {(page, line): text} of the game's text (gamedata.texts) for the labels; a start without one is named by
    its literal name, else its id."""
    from . import dlcs, mods, newsession
    gamestarts, session_start = newsession.tools()
    names = names or {}
    packs = dlcs.start_packs(cat.libraries) if getattr(cat, 'libraries', None) else {}   # the DLC a start lives in
    rows, refused = [], {}
    order = sorted(cat.starts, key=lambda sid: sid != DEFAULT)   # stable: the catalog's order after the default
    labels = {sid: label_of(cat.starts[sid].get('name'), names) or short(sid) for sid in order}
    broken = dict(getattr(cat, 'broken', {}) or {})
    game_mods = {name for name, _ in mods.links()}
    origins = cat.origins() if game_mods and hasattr(cat, 'origins') else {}
    galaxy = [sid for sid in order if origins.get(sid) in game_mods]   # a game mod's own starts: the host's alone
    for sid in order:
        if sid in galaxy:
            continue
        if sid in broken:
            refused[sid] = broken[sid]
            continue
        rec = cat.record(sid)
        klass, reasons = gamestarts.classify(rec)
        if klass == '-':
            refused[sid] = 'not a start for a multiplayer game: ' + ('; '.join(reasons) if reasons else 'refused')
            continue
        why = hostable(gamestarts, rec, mode) or unproven(gamestarts, rec)
        tpl = None
        if not why:
            try:
                tpl = gamestarts.template(cat, sid, world=True)
            except gamestarts.CatalogError as error:
                why = str(error)
        if not why:
            story = bool(tpl.get('story'))
            slots = range(2, CHECK_PLAYERS + 1)
            try:
                session_start.build_spec(cat, sid, CHECK_PLAYERS, mode, {k: sid for k in slots}, {k: 'world' for k in slots},
                                         story=tuple(slots) if story else ())
            except (session_start.SessionError, gamestarts.CatalogError) as error:
                why = f'its session cannot be made: {error}'
        if why:
            refused[sid] = why
            continue
        ref = name_ref(cat.starts[sid].get('name'))
        row = {'id': sid, 'label': labels[sid], 'story': story}
        if sid in packs:   # the Host form keeps this pack on while the start is chosen
            row['dlc'] = packs[sid]
        if galaxy_of(gamestarts, rec) != default_galaxy(gamestarts):   # a base game start in another galaxy: its own
            row.update(universe=galaxy_of(gamestarts, rec), others=True)
        if ref:
            row['page'], row['line'] = ref
        rows.append(row)
    universe, slot_ok = {}, []   # a mod's starts in another galaxy than the default; those slots 2..N may take there
    for sid in galaxy:
        if sid in broken:
            continue
        try:
            rec = cat.record(sid)
            where = galaxy_of(gamestarts, rec)
            if where != default_galaxy(gamestarts):
                universe[sid] = where
                if not slot_refusal(cat, sid, rec, where, gamestarts):
                    slot_ok.append(sid)
        except Exception:   # a start this reader cannot read: galaxy_refusal below names it
            continue
    for sid in galaxy:
        if sid in broken:
            refused[sid] = broken[sid]
            continue
        try:
            why = galaxy_refusal(cat, sid, rows, mode, gamestarts, session_start,
                                 others=[o for o in slot_ok if universe[o] == universe.get(sid)])
        except Exception as error:   # a mod's start of a shape the session tools do not know: listed with the reason
            why = f'its session cannot be made: {type(error).__name__}: {error}'[:200]
        if why:
            refused[sid] = why
            continue
        ref = name_ref(cat.starts[sid].get('name'))
        row = {'id': sid, 'label': labels[sid], 'story': False, 'galaxy': True, 'mod': origins[sid]}
        if sid not in universe:   # the default galaxy as the mod made it: the others start in its known safe space
            near = near_rows(cat, sid, rows)
            if near:
                row['near'] = near
            players_why = players_refusal(cat, sid, mode, gamestarts, session_start)
            if players_why:   # listed for the host; for the other players greyed with the reason
                row['players_why'] = players_why
            else:   # every player may take it: each gets its own copy (COPIES)
                row['players'] = True
                row['copies'] = copies_text(cat.record(sid), gamestarts)
        if sid in universe:   # the session's galaxy follows this start; its other players take a start of that galaxy
            row['universe'] = universe[sid]
            row['others'] = sid in slot_ok
        if ref:
            row['page'], row['line'] = ref
        rows.append(row)
    for row in [r for r in rows if r.get('universe') and not others_rows(rows, r)]:   # its galaxy's slot starts all refused
        rows.remove(row)
        refused[row['id']] = f"no start of its galaxy {row['universe']} the other players can take"
    for row in rows:   # the Continue page greys such a start for a saved game's new players, with this reason
        why = new_player_refusal(cat, row['id'], mode)
        if why:
            row['new_why'] = why
    return Table(rows, refused, labels, [sid for sid in order if not hasattr(cat, 'in_menu') or cat.in_menu(sid)])


def new_player_refusal(cat, sid, mode='coop'):
    """Why a new player of a saved game cannot begin with this start, or None: the continue's own check (milestone.late_spec),
    in a game of this start, whose galaxy is the one its players may take it in (others_rows)."""
    from . import milestone
    try:
        milestone.late_spec(cat, sid, sid, CHECK_PLAYERS, mode)
    except milestone.ContinueError as error:
        return str(error)[:200]
    except Exception as error:   # a mod's start of a shape the session tools do not know: the continue would end on it too
        return f'new players cannot start with {sid}: {type(error).__name__}: {error}'[:200]
    return None


SECTOR = re.compile(r'cluster_\d+_sector\d+_macro')


def sector_of(cat, sid):
    """The sector a start places the player in (its location's sector, or the sector of its zone), or None."""
    try:
        loc = cat.record(sid)['player'].get('location') or {}
    except Exception:
        return None
    m = SECTOR.search(str(loc.get('sector') or loc.get('zone') or ''))
    return m.group(0) if m else None


def near_rows(cat, sid, rows):
    """The base game rows (ids) of a galaxy start's own sector, then of the sectors of its player's known space, in that
    order: a mod that changes the default galaxy (After the Fall: the Xenon hold most of it) makes its own start where
    a player is safe and lists the space that player knows; the stock DEFAULT's sector may be the Xenon's there
    (17 Dec: player 2 killed three times in the Discover start's sector of After the Fall's galaxy)."""
    start = (getattr(cat, 'starts', None) or {}).get(sid)
    known = [sector_of(cat, sid)]
    if start is not None and hasattr(start, 'iter'):
        for space in start.iter('knownspace'):
            known += [s.get('sector') for s in space if s.get('sector')]
    base = [r for r in rows if not r.get('galaxy') and not r.get('universe')]
    places = {r['id']: sector_of(cat, r['id']) for r in base}
    out = []
    for sector in [k for k in known if k]:
        out += [r['id'] for r in base if places[r['id']] == sector and r['id'] not in out]
    return out


def galaxy_refusal(cat, sid, rows, mode, gamestarts, session_start, others=()):
    """Why a game mod's own start (a galaxy start) cannot be the host's start yet, or None. others: for a start in
    another galaxy than the default, the starts of that galaxy slots 2..N may take (slot_refusal None), in order."""
    rec = cat.record(sid)
    klass, reasons = gamestarts.classify(rec)
    if klass == '-':
        return 'not a start for a multiplayer game: ' + ('; '.join(reasons) if reasons else 'refused')
    why = gamestarts.session_base_refusal(rec) or base_unproven(gamestarts, rec)
    where = galaxy_of(gamestarts, rec)
    if where != default_galaxy(gamestarts):   # the session's galaxy is this start's: the others start there too
        other = sid if sid in others else (list(others) or [None])[0]
        if not why and other is None:
            why = f'no start of its galaxy {where} the other players can take'
        other = {'id': other, 'story': False}
    else:
        other = players_default(rows)
        if not why and other is None:
            why = 'no start of the base game for the other players on this PC'
    if not why:
        try:
            session_start.build_spec(cat, sid, CHECK_PLAYERS, mode, {2: other['id']}, {2: 'world'},
                                     story=(2,) if other['story'] else ())
        except (session_start.SessionError, gamestarts.CatalogError) as error:
            why = f'its session cannot be made: {error}'
    return why


def players_refusal(cat, sid, mode, gamestarts, session_start):
    """Why another player than the host cannot take a game mod's own start of the default galaxy (its copy: the start's
    ship, kit, stations and further ships for that player), or None. The check is the session tools' own: a session of
    this start with player 2 in its copy."""
    try:
        rec = cat.record(sid)
        # a sector-centre place is the form the custom starts' slots take (proven live with After the Fall's galaxy,
        # atf-combo games A and B): copy_unproven's sector-centre rule is for the base game's starts' list only
        why = gamestarts.per_player_refusal(rec, world=True, galaxy=default_galaxy(gamestarts))
        ship = rec['player'].get('ship', {})
        if not why and (ship.get('loadout_ref') or ship.get('mods')):
            why = "its ship's library loadout or mods (parts the hosted games' reader does not know yet)"
        if not why:
            gamestarts.template(cat, sid, world=True, galaxy=default_galaxy(gamestarts))
            session_start.build_spec(cat, sid, CHECK_PLAYERS, mode, {2: sid}, {2: 'world'})
    except (session_start.SessionError, gamestarts.CatalogError) as error:
        why = f'its copy for another player cannot be made: {error}'
    except Exception as error:   # a shape the session tools do not know: listed with the reason
        why = f'its copy for another player cannot be made: {type(error).__name__}: {error}'
    return why[:200] if why else None


PLAIN = (('known objects', 'the objects it shows on the map'), ('universe stories', 'its story states'),
         ('universe factions', 'its faction settings'), ('relation ', 'relations between other factions'))


def copies_text(rec, gamestarts):
    """The page's words for what a player who takes this start gets as its own copy, and what it does not."""
    prop = rec['player'].get('property') or {}
    ships = sum(s['count'] for s in prop.get('ships', ()))
    stations = len(prop.get('stations', ()))
    got = ['its ship and crew'] + ([f'{ships} further ship' + ('s' if ships != 1 else '')] if ships else []) \
        + ([f'{stations} station' + ('s' if stations != 1 else '')] if stations else []) + ['its money and kit']
    if rec['player'].get('known_space'):
        got.append('its known space')
    rest = []
    for part in (gamestarts.not_copied(rec) if hasattr(gamestarts, 'not_copied') else ()):
        plain = next((words for key, words in PLAIN if part.startswith(key)), part)
        if plain not in rest:
            rest.append(plain)
    if prop:   # the copies' pilots and station managers are the game's own people (the start's skill settings not read)
        rest.append("its pilots' and managers' skill settings")
    text = 'Every player who takes this start gets their own copy: ' + ', '.join(got)
    return text + ('. Not copied (the host\'s alone): ' + ', '.join(rest) if rest else '') + '.'


def default_galaxy(gamestarts):
    """The galaxy of a session whose host start names no other (native_gate_gamestarts.MAIN_GALAXY)."""
    return getattr(gamestarts, 'MAIN_GALAXY', 'xu_ep2_universe_macro')


def galaxy_of(gamestarts, rec):
    """The galaxy a start places the player in (the session's galaxy when it is the host's start)."""
    return gamestarts.galaxy_of(rec) if hasattr(gamestarts, 'galaxy_of') else default_galaxy(gamestarts)


def slot_refusal(cat, sid, rec, where, gamestarts):
    """Why slots 2..N of a session in the galaxy `where` cannot take this start (its ship-only form), or None."""
    klass, reasons = gamestarts.classify(rec)
    if klass == '-':
        return 'refused: ' + '; '.join(reasons)
    why = gamestarts.per_player_refusal(rec, world=True, galaxy=where) or copy_unproven(gamestarts, rec)
    if not why:
        try:
            gamestarts.template(cat, sid, world=True, galaxy=where)
        except gamestarts.CatalogError as error:
            why = str(error)
    return why


def others_rows(rows, row):
    """The rows the other players of a host start (row) may take: a start of the default galaxy -> every row of the
    base game and every game mod's start marked 'players' (a copy each); a start of another galaxy -> the rows of that same
    galaxy marked 'others' (their ship-only form fits there). Every other row is of another galaxy than the host's."""
    where = (row or {}).get('universe')
    if where:
        return [r for r in rows or () if r.get('universe') == where and r.get('others')]
    return [r for r in rows or () if (not r.get('galaxy') or r.get('players')) and not r.get('universe')]

def given_starts(rows, start):
    """The ids of the starts the other players of a game with this start may pick, for its manifest ('starts'): others_rows
    without the editor's blank templates (customstarts.lobby_picks refuses them). None without a table or its row."""
    from . import customstarts
    row = find(rows, start) if isinstance(rows, (list, tuple)) else None
    return None if row is None else [r['id'] for r in others_rows(rows, row) if r['id'] not in customstarts.EDITOR_BASES]


MANIFEST_ROOM = 12000   # bytes; the lobby server refuses a game whose manifest is over 16 KiB (master/games.py)


def with_starts(manifest, rows, start):
    """manifest with the list of given_starts, left out where it would grow over MANIFEST_ROOM (a host with many mods that
    bring starts): the game opens all the same, and its friends see what they see over an older host."""
    given = given_starts(rows, start)
    full = manifest if given is None else {**manifest, 'starts': given}
    return full if len(json.dumps(full, separators=(',', ':')).encode('utf-8')) <= MANIFEST_ROOM else manifest


def not_given(rows, manifest):
    """{id: why} of this PC's starts that the host's game cannot give, by its manifest: a start of a DLC pack the game runs
    without ('dlcs'), and whatever is not on the host's list ('starts'; a host before 0.29.8 sends none). The host drops
    such a pick, so its player is told before anything loads (31 Dec: a Terran start picked at a server without packs)."""
    from . import game as x4game
    manifest = manifest if isinstance(manifest, dict) else {}
    runs, given = manifest.get('dlcs'), manifest.get('starts')
    where = 'this server' if manifest.get('server') is True else "the host's game"
    out = {}
    for row in rows or ():
        if row.get('dlc') and isinstance(runs, dict) and row['dlc'] not in runs:
            out[row['id']] = f"Needs {x4game.dlc_names([row['dlc']])}, which {where} does not run"
        elif isinstance(given, list) and row['id'] not in given:
            out[row['id']] = f'{where[0].upper()}{where[1:]} does not have this start'
    return out


# A GALAXY START (a game mod's own start, docs/MODS.md "The mod's own starts"): slot 1 is that start exactly as X4 makes it
# in single player (the capture runs X4's own new game with it: its fleets, stations, crews, known space and story parts
# are X4's, in the save every client loads). Slots 2..N take the start of the Other players row: a start of the base
# game, or a game mod's start of the default galaxy marked 'players' (players_refusal None): then each such slot gets its
# own COPY of it (new-session --start K=<it> --omit K=world: its ship, kit and known space, and its stations and further
# ships made by the capture for that slot's company, native_gate_session_start copies). A start whose copy cannot be read
# is the host's alone ('players_why').

def players_default(rows, row=None):
    """The other players' start of a galaxy start (row; None: one of the default galaxy) when the host names none: in
    the default galaxy the first of the row's 'near' starts (near_rows: a base game start placed in the host start's
    own sector or its known space), else DEFAULT, else the first row that is no galaxy start; in another galaxy the
    host's own start when its ship-only form fits, else the first of others_rows; or None."""
    own = others_rows(rows, row)
    for sid in (row or {}).get('near') or ():   # a mod's galaxy: a start in the host start's own or known space first
        if find(own, sid):
            return find(own, sid)
    if row is not None and row.get('universe'):
        return find(own, row['id']) or (own[0] if own else None)
    return find(own, DEFAULT) or (own[0] if own else None)


def players_start(rows, start, others=''):
    """(row of the host's start, row of the other players' start or None) for a HOST: others only for a galaxy start (the
    host's choice, else players_default). None for the start's row when the table lacks it; ValueError when others names
    no start the other players may take."""
    row = find(rows, start)
    if row is not None and not row.get('galaxy'):
        # a base game start: its other players play it too, unless the host names a game mod's start they may take
        # (row 'players': each of them gets its own copy of that start)
        named = find(rows, others) if others and others != row['id'] else None
        if named is None or not named.get('galaxy'):   # none, or a base start: as before (the host's start for all)
            return row, None
        if not named.get('players') or not find(others_rows(rows, row), others):
            raise ValueError(f"the other players cannot start with {others} "
                             f"({named.get('players_why') or 'not a start the other players can take'})")
        return row, named
    if row is None:
        return row, None
    own = others_rows(rows, row)
    chosen = find(own, others) if others else players_default(rows, row)
    if chosen is None:
        where = f"a start of the galaxy {row['universe']}" if row.get('universe') else 'a start of the base game'
        why = ' (another galaxy than the host\'s)' if others and find(rows, others) else ''
        raise ValueError(f"the other players cannot start with {others or 'any start of this PC'}{why} "
                         f'({where} that places a player)')
    return row, chosen


def slot_starts(rows, row, text, others_named=False):
    """{slot: gamestart id} of the Host form's own start per slot (HOST's slots=<k>:<id>,...; 'host': the host's own
    start): each must be one of others_rows(rows, row) (a base game start, a game mod's start with its copy: each slot its
    own copy). The host's base game start, as 'host' or by its own name, is no entry when the other players play it anyway
    (no others start named), so that they keep that start's session; a player with another start's entry gets that start's
    ship, kit and own story (new-session --story-if), not its other world parts.
    ValueError names a start the other players cannot take."""
    out = {}
    own = others_rows(rows, row)
    for item in filter(None, (part.strip() for part in (text or '').split(','))):
        k, _, sid = item.partition(':')
        if not k.isdigit() or not 2 <= int(k) <= 8:
            raise ValueError(f'{item!r} is not <slot 2..8>:<start>')
        if sid in ('host', row['id']):
            if not row.get('galaxy') and not others_named:
                continue   # the host's base game start: what player k plays anyway
            sid = row['id']
        named = find(own, sid)
        if named is None:
            other = find(rows, sid)
            raise ValueError(f'player {k} cannot start with {sid} '
                             f"({(other or {}).get('players_why') or 'not a start the other players can take with this host start'})")
        out[int(k)] = sid
    return out


def load(game_dir=None, cache=None, mode='coop', log=print):
    """table() of this PC's game: its catalog (gamedata.unpack into the cache, seconds the first time) and the names in
    the game's English text."""
    from . import game, gamedata, newsession
    install = Path(game_dir) if game_dir else game.find_install()
    cat = newsession.catalog(install, cache, log)
    refs = text_refs(cat)
    try:
        names = gamedata.texts(install, refs)
    except (OSError, ValueError) as error:
        log(f'host starts: no names from the game\'s text ({error})')
        names = {}
    return table(cat, names, mode, log)


def find(rows, start):
    """The row of this start, or None."""
    return next((row for row in rows or () if row.get('id') == start), None)


class Starts:
    """The table of one launcher (x4ls lobby, the Steam helper), loaded once in its own thread: the page must not wait
    for the game data, and the first HOST waits for it at most `wait` seconds. loader() -> (rows, refused) or None
    (no table: a backend without game data)."""

    def __init__(self, loader, log=print):
        self.loader = loader
        self.log = log
        self.rows = None
        self.refused = {}
        self.labels = {}
        self.listed = set()
        self.error = None
        self.done = threading.Event()
        self.thread = None

    def start(self, then=None):
        """Load in a thread; then(rows) once the table is there (not called without one)."""
        def run():
            try:
                found = self.loader()
            except (SystemExit, Exception) as error:   # no game data here: hosting keeps its default start
                self.error = f'{type(error).__name__}: {error}' if not isinstance(error, SystemExit) else str(error)
                self.log(f'host starts: not read ({self.error})')
                found = None
            if found is not None:
                self.rows, self.refused = list(found[0]), dict(found[1])
                self.labels = dict(getattr(found, 'labels', {}) or {})
                self.listed = set(getattr(found, 'listed', self.labels))
                self.log('host starts: ' + ', '.join(f"{short(r['id'])}{' (story)' if r['story'] else ''}"
                                                     f"{' (host only, ' + r['mod'] + ')' if r.get('galaxy') else ''}"
                                                     for r in self.rows)
                         + (f"; not hostable: {', '.join(short(s) for s in sorted(self.refused))}" if self.refused else ''))
            self.done.set()
            if self.rows is not None and then is not None:
                then(self.rows)
        self.thread = threading.Thread(target=run, name='netplay-host-starts', daemon=True)
        self.thread.start()
        return self

    def greyed(self):
        """[{id, label, why}] of the starts the Host form lists greyed (refused, with the reason), in the table's order."""
        return [{'id': sid, 'label': self.labels.get(sid) or short(sid), 'why': why} for sid, why in self.refused.items()
                if sid in self.listed]

    def wait(self, timeout=60):
        """The rows (None without a table) once loaded, waiting at most timeout seconds."""
        self.done.wait(timeout)
        return self.rows
