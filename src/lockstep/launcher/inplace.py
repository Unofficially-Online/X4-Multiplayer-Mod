"""The host's resync IN PLACE for x4ls play (on by default when the overlay carries gate DLL copies
native/x4lan_gate_64_<n>.dll; set X4LS_PLAY_INPLACE=0 to force X4 restarts): the save of the press is continued as
today (rejoin.play_continue), but the X4s stay open. Each client's extension files are brought to the continued
session's (every file X4 reads at a load: md, aiscripts, libraries, ui; the in-place study of 26 Nov measured that X4
reads them again at every load), the running X4's seed is updated in-process when needed (x4mem.force_seed), and its
snapshot slot gets the continued save; then x4lan-menu-now.txt tells each probe to leave for X4's start menu as Exit to
main menu does (QuitModule). There the next gate DLL copy takes over (native_gate_again: the read-only sections put
back, the ID table, the extra players, the speech clock, the Gravidar time) and logs 'AGAIN arm_at=inf' while it waits;
once every client did, x4lan-arm-again.txt names the common second at which they all load. The relay (--sessions) serves
the continued game as its next session on the same port.

Falls back gracefully to restarting X4 only on an unrecoverable engine state: no DLL copy left, an exited X4 process,
insufficient host RAM/commit for an in-place reload, a changed content.xml (load order), a different gate DLL binary, or
a seed that cannot be written to this X4 build."""
import os
import re
import shutil
import threading
import time
from pathlib import Path

from . import extension, perflog, profile

SWITCH = 'X4LS_PLAY_INPLACE'
DEFAULT_COPIES = 32
FREE_GIB = 3
AGAIN_ROW = 'NATIVE_GATE AGAIN arm_at=inf'
MENU_FILE, ARM_FILE = 'x4lan-menu-now.txt', 'x4lan-arm-again.txt'
FAR = 4000000000          # the files' second field: the probe's "arm second" of these files (gate.arm_early)
MENU_WAIT_S = 300         # every client at its start menu with its next copy waiting, from the menu word
LEAD_S = 5                # the common load second, after the last client is ready
ARM_KEEP_S = 30           # the load second's file stays this long after it


def on(environ=None):
    """True unless X4LS_PLAY_INPLACE=0 (matches netlobby.inplace_on: in-place resync whenever copies exist)."""
    return str((os.environ if environ is None else environ).get(SWITCH, '1')).strip() != '0'


def _native_gate_info(live):
    from . import linuxplat
    native = Path(live) / 'native'
    use_so = linuxplat.is_native_linux() or ((native / 'libx4lan_gate_64.so').is_file() and not (native / 'x4lan_gate_64.dll').is_file())
    if use_so:
        return native, native / 'libx4lan_gate_64.so', 'libx4lan_gate_64_*.so', 'libx4lan_gate_64_{n}.so'
    return native, native / 'x4lan_gate_64.dll', 'x4lan_gate_64_*.dll', 'x4lan_gate_64_{n}.dll'


def copies(live):
    """The gate library copies beside the extension's first one (x4lan_gate_64_2.dll or libx4lan_gate_64_2.so, ...)."""
    native, _lib, pattern, _fmt = _native_gate_info(live)
    return sorted(native.glob(pattern))


def ensure_copies(live, count=DEFAULT_COPIES, log=None, played=None):
    """Provision missing byte-identical gate library copies beside the primary gate for in-place resyncs.

    When `played` is given (or left None with default count), provisions lazily (only `played + 1` and `played + 2`,
    clamped to `2..count+1`) instead of copying all 32 DLLs upfront. Never overwrites an already-present copy that X4
    may have mapped. Returns the list of available copy paths.
    """
    native, gate_lib, _pattern, fmt = _native_gate_info(live)
    if not gate_lib.is_file():
        return []
    limit = int(count) + 1
    if played is not None:
        base = max(1, int(played))
        targets = [n for n in (base + 1, base + 2) if 2 <= n <= limit]
    else:
        targets = [n for n in (2, 3) if 2 <= n <= limit]
    made = 0
    lib_size = gate_lib.stat().st_size
    for n in targets:
        copy = native / fmt.format(n=n)
        if copy.is_file() and copy.stat().st_size == lib_size:
            continue
        part = copy.with_name(copy.name + '.part')
        shutil.copyfile(gate_lib, part)
        part.replace(copy)
        made += 1
    if made and log is not None:
        log(f'resync in place: provisioned {made} gate copy/copies in {native} (up to {count} total)')
    return copies(live)


def preflight_refusal(clients, views, free_gib=FREE_GIB, memory_check=True):
    """Check whether all running client X4s can safely reload in place; returns a plain reason or None."""
    if not on():
        return f'{SWITCH}=0'
    if not clients:
        return 'no running client X4 processes'
    for k, _, proc in clients:
        if proc is None or proc.poll() is not None:
            return f'client {k}: X4 exited before in-place resync'
        live = Path(views[k]) / 'extensions' / extension.EXTENSION_ID
        _native, gate_lib, _pattern, _fmt = _native_gate_info(live)
        if not copies(live) and not gate_lib.is_file():
            return f'client {k}: no gate library or copy available for in-place reload'
    if memory_check:
        try:
            from . import netkit
            if not netkit.beside_fits(free_gib):
                return f'less than {free_gib} GB of host memory free for in-place reload'
        except Exception:   # noqa: BLE001 - unknown memory state: attempt reload rather than hard-failing
            pass
    return None


def sync_seeds(clients, views, save, log=None):
    """Update each running client X4's forced seed in memory if the continued save carries a different seed.

    Raises SystemExit if the save seed cannot be read or x4mem.force_seed refuses this X4 build.
    """
    if not save or not clients:
        return None
    from . import session, x4mem
    seed = session.snapshot_seed(save)
    for k, _, proc in clients:
        exe = Path(views[k]) / 'X4.exe'
        if not exe.is_file():
            continue
        try:
            x4mem.force_seed(proc.pid, exe, seed, log=log)
        except x4mem.Refused as error:
            raise SystemExit(f'client {k}: seed {seed} cannot be applied in place ({error})') from None
    return seed


def rows(path, text=AGAIN_ROW):
    try:
        with open(path, encoding='utf-8', errors='replace') as f:
            return sum(1 for line in f if text in line)
    except OSError:
        return 0


def sync(staged, live):
    """Bring the running extension `live` to `staged` (a composed copy): changed and new files copied, nothing removed
    (the DLL copies stay). Returns the changed paths; raises SystemExit for a change X4 cannot take in place."""
    staged, live, changed = Path(staged), Path(live), []
    for src in sorted(p for p in staged.rglob('*') if p.is_file()):
        rel = src.relative_to(staged)
        dst = live / rel
        data = src.read_bytes()
        if dst.is_file() and dst.read_bytes() == data:
            continue
        if rel.as_posix() == 'content.xml':
            raise SystemExit('the continued game needs another content.xml (load order): X4 must start again')
        if rel.parts[0] == 'native' and rel.suffix.lower() in ('.dll', '.so'):
            raise SystemExit(f'the continued game has another gate DLL ({rel.as_posix()}): X4 must start again')
        dst.parent.mkdir(parents=True, exist_ok=True)
        part = dst.with_name(dst.name + '.part')
        part.write_bytes(data)
        part.replace(dst)
        changed.append(rel.as_posix())
    return changed


def stage(overlay, save, clients, views, port, token, n_clients, tails, log):
    """Every local client's extension and snapshot slot for the continued game (X4 still in the old one)."""
    for k, profile_id, _ in clients:
        view = Path(views[k])
        live = view / 'extensions' / extension.EXTENSION_ID
        if not copies(live) and not ensure_copies(live, log=log):
            raise SystemExit(f'client {k}: no gate DLL copy left')
        temp = view / '.x4ls-next'
        if temp.exists():
            shutil.rmtree(temp)
        try:
            tail = with_again(tails.get(k, ''), len(copies(live)))
            staged = extension.compose(overlay, temp, k, port, token, n_clients, profile_id=profile_id,
                                       config_tail=tail)
            changed = sync(staged, live)
        finally:
            shutil.rmtree(temp, ignore_errors=True)
        profile.stage(profile_id, save, game=view)
        log(f'resync in place: client {k}: {len(changed)} extension file(s) changed '
            f'({", ".join(changed[:6])}{" ..." if len(changed) > 6 else ""}), the continued save staged')


def to_menu_and_arm(clients, log, wait_s=MENU_WAIT_S, lead=LEAD_S, clock=time.time, sleep=time.sleep, on_due=None):
    """The menu word to every client, then the common load second once every client's next copy waits at its start
    menu. Returns the second, or None (a client did not get there: its X4 exited or wait_s went by)."""
    logs = {k: profile.profile_dir(pid) / f'x4ls-c{k}.log' for k, pid, _ in clients}
    dirs = {k: profile.profile_dir(pid) for k, pid, _ in clients}
    before = {k: rows(path) for k, path in logs.items()}
    for k, d in dirs.items():
        (d / ARM_FILE).unlink(missing_ok=True)
        (d / MENU_FILE).write_text(f'{int(clock())} {FAR}\n', encoding='ascii')
    log('resync in place: every client leaves for its start menu (Exit to main menu), X4 stays open')
    end, ready = clock() + wait_s, set()
    try:
        while len(ready) < len(logs):
            for k, path in logs.items():
                if k not in ready and rows(path) > before[k]:
                    ready.add(k)
                    log(f'resync in place: client {k} waits at its start menu with its next gate copy')
            gone = [k for k, _, proc in clients if proc.poll() is not None]
            if gone:
                log(f'resync in place: X4 of client(s) {gone} exited at the menu change')
                return None
            if clock() > end:
                log(f'resync in place: client(s) {sorted(set(logs) - ready)} not at the start menu after {wait_s} s')
                return None
            sleep(1)
    finally:
        for d in dirs.values():
            (d / MENU_FILE).unlink(missing_ok=True)
    due = int(clock()) + lead
    if on_due is not None:
        on_due(due)   # the pages' 'loading in N s' first: the start menu's page reads it before the second
    for d in dirs.values():
        part = d / (ARM_FILE + '.part')
        part.write_text(f'{due} {FAR}\n', encoding='ascii')
        part.replace(d / ARM_FILE)
    log(f'resync in place: every client loads the continued game at {time.strftime("%H:%M:%S", time.localtime(due))}')
    timer = threading.Timer(max(0.0, due + ARM_KEEP_S - clock()), clear, (clients,))
    timer.daemon = True
    timer.start()
    return due


def clear(clients):
    for _, pid, _ in clients:
        for name in (MENU_FILE, ARM_FILE):
            (profile.profile_dir(pid) / name).unlink(missing_ok=True)


# The continued games left in these X4s (gate DLL copies not used yet), in each client's config: the probe's pages and
# notices then say that X4 stays open (mp_menu.inplace_words); the launcher's restart words likewise (rejoin.Watch.inplace).
LEFT_LINE = re.compile(r'^X4LAN_CONFIG\.native_gate_inplace_left = \d+\n', re.M)


def with_left(tail, left):
    """A client's config tail with the number of continued games left in place (none: no line)."""
    tail = LEFT_LINE.sub('', tail)
    return tail + (f'X4LAN_CONFIG.native_gate_inplace_left = {int(left)}\n' if left > 0 else '')


def with_again(tail, copy_count):
    """Ensure the three native_gate_again switches are present when reloading in place (idempotent)."""
    if copy_count < 1 or 'native_gate_again =' in tail:
        return tail
    n = min(DEFAULT_COPIES, max(1, int(copy_count)))
    return (tail
            + f'X4LAN_CONFIG.native_gate_again = {n}\n'
            + 'X4LAN_CONFIG.native_gate_again_evict = true\n'
            + 'X4LAN_CONFIG.native_gate_again_release_players = true\n')


# a periodic save in RUN/saves itself (saves.Collector: c<K>-t<T>.xml, .xml.gz and the sidecar .json)
PERIODIC_SAVE = re.compile(r'^(?:[A-Za-z0-9_-]+-)?c\d+-t\d+\.(?:xml(?:\.gz)?|json)$')


def archive_saves(run_dir, log=print):
    """The earlier game's saves out of the next game's way: every save file of RUN/saves/<kind>/ moves to
    RUN/saves/earlier-<n>/<kind>/ (n: the first free number). The next game's steps count from 0 again, and the resync
    watch takes the newest save by its step (rejoin.desync_save, fallback_save, newest_save over saves/*/*.json): the
    earlier game's later steps would win over every save of the new game (10 Dec nr5a4: game 2's desync-t2055 was
    'older' than game 1's desync-t2070, so the second resync found no save). Folders stay where they are (a continued
    session folder resync-t<T> may lie beside the save). The periodic saves in RUN/saves itself (c<K>-t<T>.xml.gz and
    .json, which the /restart's search reads: rejoin.run_saves) move to RUN/saves/earlier-<n>/; the Collector's list
    saves.jsonl stays. Returns {old path: new path} of the files moved."""
    saves = Path(run_dir) / 'saves'
    if not saves.is_dir():
        return {}
    n = 1
    while (saves / f'earlier-{n}').exists():
        n += 1
    dest = saves / f'earlier-{n}'
    moved = {}
    for f in sorted(p for p in saves.iterdir() if p.is_file() and PERIODIC_SAVE.match(p.name)):
        target = dest / f.name
        target.parent.mkdir(parents=True, exist_ok=True)
        f.replace(target)
        moved[f] = target
    for kind in sorted(p for p in saves.iterdir() if p.is_dir() and not p.name.startswith('earlier-')):
        for f in sorted(p for p in kind.iterdir() if p.is_file()):
            target = dest / kind.name / f.name
            target.parent.mkdir(parents=True, exist_ok=True)
            f.replace(target)
            moved[f] = target
    if moved:
        log(f'resync in place: the earlier game\'s {len(moved)} save file(s) moved to {dest}')
    return moved


# The players' pages show each step of the change (rejoin.Watch.progress -> RUN/restart-state.lua inplace={...}); the
# preparing step's bar runs against the last measured preparation in this launcher, else PREPARE_S_PER_MB of the save.
PREPARE_S_PER_MB, PREPARE_MIN_S = 1.4, 30
LAST_PREPARE = {}   # {'s': seconds, 'mb': save size} of the last continued game made here


def expect_s(save, last=LAST_PREPARE):
    """The expected seconds to make the continued game of save (its size against the last measured one)."""
    try:
        mb = Path(save).stat().st_size / 2 ** 20
    except (OSError, TypeError):
        mb = 0
    if last.get('s') and last.get('mb'):
        return max(PREPARE_MIN_S, int(last['s'] * (mb / last['mb'] if mb else 1) + 0.5))
    return max(PREPARE_MIN_S, int(mb * PREPARE_S_PER_MB + 0.5))


def next_game(result, gate_dll, clients, views, port, token, n_clients, tails, log, prepare=None, step=None,
              clock=time.time, sync_seed=True):
    """The continued game of a resync in place: (overlay, snapshot), or None (refused: the caller ends the session as
    before, X4 closes and the continued game starts in new X4s from the same save). step(name, **fields): each step
    for the players' pages (preparing, menu, loading)."""
    from . import rejoin
    step = step or (lambda *_a, **_k: None)
    why = preflight_refusal(clients, views)
    if why is not None:
        log(f'resync in place fallback (restart required): {why}')
        return None
    saved = (result.get('rejoin') or {}) if isinstance(result, dict) else {}
    since = int(clock())
    prep_t0 = time.monotonic()
    step('preparing', since=since, expect=expect_s(saved.get('save')), tick=saved.get('tick'))
    try:
        made = rejoin.play_continue(result, gate_dll, log=log, prepare=prepare)
    except SystemExit as error:
        perflog.record('resync', 'continue_prepare_ms', (time.monotonic() - prep_t0) * 1000.0,
                       inplace=True, ok=False, err='continue_failed')
        log(f'resync in place: the continued game could not be made: {error}')
        return None
    if not made:
        perflog.record('resync', 'continue_prepare_ms', (time.monotonic() - prep_t0) * 1000.0,
                       inplace=True, ok=False, err='no_save')
        return None
    try:
        stage(made[0], made[1], clients, views, port, token, n_clients, tails, log)
        if sync_seed:
            sync_seeds(clients, views, made[1], log=log)
    except (SystemExit, OSError) as error:
        perflog.record('resync', 'continue_prepare_ms', (time.monotonic() - prep_t0) * 1000.0,
                       inplace=True, ok=False, err=type(error).__name__)
        log(f'resync in place refused: {error}')
        return None
    perflog.record('resync', 'continue_prepare_ms', (time.monotonic() - prep_t0) * 1000.0,
                   inplace=True, ok=True)
    try:
        mb = Path(saved.get('save')).stat().st_size / 2 ** 20
    except (OSError, TypeError):
        mb = 0
    LAST_PREPARE.update(s=max(1, int(clock()) - since), mb=mb)
    step('menu')
    reload_t0 = time.monotonic()
    due = to_menu_and_arm(clients, log, on_due=lambda d: step('loading', load_at=d))
    perflog.record('resync', 'reload_or_restart_ms', (time.monotonic() - reload_t0) * 1000.0,
                   inplace=True, ok=due is not None)
    if due is None:
        return None
    return made
