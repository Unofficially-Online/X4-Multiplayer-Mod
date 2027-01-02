"""A simulated restart after a desync for the launcher's progress window (src/lockstep/launcher/progress.py): the same
events, in the same order and at the same moments as the real restarts measured on 0.26.4, fed through the real feed
(progress.Feed) into a scratch folder, with a picture of the window at every stage. No X4, no launcher, no network.

    python tools/dev/restart_progress_sim.py --out <folder>            pictures (progresswin.render, the window's drawing)
    python tools/dev/restart_progress_sim.py --out <folder> --live     the real window process too, placed off every
                                                                       screen (nothing appears), its own pictures from
                                                                       PrintWindow, 10x faster than real time

The scenarios: the host's restart (direct game, a large save: a live restart on 9 Dec), a joiner's (rm1, 8 Dec),
a loading that takes longer than measured, a joiner whose host never comes back, the launcher stopping in the middle,
a first hosted game and a first join. Every line printed is a stage: its time, step, bar, time left, and the picture.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import progress, progresswin  # noqa: E402

NAMES = {'1': 'Ana', '2': 'Ben'}   # made-up chat names (the window shows the lobby's)

ROWS_HOST = [{'slot': 1, 'ready': True, 'host': True}]
ROWS_BOTH = [{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': True, 'host': False}]

# (seconds after the desync, call, arguments, picture: None | 'large' | 'banner')
HOST_RESTART = [
    (0, 'rejoin', ('host', {'phase': 'saving'}), None),
    (10, 'rejoin', ('host', {'phase': 'restarting'}), 'banner'),        # X4 still shows its ended page
    (12, 'event', ('x4_closed',), None),
    (22, 'shot', (), 'large'),
    (32, 'event', ('round',), None),
    (32, 'log_line', ('continue: desync-t12000 (-), tick 12000, 50.0 MB',), None),
    (33, 'phase', ('preparing', ['Getting the session ready...'], {'progress': {'what': 'session', 'done': 0.2}}), None),
    (45, 'log_line', ('missions: 3 in the save, owners 2,0,1',), None),
    (45, 'log_line', ('player references: PLAYER_REFS findings=20',), None),
    (55, 'shot', (), 'large'),
    (64, 'log_line', ('one player: X4\'s own player object kept, 1 other slot(s)\' taken out',), None),
    (73, 'log_line', ('slot 2: ship 0000000000012345 (ship in cluster), 2 ware(s) back',), None),
    (77, 'log_line', ('continued session C:\\sessions\\continue-r: from desync-t12000',), None),
    (77, 'phase', ('preparing', ['Starting X4 with the session...'], {'progress': {'what': 'session', 'done': 0.1}}), None),
    (78, 'event', ('x4_started',), None),
    (90, 'shot', (), 'large'),
    (101, 'event', ('x4_menu',), None),
    (110, 'phase', ('hosting', ['Hosting'], {'players': ROWS_HOST}), None),
    (125, 'shot', (), 'banner'),
    (149, 'phase', ('hosting', ['Hosting'], {'players': ROWS_BOTH}), None),
    (150, 'phase', ('loading', ['The game loads in 29 s'], {'load_in': 29}), None),
    (151, 'phase', ('session', ['Playing'], {}), None),
    (165, 'shot', (), 'banner'),
    (180, 'client_line', (1, "[Init   ] 0.00 Loading saved game 'save_009', first pass"), None),
    (195, 'shot', (), 'banner'),
    (215, 'client_line', (1, "[Init   ] 3021.03 Loading saved game 'save_009', second pass"), None),
    (225, 'relay_line', ('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1000',), 'banner'),
    (257, 'relay_line', ('NATIVE_GATE tick=60 digest=0 clients=2',), None),
    (259, 'client_line', (1, '[X4LAN] NATIVE_GATE REGION_CAMERA tick=60 mode=view installed=1'), None),
]

JOIN_RESTART = [
    (0, 'rejoin', ('join', {'phase': 'saving'}), None),
    (8, 'rejoin', ('join', {'phase': 'restarting'}), None),
    (10, 'event', ('x4_closed',), None),
    (11, 'event', ('round',), None),
    (12, 'phase', ('joining', ['The game restarts: waiting for the host to open the continued game...',
                               'Asking again every 5 s, for at most 300 s more.'], {}), None),
    (45, 'shot', (), 'large'),
    (85, 'phase', ('joining', ['Joining the game...'], {}), None),
    (86, 'phase', ('preparing', ['Building the overlay for this game, here, with this PC\'s own release...'],
                   {'progress': {'what': 'overlay', 'done': 0.5}}), 'large'),
    (94, 'event', ('x4_started',), None),
    (104, 'shot', (), 'large'),
    (112, 'event', ('x4_menu',), None),
    (113, 'phase', ('waiting', ['Joined the game as player 2 of 2.'], {'players': ROWS_BOTH, 'slot': 2}), None),
    (114, 'phase', ('loading', ['The game loads in 25 s'], {'load_in': 25}), None),
    (125, 'shot', (), 'banner'),
    (140, 'client_line', (2, "[Init   ] 0.00 Loading saved game 'save_009', first pass"), None),
    (175, 'client_line', (2, "[Init   ] 3021.03 Loading saved game 'save_009', second pass"), 'banner'),
    (200, 'client_line', (2, '[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=60 armed=1'), None),
]

SLOW_LOAD = [step for step in HOST_RESTART if step[0] <= 180 and step[1] != 'shot'] + [
    (300, 'shot', (), 'banner'),
    (301, 'shot', (), 'large'),
    (330, 'client_line', (1, "[Init   ] 3021.03 Loading saved game 'save_009', second pass"), 'banner'),
]

HOST_GONE = JOIN_RESTART[:5] + [
    (200, 'shot', (), 'large'),
    (312, 'phase', ('error', ['The host\'s game did not open within 5 minutes.', 'Cancel to go back.'], {}), 'large'),
]

LAUNCHER_STOPS = HOST_RESTART[:9] + [
    (60, 'end', ({'ended': 'the continued session could not be made'},), 'large'),
]

FIRST_HOST = [
    (0, 'begin', ('host',), None),
    (1, 'phase', ('preparing', ['Getting the session ready...'], {'progress': {'what': 'session', 'done': 0.0}}), None),
    (60, 'phase', ('preparing', ['Getting the session ready...'], {'progress': {'what': 'session', 'done': 0.55}}), 'large'),
]

FIRST_JOIN = [
    (0, 'begin', ('join',), None),
    (1, 'phase', ('joining', ['Looking up ABCD-EFGH...'], {}), None),
    (4, 'phase', ('preparing', ['Downloading the session from the master server (190 MB)...'],
                  {'progress': {'what': 'download', 'done': 0.4}}), 'large'),
]

# X4 Online's own start (the X4 Online icon): the first stage, then the lobby; times measured on 9 Dec on a player's PC
LOG = r'C:\Users\player\AppData\Local\X4 Online\repo\.local\second-1234.log'
FIRST_LAUNCH = [
    (0, 'begin', ('launch',), 'large'),
    (1, 'stage_step', ('checking', 'Steam running and signed in, X4 found, the installed files complete.'), 'large'),
    (6, 'stage_step', ('setup', "Preparing X4's game view and its multiplayer profile."), None),
    (8, 'event', ('setup',), 'large'),
    (10, 'event', ('x4_started',), 'large'),
    (14, 'event', ('x4_window',), 'banner'),
    (30, 'shot', (), 'banner'),
    (38, 'event', ('x4_menu',), None),
]
LAUNCH_STUCK = FIRST_LAUNCH[:5] + [
    (40, 'shot', (), 'large'),
    (75, 'shot', (), 'large'),
]
LAUNCH_NO_STEAM = FIRST_LAUNCH[:2] + [
    (3, 'stage_failed', ('Steam is not running, or you are not signed in to Steam.',
                         'Steam is not running. Start Steam and log in first.'), 'large'),
]
LAUNCH_X4_EXITS = FIRST_LAUNCH[:5] + [
    (19, 'end', ({'ended': 'X4 exited (4294967295) before "Entering startmenu" in x4ls-c1.log', 'error': True},), 'large'),
]
LAUNCH_OWN_X4 = FIRST_LAUNCH[:2] + [
    (2, 'stage_failed', ("X4 runs already, started from Steam in your own profile. Silver's Multiplayer Mod needs X4 in its "
                         'multiplayer profile, and only one X4 can run.', '',
                         {'title': 'X4 is already running.', 'tone': 'info', 'keep_s': 120,
                          'help': ['Close that X4, then click the "Silver\'s Multiplayer Mod" icon again.',
                                   'Or use Multiplayer in its main menu.']}), 'large'),
]
BACK_TO_PAGE = [
    (0, 'begin', ('page',), None),
    (1, 'event', ('setup',), 'large'),
    (4, 'event', ('x4_started',), 'large'),
    (9, 'event', ('x4_window',), 'banner'),
    (33, 'event', ('x4_menu',), None),
]
HOST_HANDOVER = [   # Play in Steam, then Host on X4's page: X4 closes once, the helper's window until X4 is back
    (0, 'begin', ('host',), None),
    (0, 'stage_step', ('x4', 'X4 closed: it opens again in its multiplayer profile with the game.'), 'large'),
]
HOST_STUCK = FIRST_HOST + [
    (440, 'shot', (), 'large'),
]

SCENARIOS = {
    'host-restart': (HOST_RESTART, {'names': NAMES, 'players': 2, 'slot': 1}),
    'join-restart': (JOIN_RESTART, {'slot': 2}),
    'slow-load': (SLOW_LOAD, {'names': NAMES, 'players': 2, 'slot': 1}),
    'host-gone': (HOST_GONE, {'slot': 2}),
    'launcher-stops': (LAUNCHER_STOPS, {'names': NAMES, 'players': 2, 'slot': 1}),
    'first-host': (FIRST_HOST, {}),
    'first-join': (FIRST_JOIN, {}),
    'first-launch': (FIRST_LAUNCH, {'log': LOG}),
    'launch-stuck': (LAUNCH_STUCK, {'log': LOG}),
    'launch-no-steam': (LAUNCH_NO_STEAM, {'log': LOG}),
    'launch-x4-exits': (LAUNCH_X4_EXITS, {'log': LOG}),
    'launch-own-x4': (LAUNCH_OWN_X4, {'log': LOG}),
    'back-to-page': (BACK_TO_PAGE, {'log': LOG}),
    'host-handover': (HOST_HANDOVER, {'log': LOG}),
    'host-stuck': (HOST_STUCK, {}),
}


class Clock:
    def __init__(self, start=1_800_000_000.0):
        self.now = start

    def __call__(self):
        return self.now


def play(name, script, info, out, clock=None, feed=None, wait=None, x4=None, pictures=True):
    """Feeds one scenario; returns its stages [(t, step, fraction, left, picture)]."""
    clock = clock or Clock()
    feed = feed or progress.Feed(out / f'{name}.json', log=lambda text: None, launch=False, clock=clock,
                                 log_path=info.get('log'))
    start = clock()
    stages = []
    x4_up = [False]
    for at, call, args, picture in script:
        if wait is not None:
            wait(start + at)
        else:
            while clock() < start + at:   # the feed's own ticker once a simulated second
                clock.now = min(start + at, clock.now + 1.0)
                feed.tick()
        if call == 'rejoin':
            feed.rejoin(args[0], args[1], info)
            x4_up[0] = args[1]['phase'] in ('saving', 'restarting')
        elif call == 'event':
            data = {'pid': x4} if args[0] == 'x4_started' else {}
            feed.event(args[0], **data)
            if args[0] == 'x4_closed':
                x4_up[0] = False
            elif args[0] == 'x4_menu':
                x4_up[0] = True
        elif call == 'begin':
            feed.begin(args[0], info)
        elif call == 'end':
            feed.end(args[0])
        elif call == 'stage_step':
            progress.stage_step(feed, *args)
        elif call == 'stage_failed':
            reason, output, *extra = args
            progress.stage_failed(feed, reason, output, **(extra[0] if extra else {}))
        elif call != 'shot':
            getattr(feed, call)(*args)
        snap = feed.snapshot()
        if picture and pictures and snap is not None:
            compact = picture == 'banner'
            file = out / f'{name}-{len(stages) + 1:02d}-{snap["step"]}{"-banner" if compact else ""}.png'
            width, height, pixels = progresswin.render(snap, 1.0, compact, anim=7)
            progresswin.write_png(file, width, height, pixels)
            stages.append((at, snap['step'], snap['fraction'], snap.get('left', snap['state']), file.name))
        elif picture and snap is not None:
            stages.append((at, snap['step'], snap['fraction'], snap.get('left', snap['state']), '-'))
    snap = feed.snapshot()
    stages.append((script[-1][0], snap['step'], snap['fraction'], snap.get('left', snap['state']), f'end: {snap["state"]}'))
    return stages, feed


def check(name, stages):
    fractions = [s[2] for s in stages]
    assert all(b >= a for a, b in zip(fractions, fractions[1:])), f'{name}: the bar went back: {fractions}'


def live(out, speed=10.0):
    """The host's restart with the real window process (off screen) taking its own pictures."""
    shots = out / 'live'
    if shots.exists():
        shutil.rmtree(shots)
    shots.mkdir(parents=True)
    t0 = time.time()
    clock = Clock(t0)
    real = lambda: t0 + (time.time() - t0) * speed   # noqa: E731
    path = out / 'live.json'
    feed = progress.Feed(path, log=print, launch=False, clock=lambda: real())
    feed.rejoin('host', {'phase': 'saving'}, SCENARIOS['host-restart'][1])
    pythonw = Path(sys.executable).with_name('pythonw.exe')
    window = subprocess.Popen([str(pythonw if pythonw.is_file() else sys.executable),
                               str(ROOT / 'src/lockstep/launcher/progresswin.py'), '--file', str(path),
                               '--offscreen', '--shots', str(shots)])

    def wait(until):
        while real() < until:
            feed.tick()
            time.sleep(0.05)
    script = [step for step in HOST_RESTART if step[0] > 0]
    stages, _ = play('live', script, SCENARIOS['host-restart'][1], out, clock=clock, feed=feed, wait=wait, pictures=False)
    try:
        code = window.wait(15)
    except subprocess.TimeoutExpired:
        window.kill()
        code = 'killed (did not close by itself)'
    pictures = sorted(p.name for p in shots.glob('*.png'))
    return code, pictures


def live_launch(out, speed=4.0):
    """The X4 Online icon's start with the real window process (off screen): the first stage's feed writes the file and
    the window draws it, the stage hands over to a second feed (as x4ls lobby does: the same file, the same window,
    progress.Feed.child_env and go_on), X4's menu ends the wait and the window closes by itself (exit 3)."""
    shots = out / 'live-launch'
    if shots.exists():
        shutil.rmtree(shots)
    shots.mkdir(parents=True)
    t0 = time.time()
    real = lambda: t0 + (time.time() - t0) * speed   # noqa: E731
    stage = progress.stage(out / 'live-launch.json', 'launch', launch=False, clock=real, environ={},
                           log_path=LOG)
    pythonw = Path(sys.executable).with_name('pythonw.exe')
    window = subprocess.Popen([str(pythonw if pythonw.is_file() else sys.executable),
                               str(ROOT / 'src/lockstep/launcher/progresswin.py'), '--file', str(stage.path),
                               '--owner', str(os.getpid()), '--offscreen', '--shots', str(shots)])

    def until(at, feed):
        while real() < t0 + at:
            feed.tick()
            time.sleep(0.05)
    until(1, stage)
    progress.stage_step(stage, 'checking', 'Steam running and signed in, X4 found, the installed files complete.')
    until(6, stage)
    progress.stage_step(stage, 'setup', "Preparing X4's game view and its multiplayer profile.")
    env = stage.child_env(environ={})
    env[progress.ENV_WINDOW] = str(window.pid)
    stage.pause()
    lobby = progress.Feed(stage.path, log=lambda text: None, launch=True, clock=real, log_path=LOG,
                          window=env[progress.ENV_WINDOW])
    saved = progress.FEED
    progress.FEED = lobby
    try:
        progress.go_on('', environ=env)
        until(10, lobby)
        lobby.event('x4_started')
        until(14, lobby)
        lobby.event('x4_window')
        until(38, lobby)
        lobby.event('x4_menu')
    finally:
        progress.FEED = saved
    try:
        code = window.wait(15)
    except subprocess.TimeoutExpired:
        window.kill()
        code = 'killed (did not close by itself)'
    return code, lobby.launches, sorted(p.name for p in shots.glob('*.png'))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('--out', required=True)
    parser.add_argument('--only', help='one scenario')
    parser.add_argument('--live', action='store_true')
    o = parser.parse_args(argv)
    out = Path(o.out)
    out.mkdir(parents=True, exist_ok=True)
    report = {}
    for name, (script, info) in SCENARIOS.items():
        if o.only and name != o.only:
            continue
        stages, feed = play(name, script, info, out)
        check(name, stages)
        report[name] = stages
        print(f'== {name}')
        for at, step, fraction, left, picture in stages:
            print(f'  {at:4d} s  {step:10s} {fraction * 100:5.1f} %  {left:28s} {picture}')
    if not o.only:   # the installer's end: a word for the player, not a wait
        link = r"C:\Users\player\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Silver's Multiplayer Mod.lnk"
        for name, snap in (('installed', progress.installed_snapshot('0.26.5', shortcut=link)),
                           ('updated', progress.installed_snapshot('0.26.5', '0.26.4', shortcut=link, upgrade=True))):
            width, height, pixels = progresswin.render(snap, 1.0, False)
            progresswin.write_png(out / f'{name}.png', width, height, pixels)
            print(f'== {name}: {snap["title"]}  ({name}.png)')
    if o.live:
        code, pictures = live(out)
        print(f'== live window: exit {code}, {len(pictures)} pictures: {", ".join(pictures)}')
        report['live'] = {'exit': code, 'pictures': pictures}
        code, launched, pictures = live_launch(out)
        print(f'== live launch window: exit {code}, windows started by the lobby {launched} (0: it kept the first '
              f'stage\'s), {len(pictures)} pictures: {", ".join(pictures)}')
        report['live-launch'] = {'exit': code, 'lobby_windows': launched, 'pictures': pictures}
    (out / 'stages.json').write_text(json.dumps(report, indent=1) + '\n', encoding='utf-8')
    return 0


if __name__ == '__main__':
    sys.exit(main())
