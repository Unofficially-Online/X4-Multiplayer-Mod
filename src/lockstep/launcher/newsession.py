"""Players choose the session's start and their own starts (x4ls starts, x4ls new-session).

Every client loads one session save (option B, reports/LOCKSTEP-STARTS-20261101.txt: X4's new game is not reproducible
across processes, the save is). x4ls new-session makes that save and the play overlay for it in one go:
  1. the start catalog from this PC's game data (gamedata.py; native_gate_gamestarts.py classes a/b/c, refusals named);
  2. the spec (native_gate_session_start.build_spec): the session base start for slot 1, a per-player start for any
     slot 2..N (its kit: money, reputation, blueprints, research, map knowledge; its hull at the start position);
  3. one capture client on the capture profile: X4's new game for the base start, the 12-ship fixture (the census
     anchor) and the per-player hulls, saved (native_gate_session_start.build_capture, session.capture_snapshot);
  4. register (session.json: the save's start, seed, player ship, fixture, hulls, sha256);
  5. the play overlay (tools/build_play_overlay.py --session, and --open K for hot-joinable slots).
Then x4ls play --clients N --overlay OUT/overlay --snapshot OUT/session-save.xml.gz; the per-player kits are applied at
the setup tick on every client.
"""
from dataclasses import dataclass, field, replace
import json
from pathlib import Path
import subprocess
import sys

from . import game, gamedata, perflog

ROOT = Path(__file__).resolve().parents[3]
DEV = ROOT / 'tools/dev'


def tools():
    sys.path.insert(0, str(DEV))
    import native_gate_gamestarts as gamestarts
    import native_gate_session_start as session_start
    return gamestarts, session_start


def catalog(game_dir=None, cache=None, log=print):
    gamestarts, _ = tools()
    install = Path(game_dir) if game_dir else game.find_install()
    root = gamedata.unpack(install, cache or gamedata.default_cache(), log)
    return gamestarts.Catalog(root, root, tuple(gamedata.extra_order(install)))   # X4's load order of the mods


def starts(game_dir=None, cache=None, show_all=False, log=print):
    """The stock starts: which one can be the session base (slot 1) and which a player's own start (slots 2..N).
    player-start=ship+story: with --omit K=world the player gets that start's ship, place and kit and, with --story K,
    its own story (the stock script for the first slot with that start, a copy of it for a slot whose start is the base
    start's or an earlier slot's, with the stock plots that continue it; --omit K=world,story leaves the story out), not
    its other world parts (stations, plots other scripts run); ship-only: a start without a story script of the stock
    shape."""
    rows = [r for r in catalog(game_dir, cache, log).rows() if show_all or r['class'] != '-']
    for r in rows:
        pl = r['player']
        loc = pl.get('location', {})
        base = 'yes' if not r['base'] else 'no'
        own = ('yes' if not r['per_player'] and r['class'] in ('a', 'c') else
               ('ship+story' if r.get('story') else 'ship-only') if not r['ship_only'] else 'no')
        log(f"{r['id']:34} class={r['class']} session-base={base} player-start={own} "
            f"sector={loc.get('sector') or loc.get('zone') or '-'} ship={pl.get('ship', {}).get('macro', '-')} money={pl.get('money', '-')}")
        for reason in r['reasons'] + ([f"player start refused: {r['per_player']}"] if r['per_player'] and r['class'] in ('a', 'c') else []):
            log(f'    {reason}')
    return rows


@dataclass
class NewSessionOptions:
    base_start: str
    players: int
    mode: str
    out: Path
    gate_dll: Path
    starts: dict = field(default_factory=dict)   # slot -> gamestart id (slots 2..players)
    omit: dict = field(default_factory=dict)     # slot -> kit parts left out (money, reputation, ...)
    story: tuple = ()                            # slots whose start's story script runs for that slot's player
    story_if: tuple = ()                         # slots that play their start's story when it has one (a picked start), as a copy
    plots: dict = field(default_factory=dict)    # slot -> [plot ids] it runs as its own copy (native_gate_plot_copies.py: hq)
    unpiloted: tuple = ()                        # every slot's start ship has no NPC pilot now; kept for older scripts
    piloted: tuple = ()                          # slots whose start ship keeps an NPC pilot (the form before)
    hulls: dict = field(default_factory=dict)    # slot -> (ship macro, library loadout) in place of its start's own ship
    minutes: float = 40
    open: str = ''                               # build_play_overlay.py --open (hot-joinable slots)
    save_every: float | None = None              # build_play_overlay.py --save-every (None: its default for these slots)
    sets: list = field(default_factory=list)
    game: Path | None = None
    lanes: Path | None = None
    timeout: int = 900
    steam_fix: bool = False
    cache: Path | None = None
    display: int | None = None                   # the capture client's window on this monitor (1 = primary)
    focus: bool = True                           # False: that window never keeps the keyboard focus or the cursor
    fixture_ships: bool = False                  # True: slots without --start fly fixture ships (the form before 24 Nov)
    seta: str = ''                               # build_play_overlay.py --seta: the session's SETA rule ('': its default, all)
    relations: str = ''                          # build_play_overlay.py --relations: factions, between the companies ('': allied)
    cards: dict = field(default_factory=dict)    # slot -> a player's own custom start (customstarts.py: card JSON or editor save)
    card_rules: dict = field(default_factory=lambda: {'cards': True, 'creative': True, 'budget': None,
                                                          'relations': True, 'relation_points': None})


def host_card(o, cat, install=None, log=print, macros=None):
    """Slot 1's own custom start (--card 1=FILE, the host's own): (options, import_start, record) with the base start
    the card's own custom_budgeted / custom_creative, the editor file X4's capture imports before its New Game (as X4's
    editor does for its player: session.capture_snapshot import_start), and the card's record for session.json; or
    (o, None, None) without one. Refused, before any X4 starts, as any card (content, the host's rules)."""
    from . import customstarts
    path = (o.cards or {}).get(1)
    if path is None:
        return o, None, None
    gamestarts, _ = tools()
    try:
        card = customstarts.load_card(path)
        text, plans = customstarts.editor_text(path, card), customstarts.plans_beside(path)
        sent = card['sha256']
        card = customstarts.with_base_ship(card, cat.starts.get(card['base']))
    except (customstarts.CardError, OSError, ValueError) as error:
        raise SystemExit(f'refused: the custom start of player 1 ({Path(path).name}): {error}') from None
    whole = Path(path).suffix.lower() != '.json'   # the editor save itself: X4's new game has all of it, not the card's part
    if whole:
        card['name'] = customstarts.stored_name(text) or card['name']   # netkit names the file 1.xml
    wares = customstarts.library_wares(cat.libraries, cat.extra, gamestarts.extensions, gamestarts.parse)
    price, by_macro = customstarts.prices(wares)
    if macros is None:
        macros = customstarts.catalog_macros(install or (Path(o.game) if o.game else game.find_install()))
    factors = customstarts.relation_factors(cat.starts.get('custom_budgeted'))
    why = (customstarts.content_refusal(card, 1, macros, set(wares), cat.extra)
           or customstarts.rules_refusal(card, 1, o.card_rules, price, by_macro, factors))
    if why:
        raise SystemExit(f'refused: {why}')
    name = f"x4ls_card1_{card['sha256'][:8]}"
    record = {'start': card['base'], 'name': card['name'], 'base': card['base'], 'sha256': card['sha256'], 'sent': sent,
              'dropped': [], 'xml': card['xml'], 'value': customstarts.card_value(card, price, by_macro)}
    if whole:
        record['file'] = customstarts.start_key(card, (text, plans))
        found = customstarts.plan_contents(plans) if plans else {}
        drawn = {n for n in customstarts.plan_names(text) if n.startswith(customstarts.DRAWN_PREFIX)}
        if found or drawn:
            log(f'slot 1: building plans of the player\'s own: {len(found)} go with it, {len(drawn - set(found))} not found')
    elif card['dropped']:
        record['dropped'] = card['dropped']
        log(f"slot 1: this start came as a card, without its {', '.join(card['dropped'])}"[:300])
    log(f"slot 1: the host's own custom start '{card['name']}' ({card['base']}, worth {record['value']:,} Cr): X4's own "
        'new game of it, as X4\'s editor starts it')
    cards = {k: v for k, v in o.cards.items() if k != 1}
    story = tuple(k for k in o.story if k in o.starts)
    return replace(o, base_start=card['base'], cards=cards, story=story), (name, text, *([plans] if plans else [])), record


def apply_cards(o, cat, install=None, log=print, macros=None):
    """(starts, omit, cards) with every slot's card (o.cards) checked and made a start of the catalog (customstarts.py):
    the slot takes it as --start K=<card start> --omit K=world, the stock per-player path. A card is refused, before any
    X4 starts, when it is not a valid card, names content this game's data lacks (base, DLCs, the active mods) or breaks
    the host's rules (o.card_rules). macros: a test's set of macro names (else the game's catalogs)."""
    from . import customstarts
    gamestarts, _ = tools()
    starts, omit, cards = dict(o.starts), dict(o.omit), {}
    if not o.cards:
        return starts, omit, cards
    wares = customstarts.library_wares(cat.libraries, cat.extra, gamestarts.extensions, gamestarts.parse)
    price, by_macro = customstarts.prices(wares)
    if macros is None:
        macros = customstarts.catalog_macros(install or (Path(o.game) if o.game else game.find_install()))
    galaxy = gamestarts.galaxy_of(cat.record(o.base_start))
    factors = customstarts.relation_factors(cat.starts.get('custom_budgeted'))
    for k, path in sorted(o.cards.items()):
        if not 2 <= int(k) <= o.players:
            raise SystemExit(f'refused: --card {k}: cards are for slots 2..{o.players} in this form (slot 1 plays --base-start)')
        if k in starts:
            raise SystemExit(f'refused: slot {k} has both --start and --card')
        try:
            card = customstarts.load_card(path)
            sent = card['sha256']
            card = customstarts.with_base_ship(card, cat.starts.get(card['base']))
        except (customstarts.CardError, OSError, ValueError) as error:
            raise SystemExit(f'refused: the custom start of player {k} ({Path(path).name}): {error}') from None
        why = (customstarts.content_refusal(card, k, macros, set(wares), cat.extra)
               or customstarts.rules_refusal(card, k, o.card_rules, price, by_macro, factors))
        if why:
            raise SystemExit(f'refused: {why}')
        sid = customstarts.add_to_catalog(cat, k, card, gamestarts.describe, galaxy)
        starts[k] = sid
        parts = [p for p in str(omit.get(k) or '').split(',') if p]
        # its own faction relations: its company's in own-companies mode (the kit's reputation: X4's set_faction_relation
        # for slot k's faction at the session's creation, the same on every PC); else the host's, with the notice
        note = customstarts.relations_note(card, k, o.mode, o.card_rules)
        if note:
            log(note)
        omit[k] = ','.join(parts + [p for p in ('world', 'reputation' if note else '') if p and p not in parts])
        cards[str(k)] = {'start': sid, 'name': card['name'], 'base': card['base'], 'sha256': card['sha256'], 'sent': sent,
                         'dropped': card['dropped'], 'xml': card['xml'],
                         'value': customstarts.card_value(card, price, by_macro),
                         'relations': {} if note else customstarts.player_relations(card)}
        if note:
            cards[str(k)]['notice'] = note
        log(f"slot {k}: the player's own custom start '{card['name']}' ({card['base']}, worth "
            f"{cards[str(k)]['value']:,} Cr)" + (f"; the host's universe keeps: {', '.join(card['dropped'])}"[:300]
                                                 if card['dropped'] else ''))
    return starts, omit, cards


def own_starts(o, cat, log=print):
    """(starts, omit) for the spec: every slot 2..N without --start takes the base start's own ship, place and kit beside
    slot 1's (as --start K=BASE --omit K=world), so each player starts in that start's ship with its loadout. Before
    24 Nov such a slot flew one of the capture fixture's fighters (a two-PC game at the Terran cadet start: player 2
    in an Argon fighter). Open slots (--open) take it too: since then no fixture fighter waits in them, and a drop-in
    session's open slot without a ship refused its play overlay. Kept: o.fixture_ships and a base start that cannot
    give a slot its ship (logged)."""
    gamestarts, _ = tools()
    starts, omit = dict(o.starts), dict(o.omit)
    missing = [k for k in range(2, o.players + 1) if k not in starts]
    if o.fixture_ships or not missing:
        return starts, omit
    rec = cat.record(o.base_start)
    why = gamestarts.per_player_refusal(rec, world=True, galaxy=gamestarts.galaxy_of(rec))
    if why:
        log(f"slots {', '.join(map(str, missing))}: fixture ships ({why})")
        return starts, omit
    for k in missing:
        starts[k] = o.base_start
        parts = [p for p in (omit.get(k) or '').split(',') if p] if isinstance(omit.get(k, ''), str) else list(omit[k])
        omit[k] = ','.join(parts + ([] if 'world' in parts else ['world']))
    return starts, omit


# our own files behind a save that is made: no other X4 changes that (netkit.retry_alone)
OVERLAY_REFUSED = 'the play overlay was refused'


def new_session(o, log=print):
    """Spec, capture, register and the play overlay of a session (see the module text); returns the result dict."""
    from . import session
    _, session_start = tools()
    out = Path(o.out)
    if out.exists():
        raise SystemExit(f'{out} exists (a session folder is made once; pick a new --out)')
    try:
        cat = catalog(o.game, o.cache, log)
        o, import_start, own_card = host_card(o, cat, log=log)   # slot 1's own custom start: the base start is its own
        card_starts, card_omit, cards = apply_cards(o, cat, log=log)
        if own_card is not None:
            cards['1'] = own_card
        starts, omit = own_starts(replace(o, starts=card_starts, omit=card_omit), cat, log)
        spec = session_start.build_spec(cat, o.base_start, o.players, o.mode, starts, omit,
                                        story=o.story, unpiloted=o.unpiloted, piloted=o.piloted, hulls=o.hulls,
                                        story_if=o.story_if)
        if o.plots:
            install = Path(o.game) if o.game else game.find_install()
            session_start.add_plots(spec, o.plots, gamedata.unpack(install, o.cache or gamedata.default_cache(), log))
    except session_start.SessionError as error:
        raise SystemExit(f'refused: {error}') from None
    from . import universe
    for k, slot in sorted(spec['slots'].items()):   # a test universe (x4ls --universe): every start's place must be in it
        why = universe.refusal(slot['hull'].get('zone') or slot['hull'].get('sector'))
        if why:
            raise SystemExit(f'refused: slot {k}: {why}')
    why = universe.refusal(((cat.record(o.base_start)['player'].get('location') or {}).get('zone')
                            or (cat.record(o.base_start)['player'].get('location') or {}).get('sector')))
    if why:
        raise SystemExit(f'refused: the base start {o.base_start}: {why}')
    if cards:   # every player's own custom start, as received: the recipe of this session (customstarts.py)
        spec['cards'] = cards
    out.mkdir(parents=True)
    (out / 'spec.json').write_text(json.dumps(spec, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    for e in spec.get('first_plots') or []:
        log(f"slot 1: begins with the result of plot {e['id']}")
    for line in session_start.left_out_words(spec.get('left_out')):
        log(line)
    for k, slot in sorted(spec['slots'].items(), key=lambda kv: int(kv[0])):
        log(f"slot {k}: start {slot['gamestart']} (class {slot['class']}) in {slot['hull']['sector']}, kit "
            + ', '.join(sorted(slot['kit']))
            + (f"; its story runs for this player ({slot['story']['script']}.{slot['story']['cue']})" if slot.get('story') else '')
            + (f"; its own copies: {', '.join(e['id'] + '=' + e['copy'] for e in slot['plots'])}" if slot.get('plots') else '')
            + (f"; left out: {'; '.join(slot['world_omitted'])}"[:400] if slot.get('world_omitted') else ''))
    capture = session_start.build_capture(spec, None, out / 'capture-overlay')
    save = out / 'session-save.xml.gz'
    with perflog.span('host', 'new_session_capture', start=o.base_start, players=o.players, mode=o.mode) as cap_span:
        outcome = session.capture_snapshot(save, o.base_start, o.game, o.lanes, o.timeout, log=log, steam_fix=o.steam_fix,
                                           overlay=capture, display=o.display, focus=o.focus, import_start=import_start)
        cap_span['outcome'] = outcome
    if outcome != 'saved':
        raise SystemExit(f'the capture of {o.base_start} ended {outcome}; nothing registered')
    try:
        registered = session_start.register(spec, save)
    except session_start.SessionError as error:
        raise SystemExit(f'the captured save is refused: {error}') from None
    from . import universe
    made_in = universe.of_save(save)   # the test universe the capture ran in (universe.py; None: the full galaxy)
    if made_in != universe.current():
        raise SystemExit(f"the capture ran in the {made_in or 'full'} galaxy, not the {universe.current() or 'full'} one asked for")
    if made_in:
        registered['universe'] = made_in
        log(f'test universe {made_in}: every client of this session runs it (the save names it)')
    if cards:
        registered['cards'] = {k: {key: v[key] for key in ('start', 'name', 'base', 'sha256', 'sent', 'value', 'file') if key in v}
                               for k, v in cards.items()}
    (out / 'session.json').write_text(json.dumps(registered, indent=1, sort_keys=True) + '\n', encoding='utf-8')
    cmd = [sys.executable, str(ROOT / 'tools/build_play_overlay.py'), '--snapshot', str(save), '--gate-dll', str(o.gate_dll),
           '--out', str(out / 'overlay'), '--players', str(o.players), '--mode', o.mode, '--minutes', repr(o.minutes),
           '--session', str(out / 'session.json')] + (['--open', o.open] if o.open else []) + (['--seta', o.seta] if o.seta else [])
    cmd += ['--relations', o.relations] if o.relations else []
    cmd += ['--save-every', repr(o.save_every)] if o.save_every is not None else []
    for item in o.sets:
        cmd += ['--set', item]
    with perflog.span('host', 'overlay_build', players=o.players, mode=o.mode):
        result = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding='utf-8', errors='replace')
    if result.returncode:
        sys.stdout.write(result.stdout[-3000:])
        sys.stderr.write(result.stderr[-3000:])
        raise SystemExit(f'{OVERLAY_REFUSED} ({result.returncode})')
    run = (f'python tools/x4ls.py play --clients {o.players} --overlay "{out / "overlay"}" --snapshot "{save}"'
           + (f' --open {o.open}' if o.open else ''))
    log(f'session {out}: base start {o.base_start}, {o.players} players ({o.mode}); play it with:\n  {run}')
    return {'outcome': 'ready', 'session': str(out / 'session.json'), 'save': str(save), 'overlay': str(out / 'overlay'), 'run': run}
