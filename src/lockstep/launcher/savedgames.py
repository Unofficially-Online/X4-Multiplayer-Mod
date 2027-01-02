"""The saved multiplayer games on this PC: what the Multiplayer page's "Continue a game" lists and hosts.

A play session (x4ls play, x4ls lobby, a hosted or joined netplay game) collects its saves into its run folder
(saves.py): RUN/saves/c<K>-t<T>.xml.gz (an autosave: native_gate_save_every, the newest few of a run), RUN/saves/player/
<name>-t<T>.xml.gz (a person's Save game: the in-session page or X4's own save menu) and RUN/saves/milestones/
<story>-M<n>-slot<k>.xml.gz (a finished story chapter), each with its JSON sidecar. This module reads those sidecars in
every run folder: no copy is made, a save is where its session put it.

- A **game** is the line of sessions one save continues another in: the sidecar's 'game' (saves.game_of: a new id for a
  session that started from a new-game session, the id of the save it was continued from otherwise; milestone.py writes
  it into a continued session's session.json). The page lists one row per game with its saves to choose from (the
  newest first and chosen by default; 'list' in its row): its autosaves, named saves and milestones. Continue hosts the
  chosen one: an older autosave from before a desync, a named save, a milestone.
- **Names:** each slot's chat name as the save knew it (the probe's SAVE_SLOT rows, 'names' in the sidecar). A continued
  game gives every returning player its own slot by it: the host registers one key per named slot (name_key, a hash:
  no name goes to the master), the joiner sends its own name's key, and the master or the host's LAN lobby gives it that
  slot when it is free, else the first free one (a newcomer). A save without names (an older build's) is joined in order.
- **Whoever continues plays its own slot** (hostslot, 7 Dec): the PC that continues a game hosts it as the player it was
  in that game (own_slot: the slot its sidecar records, saves.game_of; for a save of before that, the slot of this
  player's chat name; else player 1), in its own ship, where it was. Player 1 is then a slot like any other: its player
  gets it back by its name in the lobby, and a player missing at the start stays parked in its ship for that session.
- **Keeping the last few:** tidy() deletes a game's older autosaves beyond KEEP_AUTOSAVES (its named saves and milestones
  stay), across the runs of that game.
- **The way back to the release before:** an autosave another release made is kept like a named save from the moment this
  one goes on with it (keep_start): a newer release's saves need not open in the older one.
"""
import datetime
import hashlib
import html
import json
import os
from pathlib import Path
import re
import time

from . import failedjoin, playername

KEEP_AUTOSAVES = 3
START_LABEL = 'Before the update'   # what the page calls the autosave of another release that was gone on with (keep_start)
ROWS_MAX = 12                 # games the page's state carries (the newest)
SAVES_MAX = 16                # saves per game the page's state carries (the newest; x4ls saved-games --all lists all)
SAVE_ID = re.compile(r'[0-9a-f]{16}')
GAME_ID = re.compile(r'[0-9a-f]{16}')
NAME_BYTES = 40
SIDECAR_FORMAT = 'X4LAN_MILESTONE_SAVE_1'
KINDS = ('periodic', 'player', 'milestone')
KEY_PREFIX = 'x4online-slot-name|'
# The saves the game makes by itself on a person's save path (the sidecar's save_file): the split's, the host left, the
# long game's (native_gate_probe.lua M.AUTO_SAVES); every other 'player' save is one a player asked for.
AUTO_SAVES = ('desync', 'hostleft', 'long')


def clean(text, limit=NAME_BYTES):
    kept = ''.join(ch for ch in str(text or '') if ch.isprintable() and ch != '|').strip()
    return kept.encode('utf-8')[:limit].decode('utf-8', 'ignore').strip()


# What the game leaves out of a player's name (native_gate_chat_core.lua NAME_OUT): the names in a save are the game's.
NOT_IN_GAME_NAMES = str.maketrans('', '', ':*[]<>{}()')


def name_key(name):
    """The key of a chat name for the slot match (32 hex; None for no name): case and outer spaces do not count, nor
    the " (2)" a second player of the same name is shown with (playername.distinct), nor what the game leaves out: a
    player "Ben (north)" stands as "Ben north" in the save and is known again under either."""
    name = re.sub(r' \([2-8]\)$', '', clean(name)).translate(NOT_IN_GAME_NAMES)
    name = clean(re.sub(r' +', ' ', name))
    if not name:
        return None
    return hashlib.sha256((KEY_PREFIX + name.casefold()).encode('utf-8')).hexdigest()[:32]


def save_files(runs):
    """Every sidecar of a session save under the runs folder (RUN/saves/*.json, player/*.json, milestones/*.json),
    plus direct saves placed in the chosen saves folder itself (*.json, saves/*.json, player/*.json, milestones/*.json)."""
    runs = Path(runs)
    if not runs.is_dir():
        return []
    found, seen = [], set()
    patterns = (
        '*/saves/*.json', '*/saves/player/*.json', '*/saves/milestones/*.json',
        'saves/*.json', 'saves/player/*.json', 'saves/milestones/*.json',
        'player/*.json', 'milestones/*.json', '*.json',
    )
    for pattern in patterns:
        for path in runs.glob(pattern):
            try:
                key = str(path.resolve())
            except OSError:
                key = str(path)
            if key not in seen:
                seen.add(key)
                found.append(path)
    return found


def collected_time(data, path):
    text = data.get('collected')
    if isinstance(text, str):
        try:
            return time.mktime(time.strptime(text, '%Y-%m-%d %H:%M:%S'))
        except ValueError:
            pass
    try:
        return path.stat().st_mtime
    except OSError:
        return 0.0


_SHA_CACHE = {}


def file_sha(path):
    """sha256 of a file's bytes (cached by path, size and time)."""
    path = Path(path)
    try:
        st = path.stat()
    except OSError:
        return None
    key = (str(path), st.st_size, st.st_mtime_ns)
    if key not in _SHA_CACHE:
        h = hashlib.sha256()
        with path.open('rb') as f:
            for block in iter(lambda: f.read(1 << 20), b''):
                h.update(block)
        _SHA_CACHE[key] = h.hexdigest()
    return _SHA_CACHE[key]


def renamed_copy(sidecar, sha, save=None):
    """The save of a sidecar whose named file is missing: a renamed copy (10 Dec: the kept saves
    owner-<date>-t<T>.xml.gz + .json whose sidecar still says file=c1-t<T>.xml.gz). save: the file a continue recorded
    (continued-from.json), else the file with the sidecar's own stem (<stem>.xml.gz, <stem>.xml). Taken only when its
    bytes have the sidecar's sha256: the same save, not just any file. None otherwise."""
    sidecar = Path(sidecar)
    stem = sidecar.name[:-len('.json')] if sidecar.name.endswith('.json') else sidecar.stem
    for candidate in ([Path(save)] if save else []) + [sidecar.with_name(stem + '.xml.gz'), sidecar.with_name(stem + '.xml')]:
        if candidate.is_file() and file_sha(candidate) == sha:
            return candidate
    return None


def entry(sidecar, save=None):
    """One save as the list shows it, from its sidecar; None when it is not one that can be continued (no file, another
    format, player 1 on foot). The file is the one the sidecar names beside it, else a renamed copy with the sidecar's
    hash (renamed_copy; save: the file a continue recorded). A save of a session with open (drop-in) slots is one too
    (10 Dec): its players are those who played (milestone.played_players: the open slots nobody joined at the top are
    left out, 'left_out'); a slot that was joined is an ordinary one of the save."""
    sidecar = Path(sidecar)
    try:
        data = json.loads(sidecar.read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    if not isinstance(data, dict) or data.get('format') != SIDECAR_FORMAT or data.get('kind') not in KINDS:
        return None
    sha = data.get('sha256')
    xml_sha = data.get('xml_sha256')
    xml_id = xml_sha[:16] if isinstance(xml_sha, str) and re.fullmatch(r'[0-9a-f]{64}', xml_sha) else None
    file = Path(str(data.get('file') or '')).name
    if not (isinstance(sha, str) and re.fullmatch(r'[0-9a-f]{64}', sha)) or not file:
        return None
    named = sidecar.with_name(file)
    save = named if named.is_file() and (save is None or Path(save) == named) else renamed_copy(sidecar, sha, save)
    if save is None:
        return None
    session = data.get('session') if isinstance(data.get('session'), dict) else {}
    recipe = data.get('recipe') if isinstance(data.get('recipe'), dict) else {}
    if not session.get('players'):
        return None
    from . import autosavechoice, milestone, saves as _saves
    try:
        left_out = milestone.left_out_slots({'session': session, 'slots': data.get('slots') or {}}, recipe)
    except (TypeError, ValueError, AttributeError):
        return None
    slots = data.get('slots') if isinstance(data.get('slots'), dict) else {}
    if (slots.get('1') if isinstance(slots.get('1'), dict) else {}).get('walking') and os.environ.get('X4LS_P1_FOOT_SAVES', '1') == '0':
        return None   # player 1 on foot, under the rule before 7 Dec (X4LS_P1_FOOT_SAVES=0): no session starts from it
    game = data.get('game') if isinstance(data.get('game'), dict) else {}
    run = data.get('run') or next((p.parent for p in sidecar.parents if p.name == 'saves'), sidecar.parent)
    game_id = game.get('id') if isinstance(game.get('id'), str) and GAME_ID.fullmatch(game['id']) else 'run-' + Path(str(run)).name
    hz = game.get('tick_hz') if isinstance(game.get('tick_hz'), (int, float)) and game.get('tick_hz') > 0 else 30
    played = game.get('played_ticks') if type(game.get('played_ticks')) is int else int(data.get('tick') or 0)
    names = {}
    for k, name in (data.get('names') or {}).items():
        if str(k).isdigit() and 1 <= int(k) <= 8 and int(k) not in left_out and clean(name):
            names[int(k)] = clean(name)
    # this PC's player in that game, as its sidecar records it (saves.game_of: the slot the session's launcher played; not
    # the collecting client, which is the lane's number in a netplay game)
    own = game.get('slot') if type(game.get('slot')) is int else None
    kind = data['kind']
    by = None
    if kind == 'player':
        label = clean(data.get('save_name') or 'Saved game')
        asked = data.get('asked_by')
        # a person's save (not one the game made by itself): who pressed Save, as every player's list says it (saves-1)
        if type(asked) is int and 1 <= asked <= 8 and data.get('save_file') not in AUTO_SAVES:
            by = asked
    elif kind == 'milestone':
        label = clean(data.get('title') or data.get('name') or 'Milestone', 80)
    else:
        label = 'Autosave'
    game_name = clean(game.get('name'))
    description = clean(data.get('description'), 120) or _saves.save_description(
        game_name, label, kind, data.get('save_file'))
    return {'id': sha[:16], 'xml_id': xml_id, 'sha256': sha, 'save': save, 'sidecar': sidecar, 'kind': kind, 'label': label,
            'description': description, 'save_file': data.get('save_file'),
            'game': game_id, 'game_name': game_name, 'start': str(session.get('base_start') or ''),
            'mode': session.get('mode') if session.get('mode') in ('coop', 'factions') else 'coop',
            'players': int(session['players']) - len(left_out), 'left_out': left_out, 'names': names, 'tick': int(data.get('tick') or 0),
            'own_slot': own if own and 1 <= own <= 8 else None, 'by': by,
            'mods': recipe.get('mods') if isinstance(recipe.get('mods'), list) else [],   # the game's mods (mods.py)
            'autosave': autosavechoice.of_recipe(recipe),   # the minutes it was made with (None: from before the host chose them)
            'played_ticks': played, 'played_s': int(played / hz), 'saved_at': collected_time(data, sidecar)}


def scan(runs):
    """Every save that can be continued, newest first."""
    found = [e for e in map(entry, save_files(runs)) if e is not None]
    return sorted(found, key=lambda e: (e['saved_at'], e['tick']), reverse=True)


def games(runs):
    """The saved games, most recently played first: {id, name, saves (ordered by time played descending, then saved_at),
    and the furthest-progressed save's start, mode, players, names}. Saves from the same playthrough (including an older
    save without a game id that a later session continued from) are grouped together."""
    grouped = {}
    for e in scan(runs):
        grouped.setdefault(e['game'], []).append(e)
    # Merge fallback 'run-*' groups whose save id became the game id of a continued session (milestone.saved_game_of).
    hex_ids = {gid for gid in grouped if GAME_ID.fullmatch(gid)}
    for gid in list(grouped):
        if gid in hex_ids:
            continue
        target = next((s['id'] for s in grouped[gid] if s['id'] in hex_ids), None)
        if target is not None:
            grouped[target].extend(grouped.pop(gid))
    out = []
    for game_id, saves in grouped.items():
        saves.sort(key=lambda s: (s['played_s'], s['played_ticks'], s['saved_at'], s['tick']), reverse=True)
        newest = saves[0]
        name = next((s['game_name'] for s in saves if s['game_name']), '')
        if not name:
            name = newest['description'] if newest['label'].casefold() == 'desync' else newest['label']
        out.append({'id': game_id, 'name': name, 'saves': saves, 'newest': newest})
    return sorted(out, key=lambda g: max(s['saved_at'] for s in g['saves']), reverse=True)


def find(runs, save_id):
    """The save of this id (the first 16 hex digits of its SHA-256: any save of a game, as the page's choice or
    x4ls saved-games --all names it), else the newest save of the game of this id (its 'game' id); None for neither."""
    if not isinstance(save_id, str) or not SAVE_ID.fullmatch(save_id):
        return None
    saves = scan(runs)
    return (next((e for e in saves if e['id'] == save_id), None)
            or next((e for e in saves if e.get('xml_id') == save_id), None)
            or next((e for e in saves if e['game'] == save_id), None))


def game_of(runs, any_id):
    """The game (as games() lists it) of a game id or of the id of any of its saves; None for neither."""
    if not isinstance(any_id, str) or not any_id:
        return None
    for game in games(runs):
        if game['id'] == any_id or any(s['id'] == any_id or s.get('xml_id') == any_id for s in game['saves']):
            return game
    return None


RUN_DESYNC = (re.compile(r'first desync at tick (\d+)'), re.compile(r'the desync at step (\d+) was seen'))


def run_first_desync(run):
    """The first step a run's game went out of sync at (None: it did not, or this PC cannot tell): its relay's
    desync-status.json or native-barrier.json (the PC that ran the relay), else its launcher.log's row of the split (every
    PC of a netplay game: saves.py's 'first desync at tick T', netplay's 'the desync at step T was seen')."""
    run = Path(run)
    for name, key in (('desync-status.json', 'first_mismatch'), ('native-barrier.json', 'first_digest_mismatch')):
        try:
            value = json.loads((run / name).read_text(encoding='utf-8')).get(key)
        except (OSError, ValueError, AttributeError):
            continue
        if type(value) is int:
            return value
    try:
        text = (run / 'launcher.log').read_text(encoding='utf-8', errors='replace')
    except OSError:
        return None
    found = [int(m.group(1)) for pattern in RUN_DESYNC for m in pattern.finditer(text)]
    return min(found) if found else None


def in_sync_save(runs, game_id):
    """The newest save of a game made while its session was still in sync (its tick before its run's first desync, or a
    run that never split), else None: what a game to host again starts from after it went out of sync right after a
    restart (9 Dec: a game continued from a desync save split 6 s in; the desync saves of that line are the host's world
    after a split, an older save of before it is not)."""
    firsts = {}
    for e in scan(runs):
        if e['game'] != game_id:
            continue
        run = next((p.parent for p in Path(e['sidecar']).parents if p.name == 'saves'), None)
        if run is None:
            continue
        if run not in firsts:
            firsts[run] = run_first_desync(run)
        first = firsts[run]
        if first is None or e['tick'] < first:
            return e
    return None


def earlier_saves(runs, saved, refused=(), limit=3):
    """The saves of saved's game to try when it cannot be continued: made at the same or an earlier time of that game, with as
    many players and the same mods (they are on already), the furthest first; none of the refused ones."""
    game = game_of(runs, saved['id']) or {}
    return [e for e in game.get('saves') or () if e['id'] != saved['id'] and e['id'] not in refused
            and e['players'] == saved['players'] and e['mods'] == saved['mods'] and e['played_s'] <= saved['played_s']][:limit]


def played_text(seconds):
    hours, rest = divmod(max(0, int(seconds)), 3600)
    return f'{hours}:{rest // 60:02d}'


MONTHS = ('Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec')


def when_text(saved_at, now=None):
    """When a save was made, as the page shows it beside a game and in its list: "Today 12:08 PM", "Yesterday 7:33 PM",
    "1 Dec 7:33 PM", "28 Nov 2025 7:33 PM" (this PC's local time; English month names whatever the locale)."""
    day = datetime.date.fromtimestamp(saved_at)
    today = datetime.date.fromtimestamp(time.time() if now is None else now)
    clock = failedjoin.clock_time(saved_at)
    if day == today:
        return f'Today {clock}'
    if (today - day).days == 1:
        return f'Yesterday {clock}'
    text = f'{day.day} {MONTHS[day.month - 1]}'
    return f'{text} {clock}' if day.year == today.year else f'{text} {day.year} {clock}'


def own_slot(e, own_name=''):
    """(slot, how): the player this PC continues a save as (hostslot, 7 Dec: whoever continues plays its own slot).
    how: 'saved' (the sidecar records this PC's slot: saves.game_of, since 7 Dec), 'name' (an older save: the one slot of
    this player's chat name), 'host' (neither: player 1, as before)."""
    players = e.get('players') or 0
    recorded = e.get('own_slot')
    if type(recorded) is int and 1 <= recorded <= players:
        return recorded, 'saved'
    key = name_key(own_name)
    if key:
        found = [k for k, name in sorted(e.get('names', {}).items()) if name_key(name) == key and 1 <= k <= players]
        if len(found) == 1:
            return found[0], 'name'
    return 1, 'host'


PARKED_NOTE = ('Players not in the lobby when you start stay parked in their ships for this session; they cannot join once '
               'it runs, and get their own place back in a later session.')
REFUSED_NOTE = 'This save could not be continued on this PC.'


def match_note(names, own_name, players, own_slot_=None):
    """What the page says about a save before it is continued (hostslot, 7 Dec; the user asked for it plainly): who this PC
    plays (own_slot), whose ship that is, and what becomes of a player who is not there at the start."""
    slot, _how = own_slot({'own_slot': own_slot_, 'names': names, 'players': players}, own_name)
    mine = names.get(slot)
    others = [playername.drawn(names[k], k) if names.get(k) else f'Player {k}' for k in range(1, players + 1) if k != slot]
    who = f'You play player {slot}' + (f' ({mine})' if mine else '') + ': your own ship and missions, where you were.'
    rest = (f" {', '.join(others)} join{'s' if len(others) == 1 else ''} in the lobby to play their own. " if others else ' ')
    return who + rest + PARKED_NOTE


def players_text(e):
    """A save's players by their chat names, in slot order ("Ana, Tobi"; "Player K" for a slot without one). The page counts
    the slots by the commas (native_gate_lobby.lua SAVES.slot_choices), so a name's own comma is a space here."""
    names = {k: ' '.join(name.replace(',', ' ').split()) for k, name in e['names'].items()}
    return clean(', '.join(names.get(k) or f'Player {k}' for k in range(1, e['players'] + 1)), 160)


def save_row(e, own_name='', now=None):
    """One save as the page offers it in its game's list (and x4ls saved-games --all prints it): the id CONTINUE takes,
    its kind (periodic: an autosave, player: a named save, milestone), its name, its players, when it was saved (date:
    2026-12-01 21:40; when: "Today 9:40 PM", when_text), the game time played until it, and the note of match_note for
    this save's names. by: who saved it, for a save a player asked for ("Ana", "Player 2"; '' for the game's own saves)."""
    by = e.get('by')
    by_text = (playername.drawn(e['names'][by], by) if e['names'].get(by) else f'Player {by}') if type(by) is int else ''
    return {'id': e['id'], 'kind': e['kind'], 'save': clean(e['label'], 80), 'description': clean(e.get('description'), 120),
            'by': by_text, 'players': e['players'],
            'names': players_text(e), 'date': time.strftime('%Y-%m-%d %H:%M', time.localtime(e['saved_at'])),
            'when': when_text(e['saved_at'], now), 'played': played_text(e['played_s']),
            'note': match_note(e['names'], own_name, e['players'], e.get('own_slot')), 'slot': own_slot(e, own_name)[0]}


def slot_table(saves, own_name='', now=None, host=True):
    """Who sat in which slot of a game (names-1, 10 Dec): [{slot, name, when, last, own}] for its slots 1..N (N: the
    newest save's players), from its saves (newest first): each slot's name in the newest save that names it, and when
    that save was made (last: the time, when: "Today 10:40 PM"; a player who was not there in a later session is not named in
    its saves, so this is when the slot was last played as far as this PC's saves tell). own: this PC's player (its
    sidecar's own slot, else the slot of its name; host: else player 1, whom a Continue of this PC plays). A slot no save names: name '' and when '' (an older save, before
    names: "Player K (unknown)" on the page)."""
    if not saves:
        return []
    newest = saves[0]
    players = int(newest.get('players') or 0)
    mine = own_slot(newest, own_name)
    rows = []
    for k in range(1, min(players, 8) + 1):
        found = next((s for s in saves if (s.get('names') or {}).get(k)), None)
        rows.append({'slot': k, 'name': found['names'][k] if found else '',
                     'when': when_text(found['saved_at'], now) if found else '',
                     'last': time.strftime('%Y-%m-%d %H:%M', time.localtime(found['saved_at'])) if found else '',
                     'own': k == mine[0] and (host or mine[1] != 'host')})
    return rows


def slot_line(row):
    """One slot as the Continue page says it: "Player 2: Bob, last played 10 Dec 10:40 PM" (you: "Player 1: you (Alice),
    ..."), "Player 3: unknown (an older save)"."""
    name = row.get('name') or ''
    who = (f'you ({name})' if name else 'you') if row.get('own') else (name or 'unknown (an older save)')
    when = f", last played {row['when'][0].lower() + row['when'][1:]}" if row.get('when') else ''
    return f"Player {row['slot']}: {who}{when}"


def own_record(runs, game_id, own_name=''):
    """This PC's own record of a game (names-1): {slot, how, slots} (own_slot of its newest save, the game's slot_table),
    or None when this PC has no save of it. The joiner's launcher takes its own slot back by it."""
    game = game_of(runs, game_id) if runs else None
    if game is None or game['id'] != game_id:
        return None
    slot, how = own_slot(game['newest'], own_name)
    return {'slot': slot, 'how': how, 'slots': slot_table(game['saves'], own_name, host=False)}


def page_rows(runs, own_name='', limit=ROWS_MAX, saves_limit=SAVES_MAX, now=None, refused=()):
    """The state's saved_games for the page's "Continue a game": one row per game, newest game first. The row's own
    fields are its newest save's (id, save, kind, players, names, date, played, note: what the page shows and continues
    without a choice); 'game' is the game's id, 'saves' how many saves it has, 'list' its saves to choose from, newest
    first (save_row; at most saves_limit, None: all). The games come newest first by their newest save, so tonight's
    game is above an older one of the same name; its 'when' is the one the page shows beside the game's name. refused: the
    saves this launcher could not continue: behind the others of their game, and their note says so."""
    def shown(e):
        row = save_row(e, own_name, now)
        return dict(row, note=REFUSED_NOTE) if e['id'] in refused else row
    rows = []
    for game in games(runs)[:limit]:
        saves = sorted(game['saves'], key=lambda s: s['id'] in refused)
        e = saves[0]
        row = shown(e)
        table = slot_table(game['saves'], own_name, now)
        from . import autosavechoice
        if autosavechoice.valid(e.get('autosave')):   # else the page shows the host's own choice
            row['autosave'] = int(e['autosave'])
        row.update(name=clean(game['name']), game=game['id'], start=e['start'], mode=e['mode'], saves=len(game['saves']),
                   list=[shown(s) for s in saves[:saves_limit]],
                   slots=[{k: r[k] for k in ('slot', 'name', 'when', 'own')} for r in table])
        rows.append(row)
    return rows


def slot_keys(e, host_slot=1):
    """{slot: key} of a save's named slots but the host's own (the host's registration): 2..N when the host plays player 1,
    every other one, slot 1 included, when it continues the game as its player host_slot."""
    keys = {}
    for k, name in sorted((e or {}).get('names', {}).items()):
        key = name_key(name)
        if 1 <= k <= 8 and k != host_slot and key and key not in keys.values():
            keys[str(k)] = key
    return keys


def tidy(runs, keep=KEEP_AUTOSAVES, log=print, spare=()):
    """Each game keeps its newest `keep` autosaves (across its runs); older ones go (file and sidecar). Named saves and
    milestones stay. spare: saves neither deleted nor counted (refused ones, and the one the page named instead). Returns
    how many were deleted."""
    gone = 0
    for game in games(runs):
        autos = [s for s in game['saves'] if s['kind'] == 'periodic' and s['id'] not in spare]
        for old in autos[keep:]:
            for path in (old['save'], old['sidecar']):
                try:
                    path.unlink()
                except OSError:
                    pass
            gone += 1
    if gone:
        log(f'saved games: {gone} older autosave(s) deleted (each game keeps its newest {keep})')
    return gone


def keep_start(save, log=print, release=None):
    """A Continue begins with this save: when it is an autosave another release made than `release` (None: this one), its
    sidecar calls it a named save from now on (START_LABEL). Neither this release nor an older one deletes those, so the
    player can go back to that release and to this point: the new release's three autosaves took the last ones the older
    could open (29 Dec). A sidecar without a release: one up to 0.29.5.6. Left alone: this release's own, all when the own
    release is not known, and a file that is not the one its sidecar notes (saves.only_renamed asks for an autosave).
    The file itself is not touched. True when it was done now."""
    from . import milestone, saves as _saves
    release = _saves.own_release() if release is None else release
    try:
        sidecar = milestone.sidecar_of(save)
        data = json.loads(sidecar.read_text(encoding='utf-8'))
        if (not release or not isinstance(data, dict) or data.get('format') != SIDECAR_FORMAT or data.get('kind') != 'periodic'
                or data.get('release') == release or file_sha(Path(save)) != data.get('sha256')):
            return False
        data.pop('description', None)   # it is made of the label (saves.save_description)
        _saves.write_record(sidecar, dict(data, kind='player', save_name=START_LABEL, save_file='before-update'))
    except (OSError, ValueError, milestone.ContinueError) as error:
        log(f'saved games: the save this game goes on from could not be marked to be kept ({error})')
        return False
    log(f'saved games: {Path(save).name} was made by another version and is kept from now on ("{START_LABEL}")')
    return True


LUA_STRING = r'"((?:[^"\\]|\\.)*)"'


def lua_unescape(text):
    out, i = [], 0
    while i < len(text):
        ch = text[i]
        if ch == '\\' and i + 1 < len(text):
            nxt = text[i + 1]
            digits = re.match(r'\d{1,3}', text[i + 1:])
            if digits:
                out.append(chr(int(digits.group(0)) % 256))
                i += 1 + len(digits.group(0))
                continue
            out.append({'n': '\n', 't': '\t', 'r': '\r'}.get(nxt, nxt))
            i += 2
            continue
        out.append(ch)
        i += 1
    raw = ''.join(out)
    try:
        return raw.encode('latin-1').decode('utf-8')
    except (UnicodeEncodeError, UnicodeDecodeError):
        return raw


def profile_chat_name(profile_dir):
    """The chat name a player chose in this X4 profile (/name, kept by X4 in uidata.xml as X4LAN_CHAT_SAVED.name), or ''."""
    try:
        text = (Path(profile_dir) / 'uidata.xml').read_text(encoding='utf-8', errors='replace')
    except OSError:
        return ''
    found = re.search(r'X4LAN_CHAT_SAVED\s*=\s*\{([^\n]*)', html.unescape(text))
    if not found:
        return ''
    name = re.search(r'\[\s*"name"\s*\]\s*=\s*' + LUA_STRING, found.group(1))
    return clean(lua_unescape(name.group(1))) if name else ''
