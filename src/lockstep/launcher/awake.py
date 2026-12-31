"""An X4 whose window is minimized before our library is in it is shown again, behind the other windows.

X4's main loop starts no frame while its window is minimized. In a session our library changes that
(docs/native/history/window_left.md), but X4 loads the library only when the session reaches it: up to then X4 is as it is
alone. Whoever minimizes it while waiting for the others, or while it starts, has an X4 that sleeps: its page never hears
that the session is there, the library is never loaded, and the others play on without this player.

So this looks once a second while X4 is on its way to its start menu, and again from the start of a session until its library
is armed (the row NATIVE_GATE ARMED). Between the two, in the menu, X4 may sleep: nothing waits for it. A minimized X4 is
shown without being activated, at the bottom of all windows: the player keeps the keyboard and the window they work in. That
is X4's own way back; nothing is written into it. It is not minimized again: the player can do that at any time, and from the
arming on it does no harm. A Resync that keeps X4 open comes through here as well, so an X4 minimized in play is shown again
then, though it does not sleep.

A window that was maximized comes back maximized only by a call that Windows says activates it. So whoever had the keyboard
before gets it back if X4 has it afterwards.

Windows alone. Under Proton the launcher runs outside of X4's Windows and has no hold of its window. Not covered either: an X4
that a drop-in join starts by itself (hotjoin).
"""
import os
import threading
import time

from . import background

ARMED = 'NATIVE_GATE ARMED'
LOOK_S = 1.0
X4_CLASS = 'X4'   # the class X4 registers for its one window
SHOW_NO_ACTIVATE, RESTORE = 4, 9
TO_MAXIMIZED = 0x0002   # WPF_RESTORETOMAXIMIZED
FRONT_S, FRONT_LOOK_S = 2.0, 0.01   # so long a window that was maximized may take the keyboard, and the looks for that
SAID = 'lobby: X4 was minimized before it was ready, and does nothing then: shown again behind the other windows'


class Windows:
    """X4's window, by Windows' own calls."""
    def __init__(self, api=None):
        import ctypes
        from ctypes import wintypes as W
        self.byref = ctypes.byref
        self.api = api or background.Windows()

        class Placement(ctypes.Structure):
            _fields_ = [('length', W.UINT), ('flags', W.UINT), ('showCmd', W.UINT), ('ptMinPosition', W.POINT),
                        ('ptMaxPosition', W.POINT), ('rcNormalPosition', W.RECT)]
        self.placement, self.size = Placement, ctypes.sizeof(Placement)
        for name, arguments in (('ShowWindowAsync', [W.HWND, ctypes.c_int]),
                                ('GetWindowPlacement', [W.HWND, ctypes.POINTER(Placement)])):
            call = getattr(self.api.user, name)
            call.restype, call.argtypes = W.BOOL, arguments

    def minimized(self, pid):
        return [window for window in self.api.windows({pid})
                if self.api.user.IsIconic(window) and self.api.kind(window) == X4_CLASS]

    def show_behind(self, window):
        """Asynchronous, both: an X4 that loads answers late. A window that was maximized is so again."""
        front = self.api.front()
        maximized = self.was_maximized(window)
        self.api.user.ShowWindowAsync(window, RESTORE if maximized else SHOW_NO_ACTIVATE)
        self.api.sink(window)   # before the wait: whoever types now may have refused X4 the front, and nothing lies over their work
        if maximized:
            self.keep_front(window, front)

    def was_maximized(self, window):
        placement = self.placement(length=self.size)
        return bool(self.api.user.GetWindowPlacement(window, self.byref(placement)) and placement.flags & TO_MAXIMIZED)

    def keep_front(self, window, front):
        """The window `front` has the keyboard again as soon as X4's has it."""
        until = time.monotonic() + FRONT_S
        while time.monotonic() < until:
            if self.api.front() == window:
                if front and front != window and self.api.usable(front):
                    self.api.give_front(front)
                return
            time.sleep(FRONT_LOOK_S)


class Watch:
    """Until end(). `whose()`: the X4 there is now, a start made once more is another one."""
    def __init__(self, whose, log, api):
        self.whose, self.log, self.api = whose, log, api
        self.over, self.shown = threading.Event(), 0

    def look(self):
        proc = self.whose()
        if proc is None or proc.poll() is not None:
            return
        for window in self.api.minimized(proc.pid):
            self.api.show_behind(window)
            self.shown += 1
            if self.shown == 1:
                self.log(SAID)

    def run(self):
        while not self.over.is_set():
            try:
                self.look()
            except OSError:   # the window went away between two calls
                pass
            self.over.wait(LOOK_S)

    def client_line(self, _, line):
        if ARMED in line:
            self.end()

    def end(self):
        self.over.set()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.end()


def begin(whose, log, api=None):
    """The watch, at work (`with`: it ends with the block). Where there is no window to look for it does nothing."""
    if api is None and os.name != 'nt':
        return Watch(whose, log, None)
    try:
        watch = Watch(whose, log, api or Windows())
    except (AttributeError, OSError) as error:
        log(f'lobby: nobody looks whether X4 is minimized before it is ready: {error}')
        return Watch(whose, log, None)
    threading.Thread(target=watch.run, name='x4-awake', daemon=True).start()
    return watch
