"""Every object a save loads draws from a word keyed for it (native_gate_load_keys; src/native/engine/determinism/random/load_keys.h).

Static checks: the session default and its prerequisite, the option checker's values, the probe's arming before the load
(true / 'observe'), status row, rows and stop lines, the gate's methods, tick check, restore and status row, the entries'
pins, the other pins' view of them and the stop reason. The C half's behaviour (the keys on two PCs' words, scopes inside
scopes, observe, outside the load and a joiner's load, the rows; both entries armed and called on the pinned images) is the
gate's own test (test_load_keys.h).
Nothing here runs X4.
"""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
ENGINE = ROOT / 'src/native/engine'
sys.path.insert(0, str(DEV))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_defaults as defaults  # noqa: E402
import test_native_gate_render_display as display  # noqa: E402

options = display.options


def text(path):
    return path.read_text(encoding='utf-8')


class LoadKeysWiringTests(unittest.TestCase):
    def test_a_session_default_after_the_economy_load_draw(self):
        entry = [e for e in defaults.TABLE['on'] if e[0] == 'native_gate_load_keys']
        self.assertEqual(len(entry), 1)
        self.assertEqual((entry[0][1], entry[0][2]), ('true', ('native_gate_world_identities',)))
        order = [e[0] for e in defaults.TABLE['on']]
        self.assertGreater(order.index('native_gate_load_keys'), order.index('native_gate_world_identities'))
        self.assertIn("[128]='load keys'", text(DEV / 'native_gate_defaults.lua'))

    def test_probe_arms_before_the_load_and_logs(self):
        probe = text(DEV / 'native_gate_probe.lua')
        self.assertIn("gate.load_keys(cfg.native_gate_load_keys=='observe' and 2 or 1)==1", probe)
        self.assertIn("(cfg.native_gate_load_keys==true or cfg.native_gate_load_keys=='observe')", probe)
        self.assertIn("ticklog.status('LOAD_KEYS',tick,gate.load_keys_status,'load keys status unavailable')", probe)
        self.assertIn("ticklog.write('LOAD_KEYS_ROW '..row)", probe)
        self.assertEqual(probe.count("log('LOAD_KEYS_STOP '"), 2)
        # armed in the same pre-load block, right after the steering behaviours' key
        self.assertLess(probe.index("log('LOAD_STEER_ARMED '"), probe.index("log('LOAD_KEYS_ARMED '"))

    def test_gate_wiring(self):
        gate = text(ENGINE / 'core/gate.c') + text(ENGINE / 'core/gate/methods.h')   # the method list is generated there
        tick = text(ENGINE / 'core/gate/tick_body.h')
        stop = text(ENGINE / 'core/gate/finish.h')
        rust_stop = text(ROOT / 'src/native/rust/engine/core/gate/stops_finish.rs')
        lua = text(ENGINE / 'determinism/random/lua/load_keys_lua.h')
        self.assertIn('Step::Call(c_api::lkey_restore_c)', rust_stop)
        for method in ('load_keys', 'load_keys_status', 'load_keys_row'):
            self.assertIn('METHOD(%s);' % method, gate)
        self.assertLess(gate.index('#include "determinism/random/load_steer.h"'), gate.index('#include "determinism/random/load_keys.h"'))
        self.assertIn('if (lkey_installed && !lkey_check()) {\n            finish(LKEY_STOP_REASON);', tick)
        self.assertIn('    lstr_restore();\n    lkey_restore();\n', stop)
        view = text(ENGINE / 'core/gate/view.h')
        self.assertRegex(view, r'\|\|\s+lkey_overlaps\(source, bytes\)\s+\|\|')
        self.assertIn('lkey_unpatch_copy(source, copy, bytes);', view)
        rust = text(ROOT / 'src/native/rust/engine/core/gate/c_api.rs')
        self.assertIn('(|s, n| lkey_overlaps_c(s, n), |s, c, n| lkey_unpatch_c(s, c, n))', rust)
        # Both implementations use the shared original-byte reader for the view's own pins.
        self.assertIn('x4_patch_read_original(base, rva, size, copy)', text(ENGINE / 'determinism/attention/view_points/sites.h'))
        self.assertIn('x4_patch_read_original(base, rva, size, copy)', text(ROOT / 'src/native/rust/engine/determinism/attention/view_points/c_api.rs'))
        self.assertIn('read_local(X4B(base, rva), copy, size)', text(ENGINE / 'x4/patch.h'))
        self.assertIn('srow_done("load_keys_status", out, sizeof(out),', lua)
        module = text(ENGINE / 'determinism/random/load_keys.h')
        module += text(ENGINE / 'x4/loading/import_fields.h')
        for define in ('#define LKEY_IMPORT 0x8e2ec0u', '#define LKEY_ATTENTION 0x3d5660u', '#define LKEY_STOP_REASON 128u'):
            self.assertIn(define, module)
        for rva in (0x8e2ec0, 0x3d5660):
            self.assertEqual(rva & ~15, (rva + 4) & ~15)   # one 16-byte block: view_cas_bytes writes it
        self.assertIn('if (lkey_mode == LKEY_OFF || !lstr_loading())', module)   # load_steer's boot-phase test
        self.assertIn('if (lkey_joining())', module)
        tests = text(ENGINE / 'core/tests/test_gate.c')
        self.assertIn('#include "determinism/random/tests/test_load_keys.h"', tests)
        self.assertIn('test_load_keys_native_image(argv[1]);', tests)
        self.assertIn('    test_load_keys();', tests)
        self.assertIn('X(load_keys_status)', text(ENGINE / 'diagnostics/tests/test_status_row.h'))
        self.assertIn('128 LKEY_STOP_REASON', text(ROOT / 'docs/LOCKSTEP-REGISTRY.txt'))


class LoadKeysOptionTests(unittest.TestCase):
    def failures(self, config):
        return [f for f in options.check(config)[1] if 'load_keys' in f['rule']]

    def test_values(self):
        ids = ('X4LAN_CONFIG.native_gate_snapshot_sha = "%s"\n' % ('a' * 64)) + 'X4LAN_CONFIG.native_gate_world_identities = true\n'
        self.assertEqual(self.failures(ids + 'X4LAN_CONFIG.native_gate_load_keys = true\n'), [])
        self.assertEqual(self.failures(ids + "X4LAN_CONFIG.native_gate_load_keys = 'observe'\n"), [])
        self.assertEqual(len(self.failures(ids + "X4LAN_CONFIG.native_gate_load_keys = 'key'\n")), 1)
        self.assertEqual(len(self.failures(ids.split('\n')[0] + '\nX4LAN_CONFIG.native_gate_load_keys = true\n')), 1)


if __name__ == '__main__':
    unittest.main()
