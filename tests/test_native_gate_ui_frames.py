"""native_gate_ui_frames (presentation/ui/ui_frames.h): probe arming after the render-only frames (and the midstep), refusals,
the UI_FRAMES rows, the probe's onUpdate in an extra frame's UI pass (presentation only: no per-step frame, no report),
the option checker and the session defaults' entry. The pass itself is tested in C (presentation/ui/tests/test_ui_frames.h); nothing
here runs X4."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_native_gate_probe as probe
import test_native_gate_render_frames as frames

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
import native_gate_defaults as defaults   # noqa: E402

options = frames.options

UI_FRAMES_MOCKS = '''
  local gate=package.loadlib('gate')()
  gate.render_midstep=function(on) order[#order+1]='midstep:'..on;return 1 end
  gate.render_midstep_status=function() return 'armed=1 stage=running' end
  gate.render_present_status=function() return 'steps='..state.issued end
  gate.ui_frames=function(mode,notice,echo)
    stall_flags={notice,echo};order[#order+1]='uiframes:'..mode;return ui_frames_refused and 0 or 1
  end
  gate.ui_frames_status=function() return 'mode=on stage=running passes='..state.issued..' map_fps_x10=600' end
  gate.ui_frames_extra=function() return extra or 0 end
  gate.render_frames_status=gate.render_frames_status or function() return 'fps=60 ready=1 steps='..state.issued end
'''


class UiFramesProbeTests(unittest.TestCase):
    setUp = probe.SnapshotProbeTests.setUp

    def start(self, extra):
        self.lua.execute(frames.PREREQUISITES+frames.MOCKS+UI_FRAMES_MOCKS+extra)
        self.lua.execute(probe.SOURCE);self.lua.execute('update();update();update()')

    def logs(self):
        return [line for call in self.lua.globals().logs.values() for line in call.split('\n')]

    def order(self):
        return list(self.lua.globals().order.values())

    def test_armed_after_the_render_frames_and_the_midstep_before_the_boot(self):
        self.start('X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_render_midstep=true;X4LAN_CONFIG.native_gate_ui_frames=true')
        self.assertEqual(self.lua.globals().loads, 1)
        self.assertEqual(self.order()[:5], ['rate:30', 'render:60', 'midstep:1', 'uiframes:1', 'boot'])
        self.assertTrue(any(line.endswith('UI_FRAMES_ARMED mode=on') for line in self.logs()))
        self.assertEqual(list(self.lua.globals().stall_flags.values()), [0, 0])   # NO BANNERS (owner 19 Dec 2026): off by default

    def test_stall_presentation_switches_are_independent(self):
        for on, want in [('notice', [1, 0]), ('echo', [0, 1])]:   # a test's opt-in (NO BANNERS: both off by default)
            self.setUp()
            self.start('X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames=true;'
                       f'X4LAN_CONFIG.native_gate_stall_{on}=true')
            self.assertEqual(list(self.lua.globals().stall_flags.values()), want)

    def test_observe_arms_the_measurement_only(self):
        self.start("X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames='observe'")
        self.assertEqual(self.order()[:4], ['rate:30', 'render:60', 'uiframes:2', 'boot'])
        self.assertTrue(any(line.endswith('UI_FRAMES_ARMED mode=observe') for line in self.logs()))

    def test_a_refused_ui_frames_never_starts_the_gate(self):
        self.start('X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames=true;ui_frames_refused=true')
        self.assertEqual(self.lua.globals().loads, 0)
        self.assertNotIn('boot', self.order())
        self.assertTrue(any('REFUSED ui_frames=true: the gate answered 0' in line for line in self.logs()))

    def test_a_gate_without_ui_frames_is_named_as_older_than_its_probe(self):
        self.start('X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames=true\ngate.ui_frames=nil')
        self.assertEqual(self.lua.globals().loads, 0)
        self.assertTrue(any('REFUSED ui_frames=true: this gate has no ui_frames, older than its probe' in line for line in self.logs()))

    def test_bad_values_and_missing_render_frames_fail_before_the_gate_hears_of_it(self):
        for broken in ('X4LAN_CONFIG.native_gate_ui_frames=true',
                       "X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames='on'",
                       'X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames=1'):
            self.setUp()
            self.start(broken)
            self.assertEqual(self.lua.globals().boots, 0, broken)
            self.assertFalse(any(step.startswith('uiframes:') for step in self.order()), broken)
            self.assertTrue(any('ERROR' in line and 'native_gate_ui_frames' in line for line in self.logs()), broken)

    def test_without_the_key_the_gate_never_hears_of_it(self):
        for off in ('X4LAN_CONFIG.native_gate_render_fps=60', 'X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames=false'):
            self.setUp()
            self.start(off+"\ngate.ui_frames=function() error('not configured') end\ngate.ui_frames_extra=function() error('not asked') end")
            self.assertEqual(self.lua.globals().loads, 1)
            self.assertFalse(any('UI_FRAMES' in line for line in self.logs()))


class UiFramesRowTests(unittest.TestCase):
    """UI_FRAMES rows with the key (the rows read the key at each tick, as RENDER_MIDSTEP's)."""
    setUp = probe.StatusStrideTests.setUp
    run_ticks = probe.StatusStrideTests.run_ticks
    lines = probe.StatusStrideTests.lines
    ticks = staticmethod(probe.StatusStrideTests.ticks)
    MODULES = probe.StatusStrideTests.MODULES

    def test_rows(self):
        self.run_ticks(1, UI_FRAMES_MOCKS.replace("local gate=package.loadlib('gate')()", "local gate=package.loadlib('gate')();order={}"))
        self.lua.execute('X4LAN_CONFIG.native_gate_render_fps=60;X4LAN_CONFIG.native_gate_ui_frames=true')
        self.lua.execute('for tick=2,4 do state.issued=tick;update() end')
        lines = self.lines()
        self.assertEqual(self.ticks(lines, 'UI_FRAMES'), [2, 3, 4])
        self.assertTrue(any(' passes=3 ' in line for line in lines if 'UI_FRAMES tick=3' in line))


class UiFramesUpdateTests(unittest.TestCase):
    """The probe's onUpdate inside an extra frame's UI pass: its own lines, from the start of the handler through the early
    return, run under LuaJIT with stubs; what follows them stands for the rest of the handler (the menu block, the notices,
    the per-step frame)."""
    def handler(self):
        source = probe.SOURCE
        begin = source.index("SetScript('onUpdate',function()")
        stop = source.index(' if ticklog.ui_frames_on and gate.ui_frames_extra()==1 then return end', begin)
        head = source[begin+len("SetScript('onUpdate',function()"):source.index(chr(10), stop)]
        lua = probe.LuaRuntime(unpack_returned_tuples=True)
        lua.execute('chat=0;rest=0;extra=0;armed=true;asked=0')
        fn = lua.eval('function(ticklog,gate) return function()'+head+chr(10)+' rest=rest+1'+chr(10)+'end end')
        stub = lua.eval("{ui_frames_extra=function() asked=asked+1;return extra end}")
        lua.execute('X4LAN_CHAT={started=true,update=function() chat=chat+1 end}')
        return lua, fn, stub

    def test_an_extra_frame_runs_the_chat_only(self):
        lua, fn, gate = self.handler()
        update = fn(lua.eval('{ui_frames_on=true}'), gate)
        update()
        self.assertEqual((lua.globals().chat, lua.globals().rest), (1, 1))      # a step's slot 6: the whole handler
        lua.execute('extra=1');update();update()
        self.assertEqual((lua.globals().chat, lua.globals().rest), (3, 1))      # two passes of one step: the chat's box only
        lua.execute('extra=0');update()
        self.assertEqual((lua.globals().chat, lua.globals().rest), (4, 2))

    def test_unarmed_or_observe_never_asks(self):
        for armed in ('{}', '{ui_frames_on=false}'):
            lua, fn, gate = self.handler()
            lua.execute('extra=1')
            update = fn(lua.eval(armed), gate)
            update()
            self.assertEqual((lua.globals().rest, lua.globals().asked), (1, 0), armed)

    def test_the_return_sits_before_the_menu_block_and_the_frame(self):
        source = probe.SOURCE
        begin = source.index("SetScript('onUpdate',function()")
        at = source.index('if ticklog.ui_frames_on and gate.ui_frames_extra()==1 then return end', begin)
        self.assertLess(source.index('X4LAN_CHAT.update', begin), at)
        for later in ('pcall(mp_menu.install)', 'defaults.flush_notices', 'local ok,error=pcall(frame)'):
            self.assertLess(at, source.index(later, begin), later)


class UiFramesOptionTests(unittest.TestCase):
    BASE = frames.RenderFpsOptionTests.BASE+'X4LAN_CONFIG.native_gate_render_fps = 60\n'

    def failures(self, text):
        return [f for f in options.check(text)[1] if 'ui_frames' in f['rule']]

    def test_values_and_prerequisites(self):
        for value in ('true', 'false', "'observe'"):
            self.assertEqual(self.failures(self.BASE+f'X4LAN_CONFIG.native_gate_ui_frames = {value}\n'), [], value)
        for value in ("'on'", '1'):
            self.assertEqual(len(self.failures(self.BASE+f'X4LAN_CONFIG.native_gate_ui_frames = {value}\n')), 1, value)
        without = self.BASE.replace('X4LAN_CONFIG.native_gate_render_fps = 60\n', '')
        self.assertEqual([f['bits'] for f in self.failures(without+'X4LAN_CONFIG.native_gate_ui_frames = true\n')], [['native_gate_render_fps']])

    def test_the_rule_reads_the_gate_and_probe_values(self):
        source = (ROOT/'src/native/engine/presentation/ui/ui_frames/types.h').read_text()
        self.assertIn('#define UIF_STOP_REASON 244u', source)
        self.assertIn("(v==true or v=='observe') and cfg.native_gate_render_fps", probe.SOURCE)
        self.assertIn('if ticklog.ui_frames_on and gate.ui_frames_extra()==1 then return end', probe.SOURCE)


class UiFramesDefaultsTests(unittest.TestCase):
    def test_a_session_default_after_the_render_frames_and_named(self):
        self.assertNotIn('native_gate_ui_frames', defaults.EXCLUDED_KEYS)
        self.assertIn('native_gate_ui_frames', defaults.ON_KEYS)
        self.assertLess(defaults.ON_KEYS.index('native_gate_render_fps'), defaults.ON_KEYS.index('native_gate_ui_frames'))
        self.assertLess(defaults.ON_KEYS.index('native_gate_render_midstep'), defaults.ON_KEYS.index('native_gate_ui_frames'))
        text = (ROOT/'tools/dev/native_gate_defaults.lua').read_text()
        self.assertIn("[244]='ui frames'", text)


if __name__ == '__main__':
    unittest.main()
