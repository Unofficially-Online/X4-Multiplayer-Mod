"""Runs on the second Windows test PC (the laptop) from this PC, over ssh: a release line pushed there (a git archive of
a commit, a gate DLL, a save), a solo or two-client `release_check.py perf` or `x4ls play` started in the laptop's
desktop session through a one-off scheduled task, waited for, and its run folders fetched back. The laptop is held by
C:/x4ls-locks/laptop (mkdir + owner.txt on this PC) for the run.

    python tools/dev/laptop_run.py state                                   power, clocks, memory, programs, user idle
    python tools/dev/laptop_run.py push --name rk22 --commit 7b4bb617 --dll DLL --save DIR
    python tools/dev/laptop_run.py doctor --name rk22                      x4ls doctor in the pushed tree
    python tools/dev/laptop_run.py perf --name rk22 --solo 1 --minutes 6   (no --solo: every client of the session)
    python tools/dev/laptop_run.py perf --name rk22 --solo 1 --plan still --presentmon PM.exe   (at rest, frames by PresentMon)
    python tools/dev/laptop_run.py vanilla --name rk22 --snapshot REMOTE_SAVE --profile 45854 --presentmon PM.exe
                                                                           plain X4 (no extension of ours, no gate) at rest
    python tools/dev/laptop_run.py play --name rk22 --clients 2 --overlay REMOTE --snapshot REMOTE [-- x4ls play args]
    python tools/dev/laptop_run.py stop --name rk22                        this tool's processes there (by path)
    python tools/dev/laptop_run.py summary DIR [DIR ...]                   the figures of fetched runs again

What it does there, and why:
- Everything lives under <root>\\<name> (default C:\\x4mp\\<name>): repo\\ (the archive, with a .laptop-run-tree marker
  holding the commit), dll\\, save\\, jobs\\<job>\\ (job.json, out.log, done, samples\\) and a copy of this tool, which
  is the driver of a job there (`remote`). A Python venv with psutil (<root>\\venv-bench) runs it: without psutil the
  release check samples no processor time and sees no other X4.
- OpenSSH lands in session 0, where X4 gets no desktop. A job starts as a one-off scheduled task in the user's session
  (interactive token, a trigger in the past so it never fires by itself, run once by schtasks /Run, deleted after).
  The task is registered from XML for three settings the /SC ONCE form cannot give: priority 4 (a normal process, as a
  run started from a shell on this PC; the default 7 is below normal with lower memory and I/O priority), no stop on
  battery and a time limit.
- release_check.py perf there runs without --locks (the laptop has no slots): its own profile guard allows only
  45855..45858 then; the driver passes the laptop's disposable profiles (--profiles, default 45850,45851) as the held
  ones, and always --keep-logs. Nothing else of the measurement changes.
- Nothing is deleted recursively, here or there (the user, 28 Nov): a tree is never replaced (push another commit
  under a fresh --name), raw logs stay in the run folders, the files a call sends go to a fresh local folder
  (.local/laptop-runs/staging). A run over --fetch-max-mb comes back without its raw logs (files up to 8 MB each).
- Samplers beside the run (samples\\): typeperf (processor performance and time; its memory counters where the
  laptop has them: on the 28 Nov laptop the Memory counter set is missing), nvidia-smi (clocks, load, power), psutil
  (available memory, the page file, each X4's working set, private bytes and page faults, the power line). The memory
  watchdog, a sampler of its own (available memory every second), stops the job's X4 when available memory stays below
  --memory-floor-gb for 3 s, or at once below half of it.
- Before a job: no X4 there that is not this tool's (by the lanes path); OneDrive stopped for the run and started
  again after; free memory >= --min-free-gb-per-x4 per X4; while C:/x4ls-locks/USER-PLAYING.txt exists the job waits
  until the laptop's user has been idle --idle-s seconds.
- Processes are stopped only by this job's tree or lanes path in their command line.
- Lanes: a perf or play job on the default lanes (C:\\x4ls-lanes-bench) that still hold game views (a stopped job's c1,
  c2, ...: x4ls refuses such lanes) takes the first of C:\\x4ls-lanes-bench-2, -3, ... without views and prints it.
  Lanes named with --lanes are used as given.
- Plain X4 against the mod (vanilla, 28 Nov): a new game view with the official DLCs only, a disposable profile never
  used there, the launcher's config and the same save, X4 started with a client's arguments (no extension, so no
  probe and no gate); the start menu's Continue by Enter sent as a window message; then --minutes at rest. Its game
  clock is read from X4's memory (TimerBase, X4 9.00), the frames by PresentMon (--presentmon: the official console
  build of GameTechDev/PresentMon, run over the elevated ssh session); `perf --plan still` is the mod's run of the same
  situation (the release check's flight plan left empty).

Other test PCs (--machine NAME --slot SLOT[,SLOT...], 3 Dec):
- The laptop is the built-in machine 'laptop'. Any other comes from ~/.x4mp/machines.json on this PC (kept out of the
  repository: machine and account names), e.g.
      {"big": {"host": "user@host", "game": "C:\\\\x4-900-pinned", "python": "C:\\\\...\\\\python.exe", "shared": true,
               "onedrive": "leave", "memory_floor_gb": 5,
               "slots": {"big-a": {"profiles": "45850,45851"}, "big-b": {"profiles": "45853,45854"}}}}
  game: the X4 folder there (passed as --game to x4ls, X4LS_RELCHECK_GAME to the release check); python: the interpreter
  the venv is made from (where `python` there is only the Store's alias); onedrive and memory_floor_gb: the defaults of
  --onedrive and --memory-floor-gb there.
- A machine with slots (shared: true) runs one job per slot at the same time. A slot is a lock folder
  C:/x4ls-locks/<slot> on this PC, its disposable profiles and its own lanes there (default C:\\x4ls-lanes-<slot>);
  --slot a,b takes both locks for a run of more clients (their profiles must follow each other in the launcher's list:
  the clients take them in that order, the first slot's lanes). Each x4ls play there picks a free relay port by itself.
- On a shared machine the X4 of other slots' jobs (under an x4ls-lanes folder) are no reason to wait; every other X4
  is. The free-memory check (--min-free-gb-per-x4 per X4 of the job) and the watchdog hold for every job alike.
- Every job's X4 are muted in the Windows mixer there (--sound keeps them audible): a watcher beside the driver, in
  the desktop session, mutes the audio sessions of the X4 under the job's lanes; nothing in the game changes.
"""
import argparse
import base64
import csv
import hashlib
import io
import json
import os
import re
import secrets
import shutil
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

def _laptop_host():
    """The laptop's ssh target (user@host): $X4MP_LAPTOP_HOST, else the first line of ~/.x4mp/laptop_host.txt.

    Kept out of the repository on purpose (a private machine and account name)."""
    env = os.environ.get('X4MP_LAPTOP_HOST', '').strip()
    if env:
        return env
    try:
        return (Path.home() / '.x4mp' / 'laptop_host.txt').read_text(encoding='utf-8').splitlines()[0].strip()
    except (OSError, IndexError):
        return ''


HOST = _laptop_host()
REMOTE_ROOT = 'C:\\x4mp'
LOCKS = Path('C:/x4ls-locks')
LANES = 'C:\\x4ls-lanes-bench'
PROFILES = (45850, 45851)
MARKER = '.laptop-run-tree'
VENV = 'venv-bench'
TASK_PREFIX = 'x4mp-laptoprun-'
SSH_OPTS = ['-o', 'LogLevel=ERROR', '-o', 'BatchMode=yes', '-o', 'ConnectTimeout=90', '-o', 'ServerAliveInterval=30']
# The second PC's sshd PENALISES this PC's address when a connection ends before it authenticates (a short ConnectTimeout,
# a timeout wrapper giving up while the busy PC's banner comes late) and then drops every new connection from here;
# retries keep the penalty alive (measured by main in its OpenSSH log, 13 Dec 07:4x; RULES-FOR-AGENTS.md, last section):
# ConnectTimeout >= 90, no wrapper under 120 s, after a refused connection WAIT 5 MINUTES, then one try per 5 minutes.
SSH_MIN_TIMEOUT, SSH_REFUSED_WAIT, SSH_REFUSED_TRIES = 120, 300, 4
SSH_REFUSED = ('banner exchange', 'kex_exchange_identification', 'Connection timed out', 'Connection reset',
               'Connection refused', 'connection abort', 'Connection closed by')


def ssh_refused(returncode, stderr):
    """Whether ssh / scp failed before the connection was made (the command did not run there): exit 255 and a refusal."""
    return returncode == 255 and any(s in stderr for s in SSH_REFUSED)


def run_ssh(cmd, timeout, wait=None):
    """ssh / scp `cmd` (captured); a refused connection is tried again after SSH_REFUSED_WAIT s (one try per 5 minutes,
    SSH_REFUSED_TRIES at most); a command that ran is never repeated. Returns the CompletedProcess."""
    wait = time.sleep if wait is None else wait
    for attempt in range(SSH_REFUSED_TRIES):
        p = subprocess.run(cmd, capture_output=True, timeout=max(timeout, SSH_MIN_TIMEOUT))
        err = p.stderr.decode('utf-8', 'replace')
        if not ssh_refused(p.returncode, err) or attempt == SSH_REFUSED_TRIES - 1:
            return p
        print('%s refused by the second PC (%s): the next try in %d s' % (cmd[0], err.strip()[-90:], SSH_REFUSED_WAIT), flush=True)
        wait(SSH_REFUSED_WAIT)
    return p
# release_check's launcher index of a profile id (profile.ALL_PROFILES order): X4LS_FIRST_PROFILE of client 1
ALL_PROFILES = (45850, 45851, 45853, 45854, 45855, 45856, 45857, 45858, 45859, 45860, 45861, 45862,
                45863, 45864, 45865, 45866, 45867, 45868, 45869, 45870)
TREE_PROFILES = re.compile(r'^ALL_PROFILES\s*=\s*\(([\d,\s]+)\)', re.M)   # a pushed tree's src/lockstep/launcher/profile.py
COUNTERS = ('\\Memory\\Available MBytes', '\\Memory\\Page Reads/sec', '\\Processor Information(_Total)\\% Processor Performance',
            '\\Processor Information(_Total)\\% Processor Time', '\\Processor Information(_Total)\\Processor Frequency')
GPU_QUERY = 'timestamp,name,pstate,clocks.gr,clocks.mem,power.draw,temperature.gpu,utilization.gpu,memory.used'
OVERLAYS = {'961cc777-2547-4f9d-8174-7d86181b8a7a': 'best power efficiency', '00000000-0000-0000-0000-000000000000': 'balanced',
            'ded574b5-45a0-4f42-8737-46345c09c238': 'best performance'}
MACHINES_FILE = Path.home() / '.x4mp' / 'machines.json'
MACHINE_DEFAULTS = {'host': '', 'root': REMOTE_ROOT, 'lanes': LANES, 'profiles': PROFILES, 'game': '', 'python': '',
                    'shared': False, 'onedrive': 'stop', 'memory_floor_gb': 1.0, 'lock': 'laptop', 'slots': {},
                    'client_config': '', 'size': '', 'gpu_memory_mb': 0, 'vram_limit_gb': 0, 'vram_per_x4_gb': 2.5,
                    'vram_full_gb': 4.5}
# 'client_config': X4 settings every test client there gets (X4LS_CLIENT_CONFIG for clients 1..12, x4ls play and the
# release check): render-only ones (ownsettings.SESSION_CONFIG names those the simulation reads; never one of them), to
# fit more X4 into the PC's video memory. 'size': the window of x4ls play/join/lobby there unless the command names one.
# 'gpu_memory_mb': X4LS_GPU_MEMORY_MB (X4's -gpumemorybudget) for every test client there, in trees whose launcher has
# it. 'vram_limit_gb': a job waits until the video memory in use, with every running X4 counted at least at
# 'vram_per_x4_gb' (an older tree's X4, without the budget, at 'vram_full_gb') and the job's own X4 added, stays within it.
SIZE_COMMANDS = ('play', 'join', 'lobby')
CLIENT_CONFIG_MAX = 12
# x4ls commands that take --game (a machine's game folder is added to them unless the command names one), and those that
# take --lanes (an x4ls job's lanes are added the same way: the slot's, so its X4 are its own by path)
GAME_COMMANDS = ('doctor', 'session', 'play', 'join', 'lobby', 'starts', 'new-session', 'resume', 'snapshot', 'host')
LANES_COMMANDS = ('session', 'play', 'join', 'lobby', 'new-session', 'resume', 'snapshot', 'host')


def log(text):
    print(time.strftime('%H:%M:%S ') + text, flush=True)


STAGING = ROOT / '.local/laptop-runs/staging'


class fresh_folder:
    """A new local folder for the few files one call sends (job.json, a task's XML, a long script, the tree's tar).
    Never cleared: no recursive deletes on this PC or the laptop (the user, 28 Nov); a folder holds a few small files."""

    def __enter__(self):
        path = STAGING / ('%s-%s' % (time.strftime('%Y%m%d-%H%M%S'), secrets.token_hex(3)))
        path.mkdir(parents=True)
        return path

    def __exit__(self, *exc):
        return False


# ---------------------------------------------------------------------------------------------------------------------
# Pure parts (tests/test_laptop_run.py).
def win(*parts):
    """A Windows path of parts joined with backslashes (forward slashes in a part turned)."""
    out = []
    for i, part in enumerate(parts):
        part = str(part).replace('/', '\\')
        out.append(part.rstrip('\\') if i == 0 else part.strip('\\'))
    return '\\'.join(p for p in out if p)


def scp_path(path):
    """A remote Windows path as scp takes it (C:/x4mp/...)."""
    return str(path).replace('\\', '/')


def lanes_views(names):
    """The game views among a lanes folder's subfolders (x4ls names them c1, c2, ...)."""
    return sorted((n for n in names if re.fullmatch(r'c\d+', n)), key=lambda n: int(n[1:]))


def pick_lanes(default, listing, limit=99):
    """The default lanes folder there, or the first of default-2, default-3, ... that holds no game view (x4ls refuses
    lanes that still hold views, e.g. after a stopped job; this tool deletes nothing). listing(path) gives the names of
    the folder's subfolders ([] when it does not exist). Returns (path, [(skipped path, its views)])."""
    skipped = []
    for k in range(1, limit + 1):
        path = default if k == 1 else '%s-%d' % (default, k)
        views = lanes_views(listing(path))
        if not views:
            return path, skipped
        skipped.append((path, views))
    raise SystemExit('every lanes folder there from %s to %s-%d holds game views' % (default, default, limit))


def ps_literal(text):
    """A PowerShell single-quoted string literal."""
    return "'" + str(text).replace("'", "''") + "'"


def encoded(script):
    """powershell -EncodedCommand's argument: the script as base64 of UTF-16LE."""
    return base64.b64encode(script.encode('utf-16-le')).decode('ascii')


def machine_config(name, text=None, laptop_host=None):
    """A test PC's settings: MACHINE_DEFAULTS, for 'laptop' its host ($X4MP_LAPTOP_HOST or ~/.x4mp/laptop_host.txt), then
    the machine's entry of ~/.x4mp/machines.json (text: that file's content, for tests). Another name needs an entry."""
    cfg = dict(MACHINE_DEFAULTS, slots={})
    if name == 'laptop':
        cfg['host'] = _laptop_host() if laptop_host is None else laptop_host
    if text is None:
        try:
            text = MACHINES_FILE.read_text(encoding='utf-8')
        except OSError:
            text = ''
    entries = json.loads(text) if text.strip() else {}
    if name != 'laptop' and name not in entries:
        raise SystemExit('laptop_run: no machine %r in %s (known: %s)' % (name, MACHINES_FILE, ', '.join(['laptop'] + sorted(entries))))
    cfg.update(entries.get(name) or {})
    return cfg


def parse_profiles(value):
    """Profile ids of '45850,45851' or a list."""
    if isinstance(value, str):
        return tuple(int(p) for p in value.split(',') if p.strip())
    return tuple(int(p) for p in value)


def slot_settings(cfg, slots, job=True):
    """(lock folder names, profiles, lanes) of a job on slots of a machine ('a' or 'a,b'). Slots taken together must hold
    profiles that follow each other in the launcher's list (the clients take them in that order); the lanes are the first
    slot's (default C:\\x4ls-lanes-<slot>). No slot: the machine's own lock, profiles and lanes; a machine with slots
    needs --slot for a job (job=False: push, doctor, state, stop take none: ([], (), None))."""
    names = [s.strip() for s in (slots or '').split(',') if s.strip()]
    if not names:
        if cfg.get('slots'):
            if not job:
                return [], (), None
            raise SystemExit('this machine has slots: name one or more with --slot (%s)' % ', '.join(sorted(cfg['slots'])))
        return [cfg['lock']], parse_profiles(cfg['profiles']), cfg['lanes']
    unknown = [n for n in names if n not in (cfg.get('slots') or {})]
    if unknown:
        raise SystemExit('no slot %s on this machine (slots: %s)' % (', '.join(unknown), ', '.join(sorted(cfg.get('slots') or {})) or 'none'))
    profiles = ()
    for n in names:
        profiles += parse_profiles(cfg['slots'][n]['profiles'])
    for a, b in zip(profiles, profiles[1:]):
        if profile_index(b) != profile_index(a) + 1:
            raise ValueError('slots %s: profiles %s do not follow each other in the launcher list %s' % (names, profiles, ALL_PROFILES))
    lanes = cfg['slots'][names[0]].get('lanes') or 'C:\\x4ls-lanes-%s' % names[0]
    return names, profiles, lanes


def with_game(argv, game, lanes=None):
    """An x4ls command line with --game added (a GAME_COMMANDS command that names none, when the machine has a game) and
    --lanes (a LANES_COMMANDS command that names none, when lanes are given)."""
    argv = list(argv)
    for option, value, commands in (('--game', game, GAME_COMMANDS), ('--lanes', lanes, LANES_COMMANDS)):
        if value and argv and argv[0] in commands and option not in argv:
            at = argv.index('--') if '--' in argv else len(argv)      # before the relay's own arguments
            argv[at:at] = [option, value]
    return argv


def profile_index(profile, order=None):
    """X4LS_FIRST_PROFILE (the launcher's index) of a disposable profile id."""
    order = order or ALL_PROFILES
    if profile not in order:
        raise ValueError('%s is no disposable launcher profile (%s)' % (profile, ', '.join(map(str, order))))
    return order.index(profile)


def first_profile_for(profiles, solo=None, order=None):
    """X4LS_FIRST_PROFILE so that client 1 (or client `solo` of a --solo run) takes profiles[0], and a pair takes
    profiles[0] and the next id of the launcher's list, which must be profiles[1]. order: the launcher list of the tree
    that runs (the driver's recheck, tree_first_profile); default this runner's."""
    order = order or ALL_PROFILES
    index = profile_index(profiles[0], order)
    if solo:
        return (index - (solo - 1)) % len(order)
    if any(order[(index + i) % len(order)] != p for i, p in enumerate(profiles)):
        raise ValueError('profiles %s do not follow each other in the launcher list %s' % (profiles, order))
    return index


def join_slot(extra):
    """The session slot of an `x4ls join ... --slot K` command line (its client K), else None."""
    argv = list(extra or [])
    if not argv or argv[0] != 'join' or '--slot' not in argv:
        return None
    at = argv.index('--slot')
    try:
        slot = int(argv[at + 1])
    except (IndexError, ValueError):
        return None
    return slot if slot >= 1 else None


def job_profiles(profiles, slot):
    """The profiles a job's X4 take: all of them, or for a joiner's client `slot` its one profile, the job's profile `slot`
    or its last one past them (a slot-2 joiner beside its host on one slot: the slot's second; a slot-3 joiner alone on
    another slot: that slot's last)."""
    return (profiles[min(slot, len(profiles)) - 1],) if slot else tuple(profiles)


def tree_profile_list(text):
    """The launcher's ALL_PROFILES in the text of a tree's src/lockstep/launcher/profile.py; None when it has none."""
    found = TREE_PROFILES.search(text or '')
    return tuple(int(x) for x in re.findall(r'\d+', found.group(1))) if found else None


def tree_first_profile(profiles, solo, text):
    """The driver's recheck, in the pushed tree: X4LS_FIRST_PROFILE against that tree's own launcher list. A tree whose
    launcher lacks one of the job's profiles (an older tree on a slot of a longer list) is refused: its launcher would
    clamp the index and take another slot's profiles; one with a shorter list wraps a --solo run over its own length."""
    order = tree_profile_list(text)
    if not order:
        raise SystemExit("the tree's launcher has no ALL_PROFILES (src/lockstep/launcher/profile.py)")
    missing = [p for p in profiles if p not in order]
    if missing:
        raise SystemExit("this tree's launcher has no profile %s (its list: %s): this slot needs a tree with the longer "
                         'list (merge contrib/ferrite-testpc)' % (', '.join(map(str, missing)), ', '.join(map(str, order))))
    return first_profile_for(profiles, solo, order), len(order)


PROBE = 'ui/native_gate_probe.lua'
PROBE_TABLE = re.compile(r"local disposable=\{([^}]*)\}")


def probe_profiles(overlay, profiles):
    """The driver, before a job whose overlay is a pushed copy there: the gate's probe in a session overlay lists the
    disposable profiles it runs in (an overlay built before 45859..45862 refuses them: 'native gate outside test
    profile'). Missing ids of the job's profiles are added to that copy's list and its manifest sum renewed (the
    launcher's verify_overlay compares every file with it; no client compares it with another's). Returns the ids added."""
    overlay = Path(overlay)
    probe, manifest_path = overlay / PROBE, overlay / 'x4lane-manifest.json'
    if not probe.is_file() or not manifest_path.is_file():
        return []
    text = probe.read_bytes().decode('utf-8')
    table = PROBE_TABLE.search(text)
    if not table:
        return []
    listed = re.findall(r"\['(\d+)'\]=true", table.group(1))
    added = [str(p) for p in profiles if str(p) not in listed]
    if not added:
        return []
    body = table.group(1) + ''.join(",['%s']=true" % p for p in added)
    data = text[:table.start(1)] + body + text[table.end(1):]
    probe.write_bytes(data.encode('utf-8'))
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    key = next((k for k in manifest if k.replace('\\', '/') == PROBE), PROBE)
    manifest[key] = hashlib.sha256(probe.read_bytes()).hexdigest()
    manifest_path.write_text(json.dumps(manifest, indent=2), encoding='utf-8')
    return added


def session_config_keys(root=None):
    """ownsettings.SESSION_CONFIG of this checkout (the X4 settings the simulation reads); empty for a checkout that has
    no such file or list. ownsettings takes modules from beside it (`from . import shop`), so it is loaded as part of a
    package that is only its folder, without the launcher's own __init__. Any other fault is raised: with an empty
    list a setting that puts one client out of step would be let through (0.29.5.4: it was)."""
    import importlib.util
    import types
    folder = Path(root or Path(__file__).resolve().parents[2]) / 'src' / 'lockstep' / 'launcher'
    if not (folder / 'ownsettings.py').is_file():
        return frozenset()
    package = types.ModuleType('x4mp_launcher_keys')
    package.__path__ = [str(folder)]
    name = package.__name__ + '.ownsettings'
    spec = importlib.util.spec_from_file_location(name, folder / 'ownsettings.py')
    module = importlib.util.module_from_spec(spec)
    sys.modules[package.__name__] = package
    try:
        spec.loader.exec_module(module)
    finally:
        for loaded in [k for k in sys.modules if k.partition('.')[0] == package.__name__]:
            del sys.modules[loaded]
    return frozenset(getattr(module, 'SESSION_CONFIG', ())) | frozenset(getattr(module, 'FORCED', ()))


def client_config_env(cfg, env, keys=None):
    """env with X4LS_CLIENT_CONFIG giving clients 1..CLIENT_CONFIG_MAX the machine's client_config and X4LS_GPU_MEMORY_MB
    its gpu_memory_mb, each unless the job names its own. A setting the simulation reads (keys: ownsettings.SESSION_CONFIG) is refused: one client with another value
    would desync (or change what X4 runs, as nosound does)."""
    env = dict(env or {})
    if cfg.get('gpu_memory_mb') and 'X4LS_GPU_MEMORY_MB' not in env:
        env['X4LS_GPU_MEMORY_MB'] = str(int(cfg['gpu_memory_mb']))
    settings = (cfg.get('client_config') or '').strip().strip(',')
    if not settings or 'X4LS_CLIENT_CONFIG' in env:
        return env
    names = [pair.partition('=')[0].strip() for pair in settings.split(',')]
    banned = sorted(set(names) & set(session_config_keys() if keys is None else keys))
    if banned:
        raise SystemExit("the machine's client_config sets %s, which the simulation reads (ownsettings.SESSION_CONFIG)"
                         % ', '.join(banned))
    return dict(env, X4LS_CLIENT_CONFIG=';'.join('%d:%s' % (k, settings) for k in range(1, CLIENT_CONFIG_MAX + 1)))


def vram_need(facts, clients, limit_gb, per_x4_gb, job_per_x4_gb):
    """Why a job of `clients` X4 must wait for video memory there, or None: what is in use, with each running X4 counted
    at least at per_x4_gb (one still loading has not reached its share yet), plus job_per_x4_gb for each X4 the job
    starts, must stay within limit_gb. No counters (facts without vram_gb): no wait."""
    used = facts.get('vram_gb')
    if used is None:
        return None
    per_pid = facts.get('vram_pid') or {}
    running = [str(x.get('pid')) for x in facts.get('x4') or []]
    x4_now = sum(float(per_pid.get(pid) or 0) for pid in running)
    x4_counted = sum(max(float(per_pid.get(pid) or 0), per_x4_gb) for pid in running)
    projected = used - x4_now + x4_counted + clients * job_per_x4_gb
    if projected <= limit_gb:
        return None
    return ('video memory: %.1f GB in use (%d X4 counted at %.1f GB or more), %d more X4 at %.1f GB would make %.1f GB, '
            'above %.1f GB' % (used, len(running), per_x4_gb, clients, job_per_x4_gb, projected, limit_gb))


LAUNCHER_HOOK = r'''"""laptop_run's driver (sitecustomize on the job's PYTHONPATH): an X4 beside with any launcher profile id
(45800..45899, ownsettings.ours) is a launcher client for this job's x4ls, whatever the pushed tree's own list holds. An
older tree's other_clients() counts only its own ALL_PROFILES: 3 Dec, X4 on 45863/45864 (slots added later) stopped
every older tree's play with "X4 is running; close it first". Loaded by every Python the job starts; changes nothing
else (an X4 without -personalfolderid, a person's own game, still stops the start)."""
import importlib.machinery
import re
import subprocess
import sys

TARGET = 'lockstep.launcher.session'


def ours(text):
    return str(text).isdigit() and 45800 <= int(text) <= 45899


def commands():
    """{pid: command line} of every running X4."""
    out = subprocess.run(['powershell', '-NoProfile', '-Command',
                          "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object { '{0}|{1}' -f $_.ProcessId, $_.CommandLine }"],
                         capture_output=True, text=True, timeout=120, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0)).stdout
    found = {}
    for line in out.splitlines():
        pid, _, command = line.partition('|')
        if pid.strip().isdigit():
            found[int(pid)] = command
    return found


def widen(module):
    original = getattr(module, 'other_clients', None)
    if original is None or getattr(original, 'x4mp_widened', False):
        return

    def other_clients(*args, **kwargs):
        found = original(*args, **kwargs)
        if all(client for _, client in found):
            return found
        lines = commands()
        widened = []
        for pid, client in found:
            match = re.search(r'-personalfolderid\s+(\d+)', lines.get(pid, ''))
            widened.append((pid, bool(client or (match and ours(match.group(1))))))
        return widened

    other_clients.x4mp_widened = True
    module.other_clients = other_clients


class Finder:
    @classmethod
    def find_spec(cls, name, path=None, target=None):
        if name != TARGET:
            return None
        spec = importlib.machinery.PathFinder.find_spec(name, path, target)
        if spec is None or spec.loader is None or not hasattr(spec.loader, 'exec_module'):
            return spec
        run = spec.loader.exec_module

        def exec_module(module):
            run(module)
            widen(module)

        spec.loader.exec_module = exec_module
        return spec


if TARGET in sys.modules:
    widen(sys.modules[TARGET])
if not any(getattr(f, '__name__', '') == 'Finder' and getattr(f, '__module__', '') == __name__ for f in sys.meta_path):
    sys.meta_path.insert(0, Finder)
'''


def install_launcher_hook(folder, load=True):
    """The driver: LAUNCHER_HOOK as folder/sitecustomize.py, on PYTHONPATH for every Python the job starts (x4ls, the
    release check's x4ls) and, with load, loaded into the driver itself (the release check runs in it). Returns the
    folder."""
    import importlib.util
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'sitecustomize.py').write_text(LAUNCHER_HOOK, encoding='utf-8')
    os.environ['PYTHONPATH'] = os.pathsep.join(x for x in (str(folder), os.environ.get('PYTHONPATH')) if x)
    if not load:
        return folder
    spec = importlib.util.spec_from_file_location('x4mp_launcher_hook', folder / 'sitecustomize.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return folder


def beside_env(cfg, env):
    """env with X4LS_BESIDE=1 on a shared machine: x4ls play refuses other X4 on the PC unless its first profile index is
    above 0 or it is told they are another session's (slot pc2-a, index 0, failed whenever another slot ran); the slot
    locks keep every job's profiles apart."""
    env = dict(env or {})
    if cfg.get('shared'):
        env.setdefault('X4LS_BESIDE', '1')
    return env


def with_size(argv, size):
    """argv with --size SIZE for x4ls play/join/lobby when the command names none (a machine's 'size')."""
    argv = list(argv)
    if size and argv and argv[0] in SIZE_COMMANDS and '--size' not in argv:
        at = argv.index('--') if '--' in argv else len(argv)
        argv[at:at] = ['--size', size]
    return argv


def task_xml(command, arguments, user, description, hours=6, priority=4):
    """A one-off scheduled task in the user's desktop session: interactive token (it runs only while the user is logged
    on, in that session), a time trigger in the past (never fires by itself: schtasks /Run starts it), priority 4 (a
    normal process), no stop on battery, a time limit."""
    def x(text):
        return str(text).replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;').replace('"', '&quot;')
    return ('<?xml version="1.0" encoding="UTF-16"?>\n'
            '<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">\n'
            '  <RegistrationInfo><Description>%s</Description></RegistrationInfo>\n'
            '  <Triggers><TimeTrigger><StartBoundary>2020-01-01T00:00:00</StartBoundary><Enabled>true</Enabled></TimeTrigger></Triggers>\n'
            '  <Principals><Principal id="Author"><UserId>%s</UserId><LogonType>InteractiveToken</LogonType>'
            '<RunLevel>LeastPrivilege</RunLevel></Principal></Principals>\n'
            '  <Settings>\n'
            '    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\n'
            '    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\n'
            '    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\n'
            '    <AllowHardTerminate>true</AllowHardTerminate>\n'
            '    <StartWhenAvailable>false</StartWhenAvailable>\n'
            '    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\n'
            '    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>\n'
            '    <AllowStartOnDemand>true</AllowStartOnDemand>\n'
            '    <Enabled>true</Enabled>\n'
            '    <Hidden>false</Hidden>\n'
            '    <RunOnlyIfIdle>false</RunOnlyIfIdle>\n'
            '    <WakeToRun>false</WakeToRun>\n'
            '    <ExecutionTimeLimit>PT%dH</ExecutionTimeLimit>\n'
            '    <Priority>%d</Priority>\n'
            '  </Settings>\n'
            '  <Actions Context="Author"><Exec><Command>%s</Command><Arguments>%s</Arguments></Exec></Actions>\n'
            '</Task>\n') % (x(description), x(user), hours, priority, x(command), x(arguments))


def cmd_arg(text):
    """One argument of a Windows command line (CommandLineToArgvW rules: quotes where needed, backslashes before a
    quote doubled)."""
    text = str(text)
    if text and not re.search(r'[\s"]', text):
        return text
    out, slashes = '"', 0
    for ch in text:
        if ch == '\\':
            slashes += 1
            continue
        if ch == '"':
            out += '\\' * (slashes * 2 + 1) + '"'
        else:
            out += '\\' * slashes + ch
        slashes = 0
    return out + '\\' * (slashes * 2) + '"'


def driver_command(python, tool, job_dir, title):
    """(command, arguments) of the task: cmd starts the driver minimized in a console of its own (its children, the
    launcher's powershell and taskkill, share that console instead of each opening a window) and returns."""
    inner = ' '.join(cmd_arg(a) for a in (python, '-u', tool, 'remote', '--job', job_dir))
    return 'C:\\Windows\\System32\\cmd.exe', '/c start %s /min %s' % (cmd_arg(title), inner)


def pick_save(names):
    """The save of a save folder: its one *.xml.gz (a folder with several must name it)."""
    saves = sorted(n for n in names if n.endswith('.xml.gz') and '/' not in n.replace('\\', '/'))
    if len(saves) != 1:
        raise SystemExit('the save folder holds %s: name the save with --save-file' % (', '.join(saves) or 'no *.xml.gz'))
    return saves[0]


def perf_argv(base, dll, save_file, minutes, first_profile, lanes, display, solo=None, tag='', keep_logs=False, size=None,
              session='session.json', recipe='overlay', extra=()):
    """release_check.py perf's arguments for a pushed release line (base: <root>\\<name>)."""
    argv = ['perf', '--candidate', dll, '--save', win(base, 'save', save_file)]
    if session:
        argv += ['--session', win(base, 'save', session)]
    if recipe:
        argv += ['--recipe', win(base, 'save', recipe)]
    argv += ['--minutes', ('%g' % minutes), '--repeat', '1', '--first-profile', str(first_profile), '--lanes', lanes,
             '--display', str(display)]
    if size:
        argv += ['--size', size]
    if solo:
        argv += ['--solo', str(solo)]
    if tag:
        argv.append('--tag=' + tag)          # a tag may start with '-' (argparse would take it for an option)
    if keep_logs:
        argv.append('--keep-logs')
    return argv + list(extra)


def play_argv(overlay, snapshot, lanes, display, solo=None, clients=None, size='960x540', extra=()):
    """x4ls play's arguments (unattended: closes when the session is over, never takes the focus)."""
    argv = ['play', '--overlay', overlay, '--snapshot', snapshot, '--close-when-over', '--never-focus', '--size', size,
            '--lanes', lanes]
    if display:
        argv += ['--display', str(display)]
    argv += ['--solo', str(solo)] if solo else ['--clients', str(clients or 2)]
    return argv + list(extra)


SMALL_MB = 8
# Variables of X4 itself that x4ls --env may set besides X4LS_*: the journal replay's switch (X4 inherits the launcher's environment).
X4_ENV = ('X4LAN_REPLAY_INPUTS',)


def env_items(items):
    """{key: value} of x4ls --env KEY=VALUE items: X4LS_* or one of X4_ENV, anything else refused."""
    env = {}
    for item in items:
        key, sep, value = item.partition('=')
        if not sep or not (key.startswith('X4LS_') or key in X4_ENV):
            raise SystemExit('--env takes X4LS_NAME=VALUE or %s, not %r' % (' or '.join(k + '=...' for k in sorted(X4_ENV)), item))
        env[key] = value
    return env


def file_listing(text):
    """{relative path with forward slashes: bytes} of 'LENGTH|RELATIVE PATH' lines."""
    out = {}
    for line in text.splitlines():
        size, sep, rel = line.strip().partition('|')
        if sep and size.isdigit() and rel:
            out[rel.replace('\\', '/')] = int(size)
    return out


def small_files(files, limit_mb):
    """The files of a listing up to limit_mb each, in order."""
    return [rel for rel, size in sorted(files.items()) if size <= limit_mb * 2 ** 20]


RUN_DIR = re.compile(r'([A-Za-z]:\\[^\s"\']*?\\\.local\\runs\\\d{8}-\d{6}(?:-[A-Za-z0-9_.]+)?)')    # x4ls join: <time>-join<k>


CLIENT_PROFILE = re.compile(r'client (\d+): pid \d+, profile (\d+)\b')    # x4ls play: 'client 2: pid 12544, profile 45851, view ...'


def client_profiles(text):
    """[(k, profile)] of a job's clients as its output names them, in client order; none named: the X4 never started."""
    found = {}
    for m in CLIENT_PROFILE.finditer(text or ''):
        found.setdefault(int(m.group(1)), int(m.group(2)))
    return sorted(found.items())


def rescue_script(job_dir, runs, clients, docs=None):
    """PowerShell there, after a job stopped from here (its X4 and its session's python gone): each client's log from its
    disposable profile into the job's run folder, the newest under `runs` made since `job_dir` was, as the session's own
    end does (profile.collect: x4ls-c<k>.log as client<k>\\engine-output.log, the crash note, the census records). The
    stopped python never got there, and the next job on the same profiles writes over them (4 Dec: an empbomb run over its
    15 minutes lost its three clients' logs). Copies only. Its lines (the run folder first) go to the job's out.log too,
    so the fetch after it takes that run. `docs`: the profiles' folder (default the X4 one of the Documents there)."""
    where = ps_literal(docs) if docs else "(Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'Egosoft\\X4')"
    pairs = ', '.join("'%d:%d'" % (k, p) for k, p in clients)
    return ('$job = %s; $runs = %s; $docs = %s; $out = @()\n'
            '$t0 = (Get-Item -LiteralPath $job).CreationTime\n'
            '$run = $null\n'
            'if (Test-Path -LiteralPath $runs) { $run = Get-ChildItem -LiteralPath $runs -Directory | '
            'Where-Object { $_.CreationTime -ge $t0 } | Sort-Object CreationTime | Select-Object -Last 1 }\n'
            'if (-not $run) { $out += "rescue: no run folder made since the job started" } else {\n'
            '  $out += "rescue: run " + $run.FullName\n'
            '  foreach ($c in @(%s)) {\n'
            "    $k, $prof = $c.Split(':'); $p = Join-Path $docs $prof; $d = Join-Path $run.FullName ('client' + $k); $got = @()\n"
            '    New-Item -ItemType Directory -Force -Path $d | Out-Null\n'
            "    $log = Join-Path $p ('x4ls-c' + $k + '.log')\n"
            '    try { if (Test-Path -LiteralPath $log) { Copy-Item -LiteralPath $log -Destination (Join-Path $d "engine-output.log") -Force; '
            '$got += "engine-output.log " + (Get-Item -LiteralPath $log).Length + " bytes" } } catch { $got += "the log failed: " + $_.Exception.Message }\n'
            '    foreach ($f in @(Get-ChildItem -LiteralPath $p -File -ErrorAction SilentlyContinue | '
            'Where-Object { $_.Name -eq "x4lan-crash.txt" -or $_.Name -like "x4lan-census-*.txt" })) {\n'
            '      try { Copy-Item -LiteralPath $f.FullName -Destination (Join-Path $d $f.Name) -Force; $got += $f.Name } catch { $got += $f.Name + " failed" } }\n'
            '    $out += "rescue: client" + $k + " (profile " + $prof + "): " + $(if ($got) { $got -join ", " } else { "nothing there" })\n'
            '  }\n'
            '}\n'
            'try { Add-Content -LiteralPath (Join-Path $job "out.log") -Value $out } catch { }\n'
            '$out' % (ps_literal(job_dir), ps_literal(runs), where, pairs))


def run_dirs(text):
    """The run folders a job's output names (release_check: 'run C:\\...\\.local\\runs\\<time> (490 s)'), in order, once."""
    out = []
    for m in RUN_DIR.finditer(text):
        if m.group(1) not in out:
            out.append(m.group(1))
    return out


def primary_display(monitors):
    """The number Windows gives the primary monitor (its device name \\\\.\\DISPLAY<n>), 0 when unknown."""
    for m in monitors or []:
        if m.get('primary'):
            found = re.search(r'DISPLAY(\d+)$', m.get('device') or '')
            return int(found.group(1)) if found else 0
    return 0


def foreign_x4(processes, mine, shared=False):
    """The X4 processes whose command line names none of `mine` (this job's lanes or tree): a person's game or another
    agent's run. On a shared machine (one job per slot) an X4 under an x4ls-lanes folder is another slot's job: not
    foreign."""
    marks = [str(m).replace('/', '\\').lower() for m in mine]
    out = []
    for p in processes or []:
        cmd = (p.get('cmd') or '').replace('/', '\\').lower()
        if marks_match(cmd, marks) or (shared and '\\x4ls-lanes' in cmd):
            continue
        out.append(p)
    return out


def tree_busy(drivers, base):
    """The running job drivers there that run from this pushed tree (<root>\\<name>): x4ls keeps one session record per
    tree (.local\\x4ls\\session.json), so a second session from it at the same time is refused ('a previous session is
    still recorded'). Two slots at once push the commit under two names."""
    mark = str(base).replace('/', '\\').rstrip('\\').lower() + '\\'
    return [d for d in drivers or [] if mark in (d.get('cmd') or '').replace('/', '\\').lower()]


def memory_need(free_gb, clients, per_x4):
    """'' when free_gb covers clients x per_x4, else why not."""
    need = clients * per_x4
    return '' if free_gb >= need else 'free memory %.1f GB, %d X4 need %.0f (--min-free-gb-per-x4 %g)' % (free_gb, clients, need, per_x4)


def overlay_name(guid):
    return OVERLAYS.get((guid or '').lower(), guid or 'unknown')


def numbers(values):
    out = []
    for v in values:
        try:
            out.append(float(v))
        except (TypeError, ValueError):
            pass
    return out


def stats(values):
    vals = numbers(values)
    if not vals:
        return None
    return {'n': len(vals), 'mean': statistics.fmean(vals), 'min': min(vals), 'max': max(vals)}


def counters_summary(text):
    """{counter name: stats} of a typeperf CSV (the first column the time; a counter's name the last part of its path)."""
    rows = list(csv.reader(io.StringIO(text)))
    if not rows:
        return {}
    head = rows[0]
    out = {}
    for i, name in enumerate(head[1:], 1):
        short = name.split('\\')[-1] if '\\' in name else name
        s = stats(r[i].strip() for r in rows[1:] if len(r) > i and r[i].strip())
        if s:
            out[short] = s
    return out


def gpu_summary(text):
    """{field: stats} of nvidia-smi --format=csv,noheader rows of GPU_QUERY (units stripped), plus the GPU's name."""
    fields = GPU_QUERY.split(',')
    cols = {f: [] for f in fields}
    for row in csv.reader(io.StringIO(text)):
        if len(row) != len(fields) or row[0].strip().startswith('timestamp'):
            continue
        for f, v in zip(fields, row):
            cols[f].append(re.sub(r'\s*(MHz|MiB|W|%)$', '', v.strip()))
    out = {f: stats(cols[f]) for f in ('clocks.gr', 'clocks.mem', 'power.draw', 'temperature.gpu', 'utilization.gpu', 'memory.used')}
    out = {k: v for k, v in out.items() if v}
    if cols['name']:
        out['name'] = cols['name'][0]
        states = sorted(set(cols['pstate']))
        out['pstate'] = ','.join(states)
    return out


def memory_summary(lines):
    """From the psutil sampler's rows: the least available memory, how far the page file's use rose over the job, each
    X4's largest working set and private bytes (GB), and whether the power line was ever off."""
    least, peak, plugged, pagefile = None, {}, set(), []
    for line in lines:
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if row.get('avail_gb') is not None:
            least = row['avail_gb'] if least is None else min(least, row['avail_gb'])
        if row.get('pagefile_gb') is not None:
            pagefile.append(row['pagefile_gb'])
        if row.get('plugged') is not None:
            plugged.add(bool(row['plugged']))
        for pid, p in (row.get('x4') or {}).items():
            have = peak.setdefault(pid, {'rss_gb': 0.0, 'private_gb': 0.0})
            have['rss_gb'] = max(have['rss_gb'], p.get('rss_gb') or 0)
            have['private_gb'] = max(have['private_gb'], p.get('private_gb') or 0)
    return {'least_avail_gb': least, 'x4': peak, 'on_battery': (False in plugged) if plugged else None,
            'pagefile_rise_gb': round(max(pagefile) - pagefile[0], 2) if pagefile else None}


def game_rate(pairs):
    """X4's game seconds per wall second: the least-squares slope of (wall time, log stamp) pairs; None with fewer than
    two distinct stamps."""
    pts = [(t, g) for t, g in pairs if g is not None]
    if len({g for _, g in pts}) < 2:
        return None
    mt, mg = statistics.fmean(t for t, _ in pts), statistics.fmean(g for _, g in pts)
    den = sum((t - mt) ** 2 for t, _ in pts)
    return sum((t - mt) * (g - mg) for t, g in pts) / den if den else None


def percentile(values, p):
    vals = sorted(values)
    return vals[min(len(vals) - 1, max(0, int(round(p / 100.0 * (len(vals) - 1)))))] if vals else None


def presentmon_summary(text, start_ms=None, end_ms=None, app='x4.exe'):
    """One application's frames in a PresentMon 2 CSV (--qpc_time_ms --v2_metrics) between two counter times (ms): frames,
    frames per second over the span, FrameTime (the time between presents) mean and percentiles, CPUBusy and GPUBusy
    means, frames displayed. {} without frames."""
    rows = list(csv.DictReader(io.StringIO(text.lstrip(chr(0xfeff)))))     # PresentMon writes a byte order mark
    rows = [r for r in rows if (r.get('Application') or '').lower() == app and numbers([r.get('CPUStartQPCTime')])]
    rows = [r for r in rows if (start_ms is None or float(r['CPUStartQPCTime']) >= start_ms) and
            (end_ms is None or float(r['CPUStartQPCTime']) <= end_ms)]
    if len(rows) < 2:
        return {}
    times = [float(r['CPUStartQPCTime']) for r in rows]
    span = (max(times) - min(times)) / 1000.0
    frame = numbers(r.get('FrameTime') for r in rows)
    return {'frames': len(rows), 'span_s': span, 'fps': (len(rows) - 1) / span if span else None,
            'frametime_ms': {'mean': statistics.fmean(frame), 'p50': percentile(frame, 50), 'p90': percentile(frame, 90),
                             'p99': percentile(frame, 99)} if frame else None,
            'cpubusy_ms': statistics.fmean(numbers(r.get('CPUBusy') for r in rows) or [0]),
            'gpubusy_ms': statistics.fmean(numbers(r.get('GPUBusy') for r in rows) or [0]),
            'displayed': len(numbers(r.get('DisplayedTime') for r in rows)), 'pids': sorted({r.get('ProcessID') for r in rows})}


def relay_window(text, skip=600):
    """(first time, last time, first tick, last tick) of the relay's released permits from tick `skip` (native-inputs.jsonl
    released_at: the relay's time.perf_counter, seconds); None without two."""
    first = last = None
    for m in re.finditer(r'\{"tick":(\d+),"released_at":([\d.]+)', text):
        tick, at = int(m.group(1)), float(m.group(2))
        if tick < skip:
            continue
        first = first or (at, tick)
        last = (at, tick)
    if not first or last[1] <= first[1]:
        return None
    return first[0], last[0], first[1], last[1]


def clock_rates(lines, t0=None, t1=None):
    """{X4 pid: game seconds per wall second} from the sampler's rows (game clock read from X4) between two wall times."""
    pairs = {}
    for line in lines:
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if (t0 is not None and row.get('t', 0) < t0) or (t1 is not None and row.get('t', 0) > t1):
            continue
        for pid, p in (row.get('x4') or {}).items():
            if p.get('game') is not None:
                pairs.setdefault(pid, []).append((row['t'], p['game']))
    return {pid: r for pid, r in ((pid, game_rate(v)) for pid, v in pairs.items()) if r is not None}


def thread_breakdown(lines, t0=None, t1=None):
    """{pid: {'span_s', 'total_s', 'groups': [{'start', 'desc', 'threads', 'cpu_s', 'max_s'}]}} from threads.jsonl rows:
    each thread's processor seconds between the first row at or after t0 and the last at or before t1 of its process
    (a thread born in between counts from 0), grouped by start address and description, the largest first."""
    facts, rows = {}, {}
    for line in lines:
        try:
            row = json.loads(line)
        except ValueError:
            continue
        for tid, f in (row.get('new') or {}).items():
            facts[(row['pid'], tid)] = (f[0] or '?', f[1] or '')
        if (t0 is None or row['t'] >= t0) and (t1 is None or row['t'] <= t1):
            rows.setdefault(row['pid'], []).append(row)
    out = {}
    for pid, rs in rows.items():
        if len(rs) < 2:
            continue
        first, last = rs[0], rs[-1]
        groups, single = {}, []
        for tid, cpu in last['cpu'].items():
            used = cpu - first['cpu'].get(tid, 0.0)
            start, desc = facts.get((pid, tid), ('?', ''))
            single.append({'tid': tid, 'start': start, 'desc': desc, 'cpu_s': used})
            key = (start, re.sub(r'\s*#?\d+$', '', desc))      # 'JobThread #07' with the other JobThreads
            g = groups.setdefault(key, {'start': key[0], 'desc': key[1], 'threads': 0, 'cpu_s': 0.0, 'max_s': 0.0})
            g['threads'] += 1
            g['cpu_s'] += used
            g['max_s'] = max(g['max_s'], used)
        span = last['t'] - first['t']
        out[pid] = {'span_s': span, 'total_s': sum(g['cpu_s'] for g in groups.values()),
                    'groups': sorted(groups.values(), key=lambda g: -g['cpu_s']), 'threads': sorted(single, key=lambda t: -t['cpu_s'])}
    return out


def thread_lines(name, breakdown, top=8):
    out = []
    for pid, b in sorted(breakdown.items()):
        span = b['span_s'] or 1
        out.append('%-28s X4 pid %s: %.2f cores over %.0f s; by start address: %s' % (
            name, pid, b['total_s'] / span, span, '; '.join(
                '%s%s x%d %.2f cores (one at most %.2f)' % (g['start'], ' "%s"' % g['desc'] if g['desc'] else '', g['threads'],
                                                          g['cpu_s'] / span, g['max_s'] / span) for g in b['groups'][:top])))
        out.append('%-28s the busiest threads: %s' % ('', '; '.join(
            'tid %s %s%s %.2f cores' % (t['tid'], t['start'], ' "%s"' % t['desc'] if t['desc'] else '', t['cpu_s'] / span)
            for t in b.get('threads', [])[:top])))
    return out


def to_qpc(t, clock):
    """A time.time() value of the laptop on the performance counter in ms (clock: clock_pair() of the same run)."""
    return clock['qpc_ms'] + (t - clock['time']) * 1000.0


def from_qpc(q_ms, clock):
    """A performance counter time (ms) as the laptop's time.time() (clock: clock_pair() of the same run)."""
    return clock['time'] + (q_ms - clock['qpc_ms']) / 1000.0


FIGURES = (('tps', 'ticks/s', '%.1f', 1), ('tick_us', 'per tick ms', '%.1f', 1e-3), ('cpu_us', 'cpu/tick ms', '%.1f', 1e-3),
           ('frames_per_tick', 'frames/tick', '%.2f', 1), ('shown_us', 'shown ms', '%.1f', 1e-3), ('frame_us', 'rframe ms', '%.2f', 1e-3))


def shown_frames(p):
    """A profile with its frames per tick and shown frame time where a release check from before c0421d5f left them out:
    a RENDER_DISPLAY render_frames counter that never rose is the step's own frame only (1 per tick)."""
    if p.get('frames_per_tick') is None and 'RENDER_DISPLAY.render_frames' in (p.get('timing') or {}) \
            and 'RENDER_DISPLAY.render_frames' not in (p.get('rates') or {}):
        p = dict(p, frames_per_tick=1.0, shown_us=(1e6 / p['tps']) if p.get('tps') else None)
    return p


def profile_rows(profile):
    """[(client, {figure: text})] of a release-check-profile.json."""
    out = []
    for k in sorted(profile, key=lambda s: int(s)):
        p = shown_frames(profile[k])
        row = {}
        for key, _, form, scale in FIGURES:
            v = p.get(key)
            row[key] = (form % (v * scale)) if isinstance(v, (int, float)) else '-'
        row['ticks'] = '%s..%s' % tuple(p['ticks']) if p.get('ticks') else '-'
        row['other_x4'] = str(p.get('other_x4')) if p.get('other_x4') is not None else '-'
        out.append((int(k), row))
    return out


def profile_table(name, profile):
    lines = []
    for k, row in profile_rows(profile):
        lines.append('%-28s client %d: %s, ticks %s, other X4 %s' % (name, k, ', '.join('%s %s' % (label, row[key]) for key, label, _, _ in FIGURES),
                                                                   row['ticks'], row['other_x4']))
    return lines


class Lock:
    """C:/x4ls-locks/laptop on this PC (or a slot's folder, C:/x4ls-locks/<slot>): one user of the laptop (the slot) at a
    time (mkdir + owner.txt, removed after). A lock whose owner.txt starts with this runner's name is its own (taken by
    hand or by an outer run): used, and left in place."""

    def __init__(self, name, what, root=LOCKS, poll=30, say=log, folder='laptop'):
        self.name, self.what, self.dir, self.poll, self.say = name, what, Path(root) / folder, poll, say
        self.took = False

    def owner(self):
        try:
            return (self.dir / 'owner.txt').read_text(encoding='utf-8', errors='replace').strip()
        except OSError:
            return None

    def try_take(self):
        try:
            self.dir.mkdir(parents=False)
        except FileExistsError:
            owner = self.owner() or ''
            # Taken by hand (or by an outer run) under this name: ours. Taken by another job of this runner (its owner.txt names
            # the job's process): not ours, it waits (7 Dec: two jobs of one checkout shared big-b, and the first one's end
            # removed the lock under the second one's X4).
            mine = owner.startswith(self.name + ' ') or owner == self.name
            job = ' [laptop_run pid ' in owner
            return mine and (not job or owner.endswith('[laptop_run pid %d]' % os.getpid())), owner
        (self.dir / 'owner.txt').write_text('%s (%s) %s [laptop_run pid %d]\n' % (self.name, self.what, time.strftime('%Y-%m-%d %H:%M:%S'),
                                                                                  os.getpid()), encoding='utf-8')
        self.took = True
        return True, ''

    def acquire(self, deadline=None):
        said = None
        while True:
            ok, owner = self.try_take()
            if ok:
                self.say('lock %s: %s' % (self.dir, 'taken' if self.took else 'already ours'))
                return self
            if owner != said:
                self.say('lock %s held by: %s (waiting)' % (self.dir, owner))
                said = owner
            if deadline and time.time() > deadline:
                raise TimeoutError('%s is held: %s' % (self.dir.name, owner))
            time.sleep(self.poll)

    def release(self):
        if not self.took:
            return
        try:
            (self.dir / 'owner.txt').unlink()
        except OSError:
            pass
        try:
            self.dir.rmdir()
        except OSError:
            pass
        self.took = False

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *exc):
        self.release()
        return False


# ---------------------------------------------------------------------------------------------------------------------
# ssh and scp.
class Remote:
    def __init__(self, host=HOST, root=REMOTE_ROOT):
        if not host:
            raise SystemExit('laptop_run: no laptop host: set X4MP_LAPTOP_HOST=user@host or write it into '
                             '~/.x4mp/laptop_host.txt')
        self.host, self.root = host, root

    def ssh(self, command, timeout=600, check=True):
        p = run_ssh(['ssh', *SSH_OPTS, self.host, command], timeout)
        out = p.stdout.decode('utf-8', 'replace')
        if check and p.returncode:
            raise RuntimeError('ssh %s: exit %d: %s%s' % (command[:80], p.returncode, out[-800:], p.stderr.decode('utf-8', 'replace')[-800:]))
        return out

    def ps(self, script, timeout=600, check=True):
        """A PowerShell script there; its output. A long script goes as a file (cmd's 8191-character line)."""
        script = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'\n" + script
        if len(encoded(script)) < 7000:
            return self.ssh('powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand ' + encoded(script), timeout, check)
        with fresh_folder() as tmp:
            local = Path(tmp) / ('lr-%s.ps1' % secrets.token_hex(4))
            local.write_text(script, encoding='utf-8-sig')
            remote = win(self.root, local.name)
            self.put(local, remote)
        try:
            return self.ssh('powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File ' + remote, timeout, check)
        finally:
            self.ssh('del /q ' + remote, check=False)

    def ps_json(self, script, timeout=600):
        out = self.ps(script, timeout).strip()
        return json.loads(out[out.find('{'):] if '{' in out else out or 'null')

    def put(self, local, remote, recursive=False):
        # an upload at 80 Mbit/s at most (RULES-FOR-AGENTS.md, 13 Dec 14:27: the owner's game may share this PC's network)
        cmd = ['scp', *SSH_OPTS, '-q', '-l', '80000'] + (['-r'] if recursive else []) + [str(local), '%s:%s' % (self.host, scp_path(remote))]
        p = run_ssh(cmd, 3600)
        if p.returncode:
            raise subprocess.CalledProcessError(p.returncode, cmd, p.stdout, p.stderr)

    def get(self, remote, local, recursive=False):
        Path(local).parent.mkdir(parents=True, exist_ok=True)
        # a fetch at 80 Mbit/s at most too (RULES-FOR-AGENTS.md, 13 Dec 14:45: fetches are limited like uploads)
        cmd = ['scp', *SSH_OPTS, '-q', '-l', '80000'] + (['-r'] if recursive else []) + ['%s:%s' % (self.host, scp_path(remote)), str(local)]
        p = run_ssh(cmd, 3600)
        if p.returncode:
            raise subprocess.CalledProcessError(p.returncode, cmd, p.stdout, p.stderr)

    def mkdir(self, path):
        self.ps('New-Item -ItemType Directory -Force -Path %s | Out-Null' % ps_literal(path))

    def hashes(self, folder):
        """{relative path with forward slashes: sha256} of every file under a remote folder ({} when it is missing)."""
        out = self.ps('$f = %s; if (Test-Path $f) { $n = (Resolve-Path $f).Path.Length + 1; $h = @{}; '
                      'Get-ChildItem -LiteralPath $f -Recurse -File | ForEach-Object { $h[$_.FullName.Substring($n).Replace([char]92, [char]47)] = '
                      '(Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLower() }; $h | ConvertTo-Json -Compress } else { "{}" }'
                      % ps_literal(folder)).strip()
        return json.loads(out or '{}') if out.startswith('{') else {}


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            h.update(block)
    return h.hexdigest()


def local_hashes(folder):
    folder = Path(folder)
    return {p.relative_to(folder).as_posix(): sha256(p) for p in sorted(folder.rglob('*')) if p.is_file()}


def push_plan(local, remote):
    """The relative paths whose remote copy is missing or differs."""
    return [rel for rel, h in sorted(local.items()) if remote.get(rel) != h]


# ---------------------------------------------------------------------------------------------------------------------
# The laptop's state.
FACTS_PS = r'''
$os = Get-CimInstance Win32_OperatingSystem
Add-Type -AssemblyName System.Windows.Forms
$p = [System.Windows.Forms.SystemInformation]::PowerStatus
$o = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes' -ErrorAction SilentlyContinue
$x4 = @(Get-CimInstance Win32_Process -Filter "Name='X4.exe'" | ForEach-Object { @{pid = $_.ProcessId; cmd = $_.CommandLine} })
$od = @(Get-CimInstance Win32_Process -Filter "Name='OneDrive.exe'" | ForEach-Object { @{pid = $_.ProcessId; exe = $_.ExecutablePath} })
$drv = @(Get-CimInstance Win32_Process -Filter "Name='python.exe'" | Where-Object { $_.CommandLine -match 'laptop_run\.py.* remote ' } | ForEach-Object { @{pid = $_.ProcessId; cmd = $_.CommandLine} })
$user = (Get-CimInstance Win32_ComputerSystem).UserName
$vram = $null; $vpid = @{}
try {
  $vram = [math]::Round((((Get-Counter '\GPU Adapter Memory(*)\Dedicated Usage' -ErrorAction Stop).CounterSamples | Measure-Object CookedValue -Sum).Sum) / 1GB, 2)
  $ids = @($x4 | ForEach-Object { [string]$_.pid })
  foreach ($s in (Get-Counter '\GPU Process Memory(*)\Dedicated Usage' -ErrorAction Stop).CounterSamples) {
    if ($s.InstanceName -match '^pid_(\d+)_' -and $ids -contains $matches[1]) { $vpid[$matches[1]] = [math]::Round($vpid[$matches[1]] + $s.CookedValue / 1GB, 3) } }
} catch {}
@{vram_gb = $vram; vram_pid = $vpid; free_gb = [math]::Round($os.FreePhysicalMemory / 1MB, 2); total_gb = [math]::Round($os.TotalVisibleMemorySize / 1MB, 2);
  power_line = "$($p.PowerLineStatus)"; battery_pct = [int]($p.BatteryLifePercent * 100);
  plan = ((powercfg /getactivescheme) | Out-String).Trim(); overlay_ac = "$($o.ActiveOverlayAcPowerScheme)"; overlay_dc = "$($o.ActiveOverlayDcPowerScheme)";
  x4 = $x4; onedrive = $od; drivers = $drv; user = $user; whoami = (whoami)} | ConvertTo-Json -Compress -Depth 4
'''

STATE_PS = r'''
$ErrorActionPreference = 'SilentlyContinue'
"time      " + (Get-Date -Format 'yyyy-MM-dd HH:mm:ss')
$cs = Get-CimInstance Win32_ComputerSystem
"machine   " + $cs.Manufacturer + ' / ' + $cs.Model
Add-Type -AssemblyName System.Windows.Forms
$ps = [System.Windows.Forms.SystemInformation]::PowerStatus
"power     line " + $ps.PowerLineStatus + ", battery " + [int]($ps.BatteryLifePercent * 100) + "%"
"plan      " + ((powercfg /getactivescheme) | Out-String).Trim()
$o = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes'
"mode      AC " + $o.ActiveOverlayAcPowerScheme + ", DC " + $o.ActiveOverlayDcPowerScheme
$os = Get-CimInstance Win32_OperatingSystem
"memory    {0:N1} GB, free {1:N1} GB, commit {2:N1} of {3:N1} GB" -f ($os.TotalVisibleMemorySize/1MB), ($os.FreePhysicalMemory/1MB), (($os.TotalVirtualMemorySize-$os.FreeVirtualMemory)/1MB), ($os.TotalVirtualMemorySize/1MB)
$c = Get-CimInstance Win32_Processor
"cpu       " + $c.Name.Trim() + ", " + $c.NumberOfCores + " cores / " + $c.NumberOfLogicalProcessors + " threads, base " + $c.MaxClockSpeed + " MHz"
$pc = Get-Counter '\Processor Information(_Total)\% Processor Performance', '\Processor Information(_Total)\% Processor Time' -SampleInterval 2 -MaxSamples 1
$perf = ($pc.CounterSamples | Where-Object Path -like '*performance').CookedValue
$busy = ($pc.CounterSamples | Where-Object Path -like '*processor time').CookedValue
"cpu now   {0:N0}% of base = {1:N0} MHz effective, {2:N1}% busy" -f $perf, ($perf * $c.MaxClockSpeed / 100), $busy
$smi = Get-Command nvidia-smi -ErrorAction SilentlyContinue
if ($smi) { "gpu now   " + ((& nvidia-smi --query-gpu=name,driver_version,pstate,clocks.gr,clocks.max.gr,power.draw,temperature.gpu,utilization.gpu --format=csv,noheader) | Out-String).Trim() }
Get-CimInstance Win32_VideoController | ForEach-Object { "adapter   " + $_.Name + $(if ($_.CurrentHorizontalResolution) { " drives the screen " + $_.CurrentHorizontalResolution + "x" + $_.CurrentVerticalResolution + " @" + $_.CurrentRefreshRate + " Hz" } else { "" }) }
$gp = Get-ItemProperty 'HKCU:\Software\Microsoft\DirectX\UserGpuPreferences'
if ($gp) { $gp.PSObject.Properties | Where-Object { $_.Name -match 'X4' } | ForEach-Object { "gpu pref  " + $_.Name + " = " + $_.Value } }
"disk C    {0:N0} GB free" -f ((Get-PSDrive C).Free / 1GB)
foreach ($d in @("$env:LOCALAPPDATA\NVIDIA\DXCache", "$env:LOCALAPPDATA\NVIDIA\GLCache", "$env:LOCALAPPDATA\AMD\VkCache")) {
  if (Test-Path $d) { $fs = Get-ChildItem $d -Recurse -File; "cache     {0}: {1} files, {2:N0} MB, newest {3}" -f $d, $fs.Count, (($fs | Measure-Object Length -Sum).Sum / 1MB), (($fs | Sort-Object LastWriteTime | Select-Object -Last 1).LastWriteTime) } }
$docs = [Environment]::GetFolderPath('MyDocuments')
"documents " + $docs
Get-ChildItem (Join-Path $docs 'Egosoft\X4') -Directory | Where-Object { $_.Name -match '^458[45]\d$' } | ForEach-Object { "profile   " + $_.Name + " last written " + $_.LastWriteTime }
"programs (X4, Steam, OneDrive, Python and the busiest):"
Get-CimInstance Win32_Process | Where-Object { $_.Name -match '^(X4|steam|OneDrive|python|pythonw|ffmpeg|obs64)\.exe$' } | ForEach-Object { "  {0,-16} pid {1,-6} {2,6} MB  {3}" -f $_.Name, $_.ProcessId, [int]($_.WorkingSetSize/1MB), (($_.CommandLine + '') -replace '\s+', ' ').Substring(0, [Math]::Min(110, ($_.CommandLine + '').Length)) }
$a = Get-Process | Select-Object Id, ProcessName, CPU
Start-Sleep -Seconds 3
$b = Get-Process | Select-Object Id, ProcessName, CPU, WorkingSet64
$b | ForEach-Object { $q = $_; $r = $a | Where-Object Id -eq $q.Id; if ($r -and $q.CPU -ne $null) { [pscustomobject]@{N = $q.ProcessName; C = [math]::Round(($q.CPU - $r.CPU) / 3 * 100, 0); M = [int]($q.WorkingSet64 / 1MB)} } } | Sort-Object C -Descending | Select-Object -First 6 | ForEach-Object { "  {0,-30} {1,4}% of a core {2,6} MB" -f $_.N, $_.C, $_.M }
"largest memory:"
$b | Sort-Object WorkingSet64 -Descending | Select-Object -First 6 | ForEach-Object { "  {0,-30} {1,6} MB" -f $_.ProcessName, [int]($_.WorkingSet64 / 1MB) }
'''


def session_probe(args):
    """(On the laptop, in the user's session, by pythonw: no window.) The user's idle time, the monitors, the window in
    front, into a JSON file."""
    import ctypes
    from ctypes import wintypes
    user32, kernel32 = ctypes.windll.user32, ctypes.windll.kernel32

    class LastInput(ctypes.Structure):
        _fields_ = [('size', wintypes.UINT), ('time', wintypes.DWORD)]

    class Info(ctypes.Structure):
        _fields_ = [('size', wintypes.DWORD), ('monitor', wintypes.RECT), ('work', wintypes.RECT), ('flags', wintypes.DWORD),
                    ('device', wintypes.WCHAR * 32)]
    li = LastInput(ctypes.sizeof(LastInput), 0)
    user32.GetLastInputInfo(ctypes.byref(li))
    idle = ((kernel32.GetTickCount() - li.time) & 0xffffffff) / 1000.0
    monitors = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HANDLE, wintypes.HDC, ctypes.POINTER(wintypes.RECT), wintypes.LPARAM)
    def visit(monitor, _dc, _rect, _data):
        info = Info()
        info.size = ctypes.sizeof(Info)
        if user32.GetMonitorInfoW(wintypes.HANDLE(monitor), ctypes.byref(info)):
            r = info.monitor
            monitors.append({'device': info.device, 'rect': [r.left, r.top, r.right, r.bottom], 'primary': bool(info.flags & 1)})
        return True
    user32.EnumDisplayMonitors(None, None, visit, 0)
    title = ctypes.create_unicode_buffer(256)
    user32.GetWindowTextW(user32.GetForegroundWindow(), title, 256)
    Path(args.out).write_text(json.dumps({'idle_s': idle, 'monitors': monitors, 'front': title.value,
                                          'session': os.environ.get('SESSIONNAME')}), encoding='utf-8')
    return 0


# ---------------------------------------------------------------------------------------------------------------------
# The job's X4 muted (the user, 28 Nov: test clients silent). The Windows mixer's session of each X4 under the job's
# folders is muted; X4 itself plays on unchanged (its own sound option would change speech timing, which the gate checks).
MUTE_PS = r'''param([string]$Marks, [int]$Parent)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
namespace X4mpMute {
  [Guid("BCDE0395-E52F-467C-8E3D-C4579291692E"), ComImport] class MMDeviceEnumeratorCo {}
  [Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDeviceEnumerator {
    int EnumAudioEndpoints(int dataFlow, int stateMask, out IMMDeviceCollection devices);
    int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice device);
  }
  [Guid("0BD7A1BE-7A1A-44DB-8397-CC5392387B5E"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDeviceCollection { int GetCount(out int count); int Item(int index, out IMMDevice device); }
  [Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDevice {
    int Activate(ref Guid iid, int clsCtx, IntPtr activationParams, [MarshalAs(UnmanagedType.IUnknown)] out object iface);
  }
  [Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioSessionManager2 {
    int GetAudioSessionControl(IntPtr a, int b, IntPtr c);
    int GetSimpleAudioVolume(IntPtr a, int b, IntPtr c);
    int GetSessionEnumerator(out IAudioSessionEnumerator e);
  }
  [Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioSessionEnumerator { int GetCount(out int count); int GetSession(int i, out IAudioSessionControl2 s); }
  [Guid("bfb7ff88-7239-4fc9-8fa2-07c950be9c6d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IAudioSessionControl2 {
    int GetState(out int s); int GetDisplayName(IntPtr p); int SetDisplayName(IntPtr a, IntPtr b);
    int GetIconPath(IntPtr p); int SetIconPath(IntPtr a, IntPtr b); int GetGroupingParam(IntPtr p);
    int SetGroupingParam(IntPtr a, IntPtr b); int RegisterAudioSessionNotification(IntPtr p);
    int UnregisterAudioSessionNotification(IntPtr p); int GetSessionIdentifier(IntPtr p);
    int GetSessionInstanceIdentifier(IntPtr p); int GetProcessId(out uint pid);
  }
  [Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface ISimpleAudioVolume {
    int SetMasterVolume(float v, IntPtr ctx); int GetMasterVolume(out float v);
    int SetMute(bool m, IntPtr ctx); int GetMute(out bool m);
  }
  public static class Mixer {
    public static int MuteProcesses(uint[] pids) {
      var set = new System.Collections.Generic.HashSet<uint>(pids);
      var en = (IMMDeviceEnumerator)(new MMDeviceEnumeratorCo());
      IMMDeviceCollection devs; en.EnumAudioEndpoints(0, 1, out devs);
      int n; devs.GetCount(out n); int muted = 0;
      for (int d = 0; d < n; d++) {
        IMMDevice dev; devs.Item(d, out dev);
        Guid iid = typeof(IAudioSessionManager2).GUID; object o;
        dev.Activate(ref iid, 23, IntPtr.Zero, out o);
        var mgr = (IAudioSessionManager2)o; IAudioSessionEnumerator se; mgr.GetSessionEnumerator(out se);
        int c; se.GetCount(out c);
        for (int i = 0; i < c; i++) {
          IAudioSessionControl2 s; se.GetSession(i, out s); uint pid; s.GetProcessId(out pid);
          if (!set.Contains(pid)) continue;
          var v = (ISimpleAudioVolume)s; bool m; v.GetMute(out m);
          if (!m) { v.SetMute(true, IntPtr.Zero); muted++; }
        }
      }
      return muted;
    }
  }
}
'@
$folders = @($Marks.Split(';') | Where-Object { $_ } | ForEach-Object { $_.TrimEnd('\') + '\' })
while ($true) {
  if ($Parent -and -not (Get-Process -Id $Parent -ErrorAction SilentlyContinue)) { break }
  try {
    $pids = @(Get-CimInstance Win32_Process -Filter "Name='X4.exe'" | Where-Object {
      $c = (($_.ExecutablePath + ' ' + $_.CommandLine) -replace '/', '\').ToLower(); @($folders | Where-Object { $c.Contains($_) }).Count -gt 0
    } | ForEach-Object { [uint32]$_.ProcessId })
    if ($pids.Count -gt 0) { $m = [X4mpMute.Mixer]::MuteProcesses($pids); if ($m -gt 0) { "$(Get-Date -Format HH:mm:ss) muted $m audio session(s) of $($pids.Count) X4" } }
  } catch { "$(Get-Date -Format HH:mm:ss) error: $($_.Exception.Message)" }
  Start-Sleep -Seconds 3
}
'''


def mute_marks(marks):
    """The mute watcher's -Marks: the job's folders, lowercase with backslashes, by ';'."""
    return ';'.join(str(m).replace('/', '\\').rstrip('\\').lower() for m in marks if m)


def start_mute(job, marks):
    """(There, beside the driver, in the desktop session: the audio sessions are the session's.) The watcher; None when
    the job has no folder to watch."""
    if not mute_marks(marks):
        return None
    (job / 'samples').mkdir(parents=True, exist_ok=True)
    script = job / 'mute.ps1'
    script.write_text(MUTE_PS, encoding='utf-8-sig')
    out = open(job / 'samples' / 'mute.log', 'a', encoding='utf-8')
    return subprocess.Popen(['powershell', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', str(script),
                             '-Marks', mute_marks(marks), '-Parent', str(os.getpid())], stdout=out, stderr=subprocess.STDOUT,
                            creationflags=0x08000000)       # CREATE_NO_WINDOW


# ---------------------------------------------------------------------------------------------------------------------
# The driver of a job on the laptop (`remote`): samplers, then release_check or x4ls, then the done file.
def allow_profiles(rc, profiles):
    """release_check without --locks allows only 45855..45858 (this PC's slots); on the laptop its disposable profiles
    are the held ones."""
    original = rc.play_once

    def play_once(repo, overlay, snapshot, lane, name, first_profile, clients=None, solo=None, log=print, timeout=None,
                  allowed=None, until=None):
        return original(repo, overlay, snapshot, lane, name, first_profile, clients, solo, log, timeout,
                        allowed or set(profiles), until)
    rc.play_once = play_once


def watchdog_due(history, floor_gb, samples=3):
    """True when the last `samples` values of available memory (GB) all lie below the floor, or the last one lies below
    half of it (memory that falls that fast does not wait for the count)."""
    tail = list(history)[-samples:]
    if not floor_gb or not tail:
        return False
    if tail[-1] is not None and tail[-1] < floor_gb / 2:
        return True
    return len(tail) >= samples and all(v is not None and v < floor_gb for v in tail)


def names_folder(text, folder):
    """text (any case, either separator) names folder as a whole path component: the folder followed by a separator, a
    quote, white space or the end. C:\\x4ls-lanes is named by C:\\x4ls-lanes\\c1\\X4.exe and by '--lanes C:\\x4ls-lanes',
    never by C:\\x4ls-lanes-x4-a\\c1\\X4.exe (another run's lanes: 5 Dec, a kill aimed at a bare prefix stops them all)."""
    want = str(folder or '').replace('/', '\\').rstrip('\\').lower()
    text = str(text or '').replace('/', '\\').lower()
    if not want:
        return False
    at = text.find(want)
    while at >= 0:
        end = at + len(want)
        if end == len(text) or text[end] in '\\"\'' or text[end].isspace():
            return True
        at = text.find(want, at + 1)
    return False


def marks_match(cmd, marks):
    """A command line (lowercase, backslashes) names one of the job's marks as a folder: C:\\x4ls-lanes-bench matches
    C:\\x4ls-lanes-bench\\c1\\X4.exe, not C:\\x4ls-lanes-bench-2\\c1\\X4.exe (another job's lanes)."""
    return any(m and names_folder(cmd, m) for m in marks)


def stop_script(marks):
    """The PowerShell that stops a job's processes there: every process whose command line names one of the marks as a
    whole path component (ps_folder_pattern). Before 5 Dec it matched '*mark*', so the lanes C:\\x4ls-lanes-big-a also
    stopped a job on C:\\x4ls-lanes-big-a-2 (the next free lanes of that slot)."""
    return ('$marks = @(%s); Get-CimInstance Win32_Process | Where-Object { $c = $_.CommandLine; $c -and ($marks | Where-Object { $c -match $_ }) } | '
            'ForEach-Object { "stop pid " + $_.ProcessId + " " + $_.Name; Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }'
            % ', '.join(ps_literal(ps_folder_pattern(m)) for m in marks if m))


def ps_folder_pattern(mark):
    """A .NET regular expression for PowerShell's -match: the mark as a whole path component (names_folder's rule). A '*'
    in the mark (the shared machine's jobs folder pattern) stands for any characters of one component."""
    escaped = '[^\\\\"\\s]*'.join(re.escape(part) for part in str(mark).replace('/', '\\').rstrip('\\').split('*'))
    return '(?i)' + escaped + '(?=[\\\\"\'\\s]|$)'


class Samplers:
    """typeperf, nvidia-smi and psutil rows beside a job, and the memory watchdog: its own thread reads available memory
    every guard_every seconds, and with it below floor_gb for three readings in a row (or once below half of it) the job's
    X4 (by the lanes path in their command line) are stopped, so a run never pages the laptop to a halt. (28/29 Nov: the
    watchdog read the 5 s memory rows, three in a row, and a crisis run with 0.81 GB available for about 10 s passed it.)"""

    def __init__(self, folder, every=5, floor_gb=0.0, marks=(), thread_every=20, guard_every=1.0, available=None, killer=None):
        self.folder, self.every, self.floor_gb, self.thread_every = Path(folder), every, floor_gb, thread_every
        self.marks = [str(m).replace('/', '\\').lower() for m in marks if m]
        self.folder.mkdir(parents=True, exist_ok=True)
        self.procs, self.stop_flag, self.thread, self.fired = [], threading.Event(), None, None
        self.guard_every, self.available, self.killer, self.guard_thread = guard_every, available, killer, None

    def start(self):
        flags = getattr(subprocess, 'CREATE_NO_WINDOW', 0)
        try:
            self.procs.append(subprocess.Popen(['typeperf', *COUNTERS, '-si', str(self.every), '-f', 'CSV', '-o',
                                                str(self.folder / 'counters.csv'), '-y'], stdout=subprocess.DEVNULL,
                                               stderr=subprocess.DEVNULL, creationflags=flags))
        except OSError:
            pass
        smi = shutil.which('nvidia-smi')
        if smi:
            self.procs.append(subprocess.Popen([smi, '--query-gpu=' + GPU_QUERY, '--format=csv,noheader', '-l', str(self.every),
                                                '-f', str(self.folder / 'gpu.csv')], stdout=subprocess.DEVNULL,
                                               stderr=subprocess.DEVNULL, creationflags=flags))
        self.thread = threading.Thread(target=self.memory, daemon=True)
        self.thread.start()
        self.start_guard()
        return self

    def start_guard(self):
        if self.floor_gb and self.marks:
            self.guard_thread = threading.Thread(target=self.guard, daemon=True)
            self.guard_thread.start()
        return self

    def guard(self):
        """The watchdog: available memory every guard_every seconds; fires once."""
        available = self.available
        if available is None:
            try:
                import psutil
            except ImportError:
                return
            available = lambda: psutil.virtual_memory().available / 2 ** 30
        history = []
        while not self.stop_flag.is_set() and self.fired is None:
            try:
                history.append(available())
            except Exception:                   # a failed reading counts as none (never as low)
                history.append(None)
            del history[:-8]
            if watchdog_due(history, self.floor_gb):
                self.fired = 'available memory %.2f GB, below %g GB (readings every %g s: %s)' % (
                    history[-1], self.floor_gb, self.guard_every, ', '.join('%.2f' % v for v in history[-3:] if v is not None))
                print(time.strftime('%H:%M:%S ') + "memory watchdog: %s: the job's X4 are stopped" % self.fired, flush=True)
                (self.killer or self.kill_x4)()
                return
            self.stop_flag.wait(self.guard_every)

    def memory(self):
        try:
            import psutil
        except ImportError:
            return
        history, clocks, next_threads, known = [], {}, {}, {}
        with open(self.folder / 'memory.jsonl', 'a', encoding='utf-8') as out, \
                open(self.folder / 'threads.jsonl', 'a', encoding='utf-8') as threads_out:
            while not self.stop_flag.is_set():
                row = {'t': round(time.time(), 1), 'avail_gb': round(psutil.virtual_memory().available / 2 ** 30, 2), 'x4': {}}
                try:
                    row['pagefile_gb'] = round(psutil.swap_memory().used / 2 ** 30, 2)
                except (RuntimeError, OSError):       # it reads a performance counter: the 28 Nov laptop has them off
                    pass
                battery = psutil.sensors_battery() if hasattr(psutil, 'sensors_battery') else None
                if battery is not None:
                    row['plugged'], row['battery_pct'] = battery.power_plugged, battery.percent
                for proc in psutil.process_iter(['pid', 'name']):
                    if (proc.info.get('name') or '').lower() == 'x4.exe':
                        try:
                            m = proc.memory_info()
                            row['x4'][str(proc.pid)] = {'rss_gb': round(m.rss / 2 ** 30, 2), 'private_gb': round(getattr(m, 'private', m.vms) / 2 ** 30, 2),
                                                        'faults': getattr(m, 'num_page_faults', None)}
                        except psutil.Error:
                            continue
                        try:                       # its game clock (read only): how fast game time runs
                            clock = clocks.get(proc.pid) or clocks.setdefault(proc.pid, X4Clock(proc.pid))
                            row['x4'][str(proc.pid)]['game'], row['x4'][str(proc.pid)]['real'] = clock.read()
                        except OSError:
                            clocks.pop(proc.pid, None)
                        if time.time() >= next_threads.get(proc.pid, 0):
                            next_threads[proc.pid] = time.time() + self.thread_every
                            self.thread_row(threads_out, proc, clocks.get(proc.pid), known)
                out.write(json.dumps(row) + '\n')
                out.flush()
                if self.fired:
                    row['watchdog'] = self.fired
                self.stop_flag.wait(self.every)

    def thread_row(self, out, proc, clock, known):
        """Every thread of one X4: its processor seconds so far, and for a thread not seen before its start address (an
        RVA of X4.exe) and description: which of X4's threads do the work (threads.jsonl)."""
        try:
            threads = proc.threads()
        except Exception:                       # psutil.Error: the process ended
            return
        base = clock.base if clock else None
        if base and (proc.pid, 'size') not in known:
            known[(proc.pid, 'size')] = module_size(proc.pid, base)
        size = known.get((proc.pid, 'size')) or 0
        new = {}
        for t in threads:
            if (proc.pid, t.id) not in known:
                known[(proc.pid, t.id)] = True
                new[str(t.id)] = list(thread_facts(t.id, base, size)) if base else [None, '']
        out.write(json.dumps({'t': round(time.time(), 1), 'pid': str(proc.pid), 'cpu': {str(t.id): round(t.user_time + t.system_time, 3)
                                                                                      for t in threads}, 'new': new}) + '\n')
        out.flush()

    def kill_x4(self, psutil=None):
        if psutil is None:
            import psutil
        for proc in psutil.process_iter(['pid', 'name', 'cmdline']):
            try:
                cmd = ' '.join(proc.info.get('cmdline') or []).replace('/', '\\').lower()
                if (proc.info.get('name') or '').lower() == 'x4.exe' and marks_match(cmd, self.marks):
                    proc.kill()
                    print(time.strftime('%H:%M:%S ') + 'memory watchdog: X4 pid %s stopped' % proc.pid, flush=True)
            except psutil.Error:
                pass

    def stop(self):
        self.stop_flag.set()
        for p in self.procs:
            try:
                p.terminate()
                p.wait(20)
            except (OSError, subprocess.TimeoutExpired):
                pass
        if self.thread:
            self.thread.join(20)
        if self.guard_thread:
            self.guard_thread.join(20)


X4_GAME_TIME_RVA, X4_REAL_TIME_RVA = 0x6b60e38, 0x6b60e40   # X4 9.00's TimerBase doubles (core/gate.c GAME_RVA, REAL_RVA)


class X4Clock:
    """X4 9.00's game time and real time, read from another process (ReadProcessMemory; nothing is written): how fast the
    game's clock runs in plain X4, which has no tick record of its own."""

    def __init__(self, pid):
        import ctypes
        from ctypes import wintypes
        self.ctypes = ctypes
        self.k = ctypes.WinDLL('kernel32', use_last_error=True)
        psapi = ctypes.WinDLL('psapi')
        self.k.OpenProcess.restype = wintypes.HANDLE
        self.k.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        self.k.ReadProcessMemory.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
        self.k.CloseHandle.argtypes = [wintypes.HANDLE]
        psapi.EnumProcessModulesEx.argtypes = [wintypes.HANDLE, ctypes.POINTER(ctypes.c_void_p), wintypes.DWORD,
                                               ctypes.POINTER(wintypes.DWORD), wintypes.DWORD]
        self.h = self.k.OpenProcess(0x0400 | 0x0010, False, int(pid))        # PROCESS_QUERY_INFORMATION | PROCESS_VM_READ
        if not self.h:
            raise OSError('OpenProcess %s' % pid)
        mods, need = (ctypes.c_void_p * 1)(), wintypes.DWORD()
        if not psapi.EnumProcessModulesEx(self.h, mods, ctypes.sizeof(mods), ctypes.byref(need), 3) or not mods[0]:
            self.close()
            raise OSError('EnumProcessModulesEx %s' % pid)
        self.base = mods[0]                                                  # the first module: X4.exe

    def word(self, rva):
        value, got = self.ctypes.c_double(), self.ctypes.c_size_t()
        if not self.k.ReadProcessMemory(self.h, self.base + rva, self.ctypes.byref(value), 8, self.ctypes.byref(got)) or got.value != 8:
            raise OSError('ReadProcessMemory')
        return value.value

    def read(self):
        return self.word(X4_GAME_TIME_RVA), self.word(X4_REAL_TIME_RVA)

    def close(self):
        if self.h:
            self.k.CloseHandle(self.h)
            self.h = None


def thread_facts(tid, base, size):
    """(start address as an RVA of X4.exe, or 'other' outside it; the thread's description) of a thread of X4: where its
    work comes from. Read only (OpenThread for query, NtQueryInformationThread 9 = the Win32 start address)."""
    import ctypes
    from ctypes import wintypes
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    nt = ctypes.WinDLL('ntdll')
    k.OpenThread.restype = wintypes.HANDLE
    k.OpenThread.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    k.CloseHandle.argtypes = [wintypes.HANDLE]
    h = k.OpenThread(0x0040 | 0x0800, False, int(tid))     # THREAD_QUERY_INFORMATION | THREAD_QUERY_LIMITED_INFORMATION
    if not h:
        return None, ''
    try:
        start = ctypes.c_void_p()
        nt.NtQueryInformationThread.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, ctypes.c_ulong, ctypes.c_void_p]
        rva = None
        if nt.NtQueryInformationThread(h, 9, ctypes.byref(start), ctypes.sizeof(start), None) == 0 and start.value:
            rva = ('0x%x' % (start.value - base)) if base <= start.value < base + size else 'other'
        desc = ''
        try:
            text = wintypes.LPWSTR()
            k.GetThreadDescription.argtypes = [wintypes.HANDLE, ctypes.POINTER(wintypes.LPWSTR)]
            if k.GetThreadDescription(h, ctypes.byref(text)) >= 0 and text.value:
                desc = text.value
            k.LocalFree.argtypes = [ctypes.c_void_p]
            k.LocalFree(ctypes.cast(text, ctypes.c_void_p))
        except (AttributeError, OSError):
            pass
        return rva, desc
    finally:
        k.CloseHandle(h)


def module_size(pid, base):
    """The size of X4.exe's image in that process (GetModuleInformation); 0 when unknown."""
    import ctypes
    from ctypes import wintypes

    class Info(ctypes.Structure):
        _fields_ = [('base', ctypes.c_void_p), ('size', wintypes.DWORD), ('entry', ctypes.c_void_p)]
    k = ctypes.WinDLL('kernel32', use_last_error=True)
    psapi = ctypes.WinDLL('psapi')
    k.OpenProcess.restype = wintypes.HANDLE
    k.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    k.CloseHandle.argtypes = [wintypes.HANDLE]
    psapi.GetModuleInformation.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, wintypes.DWORD]
    h = k.OpenProcess(0x0400 | 0x0010, False, int(pid))
    if not h:
        return 0
    try:
        info = Info()
        return info.size if psapi.GetModuleInformation(h, ctypes.c_void_p(base), ctypes.byref(info), ctypes.sizeof(info)) else 0
    finally:
        k.CloseHandle(h)


def qpc_ms():
    """The performance counter in milliseconds (PresentMon's --qpc_time_ms clock)."""
    import ctypes
    count, freq = ctypes.c_int64(), ctypes.c_int64()
    ctypes.windll.kernel32.QueryPerformanceCounter(ctypes.byref(count))
    ctypes.windll.kernel32.QueryPerformanceFrequency(ctypes.byref(freq))
    return count.value * 1000.0 / freq.value


def clock_pair():
    """time.time() and the performance counter read together: converts the relay's stamps to PresentMon's clock."""
    a = time.time()
    q = qpc_ms()
    b = time.time()
    return {'time': (a + b) / 2, 'qpc_ms': q}


def first_line(path):
    """The first line of a file ('Logfile started, time ...' of an X4 log: its start to the second), None without one."""
    try:
        with open(path, 'rb') as f:
            line = f.readline().decode('latin-1').strip()
        return line or None
    except OSError:
        return None


class LogTail:
    """New lines of a growing X4 log: the stamp of the last line (X4's game time in seconds: the start menu's scene from
    0, and from 0 again once a save is loaded) and how often it went back (a load)."""

    def __init__(self, path):
        self.path, self.pos, self.stamp, self.text, self.resets = Path(path), 0, None, '', 0

    def read(self):
        try:
            with open(self.path, 'rb') as f:
                f.seek(self.pos)
                data = f.read()
                self.pos = f.tell()
        except OSError:
            return ''
        text = data.decode('latin-1')
        for m in STAMP.finditer(text):
            value = float(m.group(1))
            if self.stamp is not None and value < self.stamp - 1.0:
                self.resets += 1
            self.stamp = value
        self.text += text if len(self.text) < 1 << 20 else ''
        return text


STAMP = re.compile(r'(?m)^\[[^\]\r\n]*\]\s+(\d+(?:\.\d+)?)\s')


def vanilla_main(spec, job):
    """(There.) Plain X4 for comparison: a fresh game view of the installation with the official DLCs only (no extension of
    ours), a fresh disposable profile with the launcher's windowed config and the save in save_009, X4 started as the
    launcher starts a client (the same arguments but no extension; out of power throttling, below normal priority, no
    focus), the save loaded from the start menu by a key or a click sent as window messages (ui_window_input: X4's input
    imports pointed at stubs while it loads, restored before the measurement), then --minutes at rest: X4's game time
    from its log stamps against the wall clock, the process's processor time, PresentMon's frames (PC side). Nothing is
    deleted: the view and the profile stay; both must be new."""
    tree = Path(spec['tree'])
    sys.path[:0] = [str(tree / 'src'), str(tree / 'tools/dev')]
    from lockstep.launcher import game, profile, session, steam
    import station_walk_test
    import ui_window_input
    import psutil
    shots = job / 'shots'
    shots.mkdir(exist_ok=True)
    say = lambda text: print(time.strftime('%H:%M:%S ') + text, flush=True)   # noqa: E731
    install = Path(spec['game']) if spec.get('game') else game.find_install()   # --game, or the machine's (a PC without Steam's X4)
    game.verify_exe(install)
    view, pid_profile = Path(spec['view']), int(spec['profile'])
    if view.exists():
        raise SystemExit('%s exists: a vanilla run takes a new view (nothing is deleted)' % view)
    pdir = profile.profile_dir(pid_profile)
    reuse = pdir.exists()
    if reuse and not spec.get('reuse_profile'):
        raise SystemExit('profile %s exists (%s): a vanilla run takes a profile never used here, or --reuse-profile (its config, '
                         'content and save_009 written over; nothing is deleted)' % (pid_profile, pdir))
    game.create_view(install, view)
    extensions = sorted(p.name for p in (view / 'extensions').iterdir())
    say('view %s of %s: extensions %s' % (view, install, ', '.join(extensions)))
    if any(not e.startswith('ego_dlc_') for e in extensions):
        raise SystemExit('the view has extensions besides the official DLCs: %s' % extensions)
    if spec.get('extension'):      # a control: plain X4 with one test script of ours (MD only), still no probe and no gate
        source = Path(spec['extension'])
        files = sorted(str(p.relative_to(source)).replace(chr(92), '/') for p in source.rglob('*') if p.is_file())
        if 'content.xml' not in files or any(f != 'content.xml' and not (f.startswith('md/') and f.endswith('.xml')) for f in files):
            raise SystemExit('--extension takes content.xml and md/*.xml only (no ui, no native code): %s' % files)
        shutil.copytree(source, view / 'extensions' / source.name)
        extensions.append(source.name)
        say('test extension %s in the view: %s' % (source.name, ', '.join(files)))
    width, height = (int(v) for v in spec.get('size', '960x540').split('x'))
    if reuse:                                          # profile.prepare would wipe it: the same three files written over instead
        profile.refuse_in_use(pid_profile)
        (pdir / 'save').mkdir(exist_ok=True)
        (pdir / 'config.xml').write_text(profile.config_xml(width, height))
        (pdir / 'content.xml').write_text(profile.content_xml(game.dlc_ids(view)))
        shutil.copyfile(spec['snapshot'], pdir / 'save' / profile.SNAPSHOT_SLOT)
        say('profile %s reused: config.xml, content.xml and save/%s written over' % (pid_profile, profile.SNAPSHOT_SLOT))
    else:
        profile.prepare(pid_profile, game.dlc_ids(view), width, height, spec['snapshot'])
    say('profile %s: %s, content.xml %s' % (pid_profile, pdir, (pdir / 'content.xml').read_text(encoding='utf-8').strip()))
    old_first = first_line(pdir / 'vanilla.log')        # a reused profile's log of the last run, until X4 starts its own
    cmd = [str(view / 'X4.exe'), '-personalfolderid', str(pid_profile), '-skipintro', '-noworkshopsync', '-nocputhrottle',
           '-seed:%d' % int(spec.get('seed', 276944566)), '-debug', 'scripts', '-logfile', 'vanilla.log']
    if spec.get('module'):
        cmd += ['-module', spec['module']]
    proc = subprocess.Popen(cmd, cwd=view, env=steam.client_environment(), startupinfo=session.no_activate_startup())
    session.full_speed(proc)
    import release_check
    release_check.below_normal([proc.pid])
    say('X4 pid %d: %s' % (proc.pid, ' '.join(cmd[1:])))
    tail = LogTail(pdir / 'vanilla.log')
    result = {'pid': proc.pid, 'view': str(view), 'profile': pid_profile, 'extensions': extensions, 'command': cmd[1:]}
    x4 = psutil.Process(proc.pid)
    try:
        deadline = time.time() + 300
        while first_line(pdir / 'vanilla.log') in (None, old_first):     # X4 has begun its own log
            if proc.poll() is not None or time.time() > deadline:
                raise SystemExit('X4 wrote no log of its own (exit %s)' % proc.poll())
            time.sleep(0.5)
        hwnd = 0
        if spec.get('module'):   # a new game on that start (X4's -module): no start menu, no load; game time running = begun
            deadline, loaded_at = time.time() + 600, None
            while time.time() < deadline and proc.poll() is None:
                tail.read()
                if (tail.stamp or 0) > 1.0:
                    loaded_at = time.time()
                    break
                time.sleep(2)
        else:
            while 'Entering startmenu' not in tail.text:
                tail.read()
                if proc.poll() is not None or time.time() > deadline:
                    raise SystemExit('X4 did not reach the start menu (exit %s)' % proc.poll())
                time.sleep(1)
            say('start menu')
            time.sleep(float(spec.get('menu_wait_s', 15)))
            station_walk_test.window_shot(proc.pid, shots / 'menu.png')
            hwnd = ui_window_input.mouse(proc.pid).hwnd
            menu_rss = x4.memory_info().rss
            tail.read()
            menu_resets = tail.resets
            loaded_at = None

            def loading():
                """The load has begun: the game time runs, or X4 grew by a gigabyte (the universe being read)."""
                tail.read()
                return tail.resets > menu_resets or x4.memory_info().rss > menu_rss + 2 ** 30

            def do(n, action):
                action = action.strip()
                if action == 'enter':
                    say('load: Enter (%s)' % ui_window_input.act(proc.pid, ('key', 0x0d)))
                elif action.startswith('key:'):
                    say('load: key (%s)' % ui_window_input.act(proc.pid, ('key', int(action[4:], 0))))
                elif action.startswith('click:'):
                    fx, fy = (float(v) for v in action[6:].split(','))
                    say('load: click (%s)' % ui_window_input.act(proc.pid, ('click', fx, fy)))
                time.sleep(3)
                station_walk_test.window_shot(proc.pid, shots / ('load-%d.png' % n))
                wait = time.time() + float(spec.get('load_wait_s', 20))
                while time.time() < wait:
                    if loading():
                        return True
                    time.sleep(1)
                return False
            try:
                begun = False
                actions = [a for a in spec.get('load', 'enter').split(';') if a.strip()]
                for n, action in enumerate(actions):
                    begun = do(n, action)
                    if begun:
                        break
                # more actions from the PC side while X4 waits at the menu: lines appended to job/actions.txt (each followed
                # by a picture load-<n>.png), up to interactive_s seconds
                seen, n, until = 0, len(actions), time.time() + float(spec.get('interactive_s', 0))
                while not begun and time.time() < until and proc.poll() is None:
                    try:
                        lines = (job / 'actions.txt').read_text(encoding='utf-8').splitlines()
                    except OSError:
                        lines = []
                    for action in lines[seen:]:
                        seen += 1
                        begun = do(n, action)
                        n += 1
                        if begun:
                            break
                    time.sleep(2)
                if begun:
                    say('load begun')
                    deadline = time.time() + 900
                    while time.time() < deadline and proc.poll() is None:
                        tail.read()
                        if tail.resets > menu_resets and (tail.stamp or 0) > 1.0:   # game time from 0 again, running: loaded
                            loaded_at = time.time()
                            break
                        time.sleep(2)
            finally:
                ui_window_input.release(proc.pid)              # X4's own input imports back before anything is measured
                say('window input released (window %x)' % hwnd)
        if not loaded_at:
            station_walk_test.window_shot(proc.pid, shots / 'not-loaded.png')
            raise SystemExit('the save did not load (no game time in the log): see shots')
        say('loaded: game time %.1f s' % tail.stamp)
        time.sleep(float(spec.get('settle_s', 60)))
        station_walk_test.window_shot(proc.pid, shots / 'settled.png')
        timer = X4Clock(proc.pid)                          # X4's game time, read from its memory once a second
        pairs, end = [], time.time() + float(spec['minutes']) * 60
        cpu0, clock0 = x4.cpu_times(), clock_pair()
        game0 = timer.read()[0]
        while time.time() < end and proc.poll() is None:
            tail.read()
            pairs.append((time.time(), timer.read()[0]))
            time.sleep(1)
        cpu1, clock1, game1 = x4.cpu_times(), clock_pair(), timer.read()[0]
        timer.close()
        station_walk_test.window_shot(proc.pid, shots / 'end.png')
        mods = sorted({Path(m.path).name.lower() for m in x4.memory_maps() if m.path.lower().endswith('.dll')})
        ours = [m for m in mods if 'x4lan' in m or 'lockstep' in m or 'x4mp' in m]
        result.update({'loaded_at': loaded_at, 'window': {'t0': clock0['time'], 't1': clock1['time'], 'qpc0': clock0['qpc_ms'],
                                                          'qpc1': clock1['qpc_ms']},
                       'game0': game0, 'game1': game1, 'game_rate': game_rate(pairs), 'cpu_s': (cpu1.user + cpu1.system) - (cpu0.user + cpu0.system),
                       'modules_of_ours': ours, 'x4lan_rows': tail.text.count('[X4LAN]'), 'stamp_pairs': len(pairs)})
        say('measured %.0f s: game time %.1f -> %.1f (rate %s), processor %.1f s, modules of ours: %s' % (
            clock1['time'] - clock0['time'], game0 or 0, game1 or 0, result['game_rate'], result['cpu_s'], ours or 'none'))
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait(60)
        (job / 'vanilla.json').write_text(json.dumps(result, indent=1), encoding='utf-8')
        try:
            shutil.copyfile(pdir / 'vanilla.log', job / 'vanilla.log')
        except OSError:
            pass
    return 0


def remote_main(args):
    job = Path(args.job)
    spec = json.loads((job / 'job.json').read_text(encoding='utf-8'))
    out = open(job / 'out.log', 'a', encoding='utf-8', buffering=1)
    sys.stdout = sys.stderr = out
    print(time.strftime('%H:%M:%S ') + 'driver: %s in %s, session %s' % (spec['kind'], spec['tree'], os.environ.get('SESSIONNAME')))
    samplers = Samplers(job / 'samples', floor_gb=spec.get('memory_floor_gb') or 0.0, marks=spec.get('marks') or ()).start()
    (job / 'samples' / 'clock.json').write_text(json.dumps(clock_pair()), encoding='utf-8')
    code = 2
    mute = None
    try:
        if not spec.get('sound'):
            mute = start_mute(job, spec.get('marks') or ())
            if mute:
                print('driver: mute watcher pid %d for X4 under %s' % (mute.pid, mute_marks(spec.get('marks') or ())))
        os.chdir(spec['tree'])
        if spec.get('first') is not None:
            text = (Path(spec['tree']) / 'src' / 'lockstep' / 'launcher' / 'profile.py').read_text(encoding='utf-8', errors='replace')
            first, length = tree_first_profile(spec['first'].get('profiles') or spec['profiles'], spec['first'].get('solo'), text)
            if spec['kind'] == 'release_check' and '--first-profile' in spec['argv']:
                spec['argv'][spec['argv'].index('--first-profile') + 1] = str(first)
            else:
                spec.setdefault('env', {})['X4LS_FIRST_PROFILE'] = str(first)
            print("driver: first profile index %d in this tree's launcher list of %d (profiles %s)"
                  % (first, length, ','.join(map(str, spec['profiles']))))
        if spec.get('first') is not None and '--overlay' in spec['argv']:
            overlay = Path(spec['argv'][spec['argv'].index('--overlay') + 1])
            if overlay.resolve().is_relative_to(Path(spec['tree']).resolve().parents[1]):    # a copy this tool pushed
                added = probe_profiles(overlay, spec['profiles'])
                if added:
                    print("driver: the overlay's gate probe now also lists profile %s (%s)" % (', '.join(added), overlay / PROBE))
        if spec.get('env', {}).get('X4LS_GPU_MEMORY_MB'):
            launcher = (Path(spec['tree']) / 'src' / 'lockstep' / 'launcher' / 'session.py').read_text(encoding='utf-8', errors='replace')
            print('driver: X4LS_GPU_MEMORY_MB %s%s' % (spec['env']['X4LS_GPU_MEMORY_MB'], '' if 'X4LS_GPU_MEMORY_MB' in launcher else
                  " (this tree's launcher does not pass it on: its X4 take the card's whole budget; merge contrib/ferrite-testpc)"))
        if spec.get('env', {}).get('X4LS_CLIENT_CONFIG'):
            print('driver: X4LS_CLIENT_CONFIG %s' % spec['env']['X4LS_CLIENT_CONFIG'].split(';')[0].partition(':')[2])
        os.environ.update(spec.get('env') or {})
        if spec['kind'] in ('x4ls', 'release_check'):
            print('driver: launcher hook %s (an X4 beside on any launcher profile is a launcher client)'
                  % install_launcher_hook(job / 'pyhook'))
        if spec['kind'] == 'release_check':
            sys.path.insert(0, str(Path(spec['tree']) / 'tools/dev'))
            import release_check as rc
            allow_profiles(rc, spec['profiles'])
            if spec.get('plan') == 'still':        # perf with no flight: every ship at rest as continued (plain X4's situation)
                rc.perf_plan = lambda end, start=300, cycle=1800: []
                print('driver: the perf plan is empty (--plan still): the ships stay at rest')
            code = rc.main(spec['argv'])
        elif spec['kind'] == 'vanilla':
            code = vanilla_main(spec, job)
        else:
            code = subprocess.run([sys.executable, str(Path(spec['tree']) / 'tools/x4ls.py'), *spec['argv']], cwd=spec['tree'],
                                  stdout=out, stderr=subprocess.STDOUT).returncode
    except SystemExit as stop:
        code = stop.code if isinstance(stop.code, int) else 2
        print('driver: exit %s' % stop.code)
    except BaseException:
        import traceback
        traceback.print_exc()
    finally:
        samplers.stop()
        if mute is not None:
            mute.terminate()
        print(time.strftime('%H:%M:%S ') + 'driver: done, exit %s' % code)
        (job / 'done').write_text(json.dumps({'code': code, 'ended': time.strftime('%Y-%m-%d %H:%M:%S')}), encoding='utf-8')
    return code


# ---------------------------------------------------------------------------------------------------------------------
# This PC's side.
class Laptop:
    def __init__(self, args):
        self.args = args
        self.r = Remote(args.host, args.root)
        self.base = win(args.root, args.name) if getattr(args, 'name', None) else None
        self.python = args.remote_python or win(args.root, VENV, 'Scripts', 'python.exe')

    # -- the release line
    def push(self):
        a = self.args
        self.r.mkdir(self.base)
        if a.commit:
            self.push_tree(a.commit)
        if a.dll:
            self.push_dir_files({Path(a.dll).name: Path(a.dll)}, win(self.base, 'dll'))
        if a.save:
            files = {p.relative_to(a.save).as_posix(): p for p in sorted(Path(a.save).rglob('*')) if p.is_file()}
            self.push_dir_files(files, win(self.base, 'save'))
        self.ensure_python()
        return 0

    def push_tree(self, commit):
        full = subprocess.run(['git', '-C', str(self.args.git), 'rev-parse', commit + '^{commit}'], capture_output=True, text=True,
                              check=True).stdout.strip()
        repo = win(self.base, 'repo')
        have = self.r.ps('$m = %s; if (Test-Path $m) { Get-Content -Raw $m } elseif (Test-Path %s) { "OTHER" } else { "" }' % (
            ps_literal(win(repo, MARKER)), ps_literal(repo))).strip()
        if have == full:
            log('tree %s: there already (%s)' % (full[:12], repo))
            return
        if have:                          # never replaced (no recursive deletes): push it under a fresh --name
            raise SystemExit('%s holds %s, not %s: push this commit under a fresh --name' % (repo, have[:12] or 'another tree', full[:12]))
        with fresh_folder() as tmp:
            tar = Path(tmp) / 'tree.tar'
            subprocess.run(['git', '-C', str(self.args.git), 'archive', '--format=tar', '-o', str(tar), full], check=True)
            log('tree %s: %d MB to %s' % (full[:12], tar.stat().st_size >> 20, repo))
            self.r.put(tar, win(self.base, 'tree.tar'))
            tar.unlink()                  # the one file this call wrote (34 MB); the folder stays
        self.r.ps('$r = %s; New-Item -ItemType Directory -Path $r | Out-Null; '
                  '& tar.exe -xf %s -C $r; if ($LASTEXITCODE) { throw "tar $LASTEXITCODE" }; Set-Content -LiteralPath %s -Value %s -NoNewline; '
                  'Remove-Item -LiteralPath %s' % (ps_literal(repo), ps_literal(win(self.base, 'tree.tar')), ps_literal(win(repo, MARKER)),
                                                   ps_literal(full), ps_literal(win(self.base, 'tree.tar'))), timeout=1800)
        log('tree %s: unpacked' % full[:12])

    def push_dir_files(self, files, remote_dir):
        local = {rel: sha256(p) for rel, p in files.items()}
        there = self.r.hashes(remote_dir)
        todo = push_plan(local, there)
        for rel in todo:
            target = win(remote_dir, rel)
            self.r.mkdir(target.rsplit('\\', 1)[0])
            self.r.put(files[rel], target)
        after = self.r.hashes(remote_dir)
        bad = [rel for rel in local if after.get(rel) != local[rel]]
        if bad:
            raise SystemExit('%s: copies differ after the push: %s' % (remote_dir, ', '.join(bad)))
        log('%s: %d files, %d pushed, sha256 equal (%s)' % (remote_dir, len(local), len(todo),
                                                          ', '.join('%s %s' % (rel, h[:8]) for rel, h in sorted(local.items()))))

    def ensure_python(self):
        venv = win(self.args.root, VENV)
        base = self.args.cfg.get('python') or 'python'      # a machine's own interpreter where `python` is the Store's alias
        # 'Continue': a native command's stderr (the failed import) is no terminating error then (Windows PowerShell 5.1)
        out = self.r.ps('$ErrorActionPreference = "Continue"; $v = %s; '
                        'if (-not (Test-Path (Join-Path $v "Scripts\\python.exe"))) { & %s -m venv $v; if ($LASTEXITCODE) { throw "venv" } }; '
                        '$py = Join-Path $v "Scripts\\python.exe"; & $py -c "import psutil" 2>$null; '
                        'if ($LASTEXITCODE) { & $py -m pip install --disable-pip-version-check -q psutil 2>&1 | Out-String }; '
                        '& $py -c "import sys, psutil; print(sys.version.split()[0], psutil.__version__)"' % (ps_literal(venv), ps_literal(base)),
                        timeout=900, check=False)
        log('python there (%s): %s' % (venv, out.strip().splitlines()[-1] if out.strip() else 'no answer'))

    # -- state
    def facts(self):
        return self.r.ps_json(FACTS_PS, timeout=120)

    def probe(self):
        """The user's session: idle time, monitors (a pythonw task: no window)."""
        job = 'probe-%s' % time.strftime('%Y%m%d-%H%M%S')
        folder = win(self.args.root, 'laptop-run-probe')
        out_file = win(folder, job + '.json')
        self.r.mkdir(folder)
        self.put_tool(win(folder, 'laptop_run.py'))
        pyw = self.python[:-len('python.exe')] + 'pythonw.exe'
        args = ' '.join(cmd_arg(a) for a in (win(folder, 'laptop_run.py'), 'session-probe', '--out', out_file))
        try:
            self.run_task(TASK_PREFIX + job, pyw, args, 'laptop_run session probe')
            for _ in range(30):
                text = self.r.ps('$f = %s; if (Test-Path $f) { Get-Content -Raw $f; Remove-Item $f }' % ps_literal(out_file), check=False).strip()
                if text.startswith('{'):
                    return json.loads(text)
                time.sleep(2)
        finally:
            self.delete_task(TASK_PREFIX + job)
        return None

    def state(self):
        print(self.r.ps(STATE_PS, timeout=180).rstrip())
        facts = self.facts()
        print('mode      AC = %s, DC = %s' % (overlay_name(facts.get('overlay_ac')), overlay_name(facts.get('overlay_dc'))))
        probe = self.probe()
        if probe:
            print('user      idle %.0f s, window in front: %r, monitors: %s' % (probe['idle_s'], probe['front'], '; '.join(
                '%s %s%s' % (m['device'], 'x'.join(str(v) for v in (m['rect'][2] - m['rect'][0], m['rect'][3] - m['rect'][1])),
                             ' primary' if m['primary'] else '') for m in probe['monitors'])))
        else:
            print('user      no session probe (nobody logged on there?)')
        return 0

    # -- tasks
    def run_task(self, name, command, arguments, description, hours=6):
        user = self.facts_user()
        with fresh_folder() as tmp:
            xml = Path(tmp) / (name + '.xml')
            xml.write_text(task_xml(command, arguments, user, description, hours), encoding='utf-16')
            remote = win(self.args.root, name + '.xml')
            self.r.put(xml, remote)
        try:
            self.r.ssh('schtasks /Create /XML %s /TN %s /F' % (remote, name))
        finally:
            self.r.ssh('del /q %s' % remote, check=False)
        self.r.ssh('schtasks /Run /TN %s' % name)

    def delete_task(self, name):
        self.r.ssh('schtasks /Delete /TN %s /F' % name, check=False)

    def facts_user(self):
        if not getattr(self, '_user', None):
            self._user = self.r.ssh('whoami').strip()
        return self._user

    def subfolders(self, path):
        """The names of a folder's subfolders there ([] when it does not exist)."""
        out = self.r.ps('if (Test-Path -LiteralPath %s) { Get-ChildItem -LiteralPath %s -Directory -Name }' % (
            ps_literal(path), ps_literal(path)), check=False)
        return [line.strip() for line in (out or '').splitlines() if line.strip()]

    def free_lanes(self, default):
        """The default lanes there, or a fresh one beside it when it still holds game views (printed)."""
        path, skipped = pick_lanes(default, self.subfolders)
        for old, views in skipped:
            log('lanes there: %s holds game views (%s), not used' % (old, ', '.join(views)))
        if skipped:
            log('lanes there: %s' % path)
        return path

    def put_tool(self, remote):
        self.r.put(Path(__file__), remote)

    # -- jobs
    def preflight(self, clients):
        a = self.args
        facts = self.facts()
        mine = [a.lanes, self.base]
        foreign = foreign_x4([{'pid': x.get('pid'), 'cmd': x.get('cmd')} for x in facts.get('x4') or []], mine,
                             shared=bool(a.cfg.get('shared')))
        why = []
        if foreign:
            why.append('X4 there that is not this job\'s: %s' % ', '.join('pid %s %s' % (p['pid'], (p['cmd'] or '')[:80]) for p in foreign))
        need = memory_need(facts.get('free_gb') or 0, clients, a.min_free_gb_per_x4)
        if need:
            why.append(need)
        if a.cfg.get('vram_limit_gb'):
            need = vram_need(facts, clients, a.cfg['vram_limit_gb'], a.cfg.get('vram_per_x4_gb') or 0,
                             getattr(self, 'vram_job_gb', None) or a.cfg.get('vram_per_x4_gb') or 0)
            if need:
                why.append(need)
        if (LOCKS / 'USER-PLAYING.txt').exists():
            probe = self.probe()
            if probe is None or probe['idle_s'] < a.idle_s:
                why.append('USER-PLAYING.txt and the laptop\'s user was active %s s ago' % ('?' if probe is None else '%.0f' % probe['idle_s']))
        return facts, why

    def wait_ready(self, clients):
        deadline = time.time() + self.args.wait_min * 60
        said = None
        while True:
            facts, why = self.preflight(clients)
            if not why:
                return facts
            if time.time() > deadline:
                raise SystemExit('the laptop is not ready: %s' % '; '.join(why))
            if why != said:
                log('waiting: %s' % '; '.join(why))
                said = why
            time.sleep(60)

    def presentmon_start(self, job_dir, seconds):
        """PresentMon (--presentmon: the official console build, GameTechDev/PresentMon) over ssh for every X4.exe of the
        job: the ssh session there is elevated (ETW needs it), the job's task is not. Its CSV goes to samples."""
        pm = self.args.presentmon
        command = ('%s --process_name X4.exe --output_file %s --qpc_time_ms --v2_metrics --no_console_stats --session_name '
                   'x4mp_laptoprun --stop_existing_session --timed %d --terminate_after_timed' % (
                       cmd_arg(pm), cmd_arg(win(job_dir, 'samples', 'presentmon.csv')), int(seconds)))
        self.r.mkdir(win(job_dir, 'samples'))
        proc = subprocess.Popen(['ssh', *SSH_OPTS, self.r.host, command], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        log('PresentMon there: %s' % pm)
        return proc

    def presentmon_stop(self, proc):
        if proc is None:
            return
        self.r.ssh('%s --terminate_existing_session --session_name x4mp_laptoprun' % cmd_arg(self.args.presentmon), check=False)
        try:
            proc.wait(60)
        except subprocess.TimeoutExpired:
            proc.kill()

    def job(self, kind, argv, clients, label, env=None, extra=None):
        a = self.args
        stamp = time.strftime('%Y%m%d-%H%M%S')
        slots = '-'.join(a.locks) if a.cfg.get('slots') else ''
        name = '%s-%s%s%s' % (label, stamp, '-' + slots if slots else '', a.tag or '')
        job_dir = win(self.base, 'jobs', name)
        local = Path(a.out or ROOT / '.local/laptop-runs') / a.name / name
        what = a.lock_what or '%s %s on %s, lanes %s, profiles %s' % (label, a.name, 'the laptop' if a.machine == 'laptop' else
                                                                       'machine ' + a.machine, a.lanes, ','.join(map(str, a.profiles)))
        locks = []
        try:
            for folder in a.locks:            # in slot order (their profiles in a row), so two runs never wait on each other
                locks.append(Lock(a.lock_name, what, folder=folder).acquire())
        except BaseException:
            for lock in reversed(locks):
                lock.release()
            raise
        task = TASK_PREFIX + name
        onedrive = []
        started, pm, shaken = False, None, False
        try:
            # OneDrive first: its memory then counts as free in the check (it is started again after the job)
            onedrive = self.facts().get('onedrive') or [] if a.onedrive == 'stop' else []
            if onedrive:
                self.r.ps('Stop-Process -Id %s -Force' % ','.join(str(p['pid']) for p in onedrive), check=False)
                log('OneDrive stopped for the run (pid %s)' % ','.join(str(p['pid']) for p in onedrive))
                time.sleep(5)
            if a.cfg.get('vram_limit_gb'):
                capped = a.cfg.get('gpu_memory_mb') and not getattr(a, 'full_render', False) and self.r.ps(
                    "if (Select-String -LiteralPath %s -Pattern 'X4LS_GPU_MEMORY_MB' -Quiet) { 'yes' }"
                    % ps_literal(win(self.base, 'repo', 'src', 'lockstep', 'launcher', 'session.py')), check=False).strip() == 'yes'
                self.vram_job_gb = a.cfg.get('vram_per_x4_gb') if capped else a.cfg.get('vram_full_gb')
            busy = tree_busy(self.facts().get('drivers'), self.base)
            if busy:
                raise SystemExit('the tree %s runs another job there (driver pid %s): x4ls keeps one session per tree; push the '
                                 'commit under another --name for a second slot' % (self.base, ', '.join(str(d['pid']) for d in busy)))
            facts = self.wait_ready(clients)
            log('laptop: power %s, battery %s%%, mode AC %s / DC %s, free %.1f of %.1f GB, plan %s' % (
                facts.get('power_line'), facts.get('battery_pct'), overlay_name(facts.get('overlay_ac')), overlay_name(facts.get('overlay_dc')),
                facts.get('free_gb') or 0, facts.get('total_gb') or 0, (facts.get('plan') or '').split('(')[-1].rstrip(')')))
            self.r.mkdir(job_dir)
            tool = win(self.base, 'laptop_run.py')
            self.put_tool(tool)
            if getattr(a, 'head_shake', None):
                env = dict(env or {}, X4LS_HEAD_SHAKE=a.head_shake)
                shaken = True                 # from here on the finally restores the key (the marker is written first)
                self.head_shake_on()
            from rigenv import quiet   # tools/dev here (the driver there is this file alone: the job's env carries it)
            spec = {'kind': kind, 'tree': win(self.base, 'repo'), 'argv': argv, 'profiles': list(a.profiles),
                    'env': quiet(dict(env or {})),
                    'memory_floor_gb': a.memory_floor_gb, 'marks': [a.lanes] + list((extra or {}).get('marks', [])),
                    'sound': bool(getattr(a, 'sound', False))}
            spec.update({k: v for k, v in (extra or {}).items() if k != 'marks'})
            with fresh_folder() as tmp:
                (Path(tmp) / 'job.json').write_text(json.dumps(spec, indent=1), encoding='utf-8')
                self.r.put(Path(tmp) / 'job.json', win(job_dir, 'job.json'))
            command, arguments = driver_command(self.python, tool, job_dir, 'laptop_run ' + name)
            log('job %s: %s %s' % (name, kind, ' '.join(argv) or json.dumps(extra or {})))
            if a.presentmon:
                pm = self.presentmon_start(job_dir, a.timeout_min * 60)
            self.run_task(task, command, arguments, 'laptop_run %s (%s)' % (name, a.lock_name), hours=max(1, int(a.timeout_min / 60) + 1))
            started = True
            self.job_text = ''
            try:
                code = self.wait(job_dir, a.timeout_min * 60)
            finally:
                self.presentmon_stop(pm)
            started = False                   # the job is over there: a failed fetch stops nothing
            local.mkdir(parents=True, exist_ok=True)
            self.fetch(job_dir, local)
            log('job %s: exit %s; fetched to %s' % (name, code, local))
            for line in summary_lines([local]):
                print(line)
            return code if isinstance(code, int) else 2
        except BaseException:
            if started:
                log('stopping the job\'s processes there (by its tree and lanes path)')
                self.stop(job_dir)
                try:                          # the job folder and the run the rescue named (its small files)
                    local.mkdir(parents=True, exist_ok=True)
                    self.fetch(job_dir, local)
                    log('job %s: stopped; fetched to %s' % (name, local))
                except Exception as e:
                    log('job %s: the fetch after the stop failed: %s' % (name, e))
            raise
        finally:
            self.delete_task(task)
            if shaken:
                self.head_shake_off()
            if onedrive and a.onedrive == 'stop':
                exe = onedrive[0].get('exe') or 'C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe'
                try:
                    self.run_task(TASK_PREFIX + 'onedrive-' + stamp, exe, '/background', 'laptop_run: OneDrive back after a run')
                    time.sleep(5)
                    log('OneDrive started again')
                finally:
                    self.delete_task(TASK_PREFIX + 'onedrive-' + stamp)
            for lock in reversed(locks):
                lock.release()

    def wait(self, job_dir, limit):
        started, seen = time.time(), 0
        while True:
            text = self.r.ps('$d = %s; $o = Join-Path $d "out.log"; if (Test-Path $o) { Get-Content -LiteralPath $o | Select-Object -Skip %d }; '
                             'if (Test-Path (Join-Path $d "done")) { "@@DONE " + (Get-Content -Raw (Join-Path $d "done")) }' % (ps_literal(job_dir), seen),
                             timeout=120, check=False)
            done = None
            for line in text.splitlines():
                if line.startswith('@@DONE '):
                    done = json.loads(line[7:])
                    continue
                print('  | ' + line, flush=True)
                self.job_text = getattr(self, 'job_text', '') + line + '\n'   # the clients' profiles (rescue_logs)
                seen += 1
            if done is not None:
                return done.get('code')
            if time.time() - started > limit:
                raise TimeoutError('the job is over its time (%d min)' % (limit // 60))
            time.sleep(self.args.poll_s)      # each look is a powershell there: rarely, beside a measured run

    def fetch(self, job_dir, local, max_mb=None):
        """The job folder and each run folder its output names: a whole run up to --fetch-max-mb; of a larger one (its raw
        logs stay there) the files up to SMALL_MB each: the profile, the summaries, the census records."""
        max_mb = self.args.fetch_max_mb if max_mb is None else max_mb
        self.r.get(job_dir, local / 'job', recursive=True)
        text = (local / 'job' / 'out.log').read_text(encoding='utf-8', errors='replace') if (local / 'job' / 'out.log').exists() else ''
        for run in run_dirs(text):
            files = file_listing(self.r.ps('$d = %s; $n = (Resolve-Path -LiteralPath $d).Path.Length + 1; Get-ChildItem -LiteralPath $d -Recurse '
                                           '-File | ForEach-Object { "{0}|{1}" -f $_.Length, $_.FullName.Substring($n) }' % ps_literal(run),
                                           check=False))
            mb = sum(files.values()) / 2 ** 20
            target = local / run.rsplit('\\', 1)[-1]
            if mb <= max_mb:
                self.r.get(run, target, recursive=True)
                log('run %s: fetched (%d MB)' % (run, mb))
                continue
            small = small_files(files, SMALL_MB)
            for rel in small:
                self.r.get(win(run, rel), target / rel)
            if getattr(self.args, 'fetch_pack', False):
                big = [rel for rel in sorted(files) if rel not in set(small)]
                if self.fetch_packed(run, target, big):
                    log('run %s: %d MB there: its %d small files fetched and its %d large files packed (gzip) there and fetched' % (
                        run, mb, len(small), len(big)))
                    continue
            log('run %s: %d MB there, over --fetch-max-mb %d: its %d files up to %d MB each fetched, the raw logs stay there' % (
                run, mb, max_mb, len(small), SMALL_MB))

    def fetch_packed(self, run, target, rels, cap_mb=100):
        """The large files of a run (the clients' raw logs: text, ~10x smaller packed) packed with tar -z THERE into one
        archive beside the run, the archive fetched (at most cap_mb: the fetch rule of 13 Dec 14:45) and unpacked here;
        the archive there deleted. False when it could not be made or is too large."""
        if not rels:
            return True
        archive = run.rstrip('\\') + '.big.tgz'
        names = ' '.join(ps_literal(r.replace('/', '\\')) for r in rels)
        out = self.r.ps('$a = %s; & tar.exe -czf $a -C %s %s; if ($LASTEXITCODE) { "@@FAIL $LASTEXITCODE" } else { "@@SIZE " + (Get-Item -LiteralPath $a).Length }'
                        % (ps_literal(archive), ps_literal(run), names), timeout=900, check=False)
        size = re.search(r'@@SIZE (\d+)', out or '')
        try:
            if not size or int(size.group(1)) > cap_mb * 2 ** 20:
                log('run %s: packed large files %s: not fetched' % (run, 'too large (%d MB)' % (int(size.group(1)) // 2 ** 20) if size else 'failed'))
                return False
            local = target.parent / (target.name + '.big.tgz')
            self.r.get(archive, local)
            import tarfile
            with tarfile.open(local, 'r:gz') as t:
                t.extractall(target, filter='data')
            local.unlink()
            return True
        finally:
            self.r.ps('Remove-Item -LiteralPath %s -Force -ErrorAction SilentlyContinue' % ps_literal(archive), check=False)

    def rescue_logs(self, job_dir):
        """A stopped job's clients' logs into its run folder, before anything uses their profiles again (rescue_script)."""
        clients = client_profiles(getattr(self, 'job_text', ''))
        if clients:
            print(self.r.ps(rescue_script(job_dir, win(self.base, 'repo', '.local', 'runs'), clients), check=False).rstrip())

    def head_shake_marker(self):
        return ROOT / '.local' / ('headshake-key-%s.json' % self.args.machine)

    def head_shake_on(self):
        """The FreeTrack client key there (HKCU\\Software\\FreeTrack\\FreeTrackClient, value Path) pointing at the test DLL.
        The second PC only: never this PC or the laptop (a person's own X4 lives there; the key is per Windows user, so
        every X4 that user starts loads the DLL, which stays inert without a shake.cfg beside its X4.exe). The key's
        state before is kept in a local marker FIRST; a marker left by a job that died is kept (it holds the true
        original state) and head_shake_off restores from it."""
        a = self.args
        if a.machine in ('laptop', 'local') or not self.r.host or not a.cfg.get('head_shake'):
            raise SystemExit('--head-shake: only on a test PC whose machines.json entry says "head_shake": true (the second '
                             'PC), not %s' % a.machine)
        if not a.head_shake_dll.is_file():
            raise SystemExit('--head-shake: no test DLL at %s (build: tools/dev/headshake/headshake.c, its header)'
                             % a.head_shake_dll)
        folder = win(self.base, 'headshake')
        self.r.mkdir(folder)
        self.r.put(a.head_shake_dll, win(folder, 'FreeTrackClient64.dll'))
        marker = self.head_shake_marker()
        if not marker.exists():
            before = self.r.ps_json(
                "$k = 'HKCU:\\Software\\FreeTrack\\FreeTrackClient'\n"
                "$root = Test-Path -LiteralPath 'HKCU:\\Software\\FreeTrack'\n"
                "$key = Test-Path -LiteralPath $k\n"
                "$p = if ($key) { (Get-ItemProperty -LiteralPath $k -ErrorAction SilentlyContinue).Path } else { $null }\n"
                "@{root = $root; key = $key; path = $p} | ConvertTo-Json -Compress")
            marker.parent.mkdir(parents=True, exist_ok=True)
            marker.write_text(json.dumps(dict(before, host=self.r.host, set_at=time.strftime('%Y-%m-%d %H:%M:%S'))),
                              encoding='utf-8')
        self.r.ps("$k = 'HKCU:\\Software\\FreeTrack\\FreeTrackClient'\n"
                  "if (-not (Test-Path -LiteralPath $k)) { New-Item -Path $k -Force | Out-Null }\n"
                  "Set-ItemProperty -LiteralPath $k -Name Path -Value %s" % ps_literal(folder))
        log('head shake: FreeTrack key SET there -> %s (clients %s); restored when the job ends' % (folder, a.head_shake))

    def head_shake_off(self):
        """The FreeTrack key there back to the marker's state: the old Path value, or no value / key / FreeTrack root
        when they did not exist before. Then the marker goes. No marker: nothing was changed by this tool."""
        marker = self.head_shake_marker()
        if not marker.exists():
            log('head shake: no marker (%s): the key there was not changed by this tool' % marker)
            return
        before = json.loads(marker.read_text(encoding='utf-8'))
        script = "$k = 'HKCU:\\Software\\FreeTrack\\FreeTrackClient'\n"
        if before.get('path') is not None:
            script += "Set-ItemProperty -LiteralPath $k -Name Path -Value %s\n" % ps_literal(before['path'])
        else:
            script += "if (Test-Path -LiteralPath $k) { Remove-ItemProperty -LiteralPath $k -Name Path -ErrorAction SilentlyContinue }\n"
            if not before.get('key'):
                script += ("if ((Test-Path -LiteralPath $k) -and -not (Get-ChildItem -LiteralPath $k) -and "
                           "-not (Get-Item -LiteralPath $k).Property) { Remove-Item -LiteralPath $k }\n")
            if not before.get('root'):
                script += ("$r = 'HKCU:\\Software\\FreeTrack'\n"
                           "if ((Test-Path -LiteralPath $r) -and -not (Get-ChildItem -LiteralPath $r) -and "
                           "-not (Get-Item -LiteralPath $r).Property) { Remove-Item -LiteralPath $r }\n")
        script += "if (Test-Path -LiteralPath $k) { 'after: ' + (Get-ItemProperty -LiteralPath $k).Path } else { 'after: no key' }"
        out = self.r.ps(script).strip()
        marker.unlink()
        log('head shake: FreeTrack key RESTORED there (%s)' % out.splitlines()[-1] if out else 'head shake: FreeTrack key RESTORED there')

    def stop(self, job_dir=None):
        """This job's processes there (by its tree and lanes path); with the job's folder, its clients' logs rescued
        (rescue_logs) once they are gone; then x4ls clean."""
        marks = [m for m in (self.base, self.args.lanes) if m]
        if self.args.cfg.get('shared'):
            # another slot's job may run from the same tree: only this slot's lanes and its jobs' folders (named by the slot)
            if not self.args.locks:
                raise SystemExit('on a shared machine stop needs --slot')
            marks = [self.args.lanes, win(self.base, 'jobs') + '\\*-' + '-'.join(self.args.locks) + '*']
        print(self.r.ps(stop_script(marks), check=False).rstrip())
        if job_dir:
            self.rescue_logs(job_dir)
        # the stopped session is still recorded in the tree (x4ls refuses the next one there until x4ls clean): clean it,
        # unless another job runs from the same tree
        if not tree_busy(self.facts().get('drivers'), self.base):
            print(self.r.ssh('cd /d %s && %s tools\\x4ls.py clean' % (cmd_arg(win(self.base, 'repo')), cmd_arg(self.python)),
                             check=False).rstrip())


def frame_lines(folder):
    """PresentMon's frames of a fetched job in its measured window: a vanilla job's (vanilla.json), a perf job's (the relay's
    ticks from 600 on, on the performance counter by the driver's clock pair); with the game's pace and processor time."""
    folder, out = Path(folder), []
    samples = folder / 'job' / 'samples'
    text = (samples / 'presentmon.csv').read_text(encoding='utf-8', errors='replace') if (samples / 'presentmon.csv').exists() else ''
    vanilla = folder / 'job' / 'vanilla.json'
    if vanilla.exists():
        v = json.loads(vanilla.read_text(encoding='utf-8'))
        w = v.get('window') or {}
        pm = presentmon_summary(text, w.get('qpc0'), w.get('qpc1')) if text and w else {}
        span = (w.get('t1', 0) - w.get('t0', 0)) or None
        out.append('%-28s game time %.3fx real time (%s -> %s s in %.0f s), processor %.1f ms per wall second%s; ours loaded: %s, '
                   '[X4LAN] rows %s' % ('vanilla', v.get('game_rate') or 0, v.get('game0'), v.get('game1'), span or 0,
                                         1000 * (v.get('cpu_s') or 0) / span if span else 0,
                                         ', %.1f ms per frame' % (1000 * v['cpu_s'] / pm['frames']) if pm and v.get('cpu_s') else '',
                                         v.get('modules_of_ours') or 'none', v.get('x4lan_rows')))
        if pm:
            out.append(presentmon_line('vanilla frames', pm))
        if (samples / 'threads.jsonl').exists() and w:
            out += thread_lines('vanilla threads', thread_breakdown((samples / 'threads.jsonl').read_text(encoding='utf-8').splitlines(),
                                                                    w.get('t0'), w.get('t1')))
        return out
    clock = json.loads((samples / 'clock.json').read_text(encoding='utf-8')) if (samples / 'clock.json').exists() else None
    for inputs in sorted(folder.glob('*/native-inputs.jsonl')):
        window = relay_window(inputs.read_text(encoding='utf-8', errors='replace'))
        if not (text and clock and window):
            continue
        # the relay stamps by time.perf_counter: on Windows the performance counter, PresentMon's clock (ms); the samplers by
        # time.time(), through the driver's clock pair
        q0, q1 = window[0] * 1000.0, window[1] * 1000.0
        t0, t1 = from_qpc(q0, clock), from_qpc(q1, clock)
        pm = presentmon_summary(text, q0, q1)
        rows = (samples / 'memory.jsonl').read_text(encoding='utf-8').splitlines() if (samples / 'memory.jsonl').exists() else []
        rates = clock_rates(rows, t0, t1)
        if pm:
            out.append(presentmon_line('%s frames' % inputs.parent.name, pm) + ', game %.3fx real time (ticks %d..%d)%s' % (
                (window[3] - window[2]) / 30.0 / (window[1] - window[0]), window[2], window[3],
                ''.join('; X4 pid %s game clock %.3fx' % kv for kv in sorted(rates.items()))))
        if (samples / 'threads.jsonl').exists():
            out += thread_lines('%s threads' % inputs.parent.name, thread_breakdown(
                (samples / 'threads.jsonl').read_text(encoding='utf-8').splitlines(), t0, t1))
    return out


def presentmon_line(name, pm):
    ft = pm.get('frametime_ms') or {}
    form = ('%-28s PresentMon: %.1f fps (%d frames in %.0f s), frame time %.1f ms mean, p50 %.1f, p90 %.1f, p99 %.1f, '
            'CPU busy %.1f ms, GPU busy %.1f ms, %d displayed, pid %s')
    return form % (name, pm['fps'] or 0, pm['frames'], pm['span_s'], ft.get('mean', 0), ft.get('p50', 0), ft.get('p90', 0),
                   ft.get('p99', 0), pm['cpubusy_ms'], pm['gpubusy_ms'], pm['displayed'], ','.join(pm['pids']))


def summary_lines(folders):
    """The figures of fetched job folders: each run's release-check-profile.json, the samplers' summaries."""
    out = []
    for folder in folders:
        folder = Path(folder)
        for prof in sorted(folder.glob('*/release-check-profile.json')):
            try:
                out += profile_table(prof.parent.name, json.loads(prof.read_text(encoding='utf-8')))
            except (OSError, ValueError):
                pass
        samples = folder / 'job' / 'samples'
        out += frame_lines(folder)
        if (samples / 'counters.csv').exists():
            c = counters_summary((samples / 'counters.csv').read_text(encoding='utf-8', errors='replace'))
            perf, mhz = c.get('% Processor Performance'), c.get('Processor Frequency')
            parts = []
            if perf and mhz:
                parts.append('processor %.0f%% of base (%.0f MHz effective, %.0f to %.0f)' % (
                    perf['mean'], perf['mean'] * mhz['mean'] / 100, perf['min'] * mhz['mean'] / 100, perf['max'] * mhz['mean'] / 100))
            if c.get('% Processor Time'):
                parts.append('busy %.0f%%' % c['% Processor Time']['mean'])
            if c.get('Available MBytes'):
                parts.append('available memory %.1f GB least' % (c['Available MBytes']['min'] / 1024))
            if c.get('Page Reads/sec'):
                parts.append('hard page reads %.1f/s mean, %.0f max' % (c['Page Reads/sec']['mean'], c['Page Reads/sec']['max']))
            out.append('%-28s %s' % ('samples', ', '.join(parts)))
        if (samples / 'gpu.csv').exists():
            g = gpu_summary((samples / 'gpu.csv').read_text(encoding='utf-8', errors='replace'))
            if g:
                out.append('%-28s %s %s: %s' % ('gpu', g.get('name', '?'), g.get('pstate', ''), ', '.join(
                    '%s %.0f mean (%.0f max)' % (k, v['mean'], v['max']) for k, v in g.items() if isinstance(v, dict))))
        if (samples / 'memory.jsonl').exists():
            m = memory_summary((samples / 'memory.jsonl').read_text(encoding='utf-8').splitlines())
            out.append('%-28s least available %s GB; page file use rose %s GB; X4 %s; on battery: %s' % (
                'memory', m['least_avail_gb'], '-' if m['pagefile_rise_gb'] is None else m['pagefile_rise_gb'],
                '; '.join('pid %s working set %.1f GB, private %.1f GB' % (pid, v['rss_gb'], v['private_gb'])
                          for pid, v in sorted(m['x4'].items())) or 'none seen', m['on_battery']))
    return out


def resolve_machine(args, text=None):
    """The machine's and the slot's settings into the arguments the caller left out (text: machines.json, for tests)."""
    cfg = args.cfg = machine_config(args.machine, text)
    args.locks, profiles, lanes = slot_settings(cfg, getattr(args, 'slot', None), job=hasattr(args, 'profiles'))
    args.host = args.host or cfg['host']
    args.root = args.root or cfg['root']
    args.lanes_default = lanes
    if args.lanes is None:
        args.lanes = lanes
    if hasattr(args, 'profiles'):
        args.profiles = parse_profiles(args.profiles) if args.profiles else profiles
    if getattr(args, 'onedrive', 'x') is None:
        args.onedrive = cfg['onedrive']
    if hasattr(args, 'memory_floor_gb') and args.memory_floor_gb is None:
        args.memory_floor_gb = float(cfg['memory_floor_gb'])
    args.game = getattr(args, 'game', None) or cfg.get('game') or ''
    return args


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest='command', required=True)

    def common(p, name=True):
        p.add_argument('--machine', default='laptop',
                       help="the test PC: 'laptop' (default) or a machine of ~/.x4mp/machines.json (see the head of this file)")
        p.add_argument('--slot', help="a machine's slot(s) for the job (a,b for more clients): its lock C:/x4ls-locks/<slot>, "
                                      'profiles and lanes')
        p.add_argument('--host', help="the ssh target (default the machine's)")
        p.add_argument('--game', help="the X4 folder there (default the machine's 'game'; e.g. another build's copy)")
        p.add_argument('--root', help='the workspace there (default the machine\'s, else %s)' % REMOTE_ROOT)
        p.add_argument('--remote-python', help='the Python there (default <root>\\%s\\Scripts\\python.exe, with psutil)' % VENV)
        p.add_argument('--lanes', help="the game views there (default the slot's, else the machine's, else %s)" % LANES)
        if name:
            p.add_argument('--name', required=True, help='the release line folder there: <root>\\<name>')

    def job_options(p):
        p.add_argument('--profiles', help="disposable profiles there (default the slot's, else the machine's, else %s)"
                                          % ','.join(map(str, PROFILES)))
        p.add_argument('--sound', action='store_true', help="leave the job's X4 audible (default: muted in the Windows mixer there)")
        p.add_argument('--full-render', action='store_true',
                       help="plain test clients' X4 settings (default: the machine's client_config, render settings turned down)")
        p.add_argument('--display', type=int, help='the monitor there (default: the primary one, from the session probe)')
        p.add_argument('--tag', default='', help='a name part of the job (and of a perf run\'s sessions)')
        p.add_argument('--timeout-min', type=float, default=90)
        p.add_argument('--wait-min', type=float, default=120, help='how long a job waits for the laptop to be ready')
        p.add_argument('--min-free-gb-per-x4', type=float, default=12.0, help='free memory a job needs per X4 (default 12)')
        p.add_argument('--idle-s', type=float, default=600, help='while USER-PLAYING.txt exists: the user idle this long')
        p.add_argument('--onedrive', choices=('stop', 'leave'), help="default the machine's (the laptop: stop)")
        p.add_argument('--lock-name', default='X4-Multiplayer-%s' % ROOT.name.split('-')[-1])
        p.add_argument('--lock-what', default='')
        p.add_argument('--out', type=Path, help='local folder of fetched jobs (default .local/laptop-runs)')
        p.add_argument('--fetch-max-mb', type=int, default=400)
        p.add_argument('--head-shake', metavar='K[:AMP[:RATE[:ALT_MM]]],...',
                       help='test only, on a configured second PC: X4LS_HEAD_SHAKE for the named clients and the '
                            'FreeTrack registry key there pointing at the head-shake test DLL for the job\'s time; the key\'s '
                            'previous state is restored when the job ends, also when it dies (see head_shake_on)')
        p.add_argument('--head-shake-dll', type=Path, default=ROOT / '.local/headshake/FreeTrackClient64.dll',
                       help='the built test DLL (tools/dev/headshake/headshake.c; default .local/headshake/)')
        p.add_argument('--fetch-pack', action='store_true', help='a run over --fetch-max-mb: its large files (raw logs) packed '
                       'there with tar -z and fetched as one archive of at most 100 MB (instead of left there)')
        p.add_argument('--poll-s', type=float, default=45, help='how often the job is looked at there (default 45 s)')
        p.add_argument('--presentmon', help='PresentMon 2 console build there (official GameTechDev release): frames of every X4.exe')
        p.add_argument('--memory-floor-gb', type=float,
                       help="the job's X4 are stopped when available memory there stays below this for 3 s (default the "
                            "machine's, the laptop 1; 0: off)")

    p = sub.add_parser('state', help="the laptop's power, clocks, memory, programs and user")
    common(p, name=False)
    p = sub.add_parser('push', help='a tree, a gate DLL and a save into <root>\\<name>')
    common(p)
    p.add_argument('--commit', help='a commit of --git, pushed as a git archive (not a clone)')
    p.add_argument('--git', type=Path, default=ROOT, help='the repository of --commit (default this checkout)')
    p.add_argument('--dll', type=Path)
    p.add_argument('--save', type=Path, help='a folder: the save, its session.json, overlay/play-recipe.json')
    p = sub.add_parser('doctor', help='x4ls doctor in the pushed tree')
    common(p)
    p = sub.add_parser('perf', help='release_check.py perf there, through a scheduled task')
    common(p)
    job_options(p)
    p.add_argument('--solo', type=int, help='one X4 for this slot (default: every client of the session)')
    p.add_argument('--minutes', type=float, default=6)
    p.add_argument('--save-file', help='the save in <name>\\save (default its one *.xml.gz)')
    p.add_argument('--plan', choices=('perf', 'still'), default='perf',
                   help="perf: the release check's flight plan; still: no flight, the ships at rest as continued (to compare with plain "
                        "X4, which has no plan; the overlay builder refuses a second native_gate_ui_replay_script)")
    p.add_argument('--size', help='client window size (release_check default 960x540)')
    p.add_argument('extra', nargs='*', help='more release_check perf arguments (after --)')
    p = sub.add_parser('play', help='x4ls play there, through a scheduled task')
    common(p)
    job_options(p)
    p.add_argument('--solo', type=int)
    p.add_argument('--clients', type=int, default=2)
    p.add_argument('--overlay', required=True, help='the play overlay there')
    p.add_argument('--snapshot', required=True, help='the snapshot there')
    p.add_argument('--size', default='960x540')
    p.add_argument('extra', nargs='*', help='more x4ls play arguments (after --)')
    p = sub.add_parser('x4ls', help='any x4ls command there through a scheduled task, e.g. host for a game across this PC and the '
                                    'laptop (its output, the join code among it, is printed as it comes)')
    common(p)
    job_options(p)
    p.add_argument('--clients', type=int, default=1, help='the X4 it starts there (for the memory check; default 1)')
    p.add_argument('--env', action='append', default=[], metavar='KEY=VALUE',
                   help='an X4LS_* variable for the command there (repeatable), e.g. X4LS_OWN_PROFILE=C:/x4mp/own; also '
                        'X4LAN_REPLAY_INPUTS=1 for a journal replay (docs/LAUNCHER.md): X4 inherits it')
    p.add_argument('extra', nargs='+', help='the x4ls command and its arguments (after --)')
    p = sub.add_parser('vanilla', help='plain X4 there for comparison: no extension of ours, no gate (see vanilla_main)')
    common(p)
    job_options(p)
    p.add_argument('--snapshot', required=True, help='the save there to load (e.g. the session-save.xml.gz a perf run continued)')
    p.add_argument('--env', action='append', default=[], metavar='KEY=VALUE',
                   help='environment of the plain X4 job there (e.g. X4LS_DLC_OFF=ego_dlc_mini_02: the same DLCs as the mod runs)')
    p.add_argument('--profile', type=int, default=45854, help='a disposable profile never used there (default 45854)')
    p.add_argument('--view', help='a new game view there (default C:\\x4ls-lanes-vanilla-<time>\\c1)')
    p.add_argument('--minutes', type=float, default=6)
    p.add_argument('--settle-s', type=float, default=60, help='after the load, before the measurement (default 60)')
    p.add_argument('--load', default='enter', help="the start menu's load: 'enter', 'key:VK', 'click:FX,FY', several by ';'")
    p.add_argument('--interactive-s', type=float, default=0, help="then wait this long for actions appended to the job's actions.txt")
    p.add_argument('--size', default='960x540')
    p.add_argument('--seed', type=int, default=276944566)
    p.add_argument('--reuse-profile', action='store_true', help='a profile used before: its config, content and save_009 written over')
    p.add_argument('--module', help='a new game on this start (X4 -module GAMESTART) in place of loading --snapshot (still required: put in the profile, unused)')
    p.add_argument('--extension', help='a test extension of ours there (a folder with content.xml and md/*.xml only) copied into the new '
                                       'view: plain X4 with one test script, as before no probe and no gate')
    p = sub.add_parser('stop', help="this tool's processes there: by the tree's and the lanes' path in the command line")
    common(p)
    p = sub.add_parser('head-shake-off', help="the FreeTrack registry key there back to its state before a --head-shake job "
                                              "(from the marker such a job leaves while the key is set)")
    common(p)
    p = sub.add_parser('summary', help='the figures of fetched jobs (no ssh)')
    p.add_argument('folders', nargs='+', type=Path)
    p = sub.add_parser('remote', help='(there) the driver of a job')
    p.add_argument('--job', required=True)
    p = sub.add_parser('session-probe', help='(there, in the user session) idle time and monitors')
    p.add_argument('--out', required=True)
    args = parser.parse_args(argv)

    if args.command == 'remote':
        return remote_main(args)
    if args.command == 'session-probe':
        return session_probe(args)
    if args.command == 'summary':
        for line in summary_lines(args.folders):
            print(line)
        return 0
    resolve_machine(args)
    laptop = Laptop(args)
    if args.command == 'state':
        return laptop.state()
    if args.command == 'push':
        return laptop.push()
    if args.command == 'doctor':
        doctor = ' '.join(cmd_arg(x) for x in with_game(['doctor'], args.game))
        print(laptop.r.ssh('cd /d %s && %s tools\\x4ls.py %s' % (win(laptop.base, 'repo'), laptop.python, doctor), timeout=300, check=False).rstrip())
        return 0
    if args.command == 'stop':
        laptop.stop()
        return 0
    if args.command == 'head-shake-off':
        laptop.head_shake_off()
        return 0
    display = args.display
    if display is None:
        probe = laptop.probe()
        display = primary_display(probe['monitors']) if probe else 0
        log('display there: %s (the primary monitor)' % (display or 'none named'))
    clients = 2 if args.command == 'perf' and not args.solo else 1 if getattr(args, 'solo', None) else getattr(args, 'clients', 1)
    if args.command in ('play', 'x4ls', 'perf') and clients > len(args.profiles):
        raise SystemExit('%d X4 need %d profiles, the job has %s: take more slots (--slot a,b) or name --profiles'
                         % (clients, clients, ','.join(map(str, args.profiles))))
    takes_lanes = args.command in ('perf', 'play') or (args.command == 'x4ls' and args.extra[0] in LANES_COMMANDS
                                                        and '--lanes' not in args.extra)
    if takes_lanes and args.lanes == args.lanes_default:
        args.lanes = laptop.free_lanes(args.lanes)   # the default only: lanes named by the caller are used as given
    if args.command == 'x4ls':
        # x4ls join --slot K runs client K, which takes the launcher profile X4LS_FIRST_PROFILE + K - 1: the index is set so
        # that it is the job's profile K, or its last one past them (t2, 5 Dec: a slot-3 joiner on big-d ran on 45859, the
        # closed big-e's; a slot-2 joiner beside its host on one slot keeps the slot's second profile)
        solo = join_slot(args.extra)
        profiles = job_profiles(args.profiles, solo)
        env = {'X4LS_FIRST_PROFILE': str(first_profile_for(profiles, solo))}
        env.update(env_items(args.env))
        # the driver rechecks the index against the pushed tree's launcher list, unless the caller named it
        first = None if any(item.startswith('X4LS_FIRST_PROFILE=') for item in args.env) else {'solo': solo, 'profiles': list(profiles)}
        if not args.full_render:
            env = client_config_env(args.cfg, env)
        env = beside_env(args.cfg, env)
        argv = with_size(with_game(args.extra, args.game, args.lanes), args.cfg.get('size'))
        if args.cfg.get('shared') and argv[0] == 'join' and '--same-pc' not in argv:
            # other slots' X4 run there: x4ls join refuses any running X4 without it (it then keeps its own state file and
            # frees the instance mutex of X4 beside it, as play does)
            at = argv.index('--') if '--' in argv else len(argv)
            argv[at:at] = ['--same-pc']
        return laptop.job('x4ls', argv, args.clients, 'x4ls-%s' % args.extra[0], env=env, extra={'first': first} if first else None)
    if args.command == 'vanilla':
        view = args.view or 'C:\\x4ls-lanes-vanilla-%s\\c1' % time.strftime('%Y%m%d-%H%M%S')
        extra = {'snapshot': args.snapshot, 'profile': args.profile, 'view': view, 'minutes': args.minutes, 'settle_s': args.settle_s,
                 'load': args.load, 'interactive_s': args.interactive_s, 'size': args.size, 'seed': args.seed, 'marks': [view],
                 'reuse_profile': args.reuse_profile, 'extension': args.extension, 'game': args.game,
                 'module': args.module}
        return laptop.job('vanilla', [], 1, 'vanilla', extra=extra, env=dict(e.split('=', 1) for e in args.env) or None)
    if args.command == 'perf':
        names = [line.strip() for line in laptop.r.ps('Get-ChildItem -LiteralPath %s -Name' % ps_literal(win(laptop.base, 'save'))).splitlines() if line.strip()]
        save_file = args.save_file or pick_save(names)
        first = first_profile_for(args.profiles, args.solo)
        session = 'session.json' if 'session.json' in names else None
        recipe = 'overlay' if 'overlay' in names else None
        argv = perf_argv(laptop.base, win(laptop.base, 'dll', 'x4lan_gate_64.dll'), save_file, args.minutes, first, args.lanes, display,
                         solo=args.solo, tag=args.tag, keep_logs=True, size=args.size, session=session, recipe=recipe, extra=args.extra)
        clients = 1 if args.solo else 2
        env = {'X4LS_RELCHECK_GAME': args.game} if args.game else {}
        if not args.full_render:
            env = client_config_env(args.cfg, env)
        return laptop.job('release_check', argv, clients, 'perf-%s' % ('s%d' % args.solo if args.solo else 'pair'),
                          env=env, extra={'plan': args.plan, 'first': {'solo': args.solo}})
    first = first_profile_for(args.profiles, args.solo)
    argv = with_game(play_argv(args.overlay, args.snapshot, args.lanes, display, solo=args.solo, clients=args.clients, size=args.size,
                               extra=args.extra), args.game)
    env = {'X4LS_FIRST_PROFILE': str(first)}
    if not args.full_render:
        env = client_config_env(args.cfg, env)
    env = beside_env(args.cfg, env)
    return laptop.job('x4ls', argv, 1 if args.solo else args.clients, 'play-%s' % ('s%d' % args.solo if args.solo else '%dc' % args.clients),
                      env=env, extra={'first': {'solo': args.solo}})


if __name__ == '__main__':
    sys.exit(main())
