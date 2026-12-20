"""Replay: named globals come from a constant table; the replay decoder refuses non-finite numbers and strings past
STRING_MAX; each replay record is applied under pcall with its scope closed."""
import re
import sys
import unittest
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(ROOT / 'tools'))
import build_soak_overlay  # noqa: E402

REPLAY = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
PROBE = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')


class RelayGlobals(unittest.TestCase):
    def table(self):
        m = re.search(r'local LUA_RELAY_GLOBALS=\{(.*?)\}\r?\n', PROBE, re.S)
        self.assertIsNotNone(m)
        return m, set(re.findall(r'([A-Za-z_][A-Za-z0-9_]*)=true', m.group(1)))

    def test_the_named_globals_are_a_constant_table(self):
        _, names = self.table()
        self.assertEqual(names, set(build_soak_overlay.LUA_RELAY_KINDS))

    def test_the_constant_is_consulted_before_any_lookup(self):
        m, _ = self.table()
        body = PROBE[m.end():PROBE.index('pcall(_G[name]', m.end())]
        check = body.index('local function ui_lua_replay')
        self.assertIn('not LUA_RELAY_GLOBALS[name]', body[check:])
        self.assertLess(body.index('not LUA_RELAY_GLOBALS[name]', check), body.index('native_gate_ui_lua_relay[name]', check))

    def test_the_wrapper_takes_config_names_only_from_the_constant(self):
        self.assertIn('for name in pairs(relay) do if LUA_RELAY_GLOBALS[name] and', PROBE)


class Decoder(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(REPLAY)
        self.K = self.lua.globals().X4LAN_UI_REPLAY_CORE
        self.ctx = self.lua.eval("{ref=function(v) return nil end, resolve=function(h) return nil end}")

    def encode(self, values):
        result = self.K.encode_call(self.lua.table_from(values), len(values), self.ctx)
        hexed = result[0] if isinstance(result, tuple) else result
        self.assertIsNotNone(hexed, result)
        return hexed

    def decode(self, hexed):
        result = self.K.decode_call(hexed, self.ctx)
        return result if isinstance(result, tuple) else (result, None)

    def test_a_finite_number_and_a_string_at_the_limit_decode(self):
        args, n = self.decode(self.encode([1.5, 'a' * 64]))
        self.assertEqual(n, 2)
        self.assertEqual((args[1], args[2]), (1.5, 'a' * 64))

    def test_a_non_finite_number_is_refused(self):
        finite = self.encode([1.5])
        self.assertIn('000000000000f83f', finite)
        for bits in ('000000000000f87f', '000000000000f07f', '000000000000f0ff'):
            args, why = self.decode(finite.replace('000000000000f83f', bits))
            self.assertIsNone(args)
            self.assertEqual(why, 'number')

    def test_a_non_finite_table_key_is_refused(self):
        hexed = self.encode([self.lua.table_from({1.5: True})])
        args, why = self.decode(hexed.replace('000000000000f83f', '000000000000f87f'))
        self.assertIsNone(args)
        self.assertEqual(why, 'number')

    def test_a_string_past_the_limit_is_refused(self):
        at_limit = self.encode(['a' * 64])
        longer = at_limit.replace('0440' + '61' * 64, '0441' + '61' * 65)
        self.assertNotEqual(longer, at_limit)
        args, why = self.decode(longer)
        self.assertIsNone(args)
        self.assertEqual(why, 'string')


class Apply(unittest.TestCase):
    def test_each_record_runs_under_pcall_and_the_scope_is_closed(self):
        run = REPLAY[REPLAY.index(' local function run(slot,op,hex,tick)'):]
        run = run[:run.index('\n end')]
        self.assertIn('pcall(run_one,slot,op,hex,tick)', run)
        self.assertIn('gate.ui_trade_scope_end()', run)
        apply = REPLAY[REPLAY.index(' function S.apply(tick)'):]
        apply = apply[:apply.index('\n end')]
        self.assertIn('local fine=pcall(function()', apply)
        self.assertIn('result=refused what=error', apply)
        self.assertTrue(apply.rstrip().endswith('gate.ui_replay_bypass(0);S.replaying=false'))


if __name__ == '__main__':
    unittest.main()
