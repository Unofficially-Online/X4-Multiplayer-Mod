"""x4ls server-start: what START SERVER.cmd of the server package runs (tools/make_server_package.py, docs/NETPLAY.md
"Headless server"). For a person who has never seen `x4ls server`: it looks whether this PC can hold a server and says in words
what is missing, asks a few questions the first time, starts `x4ls server` beside itself, and shows the join code.

- The server runs without a window of its own: this one may be closed, and START SERVER.cmd opens it again. STOP SERVER.cmd
  (`--stop`) saves and ends; FRESH START.cmd (`--fresh`) does that and starts again, which gives X4's memory back.
- Nothing is installed, no service, no task, no firewall rule, no administrator: friends come over the lobby server's relay
  (X4MP_RELAY_ONLY, X4MP_NO_DIRECT, unless they are set).
- It has a lane of its own (LANE: the profile 45857), so a player's own X4 Online on the same PC keeps its profile and saves."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

from . import game, netcli, netplay, serverkeep, serverplaces, session, shop
from .modname import MOD_NAME

LANE, PORT = 7, 47020
SETTINGS, PAGE, LOG, RUNNING, PLACES = 'start.json', 'page.lua', 'window.log', 'running.json', 'places.json'   # below .local/server
MEMORY_MB, COMMIT_MB, DISK_GB, PROCESSORS = 15000, 20000, 15, 4   # 16 GB of memory show as somewhat less
CODE = re.compile(r"\bcode = '([2-9A-Z]{4}-[2-9A-Z]{4})'")
PHASE = re.compile(r"\bphase = '(\w+)'")
LOOK_S, STILL_S, ERROR_S = 2.0, 60.0, 20.0   # ERROR_S: a page that stands on its error so long mends nothing by itself
LANES_ENV = 'X4LS_SERVER_LANES'   # another place for the server's view of X4 (on X4's drive) than <drive>:\\x4ls-lanes
CLOSED = 'The server runs on. START SERVER opens this window again; STOP SERVER saves the game and ends it.'


def folder(root=None):
    return Path(root or session.ROOT) / netcli.SERVER_STATE


def read(path):
    try:
        data = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + '.part')
    part.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
    os.replace(part, path)


# ---- the questions ----
def answer(ask, question, default, good):
    """One question until its answer is good (good(text) -> the value, or None); Enter takes the default."""
    while True:
        text = ask(f'{question} [{default}]: ').strip() or str(default)
        value = good(text)
        if value is not None:
            return value
        print('  That is no answer to this question.', flush=True)


def x4_folder(text):
    """A folder a person typed or dragged into the window, when an X4 lies there."""
    path = Path(text.strip().strip('"'))
    path = path.parent if path.name.lower() == 'x4.exe' else path
    return path if text.strip() and (path / 'X4.exe').is_file() else None


def mod_question(where, old, ask, say):
    """The folder names of the mods this game has, of those in X4's extensions folder. None there: no question."""
    from . import mods
    there = sorted(mods.installed(game.install_of(str(where))).values(), key=lambda e: mods.label(e).lower())
    if not there:
        return []
    say('Mods in this X4 (every friend needs the same ones):')
    for number, entry in enumerate(there, 1):
        say(f'  {number}  {mods.label(entry)}')
    before = [str(n) for n, e in enumerate(there, 1) if e['folder'] in (old.get('mods') or ())]

    def numbers(text):
        if text.strip().lower() in ('none', 'no'):
            return []
        parts = [p.strip() for p in text.split(',') if p.strip()]
        good = parts and all(p.isdigit() and 1 <= int(p) <= len(there) for p in parts)
        return [there[n - 1]['folder'] for n in sorted({int(p) for p in parts})] if good else None
    return answer(ask, 'Mods of a new game ("none", or numbers as 1,3)', ','.join(before) or 'none', numbers)


def questions(old, ask=input, say=print):
    """The answers this server starts with: {game, friends, own, mods, name, public, reports}."""
    try:
        found = Path(old['game']) if x4_folder(str(old.get('game') or '')) else game.locate()[0]
        say(f'X4 found: {found}')
        where = answer(ask, 'Which X4 (Enter: this one, or another folder)', found, x4_folder)
    except SystemExit as why:   # game.NotFound, or linuxplat.Problem
        if getattr(why, 'kind', 'none') not in ('none', 'gone', 'no-x4', 'no-steam'):   # X4 is there, its Proton is not: no other
            raise                                                                   # folder helps, the words of the problem do
        if getattr(why, 'kind', '') in ('no-x4', 'no-steam'):   # Linux: those words name the players' install.sh
            why = 'not in Steam, Heroic or Lutris.'
        say(f'No X4 was found by itself: {why}')
        where = answer(ask, 'The folder X4 lies in (the one with X4.exe)', '', x4_folder)
    most = netplay.PLAYERS_MAX - 1
    friends = answer(ask, f'How many friends may play at once (1 to {most})', old.get('friends') or 3,
                     lambda t: int(t) if t.isdigit() and 1 <= int(t) <= most else None)
    own = answer(ask, 'A new game: "shared" (one company for all friends) or "own" (a company each)', 'own' if old.get('own') else 'shared',
                 lambda t: {'shared': False, 'own': True}.get(t.lower()))
    picked = mod_question(where, old, ask, say)
    name = answer(ask, 'A name for the game', old.get('name') or 'My server',
                  lambda t: t if 0 < len(t.encode('utf-8')) <= 40 and '|' not in t and t.isprintable() else None)
    public = answer(ask, 'Who may join: "code" (only who has the join code) or "all" (it stands in the public list)',
                    'all' if old.get('public') else 'code', lambda t: {'code': False, 'all': True}.get(t.lower()))
    say(f"{MOD_NAME} sends a report with its logs when something goes wrong and at each game's end, as on a player's PC.")
    reports = answer(ask, 'Send them (yes or no)', 'no' if old.get('reports') is False else 'yes',
                     lambda t: {'yes': True, 'no': False}.get(t.lower()))
    return {'game': str(where), 'friends': friends, 'own': own, 'mods': picked, 'name': name, 'public': public, 'reports': reports}


def place_question(at, settings, ask, say):
    """SETTINGS: who holds which place of the game that goes on, and one to let go: {slot: key} for the next START. A game
    without friends yet: no question."""
    kept = {int(k): v for k, v in (settings.get('let_go') or {}).items()}
    info = (serverkeep.read_record(at, LANE) or {}).get('info') or {}
    there = serverplaces.holders(serverplaces.info_left(info, {**serverplaces.let_go(at / PLACES), **kept}))
    if not any(there.values()):
        return kept
    say('The places of the game that goes on (a place is its first friend\'s, also while that friend is away):')
    for slot, name in there.items():
        say(f'  {slot}  {name or "free"}')
    say('Letting a place go gives it away: its ship, and in a game with a company each the whole company with its money,')
    say('ships and stations, belong to the next new friend from then on. Whoever had it starts anew when they come back.')

    def number(text):
        if text.strip().lower() in ('none', 'no'):
            return 0
        return int(text) if text.strip().isdigit() and there.get(int(text)) else None
    slot = answer(ask, 'Let a place go to the next new friend ("none", or its number)', 'none', number)
    return {**kept, slot: serverplaces.key_of(there[slot])} if slot else kept


# ---- what this PC has ----
def file_system(path):
    """'NTFS', another name, or '' when Windows does not say."""
    if os.name != 'nt':
        return ''
    import ctypes
    name = ctypes.create_unicode_buffer(64)
    root = os.path.splitdrive(str(Path(path).resolve()))[0] + '\\'
    return name.value if ctypes.windll.kernel32.GetVolumeInformationW(root, None, 0, None, None, None, name, 64) else ''


def facts(settings, root):
    from . import machine
    memory = machine.memory_facts() or {}
    return {'memory_mb': memory.get('total_mb'), 'commit_mb': memory.get('commit_limit_mb'), 'processors': os.cpu_count(),
            'free_gb': shutil.disk_usage(root).free // (1 << 30), 'file_system': file_system(settings['game'])}


def hints(f):
    """What is short on this PC, in words; the server starts all the same."""
    out = []
    if f.get('memory_mb') and f['memory_mb'] < MEMORY_MB:
        out.append(f"This PC has {f['memory_mb'] / 1024:.0f} GB of memory; a server needs 16. It may stop in a big world.")
    elif f.get('commit_mb') and f['commit_mb'] < COMMIT_MB:
        out.append('The page file is small: let Windows manage its size, or X4 ends after some hours.')
    if f.get('processors') and f['processors'] < PROCESSORS:
        out.append(f"This PC has {f['processors']} processors; with fewer than {PROCESSORS} the game runs slowly.")
    if f.get('free_gb') is not None and f['free_gb'] < DISK_GB:
        out.append(f"Only {f['free_gb']} GB are free on this drive: a server writes 4 to 8 GB a day and tidies up at each start.")
    return out


def chosen(settings):
    """The X4 of the answers, for the parts of the launcher that look for one under Linux (its prefix, its Proton)."""
    from . import linuxplat
    return {} if os.name == 'nt' else {linuxplat.GAME_ENV: settings['game']}


def look(settings, root, say=print, get=facts):
    """The X4 can be played here (SystemExit with the reason otherwise); what is short is said."""
    from . import steam
    os.environ.update(chosen(settings))
    where = game.install_of(settings['game'])
    if not (where / 'X4.exe').is_file():
        raise SystemExit(f'There is no X4 in {where} any more. Run SETTINGS to choose its folder.')
    build = game.verify_exe(where)
    if shop.HERE == shop.GOG:
        say('X4 from GOG: no sign-in is needed.')
    else:
        ok, message = steam.status()
        if not ok:
            raise SystemExit(f"X4 from Steam needs Steam on this PC, running and signed in. {message}")
        say('X4 from Steam: Steam has to stay signed in on this PC, and it plays X4 on one PC at a time.')
    found = get(settings, root)
    if found.get('file_system') and found['file_system'].upper() != 'NTFS':
        raise SystemExit(f"X4 lies on a drive with {found['file_system']}. The server needs X4 on a drive with NTFS.")
    for line in hints(found):
        say(f'Please note: {line}')
    return build


def x4_closed(at, new, ask, say, times=5):
    """Another X4 on this PC: a world is made with no other one open; a game that goes on starts beside an X4 Online game, not
    beside an X4 started without it. Asks for it to be closed; SystemExit when it stays."""
    for _ in range(times):
        if not session.x4_running():
            return
        others = session.other_clients()
        if not new and serverkeep.read_record(at, LANE) and others and all(client for _pid, client in others):
            return
        say('X4 is running on this PC. The server cannot make or load its game beside it.')
        ask('Close X4, then press Enter here (you may play again when the join code is there): ')
    raise SystemExit('X4 is still running on this PC. Close it, then press START SERVER again.')


# ---- the server beside this window ----
def running(at):
    """The pid of the server START SERVER started, while that very process runs."""
    from . import lobby
    record = read(at / RUNNING)
    pid = record.get('pid')
    return pid if pid and lobby.record_alive(record, pid) else None


def command(settings, at, new=False):
    words = [sys.executable, '-s', '-u', str(session.ROOT / 'tools' / 'x4ls.py'), 'server', '--lane', LANE, '--port', PORT,
             '--slots', settings['friends'] + 1, '--name', settings['name'], '--chat-name', 'server', '--game', settings['game'],
             '--state-mirror', at / PAGE, '--close-when-over']
    return [str(w) for w in words + (['--public'] if settings.get('public') else []) + (['--mode', 'factions'] if settings.get('own') else [])
            + (['--new'] if new else [])
            + (['--graphics-card'] if settings.get('graphics_card') else [])
            + (['--lanes', os.environ[LANES_ENV]] if os.environ.get(LANES_ENV) else [])]


def start(settings, at, new=False, popen=subprocess.Popen):
    """The server as a process of its own without a window, its rows in window.log (the last start's in window-before.log)."""
    from . import lobby, mods
    at.mkdir(parents=True, exist_ok=True)
    (at / PAGE).unlink(missing_ok=True)
    if (at / LOG).exists():
        os.replace(at / LOG, at / 'window-before.log')
    environ = {'X4MP_RELAY_ONLY': '1', 'X4MP_NO_DIRECT': '1', **os.environ, **chosen(settings), 'PYTHONUTF8': '1'}
    if settings.get('mods'):
        environ[mods.SERVER_MODS_ENV] = json.dumps(settings['mods'])
    places = {**serverplaces.let_go(at / PLACES), **{int(k): v for k, v in (settings.get('let_go') or {}).items()}}
    serverplaces.write(at / PLACES, {} if new else places)
    environ[serverplaces.ENV] = str(at / PLACES)
    if settings.get('reports') is False:   # nobody sees the page's switch on a server
        environ['X4MP_AUTO_REPORTS'] = '0'
    apart = ({'creationflags': subprocess.CREATE_NO_WINDOW | subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == 'nt'
             else {'start_new_session': True})
    with open(at / LOG, 'w', encoding='utf-8') as log:
        made = popen(command(settings, at, new), cwd=session.ROOT, env=environ, stdin=subprocess.DEVNULL, stdout=log,
                     stderr=subprocess.STDOUT, **apart)
    write(at / RUNNING, lobby.stamp_pid({'pid': made.pid, 'at': time.time()}, made.pid))
    return made.pid


def last_words(at, most=6):
    """Why the server ended, as its log has it: the reason of its result, else its last rows."""
    try:
        text = (at / LOG).read_text(encoding='utf-8', errors='replace')
    except OSError:
        return []
    said = re.findall(r'^  "(?:error|ended)": "(.*)",?$', text, re.M)
    return said[-1:] or [row for row in text.splitlines() if row.strip()][-most:]


def page_error(page):
    """The words of a page that stands on an error, [] otherwise. 'What was tried | why it failed': the reason alone."""
    phase = PHASE.search(page)
    if not phase or phase.group(1) != 'error':
        return []
    lines = re.search(r"\blines = \{((?:'(?:[^'\\]|\\.)*'(?:, )?)*)\}", page)
    said = [re.sub(r'\\(.)', r'\1', line) for line in re.findall(r"'((?:[^'\\]|\\.)*)'", lines.group(1) if lines else '')]
    return [line.split(' | ')[-1] for line in said if line != 'Cancel to go back.'] or ['no reason was given']


def end_now(at):
    """The server START SERVER started and all it began, without a save: only while no game runs."""
    from . import proctree
    pid = running(at)
    if pid:
        proctree.kill(pid, float(read(at / RUNNING).get('at') or 0) or None)


def watch(at, say=print, sleep=time.sleep, clock=time.time):
    """The join code and each new one, until the server ends (0: it was asked to, its game is saved) or Ctrl+C."""
    shown, since, told, wrong = None, clock(), 0, None
    goes_on = bool(serverkeep.read_record(at, LANE))   # a game of before: no world is made
    while True:
        alive = running(at)
        try:
            page = (at / PAGE).read_text(encoding='utf-8', errors='replace')
        except OSError:
            page = ''
        code, phase = CODE.search(page), PHASE.search(page)
        if code and phase and phase.group(1) == 'session' and code.group(1) != shown:
            again, shown = shown is not None, code.group(1)
            say('')
            say(f"  {'THE JOIN CODE IS NEW' if again else 'THE SERVER RUNS'}. JOIN CODE:  {shown}")
            say('  Your friends open the Multiplayer page in X4, choose Join and type it in.')
            say('  You may close this window. STOP SERVER saves the game and ends the server.')
            say('')
        error = page_error(page) if shown is None else []
        wrong = (wrong or clock()) if error else None
        if error and clock() - wrong >= ERROR_S:
            say('The server could not start its game:')
            for line in error:
                say(f'  {line}')
            say(f'  All of its rows: {at / LOG}')
            end_now(at)
            say('The server was ended; no game ran, so nothing is lost. START SERVER tries again.')
            return 1
        if not error and shown is None and clock() - since > (told + 1) * STILL_S:
            told += 1
            say(f'  ... {told} min. ' + ('The game is loaded; that takes 1 to 5 minutes.' if goes_on
                                         else 'The first start makes the world and takes 5 to 10 minutes.'))
        if alive is None:
            words, record = last_words(at), serverkeep.read_record(at, LANE) or {}
            stopped = (record.get('ended') == 'stopped'
                       and float((record.get('answer') or {}).get('at') or 0) >= float(read(at / RUNNING).get('at') or 0))
            say('The server has ended, its game is saved.' if stopped else 'The server has ended:')
            for line in () if stopped else words:
                say(f'  {line}')
            if not stopped:
                say(f'  All of its rows, for you alone (they name your friends): {at / LOG}')
            return 0 if stopped else 1
        sleep(LOOK_S)


def stop(at, say=print, sleep=time.sleep, ask=None, wait=None):
    """STOP SERVER: every PC saves, the server and its X4 end. True: it is gone and the game is saved."""
    if running(at) is None:
        say('No server runs here.')
        return True
    say('The game is saved, then the server ends. This takes some seconds, longer while a friend is on the way in.')
    asked = time.time()
    (ask or serverkeep.ask)(at, LANE, 'STOP')
    got = wait(at, LANE, asked) if wait else serverkeep.wait_answer(at, LANE, asked, word='STOP')
    if (got or {}).get('what') == 'stopped':
        for _ in range(60):
            if running(at) is None:
                break
            sleep(1)
        say('The game is saved and the server has ended. START SERVER goes on from here. Within two minutes it keeps its')
        say('join code; later look for the code in its window.')
        return True
    if got is None:
        serverkeep.request_path(at, LANE).unlink(missing_ok=True)
        try:
            error = page_error((at / PAGE).read_text(encoding='utf-8', errors='replace'))
        except OSError:
            error = []
        if error:
            end_now(at)
            say('No game runs on this server just now, so nothing is lost: ' + ' '.join(error))
            say('The server was ended.')
            return True
        say('The server gave no answer. It runs on; try again in a minute.')
    else:
        say('X4 did not save just now (it refuses during some talks). The server runs on; try again in a minute.')
    return False


def main(args, ask=input, say=print):
    """x4ls server-start [--settings] [--new] [--stop | --fresh]."""
    at = folder()
    if args.stop:
        return 0 if stop(at, say) else 1
    settings = read(at / SETTINGS)
    if args.settings or not settings.get('game'):
        try:
            settings = {**settings, **questions(settings, ask, say)}
        except (EOFError, KeyboardInterrupt):
            raise SystemExit('The questions were not answered to their end. Nothing is kept and nothing was started.') from None
        write(at / SETTINGS, settings)
        say('These answers are kept. SETTINGS asks again; a game that goes on keeps its number of places.')
        if args.settings:
            try:
                settings['let_go'] = place_question(at, settings, ask, say)
            except (EOFError, KeyboardInterrupt):
                raise SystemExit('The answers before this one are kept; no place was let go.') from None
            write(at / SETTINGS, settings)
            return 0
    if args.fresh and not stop(at, say):
        return 1
    if running(at) is None:
        look(settings, session.ROOT, say)
        if args.new and ask('A NEW game begins; the old one stays in its saves. Type yes: ').strip().lower() != 'yes':
            return 1
        x4_closed(at, args.new, ask, say)
        start(settings, at, args.new)
        if settings.pop('let_go', None):   # the server has them now
            write(at / SETTINGS, settings)
        say('The server starts ...')
    else:
        say('The server runs already.')
    try:
        return watch(at, say)
    except KeyboardInterrupt:
        say(CLOSED)
        return 0
