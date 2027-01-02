"""X4 on a drive that holds no links (exFAT, mostly an external one; docs/LAUNCHER.md "X4 on a drive without links").

A game view (game.create_view) is made of links beside the installation: junctions for X4's folders, a second name for each of
its 67 files. exFAT knows neither. Windows wants only the drive that holds a junction to be NTFS, not the one it leads to, so
such a player's view lies on this launcher's own drive:

- the folders are junctions as everywhere, across to the other drive;
- X4.exe, its libraries and the small files, which Windows or X4's start takes from the view itself, are copied once (some
  130 MB of 20 GB) and compared with X4's own, size and time, at each start;
- the big catalogues stay where they are. X4 opens them from its working folder, the view, at its very start. A small library of
  ours beside X4.exe, one that X4 imports anyway (src/native/far_drive), opens the real ones for it: LIST names them.

Nothing is written into X4's folder. A drive that holds links never comes here: its views, and its X4, are as they always were.
A network drive cannot be had so (a junction does not lead to another PC): game.NO_LINKS says so to its player."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import time

from .modname import MOD_NAME

TEST = 'X4LS_TEST_NO_LINKS'           # a test: every drive counts as one without links
LIBRARY = Path('native') / 'far-drive' / 'XINPUT1_3.dll'   # below the kit's folder
LIBRARY_ENV = 'X4LS_FAR_DLL'          # a checkout's: the library's file
LIST, SAID = 'x4mp-files.txt', 'x4mp-files.log'   # in the view: what the library reads, and its one line
COPIES = 'x4-copies'                  # below .local: <the X4 folder's key>/X4.exe ..
KNOWN = 'copied-from.json'
SMALL = 1 << 20                       # a file up to this size is copied whatever it is (lang.dat: the launcher reads it, too)
NOT_NEEDED = ('.dmp',)                # X4's own crash notes, some MB each
SPARE = 500 << 20                     # room that stays free on the launcher's drive
REMOTE = 4                            # GetDriveType's answer for a network drive
GONE = (f'The drive with X4 is not there any more ({{game}}). If you unplugged it, plug it in and start {MOD_NAME} again. Your '
        'saves are on this PC.')
UNREAD = (f"X4 is on a drive without links (usually exFAT), and {MOD_NAME} could not read X4's files from there on this PC. Please "
          'use Send report. With X4 on an NTFS drive it works.')
CHECK_S = 60                          # the library says its line before X4's first instruction; a virus scanner may hold X4 a while
NO_ROOM = (f'X4 is on a drive that holds no links, so {MOD_NAME} has to copy {{need}} MB of it to {{drive}}, and there is not enough '
           'room there. Free some space, then start the mod again.')


def _without_links(path):
    from . import game
    volume = game.volume_of(path)
    return volume is not None and volume[0].upper() != 'NTFS' and not volume[1] & game.LINK_BITS


def _remote(path):
    if os.name != 'nt':
        return False
    import ctypes
    return ctypes.windll.kernel32.GetDriveTypeW(os.path.splitdrive(os.path.abspath(str(path)))[0] + '\\') == REMOTE


def library(root=None):
    """Our library's file, or None: a kit without it."""
    if os.environ.get(LIBRARY_ENV):
        path = Path(os.environ[LIBRARY_ENV])
    else:
        from . import game
        root = Path(root) if root is not None else game.LOCAL.parent
        path = root.parent / LIBRARY
    return path if path.is_file() else None


def home(install, local=None):
    """Where the copies and the view's drive are for an X4 whose drive holds no links: this launcher's .local. None: a drive
    with links, or one this way does not carry (a network drive, no library in this kit, a launcher on such a drive itself)."""
    if os.name != 'nt' or not (os.environ.get(TEST) == '1' or _without_links(install)):
        return None
    from . import game
    local = Path(local) if local is not None else game.LOCAL
    if _remote(install) or library() is None or _without_links(local if local.exists() else local.parent):
        return None
    return local


def lanes(local):
    """The folder of such views: where a player with X4 on that drive has them."""
    return Path(os.path.splitdrive(os.path.abspath(str(local)))[0] + '\\x4ls-lanes')


def _folder(install, local):
    return Path(local) / COPIES / hashlib.sha256(os.path.normcase(str(install)).encode('utf-8', 'surrogatepass')).hexdigest()[:12]


def _stays(entry):
    """X4 or Windows takes this one from the view: copied."""
    return entry.suffix.lower() in ('.exe', '.dll') or entry.stat().st_size <= SMALL


def split(install):
    """(the files at X4's top that are copied, the ones read where they lie)."""
    files = [entry for entry in sorted(Path(install).iterdir()) if entry.is_file() and entry.suffix.lower() not in NOT_NEEDED]
    return [entry for entry in files if _stays(entry)], [entry for entry in files if not _stays(entry)]


def copies(install, files, local, log=print):
    """The folder with a copy of each of `files` as it is now: one whose size or time changed (an update) is copied anew, one X4
    has no more goes. A copy gets its name when it is whole and on the disk."""
    from . import game
    folder = _folder(install, local)
    folder.mkdir(parents=True, exist_ok=True)
    for left in folder.glob('*.new'):                # of a start that was cut off a day ago or more
        try:
            if time.time() - left.stat().st_mtime > 86400:
                left.unlink()
        except OSError:
            pass
    try:
        known = json.loads((folder / KNOWN).read_text(encoding='utf-8'))
        known = known if isinstance(known, dict) else {}
    except (OSError, ValueError):
        known = {}
    now = {entry.name: [entry.stat().st_size, entry.stat().st_mtime_ns] for entry in files}

    def good(name):
        try:
            return known.get(name) == now[name] and (folder / name).stat().st_size == now[name][0]
        except OSError:
            return False
    anew = [entry for entry in files if not good(entry.name)]
    need = sum(now[entry.name][0] for entry in anew)
    if anew and shutil.disk_usage(folder).free < need + SPARE:
        raise SystemExit(NO_ROOM.format(need=-(-need // 1000000), drive=os.path.splitdrive(str(folder))[0]))
    for entry in anew:
        known.pop(entry.name, None)
    if anew or set(known) - set(now):
        for name in set(known) - set(now):
            known.pop(name)
            try:
                (folder / name).unlink(missing_ok=True)
            except OSError:
                pass
        _write(folder / KNOWN, json.dumps(known).encode())   # before the first copy: a start that ends here leaves no wrong word
    for entry in anew:
        part = folder / f'{entry.name}.{os.getpid()}-{time.time_ns()}.new'   # two launchers may start at once
        try:
            with open(entry, 'rb') as source, open(part, 'wb') as out:
                shutil.copyfileobj(source, out, 1 << 20)
                out.flush()
                os.fsync(out.fileno())
            if part.stat().st_size != now[entry.name][0]:
                raise SystemExit(game.IN_USE.format(game=install, shop='Steam or GOG'))
            os.replace(part, folder / entry.name)
        except BaseException as error:
            part.unlink(missing_ok=True)
            if isinstance(error, PermissionError):   # an X4 of this launcher still runs from the copy before the update
                raise SystemExit(game.STILL_RUNNING) from None
            raise
        known[entry.name] = now[entry.name]
    if anew:
        _write(folder / KNOWN, json.dumps(known).encode())
        log(f'X4 is on a drive without links: {len(anew)} of its files copied to {folder} ({need / 1e6:.0f} MB)')
    return folder


def _write(path, data):
    part = path.with_name(f'{path.name}.{os.getpid()}-{time.time_ns()}.new')
    part.write_bytes(data)
    os.replace(part, path)


def second_name(source, target):
    """The view's name for a copy: a link, or where the view lies on another drive again a copy of it."""
    try:
        os.link(source, target)
    except OSError:
        shutil.copyfile(source, target)


def lay_files(install, view, local, log=print):
    """X4's files at the top into a view that was just made: the names of the copies, and LIST for the others."""
    install, view = Path(install), Path(view)
    mine, others = split(install)
    folder = copies(install, mine, local, log)
    for entry in mine:
        second_name(folder / entry.name, view / entry.name)
    (view / LIST).write_text(''.join(f'{entry.name}\t{entry}\n' for entry in others), encoding='utf-8')
    log(f'X4 is on a drive without links ({install}): {len(mine)} of its files copied, {len(others)} read where they lie')


def lay_library(view):
    """Our library beside X4.exe, last of all: a server's stand-in for the pads (nocard) has the same name, and ours says that no
    pad is there just as well where Windows has none."""
    target = Path(view) / LIBRARY.name
    target.unlink(missing_ok=True)   # the name alone
    shutil.copyfile(library(), target)


def real(folder):
    """X4's own folder for a view of this kind, and every other folder itself: who reads X4's catalogues finds them there."""
    from . import game
    folder = Path(folder)
    if (folder / LIST).is_file():
        try:
            return Path((folder / game.MARKER).read_text(encoding='utf-8').strip())
        except OSError:
            pass
    return folder


def said(view):
    """The library's line in this view ('files 38, calls 3 of 3'), '' when it said nothing; None: no such view."""
    if not (Path(view) / LIST).is_file():
        return None
    try:
        return (Path(view) / SAID).read_text(encoding='ascii', errors='replace').strip()
    except OSError:
        return ''


def check(view, proc, log=print, wait=CHECK_S, sleep=time.sleep):
    """Right after X4 was started in `view`: does it read its files from the other drive? If the library says so, one line in the
    log. If it says anything else, or nothing, X4 would end without its catalogues in a box of its own: it is closed, and
    SystemExit tells the player. Every other view: nothing, at once."""
    try:
        rows = len((Path(view) / LIST).read_text(encoding='utf-8').splitlines())
    except OSError:
        return
    right, line, until = f'files {rows}, calls 3 of 3', '', time.monotonic() + wait
    while True:
        before, line = line, said(view)
        if line == right:
            log(f'X4 on a drive without links: {line}; our quick answers about extension files (X4MP_LOAD_FAST) stay off there in this '
                'version')
            return
        if line and line == before or proc.poll() is not None or time.monotonic() > until:   # said, and not half written
            break
        sleep(0.05)
    from . import session
    log(f'X4 on a drive without links: NOT READ ({line or "its library said nothing"}; {rows} files listed'
        + (f'; X4 ended, {proc.returncode})' if proc.poll() is not None else ')'))
    if proc.poll() is None:
        session.kill(proc.pid)
    raise SystemExit(gone(view) or UNREAD)


def gone(view):
    """The sentence for a player whose X4 is no longer where this view has it, else None."""
    folder = real(view)
    return GONE.format(game=folder) if folder != Path(view) and not folder.is_dir() else None


def remove(local):
    """The uninstaller's: the copies go (the views went before)."""
    shutil.rmtree(Path(local) / COPIES, ignore_errors=True)
