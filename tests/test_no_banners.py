"""NO BANNERS (the owner, 19 Dec 2026 12:10: 'new rule no banners none at all going forward regardless of game status we
have a log for a reason'; 'if you need to notify the players of something and it is ABSOLUTELY URGENT then you can use
the chat'): the mod puts no text of its own on a player's screen in the game. Every notice is a log row (NOTICE_LOG);
the ABSOLUTELY URGENT class is ONE chat line per kind per 60 s (X4LAN_CHAT.urgent).

The ratchet: no Lua / MD file of ours calls a screen-notice API. The allow-list of callers of the screen is EMPTY; the
one file named below only patches the timeout of X4's OWN start hints (the game's notices, not the mod's).
"""
import re
import sys
import unittest
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_native_gate_chat as chat_tests  # noqa: E402  (its FakeX4 runs the chat as in the game)

# Where the mod's in-game Lua and MD live.
SCANNED = [DEV, ROOT / 'src']
# Screen-notice APIs of X4: the FFI info line, notification / help calls of Lua, and MD's notification / help actions.
LUA_SCREEN = re.compile(r'\b(ShowInfoLine|ShowNotification|ShowHelp\w*|AddHelpOverlay)\s*\(')
LUA_CDEF = re.compile(r'void\s+ShowInfoLine\s*\(')   # a declaration (ffi.cdef string), not a call
MD_SCREEN = re.compile(r'<\s*(show_notification|show_help\w*|create_notification)\b')
# X4's own events we only relay (not a caller of the screen): named explicitly, with why.
X4_OWN = {
    'tools/dev/native_gate_hint_timeout.xml': "X4's own NewGame hints (its MD's show_help): only their timeout is patched",
}


def lua_code(line):
    """The line without its comment ('--' outside a string)."""
    quote = None
    i = 0
    while i < len(line):
        c = line[i]
        if quote:
            if c == '\\':
                i += 2
                continue
            if c == quote:
                quote = None
        elif c in ('"', "'"):
            quote = c
        elif line.startswith('--', i):
            return line[:i]
        i += 1
    return line


def our_files(suffixes):
    for base in SCANNED:
        for path in sorted(base.rglob('*')):
            if path.suffix in suffixes and path.is_file() and '.local' not in path.parts and 'inplace_proto' not in path.parts:
                yield path


def rel(path):
    return path.relative_to(ROOT).as_posix()


class Ratchet(unittest.TestCase):
    def test_no_lua_file_of_ours_calls_a_screen_notice(self):
        found = []
        for path in our_files({'.lua'}):
            for n, line in enumerate(path.read_text(encoding='utf-8', errors='replace').splitlines(), 1):
                code = LUA_CDEF.sub('', lua_code(line))
                if LUA_SCREEN.search(code):
                    found.append(f'{rel(path)}:{n}: {line.strip()[:140]}')
        self.assertEqual(found, [], 'NO BANNERS: a notice of ours is a log row (ticklog.notice / D.notice: NOTICE_LOG); '
                                    'ABSOLUTELY URGENT only: X4LAN_CHAT.urgent(kind,text)')

    def test_no_md_file_of_ours_raises_a_screen_notice(self):
        found = []
        for path in our_files({'.xml'}):
            if rel(path) in X4_OWN:
                continue
            text = re.sub(r'<!--.*?-->', '', path.read_text(encoding='utf-8', errors='replace'), flags=re.S)
            for m in MD_SCREEN.finditer(text):
                found.append(f'{rel(path)}:{text.count(chr(10), 0, m.start()) + 1}: <{m.group(1)}')
        self.assertEqual(found, [])

    def test_the_named_x4_file_only_patches_x4s_own_hints(self):
        for name in X4_OWN:
            text = re.sub(r'<!--.*?-->', '', (ROOT / name).read_text(encoding='utf-8'), flags=re.S)
            self.assertIsNone(MD_SCREEN.search(text), name)   # no element of ours: a sel of X4's own cue only
            self.assertTrue(all('/show_help/@timeout' in line for line in text.splitlines() if 'show_help' in line), name)

    def test_the_ui_cores_notify_through_the_log_only_choke_point(self):
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        code = '\n'.join(lua_code(line) for line in probe.splitlines())
        wrappers = re.findall(r'\bnotify=([\w.]+|function)', code)
        self.assertGreaterEqual(len(wrappers), 3)
        self.assertEqual(set(wrappers), {'ticklog.notice'})

    def test_the_stall_wait_line_and_echo_are_off_unless_a_test_sets_them(self):
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        view = (DEV / 'native_gate_syncview.lua').read_text(encoding='utf-8')
        for key in ('native_gate_stall_notice', 'native_gate_stall_echo'):
            self.assertIn(f'cfg.{key}==true', probe)
            self.assertIn(f'M.cfg.{key} == true', view)
            self.assertNotIn(f'{key}~=false', probe)
            self.assertNotIn(f'{key} ~= false', view)


class ChokePoint(unittest.TestCase):
    """D.notice, D.loud, D.stop_notice, D.urgent: the rows, never the screen."""

    def defaults(self, chat=None):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute("logs={};screen={};DebugError=function(s) logs[#logs+1]=s end")
        lua.execute("local C={ShowInfoLine=function(text) screen[#screen+1]=text end,IsStartmenu=function() return false end}\n"
                    "local ffi={cdef=function() end,C=C};require=function(name) assert(name=='ffi');return ffi end")
        lua.execute('X4LAN_CONFIG=nil')
        lua.execute((DEV / 'native_gate_defaults.lua').read_text(encoding='utf-8'))
        if chat:
            lua.execute(chat)
        return lua

    def rows(self, lua):
        t = lua.globals().logs
        return [t[i] for i in range(1, len(t) + 1)]

    def test_every_helper_writes_the_row_and_nothing_reaches_the_screen(self):
        lua = self.defaults()
        lua.execute("D=X4LAN_NATIVE_GATE_DEFAULTS;D.notice('a');D.loud('CONTINUE_MISSIONS_FAILED','saved 3 found 2');"
                    "D.loud('X','y','told');D.stop_notice(163,'slot=2');D.stop_notice(1);D.urgent('save_failed','not saved');"
                    "D.flush_notices(true)")
        rows = self.rows(lua)
        self.assertEqual(len(lua.globals().screen), 0)
        self.assertEqual(lua.eval('#X4LAN_NATIVE_GATE_DEFAULTS.pending'), 0)
        for want in ('NOTICE_LOG text=a', 'ERROR CONTINUE_MISSIONS_FAILED saved 3 found 2', 'NOTICE_LOG text=told',
                     'ERROR SESSION_STOPPED reason=163', 'NOTICE_LOG text=the session ended (the relay stopped it)',
                     'NOTICE_LOG text=not saved'):
            self.assertTrue(any(want in r for r in rows), (want, rows))

    def test_urgent_reaches_the_chat_once_per_kind(self):
        lua = self.defaults("said={};X4LAN_CHAT={urgent=function(kind,text) said[#said+1]=kind..':'..text end}")
        lua.execute("X4LAN_NATIVE_GATE_DEFAULTS.urgent('session_end','the session stopped');"
                    "X4LAN_NATIVE_GATE_DEFAULTS.notice('only the log')")
        said = lua.globals().said
        self.assertEqual([said[i] for i in range(1, len(said) + 1)], ['session_end:the session stopped'])
        self.assertEqual(len(lua.globals().screen), 0)


class UrgentChat(unittest.TestCase):
    """X4LAN_CHAT.urgent: ONE plain chat line per kind per 60 s; the CHAT_URGENT row every time."""

    def test_one_line_per_kind_per_60_seconds(self):
        x = chat_tests.FakeX4(self)
        M, g = x.M, x.g

        def lines():
            return [ln.segments[1][1] for ln in (M.lines[i] for i in range(1, len(M.lines) + 1)) if ln.kind in ('save_failed', 'session_end')]

        g.clock = 100
        self.assertTrue(M.urgent('save_failed', 'the game could not be saved (busy)'))
        g.clock = 130
        self.assertFalse(M.urgent('save_failed', 'the game could not be saved (busy)'))
        self.assertTrue(M.urgent('session_end', 'the session stopped'))   # another kind: its own minute
        g.clock = 159.9
        self.assertFalse(M.urgent('save_failed', 'the game could not be saved (busy)'))
        g.clock = 160
        self.assertTrue(M.urgent('save_failed', 'the game could not be saved (again)'))
        self.assertEqual(lines(), ['the game could not be saved (busy)', 'the session stopped', 'the game could not be saved (again)'])
        logs = [g.logs[i] for i in range(1, len(g.logs) + 1)]
        self.assertEqual(sum('CHAT_URGENT kind=save_failed shown=1' in r for r in logs), 2)
        self.assertEqual(sum('CHAT_URGENT kind=save_failed shown=0' in r for r in logs), 2)

    def test_nothing_before_the_chat_runs(self):
        x = chat_tests.FakeX4(self)
        x.M.started = False
        self.assertFalse(x.M.urgent('session_end', 'the session did not start'))
        logs = [x.g.logs[i] for i in range(1, len(x.g.logs) + 1)]
        self.assertTrue(any('CHAT_URGENT kind=session_end shown=0' in r for r in logs))


if __name__ == '__main__':
    unittest.main()
