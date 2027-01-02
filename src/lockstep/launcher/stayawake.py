"""While a server runs, its PC does not go to sleep by itself (`x4ls server`, docs/NETPLAY.md "Headless server").

Nobody touches the mouse of a PC that only holds the game, so Windows puts it to sleep after its set time, and the game ends for
everybody in it. `held` asks the system to stay awake for as long as its block runs: a request of this process, not a setting. It
needs no rights, nothing of it stays behind, and it ends with the process however that ends. The screen may go dark, and whoever
sends the PC to sleep by hand, closes its lid or switches it off still does so.

- Windows: SetThreadExecutionState, the system and not the display. Windows keeps the request for the thread that made it, so
  `held` stands around the server's whole run in one thread.
- Linux: `systemd-inhibit --what=idle`, a program beside the server that ends with it. Without systemd nothing is asked. A
  desktop that counts the idle time by itself may not listen to it (not tried).
- Mac: this launcher runs inside Wine there, where the call is heard by nobody; server-mac.command asks with the Mac's own
  `caffeinate` for as long as its window is open, and says so here (X4MP_SERVER_AWAKE=outside).

X4MP_SERVER_AWAKE=0 leaves all of it out. The server's log says which of these it is."""
import contextlib
import os
import shutil
import signal
import subprocess
import sys

from .modname import MOD_NAME

ENV = 'X4MP_SERVER_AWAKE'
CONTINUOUS, SYSTEM_REQUIRED = 0x80000000, 0x00000001   # ES_CONTINUOUS, ES_SYSTEM_REQUIRED (winbase.h)
GRANTED_S = 2.0   # a systemd-inhibit that was refused, or whose tail knows no --pid, has ended by then
AWAKE = f'server: this PC does not go to sleep by itself while the server runs ({ENV}=0 leaves that out)'
LEFT = f'server: {ENV}=0: this PC may go to sleep, and the server with it'
OUTSIDE = f'server: this Mac does not go to sleep by itself while the window of server-mac.command is open ({ENV}=0 leaves that out)'
NOTHING = 'server: nothing here keeps this PC awake: when it goes to sleep by its own settings, the server does too'


def windows(kernel=None):
    """The request made in this thread: what takes it back, or None when Windows refuses."""
    import ctypes
    ask = (kernel or ctypes.WinDLL('kernel32')).SetThreadExecutionState
    ask.argtypes, ask.restype = [ctypes.c_uint32], ctypes.c_uint32
    return (lambda: ask(CONTINUOUS)) if ask(CONTINUOUS | SYSTEM_REQUIRED) else None


def linux(which=shutil.which, popen=subprocess.Popen):
    """systemd's idle lock, held by a program that ends with this process: what ends it now, or None without one."""
    lock, tail = which('systemd-inhibit'), which('tail')
    if not lock or not tail:
        return None
    try:
        held_by = popen([lock, '--what=idle', f'--who={MOD_NAME} server', '--why=A multiplayer game runs on this PC', '--mode=block',
                         tail, f'--pid={os.getpid()}', '-f', '/dev/null'], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                        stderr=subprocess.DEVNULL, start_new_session=True)
    except OSError:
        return None
    try:
        held_by.wait(GRANTED_S)
        return None
    except subprocess.TimeoutExpired:
        pass

    def let_go():
        with contextlib.suppress(OSError):
            os.killpg(held_by.pid, signal.SIGTERM)
        held_by.wait(GRANTED_S)
    return let_go


def way(platform=None, wine=None):
    """What this system has for it, or None."""
    from . import wineplat
    platform = platform or sys.platform
    if platform == 'win32':
        return None if (wineplat.wanted() if wine is None else wine) else windows
    return linux if platform.startswith('linux') else None


@contextlib.contextmanager
def held(log=print, environ=os.environ, ask=None):
    """This PC stays awake while the block runs. A server starts whether it can or not."""
    if environ.get(ENV, '').strip() == '0':
        log(LEFT)
        yield False
        return
    if environ.get(ENV, '').strip() == 'outside':
        log(OUTSIDE)
        yield True
        return
    ask, let_go = ask or way(), None
    if ask:
        try:
            let_go = ask()
        except Exception as error:   # noqa: BLE001 - the game is worth more than the sleep of its PC
            log(f'server: the request to stay awake failed ({type(error).__name__}: {error})')
    log(AWAKE if let_go else NOTHING)
    try:
        yield bool(let_go)
    finally:
        if let_go:
            with contextlib.suppress(Exception):
                let_go()
