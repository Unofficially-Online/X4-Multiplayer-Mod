"""Lazy DIGEST_PARTS hashing (native_gate_probe_lazy_parts: off, fast, verify)."""
import hashlib
from pathlib import Path
import unittest

from lupa.luajit21 import LuaError, LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
PROBE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
DEFAULTS = (ROOT / 'tools/dev/native_gate_defaults.lua').read_text(encoding='utf-8')


def py_sha256(text):
    return hashlib.sha256(text.encode('utf-8')).hexdigest()


class LazyPartsTests(unittest.TestCase):
    def make_runtime(self, mode=None, extra=''):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.globals().py_sha256 = py_sha256
        mode_lua = 'nil' if mode is None else repr(mode)
        lua.execute(f'''
          X4LAN_CONFIG={{native_gate_defaults=false,native_gate_test=true,test_profile='45841',slot='p1',
            native_gate_hash='clock',native_gate_snapshot_sha=string.rep('a',64),
            native_gate_desync_record=true,native_gate_probe_lazy_parts={mode_lua},
            native_gate_world_hash_stride=1,
            port=12345,token=string.rep('c',32)}}
          sha_calls=0
          X4LAN_SHA256={{digest=function(s) sha_calls=sha_calls+1; return py_sha256(s) end}}
          logs={{}};reports=0;reported_hashes={{}};is_menu=false
          state={{active=1,boot_phase=3,issued=0,report_tick=0,rng='0'}}
          local gate={{
            boot=function() return 0 end,
            poll=function() return state end,
            load_requested=function() return 1 end,
            report=function(tick,hash)
              reports=reports+1
              state.report_tick=tick
              reported_hashes[tick]=hash
              return 1
            end,
            stop=function() state.active=0;return 1 end,
            world_capture=function(tick)
              return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick..':state'
            end,
            world_banks=function() return 'banks=ok' end,
            world_page=function(n) assert(n==0);return 0 end,
            world_detail=function(n) assert(n==0);return 0 end,
            runtime_ids_word=function() return 'rid_'..state.issued end,
          }}
          package.loadlib=function(path) assert(not path:find('fixedtick'));return function() return gate end end
          local ffi={{cdef=function() end,typeof=function() return true end,string=function(s) return s end,
            C={{GetSaveFolderPath=function() return 'fake/45841/save' end,
              GetCurrentGameTime=function() return 7 + state.issued end,
              IsStartmenu=function() return is_menu end,
              ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end}}}}
          require=function(name) assert(name=='ffi');return ffi end
          DebugError=function(s) logs[#logs+1]=s end
          RegisterEvent=function() end
          SetScript=function(name,fn) update=fn end
          GetSaveList=function() return {{{{filename='save_009'}}}} end
          LoadGame=function() end
        ''')
        if extra:
            lua.execute(extra)
        lua.execute(PROBE)
        return lua

    def log_lines(self, lua):
        lines = []
        for entry in lua.globals().logs.values():
            lines.extend(str(entry).splitlines())
        return lines

    def digest_part_rows(self, lua):
        return [
            line for line in self.log_lines(lua)
            if 'DIGEST_PARTS ' in line
        ]

    def test_off_fast_and_verify_emit_identical_desync_record_and_after_rows(self):
        results = {}
        sha_before_desync = {}
        for mode in (None, 'off', 'fast', 'verify'):
            lua = self.make_runtime(
                mode=mode,
                extra='X4LAN_CONFIG.native_gate_runtime_ids_barrier=true',
            )
            lua.execute('''
              state.issued=1
              update()
              sha_calls=0
              for t=2,12 do
                state.issued=t
                update()
              end
            ''')
            sha_before_desync[mode] = lua.globals().sha_calls
            # Trigger desync at tick 8 and run 3 post-desync ticks inside the .after window.
            lua.execute('''
              X4LAN_SYNCVIEW={out_first=8}
              X4LAN_STATUS_ROWS('desync')
              for t=13,15 do
                state.issued=t
                update()
              end
            ''')
            rows = self.digest_part_rows(lua)
            hashes = dict(lua.globals().reported_hashes.items())
            results[mode] = (rows, hashes)
            self.assertEqual(len(rows), 15)
            if mode == 'verify':
                verify_lines = [
                    line for line in self.log_lines(lua)
                    if 'LAZY_PARTS_VERIFY ' in line
                ]
                self.assertEqual(verify_lines, [
                    '[X4LAN] NATIVE_GATE LAZY_PARTS_VERIFY checked=12 mismatches=0'
                ])

        baseline_rows, baseline_hashes = results['off']
        self.assertEqual(results[None], (baseline_rows, baseline_hashes))
        self.assertEqual(results['fast'], (baseline_rows, baseline_hashes))
        self.assertEqual(results['verify'], (baseline_rows, baseline_hashes))

        # In fast mode, 11 steady-state ticks (2..12) only hash the full digest once per tick (11 calls vs >=44 in off).
        self.assertEqual(sha_before_desync['fast'], 11)
        self.assertGreaterEqual(sha_before_desync['off'], 44)
        self.assertEqual(sha_before_desync[None], sha_before_desync['off'])

    def test_explicit_digest_parts_window_identical_across_modes(self):
        outputs = {}
        for mode in ('off', 'fast', 'verify'):
            lua = self.make_runtime(
                mode=mode,
                extra='X4LAN_CONFIG.native_gate_digest_parts={3,6}',
            )
            lua.execute('''
              for t=1,8 do
                state.issued=t
                update()
              end
            ''')
            rows = self.digest_part_rows(lua)
            self.assertEqual(len(rows), 4)
            outputs[mode] = rows
        self.assertEqual(outputs['fast'], outputs['off'])
        self.assertEqual(outputs['verify'], outputs['off'])

    def test_verify_detects_mismatches_if_digest_drifts_between_calls(self):
        lua = self.make_runtime(
            mode='verify',
            extra='''
              local flip=0
              X4LAN_SHA256.digest=function(s)
                sha_calls=sha_calls+1
                flip=flip+1
                return py_sha256(s..':'..tostring(flip))
              end
            ''',
        )
        lua.execute('''
          for t=1,3 do
            state.issued=t
            update()
          end
          X4LAN_SYNCVIEW={out_first=2}
          X4LAN_STATUS_ROWS('desync')
        ''')
        all_logs = self.log_lines(lua)
        mismatches = [line for line in all_logs if 'LAZY_PARTS_MISMATCH ' in line]
        self.assertGreaterEqual(len(mismatches), 3)
        verify_lines = [line for line in all_logs if 'LAZY_PARTS_VERIFY ' in line]
        self.assertEqual(len(verify_lines), 1)
        self.assertNotIn('mismatches=0', verify_lines[0])

    def test_invalid_lazy_parts_option_is_refused(self):
        with self.assertRaisesRegex(LuaError, 'native_gate_probe_lazy_parts'):
            self.make_runtime(mode='bogus')

    def test_defaults_registers_lazy_parts_in_tuning(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('X4LAN_CONFIG={}; DebugError=function() end')
        lua.execute(DEFAULTS)
        found = lua.eval('''
          (function()
            for _,e in ipairs(X4LAN_NATIVE_GATE_DEFAULTS.TUNING) do
              if e[1]=='native_gate_probe_lazy_parts' then return true end
            end
            return false
          end)()
        ''')
        self.assertTrue(found)


if __name__ == '__main__':
    unittest.main()
