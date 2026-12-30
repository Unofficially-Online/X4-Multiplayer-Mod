"""An X4 that stays out of the way: a game that runs while the person at this PC works in other windows.

`x4ls play --background` and tools/dev/perf_bench.py --background. The windows open without being activated, go to the
bottom of the window order and stay there for the whole run. X4 takes the front by itself (about 5 s after its start, at
its start menu, and again when a load ends): Windows tells this module the moment the front changes (SetWinEventHook, no
polling), and the window the person worked in has it back at once, with the mouse where it was. The X4 is muted in
Windows' mixer and runs one priority class below normal, so the person's own programs come first.

Windows remembers a mute by the program's path and keeps it when the program is gone (24 Dec: a start after it was still
muted, 4 of 4, also when the mute was taken back after the end). So these games run from a folder of game views of their
own (lanes): the X4 a person plays next is another path and has its sound.

Only the windows of the processes it is given are touched, by process ID. A person who wants to look clicks the window
(or picks it on the taskbar or with Alt+Tab): then it stays in front until they go to another window, and is at the
bottom again after that. With --never-focus even a deliberate selection gives the foreground back.

A normal player's game never uses this: its window comes to the front as ever.

Keeper decides, Windows (below) is the only part that calls Windows: tests/test_background_window.py gives Keeper a fake.
What it did is counts(): perf_bench.py writes it into the result.
"""
import ctypes
import os
from pathlib import Path
import threading
import time

LOOK_MS = 25              # the cursor and what lies under it, before X4 takes either (a front change is told, not looked for)
ORDER_S = 0.25            # new windows, and an own window that rose without taking the front
COVER_S = 1.0             # how much of the windows other windows hide (for the result)
GUARD_S = 1.0             # after X4 took the front: it may still catch the mouse a moment later
KEYS_S = 0.6              # Alt+Tab this long before the change: the person chose the window
SHELL_S = 1.5             # the taskbar or the window switcher was in front this long before: the same
OTHER_X4_S = 3.0          # another launcher's X4 is the person's window only once it kept the front this long
MOVED_PX = 8
SHELL = ('Shell_TrayWnd', 'Shell_SecondaryTrayWnd', 'XamlExplorerHostIslandWindow', 'MultitaskingViewFrame',
         'TaskSwitcherWnd', 'ForegroundStaging', 'TopLevelWindowForOverflowXamlIsland', 'NotifyIconOverflowWindow')
BELOW_NORMAL_PRIORITY_CLASS = 0x00004000


def lanes(root):
    """The folder of game views for games in the background, beside the usual one."""
    return Path(str(root) + '-background')


class Keeper(threading.Thread):
    """Keeps the windows of pids() (a call: the process IDs known so far) at the bottom until stop()."""

    def __init__(self, pids, log=None, api=None, clock=time.monotonic, mute=True, *, never_focus=False):
        super().__init__(daemon=True, name='x4-background')
        self.pids, self.log, self.clock = pids, log or (lambda _line: None), clock
        self.api = api
        self.muter = Muter(pids, self.log) if mute and api is None else None
        self.ended = threading.Event()
        self.person = None        # the window the person works in
        self.other_x4 = (None, 0.0)
        self.chosen = False       # the person put an own window in front
        self.never_focus = never_focus
        self.cursor = None        # where the mouse was while another window had the front, and the window under it
        self.under = None
        self.keys_at = self.shell_at = self.guard_until = float('-inf')
        self.order_at = self.cover_at = float('-inf')
        self.lowered = {}
        self.told = False         # Windows tells the front changes (else every LOOK_MS a look)
        self.grabs = self.returned = self.choices = self.sunk = self.mouse_back = 0
        self.back_ms = 0.0
        self.seen = self.hidden = 0.0

    # ---- what Windows tells ----

    def front(self, window, since=None):
        """Another window has the front. since: when (clock)."""
        own = self.own()
        now = self.clock()
        if not window:
            return
        if self.api.process(window) not in own:
            self.other(window, now, own)
            return
        if self.chosen:
            return
        if not self.never_focus and self.by_the_person(now, own):
            self.chosen = True
            self.choices += 1
            return
        self.grabs += 1
        self.guard_until = now + GUARD_S
        target = self.person if self.person and self.api.usable(self.person) else self.api.below(window, own)
        if target and self.api.give_front(target):
            self.returned += 1
            self.back_ms = max(self.back_ms, 1000.0 * (self.clock() - (now if since is None else min(since, now))))
        self.mouse(own)
        self.sink(own)

    def other(self, window, now, own):
        """A window that is not ours has the front: the person's, the shell's or another launcher's X4."""
        if self.chosen:
            self.chosen = False
            self.sink(own)
        kind = self.api.kind(window)
        if kind in SHELL:
            self.shell_at = now
        elif self.api.is_x4(window) and self.other_x4[0] != window:
            self.other_x4 = (window, now)
        elif not self.api.is_x4(window) or now - self.other_x4[1] >= OTHER_X4_S:
            self.person = window

    def by_the_person(self, now, own):
        """Whether the person chose this window: a mouse button down while one of ours lay under the mouse before it
        rose (X4 rising under a click meant for another window is not that), Alt+Tab, or the taskbar."""
        if self.api.button_down() and self.under and self.api.process(self.under) in own:
            return True
        return now - self.keys_at <= KEYS_S or now - self.shell_at <= SHELL_S

    # ---- every LOOK_MS ----

    def look(self):
        own = self.own()
        now = self.clock()
        window = self.api.front()
        if window and self.api.process(window) in own:
            if not self.chosen:
                self.front(window)      # Windows did not say it (yet)
        elif window:
            if now - self.other_x4[1] >= OTHER_X4_S or window != self.other_x4[0]:
                self.other(window, now, own)
            if now < self.guard_until:
                self.mouse(own)
            self.cursor = self.api.cursor()
            self.under = self.api.window_at(self.cursor) if self.cursor else None
        if self.api.alt_tab_down():
            self.keys_at = now
        if now - self.order_at >= ORDER_S:
            self.order_at = now
            for pid in own - set(self.lowered):
                self.lowered[pid] = self.api.lower_priority(pid)
            if not self.chosen:
                self.sink(own)
        if own and now - self.cover_at >= COVER_S:
            self.cover_at = now
            hidden = self.api.hidden_share(own)
            if hidden is not None:
                self.seen += 1
                self.hidden += hidden

    def mouse(self, own):
        """X4 keeps the mouse of a window that has the front, and puts it into the window's middle: undone."""
        self.api.free_cursor(own)
        at = self.api.cursor()
        if at and self.cursor and max(abs(at[0] - self.cursor[0]), abs(at[1] - self.cursor[1])) > MOVED_PX \
                and self.api.is_middle(at, own):
            self.api.set_cursor(self.cursor)
            self.mouse_back += 1

    def sink(self, own):
        for window in self.api.windows(own):
            if self.api.covers_others(window, own):
                self.api.sink(window)
                self.sunk += 1

    def own(self):
        return {int(pid) for pid in self.pids()}

    # ---- the run ----

    def run(self):
        try:
            if self.api is None:
                if os.name != 'nt':
                    return
                self.api = Windows()
            if self.muter:
                self.muter.start()
            self.told = self.api.listen(self)
        except Exception as error:   # noqa: BLE001 - never the game's end
            self.log(f'background: stopped keeping the window behind the others ({type(error).__name__}: {error})')

    def stop(self):
        self.ended.set()
        if self.muter:
            self.muter.stop()
        if self.is_alive():
            self.join(timeout=5)
        return self.counts()

    def counts(self):
        """What it did, for the result (JSON)."""
        muted = self.muter.counts() if self.muter else {'sessions': 0, 'error': None}
        return {
            'front_told_by_windows': bool(self.told),
            'took_the_front': self.grabs, 'given_back': self.returned, 'given_back_ms_max': round(self.back_ms, 1),
            'chosen_by_the_person': self.choices, 'mouse_put_back': self.mouse_back, 'sent_to_the_bottom': self.sunk,
            'hidden_share': round(self.hidden / self.seen, 3) if self.seen else None,
            'below_normal_priority': sum(1 for done in self.lowered.values() if done),
            'processes': len(self.lowered), 'muted_sessions': muted['sessions'], 'mute_error': muted['error'],
        }


class Windows:
    """The calls. One thread: listen() runs its message loop."""

    def __init__(self):
        from ctypes import wintypes as W
        self.W = W
        self.user = user = ctypes.WinDLL('user32', use_last_error=True)
        self.kernel = kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        self.HOOK = ctypes.WINFUNCTYPE(None, W.HANDLE, W.DWORD, W.HWND, W.LONG, W.LONG, W.DWORD, W.DWORD)
        self.EACH = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
        for name, result, arguments in (
                ('GetForegroundWindow', W.HWND, []), ('SetForegroundWindow', W.BOOL, [W.HWND]),
                ('GetWindowThreadProcessId', W.DWORD, [W.HWND, ctypes.POINTER(W.DWORD)]),
                ('GetWindow', W.HWND, [W.HWND, W.UINT]), ('GetAncestor', W.HWND, [W.HWND, W.UINT]),
                ('IsWindow', W.BOOL, [W.HWND]), ('IsWindowVisible', W.BOOL, [W.HWND]), ('IsIconic', W.BOOL, [W.HWND]),
                ('GetWindowTextLengthW', ctypes.c_int, [W.HWND]), ('GetWindowLongW', ctypes.c_long, [W.HWND, ctypes.c_int]),
                ('GetClassNameW', ctypes.c_int, [W.HWND, W.LPWSTR, ctypes.c_int]), ('WindowFromPoint', W.HWND, [W.POINT]),
                ('GetWindowRect', W.BOOL, [W.HWND, ctypes.POINTER(W.RECT)]),
                ('GetClientRect', W.BOOL, [W.HWND, ctypes.POINTER(W.RECT)]),
                ('ClientToScreen', W.BOOL, [W.HWND, ctypes.POINTER(W.POINT)]),
                ('GetClipCursor', W.BOOL, [ctypes.POINTER(W.RECT)]), ('ClipCursor', W.BOOL, [ctypes.POINTER(W.RECT)]),
                ('GetCursorPos', W.BOOL, [ctypes.POINTER(W.POINT)]), ('SetCursorPos', W.BOOL, [ctypes.c_int, ctypes.c_int]),
                ('GetAsyncKeyState', ctypes.c_short, [ctypes.c_int]), ('GetSystemMetrics', ctypes.c_int, [ctypes.c_int]),
                ('AttachThreadInput', W.BOOL, [W.DWORD, W.DWORD, W.BOOL]), ('EnumWindows', W.BOOL, [self.EACH, W.LPARAM]),
                ('SetWindowPos', W.BOOL, [W.HWND, W.HWND] + [ctypes.c_int] * 4 + [W.UINT]),
                ('SetWinEventHook', W.HANDLE, [W.DWORD, W.DWORD, W.HMODULE, self.HOOK, W.DWORD, W.DWORD, W.DWORD]),
                ('UnhookWinEvent', W.BOOL, [W.HANDLE]),
                ('MsgWaitForMultipleObjects', W.DWORD, [W.DWORD, ctypes.c_void_p, W.BOOL, W.DWORD, W.DWORD]),
                ('PeekMessageW', W.BOOL, [ctypes.POINTER(W.MSG), W.HWND, W.UINT, W.UINT, W.UINT]),
                ('DispatchMessageW', ctypes.c_ssize_t, [ctypes.POINTER(W.MSG)])):
            call = getattr(user, name)
            call.restype, call.argtypes = result, arguments
        for name, result, arguments in (
                ('OpenProcess', W.HANDLE, [W.DWORD, W.BOOL, W.DWORD]), ('CloseHandle', W.BOOL, [W.HANDLE]),
                ('SetPriorityClass', W.BOOL, [W.HANDLE, W.DWORD]), ('GetCurrentThreadId', W.DWORD, []),
                ('GetTickCount', W.DWORD, []),
                ('QueryFullProcessImageNameW', W.BOOL, [W.HANDLE, W.DWORD, W.LPWSTR, ctypes.POINTER(W.DWORD)])):
            call = getattr(kernel, name)
            call.restype, call.argtypes = result, arguments
        self.names = {}

    def process(self, window):
        pid = self.W.DWORD()
        self.user.GetWindowThreadProcessId(window, ctypes.byref(pid))
        return pid.value

    def kind(self, window):
        text = ctypes.create_unicode_buffer(128)
        self.user.GetClassNameW(window, text, 128)
        return text.value

    def is_x4(self, window):
        pid = self.process(window)
        if pid not in self.names:
            name, size = ctypes.create_unicode_buffer(1024), self.W.DWORD(1024)
            handle = self.kernel.OpenProcess(0x1000, False, pid)   # PROCESS_QUERY_LIMITED_INFORMATION
            if handle:
                self.kernel.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(size))
                self.kernel.CloseHandle(handle)
            self.names[pid] = os.path.basename(name.value).lower() == 'x4.exe'
        return self.names[pid]

    def front(self):
        return self.user.GetForegroundWindow()

    def usable(self, window):
        return bool(self.user.IsWindow(window) and self.user.IsWindowVisible(window) and not self.user.IsIconic(window))

    def ordinary(self, window):
        """A window a person works in: it can be seen, has a title and is no tool window."""
        return bool(self.usable(window) and self.user.GetWindowTextLengthW(window)
                    and not self.user.GetWindowLongW(window, -20) & 0x08000080)   # WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW

    def next_ordinary(self, window, own):
        while True:
            window = self.user.GetWindow(window, 2)   # GW_HWNDNEXT: the one below
            if not window:
                return None
            if self.ordinary(window) and self.process(window) not in own and self.kind(window) not in ('Progman', 'WorkerW'):
                return window

    def below(self, window, own):
        return self.next_ordinary(window, own)

    def covers_others(self, window, own):
        return self.next_ordinary(window, own) is not None

    def windows(self, own):
        found = []

        def each(window, _):
            if self.user.IsWindowVisible(window) and self.process(window) in own:
                found.append(window)
            return True
        if own:
            self.user.EnumWindows(self.EACH(each), 0)
        return found

    def sink(self, window):   # HWND_BOTTOM; NOSIZE | NOMOVE | NOACTIVATE | NOOWNERZORDER | ASYNCWINDOWPOS (a loading X4 answers late)
        self.user.SetWindowPos(window, 1, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010 | 0x0200 | 0x4000)

    def give_front(self, window):
        """Windows lets the thread that has the front pass it on: this thread joins its input for the call."""
        now = self.front()
        thread = self.user.GetWindowThreadProcessId(now, None) if now else 0
        me = self.kernel.GetCurrentThreadId()
        joined = bool(thread and self.user.AttachThreadInput(me, thread, True))
        try:
            return bool(self.user.SetForegroundWindow(window))
        finally:
            if joined:
                self.user.AttachThreadInput(me, thread, False)

    def cursor(self):
        at = self.W.POINT()
        return (at.x, at.y) if self.user.GetCursorPos(ctypes.byref(at)) else None

    def set_cursor(self, at):
        self.user.SetCursorPos(*at)

    def window_at(self, at):
        window = self.user.WindowFromPoint(self.W.POINT(*at))
        return self.user.GetAncestor(window, 2) if window else None   # GA_ROOT

    def free_cursor(self, own):
        """The mouse is held inside one of our windows: let go. Another program's hold stays."""
        held = self.W.RECT()
        if not self.user.GetClipCursor(ctypes.byref(held)):
            return
        for window in self.windows(own):
            area = self.client(window)
            if area and held.left >= area[0] - 1 and held.top >= area[1] - 1 and held.right <= area[2] + 1 and held.bottom <= area[3] + 1:
                self.user.ClipCursor(None)
                return

    def client(self, window):
        """The window's inside on the screen."""
        area, at = self.W.RECT(), self.W.POINT(0, 0)
        if not self.user.GetClientRect(window, ctypes.byref(area)) or not self.user.ClientToScreen(window, ctypes.byref(at)):
            return None
        return at.x, at.y, at.x + area.right, at.y + area.bottom

    def is_middle(self, at, own):
        for window in self.windows(own):
            area = self.client(window)
            if area and abs(at[0] - (area[0] + area[2]) // 2) <= 4 and abs(at[1] - (area[1] + area[3]) // 2) <= 4:
                return True
        return False

    def button_down(self):
        return any(self.user.GetAsyncKeyState(key) & 0x8000 for key in (1, 2, 4))

    def alt_tab_down(self):
        return bool(self.user.GetAsyncKeyState(0x12) & 0x8000 and self.user.GetAsyncKeyState(0x09) & 0x8001)

    def lower_priority(self, pid):
        handle = self.kernel.OpenProcess(0x0200, False, pid)   # PROCESS_SET_INFORMATION
        if not handle:
            return False
        done = bool(self.kernel.SetPriorityClass(handle, BELOW_NORMAL_PRIORITY_CLASS))
        self.kernel.CloseHandle(handle)
        return done

    def hidden_share(self, own):
        """The part of our windows other windows lie over (a grid of 8 x 8 points each); None: no window yet."""
        points = hidden = 0
        for window in self.windows(own):
            area = self.client(window)
            if not area or area[2] - area[0] < 320 or area[3] - area[1] < 200:
                continue
            for i in range(8):
                for j in range(8):
                    x = area[0] + (2 * i + 1) * (area[2] - area[0]) // 16
                    y = area[1] + (2 * j + 1) * (area[3] - area[1]) // 16
                    points += 1
                    top = self.window_at((x, y))
                    hidden += not top or self.process(top) not in own
        return hidden / points if points else None

    def listen(self, keeper):
        """The message loop: front changes as Windows tells them, a new window of ours as it shows, a look every LOOK_MS."""
        FOREGROUND, SHOW = 0x0003, 0x8002
        start = keeper.clock()
        ticks = self.kernel.GetTickCount()

        def told(_hook, event, window, thing, _child, _thread, at):
            try:
                if event == FOREGROUND:
                    keeper.front(window, start + ((at - ticks) & 0xffffffff) / 1000.0)   # Windows' count: 16 ms steps
                elif thing == 0 and window and not keeper.chosen:   # OBJID_WINDOW
                    own = keeper.own()
                    if self.process(window) in own and self.user.GetAncestor(window, 2) == window:
                        keeper.sink(own)
            except Exception:   # noqa: BLE001 - a window that went away between two calls
                pass
        call = self.HOOK(told)   # kept: Windows calls it from this thread's loop
        hooks = {0: self.user.SetWinEventHook(FOREGROUND, FOREGROUND, None, call, 0, 0, 0)}
        keeper.told = bool(hooks[0])
        message = self.W.MSG()
        try:
            while not keeper.ended.is_set():
                for pid in keeper.own() - set(hooks):   # only our own processes' windows
                    hooks[pid] = self.user.SetWinEventHook(SHOW, SHOW, None, call, pid, 0, 0)
                try:
                    keeper.look()
                except Exception:   # noqa: BLE001 - as above
                    pass
                until = time.monotonic() + LOOK_MS / 1000.0
                while (left := until - time.monotonic()) > 0:
                    self.user.MsgWaitForMultipleObjects(0, None, False, max(1, int(left * 1000)), 0x04FF)   # QS_ALLINPUT
                    while self.user.PeekMessageW(ctypes.byref(message), None, 0, 0, 1):
                        self.user.DispatchMessageW(ctypes.byref(message))
        finally:
            for hook in hooks.values():
                if hook:
                    self.user.UnhookWinEvent(hook)
        return bool(hooks[0])


# ---- the mixer ----

class Guid(ctypes.Structure):
    _fields_ = [('a', ctypes.c_uint32), ('b', ctypes.c_uint16), ('c', ctypes.c_uint16), ('d', ctypes.c_ubyte * 8)]

    @classmethod
    def of(cls, text):
        import uuid
        return cls.from_buffer_copy(uuid.UUID(text).bytes_le)


class Com:
    """A COM object by its table of functions (no package needed: the release's Python has none)."""

    def __init__(self, pointer):
        self.pointer = pointer

    def call(self, index, *arguments, types=()):
        table = ctypes.cast(self.pointer, ctypes.POINTER(ctypes.POINTER(ctypes.c_void_p))).contents
        function = ctypes.WINFUNCTYPE(ctypes.c_long, ctypes.c_void_p, *types)(table[index])
        return function(self.pointer, *arguments)

    def made(self, index, *arguments, types=()):
        out = ctypes.c_void_p()
        result = self.call(index, *arguments, ctypes.byref(out), types=(*types, ctypes.c_void_p))
        if result < 0 or not out.value:
            raise OSError(f'COM call {index}: {result & 0xffffffff:#x}')
        return Com(out)

    def number(self, index):
        out = ctypes.c_uint32()
        result = self.call(index, ctypes.byref(out), types=(ctypes.c_void_p,))
        if result < 0:
            raise OSError(f'COM call {index}: {result & 0xffffffff:#x}')
        return out.value

    def ask(self, guid):
        return self.made(0, ctypes.byref(guid), types=(ctypes.c_void_p,))

    def free(self):
        if self.pointer:
            self.call(2)
            self.pointer = None


DEVICES = '{BCDE0395-E52F-467C-8E3D-C4579291692E}'
IID_DEVICES = '{A95664D2-9614-4F35-A746-DE8DB63617E6}'
IID_SESSIONS = '{77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F}'
IID_SESSION = '{BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D}'
IID_VOLUME = '{87CE5498-68D6-44E5-9215-6DA47EF883D8}'


def sessions():
    """(process ID, its mute switch) of every program with sound on every active device; the caller frees the switches."""
    ole = ctypes.WinDLL('ole32')
    pointer = ctypes.c_void_p()
    result = ole.CoCreateInstance(ctypes.byref(Guid.of(DEVICES)), None, 23, ctypes.byref(Guid.of(IID_DEVICES)), ctypes.byref(pointer))
    if result < 0 or not pointer.value:
        raise OSError(f'no sound devices ({result & 0xffffffff:#x})')
    held = [Com(pointer)]
    out = []
    try:
        held.append(held[0].made(3, 0, 1, types=(ctypes.c_int, ctypes.c_int)))   # playing devices, active
        devices = held[1]
        for i in range(devices.number(3)):
            device = devices.made(4, i, types=(ctypes.c_uint,))
            held.append(device)
            try:
                manager = device.made(3, ctypes.byref(Guid.of(IID_SESSIONS)), 23, None, types=(ctypes.c_void_p, ctypes.c_uint32, ctypes.c_void_p))
            except OSError:
                continue   # a device that went away
            held.append(manager)
            listed = manager.made(5)
            held.append(listed)
            for j in range(listed.number(3)):
                plain = listed.made(4, j, types=(ctypes.c_int,))
                session = plain.ask(Guid.of(IID_SESSION))
                held += [plain, session]
                try:
                    pid = session.number(14)
                except OSError:
                    continue
                out.append((pid, session.ask(Guid.of(IID_VOLUME))))
        return out
    finally:
        for item in reversed(held):
            item.free()


class Muter(threading.Thread):
    """Mutes the processes of pids() in Windows' mixer as soon as each opens a sound device."""

    def __init__(self, pids, log, find=sessions):
        super().__init__(daemon=True, name='x4-background-mute')
        self.pids, self.log, self.find = pids, log, find
        self.ended = threading.Event()
        self.count, self.error = 0, None

    def run(self):
        try:
            if os.name == 'nt':
                ctypes.WinDLL('ole32').CoInitializeEx(None, 0)
            began = time.monotonic()
            while not self.ended.wait(0.4 if time.monotonic() - began < 180 else 1.0):
                self.look()
        except Exception as error:   # noqa: BLE001 - never the game's end
            self.error = f'{type(error).__name__}: {error}'
            self.log(f'background: X4 could not be muted ({self.error})')

    def look(self):
        own = {int(pid) for pid in self.pids()}
        try:
            found = self.find() if own else []
        except OSError as error:   # a device that is just being changed: the next look
            self.error = str(error)
            return
        self.error = None
        for pid, volume in found:
            if pid in own and not volume.number(6):   # GetMute, SetMute
                volume.call(5, 1, None, types=(ctypes.c_int, ctypes.c_void_p))
                self.count += 1
            volume.free()

    def stop(self):
        self.ended.set()
        if self.is_alive():
            self.join(timeout=5)

    def counts(self):
        return {'sessions': self.count, 'error': self.error}
