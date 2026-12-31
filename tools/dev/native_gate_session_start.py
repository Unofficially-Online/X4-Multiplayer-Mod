"""A lockstep session from any usable stock game start, with per-player starts (no installation, no launch).

Every client loads ONE session save (option B of reports/LOCKSTEP-STARTS-20261101.txt: X4's own new game is not
reproducible across processes, the save is). This tool makes that save's overlay, registers the captured save and
hands it to the lane runner and the overlay builders:

  spec             choose the session base start S (slot 1, the save's own start) and per-player starts for slots
                   2..N; every start is classified from the stock data (native_gate_gamestarts.py) and refused
                   loudly when it cannot be applied, naming the start and the parts that block it
  capture-overlay  the capture overlay for one disposable lane run: X4's new game for S, the battle fixture
                   (census anchor), and one hull per per-player start (its ship macro and stock loadout at its
                   start position), created before the save so the pilot slots get saved IDs
  register         read the captured save (start, seed, player ship, fixture, hulls; sha256) into session.json
  rebase           bind a census/full-stack overlay to the session save (native_gate_scenarios.build_rebased)

Then: python tools/dev/native_gate_players.py overlay --session <session.json> --base <rebased overlay> ...
applies the per-player starts (identity plan kits) at the setup tick on every client, by default.

    python tools/dev/native_gate_session_start.py spec --base-start x4ep1_gamestart_fight --players 2 --mode coop \\
        --start 2=x4ep1_gamestart_discover --omit 2=inventory,reputation --out .local/sessions/fd/spec.json
    python tools/dev/native_gate_session_start.py capture-overlay --spec .local/sessions/fd/spec.json \\
        --fixedtick-dll <capture-005 x4lan_fixedtick_64.dll> --out .local/sessions/fd/capture-overlay
    python tools/dev/native_gate_session_start.py register --spec .local/sessions/fd/spec.json \\
        --snapshot <collect>/native-snapshot/save_009.xml.gz --out .local/sessions/fd/session.json
    python tools/dev/native_gate_session_start.py rebase --session .local/sessions/fd/session.json \\
        --base <full-stack overlay> --out .local/sessions/fd/overlay-base

Stock game data is read at setup (--libraries/--scripts or X4LAN_GAME_LIBRARIES/X4LAN_GAME_SCRIPTS) and only
written into the local spec, overlay and session files, never into git.
"""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import re
import shutil
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_gamestarts as gamestarts   # noqa: E402
import native_gate_player_identity as identity  # noqa: E402
import native_gate_plot_copies as plot_copies  # noqa: E402
import native_gate_save_lines as save_lines   # noqa: E402
import native_gate_scenarios as scenarios     # noqa: E402

SPEC_FORMAT = 'X4LAN_SESSION_START_SPEC_1'
SESSION_FORMAT = 'X4LAN_SESSION_1'
HULLS_MD = 'x4lan_session_hulls.xml'
SEAT_MD = 'x4lan_session_seat.xml'
SEAT_SCRIPT = 'X4LAN_SessionSeat'
SEAT_PILOT = '(@player.occupiedship.pilot == player.entity)'   # the player at the helm of the ship it occupies
FOOT_CUE = 'Foot'   # base form 'foot': SEAT_SCRIPT's completed cue whose $ship is slot 1's ship (native_gate_scenarios.FOOT_SHIP)
HULLS_SCRIPT, HULLS_CUE = 'X4LAN_SessionHulls', 'Create'
NEAR_MIN, NEAR_MAX = '3km', '8km'   # a 'near' hull's safe position around its zone's origin
HULL_SEED = 5100            # + slot: fixed create_ship seeds (one capture; the save is the truth afterwards)
STORY_MD = 'x4lan_story.xml'
STORY_SCRIPT, STORY_BEGIN, STORY_SIGNAL = 'X4LAN_Story', 'Begin', 'x4lan_story'
STOCK_EXTENSIONS = ('ego_dlc_boron', 'ego_dlc_mini_01', 'ego_dlc_mini_02', 'ego_dlc_pirate', 'ego_dlc_split', 'ego_dlc_terran',
                    'ego_dlc_timelines')   # gamedata.STOCK_EXTENSIONS: whose MD a story patch may address
MAX_PLAYERS = 8             # the pilot modules drive at most eight slot ships (PILOT_SLOTS)
NAME = re.compile(r'[A-Za-z][A-Za-z0-9_]*')
PATH = re.compile(r'(?:\.\./)?[A-Za-z0-9_]+')
LANE_TOOL = '../lanes/release-5d5a680ec6ef/dev/x4lane.py'
LANE_BASE = '.local/lockstep-live/frozen-v3/src/extension/x4_lan_lab'
CAPTURE_SEED = 276944566    # capture 005's seed
EXTENSION = Path(__file__).resolve().parents[2] / 'src/lockstep/base'   # what x4ls installs under every client's x4_lan_lab
POOL_LIBRARY = 'libraries/factions.xml'   # the pool factions with their own accounts (<account amount="0" />)
# The base start's own story scripts (base_story below) of the session base starts on 9.00, as the catalog reads them
# from the stock data: what a session registered before 26 Nov 2026 (no 'base_story' in its session.json) gets.
BASE_STORY_9_00 = {'x4ep1_gamestart_discover': ('GS_Discover',),
                   'x4ep1_gamestart_dlc_mini_02': ('GS_DLC_Mini_02', 'Story_Unbihexium'),
                   'x4ep1_gamestart_fight': ('GS_Fight',),
                   'x4ep1_gamestart_hyperion': ('GS_Hyperion',),
                   'x4ep1_gamestart_split2': ('GS_Split2',),
                   'x4ep1_gamestart_terran1': ('GS_Terran1', 'Story_Yaki')}


def base_story(catalog, base_start):
    """Player 1's own story in a session on this base start: the start's story scripts (Catalog.story_scripts: every
    script with a cue module="<start>") and the stock plots that continue that start's story (plot_copies.follow_on:
    Story_Yaki after the Terran cadet's), in name order. They are player 1's as a claimed story is a slot's
    (native_gate_players.py story_config: native_gate_plot_first), in every session form: before 26 Nov only a session
    in which another slot played a copy of them named them, and in any other (the Teladi start's "The Envoy" with player 2
    in a ship of its own, showcase take of 26 Nov) the calls of player 1's story were nobody's and showed on every
    client."""
    names = set(catalog.story_scripts(base_start))
    names.update(plot_copies.PLOTS[pid]['script'] for pid in plot_copies.follow_on(base_start))
    return sorted(names)


def session_base_story(session):
    """The base story of a session.json (base_story above); a session registered before the field: BASE_STORY_9_00."""
    session = session or {}
    if 'base_story' in session:
        names = list(session['base_story'] or [])
    else:
        names = list(BASE_STORY_9_00.get(session.get('base_start'), ()))
    for name in names:
        if not isinstance(name, str) or not NAME.fullmatch(name):
            raise SessionError(f'base_story: {name!r} is no MD script name')
    return names


class SessionError(ValueError):
    """A session that cannot be built as asked (always names the start, slot or file)."""


def slot_values(texts, what):
    """K=VALUE options -> {K: VALUE} (each slot once)."""
    out = {}
    for text in texts or []:
        m = re.fullmatch(r'(\d{1,2})=(.+)', text)
        if not m:
            raise SessionError(f'{what} takes K=VALUE, got {text!r}')
        if int(m[1]) in out:
            raise SessionError(f'{what}: slot {m[1]} given twice')
        out[int(m[1])] = m[2]
    return out


def _check_hull(hull, slot):
    for key in ('macro', 'zone', 'sector'):
        if hull[key] is None and key == 'zone':   # a ship-only start placed by its sector position
            continue
        if not NAME.fullmatch(hull[key] or ''):
            raise SessionError(f'slot {slot}: unsafe {key} {hull[key]!r}')
    for e in hull['equipment']:
        if e['kind'] not in ('engine', 'weapon', 'shield', 'turret') or not NAME.fullmatch(e['macro'] or '') or \
                (e.get('path') is not None and not PATH.fullmatch(e['path'])):
            raise SessionError(f'slot {slot}: unsafe loadout entry {e}')
    for name in list(hull['ammunition']) + list(hull['software']) + list(hull['thrusters']) + list(hull.get('mods', ())):
        if not NAME.fullmatch(name or ''):
            raise SessionError(f'slot {slot}: unsafe loadout name {name!r}')
    for key in ('loadout_ref', 'people'):
        if key in hull and not NAME.fullmatch(hull[key] or ''):
            raise SessionError(f'slot {slot}: unsafe {key} {hull[key]!r}')
    if hull.get('loadout_ref') and hull['equipment']:
        raise SessionError(f'slot {slot}: a hull takes a library loadout or its own entries, not both')
    _check_parts(hull, f'slot {slot}')
    for axis in 'xyz':
        if not isinstance(hull[axis], int) or abs(hull[axis]) > identity.COORD_LIMIT:
            raise SessionError(f'slot {slot}: hull {axis} {hull[axis]!r} out of range')


def _check_parts(ship, what):
    """The editor form's loadout parts of a ship (groups, units, crew, people fill): names and numbers only."""
    for g in ship.get('groups') or ():
        if g['kind'] not in ('shields', 'turrets') or not NAME.fullmatch(g['macro'] or '') or \
                not NAME.fullmatch(g['group'] or '') or not 0 <= int(g['exact']) <= 1000:
            raise SessionError(f'{what}: unsafe loadout group {g}')
    for name, amount in (ship.get('units') or {}).items():
        if not NAME.fullmatch(name or '') or not 0 <= int(amount) <= 10000:
            raise SessionError(f'{what}: unsafe unit {name!r}')
    for c in ship.get('crew') or ():
        if not NAME.fullmatch(c['role'] or '') or not 0 <= int(c['exact']) <= 10000:
            raise SessionError(f'{what}: unsafe crew {c}')
    fill = ship.get('people_fill')
    if fill is not None and not (isinstance(fill, (int, float)) and 0 <= fill <= 100):
        raise SessionError(f'{what}: people fill {fill!r}')


def _check_skills(skills, what):
    """A copied person's skills from its start ({type: value}; a spec made before 19 Dec 2026 has none)."""
    if not isinstance(skills, dict):
        raise SessionError(f'{what}: skills {skills!r}')
    for kind, value in skills.items():
        if kind not in gamestarts.SKILL_TYPES or not isinstance(value, int) or isinstance(value, bool) or \
                not 0 <= value <= gamestarts.SKILL_MAX:
            raise SessionError(f'{what}: skill {kind!r} {value!r}')


def _check_copies(copies, slot):
    """A slot's copies of its start's property (native_gate_gamestarts.copies_of, offset by build_spec)."""
    what = f'slot {slot} copies'
    for s in copies.get('stations', ()):
        for key in ('id', 'macro', 'plan', 'sector'):
            if not NAME.fullmatch(s[key] or '') and not (key == 'id' and re.fullmatch(r'[A-Za-z0-9_]{1,96}', s[key] or '')):
                raise SessionError(f'{what}: unsafe station {key} {s[key]!r}')
        if len(s['position']) != 3 or any(not isinstance(v, int) or abs(v) > identity.COORD_LIMIT for v in s['position']):
            raise SessionError(f"{what}: station {s['id']} position {s['position']!r}")
        _check_skills(s.get('manager_skills') or {}, f"{what}: station {s['id']} manager")
    for s in copies.get('ships', ()):
        _check_skills(s.get('pilot_skills') or {}, f"{what}: ship {s.get('id')} pilot")
        for key in ('macro', 'sector'):
            if key == 'sector' and s[key] is None:   # beside the slot's own hull
                continue
            if not NAME.fullmatch(s[key] or ''):
                raise SessionError(f'{what}: unsafe ship {key} {s[key]!r}')
        if s.get('people') is not None and not NAME.fullmatch(s['people']):
            raise SessionError(f"{what}: unsafe people {s['people']!r}")
        for e in s['equipment']:
            if e['kind'] not in ('engine', 'weapon', 'shield', 'turret') or not NAME.fullmatch(e['macro'] or '') or \
                    (e.get('path') is not None and not PATH.fullmatch(e['path'])):
                raise SessionError(f'{what}: unsafe loadout entry {e}')
        for name in list(s['ammunition']) + list(s['software']) + list(s['thrusters']):
            if not NAME.fullmatch(name or ''):
                raise SessionError(f'{what}: unsafe loadout name {name!r}')
        _check_parts(s, what)
        if s['position'] is not None and (len(s['position']) != 3 or any(not isinstance(v, int) or abs(v) > identity.COORD_LIMIT
                                                                         for v in s['position'])):
            raise SessionError(f"{what}: ship {s['id']} position {s['position']!r}")
        if not isinstance(s['count'], int) or not 1 <= s['count'] <= 200:
            raise SessionError(f"{what}: ship {s['id']} count {s['count']!r}")


def start_defaults(catalog, gamestart, mode):
    """What X4 gives a new player on that start beyond its own lists (gamestarts Catalog.defaults, standings), for a slot 2..N's kit
    in factions mode: its company's own library would lack it (X4 gives it to slot 1 alone). Coop: nothing (the one
    shared library is X4's player's, which has it)."""
    defaults, standings = getattr(catalog, 'defaults', None), getattr(catalog, 'standings', None)
    if mode != 'factions' or not callable(defaults):
        return None
    return dict(defaults(gamestart), reputation=standings() if callable(standings) else {})


def build_spec(catalog, base_start, players, mode, starts, omit=None, story=(), unpiloted=(), piloted=(), hulls=None,
               template=False, story_if=(), turns=None):
    """The session-start spec: base start S for slot 1 and a resolved per-player start (kit + hull) per slot.
    story: slots that ask for their start's story by name (a start in gamestarts.STORY_DEFAULT has it without asking).
    story_if: slots that take their start's story when it has one of the game's own (a start picked on the Host page): as
    their own copy always, which names their company and needs no capture; a start without one gives none, no refusal.
    A slot's story is the claimed stock script ('story') or its own copy with the plots after it ('plots', made from the
    catalog's script folder, catalog.scripts: this PC's game data); see the loop below.
    A player's hull is made without an NPC pilot, as a stock start's own ship is: with one, a person who got up from the
    seat saw that pilot appear in it (a playtest report of 11 Nov: no NPC should appear in the seat when the player gets up).
    piloted: slots whose hull keeps an NPC pilot holding the Wait order (the form before; for tests of that form).
    hulls: {slot: (ship macro[, library loadout])}: that slot's ship in place of its start's own, bare without a loadout
    (tests of a ship with a
    bridge and its consoles: the gunner's and the other secondary posts, players/on_foot/pilot_foot_slots.h).
    unpiloted: accepted for the sessions scripted before the default changed; it names what every hull now is.
    template: True for a reusable base-start template save (players=1, 0 baked slot 2..N hulls, pool factions included).
    turns: {slot: n}: a place of a running game that begins anew has other copies than those the save knows (plot_copies.suffix)."""
    turns = turns or {}
    omit = {k: [p for p in v.split(',') if p] if isinstance(v, str) else list(v) for k, v in (omit or {}).items()}
    story, story_if = set(story or ()), set(story_if or ())
    for k in sorted(story | story_if):
        if k not in starts:
            raise SessionError(f'--story {k}: slot {k} has no per-player start')
    unpiloted, piloted = set(unpiloted or ()), set(piloted or ())
    for name, slots_named in (('--unpiloted', unpiloted), ('--piloted', piloted)):
        for k in sorted(slots_named):
            if k not in starts:
                raise SessionError(f'{name} {k}: slot {k} has no per-player start (its ship is a fixture ship with its own pilot)')
    if unpiloted & piloted:
        raise SessionError(f'--piloted and --unpiloted both name slot {min(unpiloted & piloted)}')
    if mode not in identity.MODES:
        raise SessionError(f'mode {mode!r}')
    if template:
        if players != 1 or starts:
            raise SessionError('template spec requires players=1 and no per-player starts')
    elif not 2 <= players <= MAX_PLAYERS:
        raise SessionError(f'2..{MAX_PLAYERS} players (the pilot module drives at most {MAX_PLAYERS} slot ships)')
    rec = catalog.record(base_start)
    why = gamestarts.session_base_refusal(rec)
    if why:
        raise SessionError('session base refused: ' + why)
    base_class, base_parts = gamestarts.classify(rec)
    galaxy = gamestarts.galaxy_of(rec)   # the session's galaxy follows the base start: every slot's start is of it
    base_form = gamestarts.base_form(rec)
    base_ship = (rec['player'].get('ship') or {}).get('macro')
    base_seat = None    # the ship the capture seats player 1 in, when the start does not seat it there itself
    if base_form in ('seat', 'foot'):   # foot: the capture only finds that ship (slot 1's), the player stays on foot
        macro, where = gamestarts.SEATED_STARTS[base_start]
        base_seat = {'macro': macro, 'from': where}
        base_ship = macro
    elif base_form == 'docked':
        base_seat = {'macro': base_ship, 'from': "the start ship, inside the station the start puts the player in"}
    player_hull = None
    if hulls and 1 in hulls:   # tests: player 1 in another ship (several players on one ship: a carrier with a bridge and docks)
        if base_form != 'space':
            raise SessionError(f'--hull 1: the base start {base_start} does not begin in space in its own ship ({base_form})')
        macro, loadout = (tuple(hulls[1]) + (None,))[:2]
        player_hull = {'macro': macro, 'seed': HULL_SEED + 1}
        if loadout:
            player_hull['loadout_ref'] = loadout
        for key in ('macro', 'loadout_ref'):
            if key in player_hull and not NAME.fullmatch(player_hull[key] or ''):
                raise SessionError(f'--hull 1: unsafe {key} {player_hull[key]!r}')
        base_ship = macro
    for k in starts:
        if not 2 <= k <= players:
            raise SessionError(f'--start {k}: per-player starts are for slots 2..{players}; slot 1 plays the session base '
                               f'start {base_start} (choose it with --base-start)')
    for k in omit:
        if k not in starts:
            raise SessionError(f'--omit {k}: slot {k} has no per-player start')
    # The starts X4's Terran way to the headquarters begins with (md/story_hq_discovery.xml of the Terran DLC asks the GAME's
    # start): a slot with one of them gets that way whatever the base start is (terran_way below).
    # What this PC's game data cannot give (a mod's change to one of X4's scripts, say) never keeps a game from beginning
    # unless it was asked for by name (--story K): the slot begins without it and left_out says so, in the log and once in
    # the chat ([{'slot', 'what': 'story' | 'terran_way' | 'hq', 'why'}]).
    left_out = []
    way_starts, _, way_why = way_data(catalog)
    slots, used = {}, {base_start: 1}   # slot 1's own ship stands at the base start's place: a slot with the same start goes beside it
    claimed = set()   # stock start scripts a slot 2..N runs as its own (the stock form: one slot per script)
    follow_ids = {pid for pid, plot in plot_copies.PLOTS.items() if plot.get('follows')}
    for k in sorted(starts):
        parts = list(omit.get(k, ()))
        world = 'world' in parts   # --omit K=world: the ship-only form (native_gate_gamestarts.py module text)
        try:
            tpl = gamestarts.template(catalog, starts[k], world=world, galaxy=galaxy)
            kit = gamestarts.slot_kit(tpl, mode, k, [p for p in parts if p not in ('world', 'story', 'copies', plot_copies.HQ, plot_copies.TERRAN_WAY)
                                                     and p not in follow_ids],
                                      defaults=start_defaults(catalog, starts[k], mode))
        except gamestarts.CatalogError as error:
            hint = ''
            if not world and not gamestarts.per_player_refusal(catalog.record(starts[k]), world=True, galaxy=galaxy):
                hint = f' (its ship, place and kit alone, without its world parts: add --omit {k}=world)'
            raise SessionError(f'slot {k}: {error}{hint}') from None
        n = used.get(tpl['gamestart'], 0)
        used[tpl['gamestart']] = n + 1
        place = tpl['place']
        hull = dict(tpl['ship'], zone=place['zone'], sector=place['sector'], x=place['x'] + n * gamestarts.SAME_START_OFFSET,
                    y=place['y'], z=place['z'], yaw=place['yaw'], seed=HULL_SEED + k)
        if place.get('near'):   # a start that begins docked or on foot: a safe position near its zone, found by the capture
            hull['near'] = True
        if k not in piloted:
            hull['pilot'] = False
        if hulls and k in hulls:   # tests: another ship at the start's place (a bridge or a cockpit with its consoles)
            macro, loadout = (tuple(hulls[k]) + (None,))[:2]   # a library loadout by name, or none: the bare hull
            hull.update(macro=macro, equipment=[], ammunition={}, software=[], thrusters=[], mods=())
            hull.pop('loadout_ref', None)
            if loadout:
                hull['loadout_ref'] = loadout
        _check_hull(hull, k)
        # The start's own story (its gs_*.xml Start cue) runs for this slot, as this slot's player, unless --omit K=story.
        # The stock script keeps one story's state, so it is one player's: the base start's runs for slot 1 by X4's own
        # module rule, and the first slot 2..N with another start claims that start's stock script (story_patch). A slot
        # whose start is the base start's or an earlier slot's plays the story as its own copy of the script
        # (native_gate_plot_copies.py story_entries: GS_Terran1_P3), and so does a slot whose start's story other stock
        # plots continue (follow_on: the Terran cadet's Story_Yaki): those come with it as copies of the same set, on by
        # default, each left out by --omit K=<plot id>.
        has = tpl.get('story') or {}
        picked = k in story_if and k not in story and re.fullmatch(r'base|ego_dlc_[a-z0-9_]+', has.get('extension') or '') is not None
        wanted = k in story or picked or tpl['gamestart'] in gamestarts.STORY_DEFAULT
        if k in story:
            why = ('it is left out by --omit' if 'story' in parts else
                   f"start {tpl['gamestart']} has no story script of the stock shape (or is not a class b start taken with "
                   f'--omit {k}=world)' if not tpl.get('story') else None)
            if why:
                raise SessionError(f'--story {k}: {why}')
        foreign = sorted(set(parts) & follow_ids - set(plot_copies.follow_on(tpl['gamestart'])))
        if foreign:
            raise SessionError(f"--omit {k}={','.join(foreign)}: start {tpl['gamestart']} has no such plot after its story "
                               f"(plots after a start's story: {', '.join(sorted(follow_ids))})")
        own = tpl.get('story') if wanted and 'story' not in parts else None
        story_k, copies_k = None, []
        if own and picked:
            try:
                _check_story(own, k)
            except SessionError as error:
                left_out.append({'slot': k, 'what': 'story', 'why': str(error)})
                own = None
        if own:
            _check_story(own, k)
            follow = [pid for pid in plot_copies.follow_on(tpl['gamestart']) if pid not in parts]
            # The Terran way (ON BY DEFAULT; --omit K=terran_way): with a company each the slot's own copy of it and of the
            # headquarters plot it ends in; with one company too (30 Dec: two cadets, one of whom flew to a ship the other had
            # taken), and X4's own script is player 1's. Without the headquarters plot (--omit K=hq): the game's one script,
            # begun for the first slot that needs it when the base start does not begin it by itself.
            terran = tpl['gamestart'] in way_starts and plot_copies.TERRAN_WAY not in parts
            way = start_states(catalog, tpl['gamestart']) if terran and plot_copies.HQ not in parts else None
            if tpl['gamestart'] == base_start or own['script'] in claimed or follow or picked or terran:
                def copied(way):
                    return plot_copies.story_entries(own, tpl['gamestart'], k, catalog.scripts,
                                                     identity.pool(k) if mode == 'factions' else None, follow, way, mode != 'factions', turns.get(k))
                try:
                    try:
                        copies_k = copied(way)
                    except plot_copies.PlotError as error:
                        if way is None:
                            raise
                        copies_k = copied(None)   # the story alone is there: only the way behind it is not
                        if mode == 'factions':   # in one company the game's one script is there for them, as before
                            left_out.append({'slot': k, 'what': plot_copies.TERRAN_WAY, 'why': str(error)})
                except plot_copies.PlotError as error:
                    if not picked:
                        raise SessionError(f'slot {k}: its story as its own copy: {error}') from None
                    left_out.append({'slot': k, 'what': 'story', 'why': str(error)})
            else:
                story_k = own
                claimed.add(own['script'])
        # The headquarters plot (X4Ep1_Mentor_Subscriptions) as this slot's own copy when its start comes with the
        # headquarters, in own companies, ON BY DEFAULT (--omit K=hq leaves it out): X4 runs it for player 1 alone, so
        # player 2's headquarters had no office, no lab and no mentor (19 Dec, the owner's game). See hq_plot.
        hq = None if plot_copies.HQ in parts else hq_plot(catalog, tpl['gamestart'], k, mode, [e['script'] for e in copies_k], turns.get(k))
        # And every other player with a company of its own: X4's usual way to its own headquarters, as player 1's company has
        # it, whatever the base start is (a Terran base start switches it off for the whole game). ON BY DEFAULT.
        if hq is None and mode == 'factions' and plot_copies.HQ not in parts and \
                plot_copies.PLOTS[plot_copies.HQ]['script'] not in [e['script'] for e in copies_k]:
            try:
                hq = plot_copies.own_hq_entry(k, catalog.scripts, identity.pool(k), tpl['gamestart'], start_states(catalog, tpl['gamestart']),
                                              turn=turns.get(k))
            except plot_copies.PlotError as error:   # nobody asked for it by name: the game begins without it
                left_out.append({'slot': k, 'what': plot_copies.HQ, 'why': str(error)})
        # And in one shared company every player's own way to a headquarters (owner, 27 Dec): the company gets every station
        # that is played for, research stays one list. ON BY DEFAULT; player 1's own is 'own_plots' (below).
        if mode == 'coop' and not template and plot_copies.HQ not in parts and \
                plot_copies.PLOTS[plot_copies.HQ]['script'] not in [e['script'] for e in copies_k]:
            try:
                hq = plot_copies.shared_hq_entry(k, catalog.scripts, tpl['gamestart'] in way_starts and plot_copies.TERRAN_WAY not in parts,
                                                 turns.get(k))
            except plot_copies.PlotError as error:
                left_out.append({'slot': k, 'what': plot_copies.HQ, 'why': str(error)})
        if hq is not None:
            copies_k = copies_k + [hq]
        slots[str(k)] = {'gamestart': tpl['gamestart'], 'class': tpl['class'], 'kit': kit, 'hull': hull,
                         'offset_x': n * gamestarts.SAME_START_OFFSET, 'presentation': tpl['presentation'],
                         'inventory_not_applied': tpl['inventory'] if 'inventory' in parts else {}, 'world_omitted': tpl['world_omitted'], 'story': story_k}
        if copies_k:
            slots[str(k)]['plots'] = copies_k
        if turns.get(k):   # launchers before it make no such copies and would refuse the save: for them the place has none
            slots[str(k)]['plots_before'] = []
        elif mode != 'factions' and any(e['id'] == plot_copies.TERRAN_WAY for e in copies_k):
            slots[str(k)]['plots_before'] = before_the_way(own, tpl['gamestart'], k, catalog, follow)
        if tpl.get('copies') and 'copies' not in parts:
            # COPIES (docs/MODS.md "The mod's own starts"): the start's stations and further ships, this slot's own copy,
            # made by the capture beside its hull; the n-th copy of one start (slot 1 taking it is copy 0) shifted by
            # n x COPY_OFFSET along x, so two players of one start never build inside each other. --omit K=copies: none.
            slots[str(k)]['copies'] = copies_offset(tpl['copies'], n)
            _check_copies(slots[str(k)]['copies'], k)
    if way_why and mode == 'factions':
        left_out.append({'slot': None, 'what': plot_copies.TERRAN_WAY, 'why': way_why})
    own_plots = []
    if mode == 'coop' and not template and any(e.get('shares') for v in slots.values() for e in v.get('plots') or ()) and \
            not plot_copies.hq_start(start_states(catalog, base_start)):   # a base start that comes with a headquarters: X4's script has it
        try:
            own_plots = [plot_copies.shared_hq_entry(1, catalog.scripts, base_start in way_starts)]
        except plot_copies.PlotError as error:
            left_out.append({'slot': 1, 'what': plot_copies.HQ, 'why': str(error)})
    # The kits must pass the identity plan's own rules (the same ones Lua applies on every client).
    if not template:
        ships = [f'{i:016x}' for i in range(1, players + 1)]
        try:
            identity.build_plan(players, mode, ships=ships, occupied_ship=ships[0], kits=[s['kit'] for s in slots.values()])
        except ValueError as error:
            raise SessionError(str(error)) from None
    # fixture 'none': the capture makes no fixture ships and the session names none (native_gate_scenarios.capture_battle_md);
    # a spec without the field (made before 24 Nov) has the battle fixture.
    return {'format': SPEC_FORMAT, 'base_start': base_start, 'base_class': base_class, 'base_parts': base_parts,
            'base_form': base_form, 'base_ship': base_ship, **({'base_seat': base_seat} if base_seat else {}),
            **({'player_hull': player_hull} if player_hull else {}),
            **({'template': True} if template else {}),
            'players': players, 'mode': mode, 'slots': slots, 'catalog': catalog.sources, 'fixture': 'none',
            'base_story': base_story(catalog, base_start),
            **({'own_plots': own_plots} if own_plots else {}),
            **({'left_out': left_out} if left_out else {}),
            **way_fields(slots, mode, base_start, catalog, [k for k in omit if plot_copies.TERRAN_WAY in omit[k]])}


LEFT_OUT = {'story': "their start's story", plot_copies.TERRAN_WAY: 'the Terran way to a headquarters',
            plot_copies.HQ: "X4's story of the headquarters"}


def left_out_words(entries):
    """The launcher's log lines of a spec's or a session's left_out."""
    return [('every slot' if e['slot'] is None else f"slot {e['slot']}") + f" begins without {LEFT_OUT[e['what']]}: {e['why']}"
            for e in entries or ()]


def left_out_config(session):
    """The config line that says it once in every player's chat (native_gate_chat.lua), [] when nothing is left out. Not
    for a continued session: it was said when the game began."""
    said = sorted({(e['slot'], e['what']) for e in (session or {}).get('left_out') or () if e.get('slot') and e.get('what') in LEFT_OUT})
    if not said or (session or {}).get('continue'):
        return []
    return ['X4LAN_CONFIG.native_gate_left_out = {' + ','.join(f"{{{int(k)},'{what}'}}" for k, what in said) + '}']


def way_data(catalog):
    """(the starts the Terran way begins with, its station, why not) of this PC's game data; ([], None, None) without the
    Terran DLC; ([], None, why) when one of X4's scripts is not in the shape we read (another mod's change)."""
    try:
        begins = plot_copies.way_starts(getattr(catalog, 'scripts', None))
        return (begins, plot_copies.way_station(catalog.scripts), None) if begins else ([], None, None)
    except plot_copies.PlotError as error:
        return [], None, str(error)


def before_field(slot):
    """A slot's 'plots_before' (before_the_way), kept beside its 'plots', {} without."""
    return {'plots_before': slot['plots_before']} if 'plots_before' in slot else {}


def before_the_way(story, start, k, catalog, follow):
    """Slot k's copies in one shared company as launchers without its own Terran way make them (0.29.7 and before): their start's
    story, the plots after it and the usual way. A save names them where those launchers look (saves.for_older): they make each
    copy again from the game's files, compare it, and would refuse a save that names one they cannot make."""
    try:
        return (plot_copies.story_entries(story, start, k, catalog.scripts, None, follow) +
                [plot_copies.shared_hq_entry(k, catalog.scripts, True)])
    except plot_copies.PlotError as error:   # not reached with the same scripts' own way made a moment ago
        raise SessionError(f'slot {k}: its story as its own copy: {error}') from None


def way_fields(slots, mode, base_start, catalog, without=(), own_plots=()):
    """way_field, and beside it what a launcher without copies of the way in one shared company has instead (saves.for_older)."""
    out = way_field(slots, mode, base_start, catalog, without, own_plots)
    if any('plots_before' in v for v in slots.values()) or 1 in (out.get('terran_way') or {}).get('slots', ()):
        before = {k: {'plots': v['plots_before'] if 'plots_before' in v else v.get('plots')} for k, v in slots.items()}
        out['terran_way_before'] = way_field(before, mode, base_start, catalog, without).get('terran_way')
    return out


def way_field(slots, mode, base_start, catalog, without=(), own_plots=()):
    """{'terran_way': ...} of a new or a continued session (terran_way), {} when no slot needs it. slots: those with a copy
    of the Terran way have a station each. shared: with one company, every slot 2..N without a copy that plays the story of a
    start the way begins with, when the base start does not begin it (without: slots that left it out): the first of them who
    comes begins the game's one script (way_actions); a friend who never comes keeps it from nobody. one: one shared company
    in which slots have copies (way_actions marks them: X4's own script is nobody of theirs)."""
    begins, station, _ = way_data(catalog)
    own, shared = [1] if any(e.get('id') == plot_copies.TERRAN_WAY for e in own_plots) else [], []   # player 1: a game carried on
    for k in sorted(slots, key=int):
        if any(e.get('id') == plot_copies.TERRAN_WAY for e in slots[k].get('plots') or ()):
            own.append(int(k))
            continue
        for e in slots[k].get('plots') or ():
            if (e.get('id') == plot_copies.STORY and mode != 'factions' and base_start not in begins and
                    e.get('module') in begins and int(k) not in without):
                shared.append({'slot': int(k), 'start': e['module']})
    one = {'one': True} if own and mode != 'factions' else {}
    return {'terran_way': {'station': station, 'slots': own, 'shared': shared, **one}} if station and (own or shared) else {}


def start_states(catalog, start):
    states = getattr(catalog, 'story_states', None)
    return states(start) if callable(states) else {}


def terran_way(data):
    """The checked 'terran_way' of a spec or a session, or None: {'station': plot_copies.way_station, 'slots': the slots with
    a copy of the Terran way (a station each), 'shared': [{'slot', 'start'}]: the slots whose story may begin the game's
    one script in a session of one company whose base start does not begin it}."""
    way = (data or {}).get('terran_way')
    if way is None:
        return None
    ok = (isinstance(way, dict) and way.get('one') in (None, True) and isinstance(way.get('slots'), list) and all(type(k) is int and (1 if way.get('one') else 2) <= k <= 8 for k in way['slots']) and
          isinstance(way.get('shared'), list) and
          all(isinstance(s, dict) and type(s.get('slot')) is int and 2 <= s['slot'] <= 8 and
              isinstance(s.get('start'), str) and plot_copies.START.fullmatch(s['start']) for s in way['shared']))
    if not ok:
        raise SessionError(f'not a Terran way: {way!r}')
    try:
        plot_copies.check_way_station(way.get('station'))
    except plot_copies.PlotError as error:
        raise SessionError(str(error)) from None
    return way


def way_actions(branch, way, k):
    """Our MD before slot k's stories begin (nothing for a slot without the Terran way): the station of its way, made as X4
    makes it where the world has none (plot_copies.way_station), WAY_APART metres beside the one before it, and kept from harm,
    signal leaks, mission offers and station staff as X4's setup of a Terran game keeps the world's own. With one company
    the game's one script is then begun (native_gate_hq_story_players.xml), as its own frame: it is nobody's until the
    player who brings it on takes it. Once in a game: by the first slot of 'shared' whose player comes."""
    shared = next((s for s in way['shared'] if s['slot'] == k), None) if way else None
    if not way or not (shared or k in way['slots']):
        return
    if shared:
        branch = ET.SubElement(branch, 'do_if', {'value': 'not md.$X4LAN_TerranWay?'})
    st, n = way['station'], way['slots'].index(k) + 1 if k in way['slots'] else 0
    mine = f'{plot_copies.WAY_STATION}.{{{k}}}'
    none = ET.SubElement(branch, 'do_if', {'value': f'not {plot_copies.WAY_STATION}?'})
    ET.SubElement(none, 'set_value', {'name': plot_copies.WAY_STATION, 'exact': 'table[]'})
    new = ET.SubElement(branch, 'do_if', {'value': f'not @{mine}.exists'})
    ET.SubElement(new, 'find_sector', {'name': '$waysector', 'macro': f"macro.{st['sector']}"})
    # Without a state X4 makes a building site: no module, no dock, no manager.
    station = ET.SubElement(new, 'create_station', {'name': '$waystation', 'macro': f"macro.{st['macro']}", 'sector': '$waysector',
                                                    'constructionplan': f"'{st['plan']}'", 'owner': f"faction.{st['owner']}",
                                                    'encyclopedia': 'true', 'state': 'componentstate.operational'})
    ET.SubElement(station, 'safepos', {axis: f'{v:g}' for axis, v in zip('xyz', [st['position'][0] + n * WAY_APART, *st['position'][1:]])})
    ET.SubElement(new, 'set_value', {'name': mine, 'exact': '$waystation'})
    keep = ET.SubElement(new, 'run_actions', {'ref': 'md.LIB_Generic.RequestObjectInvincibility'})
    ET.SubElement(keep, 'param', {'name': 'Object', 'value': '$waystation'})
    ET.SubElement(keep, 'param', {'name': 'RequesterCue', 'value': f'md.{STORY_SCRIPT}.{WAY_KEEPER}'})
    for group in ('md.Signal_Leaks.Manager.$ExcludedObjects', 'md.GenericMissions.Manager.$ExcludedOfferObjects',
                  'md.NPC_Instantiation.Instantiation.$ExcludedObjects'):
        none = ET.SubElement(new, 'do_if', {'value': f'not {group}?'})
        ET.SubElement(none, 'create_group', {'groupname': group})
        ET.SubElement(new, 'add_to_group', {'groupname': group, 'object': '$waystation'})
    if way.get('one') and not shared:   # X4's own script never goes to a player who has a copy (X4LAN_StoryAsk)
        none = ET.SubElement(branch, 'do_if', {'value': f'not {plot_copies.WAY_COPIES}?'})
        ET.SubElement(none, 'set_value', {'name': plot_copies.WAY_COPIES, 'exact': 'table[]'})
        ET.SubElement(branch, 'set_value', {'name': f'{plot_copies.WAY_COPIES}.{{{k}}}', 'exact': 'true'})
    if shared:
        ET.SubElement(branch, 'set_value', {'name': 'md.$X4LAN_TerranWay', 'exact': f"'{shared['start']}'"})
        plot = plot_copies.PLOTS[plot_copies.TERRAN_WAY]
        ET.SubElement(branch, 'signal_cue', {'cue': f"md.{plot['script']}.{plot['cue']}"})
    ET.SubElement(branch, 'debug_text', {'text': f"'[X4LAN] TERRAN_WAY slot={k} form={'shared' if shared else 'own'} station=%s "
                                                 f"sector=%s owner=%s time=%s'.[@{mine}, @{mine}.sector, @{mine}.owner, player.age]"})


def sleep_actions(branch, e, everybody=True):
    """Our MD before a copy of one shared company begins (plot_copies.share_way): X4's own script of that plot, which has begun
    the usual way with the game, stops it and sleeps until a copy hands its station over (X4LAN_Sleep in
    native_gate_hq_usual_way.xml, which looks itself whether it may). Once in a game, by the first copy that begins.
    everybody False: player 1 has no copy, the base start gave them the headquarters: that script stays theirs and is only told
    that the others have copies (each script hears its own station's researches alone)."""
    if not everybody:
        flag = f"md.{e['script']}.{e['cue']}.{plot_copies.SHARED_FLAG}"
        new = ET.SubElement(branch, 'do_if', {'value': f'not {flag}?'})
        ET.SubElement(new, 'set_value', {'name': flag, 'exact': 'false'})
        return
    sleep = f"md.{e['script']}.X4LAN_Sleep"
    new = ET.SubElement(branch, 'do_if', {'value': f'@{sleep}.state == cuestate.waiting'})
    ET.SubElement(new, 'signal_cue_instantly', {'cue': sleep})


def hq_plot(catalog, start, k, mode, scripts=(), turn=None):
    """Slot k's own copy of the headquarters plot (native_gate_plot_copies.hq_entry), or None: own companies (factions
    mode: each company its own headquarters, decision of 16 Nov) and a start whose story states give its player the
    headquarters (catalog.story_states; X4's own plot reads them for player 1 alone), the copy made from the catalog's
    script folder (this PC's game data). None in coop (one faction, one headquarters: player 1's plot is the players'),
    for a start without them, or when the slot has a copy of that script already (scripts)."""
    states = getattr(catalog, 'story_states', None)
    states = states(start) if callable(states) else {}
    if mode != 'factions' or not plot_copies.hq_start(states) or plot_copies.PLOTS[plot_copies.HQ]['script'] in scripts:
        return None
    try:
        return plot_copies.hq_entry(int(k), catalog.scripts, identity.pool(int(k)), start, states, turn)
    except plot_copies.PlotError as error:
        raise SessionError(f'slot {k}: the headquarters plot as its own copy: {error}') from None


def copies_offset(copies, n):
    """The copies of one start shifted for its n-th copy (stations and ships placed by position; a ship placed near its
    slot's hull moves with that hull)."""
    dx = n * gamestarts.COPY_OFFSET
    out = {'stations': [], 'ships': []}
    for s in copies.get('stations', ()):
        out['stations'].append(dict(s, position=[s['position'][0] + dx, s['position'][1], s['position'][2]]))
    for s in copies.get('ships', ()):
        pos = s['position']
        out['ships'].append(dict(s, position=[pos[0] + dx, pos[1], pos[2]] if pos else None))
    return out


def _check_story(story, slot):
    if not (isinstance(story, dict) and set(story) == {'extension', 'file', 'script', 'cue'}
            and (story['extension'] == 'base' or story['extension'] in STOCK_EXTENSIONS)
            and re.fullmatch(r'gs_[a-z0-9_]+\.xml', story['file'] or '') and NAME.fullmatch(story['script'] or '')
            and NAME.fullmatch(story['cue'] or '')):
        raise SessionError(f'slot {slot}: story {story!r} is no stock start script (extension, gs_*.xml, script, cue)')


def story_slots(slots):
    """{slot: story} of a spec's or a session's slots that run their start's story, in slot order."""
    found = {int(k): v['story'] for k, v in (slots or {}).items() if v.get('story')}
    for k, story in found.items():
        _check_story(story, k)
    scripts = [s['script'] for s in found.values()]
    if len(set(scripts)) != len(scripts):
        raise SessionError('two slots run the same start story: ' + ', '.join(sorted(scripts)))
    return dict(sorted(found.items()))


def add_plots(spec, plots, root):
    """Give slots their own copies of stock plots (native_gate_plot_copies.py; x4ls new-session --plot K=hq): plots is
    {slot: [plot id, ...]}, root this PC's unpacked game data. A slot's entries are its 'plots' in the spec and the session.
    Factions mode only: there a slot's copy names its own faction (x4lan_player<k>), so what its plot makes is its faction's;
    in coop the players are one faction and share what the first plot gives (user decision, 16 Nov).
    Slot 1 has no copy: its plot is the stock script. A plot with a form for it (hq_ready: the session begins with
    player 1's headquarters; in coop the one the players share) is the spec's and the session's 'first_plots'."""
    for k, ids in sorted((plots or {}).items()):
        if int(k) == 1:
            try:
                spec['first_plots'] = [plot_copies.first_entry(plot_id, root) for plot_id in ids]
                plot_copies.first_plots(spec)
                taken = {e['script'] for e in spec['first_plots']}   # his plot is X4's own script then, not a copy (own_plots)
                spec['own_plots'] = [e for e in spec.get('own_plots') or [] if e['script'] not in taken]
            except plot_copies.PlotError as error:
                raise SessionError(f'--plot 1: {error}') from None
            continue
        if spec.get('mode') != 'factions':
            raise SessionError('--plot is for factions mode: in coop the players are one faction and share the headquarters '
                               '(--plot 1=hq_ready begins a session with it)')
        slot = spec['slots'].get(str(k))
        if slot is None:
            raise SessionError(f'--plot {k}: slot {k} has no per-player start')
        if len(set(ids)) != len(ids):
            raise SessionError(f'--plot {k}: a plot named twice')
        after = [i for i in ids if (plot_copies.PLOTS.get(i) or {}).get('follows')]
        if after:   # a plot after a start's story comes with that story, as a copy of the same set (build_spec)
            raise SessionError(f"--plot {k}={after[0]}: it continues the story of {plot_copies.PLOTS[after[0]]['follows']} and "
                               f'comes with it (--start {k}=<that start> --omit {k}=world --story {k})')
        try:   # after the slot's story copies (build_spec), which begin first; a plot asked by name takes the place of the
            # slot's default copy of the same script (the headquarters plot of a start that comes with one, hq_plot)
            asked = {plot_copies.PLOTS[i]['script'] for i in ids if i in plot_copies.PLOTS}
            slot['plots'] = [e for e in slot.get('plots') or [] if not (e.get('id') == plot_copies.HQ and e.get('script') in asked)] + \
                [plot_copies.entry(plot_id, int(k), root, identity.pool(int(k))) for plot_id in ids]
            plot_copies.slot_plots({str(k): slot})
        except plot_copies.PlotError as error:
            raise SessionError(f'--plot {k}: {error}') from None
    return spec


BEGUN_TURN = 10000   # what a place's later copies are kept under in md.$X4LAN_StoryBegun: their code and this for every turn


def story_code(slot, index=0):
    """What X4LAN_Story.Begin is signalled with (event.param2): the slot for its start's story, the slot plus 100 times
    i for its i-th plot copy (i from 1). The probe's S.slot_story computes the same."""
    return int(slot) + 100 * int(index)


def story_patch(story):
    """The diff patch of one stock start script for a per-player story (X4's own patch format for extensions; selectors
    and our own lines only, generated on this PC and never in git). The script's root cue Start runs only when the GAME
    was started with that start (module=) and waits for the game start's setup cue. Patched it has no module and waits
    for its own signal (X4LAN_Story.Begin gives it in the slot's scope); nothing else changes: the cue stays static and
    the gate claims it for slot k at that signal (players/missions/mission_owners.h 'story'). Not an instance per signal: inside
    an instance a name of a cue in a branch that has not started yet is the static cue's, and the signal to it is lost
    (the first live run, 11 Nov)."""
    sel = f"/mdscript/cues/cue[@name='{story['cue']}']"
    return ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<!-- Generated by tools/dev/native_gate_session_start.py for one session (overlay only, never in git). -->\n'
            '<diff>\n'
            f' <remove sel="{sel}/@module" />\n'
            f' <replace sel="{sel}/conditions">\n'
            '  <conditions>\n   <event_cue_signalled />\n  </conditions>\n'
            ' </replace>\n'
            '</diff>\n')


WAY_KEEPER = 'WayKeeper'   # the static cue in whose name the Terran way's stations are kept from harm
WAY_APART = 25000   # metres between two players' stations of the Terran way


def story_md(stories, plots=None, first=None, way=None):
    """plots ({slot: [plot copy entries]}): each copy's root cue is begun the same way, under its own code (story_code).
    first (player 1's plots begun with their result, plot_copies.first_plots): the cue PlotReady, see there.
    The generated MD that begins slot k's story: the probe signals the galaxy inside slot k's scope at the same tick
    on every client (native_gate_story; tools/dev/native_gate_ui_replay_core.lua slot_story), this cue signals the
    start script's cue at once, so its first frame runs in that scope, where the gate claims it for slot k. A slot's
    story begins once (md.$X4LAN_StoryBegun is in every save, a join save too); the copies of a place that began anew are other
    scripts (plot_copies.suffix) and are kept there under codes of their own (BEGUN_TURN): the save holds the code of the copy
    that stood at their place in the list before. way: terran_way (way_actions)."""
    root = ET.Element('mdscript', {'name': STORY_SCRIPT, 'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance',
                                   'xsi:noNamespaceSchemaLocation': 'md.xsd'})
    cue = ET.SubElement(ET.SubElement(root, 'cues'), 'cue', {'name': STORY_BEGIN, 'instantiate': 'true'})
    ET.SubElement(ET.SubElement(cue, 'conditions'), 'event_object_signalled',
                  {'object': 'player.galaxy', 'param': f"'{STORY_SIGNAL}'"})
    actions = ET.SubElement(cue, 'actions')
    ET.SubElement(actions, 'set_value', {'name': '$slot', 'exact': 'event.param2'})
    new = ET.SubElement(actions, 'do_if', {'value': 'not md.$X4LAN_StoryBegun?'})
    ET.SubElement(new, 'set_value', {'name': 'md.$X4LAN_StoryBegun', 'exact': '[]'})
    turned = {story_code(k, i): BEGUN_TURN * e['turn'] + story_code(k, i)
              for k, entries in sorted((plots or {}).items()) for i, e in enumerate(entries, 1) if e.get('turn')}
    begun = '$begun' if turned else '$slot'
    if turned:
        ET.SubElement(actions, 'set_value', {'name': begun, 'exact': '$slot'})
        for i, (code, mark) in enumerate(sorted(turned.items())):
            branch = ET.SubElement(actions, 'do_elseif' if i else 'do_if', {'value': f'$slot == {code}'})
            ET.SubElement(branch, 'set_value', {'name': begun, 'exact': str(mark)})
    again = ET.SubElement(actions, 'do_if', {'value': f'md.$X4LAN_StoryBegun.indexof.{{{begun}}}'})
    ET.SubElement(again, 'debug_text', {'text': "'[X4LAN] STORY_MD slot=%s begun=before time=%s'.[$slot, player.age]"})
    for k, story in sorted(stories.items()):
        branch = ET.SubElement(actions, 'do_elseif', {'value': f'$slot == {int(k)}'})
        ET.SubElement(branch, 'append_to_list', {'name': 'md.$X4LAN_StoryBegun', 'exact': '$slot'})
        ET.SubElement(branch, 'debug_text', {'text': f"'[X4LAN] STORY_MD slot=%s script={story['script']} player=%s ship=%s sector=%s "
                                                     "time=%s'.[$slot, player.entity, player.ship, player.sector, player.age]"})
        ET.SubElement(branch, 'signal_cue_instantly', {'cue': f"md.{story['script']}.{story['cue']}"})
    for k, entries in sorted((plots or {}).items()):
        for i, e in enumerate(entries, 1):
            branch = ET.SubElement(actions, 'do_elseif', {'value': f'$slot == {story_code(k, i)}'})
            ET.SubElement(branch, 'append_to_list', {'name': 'md.$X4LAN_StoryBegun', 'exact': begun})
            if e.get('shares') and e['id'] == plot_copies.HQ:   # player 1 has a copy too: X4's own script waits for the first of them
                sleep_actions(branch, e, bool((plots or {}).get(1)))
            ET.SubElement(branch, 'debug_text', {'text': f"'[X4LAN] STORY_MD slot={int(k)} plot={e['id']} script={e['copy']} player=%s "
                                                         "ship=%s sector=%s time=%s'.[player.entity, player.ship, player.sector, player.age]"})
            carried = e['id'] == plot_copies.TERRAN_WAY and e.get('carried')
            if carried:   # a game saved before players had it: the running game says who still wants one
                wanted = plot_copies.way_wanted(int(k))
                ET.SubElement(branch, 'debug_text', {'text': f"'[X4LAN] WAY_CARRIED slot={int(k)} wanted=%s time=%s'.[{wanted}, player.age]"})
                branch = ET.SubElement(branch, 'do_if', {'value': wanted})
                stock = f"md.{plot_copies.PLOTS[plot_copies.TERRAN_WAY]['script']}.{plot_copies.PLOTS[plot_copies.TERRAN_WAY]['cue']}"
                # begun for the friends alone (way_actions 'shared') and nobody's yet: they all have their own now
                idle = ET.SubElement(branch, 'do_if', {'value': f'md.$X4LAN_TerranWay? and not @{stock}.$X4LAN_Taker and '
                                                                f'@{stock}.state != cuestate.cancelled'})
                ET.SubElement(ET.SubElement(idle, 'do_if', {'value': f'@{stock}.$MissionCue.hasmission'}),
                              'remove_mission', {'cue': f'{stock}.$MissionCue'})
                ET.SubElement(idle, 'cancel_cue', {'cue': stock})
            if carried or (i == 1 and not any(x.get('carried') for x in entries)):
                way_actions(branch, way, int(k))
            for name in e.get('before') or ():   # as X4's setup of a start tells the plot before it begins
                ET.SubElement(branch, 'set_value', {'name': f"md.{e['copy']}.{e['cue']}.{name}", 'exact': 'true'})
            ET.SubElement(branch, 'signal_cue_instantly', {'cue': f"md.{e['copy']}.{e['cue']}"})
    none = ET.SubElement(actions, 'do_else')
    ET.SubElement(none, 'debug_text', {'text': "'[X4LAN] STORY_MD slot=%s begun=no_story time=%s'.[$slot, player.age]"})
    # Diagnostic (native_gate_plot_debug = {{tick, code}, ...}; nothing signals it otherwise): a plot's own debug cue, in
    # the stock script (code 1+100*j, j the plot's place among the session's plot ids) and in a slot's copy (story_code);
    # a plot's d-th debug cue (from 1) has 1000*(d-1) more.
    # The copy's cue is under the root cue the slot owns, so its frame runs as that slot's player.
    # Only plots with debug cues take a place j (a start's story copy has none): the codes of a session without them are
    # what they were.
    debug = []
    ids = sorted(i for i in {e['id'] for entries in (plots or {}).values() for e in entries} | {e['id'] for e in first or ()}
                 if (plot_copies.PLOTS.get(i) or {}).get('debug'))
    for j, plot_id in enumerate(ids, 1):
        plot = plot_copies.PLOTS[plot_id]
        for d, name in enumerate(plot.get('debug') or ()):
            debug.append((story_code(1, j) + 1000 * d, f"md.{plot['script']}.{name}", 1, plot_id))
    for k, entries in sorted((plots or {}).items()):
        for i, e in enumerate(entries, 1):
            for d, name in enumerate((plot_copies.PLOTS.get(e['id']) or {}).get('debug') or ()):
                debug.append((story_code(k, i) + 1000 * d, f"md.{e['copy']}.{name}", int(k), e['id']))
    if debug:
        cue = ET.SubElement(root.find('cues'), 'cue', {'name': 'PlotDebug', 'instantiate': 'true'})
        ET.SubElement(ET.SubElement(cue, 'conditions'), 'event_object_signalled',
                      {'object': 'player.galaxy', 'param': "'x4lan_plot_debug'"})
        actions = ET.SubElement(cue, 'actions')
        for n, (code, path, k, plot_id) in enumerate(debug):
            branch = ET.SubElement(actions, 'do_if' if n == 0 else 'do_elseif', {'value': f'event.param2 == {code}'})
            ET.SubElement(branch, 'debug_text', {'text': f"'[X4LAN] PLOT_DEBUG slot={k} plot={plot_id} cue={path} time=%s'.[player.age]"})
            # signal_cue, not ..._instantly: the debug cue then runs as its own frame at the next MD update, as a plot's
            # steps do (hq3, 16 Nov: signalled instantly it ran inside this unowned cue's frame and the copy's station was
            # the plain player faction's instead of its slot's)
            ET.SubElement(branch, 'signal_cue', {'cue': path})
    # Player 1's plots begun with their result (x4ls new-session --plot 1=hq_ready): the probe signals the galaxy once, at
    # the same tick on every client and outside any slot's scope (native_gate_plot_ready, S.plot_ready), with the plot's
    # place in the list. The stock script's own cues do the work: the first ones run inside this frame, the next ones as
    # their own frames after it, and the phase that is over is cancelled (the script handles that itself). Once per
    # game: what was done is in every save (a resumed session, a join save), and a player faction that already has a
    # headquarters keeps it.
    if first:
        cue = ET.SubElement(root.find('cues'), 'cue', {'name': 'PlotReady', 'instantiate': 'true'})
        ET.SubElement(ET.SubElement(cue, 'conditions'), 'event_object_signalled',
                      {'object': 'player.galaxy', 'param': "'x4lan_plot_ready'"})
        actions = ET.SubElement(cue, 'actions')
        new = ET.SubElement(actions, 'do_if', {'value': 'not md.$X4LAN_PlotReady?'})
        ET.SubElement(new, 'set_value', {'name': 'md.$X4LAN_PlotReady', 'exact': '[]'})
        again = ET.SubElement(actions, 'do_if', {'value': 'md.$X4LAN_PlotReady.indexof.{event.param2}'})
        ET.SubElement(again, 'debug_text', {'text': "'[X4LAN] PLOT_READY plot=%s done=before time=%s'.[event.param2, player.age]"})
        for j, e in enumerate(first, 1):
            branch = ET.SubElement(actions, 'do_elseif', {'value': f'event.param2 == {j}'})
            ET.SubElement(branch, 'append_to_list', {'name': 'md.$X4LAN_PlotReady', 'exact': 'event.param2'})
            has = ET.SubElement(branch, 'do_if', {'value': 'player.headquarters'})
            ET.SubElement(has, 'debug_text', {'text': f"'[X4LAN] PLOT_READY plot={e['id']} done=has_headquarters time=%s'.[player.age]"})
            do = ET.SubElement(branch, 'do_else')
            ET.SubElement(do, 'debug_text', {'text': f"'[X4LAN] PLOT_READY plot={e['id']} script={e['script']} done=signalled "
                                                     "time=%s'.[player.age]"})
            for name in e['instantly']:
                ET.SubElement(do, 'signal_cue_instantly', {'cue': f"md.{e['script']}.{name}"})
            for name in e['signal']:
                ET.SubElement(do, 'signal_cue', {'cue': f"md.{e['script']}.{name}"})
            for name in e['cancel']:
                ET.SubElement(do, 'cancel_cue', {'cue': f"md.{e['script']}.{name}"})
    if way:   # it runs with the script's first frame, before any story begins, and is complete from then on
        ET.SubElement(root.find('cues'), 'cue', {'name': WAY_KEEPER})
    ET.indent(root, ' ')
    return ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<!-- Generated by tools/dev/native_gate_session_start.py for one session (overlay only, never in git). -->\n'
            + ET.tostring(root, encoding='unicode') + '\n')


def story_files(stories, plots=None, first=None, way=None):
    """{path inside the extension: text} of a session's stories: the patch of each start script (X4 reads a patch of
    another extension's file under extensions/<that extension>/ of ours; a base file at its own path) and the MD that
    begins them. The same files go into the capture overlay and every play overlay, so the session save is made with
    them and every client loads it with them."""
    if not stories and not plots and not first:
        return {}
    files = {f'md/{STORY_MD}': story_md(stories, plots, first, way)}
    if plots:   # the recipe of the slots' plot copies: every PC's launcher makes the copies from its own game
        files[plot_copies.RECIPE] = plot_copies.recipe_text(plots)
    for story in stories.values():
        where = '' if story['extension'] == 'base' else f"extensions/{story['extension']}/"
        files[f"{where}md/{story['file']}"] = story_patch(story)
    return files


def write_story_files(out, stories, plots=None, first=None, way=None):
    """Write story_files into an overlay folder (refuses to replace a file); returns the paths written."""
    written = []
    for name, text in sorted(story_files(stories, plots, first, way).items()):
        path = Path(out) / name
        if path.exists():
            raise SessionError(f'{path} exists; a story file never replaces an overlay file')
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')
        written.append(name)
    return written


def load_json(path, fmt):
    data = json.loads(Path(path).read_text(encoding='utf-8'))
    if data.get('format') != fmt:
        raise SessionError(f'{path}: not a {fmt} file')
    return data


def write_new(path, text):
    path = Path(path)
    if path.exists():
        raise SessionError(f'{path} exists; refusing to overwrite')
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')
    return path


# ---------------------------------------------------------------- capture

def hulls_md(spec, script=HULLS_SCRIPT, cue_name=HULLS_CUE, answer=None):
    """The generated MD that creates every per-player start's hull in the capture (overlay only, never in git):
    the stock ship macro with its stock loadout, at the start's zone position, owned by the player, one Wait order.
    It answers the capture script with the count, or -1 when any hull failed. script, cue_name, answer: another script of
    the same form (late_hulls_md: a continued game's new players' hulls) that also raises '<script>.<answer><k>' with each
    hull made."""
    root = ET.Element('mdscript', {'name': script, 'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance',
                                   'xsi:noNamespaceSchemaLocation': 'md.xsd'})
    cue = ET.SubElement(ET.SubElement(root, 'cues'), 'cue', {'name': cue_name})
    ET.SubElement(ET.SubElement(cue, 'conditions'), 'event_ui_triggered',
                  {'screen': f"'{script}'", 'control': f"'{cue_name}'"})
    actions = ET.SubElement(cue, 'actions')
    ET.SubElement(actions, 'set_value', {'name': '$ships', 'exact': '[]'})
    ET.SubElement(actions, 'set_value', {'name': '$failed', 'exact': "''"})
    copying = [k for k in spec['slots'] if spec['slots'][k].get('copies')] if script == HULLS_SCRIPT else []
    if copying:   # the copies of the slots' start property (COPIES): their list and, in own companies, the slots' factions
        ET.SubElement(actions, 'set_value', {'name': '$copies', 'exact': '[]'})
        ET.SubElement(actions, 'set_value', {'name': '$copyfailed', 'exact': "''"})
        if spec['mode'] == 'factions':
            ET.SubElement(actions, 'set_value', {'name': '$pools', 'exact': 'table[]'})
            each = ET.SubElement(actions, 'do_all', {'exact': 'lookup.faction.count', 'counter': '$i'})
            ET.SubElement(each, 'set_value', {'name': "$pools.{'$' + lookup.faction.{$i}.id}", 'exact': 'lookup.faction.{$i}'})
    own = spec.get('player_hull')
    if own:   # player 1's ship in place of the start's own: made beside it and the player put at its helm (teleport_player)
        for key in ('macro', 'loadout_ref'):
            if key in own and not NAME.fullmatch(own[key] or ''):
                raise SessionError(f'player hull: unsafe {key} {own[key]!r}')
        ET.SubElement(actions, 'set_value', {'name': '$own', 'exact': 'null'})
        ship = ET.SubElement(actions, 'create_ship', {'name': '$own', 'macro': f"macro.{own['macro']}", 'zone': 'player.ship.zone',
                                                      'seed': str(int(own['seed']))})
        ET.SubElement(ship, 'owner', {'exact': 'faction.player', 'overridenpc': 'true'})
        if own.get('loadout_ref'):
            _loadout_ref(ship, own['loadout_ref'])
        ET.SubElement(ship, 'safepos', {'value': 'player.ship.position', 'min': NEAR_MIN, 'max': NEAR_MAX})
        made = ET.SubElement(actions, 'do_if', {'value': '@$own.isoperational'})
        ET.SubElement(made, 'teleport_player', {'object': '$own', 'control': 'true', 'instant': 'true', 'force': 'true'})
        ET.SubElement(made, 'debug_text', {'text': "'[X4LAN] SESSION_HULL slot=1 macro=%s zone=%s sector=%s owner=%s'.[$own.macro.id, "
                                                   "$own.zone.macro.id, $own.sector.macro.id, $own.owner.id]"})
        late = ET.SubElement(actions, 'do_else')
        ET.SubElement(late, 'set_value', {'name': '$failed', 'exact': "$failed + ' 1'"})
        ET.SubElement(late, 'debug_text', {'text': "'[X4LAN] SESSION_HULL_FAILED slot=1 place=%s'.[player.ship.zone.macro.id]"})
    for key in sorted(spec['slots'], key=int):
        slot = spec['slots'][key]
        hull = slot['hull']
        _check_hull(hull, key)
        if not hull.get('loadout_ref'):   # a library loadout needs no create_loadout: create_ship takes it by name
            _hull_loadout(actions, hull)
        ET.SubElement(actions, 'set_value', {'name': '$ship', 'exact': 'null'})
        if hull['zone']:
            ET.SubElement(actions, 'find_zone', {'name': '$zone', 'macro': f"macro.{hull['zone']}"})
            found = ET.SubElement(actions, 'do_if', {'value': '@$zone.isclass.zone'})
            ship = ET.SubElement(found, 'create_ship', {'name': '$ship', 'macro': f"macro.{hull['macro']}", 'zone': '$zone',
                                                        'seed': str(int(hull['seed']))})
        else:   # a ship-only start with a sector position: the position is the sector's
            ET.SubElement(actions, 'find_sector', {'name': '$zone', 'macro': f"macro.{hull['sector']}"})
            found = ET.SubElement(actions, 'do_if', {'value': '@$zone.isclass.sector'})
            ship = ET.SubElement(found, 'create_ship', {'name': '$ship', 'macro': f"macro.{hull['macro']}", 'sector': '$zone',
                                                        'seed': str(int(hull['seed']))})
        ET.SubElement(ship, 'owner', {'exact': 'faction.player', 'overridenpc': 'true'})
        if hull.get('loadout_ref'):
            _loadout_ref(ship, hull['loadout_ref'])
        else:
            ET.SubElement(ship, 'loadout', {'loadout': '$loadout'})
        if hull.get('people'):   # the start's crew (gamestarts <people people=...>), as create_ship takes a people ref
            _people(ship, hull)
        if hull.get('pilot', True):   # an NPC pilot holds the Wait order; an unpiloted hull just lies there, as a parked ship does
            ET.SubElement(ET.SubElement(ship, 'pilot'), 'select', {'faction': 'faction.argon', 'tags': 'tag.aipilot'})
        if hull.get('near'):   # in open space near the start's station or sector (X4's own search for a free place)
            ET.SubElement(ship, 'safepos', {'value': f"position.[{hull['x']}m, {hull['y']}m, {hull['z']}m]", 'min': NEAR_MIN, 'max': NEAR_MAX})
        else:
            ET.SubElement(ship, 'position', {'x': f"{hull['x']}m", 'y': f"{hull['y']}m", 'z': f"{hull['z']}m"})
        ET.SubElement(ship, 'rotation', {'yaw': f"{hull['yaw']}deg", 'pitch': '0deg', 'roll': '0deg'})
        made = ET.SubElement(actions, 'do_if', {'value': '@$ship.isoperational'})
        if hull.get('pilot', True):
            ET.SubElement(made, 'create_order', {'object': '$ship', 'id': "'Wait'", 'default': 'true'})
        if hull.get('mods'):   # the start ship's equipment mods (gamestarts <modification><equipment>)
            mods = ET.SubElement(made, 'add_equipment_mods', {'object': '$ship'})
            ET.SubElement(mods, 'mods', {'list': '[' + ', '.join(f'ware.{w}' for w in hull['mods']) + ']'})
        ET.SubElement(made, 'append_to_list', {'name': '$ships', 'exact': '$ship'})
        if slot.get('copies') and script == HULLS_SCRIPT:
            # its start's stations and further ships, its own copy (after its hull: placed near it). Only in the capture:
            # a continued game's new player (late_hulls_md, made on every client at one tick) gets the ship alone: the
            # game's plan takes over a late player's hull and nothing else made there
            _check_copies(slot['copies'], key)
            _copies_md(made, key, slot, 'faction.player' if spec['mode'] != 'factions' else f"@$pools.$x4lan_player{int(key)}")
        if answer:
            ET.SubElement(made, 'raise_lua_event', {'name': f"'{script}.{answer}{int(key)}'", 'param': '$ship'})
        if script == LATE_SCRIPT and int(key) == 1 and not slot.get('walks'):   # walks: they stand where they stood, it is parked
            ET.SubElement(made, 'set_value', {'name': '$ship1', 'exact': '$ship'})
            ET.SubElement(made, 'teleport_player', {'object': '$ship', 'control': 'true', 'instant': 'true', 'force': 'true'})
            money = slot.get('money')
            if isinstance(money, int) and money >= 0:
                if spec.get('mode') == 'factions':
                    ET.SubElement(made, 'reward_player', {'money': f'{money}Cr - player.money'})
                elif money > 0:
                    ET.SubElement(made, 'reward_player', {'money': f'{money}Cr'})
            for item in slot.get('inventory') or ():
                ET.SubElement(made, 'add_inventory', {'entity': 'player.entity', 'ware': f"ware.{item['ware']}",
                                                      'exact': str(int(item['amount']))})
            bps = slot.get('blueprints') or ()
            if bps:
                ET.SubElement(made, 'add_blueprints', {'wares': '[' + ', '.join(f'ware.{w}' for w in bps) + ']'})
            if spec.get('mode') == 'factions':
                for rel in slot.get('reputation') or ():
                    val = '%g' % (int(rel['value']) / identity.VALUE_SCALE)
                    ET.SubElement(made, 'set_faction_relation',
                                  {'faction': 'faction.player', 'otherfaction': f"faction.{rel['faction']}", 'value': val})
                    ET.SubElement(made, 'set_faction_relation',
                                  {'faction': f"faction.{rel['faction']}", 'otherfaction': 'faction.player', 'value': val})
        ET.SubElement(made, 'debug_text', {'text': f"'[X4LAN] SESSION_HULL slot={key} gamestart={slot['gamestart']} "
                                                   "macro=%s zone=%s sector=%s owner=%s'.[$ship.macro.id, $ship.zone.macro.id, "
                                                   "$ship.sector.macro.id, $ship.owner.id]"})
        failed = ET.SubElement(actions, 'do_else')
        ET.SubElement(failed, 'set_value', {'name': '$failed', 'exact': f"$failed + ' {key}'"})
        ET.SubElement(failed, 'debug_text', {'text': f"'[X4LAN] SESSION_HULL_FAILED slot={key} place={hull['zone'] or hull['sector']} found=%s'.[@$zone.exists]"})
    ET.SubElement(actions, 'debug_text', {'text': "'[X4LAN] SESSION_HULLS created=%s failed=%s'.[$ships.count, $failed]"})
    if copying:
        ET.SubElement(actions, 'debug_text', {'text': "'[X4LAN] SESSION_COPIES_ALL made=%s failed=%s'.[$copies.count, $copyfailed]"})
    if not own:
        ET.SubElement(actions, 'raise_lua_event', {'name': f"'{script}.Ready'", 'param': "if $failed == '' then $ships.count else -1"})
        if script == LATE_SCRIPT and '1' in spec['slots'] and not spec['slots']['1'].get('walks'):
            seat1 = ET.SubElement(root.find('cues'), 'cue', {'name': 'Seat1', 'instantiate': 'true'})
            ET.SubElement(ET.SubElement(seat1, 'conditions'), 'event_ui_triggered',
                          {'screen': f"'{script}'", 'control': "'Seat1'"})
            s1_act = ET.SubElement(seat1, 'actions')
            need1 = ET.SubElement(s1_act, 'do_if',
                                  {'value': f"{cue_name}.$ship1? and @{cue_name}.$ship1.isoperational and player.occupiedship != {cue_name}.$ship1"})
            ET.SubElement(need1, 'teleport_player',
                          {'object': f'{cue_name}.$ship1', 'control': 'true', 'instant': 'true', 'force': 'true'})
            ET.SubElement(need1, 'debug_text',
                          {'text': f"'[X4LAN] LATE_HULL_SEAT1 ship=%s occupied=%s'.[{cue_name}.$ship1, player.occupiedship]"})
    else:   # the answer once player 1 pilots its new ship (the teleport takes some frames), or -1 after 60 s
        subs = ET.SubElement(cue, 'cues')
        # the teleport again every 3 s while the player is not at its helm (live 5 Dec: one teleport right after the
        # create left the player in its start ship; the seat MD's own way, which asks again until it pilots)
        again = ET.SubElement(subs, 'cue', {'name': 'OwnTry', 'instantiate': 'true', 'checkinterval': '3s'})
        ET.SubElement(ET.SubElement(again, 'conditions'), 'check_value', {'value': "$failed == '' and player.occupiedship != $own"})
        tried = ET.SubElement(again, 'actions')
        npc = ET.SubElement(tried, 'do_if', {'value': '@$own.pilot and $own.pilot != player.entity'})
        ET.SubElement(npc, 'dismiss_pilot', {'object': '$own'})
        ET.SubElement(tried, 'teleport_player', {'object': '$own', 'control': 'true', 'instant': 'true', 'force': 'true'})
        ET.SubElement(tried, 'debug_text', {'text': "'[X4LAN] SESSION_HULL_SEAT_TRY slot=1 occupied=%s container=%s'.[player.occupiedship, "
                                                    "@player.container.knownname]"})
        seated = ET.SubElement(subs, 'cue', {'name': 'OwnSeated', 'checkinterval': '1s'})
        ET.SubElement(ET.SubElement(seated, 'conditions'), 'check_value', {'value': "$failed != '' or player.occupiedship == $own"})
        done = ET.SubElement(seated, 'actions')
        ET.SubElement(done, 'debug_text', {'text': "'[X4LAN] SESSION_HULL_SEATED slot=1 occupied=%s failed=%s'.[player.occupiedship, $failed]"})
        ET.SubElement(done, 'raise_lua_event', {'name': f"'{HULLS_SCRIPT}.Ready'", 'param': "if $failed == '' then $ships.count else -1"})
        ET.SubElement(done, 'cancel_cue', {'cue': 'OwnLate'})
        ET.SubElement(done, 'cancel_cue', {'cue': 'OwnTry'})
        late = ET.SubElement(subs, 'cue', {'name': 'OwnLate'})
        ET.SubElement(late, 'delay', {'exact': '60s'})
        lact = ET.SubElement(late, 'actions')
        ET.SubElement(lact, 'debug_text', {'text': "'[X4LAN] SESSION_HULL_FAILED slot=1 seated=no occupied=%s'.[player.occupiedship]"})
        ET.SubElement(lact, 'raise_lua_event', {'name': f"'{HULLS_SCRIPT}.Ready'", 'param': '-1'})
        ET.SubElement(lact, 'cancel_cue', {'cue': 'OwnSeated'})
        ET.SubElement(lact, 'cancel_cue', {'cue': 'OwnTry'})
    ET.indent(root, ' ')
    return ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<!-- Generated by tools/dev/native_gate_session_start.py for one session save capture (overlay only, never in git). -->\n'
            + ET.tostring(root, encoding='unicode') + '\n')


# Late-spawned player hulls (X4LAN_LateHulls): used for a continued game's new players (continue.late, slots 3..8)
# AND for Option B+ fresh sessions built from a reusable base-start template save (top-level 'late_slots', slots 2..8).
# Every client creates them at the same gated tick (L.ASK=4) with fixed seeds and hands them to gate.pilot_slot_made
# at tick L.HAND=12. A start without a spot in space (hull 'near') has X4 search a free place there: the same one on every PC
# (one tick, the scripts' random numbers and the search's boxes are the session's: docs/native/history/safe_pos.md).
LATE_SCRIPT, LATE_CUE, LATE_ANSWER = 'X4LAN_LateHulls', 'Create', 'Ship'
LATE_MD = 'md/x4lan_late_hulls.xml'
LATE_HULL_BASE = 0x7f4c415445000000   # 'LATE' + slot index (same placeholder space as milestone.LATE_HULL_BASE)


def late_hull(k):
    """The placeholder saved ID of late slot k's hull (16 lowercase hex digits)."""
    return f'{LATE_HULL_BASE + int(k):016x}'


def is_late_hull(saved):
    """True when saved is a placeholder late_hull(k) ID (1..MAX_PLAYERS)."""
    try:
        value = int(str(saved), 16)
    except ValueError:
        return False
    return LATE_HULL_BASE < value <= LATE_HULL_BASE + MAX_PLAYERS


def late_slot_numbers(session):
    """Late slot numbers of a session: top-level 'late_slots' (fresh base-template games, or continued returning slots
    whose ship was sold/dismantled while on foot and replaced via X4LAN_LateHulls) and/or continue['late'] (continued
    saves with added or custom-start players)."""
    if not isinstance(session, dict):
        return []
    out = {int(k) for k in (session.get('late_slots') or ())}
    out.update(int(k) for k in ((session.get('continue') or {}).get('late') or ()))
    return sorted(out)


def can_use_template(spec, cards=None):
    """True when `spec` can be built from a reusable base-start template save via X4LAN_LateHulls (slots 2..8) with
    ZERO X4 capture:
    1. Slot 1 has no custom start card (import_start) and no player_hull override.
    2. Every slot 2..N has a space spawn (not hull.get('near')), no extra stations/fleets ('copies'),
       and no unpatched pre-NewGame stock 'story' script (plot_copies in 'plots' are template-safe).
    3. Standard no-fixture session (fixture == 'none') with 2..MAX_PLAYERS players."""
    if not isinstance(spec, dict):
        return False
    players = spec.get('players')
    if not isinstance(players, int) or isinstance(players, bool) or not 2 <= players <= MAX_PLAYERS:
        return False
    if spec.get('fixture', 'none') != 'none':
        return False
    if spec.get('player_hull'):
        return False
    if cards and (1 in cards or '1' in cards):
        return False
    spec_cards = spec.get('cards')
    if isinstance(spec_cards, dict) and (1 in spec_cards or '1' in spec_cards):
        return False
    slots = spec.get('slots')
    if not isinstance(slots, dict):
        return False
    expected = {str(k) for k in range(2, players + 1)}
    if set(slots) != expected:
        return False
    for k in sorted(expected, key=int):
        slot = slots[k]
        if not isinstance(slot, dict):
            return False
        hull = slot.get('hull')
        if not isinstance(hull, dict):
            return False
        if hull.get('near'):
            return False
        if slot.get('copies'):
            return False
        if slot.get('story'):
            return False
    return True


def session_from_template(template_session, spec, snapshot_path):
    """Build a fresh session.json dict from a reusable base-start template save (`template_session`) and `spec`
    without running X4 capture. Assigns placeholder saved IDs `late_hull(k)` for slots 2..N under top-level
    'late_slots' (NEVER setting 'continue', so fresh games never show continued-game UI wording)."""
    if not can_use_template(spec):
        raise SessionError('spec cannot use a base-start template save (slot 1 card, near spawn, copies, or stock story)')
    if not isinstance(template_session, dict) or template_session.get('base_start') != spec['base_start']:
        raise SessionError(f"template base_start {template_session.get('base_start') if isinstance(template_session, dict) else None!r} "
                           f"does not match spec {spec['base_start']!r}")
    snapshot = Path(snapshot_path)
    if not snapshot.is_file():
        raise SessionError(f'template save not found: {snapshot}')
    sha = scenarios.digest(snapshot)
    tpl_sha = (template_session.get('snapshot') or {}).get('sha256')
    if tpl_sha and tpl_sha != sha:
        raise SessionError(f'template save SHA-256 mismatch ({sha[:12]} != {tpl_sha[:12]})')
    order = sorted(spec['slots'], key=int)
    hulls = {k: late_hull(int(k)) for k in order}
    late_slots = [int(k) for k in order]
    slots = {}
    for k in order:
        v = spec['slots'][k]
        slots[k] = {'gamestart': v['gamestart'], 'class': v['class'], 'sector': v['hull']['sector'],
                    'ship': v['hull']['macro'], 'hull': v['hull'], 'late': True,
                    'world_omitted': v.get('world_omitted', []), 'story': None,
                    'plots': v.get('plots') or [], 'kit': v['kit'], **before_field(v)}
    out = {'format': SESSION_FORMAT, 'base_start': spec['base_start'], 'base_class': spec['base_class'],
           'mode': spec['mode'], 'players': spec['players'],
           'snapshot': {'path': 'session-save.xml.gz', 'sha256': sha, 'bytes': snapshot.stat().st_size},
           'seed': template_session.get('seed'), 'build': template_session.get('build'),
           'player_ship': template_session['player_ship'], 'player_macro': template_session.get('player_macro'),
           'player_sector': template_session['player_sector'],
           'fixture': list(template_session.get('fixture') or []),
           'fixture_form': template_session.get('fixture_form', 'none'),
           'hulls': hulls, 'late_slots': late_slots, 'slots': slots,
           'first_plots': plot_copies.first_plots(spec),
           **({'own_plots': spec['own_plots']} if spec.get('own_plots') else {}),
           'base_story': session_base_story(spec),
           **({'terran_way': terran_way(spec)} if terran_way(spec) else {}),
           **{key: spec[key] for key in ('terran_way_before', 'own_plots_before') if key in spec},
           **({'left_out': spec['left_out']} if spec.get('left_out') else {}),
           'spec_sha256': hashlib.sha256(json.dumps(spec, sort_keys=True).encode()).hexdigest()}
    if template_session.get('shipless'):
        out['shipless'] = True
    if template_session.get('universe'):
        out['universe'] = template_session['universe']
    if spec.get('cards'):
        out['cards'] = {k: {key: v[key] for key in ('start', 'name', 'base', 'sha256', 'sent', 'value') if key in v}
                        for k, v in spec['cards'].items()}
    return out


def _check_late_slot1(slot):
    """Validate slot 1's optional late custom-start kit fields (money, inventory, blueprints, reputation)."""
    money = slot.get('money')
    if money is not None and (not isinstance(money, int) or isinstance(money, bool) or not 0 <= money <= identity.MONEY_MAX):
        raise SessionError(f'late slot 1: invalid money {money!r}')
    for item in slot.get('inventory') or ():
        if (not isinstance(item, dict) or not NAME.fullmatch(str(item.get('ware') or ''))
                or not isinstance(item.get('amount'), int) or isinstance(item.get('amount'), bool)
                or not 1 <= item['amount'] <= identity.KIT_AMOUNT_MAX):
            raise SessionError(f'late slot 1: invalid inventory item {item!r}')
    for ware in slot.get('blueprints') or ():
        if not isinstance(ware, str) or not NAME.fullmatch(ware):
            raise SessionError(f'late slot 1: invalid blueprint {ware!r}')
    for rel in slot.get('reputation') or ():
        if (not isinstance(rel, dict) or not re.fullmatch(r'[a-z][a-z0-9_]{0,63}', str(rel.get('faction') or ''))
                or not isinstance(rel.get('value'), int) or isinstance(rel.get('value'), bool)
                or not -identity.VALUE_SCALE <= rel['value'] <= identity.VALUE_SCALE):
            raise SessionError(f'late slot 1: invalid reputation {rel!r}')


def late_slots_of(session):
    """{slot: session slot} of a session's late slots (top-level 'late_slots' or continue['late']), checked."""
    late = late_slot_numbers(session)
    out = {}
    for k in late:
        if k == 1:
            slot = (session or {}).get('late_slot1')
            if not (isinstance(slot, dict) and isinstance(slot.get('hull'), dict)):
                raise SessionError('late slot 1: no hull of its start in the session')
            _check_hull(slot['hull'], 1)
            _check_late_slot1(slot)
            out['1'] = slot
            continue
        slot = (session.get('slots') or {}).get(str(k))
        if not (isinstance(slot, dict) and slot.get('late') is True and isinstance(slot.get('hull'), dict)):
            raise SessionError(f'late slot {k}: no hull of its start in the session')
        _check_hull(slot['hull'], k)
        out[str(k)] = slot
    return out


def late_hulls_md(session):
    """The generated MD of a session's late hulls; None for a session without late slots."""
    slots = late_slots_of(session)
    if not slots:
        return None
    label = "for one continued session's new players" if (session or {}).get('continue') else "for one session's late-spawned players"
    return hulls_md({'slots': slots, 'mode': (session or {}).get('mode', 'coop')}, LATE_SCRIPT, LATE_CUE, LATE_ANSWER).replace(
        'for one session save capture', label)


def write_late_md(out, session):
    """The late hulls' MD in an overlay folder; [] for a session without late slots."""
    text = late_hulls_md(session)
    if text is None:
        return []
    path = Path(out) / LATE_MD
    if path.exists():
        raise SessionError(f'{path} exists; the late hulls file never replaces an overlay file')
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')
    return [LATE_MD]


def late_config_lines(session):
    """X4LAN_CONFIG.native_gate_late_slots of a continued session with new players: {[k]='<placeholder saved ID>'}."""
    slots = late_slots_of(session)
    if not slots:
        return []
    hulls = session.get('hulls') or {}
    ids = {}
    for k in slots:
        saved = session.get('player_ship') if int(k) == 1 else hulls.get(k)
        if not identity.saved(saved or ''):
            raise SessionError(f'late slot {k}: no placeholder hull ID')
        ids[int(k)] = saved
    return ['X4LAN_CONFIG.native_gate_late_slots = {' + ','.join(f"[{k}]='{ids[k]}'" for k in sorted(ids)) + '}']


LEVEL_LOADOUT = re.compile(r'level_([1-9][0-9]?|100)')


def _loadout_ref(ship, ref):
    """create_ship's loadout for a --hull loadout name: a library loadout by name, or 'level_NN' (NN 1..100): X4's own
    loadout made for the macro at that equipment level (create_ship <loadout><level>), for a hull without a library
    loadout (the pirate yacht ship_gen_m_yacht_01_a_macro, whose bare hull has no engines: it cannot fly)."""
    m = LEVEL_LOADOUT.fullmatch(ref)
    if m:
        ET.SubElement(ET.SubElement(ship, 'loadout'), 'level', {'exact': '%.2f' % (int(m[1]) / 100)})
    else:
        ET.SubElement(ship, 'loadout', {'ref': f"'{ref}'"})


def _hull_loadout(actions, hull, result='$loadout'):
    """create_loadout $loadout with the start's own loadout entries (engines, weapons, shields, turrets with their
    connection paths, the editor form's groups, ammunition and units, software, thrusters, crew)."""
    loadout = ET.SubElement(actions, 'create_loadout', {'result': result})
    macros = ET.SubElement(loadout, 'macros')
    for e in hull['equipment']:
        ET.SubElement(macros, e['kind'], {'macro': e['macro'], **({'path': e['path']} if e.get('path') else {})})
    if hull.get('groups'):
        groups = ET.SubElement(loadout, 'groups')
        for g in hull['groups']:
            ET.SubElement(groups, g['kind'], {'macro': g['macro'], 'group': g['group'], 'exact': str(int(g['exact']))})
    if hull['ammunition'] or hull.get('units'):
        ammo = ET.SubElement(loadout, 'ammunition')
        for macro, amount in sorted(hull['ammunition'].items()):
            ET.SubElement(ammo, 'ammunition', {'macro': macro, 'exact': str(int(amount))})
        for macro, amount in sorted((hull.get('units') or {}).items()):
            ET.SubElement(ammo, 'unit', {'macro': macro, 'exact': str(int(amount))})
    if hull['software']:
        soft = ET.SubElement(loadout, 'software')
        for ware in hull['software']:
            ET.SubElement(soft, 'software', {'ware': ware})
    if hull['thrusters']:
        virtual = ET.SubElement(loadout, 'virtualmacros')
        for macro in hull['thrusters']:
            ET.SubElement(virtual, 'thruster', {'macro': macro})
    if hull.get('crew'):
        crew = ET.SubElement(loadout, 'crew')
        for c in hull['crew']:
            ET.SubElement(crew, 'crew', {'role': c['role'], 'exact': str(int(c['exact']))})


def _people(ship, hull):
    """create_ship's crew: the start's people ref, with the editor's fill percentage when it names one."""
    if not hull.get('people'):
        return
    people = ET.SubElement(ship, 'people', {'ref': f"'{hull['people']}'"})
    if hull.get('people_fill') is not None:
        ET.SubElement(people, 'fillpercent', {'exact': '%g' % hull['people_fill']})


COPY_MANAGEMENT = 6   # a copied station's manager when its start gives no management value (a middling skill)


def _skills_md(person, skills):
    """create_cue_actor's / create_ship pilot's <skills>: the start's own values ({type: value}), in X4's skill order."""
    if skills:
        out = ET.SubElement(person, 'skills')
        for kind in gamestarts.SKILL_TYPES:
            if kind in skills:
                ET.SubElement(out, 'skill', {'type': kind, 'exact': str(int(skills[kind]))})


def _station_manager(actions, owner, skills=None):
    """A copied station's manager (live sm3, 18 Dec: the start's own station has one, its copy had none and would not
    trade): an NPC of the manager post, owned by the slot's company, put on the station's manager post, with the skills
    the start gives its manager a value (player 1's manager of the owner's start: management 8, its copy's had 6);
    management COPY_MANAGEMENT when the start names no value."""
    found = ET.SubElement(actions, 'do_if', {'value': '@$copy.isoperational'})
    actor = ET.SubElement(found, 'create_cue_actor', {'cue': 'this', 'name': '$copymanager'})
    ET.SubElement(actor, 'select', {'faction': 'faction.argon', 'tags': 'controlpost.manager.tag'})
    ET.SubElement(actor, 'owner', {'exact': owner})
    _skills_md(actor, {'management': COPY_MANAGEMENT, **(skills or {})})
    ET.SubElement(found, 'assign_control_entity', {'object': '$copy', 'actor': '$copymanager', 'post': 'controlpost.manager',
                                                   'transfer': 'true'})
    ET.SubElement(found, 'remove_cue_actor', {'actor': '$copymanager', 'cue': 'this'})


def _station_officers(actions):
    """A copied station's defence officer and engineer, made as X4's own scripts make them (the computers belong to no
    faction: the lookup names none; owner = the station's), as every station of player 1 and of the NPC factions has
    them: X4 lets a ship of another owner dock only at a station with a defence officer (bug-dockstore, 19 Dec 2026).
    In own companies the identity MD's CompanyStationOfficers also heals a continued session's stations; this gives a
    new session's copies both in either mode (coop: owned by X4's player, which that cue does not touch)."""
    found = ET.SubElement(actions, 'do_if', {'value': '@$copy.isoperational'})
    for post in ('defence', 'engineer'):
        need = ET.SubElement(found, 'do_if', {'value': f'not @$copy.controlentity.{{controlpost.{post}}} and '
                                                       f'$copy.canhavecontrolentity.{{controlpost.{post}}}'})
        made = ET.SubElement(need, 'create_control_entity', {'object': '$copy', 'post': f'controlpost.{post}'})
        ET.SubElement(made, 'select', {'tags': f'controlpost.{post}.tag'})
        ET.SubElement(made, 'owner', {'exact': '$copy.owner'})


def _station_plot(actions):
    """A copied station's build plot, paid as X4's own start scripts pay the plot of the player's start station
    (set_build_plot paid, the plot's own size): player 1's start stations of the owner's save carry a paid plot, their
    copies had none, so the station's plan editor showed the plot as not paid with its price and a plot extension charged
    the whole plot again; with the copy owned by X4's player (coop) the police scan also reports an unpaid plot."""
    found = ET.SubElement(actions, 'do_if', {'value': '@$copy.isoperational and $copy.buildplot.exists and not $copy.paidbuildplot.exists'})
    ET.SubElement(found, 'set_build_plot', {'object': '$copy', 'paid': 'true', 'x': '$copy.buildplot.max.x',
                                            'y': '$copy.buildplot.max.y', 'z': '$copy.buildplot.max.z'})


def _copies_md(actions, key, slot, owner):
    """The capture's own copy of slot k's start property (stations, then ships in the start's order, then commanders),
    each made in its sector at the start's position shifted by the slot's copy offset (build_spec), a ship without a
    position near slot k's hull. owner: the MD expression of the slot's company. Every made object goes into $copies
    with its slot; a failed one into $copyfailed (the capture's answer stays the hulls' own)."""
    copies = slot.get('copies') or {}
    ET.SubElement(actions, 'set_value', {'name': f'$made{key}', 'exact': 'table[]'})
    for s in copies.get('stations', ()):
        x, y, z = s['position']
        ET.SubElement(actions, 'set_value', {'name': '$copy', 'exact': 'null'})
        ET.SubElement(actions, 'find_sector', {'name': '$csector', 'macro': f"macro.{s['sector']}"})
        found = ET.SubElement(actions, 'do_if', {'value': '@$csector.isclass.sector'})
        made = ET.SubElement(found, 'create_station', {'name': '$copy', 'macro': f"macro.{s['macro']}", 'constructionplan': f"'{s['plan']}'",
                                                       'owner': owner, 'sector': '$csector', 'state': 'componentstate.operational'})
        ET.SubElement(made, 'position', {'x': f'{x}m', 'y': f'{y}m', 'z': f'{z}m'})
        _station_manager(found, owner, s.get('manager_skills'))
        _station_officers(found)
        _station_plot(found)
        _copy_made(actions, key, s, 'station')
    for s in copies.get('ships', ()):
        _hull_loadout(actions, s, result='$copyloadout')
        ET.SubElement(actions, 'set_value', {'name': f"$made{key}.{{'${s['id']}'}}", 'exact': '[]'})
        if s['sector']:
            ET.SubElement(actions, 'find_sector', {'name': '$csector', 'macro': f"macro.{s['sector']}"})
        else:   # the start names no place: beside the slot's hull, as X4 puts such a ship beside the player's
            ET.SubElement(actions, 'set_value', {'name': '$csector', 'exact': '$ship.sector'})
        each = ET.SubElement(actions, 'do_all', {'exact': str(int(s['count'])), 'counter': '$n'})
        ET.SubElement(each, 'set_value', {'name': '$copy', 'exact': 'null'})
        found = ET.SubElement(each, 'do_if', {'value': '@$csector.isclass.sector'})
        ship = ET.SubElement(found, 'create_ship', {'name': '$copy', 'macro': f"macro.{s['macro']}", 'sector': '$csector'})
        ET.SubElement(ship, 'owner', {'exact': owner, 'overridenpc': 'true'})
        ET.SubElement(ship, 'loadout', {'loadout': '$copyloadout'})
        _people(ship, s)
        pilot = ET.SubElement(ship, 'pilot')
        ET.SubElement(pilot, 'select', {'faction': 'faction.argon', 'tags': 'tag.aipilot'})
        _skills_md(pilot, s.get('pilot_skills'))   # the start's pilot skills with a value (player 1's pilot has them)
        if s['position'] is not None:
            x, y, z = s['position']
            ET.SubElement(ship, 'safepos', {'value': f'position.[{x}m, {y}m, {z}m]', 'min': '0m', 'max': '2km'})
        else:   # near the slot's own hull when it is in that sector, else near the sector's centre
            ET.SubElement(ship, 'safepos', {'value': "if @$ship.sector == $csector then $ship.position else position.[0m, 0m, 0m]",
                                            'min': '1km', 'max': '4km'})
        _copy_made(each, key, s, 'ship', listed=f"$made{key}.{{'${s['id']}'}}")
    for s in copies.get('ships', ()):
        if not s.get('commander'):
            continue
        cmd = f"@$made{key}.{{'${s['commander']}'}}"
        sub = ET.SubElement(actions, 'do_all', {'exact': f"@$made{key}.{{'${s['id']}'}}.count", 'counter': '$n'})
        lead = ET.SubElement(sub, 'do_if', {'value': f"{cmd}.count gt 0"})
        ET.SubElement(lead, 'set_object_commander', {'object': f"$made{key}.{{'${s['id']}'}}.{{$n}}", 'commander': f"{cmd}.{{1}}"})
    ET.SubElement(actions, 'debug_text', {'text': f"'[X4LAN] SESSION_COPIES slot={key} gamestart={slot['gamestart']} "
                                                  f"made=%s owner=%s'.[$copies.count, {owner}]"})


def _copy_made(actions, key, entry, kind, listed=None):
    made = ET.SubElement(actions, 'do_if', {'value': '@$copy.isoperational'})
    ET.SubElement(made, 'append_to_list', {'name': '$copies', 'exact': '$copy'})
    if listed is None:   # a station: one per entry
        ET.SubElement(made, 'set_value', {'name': f"$made{key}.{{'${entry['id']}'}}", 'exact': '[$copy]'})
    else:
        ET.SubElement(made, 'append_to_list', {'name': listed, 'exact': '$copy'})
    ET.SubElement(made, 'debug_text', {'text': f"'[X4LAN] SESSION_COPY slot={key} {kind}={entry['id']} macro=%s sector=%s owner=%s "
                                               "x=%s z=%s'.[$copy.macro.id, $copy.sector.macro.id, $copy.owner.id, "
                                               "$copy.position.x, $copy.position.z]"})
    failed = ET.SubElement(actions, 'do_else')
    ET.SubElement(failed, 'set_value', {'name': '$copyfailed', 'exact': f"$copyfailed + ' {key}:{entry['id']}'"})
    ET.SubElement(failed, 'debug_text', {'text': f"'[X4LAN] SESSION_COPY_FAILED slot={key} {kind}={entry['id']} macro={entry['macro']}'"})


def seat_md(macro, foot=False):
    """The generated MD of a capture whose base start puts the player inside a station with a ship of its own (base
    form 'docked' or 'seat', native_gate_gamestarts.base_form): asked by the capture script, it answers 1 at once when
    the player pilots a ship already (the ship it occupies has the player as its pilot: the test X4's autopilot script
    makes); else it finds the player's ship of that macro nearest the player (docked or standing in a docking bay:
    recursive, inside the station), dismisses an NPC pilot of that ship (the stock way to free a pilot seat: the trade
    start gives its scout a Teladi AI pilot, and teleport_player then put the player aboard but not at the helm, so the
    UI had no occupied ship to undock; 23 Nov 2026, third run) and seats the player in it with X4's own
    teleport_player; it answers whether the player now pilots it (1) or not yet (0); the script asks again until it
    does. Asked 'Free' after the script's undock (UndockPlayerShip), it answers whether the player's ship is out of
    the station: not docked and its parent a zone (1), or not yet (0)."""
    if not NAME.fullmatch(macro or ''):
        raise SessionError(f'unsafe seat macro {macro!r}')
    root = ET.Element('mdscript', {'name': SEAT_SCRIPT, 'xmlns:xsi': 'http://www.w3.org/2001/XMLSchema-instance',
                                   'xsi:noNamespaceSchemaLocation': 'md.xsd'})
    cues = ET.SubElement(root, 'cues')
    if foot:
        # base form 'foot': the player stays on foot where X4 put it; the ship is only found and named in the save
        # (FOOT_CUE.$ship, a completed cue's component variable: snapshot_header reads it as slot 1's ship).
        ET.SubElement(cues, 'cue', {'name': FOOT_CUE})
    cue = ET.SubElement(cues, 'cue', {'name': 'Seat', 'instantiate': 'true'})
    ET.SubElement(ET.SubElement(cue, 'conditions'), 'event_ui_triggered', {'screen': f"'{SEAT_SCRIPT}'", 'control': "'Seat'"})
    actions = ET.SubElement(cue, 'actions')
    ET.SubElement(actions, 'find_ship', {'name': '$ships', 'trueowner': 'faction.player', 'macro': f'macro.{macro}',
                                         'space': 'player.sector', 'recursive': 'true', 'multiple': 'true',
                                         'sortbydistanceto': 'player.entity'})
    if foot:
        found = ET.SubElement(actions, 'do_if', {'value': '$ships.count gt 0'})
        ET.SubElement(found, 'set_value', {'name': f'{FOOT_CUE}.$ship', 'exact': '$ships.{1}'})
        ET.SubElement(actions, 'debug_text', {'text': "'[X4LAN] SESSION_FOOT_SHIP found=%s ship=%s macro=%s station=%s player_container=%s "
                                                      "room=%s'.[$ships.count, @$ships.{1}, @$ships.{1}.macro.id, "
                                                      "@$ships.{1}.container.macro.id, @player.entity.container.macro.id, @player.room.macro.id]"})
        ET.SubElement(actions, 'raise_lua_event', {'name': f"'{SEAT_SCRIPT}.Seated'",
                                                   'param': f'if {FOOT_CUE}.$ship? and {FOOT_CUE}.$ship.exists then 1 else 0'})
        ET.indent(root, ' ')
        return ('<?xml version="1.0" encoding="utf-8"?>\n'
                '<!-- Generated by tools/dev/native_gate_session_start.py for one session save capture (overlay only, never in git). -->\n'
                + ET.tostring(root, encoding='unicode') + '\n')
    found = ET.SubElement(actions, 'do_if', {'value': f'not {SEAT_PILOT} and $ships.count gt 0'})
    npc = ET.SubElement(found, 'do_if', {'value': '@$ships.{1}.pilot and $ships.{1}.pilot != player.entity'})
    ET.SubElement(npc, 'debug_text', {'text': "'[X4LAN] SESSION_SEAT_DISMISS ship=%s pilot=%s'.[$ships.{1}, $ships.{1}.pilot.knownname]"})
    ET.SubElement(npc, 'dismiss_pilot', {'object': '$ships.{1}'})
    ET.SubElement(found, 'teleport_player', {'object': '$ships.{1}', 'instant': 'true', 'force': 'true', 'control': 'true'})
    ET.SubElement(found, 'debug_text', {'text': "'[X4LAN] SESSION_SEAT ship=%s macro=%s station=%s dock=%s'.[$ships.{1}, "
                                                "$ships.{1}.macro.id, @$ships.{1}.container.macro.id, @$ships.{1}.dock]"})
    ET.SubElement(actions, 'debug_text', {'text': "'[X4LAN] SESSION_SEAT_ASK found=%s ship=%s occupied=%s pilot=%s container=%s'.["
                                                  "$ships.count, player.ship, player.occupiedship, @player.occupiedship.pilot.knownname, "
                                                  "@player.container.knownname]"})
    ET.SubElement(actions, 'raise_lua_event', {'name': f"'{SEAT_SCRIPT}.Seated'", 'param': f'if {SEAT_PILOT} then 1 else 0'})
    free = ET.SubElement(root.find('cues'), 'cue', {'name': 'Free', 'instantiate': 'true'})
    ET.SubElement(ET.SubElement(free, 'conditions'), 'event_ui_triggered', {'screen': f"'{SEAT_SCRIPT}'", 'control': "'Free'"})
    asked = ET.SubElement(free, 'actions')
    ET.SubElement(asked, 'set_value', {'name': '$free', 'exact': 'if player.ship and not player.ship.dock and '
                                                                  '@player.ship.parent.isclass.zone then 1 else 0'})
    ET.SubElement(asked, 'debug_text', {'text': "'[X4LAN] SESSION_FREE free=%s ship=%s dock=%s parent=%s'.[$free, "
                                                "player.ship, @player.ship.dock, @player.ship.parent.knownname]"})
    ET.SubElement(asked, 'raise_lua_event', {'name': f"'{SEAT_SCRIPT}.Free'", 'param': '$free'})
    ET.indent(root, ' ')
    return ('<?xml version="1.0" encoding="utf-8"?>\n'
            '<!-- Generated by tools/dev/native_gate_session_start.py for one session save capture (overlay only, never in git). -->\n'
            + ET.tostring(root, encoding='unicode') + '\n')


def build_capture(spec, fixedtick_dll, out):
    hulls = len(spec['slots'])
    form = spec.get('base_form') or 'space'
    extra_md = {HULLS_MD: hulls_md(spec)} if hulls else {}
    extra = [f'X4LAN_CONFIG.native_gate_snapshot_hulls = {hulls}'] if hulls else []
    if spec.get('player_hull'):   # player 1 at the helm of its own hull: the seat's click by the bot's seat finder
        extra.append('X4LAN_CONFIG.native_gate_snapshot_player_hull = true')
    if spec.get('base_seat'):   # docked and seat forms: the player sits in the start's ship and undocks before the fixture
        extra_md[SEAT_MD] = seat_md(spec['base_seat']['macro'], foot=form == 'foot')
        extra.append(f"X4LAN_CONFIG.native_gate_snapshot_seat = \"{spec['base_seat']['macro']}\"")
        if form != 'foot':   # foot: the seat step only finds the ship; the player stays on foot, nothing undocks
            extra.append('X4LAN_CONFIG.native_gate_snapshot_undock = true')
    out = scenarios.build_capture_overlay(spec['base_start'], fixedtick_dll, out, allowed={spec['base_start']},
                                          extra_md=extra_md, extra_config=extra, form=form,
                                          fixture=spec.get('fixture', 'battle'))
    if spec.get('player_hull'):   # the bot's seat finder before the capture script (a table of its own: no mission bot runs)
        (out / 'ui/native_gate_capture_seat.lua').write_text('X4LAN_MISSION_BOT = X4LAN_MISSION_BOT or {}\n', encoding='utf-8')
        shutil.copy2(Path(__file__).resolve().parent / 'native_gate_bot_ship_find.lua', out / 'ui/native_gate_bot_ship_find.lua')
        files = (out / 'ui.xml.files').read_text(encoding='utf-8')
        (out / 'ui.xml.files').write_text('ui/native_gate_capture_seat.lua\nui/native_gate_bot_ship_find.lua\n' + files, encoding='utf-8')
        scenarios.write_manifest(out)
    if write_story_files(out, story_slots(spec['slots']), plot_copies.all_plots(spec),
                         plot_copies.first_plots(spec), terran_way(spec)):   # the save is made with the patched start scripts
        scenarios.write_manifest(out)
    if (spec['mode'] == 'factions' and hulls) or spec.get('template'):
        # The kits' wallet steps set x4lan_player<k>'s own account: the new game is made with the pool library that
        # gives the pool factions their accounts (a frozen base predates them), in case X4 creates them only then.
        # Template saves always ship POOL_LIBRARY so they work for both coop and factions sessions.
        (out / POOL_LIBRARY).parent.mkdir(parents=True, exist_ok=True)
        (out / POOL_LIBRARY).write_bytes((EXTENSION / POOL_LIBRARY).read_bytes())
        scenarios.write_manifest(out)
    return out


def capture_command(spec, overlay, collect, lane_tool=LANE_TOOL, base=LANE_BASE, label='native-session'):
    S = spec['base_start']
    hulls = len(spec['slots'])
    expect = ['NATIVE_SNAPSHOT SAVE_REQUEST', f'NATIVE_SNAPSHOT GAMESTART id={S}'] + ([f'NATIVE_SNAPSHOT HULLS_READY count={hulls}'] if hulls else [])
    if spec.get('base_seat'):
        expect += ['NATIVE_SNAPSHOT SEATED'] + ([] if spec.get('base_form') == 'foot' else ['NATIVE_SNAPSHOT UNDOCKED'])
    fail = ('NATIVE_SNAPSHOT ERROR|Error while executing.*native_gate_snapshot|Error in MD cue md.X4LAN_NativeGate'
            '|Error in MD cue md.X4LAN_SessionHulls(?!.*Evaluated EquipmentModsDefinition ware)|SESSION_HULL_FAILED'
            '|Error in MD cue md.X4LAN_SessionSeat')   # a mod X4 cannot place leaves the hull whole (session.CAPTURE_NOT_FAIL)
    parts = ['python tools/dev/native_gate_lane.py', f'--lane-tool {lane_tool}', '--capture-snapshot --', 'run --agent native-lockstep',
             f'--label {label}', '--timeout 420 --wait 180 --settle 2', f'--base {base}', f'--overlay {overlay}', f'--gamestart {S}',
             f'--seed {CAPTURE_SEED}', '--until "NATIVE_SNAPSHOT SAVED"'] + [f'--expect "{e}"' for e in expect] + \
            [f'--fail-on "{fail}"', f'--collect {collect}']
    return ' \\\n    '.join(parts)


# ---------------------------------------------------------------- register

def _stream(path):
    import io
    stack = []
    with io.BufferedReader(gzip.GzipFile(path, 'rb'), 1 << 20) as source:
        for event, element in ET.iterparse(source, events=('start', 'end')):
            if event == 'start':
                stack.append(element)
                yield stack
            else:
                stack.pop()
                if stack:
                    stack[-1].remove(element)
                element.clear()


def saved_list(path, script, cue, var):
    """The saved component IDs of one completed cue's list variable, in list order."""
    ref = []
    for nodes in _stream(path):
        if [n.tag for n in nodes] == ['savegame', 'md', 'script', 'cue', 'vars', 'value'] and nodes[2].get('name') == script \
                and nodes[3].get('name') == cue and nodes[-1].get('name') == var:
            if nodes[3].get('state') != 'complete' or nodes[-1].get('type') != 'list':
                raise SessionError(f'{script}.{cue}.{var} is not a completed saved list')
            ref.append(nodes[-1].get('value'))
    if len(ref) != 1 or not re.fullmatch(r'[1-9][0-9]*', ref[0] or ''):
        raise SessionError(f'save needs exactly one {script}.{cue}.{var} list, found {len(ref)}')
    ids, lists = [], 0
    for nodes in _stream(path):
        if len(nodes) < 4 or [n.tag for n in nodes[:4]] != ['savegame', 'script', 'refs', 'ref'] or nodes[2].get('type') != 'list' \
                or nodes[3].get('id') != ref[0]:
            continue
        if len(nodes) == 4:
            lists += 1
            continue
        value = nodes[-1]
        if len(nodes) != 5 or value.tag != 'value' or value.get('type') != 'component' or \
                not re.fullmatch(r'\[0x[0-9a-f]{1,16}\]', value.get('value', '')):
            raise SessionError(f'{script}.{cue}.{var} must hold direct component references')
        ids.append(f"{int(value.get('value')[3:-1], 16):016x}")
    if lists != 1:
        raise SessionError(f'{script}.{cue}.{var}: list {ref[0]} found {lists} times')
    return ids


SAVED_ID = re.compile(r'\[0x[0-9a-f]{1,16}\]')
PLACE_CLASS = re.compile(rb'(?<![\w:.-])class="(zone|sector)"')
HOLDER_CLASS = re.compile(rb'(?<![\w:.-])class="(?:station|ship_\w+)"')   # holds rooms a player stands in
MACRO = re.compile(rb'(?<![\w:.-])macro="([^"]*)"')
SAVED_ATTR = re.compile(rb'(?<![\w:.-])id="\[0x([0-9a-f]{1,16})\]"')


def components(path, ids):
    """saved ID -> {class, macro, owner, zone, sector} of the given components (ancestor zone and sector macros), with
    wreck: True for a destroyed one (X4 keeps it, with its ID and its owner, for about 30 minutes: state="wreck"), and
    in: the ship or station that holds it, the nearest one (save_lines.holder).
    One pass over the save's component lines (save_lines: X4 writes one element per line; 11 Dec: the ElementTree pass
    of before took 11.8 s of a 54 MB save's continue); of the ancestors only the zones and sectors are kept, each with
    its depth in the component tree."""
    wanted, out = set(ids), {}
    depth, places = 0, []   # places: (depth, b'zone' | b'sector', macro bytes) of the open zones and sectors
    holders = []   # (depth, line) of the open ships and stations
    for block in save_lines.blocks(path):
        if not out and depth == 0 and not places and not save_lines.shaped(block):
            return _components_tree(path, ids)   # a save not written as X4 writes one (a test's)
        for m in save_lines.LINE.finditer(block):
            if m.group(1):
                if not m.group(2):
                    depth -= 1
                    while places and places[-1][0] > depth:
                        places.pop()
                    while holders and holders[-1][0] > depth:
                        holders.pop()
                continue
            raw = m.group(2)
            got = SAVED_ATTR.search(raw)
            if got is not None and f"{int(got.group(1), 16):016x}" in wanted:
                a = save_lines.attributes(raw)
                if SAVED_ID.fullmatch(a.get('id', '')):
                    saved = f"{int(a['id'][3:-1], 16):016x}"
                    if saved in out:
                        raise SessionError(f'component {saved} appears twice in the save')
                    zone = next((macro for _, c, macro in reversed(places) if c == b'zone'), None)
                    sector = next((macro for _, c, macro in reversed(places) if c == b'sector'), None)
                    out[saved] = {'class': a.get('class'), 'macro': a.get('macro'), 'owner': a.get('owner'),
                                  'zone': save_lines.value(zone), 'sector': save_lines.value(sector),
                                  **({'wreck': True} if a.get('state') == 'wreck' else {}),
                                  **save_lines.holder([save_lines.attributes(holders[-1][1])] if holders else [])}
            if m.group(0).rstrip().endswith(b'/>'):
                continue
            depth += 1
            if b'class="zone"' in raw or b'class="sector"' in raw:
                kind = PLACE_CLASS.search(raw)
                if kind is not None:
                    macro = MACRO.search(raw)
                    places.append((depth, kind.group(1), macro.group(1) if macro else None))
            elif (b'class="ship_' in raw or b'class="station"' in raw) and HOLDER_CLASS.search(raw):
                holders.append((depth, raw))
    return out


def _components_tree(path, ids):
    """components with ElementTree (the reading until 11 Dec): a save of another shape."""
    wanted, out = set(ids), {}
    for nodes in _stream(path):
        e = nodes[-1]
        if e.tag != 'component' or not SAVED_ID.fullmatch(e.get('id', '')):
            continue
        saved = f"{int(e.get('id')[3:-1], 16):016x}"
        if saved not in wanted:
            continue
        if saved in out:
            raise SessionError(f'component {saved} appears twice in the save')
        above = [n for n in nodes[:-1] if n.tag == 'component']
        zone = next((n.get('macro') for n in reversed(above) if n.get('class') == 'zone'), None)
        sector = next((n.get('macro') for n in reversed(above) if n.get('class') == 'sector'), None)
        out[saved] = {'class': e.get('class'), 'macro': e.get('macro'), 'owner': e.get('owner'), 'zone': zone, 'sector': sector,
                      **({'wreck': True} if e.get('state') == 'wreck' else {}), **save_lines.holder(above)}
    return out


def register(spec, snapshot):
    """session.json content for a captured save of this spec; refuses a save that does not match it."""
    snapshot = Path(snapshot)
    sha = scenarios.digest(snapshot)
    header = scenarios.snapshot_header(snapshot)
    if header['start'] != spec['base_start']:
        raise SessionError(f"save start {header['start']} is not the session base start {spec['base_start']}")
    shipless = spec.get('base_form') == 'shipless'
    if shipless:   # the player owns no ship: whatever ship it stands in (Queen's Herald: an NPC ship) is not slot 1's
        header = scenarios.snapshot_header(snapshot, shipless=True)
    if spec.get('base_form') == 'foot' and header['player'].get('aboard', True):
        raise SessionError('base form foot: the save has player 1 aboard a ship, the start puts it on foot')
    if spec.get('base_form') in ('docked', 'seat', 'foot') and spec.get('base_ship') and header['player']['macro'] != spec['base_ship']:
        raise SessionError(f"save player sits in {header['player']['macro']}, the base start ({spec['base_form']}) gives "
                           f"{spec['base_ship']}")
    import build_native_gate_overlay as builder
    fixture = [] if spec.get('fixture') == 'none' else builder.snapshot_fixture(snapshot)
    hulls = {}
    if spec['slots']:
        ids = saved_list(snapshot, HULLS_SCRIPT, HULLS_CUE, '$ships')
        order = sorted(spec['slots'], key=int)
        if len(ids) != len(order) or len(set(ids)) != len(ids):
            raise SessionError(f'save has {len(ids)} session hulls, the spec {len(order)}')
        found = components(snapshot, ids)
        for key, saved in zip(order, ids):
            hull, got = spec['slots'][key]['hull'], found.get(saved)
            if got is None:
                raise SessionError(f'slot {key}: hull {saved} not in the save')
            want = {'macro': hull['macro'], 'owner': 'player', 'sector': hull['sector']}
            if hull['zone'] and not hull.get('near'):   # a sector or safe position lands in whatever zone X4 has or makes there
                want['zone'] = hull['zone']
            bad = {k: (got[k], v) for k, v in want.items() if got[k] != v}
            if bad or not (got['class'] or '').startswith('ship_'):
                raise SessionError(f'slot {key}: hull {saved} differs from the spec (got, want): {bad or got["class"]}')
            hulls[key] = saved
    if scenarios.digest(snapshot) != sha:
        raise SessionError('save changed while reading it')
    return {'format': SESSION_FORMAT, 'base_start': spec['base_start'], 'base_class': spec['base_class'], 'mode': spec['mode'],
            'players': spec['players'], 'snapshot': {'path': str(snapshot.resolve()), 'sha256': sha, 'bytes': snapshot.stat().st_size},
            'seed': header.get('seed'), 'build': header.get('build'),
            'player_ship': gamestarts.SHIPLESS_SHIP if shipless else header['player']['ship'],
            'player_macro': header['player']['macro'], 'player_sector': header['player']['sector'], 'fixture': fixture,
            **({'shipless': True} if shipless else {}),
            'fixture_form': 'none' if spec.get('fixture') == 'none' else 'battle',
            'hulls': hulls, 'slots': {k: {'gamestart': v['gamestart'], 'class': v['class'], 'sector': v['hull']['sector'],
                                          'ship': v['hull']['macro'], 'world_omitted': v.get('world_omitted', []),
                                          'story': v.get('story'), 'plots': v.get('plots') or [], 'kit': v['kit'], **before_field(v)}
                                      for k, v in spec['slots'].items()},
            'first_plots': plot_copies.first_plots(spec),
            **({'own_plots': spec['own_plots']} if spec.get('own_plots') else {}),
            'base_story': session_base_story(spec),
            **({'terran_way': terran_way(spec)} if terran_way(spec) else {}),
           **{key: spec[key] for key in ('terran_way_before', 'own_plots_before') if key in spec},
            **({'left_out': spec['left_out']} if spec.get('left_out') else {}),
            'spec_sha256': hashlib.sha256(json.dumps(spec, sort_keys=True).encode()).hexdigest()}


def session_of(path):
    """A registered session (session.json), checked for the fields the overlay builders read."""
    s = load_json(path, SESSION_FORMAT)
    for key in ('base_start', 'mode', 'players', 'snapshot', 'player_ship', 'player_sector', 'fixture', 'hulls', 'slots'):
        if key not in s:
            raise SessionError(f'{path}: {key} missing')
    count = 0 if s.get('fixture_form') == 'none' else 12   # a session made since 24 Nov has no fixture
    if len(s['fixture']) != count or not all(identity.saved(f) for f in s['fixture'] + [s['player_ship']] + list(s['hulls'].values())):
        raise SessionError(f'{path}: invalid saved IDs')
    if set(s['hulls']) != set(s['slots']):
        raise SessionError(f'{path}: every per-player start needs its hull')
    # A placeholder names a ship this session makes (late_slots_of). One that nobody makes stopped every PC at step 20 of a
    # continued game (25 Dec): refused here, before anybody loads.
    made = late_slot_numbers(s)
    for k, saved in [(1, s['player_ship']), *((int(k), v) for k, v in s['hulls'].items())]:
        if is_late_hull(saved) and k not in made:
            raise SessionError(f'{path}: slot {k} has no ship in the save and this session makes none for it')
    return s


def rekit(session, catalog, apply):
    """The session with every slot's kit made again from the catalog, the parts in `apply` no longer left out (a kit is
    applied by the identity plan at every start of the session, not by the save: the save and its hulls stay as they are).
    The use: a session registered when a start's inventory could not be given (it had to be omitted by name) gets it."""
    unknown = sorted(set(apply) - set(gamestarts.OMITTABLE))
    if unknown:
        raise SessionError(f'kits: unknown parts {unknown} (parts: {", ".join(gamestarts.OMITTABLE)})')
    out = json.loads(json.dumps(session))
    for key in sorted(out['slots'], key=int):
        slot = out['slots'][key]
        old = slot['kit']
        omit = [part for part in old.get('omitted', []) if part not in apply]
        try:
            tpl = gamestarts.template(catalog, slot['gamestart'], world=slot.get('class') == 'b',
                                     galaxy=gamestarts.galaxy_of(catalog.record(out['base_start'])))
            plain = gamestarts.slot_kit(tpl, out['mode'], int(key), omit)
            defaults = start_defaults(catalog, slot['gamestart'], out['mode'])
            kit = gamestarts.slot_kit(tpl, out['mode'], int(key), omit, defaults=defaults)
            older = gamestarts.slot_kit(tpl, out['mode'], int(key), omit, defaults=dict(defaults or {}, reputation={}))
        except gamestarts.CatalogError as error:
            raise SessionError(f'slot {key}: {error}') from None
        # a session registered before the kits held X4's defaults for a new player (start_defaults; the standings: older) gets them now
        old_same = {k: v for k, v in old.items() if k not in ('omitted', 'inventory')}
        if all(old_same != {k: v for k, v in got.items() if k not in ('omitted', 'inventory')} for got in (kit, older, plain)):
            raise SessionError(f"slot {key}: the catalog gives start {slot['gamestart']} another kit than the session holds "
                               '(another game version or other extensions): build the session again')
        slot['kit'] = kit
    return out


def rebase(session, base, out):
    """A full-stack overlay bound to the session save (checksum, fixture, watch list)."""
    snapshot = Path(session['snapshot']['path'])
    if scenarios.digest(snapshot) != session['snapshot']['sha256']:
        raise SessionError(f'{snapshot} is not the registered session save (sha256 differs)')
    out, header = scenarios.build_rebased(base, snapshot, out)
    if header['start'] != session['base_start']:
        raise SessionError('rebased save start differs from the session')
    return out


# ---------------------------------------------------------------- command line

def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest='command', required=True)
    s = sub.add_parser('spec', help='choose the base start and per-player starts; write spec.json')
    gamestarts.add_roots(s)
    s.add_argument('--base-start', required=True, help="the session's own start (slot 1; the save every client loads)")
    s.add_argument('--players', type=int, default=2)
    s.add_argument('--mode', choices=identity.MODES, default='factions')
    s.add_argument('--start', action='append', help='K=GAMESTART: slot K (2..N) takes this stock start')
    s.add_argument('--omit', action='append', help='K=PART,PART: parts of slot K\'s start that are not applied (' +
                   ', '.join(gamestarts.OMITTABLE) + ')')
    s.add_argument('--story', default='', metavar='K[,K...]',
                   help="slots whose start's own story script runs for that slot's player (a class b start taken with --omit K=world; "
                        "a slot on the base start's or an earlier slot's start plays its own copy, and the Terran cadet's comes with "
                        "the Terran story after it: --omit K=yaki leaves that out)")
    s.add_argument('--piloted', default='', metavar='K[,K...]',
                   help='slots whose start ship keeps an NPC pilot (the default is none: nobody appears in the seat when the player gets up)')
    s.add_argument('--unpiloted', default='', metavar='K[,K...]', help='the default for every slot now; accepted for older scripts')
    s.add_argument('--out', required=True)
    c = sub.add_parser('capture-overlay', help='the capture overlay of a spec (one disposable lane run)')
    c.add_argument('--spec', required=True)
    c.add_argument('--fixedtick-dll', required=True)
    c.add_argument('--out', required=True)
    c.add_argument('--collect', default='<collect dir>')
    r = sub.add_parser('register', help='read the captured save into session.json')
    r.add_argument('--spec', required=True)
    r.add_argument('--snapshot', required=True)
    r.add_argument('--out', required=True)
    k = sub.add_parser('kits', help="make a registered session's kits again from the catalog (no capture: the save stays)")
    gamestarts.add_roots(k)
    k.add_argument('--session', required=True)
    k.add_argument('--apply', default='inventory', metavar='PART[,PART]',
                   help='parts the kits no longer leave out (default inventory: every player gets its start\'s wares)')
    k.add_argument('--out', required=True, help='the new session.json')
    b = sub.add_parser('rebase', help='bind a full-stack overlay to the session save')
    b.add_argument('--session', required=True)
    b.add_argument('--base', required=True)
    b.add_argument('--out', required=True)
    args = p.parse_args(argv)
    try:
        if args.command == 'spec':
            catalog = gamestarts.Catalog(*gamestarts.roots(args))
            starts = slot_values(args.start, '--start')
            spec = build_spec(catalog, args.base_start, args.players, args.mode, starts, slot_values(args.omit, '--omit'),
                              story=[int(k) for k in args.story.split(',') if k.strip()],
                              unpiloted=[int(k) for k in args.unpiloted.split(',') if k.strip()],
                              piloted=[int(k) for k in args.piloted.split(',') if k.strip()])
            out = write_new(args.out, json.dumps(spec, indent=1, sort_keys=True) + '\n')
            print(f'spec {out}: base {spec["base_start"]} (class {spec["base_class"]}), {spec["players"]} players, {spec["mode"]}')
            for key, slot in sorted(spec['slots'].items(), key=lambda kv: int(kv[0])):
                kit = slot['kit']
                print(f"  slot {key}: {slot['gamestart']} (class {slot['class']}) hull {slot['hull']['macro']} in {slot['hull']['sector']}, "
                      f"money {kit['money']}, omitted {','.join(kit['omitted']) or '-'}; presentation only: {', '.join(slot['presentation'])}")
        elif args.command == 'capture-overlay':
            spec = load_json(args.spec, SPEC_FORMAT)
            out = build_capture(spec, args.fixedtick_dll, args.out)
            print(f'capture overlay {out}')
            print('coordinator (X4 closed, one disposable lane):')
            print(capture_command(spec, out, args.collect))
        elif args.command == 'register':
            spec = load_json(args.spec, SPEC_FORMAT)
            session = register(spec, args.snapshot)
            out = write_new(args.out, json.dumps(session, indent=1, sort_keys=True) + '\n')
            print(f"session {out}: {session['base_start']} sha256 {session['snapshot']['sha256']} player ship {session['player_ship']} "
                  f"in {session['player_sector']}, hulls {session['hulls'] or '-'}")
            print(f'next: python tools/dev/native_gate_session_start.py rebase --session {out} --base <full-stack overlay> --out <dir>')
        elif args.command == 'kits':
            session = rekit(session_of(args.session), gamestarts.Catalog(*gamestarts.roots(args)),
                            [part.strip() for part in args.apply.split(',') if part.strip()])
            out = write_new(args.out, json.dumps(session, indent=1, sort_keys=True) + '\n')
            print(f'session {out}: the kits of {len(session["slots"])} slots made again; the save is the same')
            for key, slot in sorted(session['slots'].items(), key=lambda kv: int(kv[0])):
                kit = slot['kit']
                wares = ', '.join(f"{i['amount']} {i['ware']}" for i in kit.get('inventory', [])) or '-'
                print(f"  slot {key}: {slot['gamestart']} inventory {wares}; omitted {','.join(kit['omitted']) or '-'}")
        else:
            session = session_of(args.session)
            out = rebase(session, args.base, args.out)
            print(f"overlay {out} bound to {session['snapshot']['path']}")
            print(f'next: python tools/dev/native_gate_players.py overlay --session {args.session} --base {out} --gate-dll <dll> '
                  '--probe tools/dev/native_gate_probe.lua --out <dir> --players N --mode M --source stock|none')
            print(f"runner: --snapshot-in {session['snapshot']['path']} (e.g. .local/census/runStart.sh, docs/LOCKSTEP-SCENARIOS.txt)")
    except (SessionError, gamestarts.CatalogError, ValueError, OSError, ET.ParseError) as error:
        p.error(str(error))
    return 0


if __name__ == '__main__':
    sys.exit(main())
