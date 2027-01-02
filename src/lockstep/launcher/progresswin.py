"""The progress window (progress.py writes what it shows): a window of the launcher's own, drawn with Windows' GDI
through ctypes (the release's embedded Python has no Tk), in a process of its own so that it lives on while X4 and the
launcher's rounds come and go.

    pythonw progresswin.py --file <progress-K.json> --owner <launcher pid>
    python progresswin.py --file <json> --shot out.png [--compact]       one picture of a state, no window (tests, docs)
    python progresswin.py --file <json> --offscreen --shots DIR          the real window, placed off every screen; a
                                                                         picture of it at every new state (simulation)

What it does: on top of X4 (never activated: it takes neither the keyboard nor the mouse focus from X4 or anything
else; clicks reach it without making it the active window), in the middle of the screen X4 was on, at that screen's
scale. It is not forced over other programs: when the player brings another program to the front, the window goes
just behind it (z_action); it comes up again over X4, and once at every new state that needs the player's answer
(attention_key). The player can drag it by its body anywhere (its place is kept in <repo>/.local/progress-window.json
for the next start; a place on a screen that is gone falls back to the default) and minimize it (the _ control: a
taskbar button while minimized; a click on it brings the window back; progress alone does not, a state that needs an
answer does). While a wait runs it has no x (closing it would not stop the wait; the _ puts it away). While X4's own window is up it shrinks to a banner at the top of that screen (X4's menu and load screen
stay usable); a first game's wait (not a restart) steps aside completely then (its page shows the same). It closes by
itself when the file says the game runs (done) or the wait ended (closed), when the player closes it (the x), when a
failure has been shown long enough (keep_s), and when the launcher is gone while X4 runs (it never covers a running game).
Standard library only: it must run from the release's python folder without the launcher's package.
"""
import argparse
import ctypes
from ctypes import wintypes as W
import json
import os
from pathlib import Path
import struct
import sys
import time
import zlib

POLL_MS = 100           # the animation's step; the file is read every READ_EVERY steps
READ_EVERY = 4
AWAY = -32000           # off every screen: where the window is made and where its first picture is painted
AHEAD_S = 0.04          # Windows takes a painted picture over with its next one of the screen (60 Hz: 17 ms)
STALE_GONE_S = 10       # the file missing this long: the launcher removed it, nothing to show

# colours (0xRRGGBB)
BG = 0x10151B
CARD_BG = 0x151C24
PANEL = 0x18202A
BORDER = 0x2E3B4A
BAR_BORDER = 0x344354
ACCENT = 0x2F9BE0
ACCENT_LIGHT = 0x7CC4F2
TEXT = 0xF2F5F8
DIM = 0xA9B4C0
FAINT = 0x5A6673
GOOD = 0x3ECF8E
WARN = 0xF0B429
BAD = 0xE5484D
BAD_BG = 0x3A1D21
BAR_BG = 0x222C37

WIDTH = 900             # logical pixels (96 dpi) of the large window
COMPACT_WIDTH = 1000
PAD = 34

PLAYER_STATES = {'you': ('this PC', ACCENT_LIGHT), 'away': ('restarting too', DIM), 'back': ('back', GOOD), 'in': ('in the game', GOOD), 'waiting': ('not back yet', WARN),
                 'loading': ('still loading', WARN), 'loaded': ('loaded', GOOD), 'dropped': ('did not load in time', WARN)}


# ---- Win32 ----
user32 = gdi32 = kernel32 = None
LRESULT = ctypes.c_ssize_t
if sys.platform == 'win32':
    user32 = ctypes.WinDLL('user32', use_last_error=True)
    gdi32 = ctypes.WinDLL('gdi32')
    kernel32 = ctypes.WinDLL('kernel32')
    WNDPROC = ctypes.WINFUNCTYPE(LRESULT, W.HWND, W.UINT, W.WPARAM, W.LPARAM)
    ENUMPROC = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)

    class WNDCLASSEXW(ctypes.Structure):
        _fields_ = [('cbSize', W.UINT), ('style', W.UINT), ('lpfnWndProc', WNDPROC), ('cbClsExtra', ctypes.c_int),
                    ('cbWndExtra', ctypes.c_int), ('hInstance', W.HINSTANCE), ('hIcon', W.HICON), ('hCursor', W.HANDLE),
                    ('hbrBackground', W.HBRUSH), ('lpszMenuName', W.LPCWSTR), ('lpszClassName', W.LPCWSTR),
                    ('hIconSm', W.HICON)]

    class PAINTSTRUCT(ctypes.Structure):
        _fields_ = [('hdc', W.HDC), ('fErase', W.BOOL), ('rcPaint', W.RECT), ('fRestore', W.BOOL),
                    ('fIncUpdate', W.BOOL), ('rgbReserved', ctypes.c_byte * 32)]

    class MONITORINFO(ctypes.Structure):
        _fields_ = [('cbSize', W.DWORD), ('rcMonitor', W.RECT), ('rcWork', W.RECT), ('dwFlags', W.DWORD)]

    class BITMAPINFOHEADER(ctypes.Structure):
        _fields_ = [('biSize', W.DWORD), ('biWidth', W.LONG), ('biHeight', W.LONG), ('biPlanes', W.WORD),
                    ('biBitCount', W.WORD), ('biCompression', W.DWORD), ('biSizeImage', W.DWORD),
                    ('biXPelsPerMeter', W.LONG), ('biYPelsPerMeter', W.LONG), ('biClrUsed', W.DWORD),
                    ('biClrImportant', W.DWORD)]

    user32.DefWindowProcW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPARAM]
    user32.DefWindowProcW.restype = LRESULT
    user32.CreateWindowExW.argtypes = [W.DWORD, W.LPCWSTR, W.LPCWSTR, W.DWORD, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                                       ctypes.c_int, W.HWND, W.HMENU, W.HINSTANCE, W.LPVOID]
    user32.CreateWindowExW.restype = W.HWND
    user32.RegisterClassExW.argtypes = [ctypes.POINTER(WNDCLASSEXW)]
    user32.RegisterClassExW.restype = W.ATOM
    user32.SetWindowPos.argtypes = [W.HWND, W.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.UINT]
    user32.ShowWindow.argtypes = [W.HWND, ctypes.c_int]
    user32.SetTimer.argtypes = [W.HWND, ctypes.c_size_t, W.UINT, W.LPVOID]
    user32.SetTimer.restype = ctypes.c_size_t
    user32.GetMessageW.argtypes = [ctypes.POINTER(W.MSG), W.HWND, W.UINT, W.UINT]
    user32.TranslateMessage.argtypes = [ctypes.POINTER(W.MSG)]
    user32.DispatchMessageW.argtypes = [ctypes.POINTER(W.MSG)]
    user32.DispatchMessageW.restype = LRESULT
    user32.BeginPaint.argtypes = [W.HWND, ctypes.POINTER(PAINTSTRUCT)]
    user32.BeginPaint.restype = W.HDC
    user32.EndPaint.argtypes = [W.HWND, ctypes.POINTER(PAINTSTRUCT)]
    user32.InvalidateRect.argtypes = [W.HWND, W.LPVOID, W.BOOL]
    user32.UpdateWindow.argtypes = [W.HWND]
    user32.MoveWindow.argtypes = [W.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.BOOL]
    user32.GetDC.argtypes = [W.HWND]
    user32.GetDC.restype = W.HDC
    user32.ReleaseDC.argtypes = [W.HWND, W.HDC]
    user32.DrawTextW.argtypes = [W.HDC, W.LPCWSTR, ctypes.c_int, ctypes.POINTER(W.RECT), W.UINT]
    user32.FillRect.argtypes = [W.HDC, ctypes.POINTER(W.RECT), W.HBRUSH]
    user32.EnumWindows.argtypes = [ENUMPROC, W.LPARAM]
    user32.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
    user32.IsWindowVisible.argtypes = [W.HWND]
    user32.IsIconic.argtypes = [W.HWND]
    user32.GetWindow.argtypes = [W.HWND, W.UINT]
    user32.GetWindow.restype = W.HWND
    user32.GetWindowRect.argtypes = [W.HWND, ctypes.POINTER(W.RECT)]
    user32.GetClassNameW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
    user32.GetWindowLongW.argtypes = [W.HWND, ctypes.c_int]
    user32.SetWindowLongW.argtypes = [W.HWND, ctypes.c_int, ctypes.c_long]
    user32.SetWindowTextW.argtypes = [W.HWND, W.LPCWSTR]
    user32.GetForegroundWindow.restype = W.HWND
    user32.IsWindow.argtypes = [W.HWND]
    user32.SetCapture.argtypes = [W.HWND]
    user32.SetCapture.restype = W.HWND
    MONITORENUMPROC = ctypes.WINFUNCTYPE(W.BOOL, W.HMONITOR, W.HDC, ctypes.POINTER(W.RECT), W.LPARAM)
    user32.EnumDisplayMonitors.argtypes = [W.HDC, ctypes.POINTER(W.RECT), MONITORENUMPROC, W.LPARAM]
    WINEVENTPROC = ctypes.WINFUNCTYPE(None, W.HANDLE, W.DWORD, W.HWND, W.LONG, W.LONG, W.DWORD, W.DWORD)
    user32.SetWinEventHook.argtypes = [W.DWORD, W.DWORD, W.HMODULE, WINEVENTPROC, W.DWORD, W.DWORD, W.DWORD]
    user32.SetWinEventHook.restype = W.HANDLE
    user32.UnhookWinEvent.argtypes = [W.HANDLE]
    kernel32.QueryFullProcessImageNameW.argtypes = [W.HANDLE, W.DWORD, W.LPWSTR, ctypes.POINTER(W.DWORD)]
    user32.MonitorFromWindow.argtypes = [W.HWND, W.DWORD]
    user32.MonitorFromWindow.restype = W.HMONITOR
    user32.MonitorFromPoint.argtypes = [W.POINT, W.DWORD]
    user32.MonitorFromPoint.restype = W.HMONITOR
    user32.MonitorFromRect.argtypes = [ctypes.POINTER(W.RECT), W.DWORD]
    user32.MonitorFromRect.restype = W.HMONITOR
    user32.GetMonitorInfoW.argtypes = [W.HMONITOR, ctypes.POINTER(MONITORINFO)]
    user32.PrintWindow.argtypes = [W.HWND, W.HDC, W.UINT]
    user32.LoadCursorW.argtypes = [W.HINSTANCE, W.LPVOID]
    user32.LoadCursorW.restype = W.HANDLE
    user32.DestroyWindow.argtypes = [W.HWND]
    user32.PostQuitMessage.argtypes = [ctypes.c_int]
    gdi32.CreateCompatibleDC.argtypes = [W.HDC]
    gdi32.CreateCompatibleDC.restype = W.HDC
    gdi32.CreateDIBSection.argtypes = [W.HDC, W.LPVOID, W.UINT, ctypes.POINTER(ctypes.c_void_p), W.HANDLE, W.DWORD]
    gdi32.CreateDIBSection.restype = W.HBITMAP
    gdi32.SelectObject.argtypes = [W.HDC, W.HGDIOBJ]
    gdi32.SelectObject.restype = W.HGDIOBJ
    gdi32.DeleteObject.argtypes = [W.HGDIOBJ]
    gdi32.DeleteDC.argtypes = [W.HDC]
    gdi32.BitBlt.argtypes = [W.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.HDC, ctypes.c_int,
                             ctypes.c_int, W.DWORD]
    gdi32.CreateSolidBrush.argtypes = [W.COLORREF]
    gdi32.CreateSolidBrush.restype = W.HBRUSH
    gdi32.CreatePen.argtypes = [ctypes.c_int, ctypes.c_int, W.COLORREF]
    gdi32.CreatePen.restype = W.HPEN
    gdi32.CreateFontW.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.DWORD, W.DWORD,
                                  W.DWORD, W.DWORD, W.DWORD, W.DWORD, W.DWORD, W.DWORD, W.LPCWSTR]
    gdi32.CreateFontW.restype = W.HFONT
    gdi32.SetTextColor.argtypes = [W.HDC, W.COLORREF]
    gdi32.SetBkMode.argtypes = [W.HDC, ctypes.c_int]
    gdi32.RoundRect.argtypes = [W.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int]
    gdi32.Ellipse.argtypes = [W.HDC, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int]
    gdi32.MoveToEx.argtypes = [W.HDC, ctypes.c_int, ctypes.c_int, W.LPVOID]
    gdi32.LineTo.argtypes = [W.HDC, ctypes.c_int, ctypes.c_int]
    gdi32.GetStockObject.argtypes = [ctypes.c_int]
    gdi32.GetStockObject.restype = W.HGDIOBJ
    kernel32.OpenProcess.argtypes = [W.DWORD, W.BOOL, W.DWORD]
    kernel32.OpenProcess.restype = W.HANDLE
    kernel32.GetExitCodeProcess.argtypes = [W.HANDLE, ctypes.POINTER(W.DWORD)]
    kernel32.CloseHandle.argtypes = [W.HANDLE]
    kernel32.GetModuleHandleW.argtypes = [W.LPCWSTR]
    kernel32.GetModuleHandleW.restype = W.HMODULE

WM_DESTROY, WM_PAINT, WM_TIMER = 0x0002, 0x000F, 0x0113
WM_MOUSEACTIVATE, WM_LBUTTONUP, WM_PRINTCLIENT, WM_NCHITTEST = 0x0021, 0x0202, 0x0318, 0x0084
WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_CAPTURECHANGED, WM_SYSCOMMAND, WM_SIZE = 0x0201, 0x0200, 0x0215, 0x0112, 0x0005
MA_NOACTIVATE = 3
SC_MINIMIZE, SC_RESTORE = 0xF020, 0xF120
SIZE_RESTORED, SIZE_MINIMIZED = 0, 1
WS_POPUP, WS_MINIMIZEBOX = 0x80000000, 0x00020000
WS_EX_TOPMOST, WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, WS_EX_APPWINDOW = 0x00000008, 0x00000080, 0x08000000, 0x00040000
GWL_EXSTYLE = -20
SWP_NOACTIVATE, SWP_SHOWWINDOW, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER = 0x0010, 0x0040, 0x0002, 0x0001, 0x0004
SW_HIDE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE = 0, 7, 4
HWND_TOPMOST = -1
EVENT_SYSTEM_FOREGROUND = 0x0003
DRAG_PX = 4             # logical pixels the pointer moves before a press on the window's body is a drag, not a click
DT_LEFT, DT_RIGHT, DT_CENTER, DT_VCENTER = 0x0, 0x2, 0x1, 0x4
DT_WORDBREAK, DT_SINGLELINE, DT_CALCRECT, DT_NOPREFIX, DT_END_ELLIPSIS = 0x10, 0x20, 0x400, 0x800, 0x8000
SRCCOPY = 0x00CC0020
PW_RENDERFULLCONTENT = 2


def rgb(colour):
    """0xRRGGBB as a COLORREF (0x00BBGGRR)."""
    return ((colour & 0xFF) << 16) | (colour & 0xFF00) | ((colour >> 16) & 0xFF)


def mix(a, b, t):
    out = 0
    for shift in (16, 8, 0):
        x, y = (a >> shift) & 0xFF, (b >> shift) & 0xFF
        out |= int(round(x + (y - x) * t)) << shift
    return out


MOD_NAME = "Silver's Multiplayer Mod"   # modname.MOD_NAME once more: this program imports nothing of the launcher's package

# ---- the installed version (owner 19 Dec: shown quietly beside the name, never a line of its own) ----
# HKCU: one value per installed kit, its install folder = its version (tools/make_playtest_msi.py KIT_VERSION_KEY)
VERSION_KEY = 'Software' + chr(92) + 'X4 Online' + chr(92) + 'Kits'


def registry_values(key):
    """The (name, data) pairs of an HKCU key; OSError when it is not there."""
    import winreg
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as handle:
        out = []
        while True:
            try:
                name, data, _kind = winreg.EnumValue(handle, len(out))
            except OSError:
                return out
            out.append((name, data))


def kit_version(script=None, values=None):
    """The version the installer put into the kit this window runs from ('0.27.2.2'): its value under VERSION_KEY, named
    by the install folder (<kit>/repo/src/lockstep/launcher/progresswin.py). None for a dev tree, a kit no installer put
    there, or no registry. script, values: a test's stand-ins for this file and the key's (name, data) pairs."""
    here = Path(script or __file__).resolve()
    if len(here.parents) < 5 or here.parents[3].name != 'repo':
        return None
    want = os.path.normcase(os.path.normpath(str(here.parents[4])))
    try:
        pairs = list(registry_values(VERSION_KEY) if values is None else values)
    except (OSError, ImportError):
        return None
    for name, data in pairs:
        if not (isinstance(name, str) and isinstance(data, str) and name.strip()):
            continue
        version = data.strip()
        if (os.path.normcase(os.path.normpath(name)) == want and 0 < len(version) <= 23
                and all(part.isdigit() for part in version.split('.'))):
            return version
    return None


# ---- what a state says (pure: tests read it without a window) ----
def short_title(snap):
    if snap.get('failure'):
        return snap['failure'].get('title') or 'This did not work.'
    if snap.get('restart'):
        return snap.get('short') or 'Out of sync: the game is restarting for everyone'
    return snap.get('title') or MOD_NAME


def status_line(snap):
    """'<time left> · <time so far>' (or the failure's word)."""
    if snap.get('state') == 'failed':
        return f"Stopped after {snap.get('elapsed', '')}" if snap.get('elapsed') else 'Stopped'
    parts = [snap.get('loads') and snap.get('rest') or snap.get('left') or '']   # the rows below say whom everyone waits for
    if snap.get('elapsed'):
        parts.append(f"{snap['elapsed']} so far")
    return '  ·  '.join(part for part in parts if part)


def percent(fraction):
    return f'{int(max(0.0, min(1.0, float(fraction or 0.0))) * 100)} %'


def bad(snap):
    """Drawn as a failure (red): a failed wait that is not a calm word for the player (tone 'info')."""
    return snap.get('state') == 'failed' and (snap.get('failure') or {}).get('tone') != 'info'


def lost_launcher(snap):
    """The state when the launcher went away before the game was back."""
    out = dict(snap)
    out['state'] = 'failed'
    start = snap.get('kind') in ('launch', 'page')
    again = 'its icon on the desktop' if snap.get('shop') == 'gog' else 'Play in Steam, then Multiplayer'
    out['failure'] = {'title': f'{MOD_NAME} stopped before X4 was ready.' if start else
                      f'{MOD_NAME} stopped before the game was back.',
                      'lines': ['The launcher is not running any more.'],
                      'help': list((snap.get('failure') or {}).get('help') or [
                          f'Click the "{MOD_NAME}" icon again (on the desktop or in the Start menu).'
                          if start else
                          f'Open {MOD_NAME} again ({again}) and choose "Continue a game".'])}
    out['steps'] = [dict(step, state='failed' if step.get('state') == 'now' else step.get('state')) for step in snap.get('steps') or ()]
    if start:
        out['keep_s'] = 0   # X4 Online's own start: nothing else says it, so it stays until the player closes it
    return out


# ---- drawing ----
class Canvas:
    """GDI drawing on one DC at a scale (logical pixels * scale)."""

    def __init__(self, hdc, scale):
        self.hdc = hdc
        self.scale = scale
        self.fonts = {}
        self.objects = []
        gdi32.SetBkMode(hdc, 1)   # TRANSPARENT

    def s(self, value):
        return int(round(value * self.scale))

    def font(self, size, bold=False):
        key = (size, bold)
        if key not in self.fonts:
            self.fonts[key] = gdi32.CreateFontW(-self.s(size), 0, 0, 0, 700 if bold else 400, 0, 0, 0, 1, 0, 0, 5, 0,
                                                'Segoe UI')
        return self.fonts[key]

    def brush(self, colour):
        handle = gdi32.CreateSolidBrush(rgb(colour))
        self.objects.append(handle)
        return handle

    def pen(self, colour, width=1):
        handle = gdi32.CreatePen(0, max(1, self.s(width)), rgb(colour))
        self.objects.append(handle)
        return handle

    def fill(self, x, y, w, h, colour):
        rect = W.RECT(self.s(x), self.s(y), self.s(x + w), self.s(y + h))
        user32.FillRect(self.hdc, ctypes.byref(rect), self.brush(colour))

    def round_rect(self, x, y, w, h, radius, colour, border=None):
        old_brush = gdi32.SelectObject(self.hdc, self.brush(colour))
        old_pen = gdi32.SelectObject(self.hdc, self.pen(border if border is not None else colour))
        gdi32.RoundRect(self.hdc, self.s(x), self.s(y), self.s(x + w), self.s(y + h), self.s(radius * 2), self.s(radius * 2))
        gdi32.SelectObject(self.hdc, old_brush)
        gdi32.SelectObject(self.hdc, old_pen)

    def circle(self, cx, cy, r, colour, ring=None, ring_width=2):
        old_brush = gdi32.SelectObject(self.hdc, self.brush(colour) if colour is not None else gdi32.GetStockObject(5))
        old_pen = gdi32.SelectObject(self.hdc, self.pen(ring if ring is not None else colour, ring_width))
        gdi32.Ellipse(self.hdc, self.s(cx - r), self.s(cy - r), self.s(cx + r), self.s(cy + r))
        gdi32.SelectObject(self.hdc, old_brush)
        gdi32.SelectObject(self.hdc, old_pen)

    def lines(self, points, colour, width=2):
        old_pen = gdi32.SelectObject(self.hdc, self.pen(colour, width))
        gdi32.MoveToEx(self.hdc, self.s(points[0][0]), self.s(points[0][1]), None)
        for x, y in points[1:]:
            gdi32.LineTo(self.hdc, self.s(x), self.s(y))
        gdi32.SelectObject(self.hdc, old_pen)

    def text(self, x, y, w, text, size, colour, bold=False, wrap=True, align=DT_LEFT, h=None):
        """Draws text in a box w wide from y; returns the height used (logical pixels)."""
        if not text:
            return 0
        old = gdi32.SelectObject(self.hdc, self.font(size, bold))
        gdi32.SetTextColor(self.hdc, rgb(colour))
        flags = DT_NOPREFIX | align | (DT_WORDBREAK if wrap else DT_SINGLELINE | DT_END_ELLIPSIS)
        rect = W.RECT(self.s(x), self.s(y), self.s(x + w), self.s(y + (h or 2000)))
        user32.DrawTextW(self.hdc, text, -1, ctypes.byref(rect), flags | DT_CALCRECT)
        height = rect.bottom - rect.top
        rect = W.RECT(self.s(x), self.s(y), self.s(x + w), self.s(y) + (self.s(h) if h else height))
        user32.DrawTextW(self.hdc, text, -1, ctypes.byref(rect), flags | (DT_VCENTER | DT_SINGLELINE if h and not wrap else 0))
        gdi32.SelectObject(self.hdc, old)
        return (h if h else height / self.scale)

    def close(self):
        for handle in list(self.fonts.values()) + self.objects:
            gdi32.DeleteObject(handle)
        self.fonts.clear()
        self.objects.clear()


def close_box(width, compact):
    """The x's rectangle (logical pixels): x, y, w, h."""
    return (width - 46, 10 if compact else 14, 34, 34)


def closable(snap):
    """The x is offered when the wait is over (a failure, a word for the player): while a wait runs, closing the window
    would not stop it, so there is no x then (the _ puts the window away; owner 14 Dec: no close that looks like it
    cancels a load)."""
    return (snap or {}).get('state') != 'active'


def controls(snap, width, compact):
    """The window's controls at the top right, right to left: [(name, (x, y, w, h))] in logical pixels."""
    x, y, w, h = close_box(width, compact)
    out = []
    if closable(snap):
        out.append(('close', (x, y, w, h)))
        x -= w + 6
    out.append(('minimize', (x, y, w, h)))
    port = (snap or {}).get('map_port')
    if type(port) is int and 1024 <= port <= 65535 and snap.get('state') == 'active':
        out.append(('webmap', (x - 110, y, 104, h)))
    return out


def hit_control(snap, width, compact, x, y, scale):
    for name, (bx, by, bw, bh) in controls(snap, width, compact):
        if bx * scale <= x <= (bx + bw) * scale and by * scale <= y <= (by + bh) * scale:
            return name
    return None


def draw_close(c, width, compact, hover=False):
    x, y, w, h = close_box(width, compact)
    c.round_rect(x, y, w, h, 6, PANEL if hover else CARD_BG, BORDER)
    m = 11
    c.lines([(x + m, y + m), (x + w - m, y + h - m)], DIM, 2)
    c.lines([(x + w - m, y + m), (x + m, y + h - m)], DIM, 2)


def draw_controls(c, snap, width, compact):
    for name, (x, y, w, h) in controls(snap, width, compact):
        if name == 'close':
            draw_close(c, width, compact)
        elif name == 'webmap':
            c.round_rect(x, y, w, h, 6, CARD_BG, BORDER)
            c.text(x, y + 6, w, 'Open map', 14, ACCENT_LIGHT, bold=True, wrap=False, align=DT_CENTER, h=22)
        else:
            c.round_rect(x, y, w, h, 6, CARD_BG, BORDER)
            m = 11
            c.lines([(x + m, y + h - m + 1), (x + w - m, y + h - m + 1)], DIM, 2)
    return len(controls(snap, width, compact))


def draw_bar(c, x, y, w, h, fraction, anim, failed=False, colour=None):
    radius = h / 2.0 if h <= 22 else 8
    c.round_rect(x, y, w, h, radius, BAR_BG, BAR_BORDER)
    filled = max(0.0, min(1.0, fraction)) * w
    if filled >= 2:
        colour = colour or (BAD if failed else ACCENT)
        fill_w = max(filled, h * 0.85)
        c.round_rect(x, y, fill_w, h, radius, colour)
        inset = max(radius, 5.0)
        if not failed and fill_w > inset * 2 + 6:   # subtle top-edge sheen strictly inside rounded ends
            c.fill(x + inset, y + 2, fill_w - inset * 2, 2, mix(colour, ACCENT_LIGHT, 0.35))
        if not failed and fill_w > inset * 2 + 24:   # smooth inset shimmer pill clamped inside the filled track
            band = min(68.0, (fill_w - inset * 2) * 0.45)
            span = fill_w - inset * 2
            pos = (anim * 7.5) % (span + band) - band
            left = max(x + inset, x + inset + pos)
            right = min(x + fill_w - inset, x + inset + pos + band)
            if right - left >= 6:
                shimmer_h = max(4, h - 8)
                c.round_rect(left, y + (h - shimmer_h) / 2.0, right - left, shimmer_h, shimmer_h / 2.0,
                             mix(colour, ACCENT_LIGHT, 0.42))


def draw_marker(c, cx, cy, state, anim):
    r = 10
    if state == 'done':
        c.circle(cx, cy, r, GOOD)
        c.lines([(cx - 5, cy), (cx - 1.5, cy + 4), (cx + 5.5, cy - 4)], BG, 2.4)
    elif state == 'now':
        c.circle(cx, cy, r, CARD_BG, ACCENT, 2.4)
        pulse = 3.5 + 1.8 * abs(((anim % 20) / 10.0) - 1.0)
        c.circle(cx, cy, pulse, ACCENT)
    elif state == 'failed':
        c.circle(cx, cy, r, BAD)
        c.lines([(cx - 4.5, cy - 4.5), (cx + 4.5, cy + 4.5)], BG, 2.4)
        c.lines([(cx + 4.5, cy - 4.5), (cx - 4.5, cy + 4.5)], BG, 2.4)
    else:
        c.circle(cx, cy, r - 1, CARD_BG, FAINT, 1.8)


def draw_resync_strip(c, x, y, w, text, compact=False):
    """Compact tinted callout strip for the live resync phase line."""
    size = 14 if compact else 15
    pad_y = 5 if compact else 7
    text_h = measure(c, w - 26, text, size, bold=True)
    h = max(24 if compact else 30, text_h + pad_y * 2)
    c.round_rect(x, y, w, h, 6, CARD_BG, BORDER)
    c.fill(x + 1, y + 4, 3, h - 8, ACCENT)
    c.text(x + 14, y + pad_y, w - 26, text, size, ACCENT_LIGHT, bold=True, wrap=not compact, h=None if not compact else h - pad_y * 2)
    return h


def paint_large(c, snap, anim, shown_fraction, width=WIDTH):
    """The window in the middle of the screen; returns its height (logical pixels)."""
    failed = bad(snap)
    inner = width - 2 * PAD
    c.fill(0, 0, width, 4, BAD if failed else ACCENT)
    y = 20
    name = MOD_NAME.upper()
    c.text(PAD, y, inner, name, 12, ACCENT_LIGHT if not failed else BAD, bold=True, wrap=False)
    if snap.get('version'):   # the installed version, small, beside the name (not a line of its own)
        c.text(PAD + measure_line(c, name, 12, True) + 8, y, 160, str(snap['version']), 12, DIM, wrap=False)
    draw_controls(c, snap, width, False)
    y += 24
    title = snap.get('title') or MOD_NAME
    y += c.text(PAD, y, inner - 84, title, 25, TEXT, bold=True)
    if snap.get('sub'):
        y += 6
        y += c.text(PAD, y, inner, snap['sub'], 15, DIM)
    if snap.get('resync') and not snap.get('failure'):   # a resync's phase and its seconds (progress.Feed.resync_line)
        y += 10
        y += draw_resync_strip(c, PAD, y, inner, snap['resync'], compact=False)
    if snap.get('starts'):
        y += 6
        y += c.text(PAD, y, inner, snap['starts'], 14, DIM, bold=False)
    if snap.get('state') == 'info':
        return paint_info(c, snap, y, width, inner)
    y += 18
    bar_w = inner - 74
    bar_h = 20
    draw_bar(c, PAD, y, bar_w, bar_h, shown_fraction, anim, failed)
    c.text(PAD + bar_w + 10, y - 2, 64, percent(shown_fraction), 16, TEXT, bold=True, wrap=False, align=DT_RIGHT, h=bar_h + 4)
    y += bar_h + 14
    failure = snap.get('failure')
    if failure:
        y = paint_failure(c, PAD, y, inner, failure)
        if snap.get('state') == 'failed':
            y = paint_buttons(c, snap, y + 14, inner)
    else:
        step_label = snap.get('step_label') or ''
        right_status = status_line(snap)
        status_w = min(inner * 0.44, measure_line(c, right_status, 14) + 12) if right_status else 0
        if right_status:
            c.text(PAD + inner - status_w, y + 3, status_w, right_status, 14, DIM, wrap=False, align=DT_RIGHT, h=24)
        y += c.text(PAD, y, inner - (status_w + 12 if status_w else 0), step_label, 20, TEXT, bold=True)
        if snap.get('detail'):
            y += 3
            y += c.text(PAD, y, inner, snap['detail'], 15, DIM)
        if snap.get('note'):
            y += 6
            y += c.text(PAD, y, inner, snap['note'], 15, WARN, bold=True)
        if snap.get('ask'):   # one way on for the player (progress.LOAD_HANGS)
            y = paint_buttons(c, snap, y + 14, inner)
    y += 16
    loads = snap.get('loads') if not failure else None
    steps = list(snap.get('steps') or ())
    players = list(snap.get('players') or ()) if not loads else []
    if steps or players:
        card_pad_x, card_pad_y = 18, 14
        card_inner = inner - 2 * card_pad_x
        left_w = card_inner * 0.54 if players else card_inner
        steps_h = (22 + len(steps) * 30) if steps else 0
        players_h = (22 + len(players) * 44) if players else 0
        card_h = max(steps_h, players_h) + card_pad_y * 2 - 4
        c.round_rect(PAD, y, inner, card_h, 8, CARD_BG, BORDER)
        cy = y + card_pad_y
        if steps:
            c.text(PAD + card_pad_x, cy, left_w, 'STEPS', 11, FAINT, bold=True, wrap=False)
            row_y = cy + 22
            # vertical connector rails between step circles
            for idx in range(len(steps) - 1):
                rail_col = GOOD if steps[idx].get('state') == 'done' else BORDER
                rx = PAD + card_pad_x + 11
                c.lines([(rx, row_y + idx * 30 + 21), (rx, row_y + (idx + 1) * 30 + 2)], rail_col, 2)
            for step in steps:
                state = step.get('state')
                draw_marker(c, PAD + card_pad_x + 11, row_y + 11, state, anim)
                colour = TEXT if state in ('now', 'failed') else (DIM if state == 'done' else FAINT)
                c.text(PAD + card_pad_x + 32, row_y, left_w - 36, step.get('label') or '', 16, colour,
                       bold=state == 'now', wrap=False, h=22)
                row_y += 30
        if players:
            div_x = PAD + card_pad_x + left_w + 8
            c.fill(div_x, y + 12, 1, card_h - 24, BORDER)
            px = div_x + 16
            pw = PAD + inner - card_pad_x - px
            c.text(px, cy, pw, 'PLAYERS', 11, FAINT, bold=True, wrap=False)
            prow = cy + 22
            for player in players:
                word, colour = PLAYER_STATES.get(player.get('state'), (player.get('state') or '', DIM))
                c.circle(px + 7, prow + 11, 5, colour)
                c.text(px + 20, prow, pw - 20, player.get('name') or '', 16, TEXT, bold=bool(player.get('you')),
                       wrap=False, h=22)
                c.text(px + 20, prow + 20, pw - 20, word, 13, colour, wrap=False, h=18)
                prow += 44
        y += card_h + 12
    if loads:
        card_pad_x, card_pad_y = 18, 14
        card_inner = inner - 2 * card_pad_x
        head_text = loads.get('head') or ''
        head_h = (measure(c, card_inner, head_text, 16, bold=True) + 8) if head_text else 0
        rows_h = len(loads.get('rows') or ()) * 28
        load_card_h = card_pad_y * 2 + 20 + head_h + rows_h
        c.round_rect(PAD, y, inner, load_card_h, 8, CARD_BG, BORDER)
        c.text(PAD + card_pad_x, y + card_pad_y, card_inner, "EVERY PLAYER'S LOAD", 11, FAINT, bold=True, wrap=False)
        paint_loads(c, loads, PAD + card_pad_x, y + card_pad_y + 20, card_inner, 15)
        y += load_card_h + 8
    return paint_details(c, snap, y, inner) + 16


CHOOSE_LABEL = 'Choose the X4 folder...'


def failure_buttons(snap):
    """The buttons under a failure (a way on, always): "Choose the X4 folder..." when X4 was not found, "Try again"
    (the installed X4 Online icon, as a click on it) for X4 Online's own start, and "Close". [(label, action)]. A wait
    that goes on may have one of its own ('ask': progress.LOAD_HANGS)."""
    failure = snap.get('failure') or {}
    ask = snap.get('ask')
    if snap.get('state') == 'active' and isinstance(ask, dict) and ask.get('act') == 'x4_again':
        return [(str(ask.get('label') or 'Start X4 again'), 'x4_again')]
    if snap.get('state') != 'failed' or not failure:
        return []
    out = []
    if failure.get('choose'):
        out.append((CHOOSE_LABEL, 'choose'))
    if snap.get('again') and snap.get('kind') in ('launch', 'page') and failure.get('retry', True):
        out.append(('Try again', 'again'))
    out.append(('Close', 'close'))
    return out


def paint_buttons(c, snap, y, inner):
    """The failure's buttons in a row (the first one blue), their places kept in snap['_buttons'] for a click."""
    buttons = failure_buttons(snap)
    boxes = []
    x = PAD
    for i, (label, action) in enumerate(buttons):
        w = max(150, measure_line(c, label, 17, True) + 48)
        if x + w > PAD + inner and boxes:   # (never wider than the window: a second row)
            x = PAD
            y += BUTTON_H + 10
        primary = i == 0 and action != 'close'
        c.round_rect(x, y, w, BUTTON_H, 8, ACCENT if primary else PANEL, None if primary else BORDER)
        c.text(x, y, w, label, 17, 0xFFFFFF if primary else TEXT, bold=True, wrap=False, align=DT_CENTER, h=BUTTON_H)
        boxes.append((x, y, w, BUTTON_H, action))
        x += w + 12
    snap['_buttons'] = boxes
    return y + BUTTON_H if boxes else y


def details_text(snap):
    return f"Details for support: {snap['log']}" if snap.get('log') else ''


def paint_details(c, snap, y, inner):
    """The log's path in small print at the bottom (what a player sends with a problem report)."""
    text = details_text(snap)
    if not text:
        return y
    c.fill(PAD, y + 2, inner, 1, BORDER)
    return y + 10 + c.text(PAD, y + 10, inner, text, 12, FAINT)


BUTTON_H = 44


def hit_button(snap, x, y, scale):
    """The action of the failure button at a click's place (physical pixels in the window), or None."""
    for bx, by, bw, bh, action in snap.get('_buttons') or ():
        if bx * scale <= x <= (bx + bw) * scale and by * scale <= y <= (by + bh) * scale:
            return action
    return None


def button_box(snap, width=WIDTH):
    """The button's rectangle (logical pixels: x, y, w, h), as paint_info placed it (None without a button)."""
    box = snap.get('_button_box')
    return tuple(box) if box else None


def paint_info(c, snap, y, width, inner):
    """A word for the player, not a wait (the installer's end): lines, then a button."""
    y += 18
    for line in snap.get('lines') or ():
        y += c.text(PAD, y, inner, line, 17, TEXT) + 8
    button = snap.get('button')
    if button:
        y += 10
        label = button.get('label') or 'OK'
        w = max(300, int(measure_line(c, label, 18, True)) + 44)   # the mod's name stands in it
        c.round_rect(PAD, y, w, BUTTON_H, 8, ACCENT)
        c.text(PAD, y, w, label, 18, 0xFFFFFF, bold=True, wrap=False, align=DT_CENTER, h=BUTTON_H)
        snap['_button_box'] = (PAD, y, w, BUTTON_H)
        if button.get('note'):
            c.text(PAD + w + 18, y, inner - w - 18, button['note'], 14, DIM, wrap=True)
        y += BUTTON_H
    y += 8
    return paint_details(c, snap, y, inner) + 22


def paint_failure(c, x, y, w, failure):
    lines = [line for line in failure.get('lines') or () if line]
    help_lines = [line for line in failure.get('help') or () if line]
    info = failure.get('tone') == 'info'
    # measure first (a dry run on the same canvas is cheap: draw the box, then the text over it)
    body = [(failure.get('title') or '', 20, TEXT, True)] + [(line, 16, DIM, False) for line in lines]
    if help_lines:
        body.append(('What you can do', 16, ACCENT_LIGHT if info else WARN, True))
        body.extend((line, 16, TEXT, False) for line in help_lines)
    height = 18 + sum(measure(c, w - 36, text, size, bold) + 6 for text, size, _, bold in body) + 12
    c.round_rect(x, y, w, height, 8, PANEL if info else BAD_BG, ACCENT if info else BAD)
    yy = y + 16
    for text, size, colour, bold in body:
        yy += c.text(x + 18, yy, w - 36, text, size, colour, bold=bold) + 6
    return y + height


def measure(c, w, text, size, bold=False):
    if not text:
        return 0
    old = gdi32.SelectObject(c.hdc, c.font(size, bold))
    rect = W.RECT(0, 0, c.s(w), 4000)
    user32.DrawTextW(c.hdc, text, -1, ctypes.byref(rect), DT_NOPREFIX | DT_WORDBREAK | DT_CALCRECT)
    gdi32.SelectObject(c.hdc, old)
    return (rect.bottom - rect.top) / c.scale


LOAD_STATES = {'ready': GOOD, 'loading': ACCENT_LIGHT, 'silent': BAD, 'refused': BAD, 'unknown': FAINT}


def load_who(row):
    """'You (slot 2)', 'Anna (slot 1, host)'."""
    extra = f"slot {row.get('slot')}" + (', host' if row.get('host') else '')
    return f"{row.get('name') or 'Player'} ({extra})"


ROW_BAR_W, ROW_PERCENT_W = 118, 50   # a player's bar (at most) and its per cent
ROW_COLOURS = {'ready': GOOD, 'silent': FAINT}


def paint_loads(c, loads, x, y, w, size=15, head_w=None):
    """Every player's load (loadview.view): the line naming whom everyone waits for, then one row per player: the bar and
    the per cent of that player's load (a silent player's bar stands), who, the phase, the time. Returns the y below it."""
    head = loads.get('head') or ''
    if head:
        warn = loads.get('warn') or any(row.get('state') in ('silent', 'refused') for row in loads.get('rows') or ())
        y += c.text(x, y, head_w or w, head, size + 1, WARN if warn else TEXT, bold=True)
        y += 8
    bar_w = int(min(ROW_BAR_W, w * 0.12))
    bars_w = bar_w + ROW_PERCENT_W + 14
    name_w, time_w = w * 0.20, w * 0.20
    for row in loads.get('rows') or ():
        state = row.get('state') or 'unknown'
        colour = LOAD_STATES.get(state, DIM)
        share = row.get('share')
        draw_bar(c, x, y + 6, bar_w, 10, float(share or 0.0), 0, colour=ROW_COLOURS.get(state, ACCENT))
        c.text(x + bar_w + 4, y, ROW_PERCENT_W, percent(share) if share is not None else '?', size - 1,
               FAINT if share is None or state == 'silent' else TEXT, bold=bool(row.get('you')), wrap=False, align=DT_RIGHT, h=22)
        tx = x + bars_w
        c.text(tx, y, name_w, load_who(row), size, TEXT, bold=bool(row.get('you')), wrap=False, h=22)
        c.text(tx + name_w + 10, y, w - bars_w - name_w - time_w - 20, row.get('label') or '', size, colour, wrap=False, h=22)
        c.text(x + w - time_w, y, time_w, row.get('time') or '', size - 1, WARN if state == 'silent' else DIM, wrap=False,
               align=DT_RIGHT, h=22)
        y += 28
    return y


def paint_compact(c, snap, anim, shown_fraction, width=COMPACT_WIDTH):
    """The banner at the top of X4's screen; returns its height."""
    failed = bad(snap)
    inner = width - 2 * 24
    count = draw_controls(c, snap, width, True)
    y = 14
    title_w = inner - 14 - 40 * count - (70 if snap.get('map_port') else 0)
    if snap.get('version'):   # the installed version, small, at the title row's right end (not a line of its own)
        version = f"{MOD_NAME} {snap['version']}"
        version_w = measure_line(c, version, 12) + 2
        c.text(24 + title_w - version_w, y + 1, version_w, version, 12, DIM, wrap=False, align=DT_RIGHT, h=28)
        title_w -= version_w + 12
    y += c.text(24, y, title_w, short_title(snap), 19, TEXT, bold=True, wrap=False, h=28)
    if snap.get('resync') and not snap.get('failure'):   # a resync's phase and its seconds (progress.Feed.resync_line)
        y += 6
        y += draw_resync_strip(c, 24, y, inner, snap['resync'], compact=True)
    y += 10
    loads = snap.get('loads') if not snap.get('failure') else None
    bar_w = inner - 64
    draw_bar(c, 24, y, bar_w, 14, shown_fraction, anim, failed)
    c.text(24 + bar_w + 8, y - 5, 56, percent(shown_fraction), 16, TEXT, bold=True, wrap=False, align=DT_RIGHT, h=24)
    y += 14 + 10
    if loads:   # every player's load under the common bar, which is the slowest player's
        rest = snap.get('rest') or ''
        head_w = inner - (measure_line(c, rest, 14) + 24 if rest else 0)
        if rest:
            c.text(24 + head_w, y + 1, inner - head_w, rest, 14, DIM, wrap=False, align=DT_RIGHT, h=22)
        y = paint_loads(c, loads, 24, y, inner, 15, head_w=head_w)
        if snap.get('note'):
            y += 4
            y += c.text(24, y, inner, snap['note'], 14, WARN, bold=True)
        total_h = y + 12
        c.fill(0, 0, 4, total_h, BAD if failed else ACCENT)
        return total_h
    failure = snap.get('failure')
    if failure:
        text = ' '.join([*(failure.get('lines') or ()), *(failure.get('help') or ())])
        y += c.text(24, y, inner, text, 15, DIM)
    else:
        step = snap.get('step_label') or ''
        detail = snap.get('detail') or ''
        right = status_line(snap)
        c.text(24 + inner - 330, y, 330, right, 14, DIM, wrap=False, align=DT_RIGHT, h=22)
        c.text(24, y, inner - 340, step + (f': {detail}' if detail else ''), 15, TEXT, bold=False, wrap=False, h=22)
        y += 26
        players = snap.get('players') or ()
        if players:
            x = 24
            for player in players:
                word, colour = PLAYER_STATES.get(player.get('state'), (player.get('state') or '', DIM))
                label = f"{player.get('name')}: {word}"
                c.circle(x + 6, y + 11, 5, colour)
                width_used = min(measure_line(c, label, 14), inner / max(1, len(players)) - 24)
                c.text(x + 18, y, width_used + 4, label, 14, TEXT, wrap=False, h=22)
                x += 18 + width_used + 24
            y += 24
        if snap.get('note'):
            y += c.text(24, y, inner, snap['note'], 14, WARN, bold=True)
    total_h = y + 12
    c.fill(0, 0, 4, total_h, BAD if failed else ACCENT)
    return total_h


def measure_line(c, text, size, bold=False):
    old = gdi32.SelectObject(c.hdc, c.font(size, bold))
    rect = W.RECT(0, 0, 4000, 200)
    user32.DrawTextW(c.hdc, text, -1, ctypes.byref(rect), DT_NOPREFIX | DT_SINGLELINE | DT_CALCRECT)
    gdi32.SelectObject(c.hdc, old)
    return (rect.right - rect.left) / c.scale


def ease(shown, target):
    """One animation step of a bar towards its place, never back."""
    return min(target, shown + max(0.004, (target - shown) * 0.25)) if target > shown else shown


class Surface:
    """A 32-bit top-down DIB with its own DC (drawing off screen; its pixels for a PNG)."""

    def __init__(self, width, height):
        self.width, self.height = width, height
        info = BITMAPINFOHEADER(ctypes.sizeof(BITMAPINFOHEADER), width, -height, 1, 32, 0, 0, 0, 0, 0, 0)
        self.bits = ctypes.c_void_p()
        self.dc = gdi32.CreateCompatibleDC(None)
        self.bitmap = gdi32.CreateDIBSection(self.dc, ctypes.byref(info), 0, ctypes.byref(self.bits), None, 0)
        if not self.bitmap:
            raise OSError('CreateDIBSection failed')
        self.old = gdi32.SelectObject(self.dc, self.bitmap)

    def pixels(self):
        return ctypes.string_at(self.bits, self.width * self.height * 4)

    def close(self):
        gdi32.SelectObject(self.dc, self.old)
        gdi32.DeleteObject(self.bitmap)
        gdi32.DeleteDC(self.dc)


def render(snap, scale=1.0, compact=False, anim=0, fraction=None):
    """The state drawn off screen: (width, height, BGRA bytes)."""
    width = COMPACT_WIDTH if compact else WIDTH
    fraction = snap.get('fraction', 0.0) if fraction is None else fraction
    probe = Surface(int(width * scale), int(1400 * scale))
    try:
        c = Canvas(probe.dc, scale)
        c.fill(0, 0, width, 1400, BG)
        height = (paint_compact if compact else paint_large)(c, snap, anim, fraction, width)
        c.close()
    finally:
        probe.close()
    surface = Surface(int(width * scale), int(height * scale))
    try:
        c = Canvas(surface.dc, scale)
        c.fill(0, 0, width, height, BG)
        (paint_compact if compact else paint_large)(c, snap, anim, fraction, width)
        c.fill(0, height - 1, width, 1, BORDER)
        c.fill(width - 1, 0, 1, height, BORDER)
        if not compact:
            c.fill(0, 0, 1, height, BORDER)
        else:
            c.fill(0, 0, width, 1, BORDER)
        c.close()
        return surface.width, surface.height, surface.pixels()
    finally:
        surface.close()


def write_png(path, width, height, bgra):
    """A PNG (RGB, 8 bit) of BGRA pixels, top row first: standard library only."""
    stride = width * 4
    raw = bytearray()
    for y in range(height):
        row = bgra[y * stride:(y + 1) * stride]
        out = bytearray(width * 3)
        out[0::3] = row[2::4]
        out[1::3] = row[1::4]
        out[2::3] = row[0::4]
        raw.append(0)
        raw += out

    def chunk(kind, data):
        return struct.pack('>I', len(data)) + kind + data + struct.pack('>I', zlib.crc32(kind + data) & 0xFFFFFFFF)
    png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0))
    png += chunk(b'IDAT', zlib.compress(bytes(raw), 6)) + chunk(b'IEND', b'')
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    Path(path).write_bytes(png)


# ---- windows, screens, processes ----
def process_alive(pid):
    if not pid:
        return False
    handle = kernel32.OpenProcess(0x1000, False, int(pid))   # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return False
    try:
        code = W.DWORD()
        return bool(kernel32.GetExitCodeProcess(handle, ctypes.byref(code))) and code.value == 259   # STILL_ACTIVE
    finally:
        kernel32.CloseHandle(handle)


def process_window(pid):
    """The visible top-level window (at least 320 x 200, not minimised) of process pid, or None."""
    if not pid or user32 is None:
        return None
    found = []

    def each(hwnd, _):
        owner = W.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == int(pid) and user32.IsWindowVisible(hwnd) and not user32.IsIconic(hwnd) \
                and not user32.GetWindow(hwnd, 4):   # GW_OWNER: no tool windows of it
            rect = W.RECT()
            user32.GetWindowRect(hwnd, ctypes.byref(rect))
            if rect.right - rect.left >= 320 and rect.bottom - rect.top >= 200:
                found.append(hwnd)
                return False
        return True
    user32.EnumWindows(ENUMPROC(each), 0)
    return found[0] if found else None


def cloaked(hwnd):
    """Windows 10/11 keeps some windows 'visible' but cloaked (not drawn): they cover nothing."""
    value = ctypes.c_int(0)
    try:
        ctypes.WinDLL('dwmapi').DwmGetWindowAttribute(W.HWND(hwnd), 14, ctypes.byref(value), 4)   # DWMWA_CLOAKED
    except (OSError, AttributeError):
        return False
    return bool(value.value)


def covered(hwnd):
    """A visible window above hwnd in the z-order overlaps it, and it is no other progress window, or hwnd lost its
    topmost flag: then the window goes back on top. Several launchers on one PC (test pairs, a player's second
    session) each have a window of this class; each raising itself every update made them take turns on top
    (13 Dec: "the loading bars fight to get on top of the other window"). The first one shown stays under the next."""
    if not user32.GetWindowLongW(hwnd, -20) & WS_EX_TOPMOST:
        return True
    mine = W.RECT()
    if not user32.GetWindowRect(hwnd, ctypes.byref(mine)):
        return True
    name = ctypes.create_unicode_buffer(64)
    above = user32.GetWindow(hwnd, 3)   # GW_HWNDPREV: the next one above
    while above:
        if user32.IsWindowVisible(above) and not user32.IsIconic(above) and not cloaked(above):
            user32.GetClassNameW(above, name, 64)
            if name.value != 'X4OnlineProgress':
                r = W.RECT()
                user32.GetWindowRect(above, ctypes.byref(r))
                if r.left < mine.right and mine.left < r.right and r.top < mine.bottom and mine.top < r.bottom:
                    return True
        above = user32.GetWindow(above, 3)
    return False


def work_areas():
    """Every screen's work area now: [[left, top, right, bottom]]."""
    areas = []

    def each(hmon, _hdc, _rect, _data):
        rects = monitor_rects(hmon)
        if rects:
            areas.append(rects[1])
        return True
    user32.EnumDisplayMonitors(None, None, MONITORENUMPROC(each), 0)
    return areas


def process_image(pid):
    """The file name of process pid's program ('x4.exe', lower case), or ''."""
    if not pid:
        return ''
    handle = kernel32.OpenProcess(0x1000, False, int(pid))   # PROCESS_QUERY_LIMITED_INFORMATION
    if not handle:
        return ''
    try:
        name, size = ctypes.create_unicode_buffer(1024), W.DWORD(1024)
        if not kernel32.QueryFullProcessImageNameW(handle, 0, name, ctypes.byref(size)):
            return ''
        return name.value.replace('/', '\\').rsplit('\\', 1)[-1].lower()
    finally:
        kernel32.CloseHandle(handle)


def window_pid(hwnd):
    pid = W.DWORD()
    if hwnd:
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
    return pid.value


def class_name(hwnd):
    name = ctypes.create_unicode_buffer(64)
    if hwnd:
        user32.GetClassNameW(hwnd, name, 64)
    return name.value


def is_above(hwnd, other):
    """hwnd is above other in the z-order (walks up from other)."""
    above = user32.GetWindow(other, 3) if other else None   # GW_HWNDPREV
    for _ in range(4096):   # a z-order that changes under the walk ends it
        if not above:
            return False
        if above == hwnd:
            return True
        above = user32.GetWindow(above, 3)
    return False


def monitor_rects(hmonitor):
    info = MONITORINFO()
    info.cbSize = ctypes.sizeof(MONITORINFO)
    if not user32.GetMonitorInfoW(hmonitor, ctypes.byref(info)):
        return None
    m, w = info.rcMonitor, info.rcWork
    return [m.left, m.top, m.right, m.bottom], [w.left, w.top, w.right, w.bottom]


def window_monitor(pid):
    """The screen (its whole rectangle) process pid's window is on, or None (the launcher's hint for the window)."""
    hwnd = process_window(pid)
    if hwnd is None:
        return None
    rects = monitor_rects(user32.MonitorFromWindow(hwnd, 2))
    return rects[0] if rects else None


def monitor_of(rect):
    if rect:
        r = W.RECT(*[int(v) for v in rect])
        return user32.MonitorFromRect(ctypes.byref(r), 2)
    return user32.MonitorFromPoint(W.POINT(0, 0), 1)   # the primary one


def monitor_scale(hmonitor):
    try:
        shcore = ctypes.WinDLL('shcore')
        x, y = ctypes.c_uint(), ctypes.c_uint()
        if shcore.GetDpiForMonitor(W.HMONITOR(hmonitor), 0, ctypes.byref(x), ctypes.byref(y)) == 0 and x.value:
            return max(1.0, x.value / 96.0)
    except (OSError, AttributeError):
        pass
    return 1.0


def dpi_aware():
    try:
        user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))   # per monitor v2
    except (OSError, AttributeError):
        try:
            ctypes.WinDLL('shcore').SetProcessDpiAwareness(2)
        except (OSError, AttributeError):
            pass


def mark_closed(file, snap):
    """The player closed the window: <file>.closed names the wait (progress.Feed opens no window again for it)."""
    try:
        Path(str(file) + '.closed').write_text(str((snap or {}).get('wait') or ''), encoding='utf-8')
    except OSError:
        pass


def keep_for(snap):
    """How long a failure or a word stays on screen (seconds; None: until the player closes it)."""
    keep = snap.get('keep_s')
    if keep is not None and not isinstance(keep, bool) and isinstance(keep, (int, float)) and keep <= 0:
        return None
    try:
        return float(keep or 900)
    except (TypeError, ValueError):
        return 900.0


def write_answer(file, snap):
    """The player pressed a wait's own button: <file>.asked names the wait (progress.Feed.load_asked reads it)."""
    target = Path(str(file) + '.asked')
    tmp = target.with_name(target.name + '.new')
    tmp.write_text(str((snap or {}).get('wait') or ''), encoding='utf-8')
    os.replace(tmp, target)


def write_choice(file, folder):
    """The folder the player chose, for X4 Online's next start (launcher game.take_choice checks it and keeps it):
    <the window's folder>/game-choice.json. Only a folder name is written, nothing is started from it."""
    target = Path(file).with_name('game-choice.json')
    tmp = target.with_name(target.name + '.new')
    tmp.write_text(json.dumps({'folder': str(folder), 'at': round(time.time(), 1)}) + '\n', encoding='utf-8')
    os.replace(tmp, target)
    return target


BIF_RETURNONLYFSDIRS, BIF_NEWDIALOGSTYLE, BIF_NONEWFOLDERBUTTON = 0x0001, 0x0040, 0x0200
CHOOSE_TITLE = ('Choose the folder where X4: Foundations is installed: the folder that holds X4.exe '
                '(usually called "X4 Foundations").')


def choose_folder(owner=None, title=None, allow_new_folder=False):
    """Windows' folder dialog (owned by the window, so on top of it); the folder chosen, or None."""
    class BROWSEINFOW(ctypes.Structure):
        _fields_ = [('hwndOwner', W.HWND), ('pidlRoot', ctypes.c_void_p), ('pszDisplayName', W.LPWSTR),
                    ('lpszTitle', W.LPCWSTR), ('ulFlags', W.UINT), ('lpfn', ctypes.c_void_p), ('lParam', W.LPARAM),
                    ('iImage', ctypes.c_int)]
    shell32, ole32 = ctypes.WinDLL('shell32'), ctypes.WinDLL('ole32')
    shell32.SHBrowseForFolderW.argtypes = [ctypes.POINTER(BROWSEINFOW)]
    shell32.SHBrowseForFolderW.restype = ctypes.c_void_p
    shell32.SHGetPathFromIDListW.argtypes = [ctypes.c_void_p, W.LPWSTR]
    ole32.CoTaskMemFree.argtypes = [ctypes.c_void_p]
    ole32.OleInitialize(None)   # the new dialog style needs OLE on this thread
    name = ctypes.create_unicode_buffer(260)
    flags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | (0 if allow_new_folder else BIF_NONEWFOLDERBUTTON)
    info = BROWSEINFOW(owner, None, ctypes.cast(name, W.LPWSTR), title or CHOOSE_TITLE,
                       flags, None, 0, 0)
    pidl = shell32.SHBrowseForFolderW(ctypes.byref(info))
    if not pidl:
        return None
    try:
        path = ctypes.create_unicode_buffer(1024)
        return path.value if shell32.SHGetPathFromIDListW(pidl, path) and path.value else None
    finally:
        ole32.CoTaskMemFree(pidl)


def press(snap, start=None):
    """The button of a word for the player: 'open' starts an installed shortcut (a .lnk) through Explorer, exactly as a
    click on that icon does (nothing else is ever started from the file's text). True when it was started."""
    target = str(((snap or {}).get('button') or {}).get('open') or '')
    if not target.lower().endswith('.lnk') or not Path(target).is_file():
        return False
    windows = os.environ.get('SystemRoot') or os.environ.get('windir') or 'C:\\Windows'
    try:
        import subprocess
        (start or subprocess.Popen)([str(Path(windows) / 'explorer.exe'), target])
    except OSError:
        return False
    return True


# ---- moving, minimizing, the z-order (pure: tests decide without a window) ----
def attention_key(snap):
    """What in this state asks for the player (a minimized window comes back for it, once): a failure or a word for the
    player, a step that takes too long (it says what to do), the desync restart's notice, a step where the player
    presses something (the game is ready). None while the wait only progresses."""
    snap = snap or {}
    state = snap.get('state')
    if state in ('failed', 'info'):
        return (state, str((snap.get('failure') or {}).get('title') or snap.get('title') or ''))
    if state != 'active':
        return None
    if snap.get('stuck'):
        return ('stuck', snap.get('step'))
    if snap.get('restart'):
        return ('restart', snap.get('kind'))
    if 'press' in str(snap.get('step_label') or '').lower():
        return ('press', snap.get('step'))
    return None


class MinimizeState:
    """Minimized or not. The player's _ minimizes, the player's click (the taskbar button) restores; progress never
    restores; a NEW attention key does, once (minimized again in the same state, it stays so)."""

    def __init__(self):
        self.minimized = False
        self.seen = None

    def minimize(self):
        self.minimized = True

    def restore(self):
        self.minimized = False

    def progress(self, snap):
        """The state now; True when it is a new one that asks for the player (the window comes forward for it)."""
        key = attention_key(snap)
        new = key is not None and key != self.seen
        self.seen = key
        if new:
            self.minimized = False
        return new


def fit_position(pos, size, areas, grip=(120, 40)):
    """pos (left, top) for a window of size (w, h), or None when its top strip (where it is grabbed) would not be on a
    screen's work area: at least grip[0] pixels of it side by side and grip[1] of its height (a screen gone, a smaller
    screen): the window then opens on its default place."""
    if not pos:
        return None
    x, y = int(pos[0]), int(pos[1])
    w, h = int(size[0]), int(size[1])
    need_w, need_h = min(grip[0], w), min(grip[1], h)
    for left, top, right, bottom in areas:
        overlap = min(x + w, right) - max(x, left)
        if overlap >= need_w and top <= y and y + need_h <= bottom:
            return (x, y)
    return None


SHELL_CLASSES = ('Progman', 'WorkerW', 'Shell_TrayWnd', 'Shell_SecondaryTrayWnd', 'X4OnlineProgress')


def front_kind(front, front_pid, front_class, front_image, game_pid, own_pids, exempt):
    """What the window in front is: 'game' (an X4), 'ours' (the launcher, this window's process), 'none' (the
    desktop, the taskbar, nothing, or the window that was in front when this one appeared or last asked for the
    player: exempt) or 'other' (a program the player brought to the front)."""
    if not front or front_class in SHELL_CLASSES or front == exempt:
        return 'none'
    if (game_pid and front_pid == game_pid) or front_image == 'x4.exe':
        return 'game'
    if front_pid and front_pid in own_pids:
        return 'ours'
    return 'other'


def inherits_exempt(last_front, last_kind, last_visible):
    """The window in front changed: when the one before was X4 / ours / the exempt one and it is gone (X4 closed for
    its next start), Windows chose the new one, not the player: it is not 'another program' either."""
    return bool(last_front) and last_kind in ('game', 'ours', 'none') and not last_visible


def z_action(first_show, topmost, front, above_front, covered_now):
    """'top' (topmost, over X4), 'below' (just behind the window in front) or 'keep' (no z-order change: several
    progress windows on one PC never take turns, 13 Dec). Never an activation: every call is SWP_NOACTIVATE."""
    if front == 'other':
        return 'below' if (first_show or above_front) else 'keep'
    if first_show or not topmost or covered_now:
        return 'top'
    return 'keep'


def lane_shift(lane, scale):
    return int((int(lane or 1) - 1) * 48 * scale)


def settings_path():
    """The window's own small settings file beside the launcher's (game.py: <repo>/.local; an installed X4 Online's is
    under %LOCALAPPDATA%\\X4 Online)."""
    try:
        return Path(__file__).resolve().parents[3] / '.local' / 'progress-window.json'
    except IndexError:
        return None


def load_places(path):
    """{'large': (x, y), 'compact': (x, y)}: where the player put the window last (lane 1's place, physical pixels)."""
    out = {}
    try:
        data = json.loads(Path(path).read_text(encoding='utf-8'))
    except (OSError, ValueError, TypeError):
        return out
    if not isinstance(data, dict):
        return out
    for key in ('large', 'compact'):
        value = data.get(key)
        if isinstance(value, list) and len(value) == 2 and all(isinstance(v, int) and not isinstance(v, bool) for v in value):
            out[key] = (value[0], value[1])
    return out


def save_place(path, key, pos):
    """Keep one mode's place (the file's other keys stay)."""
    if not path:
        return False
    path = Path(path)
    try:
        data = json.loads(path.read_text(encoding='utf-8'))
        if not isinstance(data, dict):
            data = {}
    except (OSError, ValueError):
        data = {}
    data['v'] = 1
    data[key] = [int(pos[0]), int(pos[1])]
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        tmp = path.with_name(f'{path.name}.{os.getpid()}.new')
        tmp.write_text(json.dumps(data) + '\n', encoding='utf-8')
        os.replace(tmp, path)
    except OSError:
        return False
    return True


def taskbar_title(snap):
    """The minimized window's taskbar text: what changes first, for the button shows its beginning alone."""
    snap = snap or {}
    if snap.get('state') == 'active':
        return f"{percent(snap.get('fraction'))} - {short_title(snap)} - {MOD_NAME}"
    return f'{short_title(snap)} - {MOD_NAME}'


# ---- the window ----
class App:
    def __init__(self, file, owner, offscreen=False, shots=None, clock=time.time, settings=None):
        self.settings = None if offscreen else (Path(settings) if settings else settings_path())
        self.places = {}           # the player's places by mode ('large' / 'compact'): lane 1's, physical pixels
        self.drag = None           # a press on the body: {'down': (x, y), 'moved': bool}
        self.mini = MinimizeState()
        self.iconic = False        # shown minimized (a taskbar button)
        self.exempt = None         # the window in front when this one appeared / last asked: not 'another program'
        self.last_front = None
        self.restyling = False
        self.title_text = MOD_NAME
        self.file = Path(file)
        self.owner = int(owner or 0)
        self.offscreen = offscreen
        self.shots = Path(shots) if shots else None
        self.clock = clock
        self.version = kit_version()   # the installed kit's version, drawn small beside the name (None: a dev tree)
        self.snap = None
        self.mtime = None
        self.missing_since = None
        self.anim = 0
        self.shown = 0.0           # the bar as drawn: it eases towards the file's fraction, never back
        self.rows_shown = {}       # ... and every player's (slot -> share)
        self.wait = None           # the wait they belong to
        self.compact = False
        self.visible = False
        self.size = (0, 0)
        self.hwnd = None
        self.screen = None         # the last screen X4's window was on (whole rectangle)
        self.failed_at = None
        self.shot_stamp = None
        self.shot_count = 0
        self.exit_code = 3         # 0 only when the player closed it (the x): the launcher then leaves it closed
        self.proc = WNDPROC(self.wndproc)

    # the file
    def read(self):
        try:
            mtime = self.file.stat().st_mtime_ns
        except OSError:
            if self.missing_since is None:
                self.missing_since = self.clock()
            return
        self.missing_since = None
        if mtime == self.mtime:
            return
        try:
            snap = json.loads(self.file.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            return
        self.mtime = mtime
        if isinstance(snap, dict):
            if self.version and not snap.get('version'):
                snap['version'] = self.version
            self.snap = snap

    def owner_alive(self, snap):
        """The process that started this window, or the one that writes the file now (the lobby after the icon's first
        stage), still runs. No owner known: alive."""
        owners = [pid for pid in (self.owner, snap.get('owner')) if pid]
        return not owners or any(process_alive(pid) for pid in owners)

    def decide(self):
        """(show, compact, quit) for the state now."""
        snap = self.snap
        if self.missing_since is not None and self.clock() - self.missing_since > STALE_GONE_S:
            return False, False, True
        if snap is None:
            return False, False, False
        if snap.get('state') in ('done', 'closed'):
            return False, False, True
        x4 = process_window(snap.get('x4_pid'))
        if x4 is not None:
            rects = monitor_rects(user32.MonitorFromWindow(x4, 2))
            if rects:
                self.screen = rects[0]
        if snap.get('state') == 'active' and not self.owner_alive(snap):
            if x4 is not None:
                return False, False, True   # the game may run: never over it
            self.snap = snap = lost_launcher(snap)
        if snap.get('state') in ('failed', 'info'):
            if self.failed_at is None:
                self.failed_at = self.clock()
            keep = keep_for(snap)
            if keep is not None and self.clock() - self.failed_at > keep:
                return False, False, True
            if snap.get('state') == 'info':   # a word for the player (the installer's end): large, whatever runs
                return True, False, False
        else:
            self.failed_at = None
        if not snap.get('show'):
            return False, False, False
        if snap.get('ask'):   # it has a button: large, also over an X4 (which stands still then)
            return True, False, False
        if x4 is not None and snap.get('hide_when_x4'):
            return False, False, False
        return True, x4 is not None, False

    def place(self, compact):
        snap = self.snap or {}
        rect = self.screen or snap.get('screen')
        hmon = monitor_of(rect)
        rects = monitor_rects(hmon)
        scale = monitor_scale(hmon)
        logical_w = COMPACT_WIDTH if compact else WIDTH
        logical_h = self.measure(compact, scale)
        w, h = int(logical_w * scale), int(logical_h * scale)
        if rects:
            (ml, mt, mr, mb), (wl, wt, wr, wb) = rects
        else:
            ml = mt = wl = wt = 0
            mr = wr = 1920
            mb = wb = 1080
        shift = lane_shift(snap.get('lane'), scale)
        if compact:
            x, y = ml + (mr - ml - w) // 2, mt + int(18 * scale) + shift
        else:
            x, y = wl + (wr - wl - w) // 2, wt + max(0, (wb - wt - h) // 2) + shift
        if self.offscreen:
            x, y = -32000 + 10, -32000 + 10
        self.scale = scale
        own = self.player_place(compact, snap)
        if own:
            x, y, w, h = own
        return x, y, w, h

    def player_place(self, compact, snap):
        """Where the player put the window (this mode), at the scale of the screen it is on; None: the default place
        (never moved, or that place is on no screen now)."""
        key = 'compact' if compact else 'large'
        base = self.places.get(key)
        if not base or self.offscreen:
            return None
        hmon = user32.MonitorFromPoint(W.POINT(int(base[0]) + 20, int(base[1]) + 20), 2)   # the nearest screen
        scale = monitor_scale(hmon)
        w = int((COMPACT_WIDTH if compact else WIDTH) * scale)
        h = int(self.measure(compact, scale) * scale)
        x, y = int(base[0]), int(base[1]) + lane_shift(snap.get('lane'), scale)
        if self.drag is None and fit_position((x, y), (w, h), work_areas()) is None:
            self.places.pop(key, None)   # a screen gone: the default place from now on
            return None
        self.scale = scale
        return x, y, w, h

    def measure(self, compact, scale):
        probe = Surface(int((COMPACT_WIDTH if compact else WIDTH) * scale), int(1400 * scale))
        try:
            c = Canvas(probe.dc, scale)
            height = (paint_compact if compact else paint_large)(c, self.snap or {}, self.anim, self.shown)
            c.close()
            return height
        finally:
            probe.close()

    def update(self):
        if getattr(self, 'choosing', False):   # the folder dialog is open (its own loop runs this window's timer)
            return
        self.read()
        show, compact, done = self.decide()
        if done:
            user32.DestroyWindow(self.hwnd)
            return
        if self.mini.progress(self.snap):   # a new state that asks for the player: forward once, over what is in front
            self.exempt = user32.GetForegroundWindow()
            self.unminimize()
        if not show:
            if self.visible or self.iconic:
                user32.ShowWindow(self.hwnd, SW_HIDE)
                self.visible = self.iconic = False
            return
        if self.mini.minimized:
            self.show_minimized()
            return
        if self.drag is not None and self.drag['moved']:
            return   # the player is moving it: the pointer places it
        x, y, w, h = self.place(compact)
        first = not self.visible
        self.compact, self.size = compact, (w, h)
        if first and user32.IsIconic(self.hwnd):   # out of minimized (hidden meanwhile): normal size first
            user32.ShowWindow(self.hwnd, SW_SHOWNOACTIVATE)
        if first:
            self.first_picture(w, h)
        self.stack(first, x, y, w, h)
        self.visible = True
        user32.InvalidateRect(self.hwnd, None, False)

    def first_picture(self, w, h):
        """A window that appears is black until its first picture stands (28 Dec): it is shown and painted off every screen,
        then it goes to its place with that picture."""
        user32.MoveWindow(self.hwnd, AWAY, AWAY, w, h, False)
        user32.ShowWindow(self.hwnd, SW_SHOWNOACTIVATE)
        user32.InvalidateRect(self.hwnd, None, False)
        user32.UpdateWindow(self.hwnd)
        time.sleep(AHEAD_S)

    def front(self):
        """(the window in front, its kind: front_kind)."""
        fg = user32.GetForegroundWindow()
        if fg != self.last_front:
            if inherits_exempt(self.last_front, getattr(self, 'last_kind', None),
                               bool(self.last_front) and bool(user32.IsWindowVisible(self.last_front))):
                self.exempt = fg
            self.last_front = fg
        pid = window_pid(fg)
        own = {os.getpid(), self.owner, int((self.snap or {}).get('owner') or 0)}
        kind = front_kind(fg, pid, class_name(fg), process_image(pid), (self.snap or {}).get('x4_pid'), own, self.exempt)
        self.last_kind = kind
        return fg, kind

    def stack(self, first, x=0, y=0, w=0, h=0, move=True):
        """The z-order (z_action) with the place: over X4, behind a program the player brought to the front."""
        if first and self.exempt is None:
            self.exempt = user32.GetForegroundWindow()   # what was in front when the window appeared
        fg, kind = self.front()
        topmost = bool(user32.GetWindowLongW(self.hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST)
        above = kind == 'other' and is_above(self.hwnd, fg)
        cover = kind != 'other' and topmost and not first and covered(self.hwnd)
        action = z_action(first, topmost, kind, above, cover)
        flags = SWP_NOACTIVATE | SWP_SHOWWINDOW | (0 if move else SWP_NOMOVE | SWP_NOSIZE)
        if action == 'top':
            user32.SetWindowPos(self.hwnd, W.HWND(HWND_TOPMOST), x, y, w, h, flags)
        elif action == 'below':   # just behind the program in front (and no longer topmost)
            user32.SetWindowPos(self.hwnd, fg, x, y, w, h, flags)
        else:   # on top already, or only under another launcher's progress window: no raise (they took turns, 13 Dec)
            user32.SetWindowPos(self.hwnd, None, x, y, w, h, flags | SWP_NOZORDER)
        return action

    def on_front_change(self, *_):
        """Windows' foreground event: the z-order follows at once (not only at the next read)."""
        try:
            if self.visible and self.drag is None:
                self.stack(False, move=False)
        except Exception:   # noqa: BLE001 - a callback from Windows: never raise into it
            pass

    def restyle(self, taskbar):
        """A taskbar button (while minimized) or none (the window as it always was: a tool window)."""
        ex = user32.GetWindowLongW(self.hwnd, GWL_EXSTYLE)
        want = (ex | WS_EX_APPWINDOW) & ~WS_EX_TOOLWINDOW if taskbar else (ex | WS_EX_TOOLWINDOW) & ~WS_EX_APPWINDOW
        if want == ex:
            return
        self.restyling = True
        try:
            user32.ShowWindow(self.hwnd, SW_HIDE)   # the taskbar notices a style change only on a new show
            user32.SetWindowLongW(self.hwnd, GWL_EXSTYLE, ctypes.c_long(want & 0xFFFFFFFF).value)
        finally:
            self.restyling = False

    def show_minimized(self):
        title = taskbar_title(self.snap)
        if title != self.title_text:
            self.title_text = title
            user32.SetWindowTextW(self.hwnd, title)
        if self.iconic:
            return
        self.restyle(True)
        self.restyling = True
        try:
            user32.ShowWindow(self.hwnd, SW_SHOWMINNOACTIVE)
        finally:
            self.restyling = False
        self.visible, self.iconic = False, True

    def minimize_now(self):
        """The player's _ (or Windows' minimize)."""
        self.mini.minimize()
        self.drag = None
        self.show_minimized()

    def unminimize(self):
        """Back as it was (the player's click, or a state that asks for the player); never activated."""
        self.mini.restore()
        if not self.iconic:
            return
        self.restyle(False)
        self.iconic = False
        self.visible = False   # the next update shows it on its place (no activation)
        if self.title_text != MOD_NAME:
            self.title_text = MOD_NAME
            user32.SetWindowTextW(self.hwnd, MOD_NAME)

    def animate(self):
        snap = self.snap or {}
        if snap.get('wait') != self.wait:   # another wait in the same window: its bar begins anew
            self.wait, self.shown, self.rows_shown = snap.get('wait'), 0.0, {}
        self.shown = ease(self.shown, float(snap.get('fraction') or 0.0))
        for row in (snap.get('loads') or {}).get('rows') or ():
            if row.get('share') is not None:
                share, shown = float(row['share']), self.rows_shown.get(row.get('slot'))
                self.rows_shown[row.get('slot')] = share if shown is None or share < shown - 0.02 else ease(shown, share)

    def drawn(self):
        """The state as it is drawn: the players' bars eased, too; the bar of a player who is ready stands full at once
        ('98 %' stood beside 'Ready', 28 Dec)."""
        loads = self.snap.get('loads')
        if not loads:
            return self.snap
        rows = [row if row.get('share') is None or row.get('state') == 'ready'
                else dict(row, share=self.rows_shown.get(row.get('slot'), row['share'])) for row in loads.get('rows') or ()]
        return dict(self.snap, loads=dict(loads, rows=rows))

    def paint(self, hdc):
        w, h = self.size
        if not w or not h or self.snap is None:
            return
        surface = Surface(w, h)
        try:
            lw, lh = w / self.scale, h / self.scale
            c = Canvas(surface.dc, self.scale)
            c.fill(0, 0, lw + 1, lh + 1, BG)
            (paint_compact if self.compact else paint_large)(c, self.drawn(), self.anim, self.shown)
            c.fill(0, lh - 1, lw + 1, 1, BORDER)
            c.fill(lw - 1, 0, 1, lh + 1, BORDER)
            if not self.compact:
                c.fill(0, 0, 1, lh + 1, BORDER)
            else:
                c.fill(0, 0, lw + 1, 1, BORDER)
            c.close()
            gdi32.BitBlt(hdc, 0, 0, w, h, surface.dc, 0, 0, SRCCOPY)
        finally:
            surface.close()

    def shoot(self):
        """--shots: a picture of the window as it is on its (off-screen) place, at every new state."""
        snap = self.snap or {}
        stamp = (snap.get('step'), snap.get('state'), snap.get('detail'), self.compact, snap.get('stuck'))
        if self.shots is None or not self.visible or stamp == self.shot_stamp:
            return
        if self.shown + 0.02 < float(snap.get('fraction') or 0.0):
            return   # the bar is still easing in: the picture once it is there
        self.shot_stamp = stamp
        w, h = self.size
        surface = Surface(w, h)
        try:
            user32.PrintWindow(self.hwnd, surface.dc, PW_RENDERFULLCONTENT)
            self.shot_count += 1
            name = f"{self.shot_count:02d}-{snap.get('kind', 'wait')}-{snap.get('step', '')}{'-banner' if self.compact else ''}.png"
            write_png(self.shots / name, w, h, surface.pixels())
        finally:
            surface.close()

    def wndproc(self, hwnd, msg, wparam, lparam):
        if msg == WM_TIMER:
            self.anim += 1
            self.animate()
            if self.anim % READ_EVERY == 0:
                self.update()
            elif self.visible:
                user32.InvalidateRect(hwnd, None, False)
            if self.visible:
                self.shoot()
            return 0
        if msg == WM_PAINT:
            ps = PAINTSTRUCT()
            hdc = user32.BeginPaint(hwnd, ctypes.byref(ps))
            self.paint(hdc)
            user32.EndPaint(hwnd, ctypes.byref(ps))
            return 0
        if msg == WM_PRINTCLIENT:
            self.paint(W.HDC(wparam))
            return 0
        if msg == WM_MOUSEACTIVATE:
            return MA_NOACTIVATE
        if msg == WM_LBUTTONDOWN:
            self.press_down(hwnd, lparam)
            return 0
        if msg == WM_MOUSEMOVE:
            if self.drag is not None:
                self.drag_to(hwnd, lparam)
            return 0
        if msg == WM_CAPTURECHANGED:
            self.end_drag()
            return 0
        if msg == WM_SYSCOMMAND and wparam & 0xFFF0 == SC_RESTORE and self.iconic:
            self.unminimize()   # the player's click on the taskbar button: back without taking the focus
            self.update()
            return 0
        if msg == WM_SYSCOMMAND and wparam & 0xFFF0 == SC_MINIMIZE:
            self.minimize_now()
            return 0
        if msg == WM_SIZE and not self.restyling:
            if wparam == SIZE_MINIMIZED and not self.iconic:   # minimized by Windows (Win+M): as the player's _
                self.minimize_now()
            elif wparam == SIZE_RESTORED and self.iconic and not user32.IsIconic(hwnd):   # restored by Windows
                self.mini.restore()
                self.restyle(False)
                self.iconic = self.visible = False
                self.update()
            return user32.DefWindowProcW(hwnd, msg, wparam, lparam)
        if msg == WM_LBUTTONUP:
            if self.end_drag():
                return 0   # a drag, not a click
            x, y = ctypes.c_short(lparam & 0xFFFF).value, ctypes.c_short((lparam >> 16) & 0xFFFF).value
            s = getattr(self, 'scale', 1.0)
            control = hit_control(self.snap or {}, COMPACT_WIDTH if self.compact else WIDTH, self.compact, x, y, s)
            if control == 'webmap':
                try:
                    os.startfile(f'http://127.0.0.1:{self.snap["map_port"]}/')
                except OSError:
                    pass
                return 0
            if control == 'minimize':
                self.minimize_now()
                return 0
            if control == 'close':
                self.exit_code = 0   # closed by the player (the launcher does not open it again for this wait)
                mark_closed(self.file, self.snap)
                user32.DestroyWindow(hwnd)
                return 0
            box = button_box(self.snap or {}) if not self.compact else None
            if box and box[0] * s <= x <= (box[0] + box[2]) * s and box[1] * s <= y <= (box[1] + box[3]) * s:
                if press(self.snap):
                    self.exit_code = 0
                    user32.DestroyWindow(hwnd)
                return 0
            action = hit_button(self.snap or {}, x, y, s) if not self.compact else None
            if action and self.act(action):
                user32.DestroyWindow(hwnd)
            return 0
        if msg == WM_DESTROY:
            user32.PostQuitMessage(self.exit_code)
            return 0
        return user32.DefWindowProcW(hwnd, msg, wparam, lparam)

    def act(self, action, choose=None, start=None):
        """A failure's button: True when the window closes now. close: as the x. again: the installed X4 Online icon
        (press), which opens a window of its own. choose: Windows' folder dialog; the folder is written for the next
        start (write_choice), which then runs at once (again) and checks it."""
        snap = self.snap or {}
        if action == 'close':
            self.exit_code = 0
            mark_closed(self.file, snap)
            return True
        if action == 'x4_again':   # the window stays: the launcher says there what happens
            try:
                write_answer(self.file, snap)
            except OSError:
                pass
            return False
        if action == 'again':
            if press({'button': {'open': snap.get('again')}}, start=start):
                self.exit_code = 0
                return True
            return False
        if action == 'choose':
            if getattr(self, 'choosing', False):
                return False
            self.choosing = True
            try:
                folder = (choose or choose_folder)(self.hwnd)
            finally:
                self.choosing = False
            if not folder:
                return False
            try:
                write_choice(self.file, folder)
            except OSError:
                return False
            self.exit_code = 0
            press({'button': {'open': snap.get('again')}}, start=start)   # the start again, with the folder
            return True
        return False

    # moving by the body
    def press_down(self, hwnd, lparam):
        """A press: on a control or a button it stays a click (WM_LBUTTONUP); on the body it may become a drag."""
        x, y = ctypes.c_short(lparam & 0xFFFF).value, ctypes.c_short((lparam >> 16) & 0xFFFF).value
        s = getattr(self, 'scale', 1.0)
        snap = self.snap or {}
        width = COMPACT_WIDTH if self.compact else WIDTH
        if hit_control(snap, width, self.compact, x, y, s):
            return
        if not self.compact:
            box = button_box(snap)
            if box and box[0] * s <= x <= (box[0] + box[2]) * s and box[1] * s <= y <= (box[1] + box[3]) * s:
                return
            if hit_button(snap, x, y, s):
                return
        self.drag = {'down': (x, y), 'moved': False}
        user32.SetCapture(hwnd)

    def drag_to(self, hwnd, lparam):
        x, y = ctypes.c_short(lparam & 0xFFFF).value, ctypes.c_short((lparam >> 16) & 0xFFFF).value
        dx, dy = x - self.drag['down'][0], y - self.drag['down'][1]
        if not self.drag['moved'] and max(abs(dx), abs(dy)) < DRAG_PX * getattr(self, 'scale', 1.0):
            return
        self.drag['moved'] = True
        rect = W.RECT()
        user32.GetWindowRect(hwnd, ctypes.byref(rect))
        left, top = rect.left + dx, rect.top + dy   # the pointer's place relative to the window stays the same
        user32.SetWindowPos(hwnd, None, left, top, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER)
        self.places['compact' if self.compact else 'large'] = (
            left, top - lane_shift((self.snap or {}).get('lane'), getattr(self, 'scale', 1.0)))

    def end_drag(self):
        """The press ends (button up, or the capture lost): True when it was a drag (its place is kept)."""
        drag, self.drag = self.drag, None
        if drag is None:
            return False
        if user32.GetCapture() == self.hwnd:
            user32.ReleaseCapture()
        if not drag['moved']:
            return False
        key = 'compact' if self.compact else 'large'
        save_place(self.settings, key, self.places[key])
        return True

    def run(self):
        dpi_aware()
        self.places = load_places(self.settings) if self.settings else {}
        instance = kernel32.GetModuleHandleW(None)
        cls = WNDCLASSEXW()
        cls.cbSize = ctypes.sizeof(WNDCLASSEXW)
        cls.lpfnWndProc = self.proc
        cls.hInstance = instance
        cls.hCursor = user32.LoadCursorW(None, ctypes.c_void_p(32512))
        cls.hbrBackground = gdi32.CreateSolidBrush(rgb(BG))   # a new or larger window is this colour, never black
        cls.lpszClassName = 'X4OnlineProgress'
        user32.RegisterClassExW(ctypes.byref(cls))
        self.hwnd = user32.CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, 'X4OnlineProgress',
                                           MOD_NAME, WS_POPUP | WS_MINIMIZEBOX, AWAY, AWAY, 10, 10, None, None,
                                           instance, None)
        if not self.hwnd:
            raise OSError(f'CreateWindowExW failed ({ctypes.get_last_error()})')
        try:   # Windows 11: rounded corners
            corner = ctypes.c_int(2)
            ctypes.WinDLL('dwmapi').DwmSetWindowAttribute(W.HWND(self.hwnd), 33, ctypes.byref(corner), 4)
        except (OSError, AttributeError):
            pass
        user32.SetTimer(self.hwnd, 1, POLL_MS, None)
        self.front_hook = WINEVENTPROC(self.on_front_change)   # kept: Windows calls it from this thread's loop
        hook = user32.SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, self.front_hook, 0, 0, 0)
        self.update()
        msg = W.MSG()
        try:
            while user32.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
                user32.TranslateMessage(ctypes.byref(msg))
                user32.DispatchMessageW(ctypes.byref(msg))
        finally:
            if hook:
                user32.UnhookWinEvent(hook)
        return int(msg.wParam)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split('\n')[0])
    parser.add_argument('--file', required=True)
    parser.add_argument('--owner', type=int, default=0)
    parser.add_argument('--shot', help='one picture of the file\'s state, no window')
    parser.add_argument('--compact', action='store_true', help='--shot: the banner')
    parser.add_argument('--scale', type=float, default=1.0)
    parser.add_argument('--offscreen', action='store_true', help='the real window, off every screen (tests)')
    parser.add_argument('--shots', help='--offscreen: a picture at every new state into this folder')
    parser.add_argument('--settings', help='the file that keeps where the player put the window (default: '
                                           '<repo>/.local/progress-window.json)')
    o = parser.parse_args(argv)
    if sys.platform != 'win32':
        return 2
    if o.shot:
        snap = json.loads(Path(o.file).read_text(encoding='utf-8'))
        snap.setdefault('version', kit_version())
        width, height, pixels = render(snap, o.scale, o.compact)
        write_png(o.shot, width, height, pixels)
        return 0
    return App(o.file, o.owner, offscreen=o.offscreen, shots=o.shots, settings=o.settings).run()


if __name__ == '__main__':
    sys.exit(main())
