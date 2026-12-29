"""Every VirtualProtect of the gate goes through x4/code_protect.h (a page that runs code keeps that right while
writers, PAGE_READWRITE stub page installers included, come and go).

Static checks: the wrapper's header comes right after the counting wrappers (no gate source before it changes a page's
protection), its macro is object-like (calls and the function's value both reach it: make_thunk_using, the rotation and
world-value helpers take VirtualProtect as a value), the freeze takes its lock before the first suspend and the thaw
leaves it, and the probe writes CODE_PROTECT_STOP from ticklog.stopped, outside frame() (at LuaJIT's size limit). The
wrapper's behaviour, two writers on one page while a third thread runs code there included, is the gate's own test
(build_native_gate.py --test, x4/tests/test_code_protect.h). Nothing here runs X4.
"""
from pathlib import Path
import re
import unittest
from native_text import code, module  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
ENGINE = ROOT / 'src/native/engine'
GATE = module(ENGINE / 'core/gate.c')
WRAPPER = (ENGINE / 'x4/code_protect.h').read_text(encoding='utf-8')
# The macro is its own kept part, the last include of both the C module and its Rust shell.
MACRO = (ENGINE / 'x4/code_protect/c_kept_macro.h').read_text(encoding='utf-8')
RUST_SHELL = (ENGINE / 'x4/code_protect/rust.h').read_text(encoding='utf-8')
PMATH = module(ENGINE / 'determinism/float/portable_math.h')
PROBE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
TESTS = (ENGINE / 'core/tests/test_gate.c').read_text(encoding='utf-8')


class CodeProtectTest(unittest.TestCase):
    def test_first_after_the_counting_wrappers(self):
        includes = re.findall(r'^#include "([^"]+)"', GATE, re.M)
        self.assertEqual(includes[:2], ['diagnostics/mem_count.h', 'x4/code_protect.h'])
        self.assertNotIn('VirtualProtect', (ENGINE / 'diagnostics/mem_count.h').read_text(encoding='utf-8'))

    def test_object_like_macro_last(self):
        def lines(text):
            return [line.strip() for line in text.splitlines() if line.strip()]
        self.assertEqual(lines(MACRO)[-1], '#define VirtualProtect code_protect')
        self.assertEqual(lines(WRAPPER)[-5:], ['#include "x4/code_protect/c_kept_macro.h"', '#endif', '#else',
                                              '#include "x4/code_protect/rust.h"', '#endif'])
        self.assertEqual(lines(RUST_SHELL)[-2:], ['#include "x4/code_protect/c_kept_macro.h"',
                                                  '#endif /* X4_RUST_SHELL_CODE_PROTECT_H */'])
        parts = [WRAPPER] + [f.read_text(encoding='utf-8') for f in (ENGINE / 'x4/code_protect').glob('*.h')]
        self.assertEqual(sum(text.count('#define VirtualProtect') for text in parts), 1)
        self.assertIn(code('static BOOL WINAPI code_protect(LPVOID address,SIZE_T size,DWORD protect,PDWORD old)'), code(WRAPPER))
        self.assertIn(code('make_thunk_using(VirtualAlloc,VirtualProtect,'), code(GATE))

    def test_freeze_holds_the_lock(self):
        freeze = PMATH[PMATH.index('static int pmath_freeze(void)'):]
        freeze = freeze[:freeze.index('\n}\n') if '\n}\n' in freeze else freeze.index('\r\n}\r\n')]
        self.assertLess(freeze.index('cprot_enter();'), freeze.index('SuspendThread('))
        self.assertIn(code('static void pmath_thaw(void) {pmath_resume();cprot_leave();}'), code(PMATH))

    def test_nobody_halts_a_thread_without_the_lock(self):
        """Two threads that halt each other in the same moment both stand for good (two games stood in step 1 behind a
        load): whoever halts a thread has the freezer's lock, from before the halt until behind the resume."""
        found = {}
        for path in sorted(ENGINE.rglob('*.h')) + sorted(ENGINE.rglob('*.c')):
            if {'tests', 'linux'} & set(path.relative_to(ENGINE).parts):
                continue
            text = path.read_text(encoding='utf-8')
            for at in (m.start() for m in re.finditer(r'\bSuspendThread\(', text)):
                start = max(text.rfind('\n}\n', 0, at), 0)   # the function it stands in, and what is said above it
                body, here = text[start:text.index('\n}\n', at)], at - start
                name = path.relative_to(ENGINE).as_posix()
                found[name] = found.get(name, 0) + 1
                took = max(body.rfind('cprot_enter();', 0, here), body.rfind('cprot_try_enter()', 0, here))
                self.assertGreater(took, -1, name)
                self.assertNotIn('cprot_leave();', body[took:here], name)
                if name != 'determinism/float/portable_math/c_freezer.h':   # its thaw leaves it, the test above
                    self.assertLess(body.index('ResumeThread(', here), body.rindex('cprot_leave();'), name)
        self.assertEqual(found, dict.fromkeys(('determinism/float/portable_math/c_freezer.h',
                                               'determinism/physics/mass_traffic/passes.h',
                                               'diagnostics/census/sample_profile/sampler.h',
                                               'diagnostics/watches/step_watch/stacks.h',
                                               'session/join/join_watch/refwatch.h'), 1))
        rust = ROOT / 'src/native/rust'
        halts = [p.relative_to(rust).as_posix() for p in sorted(rust.rglob('*.rs'))
                 if '.suspend()' in p.read_text(encoding='utf-8')]
        self.assertEqual(halts, ['engine/diagnostics/census/sample_profile/sampler_run.rs', 'x4/src/patch/freeze.rs',
                                 'x4/src/selftest/os.rs', 'x4/src/thread/find.rs'])   # os.rs: a test program's own thread
        for name in (halts[0], halts[3]):
            text = (rust / name).read_text(encoding='utf-8')
            self.assertLess(text.index('HaltLock::try_take()'), text.index('.suspend()'), name)

    def test_stop_row_outside_frame(self):
        stopped = PROBE.index('function ticklog.stopped(reason)')
        row = PROBE.index("ticklog.write('CODE_PROTECT_STOP '..tostring(gate.code_protect_status()))")
        self.assertLess(stopped, row)
        self.assertLess(row, PROBE.index('local function frame()'))
        self.assertEqual(PROBE.count('CODE_PROTECT_STOP'), 1)
        self.assertIn('METHOD(code_protect_status);', GATE)

    def test_gate_test_runs_it(self):
        self.assertIn('#include "x4/tests/test_code_protect.h"', TESTS)
        self.assertIn('    test_code_protect();', TESTS)


if __name__ == '__main__':
    unittest.main()
