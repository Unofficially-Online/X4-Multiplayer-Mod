"""The desktop's clipboard on Linux without a program for it: many desktops have none of wl-clipboard, xclip and xsel, and X4 Online
installs nothing. X4 itself runs on an X display there (Xwayland on a Wayland desktop), so libX11 is on the PC: this file asks it.

linuxplat runs it as a program of its own (an error of X's ends the process that asked):
  python -I x11clip.py get    the clipboard's text on stdout; exit 0 (also when it is empty), 3 = no X display or no libX11
  python -I x11clip.py set    the text from stdin; prints 'ok' when the clipboard is ours, then hands it out until another program takes the
                              clipboard, KEEP_S at the longest
  python -I x11clip.py probe  nothing is read: exit 0 when the display can be asked"""
import ctypes
import sys
import time

NO_DISPLAY = 3
ANSWER_S = 2.0          # the program that has the clipboard answers within this, or it counts as empty
KEEP_S = 6 * 3600.0
TEXT_MAX = 1 << 20
SELECTION_CLEAR, SELECTION_REQUEST, SELECTION_NOTIFY = 29, 30, 31   # X.h
ATOM, STRING = 4, 31    # Xatom.h: XA_ATOM, XA_STRING

U, P, I, L = ctypes.c_ulong, ctypes.c_void_p, ctypes.c_int, ctypes.c_long


class Request(ctypes.Structure):   # XSelectionRequestEvent
    _fields_ = [('type', I), ('serial', U), ('send_event', I), ('display', P), ('owner', U), ('requestor', U), ('selection', U),
                ('target', U), ('property', U), ('time', U)]


class Notify(ctypes.Structure):    # XSelectionEvent
    _fields_ = [('type', I), ('serial', U), ('send_event', I), ('display', P), ('requestor', U), ('selection', U), ('target', U),
                ('property', U), ('time', U)]


class Event(ctypes.Union):         # XEvent: 24 longs
    _fields_ = [('type', I), ('request', Request), ('notify', Notify), ('pad', L * 24)]


def library():
    x = ctypes.CDLL('libX11.so.6')
    for name, answer, args in (
            ('XOpenDisplay', P, (ctypes.c_char_p,)), ('XDefaultRootWindow', U, (P,)),
            ('XCreateSimpleWindow', U, (P, U, I, I, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, U, U)),
            ('XInternAtom', U, (P, ctypes.c_char_p, I)), ('XGetSelectionOwner', U, (P, U)), ('XSetSelectionOwner', I, (P, U, U, U)),
            ('XConvertSelection', I, (P, U, U, U, U, U)), ('XPending', I, (P,)), ('XNextEvent', I, (P, P)), ('XFlush', I, (P,)),
            ('XSync', I, (P, I)), ('XFree', I, (P,)), ('XSendEvent', I, (P, U, I, L, P)),
            ('XChangeProperty', I, (P, U, U, U, I, I, P, I)),
            ('XGetWindowProperty', I, (P, U, U, L, L, I, U, P, P, P, P, P))):
        function = getattr(x, name)
        function.restype, function.argtypes = answer, args
    return x


class Clip:
    """One window of ours on the display, never shown."""

    def __init__(self):
        self.x = library()
        self.display = self.x.XOpenDisplay(None)
        if not self.display:
            raise OSError('no X display')
        self.window = self.x.XCreateSimpleWindow(self.display, self.x.XDefaultRootWindow(self.display), 0, 0, 1, 1, 0, 0, 0)
        self.clipboard, self.utf8, self.targets, self.place = (
            self.x.XInternAtom(self.display, name, 0) for name in (b'CLIPBOARD', b'UTF8_STRING', b'TARGETS', b'X4_ONLINE_CLIPBOARD'))

    def event(self, until):
        """The next event, None when none came before `until` (time.monotonic)."""
        while not self.x.XPending(self.display):
            if time.monotonic() >= until:
                return None
            time.sleep(0.01)
        event = Event()
        self.x.XNextEvent(self.display, ctypes.byref(event))
        return event

    def get(self):
        for kind in (self.utf8, STRING):
            if not self.x.XGetSelectionOwner(self.display, self.clipboard):
                return ''
            self.x.XConvertSelection(self.display, self.clipboard, kind, self.place, self.window, 0)
            self.x.XFlush(self.display)
            until = time.monotonic() + ANSWER_S
            while (event := self.event(until)) is not None:
                if event.type == SELECTION_NOTIFY:
                    break
            if event is None:
                return ''
            if event.notify.property:   # 0: it has no text of this kind
                return self.property_text('utf-8' if kind == self.utf8 else 'latin-1')
        return ''

    def property_text(self, encoding):
        kind, form, count, after, data = U(), I(), U(), U(), P()
        if self.x.XGetWindowProperty(self.display, self.window, self.place, 0, TEXT_MAX // 4, 0, 0, ctypes.byref(kind), ctypes.byref(form),
                                     ctypes.byref(count), ctypes.byref(after), ctypes.byref(data)) or not data:
            return ''
        text = ctypes.string_at(data, count.value) if form.value == 8 else b''   # another form: text in pieces (INCR), no code is that long
        self.x.XFree(data)
        return text.decode(encoding, 'replace')

    def set(self, text, told, keep=KEEP_S):
        self.x.XSetSelectionOwner(self.display, self.clipboard, self.window, 0)
        self.x.XSync(self.display, 0)
        if self.x.XGetSelectionOwner(self.display, self.clipboard) != self.window:
            return False
        told()
        until = time.monotonic() + keep
        while (event := self.event(until)) is not None:
            if event.type == SELECTION_CLEAR:   # another program's text is there now
                break
            if event.type == SELECTION_REQUEST:
                self.answer(event.request, text)
        return True

    def answer(self, request, text):
        """Another program wants the text, or asks in which kinds we have it."""
        place = request.property or request.target
        if request.target == self.targets:
            kinds = (U * 3)(self.targets, self.utf8, STRING)
            self.x.XChangeProperty(self.display, request.requestor, place, ATOM, 32, 0, kinds, 3)
        elif request.target in (self.utf8, STRING):
            data = text.encode('utf-8') if request.target == self.utf8 else text.encode('latin-1', 'replace')
            self.x.XChangeProperty(self.display, request.requestor, place, request.target, 8, 0, data, len(data))
        else:
            place = 0
        event = Event()
        event.notify = Notify(SELECTION_NOTIFY, 0, 1, self.display, request.requestor, request.selection, request.target, place,
                              request.time)
        self.x.XSendEvent(self.display, request.requestor, 0, 0, ctypes.byref(event))
        self.x.XFlush(self.display)


def main(argv):
    try:
        clip = Clip()
    except OSError:
        return NO_DISPLAY
    if argv[1:] == ['probe']:
        return 0
    if argv[1:] == ['get']:
        sys.stdout.buffer.write(clip.get().encode('utf-8'))
        return 0
    if argv[1:] == ['set']:
        text = sys.stdin.buffer.read(TEXT_MAX).decode('utf-8', 'replace')
        return 0 if clip.set(text, lambda: print('ok', flush=True)) else 1
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv))
